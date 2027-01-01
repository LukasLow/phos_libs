// The same harness links against each revision's generated Prod map rlib.
use std::hint::black_box;
use std::time::Instant;

#[cfg(memory)]
mod allocations;

#[derive(Default)]
struct Cost {
    nanos: u64,
    count: u64,
    bytes: u64,
}

impl Cost {
    fn measure<T>(&mut self, work: impl FnOnce() -> T) -> T {
        #[cfg(memory)]
        let before = allocations::snapshot();
        let start = Instant::now();
        let result = black_box(work());
        self.nanos += start.elapsed().as_nanos() as u64;
        #[cfg(memory)]
        {
            let after = allocations::snapshot();
            self.count += after.0 - before.0;
            self.bytes += after.1 - before.1;
        }
        result
    }
}

#[derive(Default)]
struct Profile {
    build: Cost,
    lookup: Cost,
    changes: Cost,
    clone: Cost,
    merge: Cost,
    materialize: Cost,
    remove: Cost,
    total: Cost,
}

fn lookup(paths: &[String], get: impl Fn(&String) -> Option<i64>) -> i64 {
    let mut total = 0;
    for i in 0..paths.len() * 3 {
        let at = i * 137 % paths.len();
        let value = get(&paths[at]).unwrap();
        assert_eq!(value, at as i64);
        total += value;
    }
    total
}

struct Input {
    paths: Vec<String>,
    changed: Vec<usize>,
    expected: Vec<i64>,
    base: usize,
}

impl Input {
    fn new(n: usize, shape: &str) -> Self {
        let added = match shape {
            "one" => 1,
            "sparse" => n.div_ceil(256),
            "disjoint" => n,
            "replace" => 0,
            _ => panic!("unknown shape"),
        };
        let paths = (0..n + added)
            .map(|i| format!("src/pkg{}/module{i}.hl", i % 53))
            .collect();
        let mut changed: Vec<_> = match shape {
            "replace" => (0..n).step_by(4).collect(),
            "sparse" => (0..n).step_by(256).collect(),
            _ => vec![],
        };
        changed.extend(n..n + added);
        let mut expected: Vec<_> = (0..(n + added) as i64).collect();
        for &i in &changed {
            expected[i] = -(i as i64) - 1;
        }
        Self {
            paths,
            changed,
            expected,
            base: n,
        }
    }
}

fn run(profile: &mut Profile, mode: &str, input: &Input, verify: bool) -> i64 {
    let n = input.base;
    let paths = &input.paths[..n];
    profile.total.measure(|| {
        if mode == "dense" {
            let table = profile.build.measure(|| {
                let mut table = data_map::hash_map(data_map::string_hash, data_map::string_equal, 7, 75).unwrap();
                data_map::reserve(&mut table, n as i64, false).unwrap();
                for (i, key) in paths.iter().enumerate() {
                    assert!(data_map::hash_insert(&mut table, key.clone(), i as i64).unwrap());
                }
                table
            });
            return profile
                .lookup
                .measure(|| lookup(paths, |key| data_map::hash_get(&table, key)));
        }

        let table = profile.build.measure(|| {
            let mut table = data_map::new_string_table();
            for (i, key) in paths.iter().enumerate() {
                if mode == "legacy" {
                    data_map::insert(&mut table, key.clone(), i as i64);
                } else {
                    data_map::put(&mut table, key.clone(), i as i64);
                }
            }
            table
        });
        if mode == "tree" || mode == "legacy" {
            return profile
                .lookup
                .measure(|| lookup(paths, |key| data_map::get(&table, key)));
        }

        let changes = profile.changes.measure(|| {
            let mut changes = data_map::new_string_table();
            for &i in &input.changed {
                data_map::insert(&mut changes, input.paths[i].clone(), -(i as i64) - 1);
            }
            changes
        });
        let mut view = profile.materialize.measure(|| {
            #[cfg(current)]
            if mode == "fused" {
                return data_map::overlay(&table, changes);
            }
            assert_eq!(mode, "overlay");
            let mut copy = profile.clone.measure(|| data_map::clone(&table));
            profile
                .merge
                .measure(|| data_map::merge(&mut copy, changes, data_map::Conflict::Replace));
            copy
        });
        if verify {
            assert_eq!(view.len(), input.paths.len());
            assert!(view.keys().is_sorted());
            for (i, key) in paths.iter().enumerate() {
                assert_eq!(table.get(key), Some(&(i as i64)));
            }
        }
        let sum = profile.remove.measure(|| {
            let mut total = 0;
            for (i, key) in input.paths.iter().enumerate() {
                let value = data_map::remove(&mut view, key).unwrap();
                assert_eq!(value, input.expected[i]);
                total += value;
            }
            assert_eq!(data_map::len(&view), 0);
            total
        });
        black_box(table);
        sum
    })
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let (mode, shape) = args[1].split_once('/').unwrap_or((&args[1], "replace"));
    let n: usize = args[2].parse().unwrap();
    let repeats: u64 = args[3].parse().unwrap();
    let input = Input::new(n, shape);
    let paths = &input.paths;
    if mode == "chains" {
        let mut table = data_map::hash_map(data_map::string_hash, data_map::string_equal, 7, 75).unwrap();
        data_map::reserve(&mut table, n as i64, false).unwrap();
        for (i, key) in paths.iter().enumerate() {
            assert!(data_map::hash_insert(&mut table, key.clone(), i as i64).unwrap());
        }
        let stats = data_map::statistics(&table);
        // Every stored key is queried three times. Within a chain of length
        // d, one full pass makes exactly 1 + ... + d key comparisons.
        let comparisons: usize = stats
            .histogram
            .iter()
            .enumerate()
            .map(|(d, &buckets)| buckets as usize * d * (d + 1) / 2)
            .sum();
        println!(
            "{} {} {}",
            stats.collisions,
            stats.histogram.len() - 1,
            3 * comparisons
        );
        return;
    }
    let expected = run(&mut Profile::default(), mode, &input, true);
    let mut p = Profile::default();
    for _ in 0..repeats {
        assert_eq!(run(&mut p, mode, black_box(&input), false), expected);
    }
    println!("{expected}");
    for (name, cost) in [
        ("build", p.build),
        ("lookup", p.lookup),
        ("changes", p.changes),
        ("clone", p.clone),
        ("merge", p.merge),
        ("materialize", p.materialize),
        ("remove", p.remove),
        ("total", p.total),
    ] {
        println!(
            "{} {} {} {}",
            name,
            cost.nanos / repeats,
            cost.count / repeats,
            cost.bytes / repeats
        );
    }
}
