// Standalone probe of the actual generated list rlib, no external dependencies.
use data_list::{
    ListShapeErr, all, any, chunk, count, filter, flatten, join, map, partition, reduce, windows,
    zip,
};
use std::alloc::{GlobalAlloc, Layout, System};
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
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        unsafe { System.realloc(pointer, layout, size) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

static DROPS: AtomicU64 = AtomicU64::new(0);
static CALLBACKS: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug)]
struct Handle(u8); // deliberately neither Clone nor Copy
impl Drop for Handle {
    fn drop(&mut self) {
        let mask = 1u64 << self.0;
        assert_eq!(DROPS.fetch_or(mask, Relaxed) & mask, 0, "double drop");
    }
}
fn odd(value: &Handle) -> bool {
    CALLBACKS.fetch_add(1, Relaxed);
    value.0 % 2 == 1
}
fn new_id(value: &Handle) -> Handle {
    CALLBACKS.fetch_add(1, Relaxed);
    Handle(value.0 + 25)
}
fn add(accumulator: &Handle, item: &i64) -> Handle {
    CALLBACKS.fetch_add(1, Relaxed);
    Handle(accumulator.0 + (*item as u8))
}
fn mask(ids: &[u8]) -> u64 {
    ids.iter().fold(0, |bits, id| bits | (1u64 << id))
}
fn assert_drop(ids: &[u8]) {
    assert_eq!(DROPS.load(Relaxed), mask(ids))
}

static CLONES: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug, PartialEq, Eq)]
struct Cloned(i64);
impl Clone for Cloned {
    fn clone(&self) -> Self {
        CLONES.fetch_add(1, Relaxed);
        Self(self.0)
    }
}

fn main() {
    let items = vec![Handle(0), Handle(1), Handle(2)];
    let allocation_start = ALLOCS.load(Relaxed);
    CALLBACKS.store(0, Relaxed);
    assert!(any(&items, odd));
    assert_eq!(CALLBACKS.load(Relaxed), 2);
    CALLBACKS.store(0, Relaxed);
    assert!(!all(&items, odd));
    assert_eq!(CALLBACKS.load(Relaxed), 1);
    CALLBACKS.store(0, Relaxed);
    assert_eq!(count(&items, odd), 1);
    assert_eq!(CALLBACKS.load(Relaxed), 3);
    assert!(!any::<Handle>(&[], odd));
    assert!(all::<Handle>(&[], odd));
    assert_eq!(count::<Handle>(&[], odd), 0);
    assert_eq!(ALLOCS.load(Relaxed), allocation_start);
    CALLBACKS.store(0, Relaxed);
    let mapped = map(&items, new_id);
    assert_eq!(CALLBACKS.load(Relaxed), 3);
    assert_eq!([mapped[0].0, mapped[1].0, mapped[2].0], [25, 26, 27]);
    assert_drop(&[]);
    drop(mapped);
    assert_drop(&[25, 26, 27]);
    CALLBACKS.store(0, Relaxed);
    let filtered = filter(items, odd);
    assert_eq!(CALLBACKS.load(Relaxed), 3);
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].0, 1);
    assert_drop(&[0, 2, 25, 26, 27]);
    drop(filtered);
    let groups = partition(vec![Handle(3), Handle(4), Handle(5)], odd);
    assert_eq!(
        [
            groups.accepted[0].0,
            groups.accepted[1].0,
            groups.rejected[0].0
        ],
        [3, 5, 4]
    );
    assert_drop(&[0, 1, 2, 25, 26, 27]);
    drop(groups);
    let pairs = zip(vec![Handle(6), Handle(7), Handle(8)], vec![Handle(9)]);
    assert_eq!([pairs[0].left.0, pairs[0].right.0], [6, 9]);
    assert_eq!(pairs.len(), 1);
    assert_drop(&[0, 1, 2, 3, 4, 5, 7, 8, 25, 26, 27]);
    drop(pairs);
    let pairs = zip(vec![Handle(10)], vec![Handle(11), Handle(12), Handle(13)]);
    assert_eq!([pairs[0].left.0, pairs[0].right.0], [10, 11]);
    assert_drop(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 13, 25, 26, 27]);
    drop(pairs);
    let groups = chunk(vec![Handle(14), Handle(15), Handle(16)], i64::MAX).unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].len(), 3);
    let flat = flatten(groups);
    assert_eq!([flat[0].0, flat[1].0, flat[2].0], [14, 15, 16]);
    drop(flat);
    assert!(matches!(
        chunk(vec![Handle(17)], 0),
        Err(ListShapeErr::InvalidSize)
    ));
    CALLBACKS.store(0, Relaxed);
    let folded = reduce(&[1, 2], Handle(18), add);
    assert_eq!(CALLBACKS.load(Relaxed), 2);
    assert_eq!(folded.0, 21);
    assert_drop(&[
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 25, 26, 27,
    ]);
    drop(folded);
    let empty_fold = reduce::<i64, Handle>(&[], Handle(22), add);
    assert_eq!(empty_fold.0, 22);
    assert_eq!(CALLBACKS.load(Relaxed), 2);
    drop(empty_fold);
    assert_drop(&[
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 25, 26, 27,
    ]);
    let no_pairs = zip(Vec::<Handle>::new(), vec![Handle(28)]);
    assert!(no_pairs.is_empty());
    let no_pairs = zip(vec![Handle(29)], Vec::<Handle>::new());
    assert!(no_pairs.is_empty());
    assert_drop(&[
        0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 21, 22, 25, 26, 27,
        28, 29,
    ]);

    let cells = [Cloned(1), Cloned(2), Cloned(3)];
    let allocation_start = ALLOCS.load(Relaxed);
    assert!(matches!(
        windows(&cells, 2, 3),
        Err(ListShapeErr::OutputLimit)
    ));
    assert!(matches!(
        windows(&cells, 0, i64::MAX),
        Err(ListShapeErr::InvalidSize)
    ));
    assert_eq!(ALLOCS.load(Relaxed), allocation_start);
    assert_eq!(CLONES.load(Relaxed), 0);
    let result = windows(&cells, 2, 4).unwrap();
    assert_eq!(result.len(), 2);
    assert_eq!(
        [
            result[0][0].0,
            result[0][1].0,
            result[1][0].0,
            result[1][1].0
        ],
        [1, 2, 2, 3]
    );
    assert_eq!(CLONES.load(Relaxed), 4);
    CLONES.store(0, Relaxed);
    let sep = [Cloned(9)];
    let pieces = vec![vec![Cloned(1)], vec![], vec![Cloned(2), Cloned(3)]];
    let allocation_start = ALLOCS.load(Relaxed);
    assert!(matches!(
        join(pieces, &sep, 4),
        Err(ListShapeErr::OutputLimit)
    ));
    assert_eq!(ALLOCS.load(Relaxed), allocation_start);
    assert_eq!(CLONES.load(Relaxed), 0);
    let result = join(
        vec![vec![Cloned(1)], vec![], vec![Cloned(2), Cloned(3)]],
        &sep,
        5,
    )
    .unwrap();
    assert_eq!(
        [
            result[0].0,
            result[1].0,
            result[2].0,
            result[3].0,
            result[4].0
        ],
        [1, 9, 9, 2, 3]
    );
    assert_eq!(CLONES.load(Relaxed), 2);
    println!(
        "callback counts and short-circuit exact; nonclone drop mask 0x{:08x}; window clones 4; join separator clones 2; rejected outputs and any/all/count zero allocator requests",
        DROPS.load(Relaxed)
    );
}
