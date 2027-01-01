use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::{env, fs, time::Instant};

struct Allocator;
static CALLS: AtomicU64 = AtomicU64::new(0);
static REALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static LAST_POINTER: AtomicUsize = AtomicUsize::new(0);
static LAST_SIZE: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        LAST_POINTER.store(pointer as usize, Relaxed);
        LAST_SIZE.store(layout.size(), Relaxed);
        pointer
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc_zeroed(layout) };
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        LAST_POINTER.store(pointer as usize, Relaxed);
        LAST_SIZE.store(layout.size(), Relaxed);
        pointer
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let new_pointer = unsafe { System.realloc(pointer, layout, size) };
        CALLS.fetch_add(1, Relaxed);
        REALLOCATIONS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size as u64, Relaxed);
        LAST_POINTER.store(new_pointer as usize, Relaxed);
        LAST_SIZE.store(size, Relaxed);
        new_pointer
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;

fn counts() -> (u64, u64, u64) {
    (
        CALLS.load(Relaxed),
        REALLOCATIONS.load(Relaxed),
        BYTES.load(Relaxed),
    )
}
fn delta(before: (u64, u64, u64)) -> (u64, u64, u64) {
    let after = counts();
    (after.0 - before.0, after.1 - before.1, after.2 - before.2)
}
fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for byte in bytes {
        write!(out, "{byte:02x}").unwrap();
    }
    out
}
fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}
fn cases(path: &str) {
    for row in fs::read_to_string(path).unwrap().lines() {
        let (id, input) = row.split_once(',').unwrap();
        let text = String::from_utf8(unhex(input)).unwrap();
        match codec_encoding::base64_decode(&text) {
            Ok(bytes) => println!("{id}\tok\t{}", hex(&bytes)),
            Err(error) => println!("{id}\terr\t{error:?}"),
        }
    }
}
fn encode(data: &[u8]) -> String {
    codec_encoding::base64_encode(black_box(data)).unwrap()
}
fn decode(data: &String) -> Vec<u8> {
    codec_encoding::base64_decode(black_box(data)).unwrap()
}
fn main() {
    let args: Vec<_> = env::args().collect();
    if args[1] == "cases" {
        cases(&args[2]);
        return;
    }
    let raw = fs::read(&args[2]).unwrap();
    let encoded = fs::read_to_string(&args[3]).unwrap();
    let reps: u64 = args[4].parse().unwrap();
    let direction = &args[1];
    // This single-call witness is separate from the timed loop; output pointer,
    // capacity, allocator address and size match, with no realloc.
    let before = counts();
    let (ptr, capacity, len, witness_counts, retained) = if direction == "encode" {
        let output = encode(&raw);
        let counts = delta(before);
        let ptr = output.as_ptr() as usize;
        let capacity = output.capacity();
        let retained = counts.0 == 1
            && counts.1 == 0
            && ptr == LAST_POINTER.load(Relaxed)
            && capacity == LAST_SIZE.load(Relaxed);
        assert_eq!(output, encoded);
        (ptr, capacity, output.len(), counts, retained)
    } else {
        let output = decode(&encoded);
        let counts = delta(before);
        let ptr = output.as_ptr() as usize;
        let capacity = output.capacity();
        let retained = counts.0 == 1
            && counts.1 == 0
            && ptr == LAST_POINTER.load(Relaxed)
            && capacity == LAST_SIZE.load(Relaxed);
        assert_eq!(output, raw);
        (ptr, capacity, output.len(), counts, retained)
    };
    assert!(
        capacity == 0 && witness_counts == (0, 0, 0) || ptr != 0 && retained,
        "reservation not retained: {capacity} {witness_counts:?} {retained}"
    );
    let before = counts();
    let start = Instant::now();
    if direction == "encode" {
        for _ in 0..reps {
            black_box(encode(&raw));
        }
    } else {
        for _ in 0..reps {
            black_box(decode(&encoded));
        }
    }
    let elapsed = start.elapsed().as_nanos();
    let (allocs, reallocs, bytes) = delta(before);
    let hwm = fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|status| {
            status
                .lines()
                .find(|line| line.starts_with("VmHWM:"))
                .and_then(|line| line.split_whitespace().nth(1)?.parse::<u64>().ok())
        })
        .unwrap_or(0);
    println!(
        "{reps}\t{elapsed}\t{allocs}\t{bytes}\t{reallocs}\t{hwm}\t{len}\t{capacity}\t{}\t{}\t{}\t{}",
        witness_counts.0,
        witness_counts.1,
        witness_counts.2,
        u8::from(retained)
    );
}
