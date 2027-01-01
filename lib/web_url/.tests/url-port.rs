use super::cli_project::Project;
use std::fmt::Write;

fn unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~".contains(&byte)
}

fn encode_reference(input: &str) -> String {
    let mut result = String::new();
    for byte in input.bytes() {
        if unreserved(byte) {
            result.push(char::from(byte));
        } else {
            write!(result, "%{byte:02X}").unwrap();
        }
    }
    result
}

fn escaped_bytes(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("%{byte:02X}")).collect()
}

#[test]
fn segment_percent_codec_reference_in_dev_and_prod() {
    let project = Project::new("url-segment-reference");
    let mut source = String::from(
        "import \"phos_libs\":web_url as url\nimport \"phos_libs\":text_string as text\n\ndef decoded_equals(encoded Str, original Str) -> Result[Bool, url:UrlErr]:\n    decoded := url:path_segment_decode(encoded)?\n    return decoded == original\n\ndef main():\n",
    );
    let mut expected = String::new();

    let mut samples: Vec<String> = [
        "",
        "a/b+c%",
        "hello world",
        "a?b#c",
        "café/東京🚀",
        ".",
        "..",
        "%2F",
        "x\0x",
        "\u{0080}\u{07ff}\u{0800}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~",
        "!$&'()*+,;=:@",
        "[foo]\\bar",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    samples.extend((0..=127).map(|value| char::from(value).to_string()));
    let mut word = 0x9d8a_43f2u32;
    for length in 1..=64 {
        let mut sample = String::new();
        while sample.chars().count() < length {
            word = word.wrapping_mul(1664525).wrapping_add(1013904223);
            if let Some(ch) = char::from_u32(word % 0x110000) {
                sample.push(ch);
            }
        }
        samples.push(sample);
    }
    samples.push("a/β+Café%東京🚀".repeat(256));

    for (index, sample) in samples.iter().enumerate() {
        let encoded = encode_reference(sample);
        let bytes = sample.as_bytes();
        writeln!(
            source,
            "    sample_{index} List[U8] := {bytes:?}\n    input_{index} := text:from_utf8(sample_{index}) || \"unexpected\"\n    print(url:path_segment_encode(input_{index}))\n    print(decoded_equals({encoded:?}, input_{index}))"
        )
        .unwrap();
        writeln!(expected, "Ok({encoded:?})\nOk(true)").unwrap();
    }

    // Every raw ASCII byte must be classified according to RFC 3986 pchar.
    for byte in 0..=127u8 {
        writeln!(
            source,
            "    raw_bytes_{byte} List[U8] := [{byte}]\n    raw_{byte} := text:from_utf8(raw_bytes_{byte}) || \"unexpected\"\n    print(decoded_equals(raw_{byte}, raw_{byte}))"
        )
        .unwrap();
        if unreserved(byte) || b"!$&'()*+,;=:@".contains(&byte) {
            expected.push_str("Ok(true)\n");
        } else if byte == b'%' {
            expected.push_str("Err(TruncatedEscape(0))\n");
        } else {
            expected.push_str("Err(InvalidCharacter(0))\n");
        }
    }

    for (encoded, plain) in [
        ("a+b", "a+b"),
        ("%2b%2F%25", "+/%"),
        ("a%252fb", "a%2fb"),
        ("%2e%2E", ".."),
        ("%c3%a4", "ä"),
        ("%f0%9f%9a%80", "🚀"),
        ("a!$&'()*+,;=:@", "a!$&'()*+,;=:@"),
    ] {
        writeln!(source, "    print(decoded_equals({encoded:?}, {plain:?}))").unwrap();
        expected.push_str("Ok(true)\n");
    }
    for (encoded, error) in [
        ("%", "TruncatedEscape(0)"),
        ("%A", "TruncatedEscape(0)"),
        ("a%", "TruncatedEscape(1)"),
        ("abc%2", "TruncatedEscape(3)"),
        ("%G0", "InvalidEscape(0)"),
        ("%0G", "InvalidEscape(0)"),
        ("%GG", "InvalidEscape(0)"),
        ("%+0", "InvalidEscape(0)"),
        ("% 0", "InvalidEscape(0)"),
        ("a%1x", "InvalidEscape(1)"),
        ("a/b", "InvalidCharacter(1)"),
        ("a?b", "InvalidCharacter(1)"),
        ("a#b", "InvalidCharacter(1)"),
        ("é", "InvalidCharacter(0)"),
        ("aä", "InvalidCharacter(1)"),
        ("a%20é", "InvalidCharacter(4)"),
        ("a\\b", "InvalidCharacter(1)"),
    ] {
        writeln!(source, "    print(url:path_segment_decode({encoded:?}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }

    // Every high byte alone, plus malformed multibyte sequences and offsets,
    // compared to Rust's independent UTF-8 validator.
    let mut invalid_utf8: Vec<Vec<u8>> = (128..=255).map(|byte| vec![byte]).collect();
    invalid_utf8.extend([
        vec![0xc0, 0xaf],
        vec![0xe0, 0x80, 0xaf],
        vec![0xed, 0xa0, 0x80],
        vec![0xf4, 0x90, 0x80, 0x80],
        vec![0xf5, 0x80, 0x80, 0x80],
        vec![0xc3],
        vec![0xe2, 0x82],
        vec![b'a', 0xff],
        vec![b'a', 0xc3],
        vec![b'a', 0xc2, b'b'],
        vec![0xc3, 0xa4, 0xf0, 0x9f],
    ]);
    for bytes in invalid_utf8 {
        let encoded = escaped_bytes(&bytes);
        let error = std::str::from_utf8(&bytes).unwrap_err();
        let kind = if error.error_len().is_some() {
            "InvalidUtf8"
        } else {
            "IncompleteUtf8"
        };
        writeln!(source, "    print(url:path_segment_decode({encoded:?}))").unwrap();
        writeln!(expected, "Err({kind}({}))", error.valid_up_to()).unwrap();
    }

    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let actual = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(actual.status.success(), "{profile}: {actual:?}");
        assert!(actual.stderr.is_empty(), "{profile}: {actual:?}");
        assert_eq!(
            String::from_utf8_lossy(&actual.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn segment_escape_offsets_and_one_pass() {
    let project = Project::new("url-segment-offsets");
    project.write(
        "offsets.phos",
        r#"import "phos_libs":web_url as url

def main():
    print(url:path_segment_decode("+"))
    print(url:path_segment_decode("%2b"))
    print(url:path_segment_decode("%2F"))
    print(url:path_segment_decode("%252F"))
    print(url:path_segment_decode("a+b%20c"))
    print(url:path_segment_decode("%41%42%G0"))
    print(url:path_segment_decode("%41%42%2"))
    print(url:path_segment_decode("%41%42/"))
    print(url:path_segment_decode("%41%42ä"))
    print(url:path_segment_decode("%C3%A4%FF"))
    print(url:path_segment_decode("%41%C3"))
    print(url:path_segment_decode("%C3%A4%F0%9F"))
    print(url:path_segment_decode("%FF%"))
"#,
    );
    let expected = concat!(
        "Ok(\"+\")\n",
        "Ok(\"+\")\n",
        "Ok(\"/\")\n",
        "Ok(\"%2F\")\n",
        "Ok(\"a+b c\")\n",
        "Err(InvalidEscape(6))\n",
        "Err(TruncatedEscape(6))\n",
        "Err(InvalidCharacter(6))\n",
        "Err(InvalidCharacter(6))\n",
        "Err(InvalidUtf8(2))\n",
        "Err(IncompleteUtf8(1))\n",
        "Err(IncompleteUtf8(2))\n",
        "Err(TruncatedEscape(3))\n",
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["offsets.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

fn assert_uri_profiles(tag: &str, source: &str, expected: &str) {
    let p = Project::new(tag);
    p.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
    }
}
#[test]
fn uri_reference_preserves_raw_components_and_empty_delimiters() {
    let mut source = String::from(
        r##"import "phos_libs":web_url as url
def roundtrip(value Str) -> Result[Str,url:UriErr]:
    parsed := url:uri_parse(value)?
    return url:uri_build(parsed)?
def main():
"##,
    );
    let mut expected = String::new();
    for input in [
        "",
        "?",
        "#",
        "?#",
        "//",
        "///",
        "file:///a",
        "file://",
        "scheme:",
        "mailto:user@example.test",
        "a/b:c",
        "../a/./b",
        "a//b/",
        "/a%2Fb/%252F",
        "http://example.test",
        "HTTP://Example.TEST:00080/p?x=&x=1#",
        "//@host:",
        "http://user:pass@example.test/p",
        "http://u%40x:p%3Ass@h:80/",
        "http://[::1]:443/",
        "http://[::]/",
        "http://[2001:DB8::FFFF]/",
        "http://[::ffff:192.0.2.1]/",
        "http://[ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff]/",
        "http://[1:2:3:4:5:6:192.0.2.1]:/",
        "http://[v1.a:!$&'()*+,;=]/",
        "http://[VABC.z]/",
        "//reg%2dname:123456789012345678901234567890/a",
        "a?x/y?z#q/r?s",
        "/a%FF?x=%C0%AF#%ff",
        "http://999.999.999.999/",
    ] {
        writeln!(source, "    print(roundtrip({input:?}))").unwrap();
        writeln!(expected, "Ok({input:?})").unwrap();
    }
    assert_uri_profiles("uri-raw-roundtrip", &source, &expected);
}

#[test]
fn uri_reference_structural_empty_vs_missing_and_validate_builder() {
    let source = r##"import "phos_libs":web_url as url
def inspect(value Str) -> Result[Bool,url:UriErr]:
    parsed := url:uri_parse(value)?
    print(parsed.scheme)
    match parsed.authority:
        Some(auth):
            print(auth.userinfo, auth.host, auth.literal, auth.port)
        None:
            print("no authority")
    print(parsed.path, parsed.query, parsed.fragment)
    return true
def main():
    print(inspect(""))
    print(inspect("s://@h:?#"))
    print(inspect("//[::1]:000/"))
    print(inspect("file:///"))
    print(url:uri_build(url:UriReference(None,None,"//h",None,None)))
    print(url:uri_build(url:UriReference(None,None,"a:b",None,None)))
    print(url:uri_build(url:UriReference(Some(""),None,"",None,None)))
    print(url:uri_build(url:UriReference(Some("x"),Some(url:UriAuthority(None,"h",false,None)),"relative",None,None)))
    print(url:uri_build(url:UriReference(Some("x"),Some(url:UriAuthority(None,"a@b",false,None)),"",None,None)))
    print(url:uri_build(url:UriReference(Some("x"),Some(url:UriAuthority(None,"h",false,Some("a"))),"",None,None)))
    print(url:uri_build(url:UriReference(None,None,"",Some("#"),None)))
    print(url:uri_build(url:UriReference(None,None,"%G0",None,None)))
    print(url:uri_build(url:UriReference(Some("x"),Some(url:UriAuthority(None,"::1",false,None)),"",None,None)))
    print(url:uri_build(url:UriReference(Some("x"),Some(url:UriAuthority(None,"invalid",true,None)),"",None,None)))
    print(url:uri_build(url:UriReference(Some("https"),Some(url:UriAuthority(Some("user%40x"),"host",false,Some(""))),"/a%2f",Some(""),Some(""))))
"##;
    let expected = concat!(
        "None\nno authority\n None None\nOk(true)\n",
        "Some(\"s\")\nSome(\"\") h false Some(\"\")\n Some(\"\") Some(\"\")\nOk(true)\n",
        "None\nNone ::1 true Some(\"000\")\n/ None None\nOk(true)\n",
        "Some(\"file\")\nNone  false None\n/ None None\nOk(true)\n",
        "Err(InvalidStructure)\nErr(InvalidStructure)\nErr(InvalidScheme(0))\n",
        "Err(InvalidStructure)\nErr(InvalidCharacter(1))\nErr(InvalidPort(0))\n",
        "Err(InvalidCharacter(0))\nErr(InvalidEscape(0))\nErr(InvalidCharacter(0))\nErr(InvalidHostLiteral(0))\n",
        "Ok(\"https://user%40x@host:/a%2f?#\")\n"
    );
    assert_uri_profiles("uri-fields-build", source, expected);
}

#[test]
fn uri_reference_rejects_malformed_authority_escape_and_ipv6() {
    let mut source = String::from(
        r##"import "phos_libs":web_url as url
def parse_status(value Str) -> Result[Bool,url:UriErr]:
    _parsed := url:uri_parse(value)?
    return true
def main():
"##,
    );
    let mut expected = String::new();
    for (input, error) in [
        ("1x:y", "InvalidScheme(0)"),
        (":x", "InvalidScheme(0)"),
        ("a%20:b", "InvalidScheme(1)"),
        ("http://[::1", "InvalidHostLiteral(7)"),
        ("http://[::1]x", "InvalidAuthority(12)"),
        ("http://[::1]:x", "InvalidPort(13)"),
        ("http://a@b@c", "InvalidAuthority(10)"),
        ("http://h:abc", "InvalidPort(9)"),
        ("http://h:1:2", "InvalidPort(10)"),
        ("http://host/ä", "InvalidCharacter(12)"),
        ("http://h/a b", "InvalidCharacter(10)"),
        ("a%?x", "TruncatedEscape(1)"),
        ("a%0G", "InvalidEscape(1)"),
        ("a#b#c", "InvalidCharacter(3)"),
        ("a\\b", "InvalidCharacter(1)"),
        ("http://h/%", "TruncatedEscape(9)"),
        ("http://u%Q0@h", "InvalidEscape(8)"),
        ("http://h?x=%G0", "InvalidEscape(11)"),
        ("http://[fe80::1%25en0]", "InvalidHostLiteral(8)"),
        ("http://[fe80::1%en0]", "InvalidHostLiteral(8)"),
        ("http://[1::2::3]", "InvalidHostLiteral(8)"),
        ("http://[1:2:3:4:5:6:7]", "InvalidHostLiteral(8)"),
        ("http://[1:2:3:4:5:6:7:8:9]", "InvalidHostLiteral(8)"),
        ("http://[1:2:3:4:5:6:7::8]", "InvalidHostLiteral(8)"),
        ("http://[::ffff:01.2.3.4]", "InvalidHostLiteral(8)"),
        ("http://[::ffff:256.2.3.4]", "InvalidHostLiteral(8)"),
        ("http://[v.z]", "InvalidHostLiteral(8)"),
        ("http://[v1.]", "InvalidHostLiteral(8)"),
        ("http://[v1.x%20]", "InvalidHostLiteral(8)"),
    ] {
        writeln!(source, "    print(parse_status({input:?}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    assert_uri_profiles("uri-invalid-reference", &source, &expected);
}

#[test]
fn uri_reference_handbook_and_size_bound() {
    let source = include_str!("examples-url.md")
        .split("```phos\n")
        .nth(2)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    assert_uri_profiles(
        "uri-handbook",
        source,
        "Some(\"https\") /a%2Fb Some(\"x=+\") Some(\"\")\nOk(\"https://example.test:00080/a%2Fb?x=+#\")\n",
    );
    let source = r#"import "phos_libs":web_url as url
def!rs large() -> Str:
    return rs() -> Str { "a".repeat(1048577) }
def main():
    print(url:uri_parse(large()))
    print(url:uri_build(url:UriReference(None,None,large(),None,None)))
"#;
    assert_uri_profiles("uri-limit", source, "Err(Capacity)\nErr(Capacity)\n");
}

#[test]
fn uri_ipv6_literals_match_rust_and_capacity_is_exact() {
    use std::net::Ipv6Addr;
    let mut source = String::from(
        r#"import "phos_libs":web_url as url
def roundtrip(value Str) -> Result[Str,url:UriErr]:
    parsed := url:uri_parse(value)?
    return url:uri_build(parsed)?
def!rs large(count Int) -> Str:
    return rs(count) -> Str { "a".repeat(count as usize) }
def same(value Str) -> Result[Bool,url:UriErr]:
    parsed := url:uri_parse(value)?
    built := url:uri_build(parsed)?
    return built == value
def size(value url:UriReference) -> Result[Int,url:UriErr]:
    built := url:uri_build(value)?
    return len(built)
def main():
"#,
    );
    let mut expected = String::new();
    let mut state = 0x9e3779b97f4a7c153add0b7a817c0a55_u128;
    let mut addresses = vec![
        Ipv6Addr::UNSPECIFIED,
        Ipv6Addr::LOCALHOST,
        Ipv6Addr::from(u128::MAX),
        Ipv6Addr::from(0x0000_0000_0000_0000_0000_ffff_c000_0201_u128),
    ];
    for _ in 0..64 {
        state = state.wrapping_mul(0xda942042e4dd58b5_u128).wrapping_add(1);
        addresses.push(Ipv6Addr::from(state));
    }
    for addr in addresses {
        let expanded = addr
            .segments()
            .map(|segment| format!("{segment:04X}"))
            .join(":");
        for raw in [addr.to_string(), expanded] {
            assert_eq!(raw.parse::<Ipv6Addr>().unwrap(), addr);
            let uri = format!("x://[{raw}]:/a%2f?#");
            writeln!(source, "    print(roundtrip({uri:?}))").unwrap();
            writeln!(expected, "Ok({uri:?})").unwrap();
        }
    }
    source.push_str(
        r#"    print(same(large(1048575)))
    print(same(large(1048576)))
    print(same(large(1048577)))
    print(size(url:UriReference(None,None,large(1048575),Some(""),None)))
    print(size(url:UriReference(None,None,large(1048576),Some(""),None)))
"#,
    );
    expected.push_str("Ok(true)\nOk(true)\nErr(Capacity)\nOk(1048576)\nErr(Capacity)\n");
    assert_uri_profiles("uri-ipv6-capacity-reference", &source, &expected);
}

#[test]
fn uri_raw_query_pairs_preserve_spelling_order_and_budgets() {
    let mut source = String::from(
        r#"import "phos_libs":web_url as url

def roundtrip(value Str, max_bytes Int, max_pairs Int) -> Result[Str,url:UriErr]:
    pairs := url:query_split(value,max_bytes,max_pairs)?
    return url:query_join(pairs,max_bytes,max_pairs)?

def main():
"#,
    );
    let mut expected = String::new();
    // Independent ordinary string reference, no decoding and no destination.
    for query in [
        "",
        "view",
        "view=",
        "tag=heating&tag=electrical",
        "name=Mira+Example&word=%C3%A4",
        "note=one=two&label=A%26B",
        "=value&=&&",
        "a&&b=&",
        "&",
        "color=red;size=small",
        "date=2026-12-29&label=a/b?c",
        "note=%25&label=%2b&label=%2B",
    ] {
        let pairs = if query.is_empty() {
            vec![]
        } else {
            query
                .split('&')
                .map(|field| match field.split_once('=') {
                    Some((name, value)) => {
                        format!("QueryPair {{ name: {name:?}, value: Some({value:?}) }}")
                    }
                    None => format!("QueryPair {{ name: {field:?}, value: None }}"),
                })
                .collect::<Vec<_>>()
        };
        let bytes = query.len();
        let count = pairs.len();
        writeln!(
            source,
            "    print(url:query_split({query:?},{bytes},{count}))"
        )
        .unwrap();
        writeln!(expected, "Ok([{}])", pairs.join(", ")).unwrap();
        writeln!(source, "    print(roundtrip({query:?},{bytes},{count}))").unwrap();
        writeln!(expected, "Ok({query:?})").unwrap();
        if bytes > 0 {
            writeln!(
                source,
                "    print(roundtrip({query:?},{},{count}))",
                bytes - 1
            )
            .unwrap();
            expected.push_str("Err(Capacity)\n");
        }
        if count > 0 {
            writeln!(
                source,
                "    print(roundtrip({query:?},{bytes},{}))",
                count - 1
            )
            .unwrap();
            expected.push_str("Err(Capacity)\n");
        }
    }
    source.push_str(
        r#"    pairs List[url:QueryPair] := [url:QueryPair("team",None),url:QueryPair("team",Some("")),url:QueryPair("name",Some("Mira+Example"))]
    print(url:query_join(pairs,27,3))
    print(url:query_join(pairs,28,2))
    print(url:query_join(pairs,28,3))
    print(url:query_join(pairs,28,3))
    empty List[url:QueryPair] := []
    print(url:query_join(empty,0,0))
    single List[url:QueryPair] := [url:QueryPair("",None)]
    print(url:query_join(single,0,1))
    print(url:query_split("",-1,0))
    print(url:query_split("",0,-1))
    print(url:query_join(empty,-1,0))
    print(url:query_join(empty,0,-1))
"#,
    );
    expected.push_str(
        "Err(Capacity)\nErr(Capacity)\nOk(\"team&team=&name=Mira+Example\")\nOk(\"team&team=&name=Mira+Example\")\nOk(\"\")\nErr(InvalidStructure)\nErr(Capacity)\nErr(Capacity)\nErr(Capacity)\nErr(Capacity)\n",
    );
    assert_uri_profiles("uri-raw-query-pairs", &source, &expected);
}

#[test]
fn uri_form_components_reference_and_exact_output_budgets() {
    let mut source =
        String::from("import \"phos_libs\":web_url as url\nimport \"phos_libs\":text_string as text\n\ndef main():\n");
    let mut expected = String::new();
    let decode_hex = |hex: &str| -> Vec<u8> {
        if hex == "-" {
            return vec![];
        }
        (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect()
    };
    for (index, row) in include_str!("../.dev/references/url_form_components.tsv")
        .lines()
        .enumerate()
    {
        let [plain, encoded]: [&str; 2] = row.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let data = decode_hex(plain);
        let plain = String::from_utf8(data.clone()).unwrap();
        let encoded = String::from_utf8(decode_hex(encoded)).unwrap();
        writeln!(
            source,
            "    bytes_{index} List[U8] := {data:?}\n    value_{index} := text:from_utf8(bytes_{index}) || \"reference failure\"\n    print(url:form_component_encode(value_{index},{}))\n    print(url:form_component_decode({encoded:?},{}))",
            encoded.len(),
            plain.len()
        )
        .unwrap();
        writeln!(expected, "Ok({encoded:?})\nOk({plain:?})").unwrap();
        if !plain.is_empty() {
            writeln!(
                source,
                "    print(url:form_component_encode(value_{index},{}))\n    print(url:form_component_decode({encoded:?},{}))",
                encoded.len() - 1,
                plain.len() - 1
            )
            .unwrap();
            expected.push_str("Err(Capacity)\nErr(Capacity)\n");
        }
    }
    source.push_str(
        r#"    print(url:form_component_decode("Mira%20Example",12))
    print(url:form_component_decode("A%2bB",3))
    print(url:form_component_decode("*-._~",5))
    print(url:form_component_decode("100%25",4))
    print(url:form_component_decode("literal%252B",10))
    print(url:form_component_decode("word%",8))
    print(url:form_component_decode("word%XZ",8))
    print(url:form_component_decode("two words",16))
    print(url:form_component_decode("M%C3",4))
    print(url:form_component_decode("M%FF",4))
    print(url:form_component_encode("",-1))
    print(url:form_component_decode("",-1))
    print(url:path_segment_decode("a+b"))
    print(url:query_split("q=a+b",5,1))
"#,
    );
    expected.push_str(concat!(
        "Ok(\"Mira Example\")\nOk(\"A+B\")\nOk(\"*-._~\")\n",
        "Ok(\"100%\")\nOk(\"literal%2B\")\nErr(TruncatedEscape(4))\n",
        "Err(InvalidEscape(4))\nErr(InvalidCharacter(3))\n",
        "Err(IncompleteUtf8(1))\nErr(InvalidUtf8(1))\n",
        "Err(Capacity)\nErr(Capacity)\nOk(\"a+b\")\n",
        "Ok([QueryPair { name: \"q\", value: Some(\"a+b\") }])\n"
    ));
    assert_uri_profiles("uri-form-component-reference", &source, &expected);
}

#[test]
fn uri_form_component_handbook_example() {
    let (_, section) = include_str!("examples-url.md")
        .split_once("## Einzelne Formular-Komponenten")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    assert_uri_profiles(
        "uri-form-component-handbook",
        source,
        "Ok(\"Mira+%2B+M%C3%A4rz\")\nOk(\"Mira + März\")\nOk(\"a+b\")\n",
    );
}

#[test]
fn uri_form_pairs_preserve_order_missing_empty_and_aggregate_budgets() {
    let mut source = String::from("import \"phos_libs\":web_url as url\n\ndef main():\n");
    let mut expected = String::new();
    let decode_hex = |hex: &str| -> String {
        if hex == "-" {
            return String::new();
        }
        let bytes: Vec<_> = (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect();
        String::from_utf8(bytes).unwrap()
    };
    for (index, row) in include_str!("../.dev/references/url_form_pairs.tsv")
        .lines()
        .enumerate()
    {
        let [raw, canonical, pairs]: [&str; 3] =
            row.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let raw = decode_hex(raw);
        let canonical = decode_hex(canonical);
        let pairs = if pairs == "~" {
            vec![]
        } else {
            pairs
                .split(',')
                .map(|field| {
                    let (name, value) = field.split_once(':').unwrap();
                    let name = decode_hex(name);
                    let value = (value != "~").then(|| decode_hex(value));
                    (name, value)
                })
                .collect::<Vec<_>>()
        };
        let count = pairs.len();
        let decoded: usize = pairs
            .iter()
            .map(|(name, value)| name.len() + value.as_ref().map_or(0, String::len))
            .sum();
        let formatted = pairs
            .iter()
            .map(|(name, value)| format!("FormPair {{ name: {name:?}, value: {value:?} }}"))
            .collect::<Vec<_>>()
            .join(", ");
        let constructed = pairs
            .iter()
            .map(|(name, value)| format!("url:FormPair({name:?},{value:?})"))
            .collect::<Vec<_>>()
            .join(",");
        writeln!(
            source,
            "    print(url:form_query_decode({raw:?},{},{decoded},{count}))\n    pairs_{index} List[url:FormPair] := [{constructed}]\n    print(url:form_query_encode(pairs_{index},{},{decoded},{count}))",
            raw.len(),
            canonical.len()
        )
        .unwrap();
        writeln!(expected, "Ok([{formatted}])\nOk({canonical:?})").unwrap();
        for (encoded_limit, decoded_limit, pair_limit) in [
            raw.len()
                .checked_sub(1)
                .map(|limit| (limit, decoded, count)),
            decoded
                .checked_sub(1)
                .map(|limit| (raw.len(), limit, count)),
            count
                .checked_sub(1)
                .map(|limit| (raw.len(), decoded, limit)),
        ]
        .into_iter()
        .flatten()
        {
            writeln!(
                source,
                "    print(url:form_query_decode({raw:?},{encoded_limit},{decoded_limit},{pair_limit}))"
            )
            .unwrap();
            expected.push_str("Err(Capacity)\n");
        }
        for (encoded_limit, decoded_limit, pair_limit) in [
            canonical
                .len()
                .checked_sub(1)
                .map(|limit| (limit, decoded, count)),
            decoded
                .checked_sub(1)
                .map(|limit| (canonical.len(), limit, count)),
            count
                .checked_sub(1)
                .map(|limit| (canonical.len(), decoded, limit)),
        ]
        .into_iter()
        .flatten()
        {
            writeln!(
                source,
                "    print(url:form_query_encode(pairs_{index},{encoded_limit},{decoded_limit},{pair_limit}))"
            )
            .unwrap();
            expected.push_str("Err(Capacity)\n");
        }
        writeln!(
            source,
            "    print(url:form_query_encode(pairs_{index},{},{decoded},{count}))",
            canonical.len()
        )
        .unwrap();
        writeln!(expected, "Ok({canonical:?})").unwrap();
    }
    source.push_str(
        r#"    print(url:form_query_decode("name=ok&note=heat/power",64,64,2))
    print(url:form_query_decode("file?=ok",64,64,1))
    print(url:form_query_decode("note=M%C3",64,64,1))
    print(url:form_query_decode("note=100%",64,64,1))
    single List[url:FormPair] := [url:FormPair("",None)]
    print(url:form_query_encode(single,0,0,1))
    empty List[url:FormPair] := []
    print(url:form_query_decode("",-1,0,0))
    print(url:form_query_decode("",0,-1,0))
    print(url:form_query_decode("",0,0,-1))
    print(url:form_query_encode(empty,-1,0,0))
    print(url:form_query_encode(empty,0,-1,0))
    print(url:form_query_encode(empty,0,0,-1))
"#,
    );
    expected.push_str(concat!(
        "Err(Component(1, false, InvalidCharacter(4)))\n",
        "Err(Component(0, true, InvalidCharacter(4)))\n",
        "Err(Component(0, false, IncompleteUtf8(1)))\n",
        "Err(Raw(TruncatedEscape(8)))\n",
        "Err(Raw(InvalidStructure))\n",
        "Err(Capacity)\nErr(Capacity)\nErr(Capacity)\n",
        "Err(Capacity)\nErr(Capacity)\nErr(Capacity)\n",
    ));
    assert_uri_profiles("uri-form-pairs-reference", &source, &expected);
}

#[test]
fn uri_form_pairs_handbook_example() {
    let (_, section) = include_str!("examples-url.md")
        .split_once("## Geordnete Formular-Paare")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    assert_uri_profiles(
        "uri-form-pairs-handbook",
        source,
        "[FormPair { name: \"tag\", value: Some(\"heat\") }, FormPair { name: \"tag\", value: Some(\"\") }, FormPair { name: \"flag\", value: None }, FormPair { name: \"label\", value: Some(\"Mira Example\") }]\nOk(\"tag=heat&tag=&flag&label=Mira+Example\")\n",
    );
}

#[test]
fn uri_local_metadata_raw_and_form_handbook_roundtrip() {
    let (_, section) = include_str!("examples-url.md")
        .split_once("## Beispiel: lokale Metadaten als rohe und dekodierte Paare")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    // Independently calculated canonical bytes and ordered pair representation.
    let encoded = "label=Notiz+M%C3%A4rz&label=Arbeit+%2B+Plan&flag&note=";
    assert_eq!(encoded.len(), 54);
    let expected = concat!(
        "label=Notiz+M%C3%A4rz&label=Arbeit+%2B+Plan&flag&note=\n",
        "[QueryPair { name: \"label\", value: Some(\"Notiz+M%C3%A4rz\") }, QueryPair { name: \"label\", value: Some(\"Arbeit+%2B+Plan\") }, QueryPair { name: \"flag\", value: None }, QueryPair { name: \"note\", value: Some(\"\") }]\n",
        "true\n",
        "[FormPair { name: \"label\", value: Some(\"Notiz März\") }, FormPair { name: \"label\", value: Some(\"Arbeit + Plan\") }, FormPair { name: \"flag\", value: None }, FormPair { name: \"note\", value: Some(\"\") }]\n",
    );
    assert_uri_profiles("uri-local-metadata-roundtrip", source, expected);
}
