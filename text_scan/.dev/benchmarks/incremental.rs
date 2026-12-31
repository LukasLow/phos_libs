use text_scan::{
    Utf8ChunkLineOutcome, Utf8ChunkOutcome, Utf8LineEnding, utf8_chunk_cursor,
    utf8_chunk_line_cursor, utf8_chunk_next, utf8_chunk_take_line,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::{env, fs, time::Instant};

struct Allocator;
static CALLS: AtomicU64 = AtomicU64::new(0);
static REALLOCATIONS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
// Separate build for high-water measurements. No extra atomic operations
// in the timing build. The harness is single-threaded.
#[cfg(peak)]
static LIVE: AtomicU64 = AtomicU64::new(0);
#[cfg(peak)]
static PEAK: AtomicU64 = AtomicU64::new(0);
#[cfg(peak)]
fn grow(bytes: usize) {
    let live = LIVE.fetch_add(bytes as u64, Relaxed) + bytes as u64;
    PEAK.fetch_max(live, Relaxed);
}

unsafe impl GlobalAlloc for Allocator {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size() as u64, Relaxed);
        #[cfg(peak)]
        grow(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size() as u64, Relaxed);
        #[cfg(peak)]
        grow(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        REALLOCATIONS.fetch_add(1, Relaxed);
        BYTES.fetch_add(n as u64, Relaxed);
        #[cfg(peak)]
        {
            LIVE.fetch_sub(l.size() as u64, Relaxed);
            grow(n);
        }
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        #[cfg(peak)]
        LIVE.fetch_sub(l.size() as u64, Relaxed);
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
const START: u64 = 14695981039346656037;
fn digest(hash: u64, begin: i64, end: i64, point: u64) -> u64 {
    hash.wrapping_mul(1099511628211)
        ^ begin as u64
        ^ (end as u64).rotate_left(21)
        ^ point.rotate_left(42)
}
fn reference_scalars(data: &str) -> (u64, usize, i64, i64) {
    let mut hash = START;
    let (mut count, mut line, mut col) = (0, 1, 1);
    for (offset, point) in data.char_indices() {
        hash = digest(
            hash,
            offset as i64,
            (offset + point.len_utf8()) as i64,
            point as u64,
        );
        count += 1;
        if point == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (hash, count, line, col)
}
fn reference_lines(data: &str) -> (u64, usize) {
    let mut begin = 0i64;
    let mut hash = START;
    let mut count = 0;
    for segment in data.split_inclusive('\n') {
        let (content, ending) = if let Some(value) = segment.strip_suffix("\r\n") {
            (value, 2)
        } else if let Some(value) = segment.strip_suffix('\n') {
            (value, 1)
        } else {
            (segment, 0)
        };
        hash = digest(hash, begin, begin + content.len() as i64, ending);
        count += 1;
        begin += segment.len() as i64;
    }
    (hash, count)
}
fn ending_code(ending: Utf8LineEnding) -> u64 {
    match ending {
        Utf8LineEnding::Lf => 1,
        Utf8LineEnding::CrLf => 2,
        Utf8LineEnding::Unterminated => 0,
    }
}
fn main() {
    let args: Vec<_> = env::args().collect();
    let data = fs::read_to_string(&args[1]).unwrap();
    let size: usize = args[2].parse().unwrap();
    let sample = &args[3];
    let limit = data.len() as i64;
    let pointer = data.as_ptr();
    let (scalar_hash, scalar_count, line, col) = reference_scalars(&data);
    let (line_hash, line_count) = reference_lines(&data);
    {
        let mut state = utf8_chunk_cursor(limit).unwrap();
        let mut hash = START;
        let mut count = 0;
        #[cfg(peak)]
        let baseline = LIVE.load(Relaxed);
        #[cfg(peak)]
        PEAK.store(baseline, Relaxed);
        let before = counts();
        let start = Instant::now();
        for chunk in data.as_bytes().chunks(size) {
            let mut offset = 0;
            while offset < chunk.len() {
                let next = utf8_chunk_next(&mut state, black_box(&chunk[offset..]), false).unwrap();
                assert!(next.consumed > 0);
                offset += next.consumed as usize;
                match next.outcome {
                    Utf8ChunkOutcome::Scalar(point, span, _) => {
                        hash = digest(hash, span.begin, span.end, u64::from(point));
                        count += 1;
                    }
                    Utf8ChunkOutcome::NeedInput => assert_eq!(offset, chunk.len()),
                    Utf8ChunkOutcome::EndOfInput => panic!("early EOF"),
                }
            }
        }
        let end = utf8_chunk_next(&mut state, &[], true).unwrap();
        assert!(matches!(end.outcome, Utf8ChunkOutcome::EndOfInput));
        let ns = start.elapsed().as_nanos();
        let d = delta(before);
        #[cfg(peak)]
        println!("peak,{}", PEAK.load(Relaxed) - baseline);
        assert_eq!(
            (hash, count, state.line, state.column),
            (scalar_hash, scalar_count, line, col)
        );
        assert_eq!(state.byte_offset, limit);
        assert_eq!(data.as_ptr(), pointer);
        println!(
            "{sample},scalar,{size},{ns},{},{},{},{hash},{count},{},{},{}",
            d[0], d[1], d[2], state.byte_offset, state.line, state.column
        );
    }
    {
        let mut state = utf8_chunk_line_cursor(limit, limit).unwrap();
        let mut hash = START;
        let mut count = 0;
        #[cfg(peak)]
        let baseline = LIVE.load(Relaxed);
        #[cfg(peak)]
        PEAK.store(baseline, Relaxed);
        let before = counts();
        let start = Instant::now();
        for chunk in data.as_bytes().chunks(size) {
            let mut offset = 0;
            while offset < chunk.len() {
                let next =
                    utf8_chunk_take_line(&mut state, black_box(&chunk[offset..]), false).unwrap();
                assert!(next.consumed > 0);
                offset += next.consumed as usize;
                match next.outcome {
                    Utf8ChunkLineOutcome::Line(span, ending) => {
                        hash = digest(hash, span.begin, span.end, ending_code(ending));
                        count += 1;
                    }
                    Utf8ChunkLineOutcome::NeedInput => assert_eq!(offset, chunk.len()),
                    Utf8ChunkLineOutcome::EndOfInput => panic!("early EOF"),
                }
            }
        }
        let mut done = false;
        for _ in 0..2 {
            match utf8_chunk_take_line(&mut state, &[], true).unwrap().outcome {
                Utf8ChunkLineOutcome::Line(span, ending) => {
                    hash = digest(hash, span.begin, span.end, ending_code(ending));
                    count += 1;
                }
                Utf8ChunkLineOutcome::EndOfInput => {
                    done = true;
                    break;
                }
                Utf8ChunkLineOutcome::NeedInput => panic!("need after final"),
            }
        }
        assert!(done);
        let ns = start.elapsed().as_nanos();
        let d = delta(before);
        #[cfg(peak)]
        println!("peak,{}", PEAK.load(Relaxed) - baseline);
        assert_eq!(
            (hash, count, state.input.line, state.input.column),
            (line_hash, line_count, line, col)
        );
        assert_eq!(state.input.byte_offset, limit);
        assert_eq!(data.as_ptr(), pointer);
        println!(
            "{sample},lines,{size},{ns},{},{},{},{hash},{count},{},{},{}",
            d[0], d[1], d[2], state.input.byte_offset, state.input.line, state.input.column
        );
    }
}
