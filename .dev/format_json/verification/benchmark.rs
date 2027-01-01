// Optional external harness for the exact Phos Prod JSON rlib.
// Measures requested allocator bytes, not RSS or allocator metadata.
use format_json::{decode_string, encode_string};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Counted;
static ACTIVE: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn account(size: usize, old_size: usize) {
    REQUESTED.fetch_add(size, Relaxed);
    LIVE.fetch_sub(old_size, Relaxed);
    let live = LIVE.fetch_add(size, Relaxed) + size;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() && ACTIVE.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            account(layout.size(), 0);
        }
        ptr
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc_zeroed(layout) };
        if !ptr.is_null() && ACTIVE.load(Relaxed) {
            ALLOCS.fetch_add(1, Relaxed);
            account(layout.size(), 0);
        }
        ptr
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let result = unsafe { System.realloc(ptr, layout, size) };
        if !result.is_null() && ACTIVE.load(Relaxed) {
            REALLOCS.fetch_add(1, Relaxed);
            account(size, layout.size());
        }
        result
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if ACTIVE.load(Relaxed) {
            LIVE.fetch_sub(layout.size(), Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) };
    }
}

#[global_allocator]
static ALLOC: Counted = Counted;

fn allocation_sample<T>(make: impl FnOnce() -> T, check: impl FnOnce(&T)) {
    for counter in [&ALLOCS, &REALLOCS, &REQUESTED, &LIVE, &PEAK] {
        counter.store(0, Relaxed);
    }
    ACTIVE.store(true, Relaxed);
    let value = make();
    let retained = LIVE.load(Relaxed);
    let allocs = ALLOCS.load(Relaxed);
    let reallocs = REALLOCS.load(Relaxed);
    let requested = REQUESTED.load(Relaxed);
    let peak = PEAK.load(Relaxed);
    check(&value);
    drop(value);
    ACTIVE.store(false, Relaxed);
    assert_eq!(LIVE.load(Relaxed), 0);
    println!(
        "allocations={allocs} reallocations={reallocs} requested_bytes={requested} peak_live_bytes={peak} retained_bytes={retained}"
    );
}

fn time_sample<T>(input_bytes: usize, iterations: usize, op: impl Fn() -> T) {
    for _ in 0..3 {
        drop(black_box(op()));
    }
    let started = Instant::now();
    for _ in 0..iterations {
        drop(black_box(op()));
    }
    let seconds = started.elapsed().as_secs_f64();
    println!(
        "iterations={iterations} ns_per_call={:.0} MiB_per_second={:.2}",
        seconds * 1e9 / iterations as f64,
        input_bytes as f64 * iterations as f64 / seconds / 1048576.0
    );
}

fn fixture(shape: &str, operation: &str) -> (String, String) {
    match (shape, operation) {
        ("ascii", "encode") => {
            let value = "abcXYZ0123456789".repeat(65_536);
            let expected = format!("\"{value}\"");
            (value, expected)
        }
        ("ascii", "decode") => {
            let expected = "abcXYZ0123456789".repeat(65_536);
            let input = format!("\"{expected}\"");
            (input, expected)
        }
        ("escapes", "encode") => {
            let value = "a\"\\\n\r\t\0😀<&".repeat(32_768);
            let expected = format!("\"{}\"", r#"a\"\\\n\r\t\u0000😀<&"#.repeat(32_768));
            (value, expected)
        }
        ("escapes", "decode") => {
            let expected = "a\"\\\n\r\t\0😀<&".repeat(32_768);
            let input = format!(
                "\"{}\"",
                r#"\u0061\u0022\\\n\r\t\u0000\uD83D\uDE00<&"#.repeat(32_768)
            );
            (input, expected)
        }
        _ => panic!("ascii|escapes encode|decode"),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let shape = args.next().expect("ascii or escapes");
    let operation = args.next().expect("encode or decode");
    let mode = args.next().expect("codec or copy");
    let iterations: usize = args.next().unwrap_or_else(|| "8".into()).parse().unwrap();
    assert!(iterations > 0);
    let (input, expected) = fixture(&shape, &operation);
    println!(
        "shape={shape} operation={operation} mode={mode} input_bytes={} output_bytes={}",
        input.len(),
        expected.len()
    );
    match mode.as_str() {
        "codec" => {
            let make = || {
                let input = black_box(&input);
                if operation == "encode" {
                    encode_string(input).unwrap()
                } else {
                    decode_string(input).unwrap()
                }
            };
            assert_eq!(make(), expected);
            allocation_sample(make, |output| assert_eq!(output, &expected));
            time_sample(input.len(), iterations, make);
        }
        "copy" => {
            // Exact previous utf8_bytes conversion, measured on the same input.
            let make = || black_box(&input).as_bytes().to_vec();
            let bytes = make();
            assert_eq!(bytes, input.as_bytes());
            println!(
                "copy_payload_bytes={} copy_capacity_bytes={}",
                bytes.len(),
                bytes.capacity()
            );
            drop(bytes);
            allocation_sample(make, |bytes| assert_eq!(bytes.as_slice(), input.as_bytes()));
            time_sample(input.len(), iterations, make);
        }
        _ => panic!("codec or copy"),
    }
}
