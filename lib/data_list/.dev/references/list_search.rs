// Standalone probe of the actual compiler-generated list rlib, no dependencies.
use data_list::{
    binary_search, contains, dedup, equal_range, index_of, is_sorted, last_index_of, max, min,
    reverse, sort,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cmp::Ordering;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};

struct CountingAllocator;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, new_size) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

static DROPS: AtomicU64 = AtomicU64::new(0);
static COMPARISONS: AtomicUsize = AtomicUsize::new(0);
// Deliberately neither Clone nor Copy. Key equivalence ignores identity.
#[derive(Debug)]
struct Tagged {
    key: i64,
    tag: u8,
}
impl PartialEq for Tagged {
    fn eq(&self, rhs: &Self) -> bool {
        self.key == rhs.key
    }
}
impl Eq for Tagged {}
impl Ord for Tagged {
    fn cmp(&self, rhs: &Self) -> Ordering {
        COMPARISONS.fetch_add(1, Relaxed);
        self.key.cmp(&rhs.key)
    }
}
impl PartialOrd for Tagged {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}
impl Drop for Tagged {
    fn drop(&mut self) {
        let mask = 1u64 << self.tag;
        assert_eq!(DROPS.fetch_or(mask, Relaxed) & mask, 0, "double drop");
    }
}
fn tags(items: &[Tagged]) -> Vec<u8> {
    items.iter().map(|x| x.tag).collect()
}

static CLONES: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug)]
struct CloneTracked {
    key: i64,
    tag: u8,
}
impl Clone for CloneTracked {
    fn clone(&self) -> Self {
        CLONES.fetch_add(1, Relaxed);
        Self {
            key: self.key,
            tag: self.tag,
        }
    }
}
impl PartialEq for CloneTracked {
    fn eq(&self, rhs: &Self) -> bool {
        self.key == rhs.key
    }
}
impl Eq for CloneTracked {}
impl Ord for CloneTracked {
    fn cmp(&self, rhs: &Self) -> Ordering {
        self.key.cmp(&rhs.key)
    }
}
impl PartialOrd for CloneTracked {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}

#[derive(Eq, PartialEq)]
struct KeyCount(i64);
impl Ord for KeyCount {
    fn cmp(&self, rhs: &Self) -> Ordering {
        COMPARISONS.fetch_add(1, Relaxed);
        self.0.cmp(&rhs.0)
    }
}
impl PartialOrd for KeyCount {
    fn partial_cmp(&self, rhs: &Self) -> Option<Ordering> {
        Some(self.cmp(rhs))
    }
}

fn main() {
    let mut items: Vec<_> = [2, 1, 2, 3, 1]
        .into_iter()
        .enumerate()
        .map(|(tag, key)| Tagged {
            key,
            tag: tag as u8,
        })
        .collect();
    let target = Tagged { key: 2, tag: 31 };
    let allocation_start = ALLOCS.load(Relaxed);
    assert!(contains(&items, &target));
    assert_eq!(index_of(&items, &target), Some(0));
    assert_eq!(last_index_of(&items, &target), Some(2));
    assert!(!is_sorted(&items));
    assert_eq!(ALLOCS.load(Relaxed), allocation_start);
    sort(&mut items);
    assert_eq!(tags(&items), [1, 4, 0, 2, 3]); // stable, keys 1,1,2,2,3
    assert_eq!(DROPS.load(Relaxed), 0); // sort transfers ownership, drops nothing
    let allocation_start = ALLOCS.load(Relaxed);
    assert_eq!(binary_search(&items, &target), Some(2));
    let bounds = equal_range(&items, &target);
    assert_eq!((bounds.lower, bounds.upper), (2, 4));
    assert!(is_sorted(&items));
    reverse(&mut items);
    reverse(&mut items);
    dedup(&mut items);
    assert_eq!(ALLOCS.load(Relaxed), allocation_start);
    assert_eq!(tags(&items), [1, 0, 3]); // retains first equivalent element
    assert_eq!(DROPS.load(Relaxed), (1 << 2) | (1 << 4));
    drop(items);
    assert_eq!(DROPS.load(Relaxed), 0b11111);
    drop(target);
    assert_eq!(DROPS.load(Relaxed), 0b11111 | (1 << 31));
    let values = [
        CloneTracked { key: 4, tag: 1 },
        CloneTracked { key: 1, tag: 2 },
        CloneTracked { key: 4, tag: 3 },
        CloneTracked { key: 1, tag: 4 },
    ];
    let allocation_start = ALLOCS.load(Relaxed);
    assert_eq!(min(&values).unwrap().tag, 2);
    assert_eq!(CLONES.load(Relaxed), 1);
    assert_eq!(max(&values).unwrap().tag, 1);
    assert_eq!(CLONES.load(Relaxed), 2);
    assert!(min::<CloneTracked>(&[]).is_none());
    assert!(max::<CloneTracked>(&[]).is_none());
    assert_eq!(CLONES.load(Relaxed), 2);
    assert_eq!(ALLOCS.load(Relaxed), allocation_start);
    // Actual comparator call count for binary search, not time.
    let large: Vec<_> = (0..131073i64).map(|i| KeyCount(i / 3)).collect();
    COMPARISONS.store(0, Relaxed);
    assert_eq!(binary_search(&large, &KeyCount(12345)), Some(37035));
    let binary_comparisons = COMPARISONS.load(Relaxed);
    assert!(binary_comparisons <= 19);
    COMPARISONS.store(0, Relaxed);
    let bounds = equal_range(&large, &KeyCount(12345));
    let range_comparisons = COMPARISONS.load(Relaxed);
    assert_eq!((bounds.lower, bounds.upper), (37035, 37038));
    assert!(range_comparisons <= 36);
    println!(
        "binary_search {binary_comparisons} comparisons, equal_range {range_comparisons} comparisons (131073 entries)"
    );
    println!(
        "stable order; nonclone drop mask 0x{:08x}; min/max clones {}; measured zero allocator requests in the selected calls",
        DROPS.load(Relaxed),
        CLONES.load(Relaxed)
    );
}
