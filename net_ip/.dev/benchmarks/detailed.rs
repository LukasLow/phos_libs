use net_ip::{
    IpAddr, SocketAddress, address_text, join_host_port, parse_ip, parse_ipv4, parse_ipv6,
    parse_socket_address, socket_address_text, split_host_port,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::hint::black_box;
use std::net::{IpAddr as RustAddr, SocketAddr as RustSocket};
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

fn run(name: &str, count: usize, reps: u64, mut operation: impl FnMut(usize) -> u64) {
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

fn endpoint_digest(addr: SocketAddress) -> u64 {
    match addr {
        SocketAddress::Ipv4(v4, port) => hel_digest(IpAddr::Ipv4(v4)) + u64::from(port),
        SocketAddress::Ipv6(v6, port, zone) => {
            hel_digest(IpAddr::Ipv6(v6)) + u64::from(port) + zone.len() as u64
        }
    }
}
fn main() {
    let inputs = [
        "192.0.2.1",
        "255.255.255.255",
        "::",
        "2001:0db8:0:0:1:0:0:1",
        "::ffff:192.0.2.1",
        "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    ]
    .map(str::to_owned);
    let hel = inputs.each_ref().map(|text| parse_ip(text).unwrap());
    let rust = inputs
        .each_ref()
        .map(|text| text.parse::<RustAddr>().unwrap());
    for (lhs, rhs) in hel.iter().zip(rust.iter()) {
        assert_eq!(address_text(lhs), rhs.to_string());
    }
    let reps = 50_000;
    run("legacy-parse", inputs.len(), reps, |i| {
        hel_digest(parse_ip(&inputs[i]).unwrap())
    });
    run("rust-parse", inputs.len(), reps, |i| {
        rust_digest(inputs[i].parse().unwrap())
    });
    run("legacy-format", inputs.len(), reps, |i| {
        address_text(&hel[i]).len() as u64
    });
    run("rust-format", inputs.len(), reps, |i| {
        rust[i].to_string().len() as u64
    });
    // Same reusable destination. Older libraries can only append via owned text.
    let mut buffer = Vec::with_capacity(39);
    let mut append = |i: usize| {
        buffer.clear();
        #[cfg(net_append)]
        net_ip::append_address_text(&mut buffer, &hel[i]);
        #[cfg(not(net_append))]
        buffer.extend_from_slice(address_text(&hel[i]).as_bytes());
        black_box(buffer.as_slice()).len() as u64
    };
    run("legacy-append", inputs.len(), reps, &mut append);
    #[cfg(net_append)]
    for (addr, expected) in hel.iter().zip(&rust) {
        buffer.clear();
        net_ip::append_address_text(&mut buffer, addr);
        assert_eq!(buffer, expected.to_string().as_bytes());
    }
    for (i, input) in inputs.iter().enumerate() {
        run(&format!("legacy-generic-{i}"), 1, 300_000, |_| {
            hel_digest(parse_ip(input).unwrap())
        });
        run(&format!("legacy-direct-{i}"), 1, 300_000, |_| {
            if i < 2 {
                hel_digest(IpAddr::Ipv4(parse_ipv4(input).unwrap()))
            } else {
                hel_digest(IpAddr::Ipv6(parse_ipv6(input).unwrap()))
            }
        });
        run(&format!("rust-parse-{i}"), 1, 300_000, |_| {
            rust_digest(input.parse().unwrap())
        });
    }
    let bad = [
        "01.2.3.4",
        "1.2.3.256",
        "1::2::3",
        "12345::1",
        "::ffff:256.1.1.1",
        "",
    ]
    .map(str::to_owned);
    // Rust pure IpAddr rejects zones too.
    for text in &bad {
        assert!(parse_ip(text).is_err() && text.parse::<RustAddr>().is_err());
    }
    run("legacy-invalid", bad.len(), reps, |i| {
        u64::from(parse_ip(&bad[i]).is_err())
    });
    run("rust-invalid", bad.len(), reps, |i| {
        u64::from(bad[i].parse::<RustAddr>().is_err())
    });
    let endpoints = [
        "192.0.2.1:0",
        "255.255.255.255:65535",
        "[::]:0",
        "[2001:0db8:0:0:1:0:0:1]:443",
        "[::ffff:192.0.2.1]:80",
        "[ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff]:65535",
    ]
    .map(str::to_owned);
    let hs = endpoints
        .each_ref()
        .map(|text| parse_socket_address(text).unwrap());
    let rs = endpoints
        .each_ref()
        .map(|text| text.parse::<RustSocket>().unwrap());
    for (lhs, rhs) in hs.iter().zip(rs.iter()) {
        assert_eq!(socket_address_text(lhs).unwrap(), rhs.to_string());
    }
    run("legacy-endpoint-parse", endpoints.len(), reps, |i| {
        endpoint_digest(parse_socket_address(&endpoints[i]).unwrap())
    });
    run("rust-endpoint-parse", endpoints.len(), reps, |i| {
        let a = endpoints[i].parse::<RustSocket>().unwrap();
        rust_digest(a.ip()) + u64::from(a.port())
    });
    run("legacy-endpoint-format", endpoints.len(), reps, |i| {
        socket_address_text(&hs[i]).unwrap().len() as u64
    });
    run("rust-endpoint-format", endpoints.len(), reps, |i| {
        rs[i].to_string().len() as u64
    });
    let bad_endpoints = [
        "1.2.3.4:65536",
        "[::1]:-1",
        "::1:80",
        "[1::2::3]:80",
        "example.test:80",
        "[::1]80",
    ]
    .map(str::to_owned);
    for item in &bad_endpoints {
        assert!(parse_socket_address(item).is_err() && item.parse::<RustSocket>().is_err());
    }
    run("legacy-endpoint-invalid", bad_endpoints.len(), reps, |i| {
        u64::from(parse_socket_address(&bad_endpoints[i]).is_err())
    });
    run("rust-endpoint-invalid", bad_endpoints.len(), reps, |i| {
        u64::from(bad_endpoints[i].parse::<RustSocket>().is_err())
    });
    let lexical = [
        "example.test:443",
        "EXAMPLE.test.:00080",
        "localhost:0",
        ":65535",
        "[2001:DB8::1]:80",
        "[fe80::1%eth0]:9",
    ]
    .map(str::to_owned);
    let pairs = lexical
        .each_ref()
        .map(|text| split_host_port(text).unwrap());
    let normalized = [
        "example.test:443",
        "EXAMPLE.test.:80",
        "localhost:0",
        ":65535",
        "[2001:DB8::1]:80",
        "[fe80::1%eth0]:9",
    ];
    for (pair, expected) in pairs.iter().zip(normalized) {
        let joined = join_host_port(&pair.host, pair.port).unwrap();
        assert_eq!(joined, expected);
        let round = split_host_port(&joined).unwrap();
        assert_eq!((round.host, round.port), (pair.host.clone(), pair.port));
    }
    run("legacy-split-host-port", lexical.len(), reps, |i| {
        let v = split_host_port(&lexical[i]).unwrap();
        v.host.len() as u64 + u64::from(v.port)
    });
    run("legacy-join-host-port", lexical.len(), reps, |i| {
        join_host_port(&pairs[i].host, pairs[i].port).unwrap().len() as u64
    });

    let bad_split = ["", "localhost", "a:", "[::1]", "a:65536", "[::1]:x"].map(str::to_owned);
    assert!(bad_split.iter().all(|text| split_host_port(text).is_err()));
    run("legacy-split-invalid", bad_split.len(), reps, |i| {
        u64::from(split_host_port(&bad_split[i]).is_err())
    });
    let bad_join = ["-host", "a..b", "[::1]", "fe80::1%", ":::", "a b"].map(str::to_owned);
    assert!(
        bad_join
            .iter()
            .all(|text| join_host_port(text, 80).is_err())
    );
    run("legacy-join-invalid", bad_join.len(), reps, |i| {
        u64::from(join_host_port(&bad_join[i], 80).is_err())
    });
    let scoped = [
        "[fe80::1%en0]:0".to_owned(),
        format!(
            "[ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff%{}]:65535",
            "x".repeat(64)
        ),
    ];
    let parsed = scoped
        .each_ref()
        .map(|text| parse_socket_address(text).unwrap());
    for (addr, input) in parsed.iter().zip(&scoped) {
        assert_eq!(socket_address_text(addr).unwrap(), *input);
    }
    run("legacy-zone-parse", 2, 150_000, |i| {
        endpoint_digest(parse_socket_address(&scoped[i]).unwrap())
    });
    run("legacy-zone-format", 2, 150_000, |i| {
        socket_address_text(&parsed[i]).unwrap().len() as u64
    });
}
