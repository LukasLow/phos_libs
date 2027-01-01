// Count separately from timing. All allocation operations forward the original
// pointer and layout to System without inspecting user memory.
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;
#[global_allocator]
static ALLOCATOR: Counting = Counting;
static CALLS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size(), Relaxed);
            PEAK.fetch_max(
                LIVE.fetch_add(layout.size(), Relaxed) + layout.size(),
                Relaxed,
            );
        }
        ptr
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }
}

pub fn live() -> usize {
    LIVE.load(Relaxed)
}

pub fn measure(depth: usize, polls: i64, count: usize, work: impl Fn()) {
    let baseline = live();
    PEAK.store(baseline, Relaxed);
    CALLS.store(0, Relaxed);
    BYTES.store(0, Relaxed);
    for _ in 0..count {
        work();
    }
    assert_eq!(live(), baseline);
    println!(
        "memory {depth} {polls} {} {} {}",
        CALLS.load(Relaxed) / count,
        BYTES.load(Relaxed) / count,
        PEAK.load(Relaxed) - baseline
    );
}
