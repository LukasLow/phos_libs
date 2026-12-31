// Actual Prod rlib allocation and deep-raw-tree borrow witness. No timing.
use format_json::{
    JsonMember, JsonValue, JsonWriteErr, JsonWriteLimits, JsonWriteOptions, stringify,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counted;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);
static REQUESTED: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counted {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        REQUESTED.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOCS.fetch_add(1, Relaxed);
        REQUESTED.fetch_add(layout.size(), Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        REALLOCS.fetch_add(1, Relaxed);
        REQUESTED.fetch_add(size, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOC: Counted = Counted;

fn limits(output: i64, nodes: i64, members: i64) -> JsonWriteLimits {
    JsonWriteLimits {
        max_output_bytes: output,
        max_depth: 128,
        max_nodes: nodes,
        max_members: members,
        max_string_bytes: 4096,
        max_number_bytes: 4096,
        max_name_bytes: 4096,
    }
}

fn member(name: &str, value: JsonValue) -> JsonMember {
    JsonMember {
        name: name.to_owned(),
        value,
    }
}

fn allocations() -> (usize, usize, usize) {
    (
        ALLOCS.load(Relaxed),
        REALLOCS.load(Relaxed),
        REQUESTED.load(Relaxed),
    )
}

fn main() {
    println!("items,sorted,output_bytes,allocations,reallocations,requested_bytes");
    for count in [1, 32, 512] {
        let values = (0..count)
            .map(|_| {
                JsonValue::Object(vec![
                    member("name", JsonValue::String("é".into())),
                    member("id", JsonValue::Number("9007199254740993".into())),
                    member("flag", JsonValue::Bool(true)),
                ])
            })
            .collect();
        let root = JsonValue::Array(values);
        for sorted in [false, true] {
            let item = if sorted {
                r#"{"flag":true,"id":9007199254740993,"name":"é"}"#
            } else {
                r#"{"name":"é","id":9007199254740993,"flag":true}"#
            };
            let expected = format!("[{}]", vec![item; count].join(","));
            let options = JsonWriteOptions {
                indent: 0,
                sort_keys: sorted,
            };
            let bound = limits(
                expected.len() as i64,
                (count * 4 + 1) as i64,
                count.max(3) as i64,
            );
            // Warm and check without measurement.
            assert_eq!(stringify(&root, &bound, &options).unwrap(), expected);
            let before = allocations();
            let output = stringify(&root, &bound, &options).unwrap();
            let after = allocations();
            assert_eq!(output, expected);
            println!(
                "{count},{sorted},{},{},{},{}",
                output.len(),
                after.0 - before.0,
                after.1 - before.1,
                after.2 - before.2
            );
        }
    }

    // Oversized raw string is allocated by the caller before measurement.
    // The writer's output cap must reject before any token/output allocation.
    let large = JsonValue::String("x".repeat(1024 * 1024));
    let mut tiny = limits(10, 1, 0);
    tiny.max_string_bytes = 1024 * 1024;
    let opts = JsonWriteOptions {
        indent: 0,
        sort_keys: false,
    };
    let before = allocations();
    assert!(matches!(
        stringify(&large, &tiny, &opts),
        Err(JsonWriteErr::OutputLimit(10))
    ));
    let after = allocations();
    assert_eq!(before, after);
    if let JsonValue::String(value) = &large {
        assert_eq!(value.len(), 1024 * 1024);
    } else {
        panic!("tree changed");
    }
    println!("over_budget_1MiB_string_0_allocs: PASS");

    // A very deep caller-owned tree is intentionally built/disposed without
    // recursive caller Drop. The writer only borrows it and must reject
    // at its hard depth boundary without clone or consumption.
    std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(|| {
            let mut root = JsonValue::Null;
            for _ in 0..16384 {
                root = JsonValue::Array(vec![root]);
            }
            let options = JsonWriteOptions {
                indent: 0,
                sort_keys: false,
            };
            let bound = limits(65536, 65536, 1);
            assert!(matches!(
                stringify(&root, &bound, &options),
                Err(JsonWriteErr::DepthLimit(129))
            ));
            // Consume/release only in the caller, iteratively, proving full tree
            // still exists. Do not rely on arbitrary nesting Drop safety.
            let mut count = 0;
            loop {
                match root {
                    JsonValue::Array(mut children) => {
                        assert_eq!(children.len(), 1);
                        root = children.pop().unwrap();
                        count += 1;
                    }
                    JsonValue::Null => break,
                    _ => panic!("tree changed"),
                }
            }
            assert_eq!(count, 16384);
        })
        .unwrap()
        .join()
        .unwrap();
    println!("deep_raw_borrow_16384_levels_128KiB_stack: PASS");
}
