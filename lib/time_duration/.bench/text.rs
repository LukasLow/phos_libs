use time_duration::{Duration, format_duration, parse_duration};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Count;
static CALLS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size as u64, Relaxed);
        unsafe { System.realloc(pointer, layout, size) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}
#[global_allocator]
static ALLOC: Count = Count;

fn main() {
    // Strings are canonical, with a mix of lengths and both extremes.
    let values = [
        ("0s", 0),
        ("0.000000001s", 1),
        ("-1h2m3.004s", -3_723_004_000_000),
        ("-2562047h47m16.854775808s", i64::MIN),
        ("2562047h47m16.854775807s", i64::MAX),
        ("24h0m0s", 86_400_000_000_000),
    ]
    .map(|(text, ns)| (text.to_owned(), ns));
    // Verify exact roundtrip before measuring.
    for (text, ns) in &values {
        assert_eq!(parse_duration(text).unwrap().nanoseconds, *ns);
        assert_eq!(format_duration(&Duration { nanoseconds: *ns }), *text);
    }
    let reps = 50_000;
    let mut digest = 0u64;
    let calls = CALLS.load(Relaxed);
    let bytes = BYTES.load(Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        for (text, _) in &values {
            let value = black_box(parse_duration(black_box(text)))
                .unwrap()
                .nanoseconds;
            digest = digest.wrapping_add(value as u64);
        }
    }
    let elapsed = start.elapsed().as_nanos();
    println!(
        "parse,{reps},{},{elapsed},{},{},{digest}",
        values.len(),
        CALLS.load(Relaxed) - calls,
        BYTES.load(Relaxed) - bytes
    );
    let mut digest = 0u64;
    let calls = CALLS.load(Relaxed);
    let bytes = BYTES.load(Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        for (_, ns) in &values {
            let text = black_box(format_duration(black_box(&Duration { nanoseconds: *ns })));
            digest = digest.wrapping_add(text.len() as u64);
        }
    }
    let elapsed = start.elapsed().as_nanos();
    println!(
        "format,{reps},{},{elapsed},{},{},{digest}",
        values.len(),
        CALLS.load(Relaxed) - calls,
        BYTES.load(Relaxed) - bytes
    );
}
