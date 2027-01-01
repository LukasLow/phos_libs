use super::cli_project::Project;
use std::fmt::Write as _;

// Derive the text independently from the unsigned 128-bit big-endian value,
// rather than sharing the Phos parser's nibble and separator loops.
fn reference_text(data: [u8; 16]) -> String {
    let hex = format!("{:032x}", u128::from_be_bytes(data));
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[test]
fn uuid_text_grammar_and_byte_order_match_reference() {
    // All byte values across the vectors, plus Nil, Max, and the RFC example.
    let mut cases = vec![[0; 16], [255; 16]];
    cases.push([
        0xf8, 0x1d, 0x4f, 0xae, 0x7d, 0xec, 0x11, 0xd0, 0xa7, 0x65, 0x00, 0xa0, 0xc9, 0x1e, 0x6b,
        0xf6,
    ]);
    assert_eq!(
        reference_text(cases[2]),
        "f81d4fae-7dec-11d0-a765-00a0c91e6bf6"
    );
    for block in 0..16 {
        cases.push(std::array::from_fn(|index| (block * 16 + index) as u8));
    }
    let mut source = String::from(
        "import \"phos_libs\":serialize_uuid as uuid\nimport \"phos_libs\":text_string as text\nfrom \"phos_libs\":serialize_uuid import UuidErr\n\ndef parse_status(value Str) -> Result[Int, UuidErr]:\n    _bytes := uuid:parse(value)?\n    return 0\n\ndef main():\n",
    );
    let mut expected = String::new();
    for (index, bytes) in cases.into_iter().enumerate() {
        let lower = reference_text(bytes);
        let upper = lower.to_ascii_uppercase();
        let mixed: String = lower
            .chars()
            .enumerate()
            .map(|(i, c)| {
                if i % 2 == 0 {
                    c.to_ascii_uppercase()
                } else {
                    c
                }
            })
            .collect();
        for input in [&lower, &upper, &mixed] {
            writeln!(&mut source, "    print(uuid:parse({input:?}))").unwrap();
            writeln!(&mut expected, "Ok({bytes:?})").unwrap();
        }
        // Format an independent binary fixture (not just parser output).
        writeln!(
            &mut source,
            "    bytes_{index} List[U8] := {bytes:?}\n    print(uuid:format(bytes_{index}))"
        )
        .unwrap();
        writeln!(&mut expected, "Ok({lower:?})").unwrap();
    }
    let base = "01234567-89ab-cdef-0123-456789abcdef";
    for input in [
        "",
        "0123456789abcdef0123456789abcdef",
        "{01234567-89ab-cdef-0123-456789abcdef}",
        "urn:uuid:01234567-89ab-cdef-0123-456789abcdef",
        "01234567-89ab-cdef-0123-456789abcde",
        "01234567-89ab-cdef-0123-456789abcdef0",
        " 01234567-89ab-cdef-0123-456789abcdef",
        "01234567-89ab-cdef-0123-456789abcdef ",
    ] {
        writeln!(&mut source, "    print(uuid:parse({input:?}))").unwrap();
        writeln!(&mut expected, "Err(InvalidTextLength({}))", input.len()).unwrap();
    }
    for (index, byte) in base.bytes().enumerate() {
        // Replace rather than delete so the parser must validate byte positions.
        let mut malformed = base.as_bytes().to_vec();
        malformed[index] = if byte == b'-' { b'0' } else { b'g' };
        let malformed = String::from_utf8(malformed).unwrap();
        writeln!(&mut source, "    print(uuid:parse({malformed:?}))").unwrap();
        let err = if byte == b'-' {
            "InvalidSeparator"
        } else {
            "InvalidHex"
        };
        writeln!(&mut expected, "Err({err}({index}))").unwrap();
        if byte != b'-' {
            let mut misplaced = base.as_bytes().to_vec();
            misplaced[index] = b'-';
            let misplaced = String::from_utf8(misplaced).unwrap();
            writeln!(&mut source, "    print(uuid:parse({misplaced:?}))").unwrap();
            writeln!(&mut expected, "Err(InvalidSeparator({index}))").unwrap();
        }
    }
    // Same 36-byte length, but non-ASCII UTF-8 is not a hex digit.
    source.push_str("    print(uuid:parse(\"é234567-89ab-cdef-0123-456789abcdef\"))\n");
    expected.push_str("Err(InvalidHex(0))\n");
    // Embedded NUL is not a digit; construct from known UTF-8 bytes.
    let mut nul = base.as_bytes().to_vec();
    nul[31] = 0;
    writeln!(
        &mut source,
        "    nul_bytes List[U8] := {nul:?}\n    nul_text := text:from_utf8(nul_bytes) || \"\"\n    print(uuid:parse(nul_text))"
    )
    .unwrap();
    expected.push_str("Err(InvalidHex(31))\n");
    // Incorrect binary sizes and a borrowed sub-slice from a larger list.
    for length in [0, 15, 17, 128] {
        let bytes = vec![0; length];
        writeln!(
            &mut source,
            "    wrong_{length} List[U8] := {bytes:?}\n    print(uuid:format(wrong_{length}))"
        )
        .unwrap();
        writeln!(&mut expected, "Err(InvalidByteLength({length}))").unwrap();
    }
    source.push_str(
        "    larger List[U8] := [99, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 99]\n    print(uuid:format(larger[1..17]))\n    print(larger)\n    status := parse_status(\"x\") || match err:\n        UuidErr.InvalidTextLength(actual): actual\n        UuidErr.InvalidSeparator(_): -1\n        UuidErr.InvalidHex(_): -2\n        UuidErr.InvalidByteLength(_): -3\n    print(status)\n",
    );
    expected.push_str(
        "Ok(\"00010203-0405-0607-0809-0a0b0c0d0e0f\")\n[99, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 99]\n1\n",
    );
    let project = Project::new("uuid-grammar");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn uuid_matches_go_encoding_hex_reference() {
    // Same fixed fixtures used by the independent Go encoding/hex check in
    // stdlib/uuid/TODO.md. Go is not a build or test dependency.
    let mut source = String::from("import \"phos_libs\":serialize_uuid as uuid\n\ndef main():\n");
    let mut expected = String::new();
    let mut valid = 0;
    let mut invalid = 0;
    for row in include_str!("../.dev/references/uuid-go-reference.txt").lines() {
        if row.is_empty() || row.starts_with('#') {
            continue;
        }
        let fields: Vec<_> = row.split('|').collect();
        match fields.as_slice() {
            ["ok", text, hex, canonical] => {
                assert_eq!(hex.len(), 32);
                let bytes: Vec<_> = (0..hex.len())
                    .step_by(2)
                    .map(|offset| u8::from_str_radix(&hex[offset..offset + 2], 16).unwrap())
                    .collect();
                // Parse text and independently format raw bytes: a matching
                // round trip alone could conceal a reversed byte order.
                writeln!(source, "    print(uuid:parse({text:?}))").unwrap();
                writeln!(expected, "Ok({bytes:?})").unwrap();
                writeln!(
                    source,
                    "    raw_{valid} List[U8] := {bytes:?}\n    print(uuid:format(raw_{valid}))"
                )
                .unwrap();
                writeln!(expected, "Ok({canonical:?})").unwrap();
                valid += 1;
            }
            [kind, text, position] => {
                let error = match *kind {
                    "separator" => "InvalidSeparator",
                    "hex" => "InvalidHex",
                    "length" => "InvalidTextLength",
                    _ => panic!("Invalid reference row: {row}"),
                };
                writeln!(source, "    print(uuid:parse({text:?}))").unwrap();
                writeln!(expected, "Err({error}({position}))").unwrap();
                invalid += 1;
            }
            _ => panic!("Invalid reference row: {row}"),
        }
    }
    assert_eq!((valid, invalid), (8, 17));
    let project = Project::new("uuid-go-hex-reference");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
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
fn uuid_fixed_value_network_order_and_version_neutral_metadata() {
    let project = Project::new("uuid-value");
    project.write(
        "main.phos",
        r#"import "phos_libs":serialize_uuid as uuid

def main():
    raw List[U8] := [99,0,17,34,51,68,85,102,119,136,153,170,187,204,221,238,255,99]
    value := uuid:from_bytes(raw[1..17]) || uuid:nil()
    print(uuid:to_bytes(value))
    print(uuid:format_value(value))
    again := uuid:parse_value("00112233-4455-6677-8899-AABBCCDDEEFF") || uuid:nil()
    print(uuid:compare(value,again) == 0)
    print(uuid:compare(value,uuid:nil()),uuid:compare(uuid:max(),value),uuid:compare(value,value))
    print(uuid:version(value),uuid:variant(value))
    print(uuid:format_value(uuid:nil()),uuid:format_value(uuid:max()))
    print(uuid:is_nil(uuid:nil()),uuid:is_max(uuid:max()),uuid:is_nil(value),uuid:is_max(value))
    print(uuid:version(uuid:nil()),uuid:variant(uuid:nil()))
    print(uuid:version(uuid:max()),uuid:variant(uuid:max()))
    ncs := uuid:parse_value("00000000-0000-f000-7fff-000000000000") || uuid:nil()
    microsoft := uuid:parse_value("00000000-0000-0000-dfff-000000000000") || uuid:nil()
    future := uuid:parse_value("00000000-0000-0000-e000-000000000000") || uuid:nil()
    print(uuid:version(ncs),uuid:variant(ncs),uuid:variant(microsoft),uuid:variant(future))
    print(uuid:from_bytes([1,2]))
    print(uuid:parse_value("00112233445566778899aabbccddeeff"))
    print(uuid:parse_value("00112233-4455-6677-8899-aabbccddeefg"))
    print(uuid:compare(uuid:Uuid(1,0),uuid:Uuid(0,18446744073709551615)))
    print(uuid:compare(uuid:Uuid(0,9223372036854775808),uuid:Uuid(0,9223372036854775807)))
"#,
    );
    let expected = concat!(
        "[0, 17, 34, 51, 68, 85, 102, 119, 136, 153, 170, 187, 204, 221, 238, 255]\n",
        "Ok(\"00112233-4455-6677-8899-aabbccddeeff\")\ntrue\n1 1 0\n6 Rfc9562\n",
        "Ok(\"00000000-0000-0000-0000-000000000000\") Ok(\"ffffffff-ffff-ffff-ffff-ffffffffffff\")\n",
        "true true false false\n0 Ncs\n15 Future\n15 Ncs Microsoft Future\n",
        "Err(InvalidByteLength(2))\nErr(InvalidTextLength(32))\nErr(InvalidHex(35))\n1\n1\n"
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn uuid_supplied_v4_v7_rfc_masks_timestamp_and_order() {
    let project = Project::new("uuid-supplied");
    project.write(
        "main.phos",
        r#"import "phos_libs":serialize_uuid as uuid

def main():
    v4 := uuid:v4_from_bytes([145,145,8,247,82,209,51,32,91,172,248,71,219,65,72,168]) || uuid:nil()
    print(uuid:format_value(v4),uuid:version(v4),uuid:variant(v4))
    print(uuid:v4_from_bytes([0]))
    print(uuid:v7_timestamp(v4))
    tail List[U8] := [204,195,88,196,220,12,12,7,57,143]
    v7 := uuid:v7_from_bytes(1645557742000,tail) || uuid:nil()
    print(uuid:format_value(v7),uuid:version(v7),uuid:variant(v7))
    print(uuid:v7_timestamp(v7))
    zero List[U8] := [0,0,0,0,0,0,0,0,0,0]
    ones List[U8] := [255,255,255,255,255,255,255,255,255,255]
    first := uuid:v7_from_bytes(0,zero) || uuid:nil()
    last := uuid:v7_from_bytes(281474976710655,ones) || uuid:nil()
    print(uuid:format_value(first),uuid:v7_timestamp(first))
    print(uuid:format_value(last),uuid:v7_timestamp(last))
    print(uuid:v7_from_bytes(-1,zero))
    print(uuid:v7_from_bytes(281474976710656,zero))
    print(uuid:v7_from_bytes(0,[0,1]))
    wrong := uuid:parse_value("017f22e2-79b0-7cc3-18c4-dc0c0c07398f") || uuid:nil()
    print(uuid:v7_timestamp(wrong))
    same1 := uuid:v7_from_bytes(10,zero) || uuid:nil()
    same2 := uuid:v7_from_bytes(10,ones) || uuid:nil()
    next := uuid:v7_from_bytes(11,zero) || uuid:nil()
    back := uuid:v7_from_bytes(9,ones) || uuid:nil()
    print(uuid:compare(same1,same2),uuid:compare(same2,next),uuid:compare(back,same1))
    repeated := uuid:v7_from_bytes(10,zero) || uuid:nil()
    print(uuid:compare(same1,repeated))
    unchanged := uuid:v4_from_bytes([255,255,255,255,255,255,255,255,255,255,255,255,255,255,255,255]) || uuid:nil()
    print(uuid:format_value(unchanged))
"#,
    );
    let expected = concat!(
        "Ok(\"919108f7-52d1-4320-9bac-f847db4148a8\") 4 Rfc9562\n",
        "Err(UuidErr(InvalidByteLength(1)))\nErr(NotV7)\n",
        "Ok(\"017f22e2-79b0-7cc3-98c4-dc0c0c07398f\") 7 Rfc9562\nOk(1645557742000)\n",
        "Ok(\"00000000-0000-7000-8000-000000000000\") Ok(0)\n",
        "Ok(\"ffffffff-ffff-7fff-bfff-ffffffffffff\") Ok(281474976710655)\n",
        "Err(InvalidTimestamp(-1))\nErr(InvalidTimestamp(281474976710656))\nErr(UuidErr(InvalidByteLength(2)))\nErr(NotV7)\n",
        "-1 -1 -1\n0\nOk(\"ffffffff-ffff-4fff-bfff-ffffffffffff\")\n"
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn uuid_explicit_text_forms_keep_canonical_parser_strict() {
    let project = Project::new("uuid-forms");
    project.write(
        "main.phos",
        r#"import "phos_libs":serialize_uuid as uuid

def main():
    compact := uuid:parse_compact("00112233445566778899AABBCCDDEEFF") || uuid:nil()
    urn := uuid:parse_urn("URN:UUID:00112233-4455-6677-8899-AABBCCDDEEFF") || uuid:nil()
    braced := uuid:parse_braced("{00112233-4455-6677-8899-AABBCCDDEEFF}") || uuid:nil()
    print(uuid:compare(compact,urn),uuid:compare(compact,braced))
    print(uuid:format_compact(compact))
    print(uuid:format_urn(compact))
    print(uuid:format_braced(compact))
    print(uuid:parse_compact("00112233-4455-6677-8899-aabbccddeeff"))
    print(uuid:parse_urn("urn:badx:00112233-4455-6677-8899-aabbccddeeff"))
    print(uuid:parse_urn("urn:uuid:00112233x4455-6677-8899-aabbccddeeff"))
    print(uuid:parse_urn("urn:uuid:00112233-4455-6677-8899-aabbccddeefg"))
    print(uuid:parse_braced("[00112233-4455-6677-8899-aabbccddeeff}"))
    print(uuid:parse_braced("{00112233-4455-6677-8899-aabbccddeeff]"))
    print(uuid:parse_braced("{00112233-4455-6677-8899-aabbccddeefg}"))
    print(uuid:parse_compact("-0112233445566778899aabbccddeeff"))
    print(uuid:parse_compact("é112233445566778899aabbccddeeff"))
    print(uuid:parse_value("urn:uuid:00112233-4455-6677-8899-aabbccddeeff"))
    print(uuid:parse_value("{00112233-4455-6677-8899-aabbccddeeff}"))
    print(uuid:parse_value("00112233445566778899aabbccddeeff"))
"#,
    );
    let expected = concat!(
        "0 0\nOk(\"00112233445566778899aabbccddeeff\")\n",
        "Ok(\"urn:uuid:00112233-4455-6677-8899-aabbccddeeff\")\n",
        "Ok(\"{00112233-4455-6677-8899-aabbccddeeff}\")\n",
        "Err(UuidErr(InvalidTextLength(36)))\nErr(InvalidPrefix(4))\n",
        "Err(UuidErr(InvalidSeparator(17)))\nErr(UuidErr(InvalidHex(44)))\n",
        "Err(InvalidWrapper(0))\nErr(InvalidWrapper(37))\nErr(UuidErr(InvalidHex(36)))\n",
        "Err(UuidErr(InvalidSeparator(0)))\nErr(UuidErr(InvalidHex(0)))\n",
        "Err(InvalidTextLength(45))\nErr(InvalidTextLength(38))\nErr(InvalidTextLength(32))\n"
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn uuid_fixed_value_handbook_example() {
    let source = include_str!("examples-uuid.md")
        .split("```phos\n")
        .nth(2)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("uuid-value-handbook");
    project.write("main.phos", source);
    let expected = concat!(
        "Ok(\"919108f7-52d1-4320-9bac-f847db4148a8\") 4 Rfc9562\n",
        "Ok(\"017f22e2-79b0-7cc3-98c4-dc0c0c07398f\") Ok(1645557742000)\n",
        "Ok(\"urn:uuid:017f22e2-79b0-7cc3-98c4-dc0c0c07398f\")\n",
        "Err(InvalidTimestamp(-1))\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}
