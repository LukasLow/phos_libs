use super::cli_project::Project;
use std::fmt::Write;
use std::net::Ipv4Addr;

#[test]
fn net_ipv4_matches_rust_reference() {
    let project = Project::new("net-ipv4");
    let mut source = String::from(
        r#"from "phos_libs":net_ip import Ipv4Addr, Ipv4ParseErr, parse_ipv4

type AppErr one:
    from Ipv4ParseErr

def canonical(input Str) -> Result[Str, Ipv4ParseErr]:
    address := parse_ipv4(input)?
    return address.text()

def wrapped(input Str) -> Result[Ipv4Addr, AppErr]:
    return parse_ipv4(input)?

def main():
    print(Ipv4Addr(0, 255, 17, 128).text())
    address := parse_ipv4("192.0.2.1") || Ipv4Addr(255, 255, 255, 255)
    print(address.first, address.second, address.third, address.fourth)
    address.first = 203
    address.third = 113
    address.fourth = 255
    print(address.text())
    print(wrapped("256.1.1.1"))
"#,
    );
    let mut expected = String::from(
        "0.255.17.128\n192 0 2 1\n203.0.113.255\nErr(Ipv4ParseErr(OctetOutOfRange))\n",
    );
    // Cover every byte value in every position, with a different permutation in
    // each octet, plus all-zero and all-maximum boundary addresses.
    let reference = [Ipv4Addr::UNSPECIFIED, Ipv4Addr::BROADCAST]
        .into_iter()
        .chain(
            (0..=255_u8)
                .map(|a| Ipv4Addr::new(a, a.wrapping_mul(3), a ^ 0x55, a.wrapping_add(127))),
        );
    for address in reference {
        let input = address.to_string();
        assert_eq!(input.parse::<Ipv4Addr>().unwrap(), address);
        writeln!(source, "    print(canonical({input:?}))").unwrap();
        writeln!(expected, "Ok({input:?})").unwrap();
    }
    let invalid = [
        ("", "InvalidSyntax"),
        ("1", "InvalidSyntax"),
        ("1.2.3", "InvalidSyntax"),
        ("1.2.3.4.5", "InvalidSyntax"),
        ("1.2.3.", "InvalidSyntax"),
        (".1.2.3", "InvalidSyntax"),
        ("1..2.3", "InvalidSyntax"),
        ("1.2.3.4.", "InvalidSyntax"),
        ("1.2.3.4 ", "InvalidSyntax"),
        (" 1.2.3.4", "InvalidSyntax"),
        ("1. 2.3.4", "InvalidSyntax"),
        ("1.2.3.4\n", "InvalidSyntax"),
        ("1.2.\t3.4", "InvalidSyntax"),
        ("+1.2.3.4", "InvalidSyntax"),
        ("1.-2.3.4", "InvalidSyntax"),
        ("1.2.3.0x4", "InvalidSyntax"),
        ("01.2.3.4", "InvalidSyntax"),
        ("1.00.3.4", "InvalidSyntax"),
        ("1.2.003.4", "InvalidSyntax"),
        ("1.2.3.04", "InvalidSyntax"),
        ("127.1", "InvalidSyntax"),
        ("0x7f000001", "InvalidSyntax"),
        ("1.2.3.4/24", "InvalidSyntax"),
        ("1.2.3.4:80", "InvalidSyntax"),
        ("::1", "InvalidSyntax"),
        ("localhost", "InvalidSyntax"),
        ("１.2.3.4", "InvalidSyntax"),
        ("1.2.٣.4", "InvalidSyntax"),
        ("1。2.3.4", "InvalidSyntax"),
        ("1.2.3.256", "OctetOutOfRange"),
        ("256.0.0.0", "OctetOutOfRange"),
        ("1.257.0.0", "OctetOutOfRange"),
        ("1.1.999.0", "OctetOutOfRange"),
        ("42949672960000000000000000000.1.2.3", "OctetOutOfRange"),
    ];
    for (input, error) in invalid {
        assert!(input.parse::<Ipv4Addr>().is_err(), "{input:?}");
        writeln!(source, "    print(canonical({input:?}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    // Long inputs must not overflow an accumulator or allocate into an octet
    // list: only a few bytes need to be inspected before rejecting.
    for (input, error) in [
        ("9".repeat(65_536), "OctetOutOfRange"),
        ("0".repeat(65_536), "InvalidSyntax"),
    ] {
        assert!(input.parse::<Ipv4Addr>().is_err());
        writeln!(source, "    print(canonical({input:?}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn net_ipv4_matches_go_netip_reference() {
    // Shared fixtures: Go independently checks acceptance and canonical IPv4
    // strings (see stdlib/net/TODO.md). Phos separately fixes its typed errors
    // and rejects even valid Go IPv6 addresses. No Go dependency in this test.
    let mut source = String::from(
        r#"from "phos_libs":net_ip import Ipv4ParseErr, parse_ipv4

def canonical(input Str) -> Result[Str, Ipv4ParseErr]:
    address := parse_ipv4(input)?
    return address.text()

def main():
"#,
    );
    let mut expected = String::new();
    let mut cases = 0;
    for line in include_str!("../.dev/references/net-ipv4-go-reference.txt").lines() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let fields: Vec<_> = line.split('|').collect();
        let [kind, payload, outcome] = fields.as_slice() else {
            panic!("Invalid reference row: {line}");
        };
        let input = match *kind {
            "literal" => (*payload).to_owned(),
            "hex" => {
                assert_eq!(payload.len() % 2, 0);
                let bytes = (0..payload.len())
                    .step_by(2)
                    .map(|offset| u8::from_str_radix(&payload[offset..offset + 2], 16).unwrap())
                    .collect();
                String::from_utf8(bytes).unwrap()
            }
            "repeat" => {
                let (digit, count) = payload.split_once(':').unwrap();
                digit.repeat(count.parse().unwrap())
            }
            _ => panic!("Unknown reference input: {kind}"),
        };
        writeln!(source, "    print(canonical({input:?}))").unwrap();
        match *outcome {
            "syntax" | "ipv6" => writeln!(expected, "Err(InvalidSyntax)").unwrap(),
            "range" | "ipv6-range" => writeln!(expected, "Err(OctetOutOfRange)").unwrap(),
            address => writeln!(expected, "Ok({address:?})").unwrap(),
        }
        cases += 1;
    }
    assert_eq!(cases, 36);
    let project = Project::new("net-go-netip-reference");
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn shared_ip_address_roundtrip_and_classification() {
    use std::net::{IpAddr, Ipv6Addr};

    fn expected(address: IpAddr, canonical: &str, output: &mut String) {
        let (bytes, unspecified, loopback, private, link_local, multicast, mapped) = match address {
            IpAddr::V4(v4) => (
                v4.octets().to_vec(),
                v4.is_unspecified(),
                v4.is_loopback(),
                v4.is_private(),
                v4.is_link_local(),
                v4.is_multicast(),
                None,
            ),
            IpAddr::V6(v6) => (
                v6.octets().to_vec(),
                v6.is_unspecified(),
                v6.is_loopback(),
                v6.is_unique_local(),
                v6.is_unicast_link_local(),
                v6.is_multicast(),
                v6.to_ipv4_mapped(),
            ),
        };
        writeln!(output, "{canonical}\n{bytes:?}\n{canonical}\n0").unwrap();
        writeln!(
            output,
            "{unspecified} {loopback} {private} {link_local} {multicast} {}",
            mapped.is_some()
        )
        .unwrap();
        match mapped {
            Some(v4) => writeln!(output, "{v4}").unwrap(),
            None => writeln!(output, "not-mapped").unwrap(),
        }
    }

    let mut source = String::from(
        "import \"phos_libs\":net_ip as net\n\ndef inspect(text Str):\n    parsed := net:parse_ip(text)\n    match parsed!take:\n        Err(error):\n            print(error)\n        Ok(addr):\n            canonical := net:address_text(addr)\n            print(canonical)\n            bytes := net:address_bytes(addr)\n            print(bytes)\n            reconstructed := net:address_from_bytes(bytes) || net:IpAddr.Ipv4(net:Ipv4Addr(0,0,0,0))\n            print(net:address_text(reconstructed))\n            reparsed := net:parse_ip(canonical) || net:IpAddr.Ipv4(net:Ipv4Addr(0,0,0,0))\n            print(net:compare_addresses(addr, reparsed))\n            flags := net:classify_address(addr)\n            print(flags.unspecified, flags.loopback, flags.private, flags.link_local, flags.multicast, flags.mapped)\n            mapped := net:mapped_ipv4(addr)\n            if mapped != None:\n                print(mapped.text())\n            else:\n                print(\"not-mapped\")\n\ndef order(left Str, right Str):\n    lhs := net:parse_ip(left) || net:IpAddr.Ipv4(net:Ipv4Addr(0,0,0,0))\n    rhs := net:parse_ip(right) || net:IpAddr.Ipv4(net:Ipv4Addr(0,0,0,0))\n    print(net:compare_addresses(lhs, rhs))\n\ndef main():\n",
    );
    let mut output = String::new();
    let fixed = [
        "0.0.0.0",
        "127.0.0.1",
        "127.255.255.255",
        "126.255.255.255",
        "10.0.0.0",
        "9.255.255.255",
        "11.0.0.0",
        "172.15.255.255",
        "172.16.0.0",
        "172.31.255.255",
        "172.32.0.0",
        "192.168.0.0",
        "192.169.0.0",
        "169.253.255.255",
        "169.254.0.0",
        "169.255.0.0",
        "223.255.255.255",
        "224.0.0.0",
        "239.255.255.255",
        "240.0.0.0",
        "255.255.255.255",
        "192.0.2.1",
        "::",
        "::1",
        "::2",
        "0:0:0:0:0:0:0:1",
        "2001:0DB8:0000:0000:0001:0000:0000:0001",
        "1:0:0:2:0:0:0:3",
        "1:2:3:0:4:5:6:7",
        "1:2:3:4:5:6:7::",
        "::1:2:3:4:5:6:7",
        "1:2::3:4:5:6:7",
        "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
        "fbff::",
        "fc00::",
        "fdff:ffff::",
        "fe00::",
        "fe7f::",
        "fe80::",
        "febf:ffff::",
        "fec0::",
        "ff00::",
        "ffff::",
        "::ffff:192.0.2.1",
        "::FFFF:C000:0201",
        "::ffff:0.0.0.0",
        "::ffff:127.0.0.1",
        "::ffff:10.1.2.3",
        "::ffff:224.1.2.3",
        "::192.0.2.1",
        "64:ff9b::192.0.2.1",
        "1:2:3:4:5:6:192.0.2.1",
        "1::192.0.2.1",
    ];
    let mut addresses = Vec::new();
    for input in fixed {
        let address: IpAddr = input.parse().unwrap();
        writeln!(source, "    inspect({input:?})").unwrap();
        expected(address, &address.to_string(), &mut output);
        addresses.push(address);
    }
    // A dotted tail occupies two words. Exercise every compression
    // position before it, including a gap that would hide zero words.
    let groups = ["aBcD", "B", "00c", "D0", "EF", "fF00"];
    for width in 0..=groups.len() {
        for start in 0..=groups.len() - width {
            let left = groups[..start].join(":");
            let mut right = groups[start + width..].to_vec();
            right.push("203.0.113.255");
            let text = format!("{left}::{}", right.join(":"));
            writeln!(source, "    inspect({text:?})").unwrap();
            let parsed = text.parse::<Ipv6Addr>();
            if width == 0 {
                assert!(parsed.is_err(), "{text}");
                writeln!(output, "InvalidSyntax").unwrap();
            } else {
                let address = parsed.unwrap();
                expected(IpAddr::V6(address), &address.to_string(), &mut output);
            }
        }
    }
    // Every placement of zero and nonzero words, including gaps shorter
    // than the shifted tail and ties between runs. inspect reparses the text.
    for mask in 0..=u8::MAX {
        let segments: [u16; 8] = std::array::from_fn(|i| {
            if mask & (1 << i) == 0 {
                0xa000 + i as u16
            } else {
                0
            }
        });
        let expanded = segments.map(|s| format!("{s:04X}")).join(":");
        let address = IpAddr::V6(Ipv6Addr::from(segments));
        writeln!(source, "    inspect({expanded:?})").unwrap();
        expected(address, &address.to_string(), &mut output);
    }
    let mut word = 0xb5e0_a12b_c634_27fa_u64;
    for index in 0..128 {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        let mut segments = [0_u16; 8];
        for (i, segment) in segments.iter_mut().enumerate() {
            word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
            // Interleave sparse runs, isolated zeroes and dense words.
            *segment = if (index + i) % 4 == 0 {
                0
            } else {
                (word >> 32) as u16
            };
        }
        let v6 = Ipv6Addr::from(segments);
        let expanded = segments.map(|s| format!("{s:04X}")).join(":");
        let address = IpAddr::V6(v6);
        for input in [expanded, address.to_string()] {
            writeln!(source, "    inspect({input:?})").unwrap();
            expected(address, &address.to_string(), &mut output);
        }
        addresses.push(address);
    }
    for (index, address) in addresses.iter().enumerate() {
        let other = addresses[(index * 17 + 3) % addresses.len()];
        let left = address.to_string();
        let right = other.to_string();
        writeln!(source, "    order({left:?}, {right:?})").unwrap();
        writeln!(output, "{}", address.cmp(&other) as i8).unwrap();
    }
    let invalid = [
        ("", "InvalidSyntax"),
        (":", "InvalidSyntax"),
        (":1", "InvalidSyntax"),
        ("1:", "InvalidSyntax"),
        ("é", "InvalidSyntax"),
        (":::", "InvalidSyntax"),
        ("1:::2", "InvalidSyntax"),
        ("1::2::3", "InvalidSyntax"),
        ("1:2:3:4:5:6:7", "InvalidSyntax"),
        ("1:2:3:4:5:6:7:8:9", "InvalidSyntax"),
        ("1:2:3:4:5:6:7:8::", "InvalidSyntax"),
        ("::1:2:3:4:5:6:7:8", "InvalidSyntax"),
        ("1:2:3:4:5:6:7:8:", "InvalidSyntax"),
        (":1:2:3:4:5:6:7:8", "InvalidSyntax"),
        ("12345::1", "InvalidSyntax"),
        ("gggg::1", "InvalidSyntax"),
        ("::@", "InvalidSyntax"),
        ("::G", "InvalidSyntax"),
        ("::g", "InvalidSyntax"),
        ("::00000", "InvalidSyntax"),
        ("::ffff:0255.0.0.1", "InvalidSyntax"),
        ("::ffff:1000.0.0.1", "OctetOutOfRange"),
        ("::ffff:10000.0.0.1", "InvalidSyntax"),
        ("1:2:3:4:5:6::256.0.0.1", "OctetOutOfRange"),
        ("1:2:3:4:5:6:7:256.0.0.1", "InvalidSyntax"),
        ("1:2:3:4:5:6:7:192.0.2.1", "InvalidSyntax"),
        ("1:2:3:4:5:192.0.2.1", "InvalidSyntax"),
        ("1:2:3:4:5:6::192.0.2.1", "InvalidSyntax"),
        ("::ffff:192.0.2", "InvalidSyntax"),
        ("::ffff:192.0.02.1", "InvalidSyntax"),
        ("::ffff:192.0.2.256", "OctetOutOfRange"),
        ("::ffff:192.0.2.1:1", "InvalidSyntax"),
        ("192.0.2.1::", "InvalidSyntax"),
        ("fe80::1%eth0", "InvalidSyntax"),
        ("[::1]", "InvalidSyntax"),
        ("[::1]:80", "InvalidSyntax"),
        ("::1/128", "InvalidSyntax"),
        (" ::1", "InvalidSyntax"),
        ("::1 ", "InvalidSyntax"),
        ("2001：db8::1", "InvalidSyntax"),
        ("::１", "InvalidSyntax"),
        ("01.2.3.4", "InvalidSyntax"),
        ("1.2.3.256", "OctetOutOfRange"),
        ("localhost", "InvalidSyntax"),
        ("1.2.3.4:80", "InvalidSyntax"),
    ];
    for (input, error) in invalid {
        // Rust pure IpAddr also rejects scoped addresses, brackets and ports.
        assert!(input.parse::<IpAddr>().is_err(), "{input}");
        writeln!(source, "    inspect({input:?})").unwrap();
        writeln!(output, "{error}").unwrap();
    }
    let long = "1".repeat(65_536);
    writeln!(source, "    inspect({long:?})").unwrap();
    writeln!(output, "InvalidSyntax").unwrap();
    source.push_str("    empty List[U8] := []\n    print(net:address_from_bytes(empty))\n    three List[U8] := [1,2,3]\n    print(net:address_from_bytes(three))\n");
    output.push_str("Err(InvalidByteLength)\nErr(InvalidByteLength)\n");

    source.push_str("    direct := net:parse_ipv6(\"2001:DB8::1\") || net:Ipv6Addr(0,0,0,0,0,0,0,0)\n    print(net:ipv6_text(direct))\n    print(net:parse_ipv6(\"192.0.2.1\"))\n    print(net:parse_ipv6(\"fe80::1%scope\"))\n    five List[U8] := [0,0,0,0,0]\n    print(net:address_from_bytes(five))\n");
    output
        .push_str("2001:db8::1\nErr(InvalidSyntax)\nErr(InvalidSyntax)\nErr(InvalidByteLength)\n");

    let project = Project::new("net-shared-roundtrip");
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert!(result.stderr.is_empty(), "{profile}: {result:?}");
        let actual = String::from_utf8_lossy(&result.stdout);
        let actual: Vec<_> = actual.lines().collect();
        let expected: Vec<_> = output.lines().collect();
        assert_eq!(actual.len(), expected.len(), "{profile}");
        for (index, (got, want)) in actual.iter().zip(expected).enumerate() {
            assert_eq!(got, &want, "{profile} line {index}");
        }
    }
}

#[test]
fn net_socket_address_roundtrips_and_port_boundaries() {
    use std::net::SocketAddr;
    let project = Project::new("net-endpoint");
    let mut source = String::from(
        r#"from "phos_libs":net_ip import SocketAddressErr, parse_socket_address, socket_address_text, split_host_port, join_host_port, parse_ip, socket_address, SocketAddress, Ipv6Addr, Ipv4Addr, IpAddr

def canonical(input Str) -> Result[Str, SocketAddressErr]:
    endpoint := parse_socket_address(input)?
    return socket_address_text(endpoint)?

def roundtrip(input Str) -> Result[Str, SocketAddressErr]:
    pair := split_host_port(input)?
    joined := join_host_port(pair.host, pair.port)?
    next := split_host_port(joined)?
    if pair.host != next.host or pair.port != next.port:
        return Err(SocketAddressErr.InvalidHostPort)
    return joined

def main():
"#,
    );
    let mut expected = String::new();
    for input in [
        "0.0.0.0:0",
        "127.0.0.1:1",
        "255.255.255.255:65535",
        "[::]:0",
        "[::1]:65535",
        "[2001:0DB8:0:0:1:0:0:1]:443",
        "[::ffff:192.0.2.1]:80",
        "[a:b:C:d:E::203.0.113.255]:65535",
        "[::b:C:d:E:f:203.0.113.255]:0",
        "[fe80::1%12]:443",
    ] {
        let reference: SocketAddr = input.parse().unwrap();
        writeln!(source, "    print(canonical({input:?}))").unwrap();
        writeln!(expected, "Ok({:?})", reference.to_string()).unwrap();
    }
    for (input, output) in [
        ("[FE80:0:0:0:0:0:0:1%eth0]:00080", "[fe80::1%eth0]:80"),
        ("[fe80::1%en0.100]:22", "[fe80::1%en0.100]:22"),
        ("[::ffff:192.0.2.1%zone_1]:0", "[::ffff:192.0.2.1%zone_1]:0"),
        ("192.0.2.1:00000", "192.0.2.1:0"),
    ] {
        writeln!(source, "    print(canonical({input:?}))").unwrap();
        writeln!(expected, "Ok({output:?})").unwrap();
    }
    for (input, output) in [
        ("example.test:443", "example.test:443"),
        ("EXAMPLE.test.:00080", "EXAMPLE.test.:80"),
        ("localhost:0", "localhost:0"),
        (":65535", ":65535"),
        ("[2001:DB8::1]:80", "[2001:DB8::1]:80"),
        ("[fe80::1%eth0]:9", "[fe80::1%eth0]:9"),
    ] {
        writeln!(source, "    print(roundtrip({input:?}))").unwrap();
        writeln!(expected, "Ok({output:?})").unwrap();
    }
    for input in ["example.test:443", ":0", "999.0.0.1:80", "01.2.3.4:80"] {
        writeln!(source, "    print(canonical({input:?}))").unwrap();
        expected.push_str("Err(InvalidAddress)\n");
    }
    // Lexical host errors precede port errors. On a lexical IPv4 miss
    // the port still precedes InvalidAddress. Bracketed hosts differ.
    for (input, error) in [
        ("1.2.3.4:000000", "InvalidPort"),
        ("1.2.3.4:655360", "PortOutOfRange"),
        ("1.2.3.4:655350", "InvalidPort"),
        ("1.2.3.4:80:90", "InvalidPort"),
        ("1.2..4:65536", "InvalidHostPort"),
        ("1.2.3.4-:x", "InvalidHostPort"),
        ("1.2.3.04:65536", "PortOutOfRange"),
        ("1.2.3.256:bad", "InvalidPort"),
        ("[::1]]:65536", "InvalidHostPort"),
        ("[::1%]:65536", "InvalidZone"),
        ("[1:2:3:4:5:6::192.0.2.1]:bad", "InvalidAddress"),
    ] {
        writeln!(source, "    print(canonical({input:?}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    for (input, error) in [
        ("", "InvalidHostPort"),
        ("localhost", "InvalidHostPort"),
        ("localhost:", "InvalidPort"),
        ("localhost:-1", "InvalidPort"),
        ("localhost:+1", "InvalidPort"),
        ("localhost:1x", "InvalidPort"),
        ("localhost:65536", "PortOutOfRange"),
        ("localhost:999999999", "PortOutOfRange"),
        ("localhost:000000", "InvalidPort"),
        ("localhost:１", "InvalidPort"),
        ("::1:80", "InvalidPort"),
        ("[::1]80", "InvalidHostPort"),
        ("[::1]:80:90", "InvalidPort"),
        ("[::1:80", "InvalidHostPort"),
        ("[]:80", "InvalidHostPort"),
        ("[127.0.0.1]:80", "InvalidHostPort"),
        ("[example.test]:80", "InvalidHostPort"),
        ("[1::2::3]:80", "InvalidAddress"),
        ("[fe80::1%]:80", "InvalidZone"),
        ("[fe80::1%a%b]:80", "InvalidZone"),
        ("[fe80::1%a/b]:80", "InvalidZone"),
        ("[fe80::1%a b]:80", "InvalidZone"),
        ("127.0.0.1%eth0:80", "InvalidHostPort"),
        ("bad host:80", "InvalidHostPort"),
        ("a..b:80", "InvalidHostPort"),
        ("-a:80", "InvalidHostPort"),
        ("a-:80", "InvalidHostPort"),
        ("a/b:80", "InvalidHostPort"),
        ("a@b:80", "InvalidHostPort"),
        ("a\t:80", "InvalidHostPort"),
        ("a:80\n", "InvalidPort"),
        ("ä:80", "InvalidHostPort"),
    ] {
        writeln!(source, "    print(roundtrip({input:?}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    for (input, error) in [
        (format!("[::1%{}]:80", "x".repeat(65)), "InvalidZone"),
        (format!("{}:80", "x".repeat(64)), "InvalidHostPort"),
        (format!("{}:80", "x".repeat(65_536)), "InvalidHostPort"),
    ] {
        writeln!(source, "    print(roundtrip({input:?}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    source.push_str(
        r#"    print(join_host_port("[::1]", 80))
    print(join_host_port("a:bad", 80))
    print(socket_address_text(SocketAddress.Ipv6(Ipv6Addr(0,0,0,0,0,0,0,1), 80, "bad/zone")))
    parsed := parse_ip("127.0.0.1") || IpAddr.Ipv4(Ipv4Addr(0,0,0,0))
    print(socket_address(parsed!take, 80, "eth0"))
"#,
    );
    expected
        .push_str("Err(InvalidAddress)\nErr(InvalidAddress)\nErr(InvalidZone)\nErr(InvalidZone)\n");
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn net_ascii_scoped_integer_expanded_and_neighbors() {
    use std::fmt::Write as _;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
    let mut source = String::from(
        r#"import "phos_libs":net_ip as net

def show_ascii(input Slice[U8]):
    result := net:parse_ip_ascii(input)
    match result!take:
        Ok(address):
            print(net:address_text(address))
        Err(error):
            print(error)

def show_neighbor(value net:IpAddr?):
    if value != None:
        print(net:address_text(value))
    else:
        print("none")

def show_address(value net:IpAddr):
    print(net:address_expanded_text(value))
    show_neighbor(net:next_address(value))
    show_neighbor(net:previous_address(value))
    match value:
        net:IpAddr.Ipv4(addr):
            number := net:ipv4_integer(addr)
            print(number)
            print(net:address_text(net:IpAddr.Ipv4(net:ipv4_from_integer(number))))
        net:IpAddr.Ipv6(addr):
            number := net:ipv6_integer(addr)
            print(number)
            print(net:address_text(net:IpAddr.Ipv6(net:ipv6_from_integer(number))))

def scoped(input Str) -> Result[Str, net:ScopedAddressErr]:
    value := net:parse_scoped_address(input)?
    return net:scoped_address_text(value)?

def main():
"#,
    );
    let mut expected = String::new();
    let literals = [
        "0.0.0.0",
        "255.255.255.255",
        "10.255.255.255",
        "192.0.2.0",
        "::",
        "::1",
        "::ffff:192.0.2.1",
        "2001:DB8::FFFF",
        "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
        "ffff:ffff:ffff:ffff:ffff:ffff:ffff:fffe",
        "::ffff:ffff:ffff",
    ];
    let mut addresses: Vec<IpAddr> = literals.iter().map(|s| s.parse().unwrap()).collect();
    let mut word = 0x387a_41fa_afe0_1d25u128;
    for _ in 0..24 {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        addresses.push(Ipv6Addr::from(word).into());
        addresses.push(Ipv4Addr::from(word as u32).into());
    }
    for (index, addr) in addresses.iter().copied().enumerate() {
        let canonical = addr.to_string();
        let mut bytes = vec![255];
        bytes.extend(canonical.as_bytes());
        bytes.push(255);
        writeln!(source, "    bytes_{index} List[U8] := {bytes:?}\n    show_ascii(bytes_{index}[1..{}])\n    parsed_{index} := net:parse_ip({canonical:?}) || net:IpAddr.Ipv4(net:Ipv4Addr(0,0,0,0))\n    show_address(parsed_{index})", bytes.len()-1).unwrap();
        writeln!(expected, "{canonical}").unwrap();
        let (expanded, number, next, previous) = match addr {
            IpAddr::V4(v) => {
                let n = u32::from(v);
                (
                    canonical.clone(),
                    n.to_string(),
                    n.checked_add(1).map(|v| Ipv4Addr::from(v).to_string()),
                    n.checked_sub(1).map(|v| Ipv4Addr::from(v).to_string()),
                )
            }
            IpAddr::V6(v) => {
                let n = u128::from(v);
                (
                    v.segments()
                        .iter()
                        .map(|x| format!("{x:04x}"))
                        .collect::<Vec<_>>()
                        .join(":"),
                    n.to_string(),
                    n.checked_add(1).map(|v| Ipv6Addr::from(v).to_string()),
                    n.checked_sub(1).map(|v| Ipv6Addr::from(v).to_string()),
                )
            }
        };
        writeln!(
            expected,
            "{expanded}\n{}\n{}\n{number}\n{canonical}",
            next.as_deref().unwrap_or("none"),
            previous.as_deref().unwrap_or("none")
        )
        .unwrap();
    }
    for (index, (bytes, error)) in [
        (vec![], "InvalidSyntax"),
        (vec![255], "InvalidSyntax"),
        (b"01.2.3.4".to_vec(), "InvalidSyntax"),
        (b"1.2.3.256".to_vec(), "OctetOutOfRange"),
        (b"1::2::3".to_vec(), "InvalidSyntax"),
        (b"fe80::1%en0".to_vec(), "InvalidSyntax"),
        (vec![b'a'; 46], "InvalidSyntax"),
    ]
    .iter()
    .enumerate()
    {
        writeln!(
            source,
            "    bad_{index} List[U8] := {bytes:?}\n    show_ascii(bad_{index})"
        )
        .unwrap();
        writeln!(expected, "{error}").unwrap();
    }
    for (input, want) in [
        ("FE80::1%en0", "Ok(\"fe80::1%en0\")"),
        ("::ffff:192.0.2.1%zone_1", "Ok(\"::ffff:192.0.2.1%zone_1\")"),
        ("fe80::1%25en0", "Ok(\"fe80::1%25en0\")"),
        ("192.0.2.1", "Ok(\"192.0.2.1\")"),
        ("192.0.2.1%en0", "Err(InvalidZone)"),
        ("fe80::1%", "Err(InvalidZone)"),
        ("fe80::1%a/b", "Err(InvalidZone)"),
        ("fe80::1%a% b", "Err(InvalidZone)"),
        ("fe80::1%é", "Err(InvalidZone)"),
        ("bad::gg%en0", "Err(IpParseErr(InvalidSyntax))"),
    ] {
        writeln!(source, "    print(scoped({input:?}))").unwrap();
        writeln!(expected, "{want}").unwrap();
    }
    let zone = "a".repeat(64);
    let good = format!("fe80::1%{zone}");
    let bad = format!("fe80::1%{zone}a");
    writeln!(
        source,
        "    print(scoped({good:?}))\n    print(scoped({bad:?}))"
    )
    .unwrap();
    writeln!(expected, "Ok({good:?})\nErr(InvalidZone)").unwrap();
    source.push_str("    value := net:parse_scoped_address(\"fe80::1%en0\") || net:ScopedAddress(net:IpAddr.Ipv4(net:Ipv4Addr(0,0,0,0)), \"\")\n    print(net:scoped_address_expanded_text(value))\n    cleared := net:with_zone(value, \"\") || value!copy\n    print(net:scoped_address_text(cleared))\n    print(net:scoped_address_text(net:ScopedAddress(net:IpAddr.Ipv4(net:Ipv4Addr(1,2,3,4)), \"en0\")))\n");
    expected.push_str(
        "Ok(\"fe80:0000:0000:0000:0000:0000:0000:0001%en0\")\nOk(\"fe80::1\")\nErr(InvalidZone)\n",
    );
    let p = Project::new("net-address-r3");
    p.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let output = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn net_family_reverse_transition_special_use_and_scoped_order() {
    use std::fmt::Write as _;
    use std::net::IpAddr;
    let mut source = String::from(
        r#"import "phos_libs":net_ip as net

def inspect(address net:IpAddr):
    family := net:address_family(address)
    print(family, net:address_bit_width(family))
    print(net:is_valid_ip(net:address_text(address), family))
    print(net:reverse_pointer(address))
    special := net:special_use(address)
    print(special.documentation,special.benchmarking,special.shared,special.limited_broadcast,special.reserved_high_v4,special.deprecated_site_local,special.six_to_four,special.teredo)
    six := net:six_to_four_ipv4(address)
    if six != None:
        print(six.text())
    else:
        print("none")
    teredo := net:teredo_fields(address)
    if teredo != None:
        print(teredo.server.text(),teredo.client.text(),teredo.flags,teredo.port)
    else:
        print("none")
    match address:
        net:IpAddr.Ipv4(addr):
            mapped := net:ipv4_to_mapped(addr)
            print(net:ipv6_text(mapped))
            compatible := net:ipv4_compatible_bits(addr)
            print(net:ipv6_text(compatible))
            unmap := net:mapped_ipv4(net:IpAddr.Ipv6(mapped!copy))
            if unmap != None:
                print(unmap.text())
            else:
                print("none")
            print("none")
        net:IpAddr.Ipv6(addr):
            print(net:ipv6_segments(addr))
            restored := net:ipv6_from_segments(net:ipv6_segments(addr)) || net:Ipv6Addr(0,0,0,0,0,0,0,0)
            print(net:ipv6_text(restored))
            scope := net:ipv6_multicast_scope(addr)
            if scope != None:
                print(scope)
            else:
                print("none")

def order(left Str, right Str) -> Result[Int, net:ScopedAddressErr]:
    lhs := net:parse_scoped_address(left)?
    rhs := net:parse_scoped_address(right)?
    return net:compare_scoped_addresses(lhs,rhs)?

def main():
"#,
    );
    let mut expected = String::new();
    for (index, row) in include_str!("../.dev/references/net_special.psv")
        .lines()
        .enumerate()
    {
        let fields: Vec<_> = row.split('|').collect();
        assert_eq!(fields.len(), 7);
        let addr: IpAddr = fields[0].parse().unwrap();
        writeln!(source,"    addr_{index} := net:parse_ip({:?}) || net:IpAddr.Ipv4(net:Ipv4Addr(0,0,0,0))\n    inspect(addr_{index})",fields[0]).unwrap();
        let family = if fields[1] == "4" {
            "Ipv4 32"
        } else {
            "Ipv6 128"
        };
        writeln!(
            expected,
            "{family}\ntrue\n{}\n{}\n{}\n{}",
            fields[2], fields[3], fields[4], fields[5]
        )
        .unwrap();
        match addr {
            IpAddr::V4(v) => writeln!(
                expected,
                "{}\n{}\n{}\nnone",
                v.to_ipv6_mapped(),
                v.to_ipv6_compatible(),
                v
            )
            .unwrap(),
            IpAddr::V6(v) => {
                writeln!(expected, "{:?}\n{}\n{}", v.segments(), v, fields[6]).unwrap()
            }
        }
    }
    source.push_str("    print(net:is_valid_ip(\"::1\", net:AddressFamily.Ipv4))\n    print(net:is_valid_ip(\"::ffff:192.0.2.45\", net:AddressFamily.Ipv4))\n    print(net:is_valid_ip(\"127.0.0.1\", net:AddressFamily.Ipv6))\n    print(net:is_valid_ip(\"fe80::1%en0\", net:AddressFamily.Ipv6))\n    print(net:is_valid_ip(\"::\", net:AddressFamily.Ipv6))\n    print(net:is_valid_ip(\"::: \" , net:AddressFamily.Ipv6))\n    print(net:is_valid_ip(\"\", net:AddressFamily.Ipv6))\n    print(net:is_valid_ip(\":\", net:AddressFamily.Ipv6))\n    print(net:is_valid_ip(\":::\", net:AddressFamily.Ipv6))\n    empty List[U16] := []\n    print(net:ipv6_from_segments(empty))\n    seven List[U16] := [1,2,3,4,5,6,7]\n    print(net:ipv6_from_segments(seven))\n    nine List[U16] := [99,1,2,3,4,5,6,65535,0,99]\n    print(net:ipv6_from_segments(nine))\n    eight := net:ipv6_from_segments(nine[1..9]) || net:Ipv6Addr(0,0,0,0,0,0,0,0)\n    print(net:ipv6_segments(eight))\n");
    // The full slice has ten elements despite the name; the sub-slice is exactly eight.
    expected.push_str("false\nfalse\nfalse\nfalse\ntrue\nfalse\nfalse\nfalse\nfalse\nErr(InvalidCount(0))\nErr(InvalidCount(7))\nErr(InvalidCount(10))\n[1, 2, 3, 4, 5, 6, 65535, 0]\n");
    for (left, right, want) in [
        ("fe80::1%EN0", "fe80::1%en0", -1),
        ("fe80::1%en0", "FE80:0:0:0:0:0:0:1%en0", 0),
        ("fe80::1%en0", "fe80::1", 1),
        ("fe80::1%z", "fe80::2%a", -1),
        ("255.255.255.255", "::", -1),
        ("fe80::2%a", "fe80::1%z", 1),
    ] {
        writeln!(source, "    print(order({left:?},{right:?}))").unwrap();
        writeln!(expected, "Ok({want})").unwrap();
    }
    source.push_str("    invalid := net:ScopedAddress(net:IpAddr.Ipv4(net:Ipv4Addr(1,2,3,4)), \"en0\")\n    valid := net:ScopedAddress(net:IpAddr.Ipv6(net:Ipv6Addr(0,0,0,0,0,0,0,1)), \"\")\n    print(net:compare_scoped_addresses(invalid, valid))\n    print(net:compare_scoped_addresses(valid, invalid))\n    bad_zone := net:ScopedAddress(net:IpAddr.Ipv6(net:Ipv6Addr(0,0,0,0,0,0,0,1)), \"a/b\")\n    print(net:compare_scoped_addresses(valid, bad_zone))\n");
    expected.push_str("Err(InvalidZone)\nErr(InvalidZone)\nErr(InvalidZone)\n");
    let p = Project::new("net-special-r4");
    p.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn net_port_buffers_scopes_and_scoped_neighbors() {
    use std::net::{IpAddr, Ipv6Addr};
    let mut source = String::from(
        r#"import "phos_libs":net_ip as net

def inspect(input Str):
    addr := net:parse_ip(input) || net:loopback(net:AddressFamily.Ipv4)
    buffer List[U8] := [255, 0]
    net:append_address_text(buffer!mut, addr)
    net:append_address_bytes(buffer!mut, addr)
    print(buffer)
    scope := net:address_scope(addr)
    print(scope.unicast, scope.broadcast, scope.multicast, scope.interface_local, scope.link_local, scope.site_local, scope.global_unicast, scope.reserved)

def neighbor(input Str, forward Bool) -> Result[Str, net:ScopedAddressErr]:
    addr := net:parse_scoped_address(input)?
    if forward:
        successor := net:next_scoped_address(addr)?
        if successor != None:
            return net:scoped_address_text(successor)?
    else:
        predecessor := net:previous_scoped_address(addr)?
        if predecessor != None:
            return net:scoped_address_text(predecessor)?
    return "end"

def main():
    print(net:address_text(net:unspecified(net:AddressFamily.Ipv4)), net:address_text(net:unspecified(net:AddressFamily.Ipv6)))
    print(net:address_text(net:loopback(net:AddressFamily.Ipv4)), net:address_text(net:loopback(net:AddressFamily.Ipv6)))
    print(net:address_text(net:broadcast()), net:address_text(net:all_nodes()), net:address_text(net:all_routers()))
    bad := net:ScopedAddress(net:broadcast(), "x")
    print(net:next_scoped_address(bad), net:previous_scoped_address(bad))
"#,
    );
    let mut expected = String::from(
        "0.0.0.0 ::\n127.0.0.1 ::1\n255.255.255.255 ff02::1 ff02::2\nErr(InvalidZone) Err(InvalidZone)\n",
    );
    for input in [
        "0.0.0.0",
        "10.0.0.1",
        "127.0.0.1",
        "169.254.1.1",
        "192.0.2.10",
        "224.0.0.255",
        "224.0.1.0",
        "239.255.255.255",
        "240.0.0.0",
        "255.255.255.255",
        "::",
        "::1",
        "::ffff:127.0.0.1",
        "1fff:ffff::",
        "2000::",
        "2001:0:0:1:0:0:1:0",
        "3fff:ffff::",
        "4000::",
        "fbff::",
        "fc00::",
        "fdff::",
        "fe00::",
        "fe7f:ffff::",
        "fe80::",
        "febf:ffff::",
        "fec0::",
        "feff:ffff::",
        "ff00::",
        "ff31::1",
        "ff02::1",
        "ff15::1",
        "ff0e::1",
        "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
    ] {
        let ip: IpAddr = input.parse().unwrap();
        let mut bytes = vec![255, 0];
        bytes.extend(ip.to_string().bytes());
        let (broadcast, interface, link, site, reserved) = match ip {
            IpAddr::V4(v) => {
                bytes.extend(v.octets());
                (
                    v.is_broadcast(),
                    false,
                    v.is_link_local() || v.octets()[..3] == [224, 0, 0],
                    false,
                    v.octets()[0] >= 240,
                )
            }
            IpAddr::V6(v) => {
                bytes.extend(v.octets());
                let scope = if v.is_multicast() {
                    v.octets()[1] & 15
                } else {
                    0
                };
                let first = v.segments()[0];
                (
                    false,
                    scope == 1,
                    v.is_unicast_link_local() || scope == 2,
                    scope == 5 || first >> 6 == 0x3fb,
                    matches!(first, 0..=0x1fff | 0x4000..=0xfbff | 0xfe00..=0xfe7f),
                )
            }
        };
        let multicast = ip.is_multicast();
        let unicast = !(multicast || broadcast || ip.is_unspecified());
        let global = unicast && !link && !ip.is_loopback();
        writeln!(source, "    inspect({input:?})").unwrap();
        writeln!(expected, "{bytes:?}").unwrap();
        writeln!(
            expected,
            "{unicast} {broadcast} {multicast} {interface} {link} {site} {global} {reserved}"
        )
        .unwrap();
    }
    for (ip, zone) in [
        ("::", "%Z"),
        ("::ffff:255.255.255.255", "%eth0"),
        ("fe80::ffff", "%en0"),
        ("ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff", "%1"),
    ] {
        let bits = u128::from(ip.parse::<Ipv6Addr>().unwrap());
        for (forward, n) in [(true, bits.checked_add(1)), (false, bits.checked_sub(1))] {
            writeln!(source, "    print(neighbor(\"{ip}{zone}\", {forward}))").unwrap();
            let text = n.map_or_else(
                || "end".to_string(),
                |b| format!("{}{zone}", Ipv6Addr::from(b)),
            );
            writeln!(expected, "Ok({text:?})").unwrap();
        }
    }
    source.push_str(
        "    print(neighbor(\"255.255.255.255\", true), neighbor(\"192.0.2.0\", false))\n",
    );
    expected.push_str("Ok(\"end\") Ok(\"192.0.1.255\")\n");
    let project = Project::new("net-scopes");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(
            result.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn net_port_endpoint_ascii_and_replacement() {
    let mut source = String::from(
        r#"import "phos_libs":net_ip as net

def inspect(input Slice[U8]) -> Result[Str, net:SocketAddressErr]:
    endpoint := net:parse_socket_address_ascii(input)?
    return net:socket_address_text(endpoint)?

def scope(input Slice[U8]) -> Result[Str, net:ScopedAddressErr]:
    parsed := net:parse_scoped_address_ascii(input)?
    return net:scoped_address_text(parsed)?

def main():
    data List[U8] := [255, 91, 58, 58, 49, 37, 97, 93, 58, 48, 48, 56, 48, 255]
    print(inspect(data[1..13]), inspect(data))
    print(scope(data[2..7]))
    octets List[U8] := [58,58,37,255]
    print(scope(octets))
    print(scope(octets[0..3]))
    print(scope(octets[0..2]))
    stray List[U8] := [91,58,58,37,255,93,58,48]
    print(inspect(stray))
    empty List[U8] := []
    print(inspect(empty))
    print(net:split_host_port("[::1]"))
    print(net:split_host_port("a-.:80"))
    print(net:split_host_port("a.-b:80"))
    bad List[U8] := [91, 58, 58, 93, 58, 54, 53, 53, 51, 54]
    print(inspect(bad))
    ipv4 := net:SocketAddress.Ipv4(net:Ipv4Addr(1,2,3,4), 65535)
    scoped := net:parse_scoped_address("fe80::a%eth0") || net:ScopedAddress(net:broadcast(), "")
    ipv6 := net:with_address(ipv4, scoped) || ipv4!copy
    print(net:socket_address_text(ipv6))
    changed := net:with_port(ipv6, 0) || ipv4!copy
    print(net:socket_address_text(changed))
    plain := net:ScopedAddress(net:broadcast(), "")
    reset := net:with_address(ipv6, plain) || ipv4!copy
    print(net:socket_address_text(reset))
    print(net:socket_address_text(ipv4))
    invalid := net:ScopedAddress(net:broadcast(), "x")
    print(net:with_address(ipv4, invalid))
    output List[U8] := [99]
    print(net:append_scoped_address_text(output!mut, invalid))
    print(output)
    print(net:append_scoped_address_text(output!mut, scoped))
    print(output)
    broken := net:SocketAddress.Ipv6(net:Ipv6Addr(0,0,0,0,0,0,0,1), 80, "/")
    print(net:with_port(broken, 2))
    print(net:parse_socket_address("[:::]:65536"))
    print(net:parse_socket_address("example.test:65536"))
"#,
    );
    let mut expected = String::from(
        r#"Ok("[::1%a]:80") Err(InvalidHostPort)
Ok("::1%a")
Err(InvalidZone)
Err(InvalidZone)
Ok("::")
Err(InvalidZone)
Err(InvalidHostPort)
Err(InvalidHostPort)
Err(InvalidHostPort)
Err(InvalidHostPort)
Err(PortOutOfRange)
Ok("[fe80::a%eth0]:65535")
Ok("[fe80::a%eth0]:0")
Ok("255.255.255.255:65535")
Ok("1.2.3.4:65535")
Err(InvalidZone)
Err(InvalidZone)
[99]
Ok(12)
[99, 102, 101, 56, 48, 58, 58, 97, 37, 101, 116, 104, 48]
Err(InvalidZone)
Err(InvalidAddress)
Err(PortOutOfRange)
"#,
    );
    // Longest possible numeric spelling plus a maximal zone, using the
    // borrowed byte entry points and the canonical Rust IPv6 oracle.
    let numeric = "ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255";
    let canonical = numeric.parse::<std::net::Ipv6Addr>().unwrap();
    let zone = "z".repeat(64);
    let literal = format!("{numeric}%{zone}");
    let endpoint = format!("[{literal}]:65535");
    assert_eq!(literal.len(), 110);
    for (name, value, operation, want) in [
        ("raw", literal, "scope", format!("{canonical}%{zone}")),
        (
            "socket",
            endpoint,
            "inspect",
            format!("[{canonical}%{zone}]:65535"),
        ),
    ] {
        writeln!(
            source,
            "    {name} List[U8] := {:?}\n    print({operation}({name}))",
            value.as_bytes()
        )
        .unwrap();
        writeln!(expected, "Ok({want:?})").unwrap();
    }
    let project = Project::new("net-port-ascii");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(
            result.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}
