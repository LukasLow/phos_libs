use super::cli_project::Project;
use std::fmt::Write;

fn code_points(value: &str) -> Vec<u32> {
    value.chars().map(u32::from).collect()
}

// Independent character-based reference encoder. The Phos implementation
// operates on bytes instead; UTF-16 escape vectors use Rust's encode_utf16.
fn reference_json(value: &str) -> String {
    let mut result = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            '\u{8}' => result.push_str("\\b"),
            '\u{c}' => result.push_str("\\f"),
            '\n' => result.push_str("\\n"),
            '\r' => result.push_str("\\r"),
            '\t' => result.push_str("\\t"),
            '\0'..='\u{1f}' => write!(result, "\\u{:04x}", u32::from(ch)).unwrap(),
            other => result.push(other),
        }
    }
    result.push('"');
    result
}

fn escaped_utf16(value: &str) -> String {
    let mut result = String::from("\"");
    for unit in value.encode_utf16() {
        write!(result, "\\u{unit:04X}").unwrap();
    }
    result.push('"');
    result
}

#[test]
fn json_string_round_trip_and_reference_escaping() {
    let controls: String = (0..32).map(|n| char::from_u32(n).unwrap()).collect();
    let repeated = "aé😀\r\n\0\"\\/中".repeat(12);
    let mut random = 0x43f4_a29bu32;
    let generated: Vec<String> = (0..16)
        .map(|_| {
            let mut value = String::new();
            for _ in 0..32 {
                random = random.wrapping_mul(1664525).wrapping_add(1013904223);
                let point = random % 0x110000;
                if let Some(ch) = char::from_u32(point) {
                    value.push(ch);
                }
            }
            value
        })
        .collect();
    let inputs = [
        "",
        controls.as_str(),
        "\"\\/",
        "é😀e\u{301}👩🏽‍💻🇩🇪",
        "\u{7f}\u{80}\u{7ff}\u{800}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}",
        "\u{2028}\u{2029}\u{feff}</script>",
        repeated.as_str(),
    ];
    let mut source = String::from(
        r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def check(points List[Int], token List[Int], utf16 List[Int]):
    value := text:encode(points)
    encoded := json:encode_string(value) || ""
    print(encoded, json:decode_string(encoded))
    print(json:decode_string(text:encode(token)), json:decode_string(text:encode(utf16)))

def main():
"#,
    );
    let mut expected = String::new();
    for input in inputs
        .into_iter()
        .chain(generated.iter().map(String::as_str))
    {
        let token = reference_json(input);
        let utf16 = escaped_utf16(input);
        writeln!(
            source,
            "    check({:?}, {:?}, {:?})",
            code_points(input),
            code_points(&token),
            code_points(&utf16)
        )
        .unwrap();
        writeln!(
            expected,
            "{token} Ok({input:?})\nOk({input:?}) Ok({input:?})"
        )
        .unwrap();
    }
    writeln!(
        source,
        "    print(json:decode_string(text:encode({:?})))",
        code_points(r#""a\/b\u00e9""#)
    )
    .unwrap();
    writeln!(expected, "Ok(\"a/bé\")").unwrap();
    let project = Project::new("json-reference");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_string_rejects_malformed_tokens_at_byte_offsets() {
    let cases = [
        ("", "ExpectedQuote(0)"),
        ("null", "ExpectedQuote(0)"),
        (" \"\"", "ExpectedQuote(0)"),
        ("\u{feff}\"\"", "ExpectedQuote(0)"),
        ("\"", "UnexpectedEnd(1)"),
        ("\"a", "UnexpectedEnd(2)"),
        ("\"a\\", "UnexpectedEnd(3)"),
        ("\"é\\q\"", "InvalidEscape(4)"),
        (r#""\x""#, "InvalidEscape(2)"),
        (r#""\U1234""#, "InvalidEscape(2)"),
        (r#""\u+123""#, "InvalidHex(3)"),
        (r#""\u12""#, "InvalidHex(5)"),
        (r#""\u12"#, "UnexpectedEnd(5)"),
        (r#""\u12g4""#, "InvalidHex(5)"),
        (r#""\uD800""#, "InvalidSurrogate(1)"),
        (r#""\uDC00""#, "InvalidSurrogate(1)"),
        (r#""\uD800\u0041""#, "InvalidSurrogate(7)"),
        (r#""\uD800\uD800""#, "InvalidSurrogate(7)"),
        (r#""\uDC00\uD800""#, "InvalidSurrogate(1)"),
        (r#""\uD800\n""#, "InvalidSurrogate(1)"),
        (r#""\uD800\u12x4""#, "InvalidHex(11)"),
        (r#""\uD800\u12"#, "UnexpectedEnd(11)"),
        ("\"é\"false", "TrailingInput(4)"),
        ("\"ok\" ", "TrailingInput(4)"),
        ("\"\"\"\"", "TrailingInput(2)"),
        ("\"é\0\"", "RawControl(3)"),
        ("\"é😀\\uD800\\u00", "UnexpectedEnd(17)"),
        ("\"é😀\\uD800\\u0041\"", "InvalidSurrogate(13)"),
        ("\"😀\"x", "TrailingInput(6)"),
    ];
    let mut source = String::from(
        r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def main():
"#,
    );
    let mut expected = String::new();
    for (input, error) in cases {
        writeln!(
            source,
            "    print(json:decode_string(text:encode({:?})))",
            code_points(input)
        )
        .unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    for digits in ["", "0", "00", "000"] {
        let single = format!("\"\\u{digits}");
        let pair = format!("\"\\uD800\\u{digits}");
        for input in [single, pair] {
            writeln!(
                source,
                "    print(json:decode_string(text:encode({:?})))",
                code_points(&input)
            )
            .unwrap();
            writeln!(expected, "Err(UnexpectedEnd({}))", input.len()).unwrap();
        }
    }
    for control in 0..32 {
        writeln!(
            source,
            "    print(json:decode_string(text:encode([34, {control}, 34])))"
        )
        .unwrap();
        writeln!(expected, "Err(RawControl(1))").unwrap();
    }
    let project = Project::new("json-malformed");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_handbook_example() {
    let project = Project::new("json-handbook");
    let source = include_str!("examples-json.md")
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(\"\\\"ä😀\\\\n\\\"\")\nOk(\"😀\")\nErr(InvalidSurrogate(1))\nErr(TrailingInput(4))\n",
            "{profile}"
        );
    }
}

#[test]
fn json_borrowed_input_preserves_long_ascii_and_escapes() {
    let source = format!(
        r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def checked(value Str, expected Str, alternate Str):
    match json:encode_string(value):
        Ok(encoded): print(encoded == expected)
        Err(_error): print(false)
    match json:decode_string(expected):
        Ok(decoded): print(decoded == value)
        Err(_error): print(false)
    match json:decode_string(alternate):
        Ok(decoded): print(decoded == value)
        Err(_error): print(false)

def main():
    ascii := text:repeat(text:encode({:?}), 8192) || ""
    quoted_ascii := text:join(["\"", ascii!copy, "\""], "")
    checked(ascii, quoted_ascii, quoted_ascii)
    escaped := text:repeat(text:encode({:?}), 8192) || ""
    escaped_body := text:repeat(text:encode({:?}), 8192) || ""
    alternate_body := text:repeat(text:encode({:?}), 8192) || ""
    expected := text:join(["\"", escaped_body!take, "\""], "")
    alternate := text:join(["\"", alternate_body!take, "\""], "")
    checked(escaped, expected, alternate)
"#,
        code_points("abcXYZ0123456789"),
        code_points("a\"\\\n\r\t\0😀<&"),
        code_points(r#"a\"\\\n\r\t\u0000😀<&"#),
        code_points(r#"\u0061\u0022\\\n\r\t\u0000\uD83D\uDE00<&"#),
    );
    let project = Project::new("json-long-borrowed-input");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "true\ntrue\ntrue\ntrue\ntrue\ntrue\n",
            "{profile}"
        );
    }
}

#[test]
fn json_number_grammar_and_checked_conversion() {
    let mut source = String::from(
        "import \"phos_libs\":format_json as json\nimport \"phos_libs\":text_string as text\n\ndef main():\n",
    );
    let mut expected = String::new();
    for row in include_str!("../.dev/references/json_numbers.tsv").lines() {
        let (result, token) = row.strip_suffix("\t.").unwrap().split_once('\t').unwrap();
        writeln!(
            source,
            "    print(json:validate_number(text:encode({:?}), {}))",
            code_points(token),
            token.len()
        )
        .unwrap();
        writeln!(expected, "{result}").unwrap();
    }
    source.push_str(
        r#"    print(json:validate_number("0", -1))
    print(json:validate_number("0", 0))
    print(json:validate_number("123", 2))
    print(json:validate_number("é", 1))
    long_number := text:repeat("9", 8192) || ""
    print(json:validate_number(long_number, 8192))
    print(json:validate_number(long_number, 8191))
    print(json:number_as_int("9223372036854775807", 19))
    print(json:number_as_int("-9223372036854775808", 20))
    print(json:number_as_int("9223372036854775808", 19))
    print(json:number_as_int("-9223372036854775809", 20))
    print(json:number_as_int("9007199254740993", 16))
    print(json:number_as_int("-0", 2))
    print(json:number_as_int("1.0", 3))
    print(json:number_as_int("1e2", 3))
    print(json:number_as_int("+1", 2))
    print(json:number_as_float("1e9999", 6))
    print(json:number_as_float("1e-9999", 7))
    print(json:number_as_float("0.125", 5))
    print(json:number_as_float("-0", 2))
    print(json:number_as_float("9007199254740993", 16))
    print(json:number_as_float("NaN", 3))
    print(json:number_as_float("1.0", 2))
"#,
    );
    expected.push_str(
        "Err(InvalidLimit)\nErr(LimitExceeded(0))\nErr(LimitExceeded(2))\nErr(LimitExceeded(1))\nOk(())\nErr(LimitExceeded(8191))\nOk(9223372036854775807)\nOk(-9223372036854775808)\nErr(OutOfRange)\nErr(OutOfRange)\nOk(9007199254740993)\nOk(0)\nErr(NotInteger)\nErr(NotInteger)\nErr(InvalidNumber(0))\nErr(OutOfRange)\nOk(0.0)\nOk(0.125)\nOk(-0.0)\nOk(9007199254740992.0)\nErr(InvalidNumber(0))\nErr(LimitExceeded(2))\n",
    );
    let project = Project::new("json-number-grammar");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_recursive_value_ownership_and_exact_lexeme() {
    let source = r#"import "phos_libs":format_json as json

def main():
    values List[json:JsonValue] := [json:JsonValue.Null, json:JsonValue.Bool(true), json:JsonValue.Number("-0e+1"), json:JsonValue.String("é")]
    first := json:JsonMember(name="n", value=json:JsonValue.Array(values!take))
    second := json:JsonMember(name="n", value=json:JsonValue.Number("9007199254740993"))
    members List[json:JsonMember] := [first!take, second!take]
    print(json:JsonValue.Object(members!take))
"#;
    let project = Project::new("json-value-model");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Object([JsonMember { name: \"n\", value: Array([Null, Bool(true), Number(\"-0e+1\"), String(\"é\")]) }, JsonMember { name: \"n\", value: Number(\"9007199254740993\") }])\n",
            "{profile}"
        );
    }
}

#[test]
fn json_checked_object_preserves_order_and_rejects_duplicate_names() {
    let source = r#"import "phos_libs":format_json as json

def pair(name Str, other Str, count Int, bytes Int):
    first := json:JsonMember(name=name!copy, value=json:JsonValue.Null)
    second := json:JsonMember(name=other!copy, value=json:JsonValue.Bool(false))
    members List[json:JsonMember] := [first!take, second!take]
    print(json:object_from_members(members!take, count, bytes))

def main():
    empty List[json:JsonMember] := []
    print(json:object_from_members(empty!take, 0, 0))
    pair("z", "a", 2, 2)
    pair("x", "x", 2, 2)
    pair("", "", 2, 0)
    pair("é", "é", 2, 5)
    pair("é", "é", 2, 4)
    pair("a", "b", 1, 100)
    pair("a", "b", -1, 100)
    pair("a", "b", 2, -1)
    pair("é", "x", 2, 1)
"#;
    let project = Project::new("json-object-members");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(Object([]))\nOk(Object([JsonMember { name: \"z\", value: Null }, JsonMember { name: \"a\", value: Bool(false) }]))\nErr(DuplicateName(1))\nErr(DuplicateName(1))\nOk(Object([JsonMember { name: \"é\", value: Null }, JsonMember { name: \"e\\u{301}\", value: Bool(false) }]))\nErr(NameByteLimit(1))\nErr(MemberLimit(1))\nErr(InvalidLimit)\nErr(InvalidLimit)\nErr(NameByteLimit(0))\n",
            "{profile}"
        );
    }
}

#[test]
fn json_value_handbook_example() {
    let source = include_str!("examples-json.md")
        .split("```phos\n")
        .nth(2)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("json-value-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(())\nErr(TrailingInput(1))\nOk(9007199254740993)\nErr(OutOfRange)\nErr(DuplicateName(1))\n",
            "{profile}"
        );
    }
}

#[test]
fn json_document_selected_jsontestsuite_bytes() {
    let mut source = String::from(
        "import \"phos_libs\":format_json as json\n\ndef check(data List[U8]):\n    limits := json:JsonLimits(4096, 32, 4096, 4096, 4096, 256)\n    match json:parse_bytes(data, limits):\n        Ok(_value): print(true)\n        Err(_error): print(false)\n\ndef main():\n",
    );
    let mut expected = String::new();
    for row in include_str!("../.dev/references/json_documents_jts.tsv")
        .lines()
        .chain(include_str!("../.dev/references/json_documents_generated.tsv").lines())
    {
        let row = row.strip_suffix("\t.").unwrap();
        let mut fields = row.split('\t');
        let name = fields.next().unwrap();
        let accept = fields.next().unwrap();
        let hex = fields.next().unwrap();
        let bytes: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect();
        let bad_utf8 = match name {
            "n_array_a_invalid_utf8.json" => Some(2),
            "n_string_invalid-utf-8-in-escape.json" => Some(4),
            _ => None,
        };
        if let Some(offset) = bad_utf8 {
            writeln!(
                source,
                "    print(json:parse_bytes({bytes:?}, json:JsonLimits(64,8,64,64,64,8)))"
            )
            .unwrap();
            writeln!(expected, "Err(InvalidUtf8({offset}))").unwrap();
        }
        writeln!(source, "    check({bytes:?})").unwrap();
        writeln!(expected, "{accept}").unwrap();
    }
    let project = Project::new("json-document-jts");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_document_parser_semantics_positions_and_limits() {
    let source = r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def main():
    limits := json:JsonLimits(1000, 10, 100, 100, 100, 10)
    print(json:parse(" \t\r\n null \n", limits))
    print(json:parse("{\"name\": -0e+1,\"x\":[null,true,false, \"\\uD83D\\uDE00\"],\"z\":{}}", limits))
    print(json:parse("{\"é\":1,\"é\":2}", limits))
    print(json:parse("[1,]", limits))
    print(json:parse("{\"x\":1,}", limits))
    print(json:parse("[true false]", limits))
    print(json:parse("{\"x\" 1}", limits))
    print(json:parse("{\"x\":1,\"\\u0078\":2}", limits))
    print(json:parse("[01]", limits))
    print(json:parse(" [1e+]", limits))
    print(json:parse("[\"\\x\"]", limits))
    print(json:parse(" [\"\\uD800\"]", limits))
    print(json:parse("null true", limits))
    print(json:parse("  tru", limits))
    print(json:parse("", limits))
    print(json:parse_bytes([34,255,34], limits))
    print(json:parse("[]", json:JsonLimits(1,1,2,1,0,0)))
    print(json:parse("[]", json:JsonLimits(2,0,2,1,0,0)))
    print(json:parse("[]", json:JsonLimits(2,1,1,1,0,0)))
    print(json:parse("[]", json:JsonLimits(2,1,2,1,0,0)))
    print(json:parse("null", json:JsonLimits(4,0,1,3,0,0)))
    print(json:parse("null", json:JsonLimits(4,0,1,4,0,0)))
    print(json:parse("123", json:JsonLimits(3,0,1,2,0,0)))
    print(json:parse("\"é\"", json:JsonLimits(4,0,1,4,1,0)))
    print(json:parse("\"é\"", json:JsonLimits(4,0,1,4,2,0)))
    print(json:parse("\"\\u0061\"", json:JsonLimits(8,0,1,8,1,0)))
    print(json:parse("\"\\u0061\"", json:JsonLimits(8,0,1,8,6,0)))
    print(json:parse("[1]", json:JsonLimits(3,1,3,1,0,0)))
    print(json:parse("[1,2]", json:JsonLimits(5,1,5,1,0,1)))
    print(json:parse("{\"a\":1,\"b\":2}", json:JsonLimits(13,1,20,10,5,1)))
    print(json:parse("{\"a\":1}", json:JsonLimits(7,1,5,3,1,1)))
    print(json:parse("{\"a\":1}", json:JsonLimits(7,129,5,3,1,1)))
    print(json:parse("[]", json:JsonLimits(-1,1,2,1,0,0)))
    opens := text:repeat("[", 128) || ""
    closes := text:repeat("]", 128) || ""
    nested := text:join([opens!copy, "0", closes!copy], "")
    match json:parse(nested, json:JsonLimits(257,128,257,1,0,1)):
        Ok(_value): print(true)
        Err(error): print(error)
    deep := text:join([opens!take,"[0]",closes!take], "")
    print(json:parse(deep, json:JsonLimits(259,128,259,1,0,1)))
"#;
    let expected = r#"Ok(Null)
Ok(Object([JsonMember { name: "name", value: Number("-0e+1") }, JsonMember { name: "x", value: Array([Null, Bool(true), Bool(false), String("😀")]) }, JsonMember { name: "z", value: Object([]) }]))
Ok(Object([JsonMember { name: "é", value: Number("1") }, JsonMember { name: "e\u{301}", value: Number("2") }]))
Err(UnexpectedToken(3))
Err(UnexpectedToken(7))
Err(UnexpectedToken(6))
Err(UnexpectedToken(5))
Err(DuplicateName(7))
Err(InvalidNumber(2, TrailingInput(1)))
Err(InvalidNumber(5, InvalidNumber(3)))
Err(InvalidString(3, InvalidEscape(2)))
Err(InvalidString(3, InvalidSurrogate(1)))
Err(TrailingInput(5))
Err(UnexpectedEnd(5))
Err(UnexpectedEnd(0))
Err(InvalidUtf8(1))
Err(InputLimit(1))
Err(DepthLimit(0))
Err(TokenCountLimit(1))
Ok(Array([]))
Err(TokenByteLimit(3))
Ok(Null)
Err(TokenByteLimit(2))
Err(StringByteLimit(2))
Ok(String("é"))
Err(StringByteLimit(2))
Ok(String("a"))
Err(MemberLimit(1))
Err(MemberLimit(3))
Err(MemberLimit(7))
Ok(Object([JsonMember { name: "a", value: Number("1") }]))
Err(InvalidLimit)
Err(InvalidLimit)
true
Err(DepthLimit(128))
"#;
    let project = Project::new("json-document-boundaries");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_document_handbook_example() {
    let source = include_str!("examples-json.md")
        .split("```phos\n")
        .nth(3)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("json-document-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(Object([JsonMember { name: \"job\", value: Array([Null, Bool(true), Number(\"-0e+1\"), String(\"😀\")]) }]))\nErr(DuplicateName(7))\nErr(TrailingInput(5))\nErr(InvalidUtf8(1))\n",
            "{profile}"
        );
    }
}

#[test]
fn json_bounded_writer_order_escaping_and_roundtrip() {
    let source = r#"import "phos_libs":format_json as json
def main():
    plimits := json:JsonLimits(512, 8, 128, 128, 128, 16)
    wlimits := json:JsonWriteLimits(512,8,128,16,128,128,128)
    compact := json:JsonWriteOptions(0,false)
    ordered := json:JsonWriteOptions(0,true)
    pretty := json:JsonWriteOptions(2,true)
    parsed := json:parse("{\"z\":[null,true,false,-0e+1,\"é😀\\u0000\\n\"],\"a\":{\"y\":2,\"b\":9007199254740993},\"empty\":{}}", plimits)
    match parsed!take:
        Ok(value):
            print(json:stringify(value, wlimits, compact))
            print(json:stringify(value, wlimits, ordered))
            print(json:stringify(value, wlimits, pretty))
            match json:stringify(value,wlimits,ordered):
                Ok(encoded):
                    match json:parse(encoded,plimits):
                        Ok(again):
                            match json:stringify(again,wlimits,ordered):
                                Ok(reencoded): print(encoded == reencoded)
                                Err(_error): print(false)
                        Err(_error): print(false)
                Err(_error): print(false)
        Err(_error): print(false)
"#;
    let project = Project::new("json-writer-roundtrip");
    project.write("main.phos", source);
    let compact = r#"{"z":[null,true,false,-0e+1,"é😀\u0000\n"],"a":{"y":2,"b":9007199254740993},"empty":{}}"#;
    let ordered = r#"{"a":{"b":9007199254740993,"y":2},"empty":{},"z":[null,true,false,-0e+1,"é😀\u0000\n"]}"#;
    let pretty = r#"{
  "a": {
    "b": 9007199254740993,
    "y": 2
  },
  "empty": {},
  "z": [
    null,
    true,
    false,
    -0e+1,
    "é😀\u0000\n"
  ]
}"#;
    let expected = format!("Ok({compact:?})\nOk({ordered:?})\nOk({pretty:?})\ntrue\n");
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_writer_rejects_raw_invalid_budget_and_deep_trees_without_consuming() {
    let source = r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text
def main():
    limits := json:JsonWriteLimits(128,8,16,8,32,32,32)
    opts := json:JsonWriteOptions(0,false)
    print(json:stringify(json:JsonValue.Number("NaN"),limits,opts))
    print(json:stringify(json:JsonValue.Number("01"),limits,opts))
    print(json:stringify(json:JsonValue.Number("1e9999"),limits,opts))
    first := json:JsonMember(name="x",value=json:JsonValue.Null)
    second := json:JsonMember(name="x",value=json:JsonValue.Number("1"))
    members List[json:JsonMember] := [first!take,second!take]
    duplicate := json:JsonValue.Object(members!take)
    print(json:stringify(duplicate,limits,opts))
    print(json:stringify(duplicate,limits,json:JsonWriteOptions(0,true)))
    print(json:stringify(json:JsonValue.String(text:encode([233,10,0])),json:JsonWriteLimits(12,0,1,0,4,0,0),opts))
    print(json:stringify(json:JsonValue.String(text:encode([233,10,0])),json:JsonWriteLimits(11,0,1,0,4,0,0),opts))
    print(json:stringify(json:JsonValue.String(text:encode([233,10,0])),json:JsonWriteLimits(12,0,1,0,3,0,0),opts))
    print(json:stringify(json:JsonValue.Number("123"),json:JsonWriteLimits(3,0,1,0,0,2,0),opts))
    print(json:stringify(json:JsonValue.Null,json:JsonWriteLimits(4,0,0,0,0,0,0),opts))
    print(json:stringify(json:JsonValue.Null,limits,json:JsonWriteOptions(9,false)))
    print(json:stringify(json:JsonValue.Null,json:JsonWriteLimits(4,129,1,0,0,0,0),opts))
    leaf := json:JsonValue.Null
    for _index in 0..129:
        children List[json:JsonValue] := [leaf!take]
        leaf = json:JsonValue.Array(children!take)
    print(json:stringify(leaf,json:JsonWriteLimits(512,128,512,2,1,1,1),opts))
    # Caller still owns a raw tree, independent of failure; avoid deep
    # clone. 129 wrappers are small enough to drop in this test.
    print(json:stringify(leaf,json:JsonWriteLimits(512,0,512,2,1,1,1),opts))
"#;
    let expected = "Err(InvalidNumber(InvalidNumber(0)))\nErr(InvalidNumber(TrailingInput(1)))\nOk(\"1e9999\")\nErr(DuplicateName(1))\nErr(DuplicateName(1))\nOk(\"\\\"é\\\\n\\\\u0000\\\"\")\nErr(OutputLimit(11))\nErr(StringByteLimit)\nErr(NumberByteLimit)\nErr(NodeLimit)\nErr(InvalidIndent)\nErr(InvalidLimit)\nErr(DepthLimit(129))\nErr(DepthLimit(1))\n";
    let project = Project::new("json-writer-boundaries");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_writer_independent_exact_corpus() {
    let mut source = String::from(
        r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def check(data List[U8], compact Str, ordered Str):
    plimits := json:JsonLimits(4096, 32, 4096, 4096, 4096, 256)
    wlimits := json:JsonWriteLimits(16384, 32, 4096, 256, 4096, 4096, 4096)
    match json:parse_bytes(data,plimits):
        Ok(value):
            match json:stringify(value,wlimits,json:JsonWriteOptions(0,false)):
                Ok(encoded): print(encoded == compact)
                Err(_error): print(false)
            match json:stringify(value,wlimits,json:JsonWriteOptions(0,true)):
                Ok(encoded): print(encoded == ordered)
                Err(_error): print(false)
            match json:stringify(value,wlimits,json:JsonWriteOptions(2,true)):
                Ok(formatted):
                    match json:parse(formatted,json:JsonLimits(16384,32,8192,4096,4096,256)):
                        Ok(reparsed):
                            match json:stringify(reparsed,wlimits,json:JsonWriteOptions(0,true)):
                                Ok(encoded): print(encoded == ordered)
                                Err(_error): print(false)
                        Err(_error): print(false)
                Err(_error): print(false)
        Err(_error): print(false)

def main():
"#,
    );
    let mut expected = String::new();
    let decode_hex = |hex: &str| -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect()
    };
    for row in include_str!("../.dev/references/json_writer_expected.tsv").lines() {
        let fields: Vec<&str> = row.split('\t').collect();
        let data = decode_hex(fields[1]);
        let compact = String::from_utf8(decode_hex(fields[2])).unwrap();
        let ordered = String::from_utf8(decode_hex(fields[3])).unwrap();
        writeln!(
            source,
            "    check({data:?}, text:encode({:?}), text:encode({:?}))",
            code_points(&compact),
            code_points(&ordered)
        )
        .unwrap();
        expected.push_str("true\ntrue\ntrue\n");
    }
    let project = Project::new("json-writer-reference-corpus");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_writer_preflight_control_sizes_container_budgets_and_nested_raw_errors() {
    let source = r#"import "phos_libs":format_json as json
def main():
    plimits := json:JsonLimits(128,8,128,128,128,16)
    object := json:parse("{\"é\":0,\"b\":1}",plimits) || json:JsonValue.Null
    compact := json:JsonWriteOptions(0,false)
    ordered := json:JsonWriteOptions(0,true)
    print(json:stringify(object,json:JsonWriteLimits(64,8,3,2,2,1,3),ordered))
    print(json:stringify(object,json:JsonWriteLimits(64,8,3,2,2,1,2),ordered))
    print(json:stringify(object,json:JsonWriteLimits(64,8,3,2,1,1,3),compact))
    print(json:stringify(object,json:JsonWriteLimits(64,8,3,1,2,1,3),compact))
    print(json:stringify(object,json:JsonWriteLimits(64,8,2,2,2,1,3),compact))
    print(json:stringify(object,json:JsonWriteLimits(10,8,3,2,2,1,3),compact))
    value := json:parse("[0]",plimits) || json:JsonValue.Null
    print(json:stringify(value,json:JsonWriteLimits(7,1,2,1,0,1,0),json:JsonWriteOptions(2,false)))
    print(json:stringify(value,json:JsonWriteLimits(6,1,2,1,0,1,0),json:JsonWriteOptions(2,false)))
    children List[json:JsonValue] := [json:JsonValue.Number("Infinity")]
    nested := json:JsonValue.Array(children!take)
    print(json:stringify(nested,json:JsonWriteLimits(32,1,2,1,0,16,0),compact))
"#;
    let controls: String = (0..32).map(|p| char::from_u32(p).unwrap()).collect();
    let encoded = reference_json(&controls);
    let source = format!(
        "{source}    controls := json:JsonValue.String(text:encode({:?}))\n    print(json:stringify(controls,json:JsonWriteLimits({},0,1,0,32,0,0),compact))\n    print(json:stringify(controls,json:JsonWriteLimits({},0,1,0,32,0,0),compact))\n",
        code_points(&controls), encoded.len(), encoded.len() - 1
    )
    .replacen("import \"phos_libs\":format_json as json", "import \"phos_libs\":format_json as json\nimport \"phos_libs\":text_string as text", 1);
    let expected = format!(
        "Ok(\"{{\\\"b\\\":1,\\\"é\\\":0}}\")\nErr(NameByteLimit(1))\nErr(StringByteLimit)\nErr(MemberLimit)\nErr(NodeLimit)\nErr(OutputLimit(10))\nOk(\"[\\n  0\\n]\")\nErr(OutputLimit(6))\nErr(InvalidNumber(InvalidNumber(0)))\nOk({encoded:?})\nErr(OutputLimit({}))\n",
        encoded.len() - 1
    );
    let project = Project::new("json-writer-budget-preflight");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

// A small ordinary document with real UTF-8 bytes and nested containers.
// Every output budget below the independently generated full result must
// reject with that exact budget, even late in a formatted object/array.
// The same borrowed root is then reused for exact and larger budgets.
#[test]
fn json_writer_every_output_budget_preserves_root() {
    let source = r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def sweep(value json:JsonValue, expected Str, size Int, indent Int, sorted Bool):
    options := json:JsonWriteOptions(indent,sorted)
    valid := true
    for limit in 0..size:
        match json:stringify(value,json:JsonWriteLimits(limit,8,64,16,128,32,128),options):
            Ok(_encoded):
                valid = false
            Err(error):
                match error:
                    json:JsonWriteErr.OutputLimit(found):
                        if found != limit:
                            valid = false
                    _:
                        valid = false
    match json:stringify(value,json:JsonWriteLimits(size,8,64,16,128,32,128),options):
        Ok(encoded):
            if encoded != expected:
                valid = false
        Err(_error):
            valid = false
    match json:stringify(value,json:JsonWriteLimits(size + 1,8,64,16,128,32,128),options):
        Ok(encoded):
            if encoded != expected:
                valid = false
        Err(_error):
            valid = false
    print(valid)

def main():
"#;
    let mut source = String::from(source);
    let decode_hex = |hex: &str| -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect()
    };
    let mut fixture = include_str!("../.dev/references/json_writer_budget_sweep.tsv").lines();
    let input = decode_hex(fixture.next().unwrap());
    writeln!(
        source,
        "    value := json:parse_bytes({input:?},json:JsonLimits(4096,8,64,4096,4096,16)) || json:JsonValue.Null"
    )
    .unwrap();
    let mut expected = String::new();
    let mut cases = 0;
    for row in fixture {
        let [indent, sorted, output]: [&str; 3] =
            row.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let data = String::from_utf8(decode_hex(output)).unwrap();
        writeln!(
            source,
            "    sweep(value,text:encode({:?}),{},{indent},{sorted})",
            code_points(&data),
            data.len()
        )
        .unwrap();
        expected.push_str("true\n");
        cases += 1;
    }
    assert_eq!(cases, 18);
    let project = Project::new("json-writer-budget-sweep");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_writer_handbook_example() {
    let source = include_str!("examples-json.md")
        .split("```phos\n")
        .nth(4)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("json-writer-handbook");
    project.write("main.phos", source);
    let compact = r#"{"z":-0e+1,"a":[true,null]}"#;
    let pretty = r#"{
  "a": [
    true,
    null
  ],
  "z": -0e+1
}"#;
    let expected = format!(
        "Ok({compact:?})\nOk({pretty:?})\nErr(InvalidNumber(InvalidNumber(0)))\nErr(OutputLimit(2))\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_typed_path_access_is_bounded_and_does_not_consume_tree() {
    let project = Project::new("json-typed-path");
    project.write(
        "main.phos",
        r#"import "phos_libs":format_json as json

def main():
    root := json:parse("{\"a\":[null,{\"n\":1e2,\"s\":\"é\",\"b\":true}],\"z\":9007199254740993}", json:JsonLimits(1000,10,100,100,100,10)) || json:JsonValue.Null
    number List[json:JsonPathStep] := [json:JsonPathStep.Key("a"),json:JsonPathStep.Index(1),json:JsonPathStep.Key("n")]
    string List[json:JsonPathStep] := [json:JsonPathStep.Key("a"),json:JsonPathStep.Index(1),json:JsonPathStep.Key("s")]
    boolean List[json:JsonPathStep] := [json:JsonPathStep.Key("a"),json:JsonPathStep.Index(1),json:JsonPathStep.Key("b")]
    nullpath List[json:JsonPathStep] := [json:JsonPathStep.Key("a"),json:JsonPathStep.Index(0)]
    big List[json:JsonPathStep] := [json:JsonPathStep.Key("z")]
    empty List[json:JsonPathStep] := []
    limits := json:JsonAccessLimits(3,5,7,32)
    print(json:kind_at(root, empty, json:JsonAccessLimits(0,0,0,0)))
    print(json:object_length_at(root, empty, json:JsonAccessLimits(0,0,0,0)))
    print(json:kind_at(root, nullpath, limits))
    print(json:array_length_at(root, [json:JsonPathStep.Key("a")], limits))
    print(json:number_at(root, number, limits))
    print(json:int_at(root, number, limits))
    print(json:float_at(root, number, limits))
    print(json:string_at(root, string, json:JsonAccessLimits(3,5,7,2)))
    print(json:bool_at(root, boolean, limits))
    print(json:int_at(root, big, limits))
    print(json:number_at(root, big, limits))
    print(json:kind_at(root, string, json:JsonAccessLimits(3,5,7,0)))
    print(json:bool_at(root, string, json:JsonAccessLimits(3,5,7,0)))
    print(json:string_at(root, string, json:JsonAccessLimits(3,5,7,1)))
    print(json:number_at(root, number, json:JsonAccessLimits(3,5,7,2)))
    print(json:number_at(root, number, json:JsonAccessLimits(2,5,7,32)))
    print(json:number_at(root, number, json:JsonAccessLimits(3,4,7,32)))
    print(json:number_at(root, number, json:JsonAccessLimits(3,5,6,32)))
    print(json:kind_at(root, [json:JsonPathStep.Key("missing")], json:JsonAccessLimits(3,5,100,0)))
    print(json:kind_at(root, [json:JsonPathStep.Key("a"),json:JsonPathStep.Index(-1)], limits))
    print(json:kind_at(root, [json:JsonPathStep.Key("a"),json:JsonPathStep.Index(2)], limits))
    print(json:kind_at(root, [json:JsonPathStep.Index(0)], limits))
    print(json:kind_at(root, empty, json:JsonAccessLimits(129,0,0,0)))
    print(json:kind_at(root, empty, json:JsonAccessLimits(0,-1,0,0)))
    print(json:kind_at(root, empty, json:JsonAccessLimits(0,0,-1,0)))
    print(json:kind_at(root, empty, json:JsonAccessLimits(0,0,0,-1)))
    print(json:stringify(root, json:JsonWriteLimits(1000,10,100,10,100,100,100), json:JsonWriteOptions(0,false)))
"#,
    );
    let expected = concat!(
        "Ok(Object)\nOk(2)\nOk(Null)\nOk(2)\nOk(\"1e2\")\n",
        "Err(InvalidNumber(3, NotInteger))\nOk(100.0)\nOk(\"é\")\nOk(true)\n",
        "Ok(9007199254740993)\nOk(\"9007199254740993\")\nOk(String)\n",
        "Err(WrongKind(3, Bool, String))\nErr(ValueByteLimit(3, 1))\nErr(ValueByteLimit(3, 2))\n",
        "Err(StepLimit(2))\nErr(MemberLimit(2, 4))\nErr(NameByteLimit(2, 6))\n",
        "Err(MissingName(0))\nErr(IndexOutOfBounds(1, -1))\nErr(IndexOutOfBounds(1, 2))\n",
        "Err(WrongKind(0, Array, Object))\nErr(InvalidLimits)\nErr(InvalidLimits)\nErr(InvalidLimits)\nErr(InvalidLimits)\n",
        "Ok(\"{\\\"a\\\":[null,{\\\"n\\\":1e2,\\\"s\\\":\\\"é\\\",\\\"b\\\":true}],\\\"z\\\":9007199254740993}\")\n"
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
fn json_typed_path_raw_duplicate_number_and_unicode_policy() {
    let project = Project::new("json-typed-path-raw");
    project.write(
        "main.phos",
        r#"import "phos_libs":format_json as json

def main():
    member1 := json:JsonMember(name="x",value=json:JsonValue.Null)
    member2 := json:JsonMember(name="x",value=json:JsonValue.Bool(true))
    member3 := json:JsonMember(name="y",value=json:JsonValue.Number("-0"))
    members List[json:JsonMember] := [member1!take,member2!take,member3!take]
    raw := json:JsonValue.Object(members!take)
    limits := json:JsonAccessLimits(2,3,4,64)
    empty List[json:JsonPathStep] := []
    print(json:kind_at(raw, [json:JsonPathStep.Key("x")], limits))
    print(json:number_at(raw, [json:JsonPathStep.Key("y")], limits))
    print(json:object_length_at(raw, empty, limits))
    print(json:number_at(json:JsonValue.Number("NaN"), empty, limits))
    print(json:number_at(json:JsonValue.Number("01"), empty, limits))
    print(json:float_at(json:JsonValue.Number("1e9999"), empty, limits))
    print(json:int_at(json:JsonValue.Number("9223372036854775808"), empty, limits))
    unicode := json:parse("{\"é\":1,\"é\":2,\"a/b~\":3}",json:JsonLimits(100,10,20,20,20,10)) || json:JsonValue.Null
    print(json:int_at(unicode,[json:JsonPathStep.Key("é")],json:JsonAccessLimits(1,3,11,8)))
    print(json:int_at(unicode,[json:JsonPathStep.Key("é")],json:JsonAccessLimits(1,3,12,8)))
    print(json:int_at(unicode,[json:JsonPathStep.Key("a/b~")],json:JsonAccessLimits(1,3,13,8)))
    print(json:kind_at(unicode,[json:JsonPathStep.Key("é")],json:JsonAccessLimits(1,3,10,0)))
    print(json:kind_at(json:JsonValue.Number("NaN"),empty,json:JsonAccessLimits(0,0,0,0)))
    deep := json:JsonValue.Null
    steps List[json:JsonPathStep] := []
    for _index in 0..128:
        children List[json:JsonValue] := [deep!take]
        deep = json:JsonValue.Array(children!take)
        steps.append(json:JsonPathStep.Index(0))
    print(json:kind_at(deep,steps,json:JsonAccessLimits(128,0,0,0)))
    print(json:kind_at(deep,steps,json:JsonAccessLimits(127,0,0,0)))
    steps.append(json:JsonPathStep.Index(0))
    print(json:kind_at(deep,steps,json:JsonAccessLimits(128,0,0,0)))
"#,
    );
    let expected = concat!(
        "Err(DuplicateName(0))\nOk(\"-0\")\nOk(3)\n",
        "Err(InvalidNumber(0, InvalidNumber(0)))\nErr(InvalidNumber(0, TrailingInput(1)))\n",
        "Err(InvalidNumber(0, OutOfRange))\nErr(InvalidNumber(0, OutOfRange))\n",
        "Ok(1)\nOk(2)\nOk(3)\nErr(NameByteLimit(0, 10))\n",
        "Ok(Number)\nOk(Null)\nErr(StepLimit(127))\nErr(StepLimit(128))\n"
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
fn json_typed_path_handbook_example() {
    let source = include_str!("examples-json.md")
        .split("```phos\n")
        .nth(5)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("json-access-handbook");
    project.write("main.phos", source);
    let expected = "Ok(9007199254740993)\nOk(\"9007199254740993\")\nErr(WrongKind(3, Bool, Number))\nErr(IndexOutOfBounds(1, 1))\n";
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_lines_physical_records_and_absolute_budgets() {
    let mut source = String::from(
        r#"import "phos_libs":format_json as json

def scan(data List[U8]!take, total Int, line_size Int, count Int, document Int):
    opened := json:open_json_lines(data!take,json:JsonLinesLimits(total,line_size,count),json:JsonLimits(document,8,64,128,128,16))
    match opened!take:
        Err(error):
            print("open error",error)
        Ok(cursor):
            while true:
                result := json:next_json_line(cursor!mut)
                match result!take:
                    Err(error):
                        print("error",error)
                        print(json:next_json_line(cursor!mut))
                        return
                    Ok(entry):
                        match entry!take:
                            None:
                                print("eof")
                                print(json:next_json_line(cursor!mut))
                                return
                            Some(record):
                                print(record.line,record.byte_offset,json:stringify(record.value,json:JsonWriteLimits(512,8,64,16,128,128,128),json:JsonWriteOptions(0,false)))

def main():
"#,
    );
    let decode_hex = |hex: &str| -> Vec<u8> {
        if hex == "-" {
            return vec![];
        }
        (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect()
    };
    let mut expected = String::new();
    for (index, row) in include_str!("../.dev/references/json_lines_expected.tsv")
        .lines()
        .enumerate()
    {
        let [data, max_line, count, records]: [&str; 4] =
            row.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let data = decode_hex(data);
        writeln!(
            source,
            "    data_{index} List[U8] := {data:?}\n    scan(data_{index}!take,{},{max_line},{count},128)",
            data.len()
        )
        .unwrap();
        if records != "-" {
            for record in records.split(',') {
                let [line, start, value]: [&str; 3] =
                    record.split(':').collect::<Vec<_>>().try_into().unwrap();
                let text = String::from_utf8(decode_hex(value)).unwrap();
                writeln!(expected, "{line} {start} Ok({text:?})").unwrap();
            }
        }
        expected.push_str("eof\nOk(None)\n");
    }
    source.push_str(
        r#"    scan([49,10,50,10],3,1,2,128)
    scan([49,10,50,10],4,0,2,128)
    scan([49,10,50,50,10],5,1,2,128)
    scan([49,10,50,10],4,1,1,128)
    scan([49,10,10],3,2,2,128)
    scan([49,10,32,32,13,10],6,2,2,128)
    scan([49,10,50,32,51],5,3,2,128)
    scan([49,10,50,50],4,2,2,1)
    scan([49,13,10,50,13],5,1,2,128)
    scan([], -1,0,0,128)
    scan([],0,-1,0,128)
    scan([],0,0,-1,128)
    scan([],0,0,0,-1)
"#,
    );
    expected.push_str(concat!(
        "open error InputLimit(3)\n",
        "error LineLimit(1, 0)\nErr(LineLimit(1, 0))\n",
        "1 0 Ok(\"1\")\nerror LineLimit(2, 3)\nErr(LineLimit(2, 3))\n",
        "1 0 Ok(\"1\")\nerror RecordLimit(2, 2)\nErr(RecordLimit(2, 2))\n",
        "1 0 Ok(\"1\")\nerror Record(2, 2, UnexpectedEnd(0))\nErr(Record(2, 2, UnexpectedEnd(0)))\n",
        "1 0 Ok(\"1\")\nerror Record(2, 4, UnexpectedEnd(2))\nErr(Record(2, 4, UnexpectedEnd(2)))\n",
        "1 0 Ok(\"1\")\nerror Record(2, 4, TrailingInput(2))\nErr(Record(2, 4, TrailingInput(2)))\n",
        "1 0 Ok(\"1\")\nerror Record(2, 3, InputLimit(1))\nErr(Record(2, 3, InputLimit(1)))\n",
        "1 0 Ok(\"1\")\nerror LineLimit(2, 4)\nErr(LineLimit(2, 4))\n",
        "open error InvalidLimit\nopen error InvalidLimit\nopen error InvalidLimit\nopen error InvalidLimit\n",
    ));
    let project = Project::new("json-lines-physical-records");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_lines_handbook_example() {
    let (_, section) = include_str!("examples-json.md")
        .split_once("## Explizite JSON Lines")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("json-lines-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "1 0 Ok(\"1\")\n2 3 Ok(\"2\")\nOk(())\n",
            "{profile}"
        );
    }
}

#[test]
fn json_lines_writer_compact_reference_and_terminal_byte_budget() {
    let mut source = String::from(
        r#"import "phos_libs":format_json as json

def check(value json:JsonValue, size Int, sorted Bool):
    options := json:JsonWriteOptions(0,sorted)
    print(json:stringify_json_line(value,json:JsonWriteLimits(size,8,64,16,128,128,128),options))
    print(json:stringify_json_line(value,json:JsonWriteLimits(size - 1,8,64,16,128,128,128),options))
    print(json:stringify_json_line(value,json:JsonWriteLimits(0,8,64,16,128,128,128),options))
    print(json:stringify_json_line(value,json:JsonWriteLimits(size + 1,8,64,16,128,128,128),options))
    print(json:stringify(value,json:JsonWriteLimits(size - 1,8,64,16,128,128,128),options))

def main():
"#,
    );
    let decode_hex = |hex: &str| -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect()
    };
    let mut expected = String::new();
    for (index, row) in include_str!("../.dev/references/json_lines_writer_expected.tsv")
        .lines()
        .enumerate()
    {
        let [data, compact, ordered]: [&str; 3] =
            row.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let data = decode_hex(data);
        writeln!(
            source,
            "    value_{index} := json:parse_bytes({data:?},json:JsonLimits(512,8,64,128,128,16)) || json:JsonValue.Null"
        )
        .unwrap();
        for (encoded, sorted) in [(compact, false), (ordered, true)] {
            let line = String::from_utf8(decode_hex(encoded)).unwrap();
            let body = line.strip_suffix('\n').unwrap();
            assert!(!body.contains('\n'));
            let size = line.len();
            writeln!(source, "    check(value_{index}, {size}, {sorted})").unwrap();
            writeln!(
                expected,
                "Ok({line:?})\nErr(OutputLimit({}))\nErr(OutputLimit(0))\nOk({line:?})\nOk({body:?})",
                size - 1
            )
            .unwrap();
        }
    }
    source.push_str(
        r#"    print(json:stringify_json_line(json:JsonValue.Null,json:JsonWriteLimits(32,8,64,16,128,128,128),json:JsonWriteOptions(2,false)))
    print(json:stringify_json_line(json:JsonValue.Null,json:JsonWriteLimits(-1,8,64,16,128,128,128),json:JsonWriteOptions(2,false)))
    print(json:stringify_json_line(json:JsonValue.Null,json:JsonWriteLimits(32,8,0,16,128,128,128),json:JsonWriteOptions(0,false)))
    print(json:stringify_json_line(json:JsonValue.String("März"),json:JsonWriteLimits(32,8,64,16,4,128,128),json:JsonWriteOptions(0,false)))
"#,
    );
    expected
        .push_str("Err(InvalidIndent)\nErr(InvalidLimit)\nErr(NodeLimit)\nErr(StringByteLimit)\n");
    let project = Project::new("json-lines-writer-reference");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_lines_writer_handbook_example() {
    let (_, section) = include_str!("examples-json.md")
        .split_once("## Einzelne JSON-Lines-Zeile schreiben")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("json-lines-writer-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(\"\\\"März\\\\nKeller\\\"\\n\")\nErr(OutputLimit(15))\n",
            "{profile}"
        );
    }
}

#[test]
fn json_lexical_token_cursor_spans_payloads_and_budgets() {
    let source = r#"import "phos_libs":format_json as json

def scan(data List[U8]!take, total Int, count Int, token_bytes Int, string_bytes Int):
    opened := json:open_json_tokens(data!take,json:JsonTokenLimits(total,count,token_bytes,string_bytes))
    match opened!take:
        Err(error):
            print("open error",error)
        Ok(cursor):
            while true:
                result := json:next_json_token_value(cursor!mut)
                match result!take:
                    Err(error):
                        print("error",error)
                        print(json:next_json_token_value(cursor!mut))
                        return
                    Ok(entry):
                        match entry!take:
                            None:
                                print("eof")
                                print(json:next_json_token_value(cursor!mut))
                                return
                            Some(token):
                                print(token.begin,token.end,token.value)

def main():
    data_0 List[U8] := [32, 91, 110, 117, 108, 108, 44, 116, 114, 117, 101, 44, 102, 97, 108, 115, 101, 44, 45, 49, 46, 50, 53, 101, 43, 50, 44, 34, 65, 92, 117, 48, 48, 69, 52, 34, 44, 123, 34, 120, 34, 58, 48, 125, 93, 13, 10]
    scan(data_0!take,47,17,64,64)
    data_1 List[U8] := [123, 34, 77, 195, 164, 114, 122, 34, 58, 34, 75, 101, 108, 108, 101, 114, 34, 44, 34, 97, 34, 58, 91, 93, 125]
    scan(data_1!take,25,10,64,64)
    data_2 List[U8] := [32, 9, 13, 10]
    scan(data_2!take,4,0,64,64)
    data_3 List[U8] := [110, 117, 108, 108, 116, 114, 117, 101]
    scan(data_3!take,8,2,64,64)
    scan([49,32,50],2,2,1,0)
    scan([49,32,50],3,1,1,0)
    scan([32,49,50],3,2,1,0)
    scan([34,97,98,34],4,1,4,1)
    scan([34,97,98,34],4,1,3,2)
    scan([34,97,98,34],4,1,4,2)
    scan([32],1,0,0,0)
    scan([49],1,1,0,0)
    scan([], -1,0,0,0)
    scan([],0,-1,0,0)
    scan([],0,0,-1,0)
    scan([],0,0,0,-1)
"#;
    let expected = r#"1 2 ArrayStart
2 6 Null
6 7 Comma
7 11 Bool(true)
11 12 Comma
12 17 Bool(false)
17 18 Comma
18 26 Number("-1.25e+2")
26 27 Comma
27 36 String("Aä")
36 37 Comma
37 38 ObjectStart
38 41 String("x")
41 42 Colon
42 43 Number("0")
43 44 ObjectEnd
44 45 ArrayEnd
eof
Ok(None)
0 1 ObjectStart
1 8 String("März")
8 9 Colon
9 17 String("Keller")
17 18 Comma
18 21 String("a")
21 22 Colon
22 23 ArrayStart
23 24 ArrayEnd
24 25 ObjectEnd
eof
Ok(None)
eof
Ok(None)
0 4 Null
4 8 Bool(true)
eof
Ok(None)
open error Parse(InputLimit(2))
0 1 Number("1")
error Parse(TokenCountLimit(2))
Err(Parse(TokenCountLimit(2)))
error Parse(TokenByteLimit(2))
Err(Parse(TokenByteLimit(2)))
error Parse(StringByteLimit(2))
Err(Parse(StringByteLimit(2)))
error Parse(TokenByteLimit(3))
Err(Parse(TokenByteLimit(3)))
0 4 String("ab")
eof
Ok(None)
eof
Ok(None)
error Parse(TokenByteLimit(0))
Err(Parse(TokenByteLimit(0)))
open error Parse(InvalidLimit)
open error Parse(InvalidLimit)
open error Parse(InvalidLimit)
open error Parse(InvalidLimit)
"#;
    let project = Project::new("json-lexical-token-cursor");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_lexical_token_handbook_example() {
    let (_, section) = include_str!("examples-json.md")
        .split_once("## Lexikalische Tokens lesen")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("json-lexical-token-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "0 1 ArrayStart\n1 2 Number(\"1\")\n2 3 Comma\n3 4 Number(\"2\")\n4 5 ArrayEnd\nOk(())\n",
            "{profile}"
        );
    }
}

#[test]
fn json_lexical_token_writer_exact_codec_and_limits() {
    let mut source = String::from(
        r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def check(value json:JsonTokenValue, points List[Int], cap Int, string_cap Int, number_cap Int):
    expected := text:encode(points)
    print(json:stringify_json_token_value(value,cap,string_cap,number_cap) == Ok(expected!copy))
    print(json:stringify_json_token_value(value,cap - 1,string_cap,number_cap))
    print(json:stringify_json_token_value(value,cap + 1,string_cap,number_cap) == Ok(expected))

def main():
"#,
    );
    let mut expected = String::new();
    for (variant, token) in [
        ("Null", "null"),
        ("Bool(true)", "true"),
        ("Bool(false)", "false"),
        ("ArrayStart", "["),
        ("ArrayEnd", "]"),
        ("ObjectStart", "{"),
        ("ObjectEnd", "}"),
        ("Colon", ":"),
        ("Comma", ","),
        ("Number(\"-0.125e+009\")", "-0.125e+009"),
        ("Number(\"0\")", "0"),
        (
            "Number(\"123456789012345678901234567890\")",
            "123456789012345678901234567890",
        ),
    ] {
        let cap = token.len();
        writeln!(
            source,
            "    check(json:JsonTokenValue.{variant},{:?},{cap},0,{cap})",
            code_points(token)
        )
        .unwrap();
        writeln!(expected, "true\nErr(OutputLimit({}))\ntrue", cap - 1).unwrap();
    }
    let controls: String = (0..32).map(|n| char::from_u32(n).unwrap()).collect();
    for input in [
        "",
        "März 😀 e\u{301}",
        "Quote \" and \\ tab\t",
        controls.as_str(),
        "a/b",
    ] {
        let token = reference_json(input);
        let cap = token.len();
        writeln!(
            source,
            "    check(json:JsonTokenValue.String(text:encode({:?})),{:?},{cap},{},0)",
            code_points(input),
            code_points(&token),
            input.len()
        )
        .unwrap();
        writeln!(expected, "true\nErr(OutputLimit({}))\ntrue", cap - 1).unwrap();
    }
    source.push_str(
        r#"    value := json:JsonTokenValue.String("März")
    print(json:stringify_json_token_value(value,100,4,0))
    print(json:stringify_json_token_value(value,7,5,0))
    print(value)
    print(json:stringify_json_token_value(json:JsonTokenValue.Number("1."),100,0,10))
    print(json:stringify_json_token_value(json:JsonTokenValue.Number("1."),1,0,10))
    print(json:stringify_json_token_value(json:JsonTokenValue.Number("1."),100,0,1))
    print(json:stringify_json_token_value(json:JsonTokenValue.Number("1 2"),100,0,10))
    print(json:stringify_json_token_value(json:JsonTokenValue.Null,-1,0,0))
    print(json:stringify_json_token_value(json:JsonTokenValue.Null,4,-1,0))
    print(json:stringify_json_token_value(json:JsonTokenValue.Null,4,0,-1))
"#,
    );
    expected.push_str("Err(StringByteLimit)\nOk(\"\\\"März\\\"\")\nString(\"März\")\nErr(InvalidNumber(InvalidNumber(2)))\nErr(OutputLimit(1))\nErr(NumberByteLimit)\nErr(InvalidNumber(TrailingInput(1)))\nErr(InvalidLimit)\nErr(InvalidLimit)\nErr(InvalidLimit)\n");
    let project = Project::new("json-lexical-token-writer");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_lexical_token_writer_handbook_example() {
    let (_, section) = include_str!("examples-json.md")
        .split_once("## Einzelnes lexikalisches Token schreiben")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("json-lexical-token-writer-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(\"\\\"März\\\\nKeller\\\"\")\nErr(OutputLimit(14))\nOk(\"-0.125e+009\")\n",
            "{profile}"
        );
    }
}

#[test]
fn json_lexical_token_sequence_roundtrip_and_aggregate_limits() {
    let source = r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def!rs fixture_bytes(value Str) -> List[U8]:
    return rs(value) -> List[U8] { value.as_bytes().to_vec() }

def lexical_roundtrip(values List[json:JsonTokenValue], encoded Str) -> Result[Bool,json:JsonTokenErr]:
    size := text:byte_len(encoded)
    bytes := fixture_bytes(encoded)
    cursor := json:open_json_tokens(bytes!take,json:JsonTokenLimits(size,len(values),size,size))?
    for expected in values:
        entry := json:next_json_token_value(cursor!mut)?
        match entry!take:
            None: return false
            Some(token):
                if token.value != expected:
                    return false
    return json:next_json_token_value(cursor!mut)? == None

def main() -> Result[None,json:JsonTokenSequenceErr]:
    tokens_0 List[json:JsonTokenValue] := [json:JsonTokenValue.ObjectStart,json:JsonTokenValue.String("job"),json:JsonTokenValue.Colon,json:JsonTokenValue.ArrayStart,json:JsonTokenValue.String("März\nKeller"),json:JsonTokenValue.Comma,json:JsonTokenValue.Number("-0.125e+009"),json:JsonTokenValue.Comma,json:JsonTokenValue.Bool(true),json:JsonTokenValue.Comma,json:JsonTokenValue.Null,json:JsonTokenValue.ArrayEnd,json:JsonTokenValue.ObjectEnd]
    encoded_0 := json:stringify_json_token_values(tokens_0,47,13,12,11)?
    print(encoded_0)
    print(lexical_roundtrip(tokens_0,encoded_0))
    print(json:stringify_json_token_values(tokens_0,46,13,12,11))
    print(json:stringify_json_token_values(tokens_0,47,12,12,11))
    print(json:stringify_json_token_values(tokens_0,47,13,12,11) == Ok(encoded_0))
    tokens_1 List[json:JsonTokenValue] := [json:JsonTokenValue.ArrayStart,json:JsonTokenValue.Bool(false),json:JsonTokenValue.Comma,json:JsonTokenValue.Number("0"),json:JsonTokenValue.Comma,json:JsonTokenValue.ObjectStart,json:JsonTokenValue.String("key"),json:JsonTokenValue.Colon,json:JsonTokenValue.String("😀"),json:JsonTokenValue.ObjectEnd,json:JsonTokenValue.ArrayEnd]
    encoded_1 := json:stringify_json_token_values(tokens_1,24,11,4,1)?
    print(encoded_1)
    print(lexical_roundtrip(tokens_1,encoded_1))
    print(json:stringify_json_token_values(tokens_1,23,11,4,1))
    print(json:stringify_json_token_values(tokens_1,24,10,4,1))
    print(json:stringify_json_token_values(tokens_1,24,11,4,1) == Ok(encoded_1))
    tokens_2 List[json:JsonTokenValue] := [json:JsonTokenValue.Number("1"),json:JsonTokenValue.Number("2"),json:JsonTokenValue.Null,json:JsonTokenValue.Bool(false),json:JsonTokenValue.String("ä"),json:JsonTokenValue.String("Z")]
    encoded_2 := json:stringify_json_token_values(tokens_2,23,6,2,1)?
    print(encoded_2)
    print(lexical_roundtrip(tokens_2,encoded_2))
    print(json:stringify_json_token_values(tokens_2,22,6,2,1))
    print(json:stringify_json_token_values(tokens_2,23,5,2,1))
    print(json:stringify_json_token_values(tokens_2,23,6,2,1) == Ok(encoded_2))
    tokens_3 List[json:JsonTokenValue] := []
    encoded_3 := json:stringify_json_token_values(tokens_3,0,0,0,0)?
    print(encoded_3)
    print(lexical_roundtrip(tokens_3,encoded_3))
    print(json:stringify_json_token_values(tokens_3,0,0,0,0) == Ok(encoded_3))
    tokens_4 List[json:JsonTokenValue] := [json:JsonTokenValue.String("")]
    encoded_4 := json:stringify_json_token_values(tokens_4,2,1,0,0)?
    print(encoded_4)
    print(lexical_roundtrip(tokens_4,encoded_4))
    print(json:stringify_json_token_values(tokens_4,1,1,0,0))
    print(json:stringify_json_token_values(tokens_4,2,0,0,0))
    print(json:stringify_json_token_values(tokens_4,2,1,0,0) == Ok(encoded_4))
    bad_number List[json:JsonTokenValue] := [json:JsonTokenValue.ArrayStart,json:JsonTokenValue.Number("1.")]
    print(json:stringify_json_token_values(bad_number,100,2,0,10))
    print(json:stringify_json_token_values(bad_number,100,2,0,1))
    bad_string List[json:JsonTokenValue] := [json:JsonTokenValue.ArrayStart,json:JsonTokenValue.String("März")]
    print(json:stringify_json_token_values(bad_string,100,2,4,0))
    adjacent List[json:JsonTokenValue] := [json:JsonTokenValue.Number("1"),json:JsonTokenValue.Number("2")]
    print(json:stringify_json_token_values(adjacent,1,2,0,1))
    print(json:stringify_json_token_values(adjacent,2,2,0,1))
    print(json:stringify_json_token_values(adjacent,-1,2,0,1))
    print(json:stringify_json_token_values(adjacent,3,-1,0,1))
    print(json:stringify_json_token_values(adjacent,3,2,-1,1))
    print(json:stringify_json_token_values(adjacent,3,2,0,-1))
    return None
"#;
    let expected = r#"{"job":["März\nKeller",-0.125e+009,true,null]}
Ok(true)
Err(OutputLimit(46))
Err(TokenCountLimit(12))
true
[false,0,{"key":"😀"}]
Ok(true)
Err(OutputLimit(23))
Err(TokenCountLimit(10))
true
1 2 null false "ä" "Z"
Ok(true)
Err(OutputLimit(22))
Err(TokenCountLimit(5))
true

Ok(true)
true
""
Ok(true)
Err(OutputLimit(1))
Err(TokenCountLimit(0))
true
Err(Token(1, InvalidNumber(InvalidNumber(2))))
Err(Token(1, NumberByteLimit))
Err(Token(1, StringByteLimit))
Err(OutputLimit(1))
Err(OutputLimit(2))
Err(InvalidLimit)
Err(InvalidLimit)
Err(InvalidLimit)
Err(InvalidLimit)
"#;
    let project = Project::new("json-lexical-token-sequence");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_lexical_token_sequence_handbook_example() {
    let (_, section) = include_str!("examples-json.md")
        .split_once("## Begrenzte lexikalische Tokenfolge schreiben")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("json-lexical-token-sequence-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(\"[1,2]\")\nErr(OutputLimit(4))\nOk(\"1 2\")\n",
            "{profile}"
        );
    }
}

// Name and member budgets reset for each container; nodes are cumulative.
// A nested object error retains its physical member index even with sorting.
#[test]
fn json_writer_nested_local_and_cumulative_budgets_preserve_root() {
    let source = r#"import "phos_libs":format_json as json
def main():
    plimits := json:JsonLimits(64,2,64,16,16,8)
    root := json:parse("{\"a\":{\"a\":0,\"b\":1},\"z\":{\"é\":2,\"b\":3}}",plimits) || json:JsonValue.Null
    compact := json:JsonWriteOptions(0,false)
    ordered := json:JsonWriteOptions(0,true)
    exact := json:JsonWriteLimits(38,2,7,2,2,1,3)
    print(json:stringify(root,exact,compact))
    print(json:stringify(root,exact,ordered))
    print(json:stringify(root,json:JsonWriteLimits(64,2,7,2,2,1,2),compact))
    print(json:stringify(root,json:JsonWriteLimits(64,2,7,2,2,1,2),ordered))
    print(json:stringify(root,json:JsonWriteLimits(64,2,6,2,2,1,3),compact))
    print(json:stringify(root,json:JsonWriteLimits(64,2,6,2,2,1,3),ordered))
    print(json:stringify(root,json:JsonWriteLimits(64,1,7,2,2,1,3),compact))
    print(json:stringify(root,json:JsonWriteLimits(64,2,7,2,1,1,3),compact))
    print(json:stringify(root,json:JsonWriteLimits(64,2,7,2,2,0,3),compact))
    nested_array := json:parse("{\"a\":[0,1]}",plimits) || json:JsonValue.Null
    print(json:stringify(nested_array,json:JsonWriteLimits(64,2,4,1,1,1,1),compact))
    print(json:stringify(nested_array,json:JsonWriteLimits(11,2,4,2,1,1,1),compact))
    print(json:stringify(root,exact,compact))
    print(json:stringify(root,exact,ordered))
"#;
    let expected = concat!(
        "Ok(\"{\\\"a\\\":{\\\"a\\\":0,\\\"b\\\":1},\\\"z\\\":{\\\"é\\\":2,\\\"b\\\":3}}\")\n",
        "Ok(\"{\\\"a\\\":{\\\"a\\\":0,\\\"b\\\":1},\\\"z\\\":{\\\"b\\\":3,\\\"é\\\":2}}\")\n",
        "Err(NameByteLimit(1))\nErr(NameByteLimit(1))\n",
        "Err(NodeLimit)\nErr(NodeLimit)\nErr(DepthLimit(2))\n",
        "Err(StringByteLimit)\nErr(NumberByteLimit)\nErr(MemberLimit)\n",
        "Ok(\"{\\\"a\\\":[0,1]}\")\n",
        "Ok(\"{\\\"a\\\":{\\\"a\\\":0,\\\"b\\\":1},\\\"z\\\":{\\\"é\\\":2,\\\"b\\\":3}}\")\n",
        "Ok(\"{\\\"a\\\":{\\\"a\\\":0,\\\"b\\\":1},\\\"z\\\":{\\\"b\\\":3,\\\"é\\\":2}}\")\n",
    );
    let project = Project::new("json-writer-nested-local-budgets");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_incremental_lexical_writer_fragments_and_success_only_state() {
    let source = r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def collect(values List[json:JsonTokenValue], bytes Int, count Int, strings Int, numbers Int) -> Result[Str,json:JsonTokenWriterErr]:
    writer := json:open_json_token_writer(bytes,count,strings,numbers)?
    output := text:builder()
    for value in values:
        fragment := json:write_json_token_fragment(writer!mut,value)?
        text:builder_append(output!mut,fragment)
    json:finish_json_token_writer(writer!take)?
    return text:builder_finish(output!mut)

def main() -> Result[None,json:JsonTokenWriterErr]:
    values List[json:JsonTokenValue] := [json:JsonTokenValue.Number("1"),json:JsonTokenValue.Number("2"),json:JsonTokenValue.Null,json:JsonTokenValue.Bool(false),json:JsonTokenValue.String("ä"),json:JsonTokenValue.String("Z")]
    expected := json:stringify_json_token_values(values,23,6,2,1) || ""
    actual := collect(values,23,6,2,1)?
    print(actual)
    print(actual == expected)
    doc List[json:JsonTokenValue] := [json:JsonTokenValue.ArrayStart,json:JsonTokenValue.Number("1"),json:JsonTokenValue.Comma,json:JsonTokenValue.Number("2"),json:JsonTokenValue.Comma,json:JsonTokenValue.String("März"),json:JsonTokenValue.ArrayEnd]
    expected_doc := json:stringify_json_token_values(doc,13,7,5,1) || ""
    actual_doc := collect(doc,13,7,5,1)?
    print(actual_doc)
    print(actual_doc == expected_doc)
    empty := json:open_json_token_writer(0,0,0,0)?
    print(json:write_json_token_fragment(empty!mut,json:JsonTokenValue.Null))
    print(json:finish_json_token_writer(empty!take))
    zero_bytes := json:open_json_token_writer(0,1,0,0)?
    print(json:write_json_token_fragment(zero_bytes!mut,json:JsonTokenValue.ArrayStart))
    print(json:finish_json_token_writer(zero_bytes!take))
    limited := json:open_json_token_writer(3,3,8,2)?
    print(json:write_json_token_fragment(limited!mut,json:JsonTokenValue.Number("1")))
    print(json:write_json_token_fragment(limited!mut,json:JsonTokenValue.Number("22")))
    print(json:write_json_token_fragment(limited!mut,json:JsonTokenValue.Number("2")))
    print(json:write_json_token_fragment(limited!mut,json:JsonTokenValue.Null))
    print(json:finish_json_token_writer(limited!take))
    sized := json:open_json_token_writer(20,3,2,1)?
    first := json:write_json_token_fragment(sized!mut,json:JsonTokenValue.Number("1"))?
    name := json:JsonTokenValue.String("März")
    print(json:write_json_token_fragment(sized!mut,name))
    print(name)
    print(json:write_json_token_fragment(sized!mut,json:JsonTokenValue.Number("12")))
    print(json:write_json_token_fragment(sized!mut,json:JsonTokenValue.String("ä")))
    print(json:write_json_token_fragment(sized!mut,json:JsonTokenValue.ArrayEnd))
    print(json:write_json_token_fragment(sized!mut,json:JsonTokenValue.Bool(true)))
    print(json:finish_json_token_writer(sized!take))
    print(first)
    print(json:open_json_token_writer(-1,1,1,1))
    print(json:open_json_token_writer(1,-1,1,1))
    print(json:open_json_token_writer(1,1,-1,1))
    print(json:open_json_token_writer(1,1,1,-1))
    return None
"#;
    let expected = r#"1 2 null false "ä" "Z"
true
[1,2,"März"]
true
Err(Sequence(TokenCountLimit(0)))
Ok(())
Err(Sequence(OutputLimit(0)))
Ok(())
Ok("1")
Err(Sequence(OutputLimit(3)))
Ok(" 2")
Err(Sequence(OutputLimit(3)))
Ok(())
Err(Sequence(Token(1, StringByteLimit)))
String("März")
Err(Sequence(Token(1, NumberByteLimit)))
Ok(" \"ä\"")
Ok("]")
Err(Sequence(TokenCountLimit(3)))
Ok(())
1
Err(Sequence(InvalidLimit))
Err(Sequence(InvalidLimit))
Err(Sequence(InvalidLimit))
Err(Sequence(InvalidLimit))
"#;
    let project = Project::new("json-incremental-lexical-writer");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_incremental_lexical_writer_handbook_example() {
    let (_, section) = include_str!("examples-json.md")
        .split_once("## Inkrementeller lexikalischer Tokenwriter (Alpha)")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("json-incremental-writer-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "1 2\n", "{profile}");
    }
}

#[test]
fn json_incremental_lexical_reader_chunk_boundaries_and_limits() {
    let source = r#"import "phos_libs":format_json as json

def!rs compare_chunks(data List[U8], split Int) -> Bool:
    return rs(data,split) -> Bool {
        let limits = || json::JsonTokenLimits { max_input_bytes:30, max_tokens:9, max_token_bytes:9, max_string_bytes:7 };
        let Ok(mut original) = json::open_json_tokens(data.to_vec(), limits()) else { return false; };
        let mut reference = Vec::new();
        loop {
            match json::next_json_token_value(&mut original) {
                Ok(Some(token)) => reference.push(token),
                Ok(None) => break,
                Err(_) => return false,
            }
        }
        let spans = [(0,1),(1,10),(10,11),(11,19),(19,20),(20,24),(24,25),(25,29),(29,30)];
        if reference.len() != spans.len() || !reference.iter().zip(spans).all(|(item,(begin,end))| item.begin == begin && item.end == end) {
            return false;
        }
        if reference[1].value != json::JsonTokenValue::String(String::from("März\n")) ||
            reference[3].value != json::JsonTokenValue::Number(String::from("-12.5e+2")) ||
            reference[5].value != json::JsonTokenValue::Bool(true) ||
            reference[7].value != json::JsonTokenValue::Null {
            return false;
        }
        let chunks: Vec<&[u8]> = if split < 0 {
            data.chunks(1).collect()
        } else {
            let Ok(index) = usize::try_from(split) else { return false; };
            if index > data.len() { return false; }
            vec![&data[..index], &[], &data[index..]]
        };
        let Ok(mut reader) = json::open_json_token_reader(limits()) else { return false; };
        let mut observed = Vec::new();
        for chunk in chunks {
            let mut used = 0usize;
            loop {
                let prior = reader.emitted_tokens;
                let Ok(step) = json::read_json_token_chunk(&mut reader, &chunk[used..]) else { return false; };
                let Ok(count) = usize::try_from(step.consumed) else { return false; };
                if count > chunk.len() - used || reader.pending.len() > 9 { return false; }
                used += count;
                match step.event {
                    json::JsonTokenReadEvent::NeedInput => {
                        if used != chunk.len() || reader.emitted_tokens != prior { return false; }
                        break;
                    }
                    json::JsonTokenReadEvent::Token(token) => {
                        if reader.emitted_tokens != prior + 1 || !reader.pending.is_empty() { return false; }
                        observed.push(token);
                    }
                    json::JsonTokenReadEvent::End => return false,
                }
            }
        }
        if reader.accepted_bytes != 30 || reader.emitted_tokens != 9 { return false; }
        if !matches!(json::finish_json_token_reader(reader), Ok(json::JsonTokenReadEvent::End)) { return false; }
        reference.len() == observed.len() && reference.iter().zip(observed).all(|(a,b)| a.begin == b.begin && a.end == b.end && a.value == b.value)
    }

def main() -> Result[None,json:JsonTokenReaderErr]:
    data List[U8] := [91,34,77,195,164,114,122,92,110,34,44,45,49,50,46,53,101,43,50,44,116,114,117,101,44,110,117,108,108,93]
    valid := true
    for split in 0..31:
        if not compare_chunks(data,split):
            valid = false
    print(valid)
    print(compare_chunks(data,-1))
    first List[U8] := [49,50]
    second List[U8] := [46,53]
    reader := json:open_json_token_reader(json:JsonTokenLimits(4,1,4,0))?
    first_step := json:read_json_token_chunk(reader!mut,first)?
    print(first_step.consumed,first_step.event)
    second_step := json:read_json_token_chunk(reader!mut,second)?
    print(second_step.consumed,second_step.event)
    print(json:finish_json_token_reader(reader!take))
    empty := json:open_json_token_reader(json:JsonTokenLimits(0,0,0,0))?
    no_bytes List[U8] := []
    empty_step := json:read_json_token_chunk(empty!mut,no_bytes)?
    print(empty_step.consumed,empty_step.event)
    print(json:finish_json_token_reader(empty!take))
    space := json:open_json_token_reader(json:JsonTokenLimits(2,0,0,0))?
    spaces List[U8] := [32,10]
    space_step := json:read_json_token_chunk(space!mut,spaces)?
    print(space_step.consumed,space_step.event)
    print(json:finish_json_token_reader(space!take))
    input_limited := json:open_json_token_reader(json:JsonTokenLimits(1,1,2,0))?
    print(json:read_json_token_chunk(input_limited!mut,first))
    print(json:read_json_token_chunk(input_limited!mut,no_bytes))
    keyword List[U8] := [116,114,117,101]
    count_limited := json:open_json_token_reader(json:JsonTokenLimits(4,0,4,0))?
    print(json:read_json_token_chunk(count_limited!mut,keyword))
    token_limited := json:open_json_token_reader(json:JsonTokenLimits(4,1,3,0))?
    print(json:read_json_token_chunk(token_limited!mut,keyword))
    name List[U8] := [34,195,164,34]
    string_limited := json:open_json_token_reader(json:JsonTokenLimits(4,1,4,1))?
    print(json:read_json_token_chunk(string_limited!mut,name))
    exact := json:open_json_token_reader(json:JsonTokenLimits(4,1,4,2))?
    exact_step := json:read_json_token_chunk(exact!mut,name)?
    print(exact_step.consumed,exact_step.event)
    print(json:finish_json_token_reader(exact!take))
    # Input wins over lookahead. A terminator in budget wins over token size.
    digit List[U8] := [49]
    comma List[U8] := [44]
    capped := json:open_json_token_reader(json:JsonTokenLimits(1,1,1,0))?
    _digit := json:read_json_token_chunk(capped!mut,digit)?
    print(json:read_json_token_chunk(capped!mut,comma))
    allowed := json:open_json_token_reader(json:JsonTokenLimits(2,1,1,0))?
    _start := json:read_json_token_chunk(allowed!mut,digit)?
    print(json:read_json_token_chunk(allowed!mut,comma))
    print(json:read_json_token_chunk(allowed!mut,comma))
    both := json:open_json_token_reader(json:JsonTokenLimits(4,1,1,0))?
    print(json:read_json_token_chunk(both!mut,name))
    return None
"#;
    let expected = concat!(
        "true\ntrue\n",
        "2 NeedInput\n2 NeedInput\nOk(Token(JsonToken { begin: 0, end: 4, value: Number(\"12.5\") }))\n",
        "0 NeedInput\nOk(End)\n2 NeedInput\nOk(End)\n",
        "Err(Token(Parse(InputLimit(1))))\nErr(Token(InvalidState))\n",
        "Err(Token(Parse(TokenCountLimit(0))))\nErr(Token(Parse(TokenByteLimit(3))))\n",
        "Err(Token(Parse(StringByteLimit(2))))\n",
        "4 Token(JsonToken { begin: 0, end: 4, value: String(\"ä\") })\nOk(End)\n",
        "Err(Token(Parse(InputLimit(1))))\n",
        "Ok(JsonTokenReadStep { consumed: 0, event: Token(JsonToken { begin: 0, end: 1, value: Number(\"1\") }) })\n",
        "Err(Token(Parse(TokenCountLimit(1))))\nErr(Token(Parse(TokenByteLimit(1))))\n",
    );
    let project = Project::new("json-incremental-lexical-reader");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_incremental_lexical_reader_handbook_example() {
    let (_, section) = include_str!("examples-json.md")
        .split_once("## Inkrementeller lexikalischer Tokenreader (Alpha)")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("json-incremental-reader-handbook");
    project.write("main.phos", source);
    let expected = concat!(
        "Ok(JsonTokenReadStep { consumed: 2, event: NeedInput })\n",
        "Ok(JsonTokenReadStep { consumed: 0, event: Token(JsonToken { begin: 0, end: 2, value: Number(\"12\") }) })\n",
        "Ok(JsonTokenReadStep { consumed: 5, event: Token(JsonToken { begin: 3, end: 7, value: Bool(true) }) })\n",
        "Ok(End)\n",
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_incremental_lexical_reader_writer_healthy_documents() {
    // All token values, byte spans and lexical output are explicit fixtures,
    // not derived from either Phos lexer. The native harness only slices
    // ordinary input and calls the real exported stdlib functions.
    let source = r###"import "phos_libs":format_json as json

def!rs bridge_cases() -> Bool:
    return rs() -> Bool {
        use json::JsonTokenValue as V;
        let cases = [
            (
                " { \"job\" : [12.5e+02, \"März\", true, null] } \n",
                vec![
                    (1,2,V::ObjectStart), (3,8,V::String("job".into())),
                    (9,10,V::Colon), (11,12,V::ArrayStart),
                    (12,20,V::Number("12.5e+02".into())), (20,21,V::Comma),
                    (22,29,V::String("März".into())), (29,30,V::Comma),
                    (31,35,V::Bool(true)), (35,36,V::Comma),
                    (37,41,V::Null), (41,42,V::ArrayEnd), (43,44,V::ObjectEnd),
                ],
                "{\"job\":[12.5e+02,\"März\",true,null]}",
                false,
            ),
            (
                "[\"A\\\"B\\\\C\",\"\\uD83D\\uDE00\",false]",
                vec![
                    (0,1,V::ArrayStart), (1,10,V::String("A\"B\\C".into())),
                    (10,11,V::Comma), (11,25,V::String("😀".into())),
                    (25,26,V::Comma), (26,31,V::Bool(false)), (31,32,V::ArrayEnd),
                ],
                "[\"A\\\"B\\\\C\",\"😀\",false]",
                false,
            ),
            (
                "  -0.125e+009",
                vec![(2,13,V::Number("-0.125e+009".into()))],
                "-0.125e+009",
                true,
            ),
        ];
        for (input, expected, compact, final_number) in cases {
            let bytes = input.as_bytes();
            let size = i64::try_from(bytes.len()).unwrap();
            let count = i64::try_from(expected.len()).unwrap();
            let output_size = i64::try_from(compact.len()).unwrap();
            let reader_limits = || json::JsonTokenLimits {
                max_input_bytes: size, max_tokens: count, max_token_bytes: 64, max_string_bytes: 64
            };
            let document_limits = json::JsonLimits {
                max_input_bytes: 128, max_depth: 8, max_tokens: 32, max_token_bytes: 64,
                max_string_bytes: 64, max_members: 16,
            };
            let write_limits = json::JsonWriteLimits {
                max_output_bytes: 128, max_depth: 8, max_nodes: 32, max_members: 16,
                max_string_bytes: 64, max_number_bytes: 64, max_name_bytes: 64,
            };
            let options = json::JsonWriteOptions { indent: 0, sort_keys: false };
            let Ok(original) = json::parse(&input.to_owned(), &document_limits) else { return false; };
            let Ok(original_compact) = json::stringify(&original, &write_limits, &options) else { return false; };
            if original_compact != compact { return false; }

            for widths in [&[1usize][..], &[3usize,1,7,2,5][..], &[12usize,8,1,2][..]] {
                let Ok(mut reader) = json::open_json_token_reader(reader_limits()) else { return false; };
                let Ok(mut writer) = json::open_json_token_writer(output_size,count,64,64) else { return false; };
                let mut index = 0usize;
                let mut fragments = Vec::new();
                let mut zero_number_step = false;
                let mut add_token = |token: json::JsonToken, writer: &mut json::JsonTokenWriter| -> bool {
                    if expected.get(index) != Some(&(token.begin,token.end,token.value.clone())) {
                        return false;
                    }
                    let Ok(fragment) = json::write_json_token_fragment(writer, &token.value) else { return false; };
                    fragments.push(fragment);
                    index += 1;
                    true
                };
                let mut start = 0usize;
                let mut chunk_index = 0usize;
                while start < bytes.len() {
                    let end = (start + widths[chunk_index % widths.len()]).min(bytes.len());
                    let chunk = &bytes[start..end];
                    let mut used = 0usize;
                    loop {
                        let Ok(step) = json::read_json_token_chunk(&mut reader, &chunk[used..]) else { return false; };
                        let Ok(n) = usize::try_from(step.consumed) else { return false; };
                        if n > chunk.len() - used { return false; }
                        used += n;
                        match step.event {
                            json::JsonTokenReadEvent::NeedInput => {
                                if used != chunk.len() { return false; }
                                break;
                            }
                            json::JsonTokenReadEvent::Token(token) => {
                                if n == 0 {
                                    if used == chunk.len() || !matches!(&token.value,V::Number(_)) { return false; }
                                    zero_number_step = true;
                                }
                                if !add_token(token, &mut writer) { return false; }
                                // Re-submit the remaining suffix, also when the
                                // number was emitted with zero bytes consumed.
                            }
                            json::JsonTokenReadEvent::End => return false,
                        }
                    }
                    start = end;
                    chunk_index += 1;
                }
                let Ok(eof) = json::finish_json_token_reader(reader) else { return false; };
                match eof {
                    json::JsonTokenReadEvent::Token(token) if final_number => {
                        if !add_token(token, &mut writer) { return false; }
                    }
                    json::JsonTokenReadEvent::End if !final_number => {}
                    _ => return false,
                }
                drop(add_token);
                if index != expected.len() || (widths == [1] && input.contains("12.5e+02") && !zero_number_step) {
                    return false;
                }
                if writer.emitted_tokens != count || writer.emitted_bytes != output_size {
                    return false;
                }
                if json::finish_json_token_writer(writer).is_err() { return false; }
                // The caller's owned fragments survive both cursor finishes.
                let output = fragments.concat();
                if output != compact { return false; }
                let Ok(parsed) = json::parse(&output, &document_limits) else { return false; };
                let Ok(reencoded) = json::stringify(&parsed, &write_limits, &options) else { return false; };
                if reencoded != compact { return false; }
            }
        }
        true
    }

def main():
    print(bridge_cases())
"###;
    let project = Project::new("json-incremental-reader-writer");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "true\n", "{profile}");
    }
}

#[test]
fn json_document_additional_healthy_pinned_jsontestsuite_reference() {
    // Separate valid-only corpus: exact upstream input bytes and independent
    // compact expectations preserving numeric lexemes and decoded Unicode.
    let mut source = String::from(
        r#"import "phos_libs":format_json as json
import "phos_libs":text_string as text

def check(data List[U8], compact Str):
    plimits := json:JsonLimits(128,8,32,64,64,16)
    wlimits := json:JsonWriteLimits(128,8,32,16,64,64,64)
    match json:parse_bytes(data,plimits):
        Ok(value):
            match json:stringify(value,wlimits,json:JsonWriteOptions(0,false)):
                Ok(encoded): print(encoded == compact)
                Err(_error): print(false)
            match json:stringify(value,wlimits,json:JsonWriteOptions(2,false)):
                Ok(formatted):
                    match json:parse(formatted,plimits):
                        Ok(reparsed):
                            match json:stringify(reparsed,wlimits,json:JsonWriteOptions(0,false)):
                                Ok(encoded): print(encoded == compact)
                                Err(_error): print(false)
                        Err(_error): print(false)
                Err(_error): print(false)
        Err(_error): print(false)

def main():
"#,
    );
    let mut expected = String::new();
    let decode_hex = |hex: &str| -> Vec<u8> {
        (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect()
    };
    let mut count = 0;
    for row in include_str!("../.dev/references/json_documents_jts_healthy.tsv").lines() {
        let fields: Vec<&str> = row.split('\t').collect();
        assert_eq!(fields.len(), 4);
        assert!(fields[0].starts_with("y_"));
        assert_eq!(fields[1].len(), 40);
        let data = decode_hex(fields[2]);
        let compact = String::from_utf8(decode_hex(fields[3])).unwrap();
        writeln!(
            source,
            "    check({data:?}, text:encode({:?}))",
            code_points(&compact)
        )
        .unwrap();
        expected.push_str("true\ntrue\n");
        count += 1;
    }
    assert_eq!(count, 14);
    let project = Project::new("json-document-healthy-pinned-jts");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_lines_event_journal_handbook_roundtrip() {
    let source = include_str!("examples-json.md")
        .split("## Beispiel: begrenztes JSON-Lines-Ereignisjournal im Speicher")
        .nth(1)
        .unwrap()
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("json-lines-event-journal");
    project.write("main.phos", source);
    // Independently calculated from compact sorted Python json.dumps,
    // decimal integer values, and UTF-8 byte lengths including LF.
    let expected = include_str!("../.dev/references/json_event_journal.expected");
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn json_lines_and_chunks_keep_nested_error_coordinates() {
    // All byte splits, including inside UTF-8, across CRLF, and between an
    // escape and its argument. A feed error poisons the reader. A JSONL
    // error instead keeps the cursor on the same record.
    let mut source = String::from(
        r#"import "phos_libs":format_json as json

def lines(data List[U8]!take) -> Result[None,json:JsonLinesErr]:
    cursor := json:open_json_lines(data!take,json:JsonLinesLimits(64,64,2),json:JsonLimits(64,8,64,64,64,8))?
    _first := json:next_json_line(cursor!mut)?
    print(json:next_json_line(cursor!mut))
    print(json:next_json_line(cursor!mut))
    return None

def!rs chunks(data List[U8], split Int):
    rs(data,split) {
        let limits = json::JsonTokenLimits { max_input_bytes:64, max_tokens:64, max_token_bytes:64, max_string_bytes:64 };
        let mut reader = json::open_json_token_reader(limits).unwrap();
        let (left,right) = data.split_at(split as usize);
        for mut part in [left, &[], right] {
            loop {
                let prior = reader.emitted_tokens;
                match json::read_json_token_chunk(&mut reader,part) {
                    Err(error) => {
                        println!("{error:?}");
                        println!("{:?}",json::read_json_token_chunk(&mut reader,&[]));
                        println!("{:?}",json::finish_json_token_reader(reader));
                        return;
                    }
                    Ok(step) => {
                        let n = usize::try_from(step.consumed).unwrap();
                        part = &part[n..];
                        match step.event {
                            json::JsonTokenReadEvent::NeedInput => {
                                assert!(part.is_empty());
                                break;
                            }
                            json::JsonTokenReadEvent::Token(_) => assert_eq!(reader.emitted_tokens,prior+1),
                            json::JsonTokenReadEvent::End => panic!("early EOF"),
                        }
                    }
                }
            }
        }
        println!("{:?}",json::finish_json_token_reader(reader));
    }

def main() -> Result[None,json:JsonLinesErr]:
"#,
    );
    let mut expected = String::new();
    for (index, (bytes, absolute, relative, error, eof)) in [
        (
            &b"\"\xc3\xa9\"\r\n[\"\\q\"]"[..],
            9,
            3,
            "InvalidString({}, InvalidEscape(2))",
            false,
        ),
        (
            b"0\r\n[\"\xc3\xa9\\q\"]",
            8,
            5,
            "InvalidString({}, InvalidEscape(4))",
            false,
        ),
        (
            b"\"\xc3\xa9\"\r\n{\"a\":[1e+]}",
            15,
            9,
            "InvalidNumber({}, InvalidNumber(3))",
            false,
        ),
        (
            b"\"\xc3\xa9\"\r\n[\"\xe5\x80\"]",
            8,
            2,
            "InvalidUtf8({})",
            false,
        ),
        (
            b"\"\xc3\xa9\"\r\n[1e",
            9,
            3,
            "InvalidNumber({}, InvalidNumber(2))",
            true,
        ),
        (b"\"\xc3\xa9\"\r\n[\"\xc3", 8, 2, "InvalidUtf8({})", true),
    ]
    .into_iter()
    .enumerate()
    {
        let local = error.replace("{}", &relative.to_string());
        let global = error.replace("{}", &absolute.to_string());
        writeln!(source, "    data{index} List[U8] := {bytes:?}\n    for split in 0..{}:\n        chunks(data{index},split)\n    lines(data{index}!take)?",bytes.len()+1).unwrap();
        for _ in 0..=bytes.len() {
            if eof {
                writeln!(expected, "Err(Token(Parse({global})))").unwrap();
            } else {
                writeln!(
                    expected,
                    "Token(Parse({global}))\nErr(Token(InvalidState))\nErr(Token(InvalidState))"
                )
                .unwrap();
            }
        }
        for _ in 0..2 {
            writeln!(expected, "Err(Record(2, {absolute}, {local}))").unwrap();
        }
    }
    source.push_str("    return None\n");
    let project = Project::new("json-nested-offsets");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}
