// Optional external harness for the exact Phos Prod CSV rlib.
// Measures requested allocator bytes, not RSS or allocator metadata.
use format_csv::parse_record;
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

pub fn allocation_sample<T>(make: impl FnOnce() -> T, check: impl FnOnce(&T)) {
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

fn main() {
    let mut args = std::env::args().skip(1);
    let mode = args.next().expect("parse or copy");
    let iterations: usize = args.next().unwrap_or_else(|| "32".into()).parse().unwrap();
    assert!(iterations > 0);
    // One large field (2-, 3- and 4-byte scalars, combining mark, quote, CRLF).
    let field = "ä🙂中e\u{301},\"\r\n".repeat(65_536);
    let input = format!("\"{}\"", field.replace('"', "\"\""));
    let scalars = input.chars().count();
    println!(
        "input_bytes={} input_scalars={scalars} field_bytes={}",
        input.len(),
        field.len()
    );
    match mode.as_str() {
        "parse" => {
            let make = || parse_record(black_box(&input)).unwrap();
            assert_eq!(make(), [field.as_str()]);
            allocation_sample(make, |fields| {
                assert_eq!(fields.as_slice(), [field.as_str()]);
            });
            time_sample(input.len(), iterations, make);
        }
        "copy" => {
            // Exactly the previous Phos UTF-8 bridge expression, in isolation.
            let make = || {
                black_box(&input)
                    .chars()
                    .map(|point| point as i64)
                    .collect::<Vec<_>>()
            };
            let points = make();
            assert_eq!(points.len(), scalars);
            println!(
                "copy_payload_bytes={} copy_capacity_bytes={}",
                points.len() * 8,
                points.capacity() * 8
            );
            drop(points);
            allocation_sample(make, |points| {
                assert_eq!(points.len(), scalars);
                assert_eq!(points.first(), Some(&34));
                assert_eq!(points.last(), Some(&34));
            });
            time_sample(input.len(), iterations, make);
        }
        _ => panic!("parse or copy"),
    }
}
