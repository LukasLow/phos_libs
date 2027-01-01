// Standalone probe of the actual compiler-generated list rlib.
// Compiled with rustc --extern; not a Cargo dependency or production module.
use data_list::{lower_bound, upper_bound};
use std::cmp::Ordering;
use std::sync::atomic::{AtomicUsize, Ordering as AtomicOrdering};

static COMPARISONS: AtomicUsize = AtomicUsize::new(0);

// Deliberately neither Clone nor Copy. The bounds must accept borrowed data.
#[derive(Eq, PartialEq)]
struct Counted(i64);

impl Ord for Counted {
    fn cmp(&self, other: &Self) -> Ordering {
        COMPARISONS.fetch_add(1, AtomicOrdering::Relaxed);
        self.0.cmp(&other.0)
    }
}

impl PartialOrd for Counted {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn main() {
    for size in [131_071_usize, 131_072, 131_073] {
        let max_comparisons = (usize::BITS - size.leading_zeros()) as usize;
        for (layout, zero_end, one_end) in [
            ("equal", 0, size),
            ("prefix", size - 2, size - 1),
            ("suffix", 1, 2),
            ("middle", 1, size - 1),
        ] {
            let mut items = Vec::with_capacity(size + 2);
            items.push(Counted(99));
            for index in 0..size {
                items.push(Counted(if index < zero_end {
                    0
                } else if index < one_end {
                    1
                } else {
                    2
                }));
            }
            items.push(Counted(-99));
            let view = &items[1..=size];
            for target in -1..=3 {
                let needle = Counted(target);
                COMPARISONS.store(0, AtomicOrdering::Relaxed);
                let lower = lower_bound(view, &needle);
                let lower_count = COMPARISONS.load(AtomicOrdering::Relaxed);
                COMPARISONS.store(0, AtomicOrdering::Relaxed);
                let upper = upper_bound(view, &needle);
                let upper_count = COMPARISONS.load(AtomicOrdering::Relaxed);
                let expected = match target {
                    -1 => (0, 0),
                    0 => (0, zero_end),
                    1 => (zero_end, one_end),
                    2 => (one_end, size),
                    3 => (size, size),
                    _ => unreachable!(),
                };
                assert_eq!((lower, upper), (expected.0 as i64, expected.1 as i64));
                assert!(lower_count <= max_comparisons);
                assert!(upper_count <= max_comparisons);
                assert_eq!(needle.0, target);
                println!("{size},{layout},{target},{lower},{upper},{lower_count},{upper_count}");
            }
            assert_eq!(items.len(), size + 2);
            assert_eq!(items[0].0, 99);
            assert_eq!(items[size + 1].0, -99);
        }
    }
}
