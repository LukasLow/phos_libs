use text_scan::{Cursor, ScanErr, cursor, cursor_peek, cursor_position, cursor_read};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::{env, fs, time::Instant};
struct Allocator;
static CALLS: AtomicU64 = AtomicU64::new(0);
static REALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size() as u64, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size() as u64, Relaxed);
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        REALLOCATIONS.fetch_add(1, Relaxed);
        BYTES.fetch_add(n as u64, Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOCATOR: Allocator = Allocator;
fn counts() -> [u64; 3] {
    [
        CALLS.load(Relaxed),
        REALLOCATIONS.load(Relaxed),
        BYTES.load(Relaxed),
    ]
}
fn delta(before: [u64; 3]) -> [u64; 3] {
    let now = counts();
    [now[0] - before[0], now[1] - before[1], now[2] - before[2]]
}
fn reference(s: &str) -> (u64, usize, i64, i64, i64) {
    let (mut h, mut n, mut line, mut col) = (14695981039346656037_u64, 0, 1, 1);
    for c in s.chars() {
        h = h.wrapping_mul(1099511628211) ^ u64::from(c);
        n += 1;
        if c == '\n' {
            line += 1;
            col = 1
        } else {
            col += 1
        }
    }
    (h, n, s.len() as i64, line, col)
}
fn traverse(state: &mut Cursor, peek: bool) -> (u64, usize, i64, i64, i64) {
    let (mut hash, mut n) = (14695981039346656037_u64, 0);
    loop {
        let seen = if peek {
            cursor_peek(black_box(&*state))
        } else {
            None
        };
        match cursor_read(black_box(&mut *state)) {
            Ok(point) => {
                if peek {
                    assert_eq!(seen, Some(point));
                }
                hash = hash.wrapping_mul(1099511628211) ^ u64::from(point);
                n += 1
            }
            Err(ScanErr::EndOfInput(position)) => {
                assert_eq!(position, cursor_position(state));
                if peek {
                    assert_eq!(seen, None);
                }
                break;
            }
            Err(e) => panic!("unexpected {e:?}"),
        }
    }
    let pos = cursor_position(state);
    (hash, n, pos.byte_offset, pos.line, pos.column)
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let mode = &args[1];
    let data = fs::read_to_string(&args[2]).unwrap();
    let reps = args[3].parse::<u64>().unwrap();
    let expected = reference(&data);
    let b = counts();
    let mut witness = cursor(&data);
    let init = delta(b);
    let cap = witness.points.capacity();
    let ptr = witness.points.as_ptr();
    let b = counts();
    assert_eq!(traverse(&mut witness, true), expected);
    let read = delta(b);
    assert_eq!(read, [0, 0, 0]);
    assert_eq!(witness.points.as_ptr(), ptr);
    assert_eq!(witness.points.capacity(), cap);
    assert_eq!(witness.points.len(), expected.1);
    drop(witness);
    let (mut elapsed, mut totals) = (0u128, [0u64; 3]);
    if mode == "init" {
        let b = counts();
        let start = Instant::now();
        for _ in 0..reps {
            black_box(cursor(black_box(&data)));
        }
        elapsed = start.elapsed().as_nanos();
        totals = delta(b);
    } else {
        for _ in 0..reps {
            let mut state = cursor(&data);
            let before = counts();
            let start = Instant::now();
            let got = traverse(&mut state, mode == "peekread");
            elapsed += start.elapsed().as_nanos();
            let d = delta(before);
            for i in 0..3 {
                totals[i] += d[i];
            }
            assert_eq!(got, expected);
        }
    }
    let hwm = fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
        })
        .unwrap_or(0);
    println!(
        "{reps}\t{elapsed}\t{}\t{}\t{}\t{hwm}\t{}\t{}\t{}\t{}\t{}\t{cap}\t{}\t{}\t{}\t{}",
        totals[0],
        totals[1],
        totals[2],
        expected.0,
        expected.1,
        expected.2,
        expected.3,
        expected.4,
        init[0],
        init[1],
        init[2],
        1
    );
}
