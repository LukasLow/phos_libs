// Optional scanner-only harness, actual Phos Prod rlib.
use format_json::validate_number;
// The paired allocation run now lives in matrix.py. Use the pinned
// historical source to reproduce the original CSV with its extra columns.
use std::hint::black_box;
use std::time::Instant;

fn main() {
    println!("bytes,iterations,ns_per_call");
    for (size, iterations) in [(1usize, 100000usize), (32, 50000), (8192, 2000)] {
        let token = "9".repeat(size);
        for _ in 0..3 {
            assert!(validate_number(black_box(&token), size as i64).is_ok());
        }
        let started = Instant::now();
        for _ in 0..iterations {
            assert!(black_box(validate_number(black_box(&token), size as i64)).is_ok());
        }
        let ns = started.elapsed().as_nanos() as f64 / iterations as f64;
        println!("{size},{iterations},{ns:.2}");
    }
}
