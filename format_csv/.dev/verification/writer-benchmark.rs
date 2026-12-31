use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::{hint::black_box, time::Instant};
struct Tracker;
static ALLOC: AtomicUsize = AtomicUsize::new(0);
static REALLOC: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Tracker {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOC.fetch_add(1, Relaxed);
        unsafe { System.alloc(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        REALLOC.fetch_add(1, Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static TRACK: Tracker = Tracker;
fn reset() {
    ALLOC.store(0, Relaxed);
    REALLOC.store(0, Relaxed);
}
fn counts() -> (usize, usize) {
    (ALLOC.load(Relaxed), REALLOC.load(Relaxed))
}
fn main() {
    let field = "ä🙂中e\u{301},\"\r\n".repeat(65536);
    let rows = vec![vec![field.clone()]];
    let options = format_csv::CsvWriteOptions {
        dialect: format_csv::CsvDialect {
            delimiter: 44,
            quote: 34,
        },
        limits: format_csv::CsvLimits {
            field_bytes: 2_000_000,
            record_bytes: 3_000_000,
            columns: 1,
            total_bytes: 3_000_000,
            records: 1,
        },
        quoting: format_csv::CsvQuoteMode::Minimal,
        line_ending: format_csv::CsvLineEnding::CrLf,
        spreadsheet: format_csv::CsvSpreadsheetMode::Preserve,
        expected_columns: 1,
    };
    let expected = format!("\"{}\"\r\n", field.replace('"', "\"\""));
    reset();
    let value = format_csv::write_all(&rows, &options);
    let count = counts();
    assert_eq!(count, (1, 0));
    assert_eq!(value.unwrap(), expected);
    let mut small = options.clone();
    small.limits.total_bytes = expected.len() as i64 - 1;
    reset();
    let rejected = format_csv::write_all(&rows, &small);
    let count = counts();
    assert!(rejected.is_err());
    assert_eq!(count, (0, 0));
    for _ in 0..3 {
        black_box(format_csv::write_all(black_box(&rows), black_box(&options)).unwrap());
    }
    let mut times = Vec::new();
    for _ in 0..7 {
        let start = Instant::now();
        let value = black_box(format_csv::write_all(black_box(&rows), black_box(&options)).unwrap());
        assert_eq!(value, expected);
        drop(value);
        times.push(start.elapsed().as_nanos());
    }
    println!(
        "field_bytes={} wire_bytes={} success_alloc=1 success_realloc=0 reject_alloc=0 reject_realloc=0 samples_ns={:?}",
        field.len(),
        expected.len(),
        times
    );
}
