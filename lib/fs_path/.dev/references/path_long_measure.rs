use fs_path::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::{hint::black_box, time::Instant};
struct Measure;
static CALLS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
static REALLOC: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Measure {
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
        REALLOC.fetch_add(1, Relaxed);
        BYTES.fetch_add(n as u64, Relaxed);
        unsafe { System.realloc(p, l, n) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static ALLOC: Measure = Measure;
fn sample<R>(label: &str, mut execute: impl FnMut() -> R, count: u64) {
    drop(black_box(execute()));
    let mut samples = [0u128; 5];
    let mut counts = (0, 0, 0);
    for elapsed in &mut samples {
        CALLS.store(0, Relaxed);
        BYTES.store(0, Relaxed);
        REALLOC.store(0, Relaxed);
        let now = Instant::now();
        for _ in 0..count {
            drop(black_box(execute()));
        }
        *elapsed = now.elapsed().as_nanos() / count as u128;
        counts = (
            CALLS.load(Relaxed) / count,
            REALLOC.load(Relaxed) / count,
            BYTES.load(Relaxed) / count,
        );
    }
    samples.sort_unstable();
    println!(
        "{}\t{}\t{}\t{}\t{}\t{}",
        label, count, counts.0, counts.1, counts.2, samples[2]
    );
}
fn main() {
    println!(
        "case\trepetitions\tallocs_per_op\treallocs_per_op\trequested_bytes_per_op\tmedian_ns_per_op"
    );
    for n in [64, 512, 4096] {
        let ordinary = (0..n)
            .map(|i| format!("dir{i:04}"))
            .collect::<Vec<_>>()
            .join("/");
        let unicode = (0..n)
            .map(|i| format!("文é{i:04}"))
            .collect::<Vec<_>>()
            .join("/");
        let cancel = "piece/.././".repeat(n);
        let relative_parent = "../".repeat(n);
        let rooted = format!("/{ordinary}");
        let prefix = rooted.rsplit_once('/').unwrap().0.to_owned();
        let divergent = format!("{prefix}/other");
        let windows = ordinary.replace('/', "\\");
        let flavor = PathFlavor::Posix;
        let win = PathFlavor::Windows;
        let count = (4096 / n).max(1) as u64 * 4;
        sample(
            &format!("parse-{n}"),
            || lexical_parse(black_box(&ordinary), &flavor).unwrap(),
            count,
        );
        sample(
            &format!("normalize-kept-{n}"),
            || lexical_normalize(black_box(&ordinary), &flavor).unwrap(),
            count,
        );
        sample(
            &format!("normalize-unicode-{n}"),
            || lexical_normalize(black_box(&unicode), &flavor).unwrap(),
            count,
        );
        sample(
            &format!("normalize-cancel-{n}"),
            || lexical_normalize(black_box(&cancel), &flavor).unwrap(),
            count,
        );
        sample(
            &format!("normalize-parents-{n}"),
            || lexical_normalize(black_box(&relative_parent), &flavor).unwrap(),
            count,
        );
        sample(
            &format!("relative-{n}"),
            || lexical_relative_to(black_box(&divergent), black_box(&rooted), &flavor).unwrap(),
            count,
        );
        sample(
            &format!("prefix-{n}"),
            || lexical_starts_with(black_box(&rooted), black_box(&prefix), &flavor).unwrap(),
            count,
        );
        sample(
            &format!("strip-{n}"),
            || lexical_strip_prefix(black_box(&rooted), black_box(&prefix), &flavor).unwrap(),
            count,
        );
        sample(
            &format!("safe-windows-{n}"),
            || lexical_safe_relative(black_box(&windows), &win).unwrap(),
            count,
        );
    }
}
