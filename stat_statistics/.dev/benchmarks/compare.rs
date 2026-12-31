// Standalone caller of the compiler's actual dev/prod stats rlib.
use stat_statistics as stats;
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Count;
static CALLS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

fn record(size: usize) {
    CALLS.fetch_add(1, Relaxed);
    BYTES.fetch_add(size as u64, Relaxed);
}

// SAFETY: forward all pointers, sizes and layouts unchanged to System.
unsafe impl GlobalAlloc for Count {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        record(layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        record(size);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOC: Count = Count;

fn bench(name: &str, n: usize, reps: u64, operation: impl Fn() -> f64) {
    let calls = CALLS.load(Relaxed);
    let bytes = BYTES.load(Relaxed);
    let expected = black_box(operation());
    let calls = CALLS.load(Relaxed) - calls;
    let bytes = BYTES.load(Relaxed) - bytes;
    for _ in 0..7 {
        let start = Instant::now();
        let mut digest = 0.0;
        for _ in 0..reps {
            digest += black_box(operation());
        }
        let ns = start.elapsed().as_nanos();
        assert!((digest / reps as f64 - expected).abs() <= 1e-10 * expected.abs().max(1.0));
        println!("{name} {n} {reps} {ns} {calls} {bytes} {expected:.17e}");
    }
}

#[cfg(not(revision))]
fn online(xs: &[f64]) -> stats::Accumulator {
    let mut state = stats::accumulator();
    for &value in xs {
        stats::push(&mut state, value).unwrap();
    }
    state
}

#[cfg(revision)]
fn windows(previous: bool) {
    for n in [256, 512, 1024, 2048] {
        let mut widths = vec![n / 2];
        if n == 2048 {
            widths.extend([4, 16, 64, 256, 512]);
        }
        for width in widths {
            for (name, unit) in [("overflow", 2f64.powi(1023)), ("control", 1.)] {
                if name == "control" && (n != 2048 || (width != 4 && width != n / 2)) {
                    continue;
                }
                let xs: Vec<_> = (0..n)
                    .map(|i| if i % 2 == 0 { unit } else { unit * 0.5 })
                    .collect();
                let reps = if previous && name == "overflow" {
                    1
                } else {
                    32
                };
                bench(&format!("{name}-{width}"), n, reps, || {
                    let result = stats::moving_mean(black_box(&xs), width as i64).unwrap();
                    assert_eq!(result.len(), n - width + 1);
                    result.iter().map(|value| value / unit).sum()
                });
            }
        }
    }
}

#[cfg(revision)]
fn main() {
    if std::env::args().nth(1).as_deref() == Some("windows") {
        windows(std::env::args().nth(2).unwrap().starts_with("previous"));
        return;
    }
    let dist = stats::NormalDist {
        mean: 0.,
        stddev: 1.,
    };
    for (name, probabilities) in [
        (
            "central",
            [0.125, 0.25, 0.3125, 0.375, 0.4375, 0.5625, 0.625, 0.75],
        ),
        (
            "tails",
            [6, 9, 12, 16, 20, 32, 45, 52].map(|k| 2f64.powi(-k)),
        ),
    ] {
        bench(name, probabilities.len(), 100, || {
            probabilities
                .iter()
                .map(|&p| stats::inv_cdf(&dist, black_box(p)).unwrap())
                .sum()
        });
    }
    for n in [128, 32768] {
        let xs: Vec<_> = (0..n).map(|i| (i * 73 % 997) as f64 + 1e12).collect();
        let ys: Vec<_> = (0..n).map(|i| (1 + i % 5) as f64).collect();
        let reps = 131072 / n as u64;
        bench("weighted-stable", n, reps, || {
            let result = stats::weighted(black_box(&xs), &ys).unwrap();
            (result.mean - 1e12) + result.population_variance + result.sample_variance.unwrap()
        });
        bench("pearson-stable", n, reps, || {
            stats::correlation(black_box(&xs), &ys).unwrap()
        });
        for width in [3, n / 2] {
            bench(
                if width == 3 { "width-3" } else { "half-width" },
                n,
                reps,
                || {
                    stats::moving_mean(black_box(&xs), width as i64)
                        .unwrap()
                        .iter()
                        .map(|v| v - 1e12)
                        .sum()
                },
            );
        }
    }
}

#[cfg(not(revision))]
fn main() {
    for n in [0, 128, 32768] {
        let xs: Vec<_> = (0..n)
            .map(|i| ((i * 73 + 19) % 997) as f64 - 500.0)
            .collect();
        #[cfg(not(previous))]
        let ys: Vec<_> = (0..n).map(|i| (1 + i % 5) as f64).collect();
        let reps = if n == 0 { 10000 } else { 131072 / n as u64 };
        bench("batch", n, reps, || {
            stats::summarize(black_box(&xs)).map_or(-1., |s| s.mean + s.sample_variance.unwrap())
        });
        bench("online", n, reps, || {
            stats::finish(&online(black_box(&xs)))
                .map_or(-1., |s| s.mean + s.sample_variance.unwrap())
        });
        #[cfg(not(previous))]
        {
            let left = online(&xs[..n / 2]);
            let right = online(&xs[n / 2..]);
            bench("merge", n, 20000, || {
                let state = stats::merge(black_box(&left), black_box(&right)).unwrap();
                state.sample_variance + state.direct_sum + state.correction
            });
            bench("weighted", n, reps, || {
                stats::weighted(black_box(&xs), &ys).map_or(-1., |s| {
                    s.mean + s.population_variance + s.sample_variance.unwrap()
                })
            });
            bench("median", n, reps, || {
                stats::median(black_box(&xs)).unwrap_or(-1.)
            });
            bench("quartiles", n, reps, || {
                stats::quartiles(black_box(&xs)).map_or(-1., |s| s.median + s.iqr)
            });
            bench("modes", n, reps, || {
                stats::modes(black_box(&xs)).map_or(-1., |v| v.iter().sum())
            });
            bench("variance", n, reps, || {
                stats::variance(black_box(&xs), None, 1).unwrap_or(-1.)
            });
            bench("regression", n, reps, || {
                stats::linear_regression(black_box(&xs), &ys)
                    .map_or(-1., |line| line.slope + line.intercept)
            });
            bench("pearson", n, reps, || {
                stats::correlation(black_box(&xs), &ys).unwrap_or(-2.)
            });
            bench("histogram", n, reps, || {
                stats::histogram(black_box(&xs), &[-250., 0., 250.])
                    .unwrap()
                    .iter()
                    .enumerate()
                    .map(|(i, c)| (i as i64 * c) as f64)
                    .sum()
            });
            bench("rolling", n, reps, || {
                stats::moving_mean(black_box(&xs), 16).map_or(-1., |v| v.iter().sum())
            });
        }
    }
    #[cfg(not(previous))]
    {
        let dist = stats::NormalDist {
            mean: 0.,
            stddev: 1.,
        };
        bench("pdf", 1, 2000, || {
            stats::pdf(&dist, black_box(1.25)).unwrap()
        });
        bench("cdf", 1, 2000, || {
            stats::cdf(&dist, black_box(1.25)).unwrap()
        });
        let uniforms = [0.001, 0.1, 0.25, 0.5, 0.95];
        bench("samples", uniforms.len(), 100, || {
            stats::samples(&dist, black_box(&uniforms))
                .unwrap()
                .iter()
                .sum()
        });
        bench("inverse", 1, 200, || {
            stats::inv_cdf(&dist, black_box(0.9)).unwrap()
        });
    }
}
