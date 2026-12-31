use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counter;
static CALLS: AtomicUsize = AtomicUsize::new(0);
static REALLOCATIONS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        REALLOCATIONS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOC: Counter = Counter;

fn reset() {
    CALLS.store(0, Relaxed);
    REALLOCATIONS.store(0, Relaxed);
    BYTES.store(0, Relaxed);
}
fn counts() -> (usize, usize, usize) {
    (
        CALLS.load(Relaxed),
        REALLOCATIONS.load(Relaxed),
        BYTES.load(Relaxed),
    )
}
fn main() {
    use lib::Base64Mode::*;
    let data: Vec<u8> = (0..(1 << 20)).map(|i| (i % 251) as u8).collect();
    for mode in [Standard, StandardRaw, Url, UrlRaw] {
        let padded = matches!(mode, Standard | Url);
        let capacity = (data.len() / 3) * 4 + if padded { 4 } else { 2 };
        reset();
        let enc = lib::base64_encode_limited(black_box(&data), &mode, capacity as i64).unwrap();
        let measured = counts();
        assert_eq!(enc.len(), capacity);
        assert_eq!(measured, (1, 0, capacity));
        reset();
        let out = lib::base64_decode_limited(black_box(&enc), &mode, data.len() as i64).unwrap();
        let measured = counts();
        assert_eq!(out, data);
        assert_eq!(measured, (1, 0, data.len()));
        reset();
        assert!(matches!(
            lib::base64_encode_limited(&data, &mode, 1),
            Err(lib::Base64LimitErr::OutputLimitExceeded(1))
        ));
        assert_eq!(counts(), (0, 0, 0));
        reset();
        assert!(matches!(
            lib::base64_decode_limited(&enc, &mode, 1),
            Err(lib::Base64LimitErr::OutputLimitExceeded(1))
        ));
        assert_eq!(counts(), (0, 0, 0));
        let start = std::time::Instant::now();
        for _ in 0..5 {
            black_box(
                lib::base64_encode_limited(black_box(&data), &mode, capacity as i64).unwrap(),
            );
        }
        let encode_ns = start.elapsed().as_nanos();
        let start = std::time::Instant::now();
        for _ in 0..5 {
            black_box(
                lib::base64_decode_limited(black_box(&enc), &mode, data.len() as i64).unwrap(),
            );
        }
        let decode_ns = start.elapsed().as_nanos();
        println!("{padded}\t{capacity}\t{encode_ns}\t{decode_ns}");
    }
}
