// Feed identical, precomputed input pairs to both revisions of the real module.
#[cfg(count)]
mod allocation;
use fs_path::*;
use std::hint::black_box;
use std::io::{self, BufRead};
use std::time::Instant;

fn measure<T>(mut call: impl FnMut() -> T, n: u64, verify: impl Fn(T)) {
    verify(call());
    #[cfg(count)]
    let before = allocation::counts();
    let start = Instant::now();
    for _ in 0..n {
        drop(black_box(call()));
    }
    let ns = start.elapsed().as_nanos() / u128::from(n);
    #[cfg(count)]
    {
        let [alloc, _, bytes] = allocation::delta(before);
        println!("{},{}", alloc / n, bytes / n);
        let _ = ns;
    }
    #[cfg(not(count))]
    println!("{ns}");
}

fn main() {
    for line in io::stdin().lock().lines() {
        let row = line.unwrap();
        let fields: Vec<_> = row.split('\t').collect();
        let (op, a, b, expected, n) = (
            fields[0],
            fields[1].to_owned(),
            fields[2].to_owned(),
            fields[3],
            fields[4].parse().unwrap(),
        );
        let flavor = if op == "windows" || op.starts_with("win-") {
            PathFlavor::Windows
        } else {
            PathFlavor::Posix
        };
        let check = |parts: PathParts| {
            assert!(matches!(parts.root, PathRoot::Relative));
            assert!(!parts.trailing_separator);
            assert!(
                parts
                    .components
                    .iter()
                    .map(String::as_str)
                    .eq(expected.split('/').filter(|p| !p.is_empty()))
            );
        };
        match op {
            "prefix" | "win-prefix" => measure(
                || lexical_starts_with(black_box(&a), black_box(&b), &flavor).unwrap(),
                n,
                |v| assert_eq!(v.to_string(), expected),
            ),
            "strip" | "win-strip" => measure(
                || lexical_strip_prefix(black_box(&a), black_box(&b), &flavor).unwrap(),
                n,
                check,
            ),
            "join" => measure(
                || lexical_join(black_box(&a), black_box(&b), &flavor).unwrap(),
                n,
                check,
            ),
            "relative" => measure(
                || lexical_relative_to(black_box(&a), black_box(&b), &flavor).unwrap(),
                n,
                check,
            ),
            "normalize" => measure(
                || lexical_normalize(black_box(&a), &flavor).unwrap(),
                n,
                check,
            ),
            "windows" => measure(
                || lexical_safe_relative(black_box(&a), &flavor).unwrap(),
                n,
                check,
            ),
            "invalid" => measure(
                || lexical_parse(black_box(&a), &flavor),
                n,
                |v| assert!(matches!(v, Err(PathErr::Nul(i)) if i.to_string()==expected)),
            ),
            _ => panic!("unknown operation"),
        }
    }
}
