use net_ip::{IpAddr, address_text, parse_ip, parse_ipv6};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::net::IpAddr as RustAddr;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

struct Count;
static CALLS: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);
unsafe impl GlobalAlloc for Count {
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
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size as u64, Relaxed);
        unsafe { System.realloc(pointer, layout, size) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { System.dealloc(pointer, layout) }
    }
}
#[global_allocator]
static ALLOC: Count = Count;

fn hel_digest(addr: IpAddr) -> u64 {
    match addr {
        IpAddr::Ipv4(v4) => 4 + u64::from(v4.first) + u64::from(v4.fourth),
        IpAddr::Ipv6(v6) => 16 + u64::from(v6.first) + u64::from(v6.eighth),
    }
}
fn rust_digest(addr: RustAddr) -> u64 {
    match addr {
        RustAddr::V4(v4) => 4 + u64::from(v4.octets()[0]) + u64::from(v4.octets()[3]),
        RustAddr::V6(v6) => 16 + u64::from(v6.segments()[0]) + u64::from(v6.segments()[7]),
    }
}

fn run(name: &str, count: usize, reps: u64, operation: impl Fn(usize) -> u64) {
    let calls = CALLS.load(Relaxed);
    let bytes = BYTES.load(Relaxed);
    let begin = Instant::now();
    let mut digest = 0u64;
    for _ in 0..reps {
        for index in 0..count {
            digest = digest.wrapping_add(black_box(operation(black_box(index))));
        }
    }
    let elapsed = begin.elapsed().as_nanos();
    println!(
        "{name},{reps},{count},{elapsed},{},{},{digest}",
        CALLS.load(Relaxed) - calls,
        BYTES.load(Relaxed) - bytes
    );
}

fn main() {
    let inputs = [
        "::",
        "::1",
        "1::",
        "::ffff:192.0.2.1",
        "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    ]
    .map(str::to_owned);
    for input in &inputs {
        let rust = input.parse::<RustAddr>().unwrap();
        let hel = parse_ip(input).unwrap();
        assert_eq!(address_text(&hel), rust.to_string());
    }
    for bad in ["", ":", ":::"].map(str::to_owned) {
        assert!(parse_ipv6(&bad).is_err());
    }
    for (i, input) in inputs.iter().enumerate() {
        run(&format!("legacy-generic-{i}"), 1, 300000, |_| {
            hel_digest(parse_ip(input).unwrap())
        });
        run(&format!("legacy-direct-{i}"), 1, 300000, |_| {
            hel_digest(IpAddr::Ipv6(parse_ipv6(input).unwrap()))
        });
        run(&format!("rust-parse-{i}"), 1, 300000, |_| {
            rust_digest(input.parse().unwrap())
        });
    }
}
