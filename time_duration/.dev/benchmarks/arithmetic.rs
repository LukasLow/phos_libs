use time_duration::{Duration, Rounding, checked_add, round_multiple};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Count;
static CALLS: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, size) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}
#[global_allocator]
static ALLOC: Count = Count;

fn native_round(value: i64, scale: i64) -> Option<i64> {
    let v = i128::from(value);
    let s = i128::from(scale);
    let q = v / s;
    let r = v % s;
    let adjusted = q + if r.abs() * 2 >= s { r.signum() } else { 0 };
    i64::try_from(adjusted * s).ok()
}

fn run(name: &str, values: &[(i64, i64)], reps: u64, operation: impl Fn(i64, i64) -> Option<i64>) {
    let mut digest = 0u64;
    let allocations = CALLS.load(Relaxed);
    let start = Instant::now();
    for _ in 0..reps {
        for &(value, rhs) in values {
            digest = digest.wrapping_add(
                black_box(operation(black_box(value), black_box(rhs)))
                    .map_or(37, |result| result as u64),
            );
        }
    }
    let elapsed = start.elapsed().as_nanos();
    let calls = CALLS.load(Relaxed) - allocations;
    println!("{name},{reps},{},{elapsed},{calls},{digest}", values.len());
}

fn main() {
    // Includes success, overflow, negative and boundary inputs.
    let values = [
        (-15, 10),
        (15, 10),
        (1_234_567, 1000),
        (-1_234_567, 1000),
        (i64::MAX - 1, 2),
        (i64::MIN + 1, 2),
        (i64::MAX, i64::MAX),
        (i64::MIN, i64::MAX),
        (0, 1),
    ];
    let reps = 100_000;
    run("legacy-add", &values, reps, |lhs, rhs| {
        checked_add(
            &Duration { nanoseconds: lhs },
            &Duration { nanoseconds: rhs },
        )
        .ok()
        .map(|d| d.nanoseconds)
    });
    run("rust-add", &values, reps, i64::checked_add);
    run("legacy-round", &values, reps, |value, scale| {
        round_multiple(
            &Duration { nanoseconds: value },
            &Duration { nanoseconds: scale },
            &Rounding::Nearest,
        )
        .ok()
        .map(|d| d.nanoseconds)
    });
    run("rust-i128-round", &values, reps, native_round);
}
