use text_scan::{
    Utf8Line, Utf8LineEnding, utf8_ascii_whitespace, utf8_cursor, utf8_eof, utf8_skip_whitespace,
    utf8_take_line, utf8_take_while,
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
fn whitespace(point: u32) -> bool {
    matches!(point, 9..=13 | 32)
}
fn non_whitespace(point: u32) -> bool {
    !whitespace(point)
}
fn digest(hash: u64, begin: usize, end: usize, ending: u64) -> u64 {
    hash.wrapping_mul(1099511628211)
        ^ begin as u64
        ^ (end as u64).rotate_left(21)
        ^ ending.rotate_left(42)
}
fn reference_tokens(data: &str) -> (u64, usize) {
    let mut hash = 14695981039346656037;
    let mut count = 0;
    let mut start = None;
    for (offset, point) in data.char_indices() {
        if whitespace(u32::from(point)) {
            if let Some(begin) = start.take() {
                hash = digest(hash, begin, offset, 0);
                count += 1;
            }
        } else if start.is_none() {
            start = Some(offset);
        }
    }
    if let Some(begin) = start {
        hash = digest(hash, begin, data.len(), 0);
        count += 1;
    }
    (hash, count)
}
fn reference_lines(data: &str) -> (u64, usize) {
    let mut begin = 0;
    let mut hash = 14695981039346656037;
    let mut count = 0;
    for segment in data.split_inclusive('\n') {
        let (content, ending) = if let Some(value) = segment.strip_suffix("\r\n") {
            (value, 2)
        } else if let Some(value) = segment.strip_suffix('\n') {
            (value, 1)
        } else {
            (segment, 0)
        };
        hash = digest(hash, begin, begin + content.len(), ending);
        count += 1;
        begin += segment.len();
    }
    (hash, count)
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let data = fs::read_to_string(&args[1]).unwrap();
    let pointer = data.as_ptr();
    let limit = data.len() as i64;
    let sample = &args[2];
    let refs = [reference_tokens(&data), reference_lines(&data)];
    for (index, mode) in ["tokens", "lines"].into_iter().enumerate() {
        let mut state = utf8_cursor();
        let mut hash = 14695981039346656037;
        let mut count = 0;
        let b = counts();
        let start = Instant::now();
        if mode == "tokens" {
            while !utf8_eof(&data, &state).unwrap() {
                utf8_skip_whitespace(black_box(&data), &mut state, limit).unwrap();
                if utf8_eof(&data, &state).unwrap() {
                    break;
                }
                let span =
                    utf8_take_while(black_box(&data), &mut state, non_whitespace, limit).unwrap();
                assert!(span.begin < span.end);
                hash = digest(hash, span.begin as usize, span.end as usize, 0);
                count += 1;
            }
        } else {
            while let Utf8Line::Line(content, ending) =
                utf8_take_line(black_box(&data), &mut state, limit).unwrap()
            {
                let code = match ending {
                    Utf8LineEnding::Lf => 1,
                    Utf8LineEnding::CrLf => 2,
                    Utf8LineEnding::Unterminated => 0,
                };
                hash = digest(hash, content.begin as usize, content.end as usize, code);
                count += 1;
            }
        }
        let ns = start.elapsed().as_nanos();
        let d = delta(b);
        assert_eq!((hash, count), refs[index]);
        assert_eq!(data.as_ptr(), pointer);
        assert_eq!(state.byte_offset, limit);
        println!(
            "{sample},{mode},{ns},{},{},{},{hash},{count},{},{},{}",
            d[0], d[1], d[2], state.byte_offset, state.line, state.column
        );
    }
    assert!(utf8_ascii_whitespace(11));
}
