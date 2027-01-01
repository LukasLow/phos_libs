use super::cli_project::Project;
use std::fmt::Write;

fn expect(source: &mut String, output: &mut String, bytes: &[u8], limit: i64, result: &str) {
    writeln!(
        source,
        "    print(headers:parse_headers({bytes:?}, {limit}))"
    )
    .unwrap();
    writeln!(output, "{result}").unwrap();
}

fn success(fields: &[(&[u8], &[u8])], consumed: usize) -> String {
    let fields = fields
        .iter()
        .map(|(name, value)| format!("HeaderField {{ name: {name:?}, value: {value:?} }}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!("Ok(HeaderBlock {{ fields: [{fields}], consumed: {consumed} }})")
}

fn run_both(name: &str, source: &str, expected: &str) {
    let project = Project::new(name);
    project.write("app.phos", source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
    }
}

#[test]
fn header_octets_match_independent_rfc_grammar() {
    let mut source = String::from("import \"phos_libs\":web_headers as headers\n\ndef main():\n");
    let mut output = String::new();
    // Independently classify each byte using Rust's ASCII predicate and a literal
    // token alphabet, rather than the parser's numeric ranges or state machine.
    let allowed_punctuation = b"!#$%&'*+-.^_`|~";
    for byte in 0_u8..=255 {
        let name_wire = [byte, b':', b'v', b'\r', b'\n', b'\r', b'\n'];
        let name_result = if byte.is_ascii_alphanumeric() || allowed_punctuation.contains(&byte) {
            success(&[(&[byte], b"v")], name_wire.len())
        } else if byte == b'\r' {
            "Err(InvalidLineEnding(1))".into()
        } else if byte == b'\n' {
            "Err(InvalidLineEnding(0))".into()
        } else {
            "Err(InvalidName(0))".into()
        };
        expect(&mut source, &mut output, &name_wire, 128, &name_result);
        let value_wire = [b'X', b':', byte, b'\r', b'\n', b'\r', b'\n'];
        let value_result = match byte {
            b'\r' => "Err(InvalidLineEnding(3))".into(),
            b'\n' => "Err(InvalidLineEnding(2))".into(),
            b' ' | b'\t' => success(&[(b"X", b"")], value_wire.len()),
            0..=31 | 127 => "Err(InvalidValue(2))".into(),
            _ => success(&[(b"X", &[byte])], value_wire.len()),
        };
        expect(&mut source, &mut output, &value_wire, 128, &value_result);
    }
    for byte in 0_u8..=127 {
        let opposite = if byte.is_ascii_uppercase() {
            byte.to_ascii_lowercase()
        } else {
            byte.to_ascii_uppercase()
        };
        for candidate in [opposite, byte.wrapping_add(1)] {
            writeln!(
                source,
                "    print(headers:header_name_eq([{byte}], [{candidate}]))"
            )
            .unwrap();
            writeln!(output, "{}", [byte].eq_ignore_ascii_case(&[candidate])).unwrap();
        }
    }
    run_both("headers-octets", &source, &output);
}

#[test]
fn header_blocks_preserve_order_and_enforce_exact_limits() {
    let mut source = String::from("import \"phos_libs\":web_headers as headers\n\ndef main():\n");
    let mut output = String::new();
    let fields: [(&[u8], &[u8]); 4] = [
        (b"Set-Cookie", b"a=1"),
        (b"set-cookie", b"b=2"),
        (b"X-Empty", b""),
        (b"X-Raw", b"one\t two\xff"),
    ];
    let bytes =
        b"Set-Cookie: a=1\r\nset-cookie:\tb=2 \t\r\nX-Empty:\t \r\nX-Raw:one\t two\xff\r\n\r\n";
    let valid = success(&fields, bytes.len());
    expect(&mut source, &mut output, bytes, bytes.len() as i64, &valid);
    let mut body = bytes.to_vec();
    body.extend_from_slice(b"\0\nbody\r\n");
    expect(&mut source, &mut output, &body, bytes.len() as i64, &valid);
    for end in 0..bytes.len() {
        expect(
            &mut source,
            &mut output,
            &bytes[..end],
            bytes.len() as i64,
            "Err(Incomplete)",
        );
    }
    for max in 1..bytes.len() {
        expect(
            &mut source,
            &mut output,
            &body,
            max as i64,
            "Err(LimitExceeded)",
        );
    }
    for max in [-1, 0] {
        expect(&mut source, &mut output, bytes, max, "Err(InvalidLimit)");
    }
    for (wire, error) in [
        (&b"X : value\r\n\r\n"[..], "Err(InvalidName(1))"),
        (b"X\r\n\r\n", "Err(InvalidName(1))"),
        (b"X: 1\r\n y: 2\r\n\r\n", "Err(InvalidName(6))"),
        (b"X: 1\n\n", "Err(InvalidLineEnding(4))"),
        (b"X: 1\rX\r\n", "Err(InvalidLineEnding(5))"),
        (b"X: 1\r", "Err(Incomplete)"),
        (b"X: 1\r\n", "Err(Incomplete)"),
    ] {
        expect(&mut source, &mut output, wire, 128, error);
    }
    // A field-section parser must preserve framing and routing ambiguity unchanged.
    // The full HTTP message layer, not this parser, must reject these combinations.
    let ambiguous = b"Host: one\r\nhost: two\r\nContent-Length: 1\r\ncontent-length: 2\r\nTransfer-Encoding: chunked\r\n\r\n";
    let ambiguity: [(&[u8], &[u8]); 5] = [
        (b"Host", b"one"),
        (b"host", b"two"),
        (b"Content-Length", b"1"),
        (b"content-length", b"2"),
        (b"Transfer-Encoding", b"chunked"),
    ];
    let preserved = success(&ambiguity, ambiguous.len());
    expect(
        &mut source,
        &mut output,
        ambiguous,
        ambiguous.len() as i64,
        &preserved,
    );
    // Build valid field blocks from independently owned name/value pairs.
    // Expected output comes from the original values and order, not a second parser.
    let names = [b"X-Id".as_slice(), b"x-id", b"Content-Type", b"Set-Cookie"];
    let values = [
        b"".as_slice(),
        b"zero",
        b"a:b",
        b"\x80\xff",
        b"a \t b",
        b"q=7",
    ];
    let mut seed = 0x351e_a3b2_u64;
    for index in 0..24 {
        let mut wire = Vec::new();
        let mut fields = Vec::new();
        for _ in 0..index % 9 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let name = names[((seed >> 32) as usize) % names.len()];
            let value = values[((seed >> 40) as usize) % values.len()];
            fields.push((name, value));
            wire.extend_from_slice(name);
            wire.extend_from_slice(b": \t");
            wire.extend_from_slice(value);
            wire.extend_from_slice(b"\t \r\n");
        }
        wire.extend_from_slice(b"\r\n");
        let expected = success(&fields, wire.len());
        expect(
            &mut source,
            &mut output,
            &wire,
            wire.len() as i64,
            &expected,
        );
    }
    let long_value = vec![b'x'; 1024];
    let mut long_wire = b"X:".to_vec();
    long_wire.extend_from_slice(&long_value);
    long_wire.extend_from_slice(b"\r\n\r\n");
    expect(
        &mut source,
        &mut output,
        &long_wire,
        32,
        "Err(LimitExceeded)",
    );
    let expected = success(&[(b"X", &long_value)], long_wire.len());
    expect(
        &mut source,
        &mut output,
        &long_wire,
        long_wire.len() as i64,
        &expected,
    );
    source.push_str("    input List[U8] := [99, 65, 58, 13, 10, 13, 10, 0]\n    print(headers:parse_headers(input[1..7], 6))\n    print(input == [99, 65, 58, 13, 10, 13, 10, 0])\n");
    writeln!(output, "{}\ntrue", success(&[(b"A", b"")], 6)).unwrap();
    run_both("headers-blocks", &source, &output);
}

#[test]
fn headers_require_the_declared_package_name() {
    let project = Project::new("header-namespace");
    project.write("qualified.phos", "from \"phos_libs\":web_headers import parse_headers\n\ndef main():\n    print(parse_headers([13, 10], 2))\n");
    assert!(
        project
            .invoke("check", &["qualified.phos"])
            .status
            .success()
    );
    project.write(
        "old.phos",
        "from \"headers\" import parse_headers\n\ndef main():\n    print(parse_headers([13, 10], 2))\n",
    );
    for profile in ["dev", "prod"] {
        let old = project.invoke("run", &["old.phos", "-p", profile]);
        assert!(
            !old.status.success(),
            "old top-level import accepted in {profile}: {old:?}"
        );
    }
}

#[test]
fn header_collection_mutations_preserve_order_and_raw_values() {
    let source = r#"import "phos_libs":web_headers as headers

def main():
    state := headers:headers()
    print(headers:header_append(state!mut, [65], [9,49,32]))
    print(headers:header_append(state!mut, [83,101,116,45,67,111,111,107,105,101], [97,61,49]))
    print(headers:header_append(state!mut, [66], [255,9,65]))
    print(headers:header_append(state!mut, [115,101,116,45,99,111,111,107,105,101], [98,61,50]))
    print(headers:header_append(state!mut, [67], []))
    print(headers:header_get_all(state, [83,69,84,45,67,79,79,75,73,69]))
    print(headers:header_get(state, [98]))
    copy := headers:header_get(state, [98]) || []
    copy.append(99)
    print(headers:header_get(state, [98]))
    print(headers:header_get(state, [0]))
    print(headers:header_contains(state, [97]))
    print(headers:header_count(state))
    for index in 0..headers:header_count(state):
        print(headers:header_at(state, index))
    print(headers:header_at(state, -1))
    print(headers:header_at(state, 5))
    print(headers:header_set(state!mut, [115,101,116,45,99,111,111,107,105,101], [99,61,51]))
    print(headers:header_get_all(state, [83,69,84,45,67,79,79,75,73,69]))
    print(headers:header_count(state))
    print(headers:header_at(state, 1))
    print(headers:header_at(state, 2))
    print(headers:header_set(state!mut, [66], [13,10]))
    print(headers:header_append(state!mut, [65,58], [49]))
    print(headers:header_remove(state!mut, [0]))
    print(headers:header_get(state, [98]))
    print(headers:header_remove(state!mut, [98]))
    print(headers:header_remove(state!mut, [98]))
    print(headers:header_contains(state, [98]))
    print(headers:header_set(state!mut, [90], [32,9]))
    print(headers:header_at(state, 3))
    print(headers:header_count(state))
"#;
    let expected = concat!(
        "Ok(true)\nOk(true)\nOk(true)\nOk(true)\nOk(true)\n",
        "[[97, 61, 49], [98, 61, 50]]\nSome([255, 9, 65])\nSome([255, 9, 65])\nNone\ntrue\n5\n",
        "Some(HeaderField { name: [65], value: [49] })\n",
        "Some(HeaderField { name: [83, 101, 116, 45, 67, 111, 111, 107, 105, 101], value: [97, 61, 49] })\n",
        "Some(HeaderField { name: [66], value: [255, 9, 65] })\n",
        "Some(HeaderField { name: [115, 101, 116, 45, 99, 111, 111, 107, 105, 101], value: [98, 61, 50] })\n",
        "Some(HeaderField { name: [67], value: [] })\nNone\nNone\n",
        "Ok(true)\n[[99, 61, 51]]\n4\n",
        "Some(HeaderField { name: [115, 101, 116, 45, 99, 111, 111, 107, 105, 101], value: [99, 61, 51] })\n",
        "Some(HeaderField { name: [66], value: [255, 9, 65] })\n",
        "Err(InvalidValue(-1, 0))\nErr(InvalidName(-1, 1))\nErr(InvalidName(-1, 0))\n",
        "Some([255, 9, 65])\nOk(1)\nOk(0)\nfalse\nOk(true)\n",
        "Some(HeaderField { name: [90], value: [] })\n4\n",
    );
    run_both("header-collection", source, expected);
}

#[test]
fn header_serialization_octets_and_boundaries_match_independent_rfc_rules() {
    let mut source = String::from(
        r#"import "phos_libs":web_headers as headers

def check(name List[U8]!take, value List[U8]!take):
    state := headers:Headers([headers:HeaderField(name!take, value!take)])
    print(headers:serialize_headers(state, headers:HeaderLimits(100,100,10,10,10)))

def main():
"#,
    );
    let mut expected = String::new();
    let punctuation = b"!#$%&'*+-.^_`|~";
    for octet in 0_u8..=255 {
        writeln!(source, "    check([{octet}], [118])").unwrap();
        if octet.is_ascii_alphanumeric() || punctuation.contains(&octet) {
            writeln!(
                expected,
                "Ok({:?})",
                [octet, b':', b' ', b'v', b'\r', b'\n', b'\r', b'\n']
            )
            .unwrap();
        } else {
            writeln!(expected, "Err(InvalidName(0, 0))").unwrap();
        }
        writeln!(source, "    check([88], [{octet}])").unwrap();
        if octet == b' ' || octet == b'\t' {
            writeln!(expected, "Ok({:?})", b"X: \r\n\r\n").unwrap();
        } else if octet < 32 || octet == 127 {
            writeln!(expected, "Err(InvalidValue(0, 0))").unwrap();
        } else {
            writeln!(
                expected,
                "Ok({:?})",
                [b'X', b':', b' ', octet, b'\r', b'\n', b'\r', b'\n']
            )
            .unwrap();
        }
    }
    source.push_str(r#"    check([], [32])
    state := headers:Headers([headers:HeaderField([88], [32,255,9,65,32]), headers:HeaderField([120], [])])
    print(headers:serialize_headers(state, headers:HeaderLimits(15,8,2,1,5)))
    print(headers:serialize_headers(state, headers:HeaderLimits(14,8,2,1,5)))
    print(headers:serialize_headers(state, headers:HeaderLimits(15,7,2,1,5)))
    print(headers:serialize_headers(state, headers:HeaderLimits(15,8,1,1,5)))
    print(headers:serialize_headers(state, headers:HeaderLimits(15,8,2,0,5)))
    print(headers:serialize_headers(state, headers:HeaderLimits(15,8,2,1,4)))
    print(headers:serialize_headers(state, headers:HeaderLimits(-1,8,2,1,5)))
    print(headers:serialize_headers(headers:headers(), headers:HeaderLimits(2,0,0,0,0)))
    print(headers:serialize_headers(headers:headers(), headers:HeaderLimits(1,0,0,0,0)))
    wire := headers:serialize_headers(state, headers:HeaderLimits(15,8,2,1,5)) || []
    wire.append(0)
    print(headers:parse_headers(wire, 15))
"#);
    let wire = b"X: \xff\tA\r\nx: \r\n\r\n";
    assert_eq!(wire.len(), 15);
    writeln!(expected, "Err(InvalidName(0, 0))\nOk({wire:?})").unwrap();
    expected.push_str(concat!(
        "Err(LimitExceeded(TotalBytes, 1, 14))\n",
        "Err(LimitExceeded(LineBytes, 0, 7))\n",
        "Err(LimitExceeded(Fields, 1, 1))\n",
        "Err(LimitExceeded(NameBytes, 0, 0))\n",
        "Err(LimitExceeded(ValueBytes, 0, 4))\n",
        "Err(InvalidLimits)\nOk([13, 10])\nErr(LimitExceeded(TotalBytes, -1, 1))\n",
    ));
    writeln!(
        expected,
        "{}",
        success(&[(b"X", b"\xff\tA"), (b"x", b"")], wire.len())
    )
    .unwrap();
    run_both("header-writer-octets", &source, &expected);
}

#[test]
fn header_json_metadata_handbook_roundtrip() {
    let source = include_str!("examples-http-headers.md")
        .split("## Beispiel: gewöhnliche JSON-Metadaten im Speicher")
        .nth(1)
        .unwrap()
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    // Independent literal ASCII field-section oracle: order, spelling,
    // values, exact CRLF and structural length, without an HTTP message.
    let wire = b"content-type: application/json\r\nAccept: application/json\r\naccept: text/plain\r\nX-Example-Label: journal\r\n\r\n";
    assert_eq!(wire.len(), 106);
    let expected = format!(
        "{wire:?}\n106\n4\nSome({:?})\n[{:?}, {:?}]\nSome({:?})\ntrue\nNone\nOk(())\n",
        b"application/json", b"application/json", b"text/plain", b"journal"
    );
    run_both("header-json-metadata-handbook", source, &expected);
}
