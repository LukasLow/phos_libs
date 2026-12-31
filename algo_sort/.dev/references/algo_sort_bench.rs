// Standalone probe of the generated rlibs. Compile twice to keep allocation
// and comparison counters out of the timed executable.
use algo_sort as sort;
use data_list as list;
use std::io::Write;

#[cfg(counts)]
mod counts {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cmp::Ordering;
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static BYTES: AtomicUsize = AtomicUsize::new(0);
    static COMPARES: AtomicUsize = AtomicUsize::new(0);
    static EXPECT_IDS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static KEYS: AtomicUsize = AtomicUsize::new(0);

    struct Meter;
    #[global_allocator]
    static ALLOCATOR: Meter = Meter;
    // SAFETY: transparent delegation to System with the original layouts
    // and pointers. Counter updates cannot allocate.
    unsafe impl GlobalAlloc for Meter {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size(), Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn realloc(&self, p: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(size, Relaxed);
            unsafe { System.realloc(p, layout, size) }
        }
        unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
            unsafe { System.dealloc(p, layout) }
        }
    }

    // Neither items nor keys implement Clone or Copy.
    #[derive(Eq)]
    pub struct Value(pub i64);
    impl PartialEq for Value {
        fn eq(&self, rhs: &Self) -> bool {
            self.cmp(rhs) == Ordering::Equal
        }
    }
    impl Ord for Value {
        fn cmp(&self, rhs: &Self) -> Ordering {
            COMPARES.fetch_add(1, Relaxed);
            self.0.cmp(&rhs.0)
        }
    }
    impl PartialOrd for Value {
        fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
            Some(self.cmp(rhs))
        }
    }
    pub fn project(item: &Value, f: fn(i64) -> i64) -> Value {
        let index = KEYS.fetch_add(1, Relaxed);
        if EXPECT_IDS.load(Relaxed) {
            assert_eq!(item.0, index as i64);
        }
        Value(f(item.0))
    }
    // Natural ordering deliberately ignores the input position.
    pub fn check_stability() {
        struct Record(Value, usize);
        impl PartialEq for Record {
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }
        impl Eq for Record {}
        impl PartialOrd for Record {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }
        impl Ord for Record {
            fn cmp(&self, other: &Self) -> Ordering {
                self.0.cmp(&other.0)
            }
        }
        for sort in [
            super::sort::stable_sort::<Record>,
            super::sort::merge_sort::<Record>,
        ] {
            let mut rows: Vec<_> = (0..257).map(|i| Record(Value((i % 5) as i64), i)).collect();
            sort(&mut rows);
            let expected = (0..5).flat_map(|i| (i..257).step_by(5));
            assert!(rows.iter().map(|row| row.1).eq(expected));
        }
    }

    pub fn expect_ids(enabled: bool) {
        EXPECT_IDS.store(enabled, Relaxed);
    }

    pub fn counters() -> [usize; 4] {
        [&CALLS, &BYTES, &COMPARES, &KEYS].map(|v| v.swap(0, Relaxed))
    }
}
#[cfg(counts)]
use counts::*;
#[cfg(not(counts))]
type Value = i64;
#[cfg(not(counts))]
fn project(item: &Value, f: fn(i64) -> i64) -> Value {
    f(*item)
}

fn key(item: &Value) -> Value {
    project(item, |id| id % 23)
}

// K is the table capacity at length N. All inputs are unique IDs.
fn transition<const N: i64, const K: i64>(layout: &str) -> fn(&Value) -> Value {
    match layout {
        "below" => |v| project(v, |i| i % (K - 1)),
        "at" => |v| project(v, |i| i % K),
        "late" => |v| project(v, |i| if i == 0 { K } else { i % K }),
        "middle" => |v| project(v, |i| if i == N / 2 { -1 } else { i % K }),
        "early" => |v| project(v, |i| if i == N - 1 { K } else { i % K }),
        "cycle" => |v| project(v, |i| i % (K + 1)),
        "double" => |v| project(v, |i| (i * 40503 % 65537) % (2 * K)),
        _ => unreachable!(),
    }
}

fn projection(layout: &str, n: usize) -> fn(&Value) -> Value {
    match layout {
        "single" => |v| project(v, |id| i64::from(id == 16384)),
        "alternating" => |v| project(v, |id| id % 2),
        "single_tail" => |v| {
            project(v, |id| {
                if id == 32767 {
                    2
                } else {
                    i64::from(id == 16384)
                }
            })
        },
        "alternating_tail" => |v| project(v, |id| if id == 32767 { 2 } else { id % 2 }),
        "three" => |v| project(v, |id| (id * 40503 % 65537) % 3),
        "seven" => |v| project(v, |id| (id * 40503 % 65537) % 7),
        "many" => |v| project(v, |id| (id * 40503 % 65537) % 23),
        "boundary" => |v| project(v, |id| id % 128),
        "overflow" => |v| project(v, |id| if id == 0 { 128 } else { id % 128 }),
        "distinct" => |v| project(v, |id| id * 40503 % 65537),
        "expensive" => |v| {
            project(v, |mut id| {
                for _ in 0..32 {
                    id = (id * 48271 + 1) % 2147483647;
                }
                id % 23
            })
        },
        "descending" => |v| project(v, |id| -id),
        "mixed" => key,
        _ => match n {
            0 | 256 => transition::<256, 16>(layout),
            1023 => transition::<1023, 16>(layout),
            1024 => transition::<1024, 32>(layout),
            32768 => transition::<32768, 128>(layout),
            _ => unreachable!(),
        },
    }
}

