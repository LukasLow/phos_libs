use format_yaml::{Kind, Node, Schema, encode, parse};
#[cfg(memory)]
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::{env, fs, time::Instant};

#[cfg(memory)]
struct Counter;
static CALLS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

#[cfg(memory)]
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(layout.size() as u64, Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size as u64, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[cfg(memory)]
#[global_allocator]
static COUNT: Counter = Counter;

fn measure<T: PartialEq>(name: &str, rounds: u64, mut run: impl FnMut() -> T, expected: &T) {
    assert!(&run() == expected);
    let calls = CALLS.load(Relaxed);
    let bytes = BYTES.load(Relaxed);
    let start = Instant::now();
    for _ in 0..rounds {
        black_box(run());
    }
    let elapsed = start.elapsed().as_nanos();
    let requests = CALLS.load(Relaxed) - calls;
    let allocated = BYTES.load(Relaxed) - bytes;
    assert!(&run() == expected);
    println!(
        "{name},{},{},{}",
        elapsed / u128::from(rounds),
        requests / rounds,
        allocated / rounds
    );
}

fn node(key: &str, kind: Kind, value: &str, children: Vec<Node>) -> Node {
    Node {
        key: key.into(),
        kind,
        value: value.into(),
        children,
    }
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let input = fs::read_to_string(&args[1]).unwrap();
    let canonical = fs::read_to_string(&args[2]).unwrap();
    let count: usize = args[3].parse().unwrap();
    let rounds = args[4].parse().unwrap();
    let rows = (0..count)
        .map(|i| {
            node(
                "",
                Kind::Mapping,
                "",
                vec![
                    node("active", Kind::Boolean, "true", vec![]),
                    node("image", Kind::String, "svc:1", vec![]),
                    node(
                        "ports",
                        Kind::Sequence,
                        "",
                        vec![
                            node("", Kind::Number, "80", vec![]),
                            node("", Kind::Number, "443", vec![]),
                        ],
                    ),
                    node("zone", Kind::String, &format!("z{i}"), vec![]),
                ],
            )
        })
        .collect();
    let expected = vec![node("", Kind::Sequence, "", rows)];
    measure(
        "parse",
        rounds,
        || parse(black_box(&input), &Schema::Json).unwrap(),
        &expected,
    );
    measure(
        "encode",
        rounds,
        || encode(black_box(&expected)).unwrap(),
        &canonical,
    );
}
