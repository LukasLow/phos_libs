use text_scan::{
    Utf8Err, utf8_copy_span, utf8_cursor, utf8_mark, utf8_next, utf8_peek, utf8_position,
    utf8_reset, utf8_span, utf8_starts_with,
};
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
fn main() {
    let args: Vec<_> = env::args().collect();
    let data = fs::read_to_string(&args[1]).unwrap();
    let expected = reference(&data);
    let sample = &args[2];
    let begin = counts();
    let start = Instant::now();
    let state = black_box(utf8_cursor());
    let init_ns = start.elapsed().as_nanos();
    assert_eq!(delta(begin), [0, 0, 0]);
    assert_eq!(std::mem::size_of_val(&state), 24);
    let pointer = data.as_ptr();
    #[cfg(check_context)]
    {
        use text_scan::{Utf8Span, utf8_context, utf8_error_context, utf8_span_equals};
        let all = Utf8Span {
            begin: 0,
            end: data.len() as i64,
        };
        let b = counts();
        assert!(utf8_span_equals(&data, &all, black_box(&data)).unwrap());
        let shown = utf8_context(&data, &all, 64).unwrap();
        assert!(shown.excerpt.end <= 64 && data.is_char_boundary(shown.excerpt.end as usize));
        let first = utf8_error_context(&data, &utf8_mark(&state), 4).unwrap();
        assert_eq!(
            first.focus.end,
            data.chars().next().map_or(0, char::len_utf8) as i64
        );
        assert_eq!(delta(b), [0, 0, 0]);
    }
    for mode in ["next", "peek_next", "mark_span", "prefix"] {
        let pattern = String::new();
        let mut state = utf8_cursor();
        let (mut h, mut n) = (14695981039346656037_u64, 0usize);
        let b = counts();
        let start = Instant::now();
        loop {
            let mark = utf8_mark(&state);
            let peek = if mode == "peek_next" {
                Some(utf8_peek(&data, &state))
            } else {
                None
            };
            if mode == "prefix" {
                assert!(utf8_starts_with(&data, &state, &pattern).unwrap());
            }
            match utf8_next(black_box(&data), black_box(&mut state)) {
                Ok(point) => {
                    if let Some(value) = peek {
                        assert_eq!(value.unwrap(), point);
                    }
                    if mode == "mark_span" {
                        let span = utf8_span(&data, &state, &mark).unwrap();
                        assert!(span.begin < span.end && span.end == state.byte_offset);
                        black_box(span);
                    }
                    h = h.wrapping_mul(1099511628211) ^ u64::from(point);
                    n += 1;
                }
                Err(Utf8Err::EndOfInput(pos)) => {
                    assert_eq!(pos, utf8_position(&state));
                    break;
                }
                Err(other) => panic!("unexpected {other:?}"),
            }
        }
        let ns = start.elapsed().as_nanos();
        let d = delta(b);
        assert_eq!(d, [0, 0, 0]);
        assert_eq!(pointer, data.as_ptr());
        let mark = utf8_mark(&state);
        assert_eq!((h, n, mark.byte_offset, mark.line, mark.column), expected);
        println!(
            "{sample},{mode},{ns},{},{},{},{h},{n},{},{},{},{}",
            d[0], d[1], d[2], mark.byte_offset, mark.line, mark.column, init_ns
        );
        if mode == "next" {
            let initial = utf8_mark(&utf8_cursor());
            let b = counts();
            let start = Instant::now();
            for _ in 0..16 {
                assert!(utf8_reset(&data, &mut state, black_box(&initial)).unwrap());
                assert!(utf8_reset(&data, &mut state, black_box(&mark)).unwrap());
            }
            let ns = start.elapsed().as_nanos();
            assert_eq!(delta(b), [0, 0, 0]);
            println!(
                "{sample},reset_16_end_and_start,{ns},0,0,0,{h},{n},{},{},{},{}",
                mark.byte_offset, mark.line, mark.column, init_ns
            );
            let mut first = utf8_cursor();
            let initial = utf8_mark(&first);
            if utf8_next(&data, &mut first).is_ok() {
                let span = utf8_span(&data, &first, &initial).unwrap();
                let b = counts();
                let copy = utf8_copy_span(&data, &span).unwrap();
                let d = delta(b);
                assert_eq!(copy, data[..span.end as usize]);
                assert_eq!(d, [1, 0, span.end as u64]);
            }
        }
    }
}