// Alternative: use the same cached entries and permutation, but merge
// the entries stably by key using the generated Phos implementation.
fn cached_merge(data: &mut [Value], extract: fn(&Value) -> Value) {
    use sort::sort_by_key::{Ranked, key_less, original};
    let mut order = Vec::with_capacity(data.len());
    for (index, item) in data.iter().enumerate() {
        order.push(Ranked {
            key: extract(item),
            index: index as i64,
        });
    }
    sort::stable_sort_by(&mut order, key_less);
    sort::stable_sort_by::permute(data, &mut order, original);
}

fn apply(case: &str, extract: fn(&Value) -> Value, data: &mut Vec<Value>) {
    match case {
        "sort" => sort::sort(data),
        "list" => list::sort(data),
        "heap" => sort::heap_sort(data),
        "merge" => sort::merge_sort(data),
        "by" => sort::sort_by(data, |a, b| a > b),
        "project" => sort::stable_sort_by(data, |a, b| key(a) < key(b)),
        "key" => sort::sort_by_key(data, extract),
        "key_merge" => cached_merge(data, extract),
        "shuffle" => {
            sort::shuffle(data, 42).unwrap();
        }
        _ => unreachable!(),
    }
}

fn main() {
    #[cfg(counts)]
    check_stability();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let suite = std::env::args().nth(1);
    let fallback = suite.as_deref() == Some("fallback");
    let ids = fallback || suite.as_deref() == Some("groups");
    let transitions: &[(&str, &str)] = &[
        ("key", "below"),
        ("key", "at"),
        ("key", "late"),
        ("key", "middle"),
        ("key", "early"),
        ("key", "cycle"),
        ("key", "double"),
        ("key", "distinct"),
        ("key", "descending"),
    ];
    let cases: &[(&str, &str)] = if fallback {
        &[
            ("key", "single"),
            ("key", "alternating"),
            ("key", "single_tail"),
            ("key", "alternating_tail"),
            ("key", "three"),
            ("key", "seven"),
            ("key", "many"),
            ("key", "expensive"),
        ]
    } else if suite.as_deref() == Some("groups") {
        &[
            ("key", "single"),
            ("key_merge", "single"),
            ("key", "alternating"),
            ("key_merge", "alternating"),
            ("key", "single_tail"),
            ("key_merge", "single_tail"),
            ("key", "alternating_tail"),
            ("key_merge", "alternating_tail"),
            ("key", "three"),
            ("key_merge", "three"),
            ("key", "seven"),
            ("key_merge", "seven"),
            ("key", "many"),
            ("key_merge", "many"),
            ("key", "expensive"),
            ("key_merge", "expensive"),
            ("key", "boundary"),
            ("key_merge", "boundary"),
            ("key", "overflow"),
            ("key_merge", "overflow"),
            ("key", "distinct"),
            ("key_merge", "distinct"),
        ]
    } else if suite.as_deref() == Some("keys") {
        &[
            ("key", "single"),
            ("key_merge", "single"),
            ("key", "alternating"),
            ("key_merge", "alternating"),
            ("key", "expensive"),
            ("key_merge", "expensive"),
            ("key", "mixed"),
            ("key_merge", "mixed"),
        ]
    } else {
        &[
            ("sort", "mixed"),
            ("list", "mixed"),
            ("sort", "unique"),
            ("list", "unique"),
            ("sort", "duplicates"),
            ("list", "duplicates"),
            ("sort", "sorted"),
            ("list", "sorted"),
            ("sort", "reverse"),
            ("list", "reverse"),
            ("heap", "mixed"),
            ("merge", "mixed"),
            ("by", "mixed"),
            ("project", "mixed"),
            ("key", "mixed"),
            ("shuffle", "mixed"),
        ]
    };
    let sizes: &[i64] = if fallback {
        &[0, 256, 1023, 1024, 32768]
    } else {
        &[0, 256, 32768]
    };
    for &n in sizes {
        let mut selected = Vec::new();
        if fallback {
            if n == 0 {
                selected.push(("key", "late"));
            } else {
                selected.extend_from_slice(transitions);
            }
        }
        if !fallback || n == 32768 {
            selected.extend_from_slice(cases);
        }
        for (case, layout) in selected {
            let extract = if matches!(case, "key" | "key_merge") {
                projection(layout, n as usize)
            } else {
                key
            };
            let input: Vec<i64> = (0..n)
                .map(|i| match layout {
                    _ if ids => i,
                    "sorted" | "single" | "alternating" | "expensive" => i,
                    "reverse" => n - i,
                    "unique" => (i * 7919 + 17) % n,
                    "duplicates" => (i * 7919 + 17) % n % 11,
                    "mixed" => (i * 7919 + 17) % n % 1021,
                    _ => unreachable!(),
                })
                .collect();
            #[cfg(counts)]
            let result = {
                expect_ids(ids);
                let mut data: Vec<_> = input.iter().copied().map(Value).collect();
                counters();
                let original = data.as_ptr();
                apply(case, extract, &mut data);
                let [calls, bytes, comparisons, keys] = counters();
                if case == "sort" {
                    assert_eq!((calls, bytes), (0, 0), "{n} {layout}");
                }
                // Check the timed Int specialization, too. The non-Clone
                // comparison counter above can change algorithm selection.
                if matches!(case, "sort" | "list") {
                    let mut ints = input.clone();
                    let original = ints.as_ptr();
                    counters();
                    if case == "sort" {
                        sort::sort(&mut ints);
                    } else {
                        list::sort(&mut ints);
                    }
                    let [int_calls, int_bytes, ..] = counters();
                    assert_eq!(
                        (int_calls, int_bytes),
                        (calls, bytes),
                        "{case} {n} {layout}"
                    );
                    assert_eq!(ints.as_ptr(), original);
                    assert!(ints.into_iter().eq(data.iter().map(|v| v.0)));
                }
                if matches!(case, "key" | "key_merge") {
                    assert_eq!(keys, n as usize);
                    assert_eq!(data.as_ptr(), original);
                    if case == "key" && n >= 256 {
                        let current = std::env::args().nth(2).as_deref() == Some("current");
                        let ranked =
                            data.len() * std::mem::size_of::<sort::sort_by_key::Ranked<Value>>();
                        // Independently count the distinct keys after measuring.
                        expect_ids(false);
                        let projected: Vec<_> =
                            input.iter().map(|&id| extract(&Value(id)).0).collect();
                        let k = projected
                            .iter()
                            .collect::<std::collections::BTreeSet<_>>()
                            .len();
                        let use_heads = (current || fallback) && k > 2;
                        let heads = if use_heads {
                            1usize << (data.len().ilog2() / 2)
                        } else {
                            0
                        };
                        if current && k <= 2 {
                            // Inversion scan + classification + stable scatter.
                            assert!(comparisons <= 4 * data.len());
                        } else if k <= heads {
                            // Inversion scan + classification + binary head lookup.
                            assert!(comparisons <= (4 + k.ilog2() as usize) * data.len());
                        } else if current {
                            // Recover the length of the ungrouped prefix independently.
                            let mut seen = std::collections::BTreeSet::new();
                            let prefix = projected
                                .iter()
                                .rposition(|key| {
                                    seen.insert(*key);
                                    seen.len() > heads
                                })
                                .unwrap()
                                + 1;
                            let levels = prefix.next_power_of_two().ilog2() as usize;
                            // Scans, head lookup, prefix merges and final group merge.
                            let bound = (5 + heads.ilog2() as usize) * data.len()
                                + (levels + 2) * prefix
                                + heads;
                            assert!(
                                comparisons <= bound,
                                "{layout} {n}: {comparisons} > {bound}"
                            );
                        }
                        assert_eq!(
                            (calls, bytes),
                            (
                                1 + usize::from(use_heads),
                                ranked + heads * std::mem::size_of::<i64>()
                            ),
                            "{layout} {n}"
                        );
                    }
                }
                if case == "project" {
                    assert_eq!(keys, 2 * comparisons);
                }
                eprintln!("{n} {case} {layout} {calls} {bytes} {comparisons} {keys}");
                data.into_iter().map(|x| x.0).collect::<Vec<_>>()
            };
            #[cfg(not(counts))]
            let result = {
                let mut expected = input.clone();
                apply(case, extract, &mut expected);
                let reps = match n {
                    0 => 16384,
                    256 => 128,
                    1023 | 1024 => 32,
                    _ => 2,
                };
                let mut times = [0; 9];
                for elapsed in &mut times {
                    let mut batch = vec![input.clone(); reps];
                    let timer = std::time::Instant::now();
                    for data in &mut batch {
                        apply(case, extract, data);
                    }
                    *elapsed = timer.elapsed().as_nanos() / reps as u128;
                    assert!(batch.iter().all(|v| *v == expected));
                }
                times.sort_unstable();
                eprintln!("{n} {case} {layout} {} {} {}", times[0], times[4], times[8]);
                expected
            };
            for value in result {
                out.write_all(&value.to_le_bytes()).unwrap();
            }
        }
    }
}
