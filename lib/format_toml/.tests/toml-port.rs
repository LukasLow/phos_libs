use super::cli_project::Project;
use std::fmt::Write;

fn points(s: &str) -> Vec<u32> {
    s.chars().map(u32::from).collect()
}

#[test]
fn toml_flat_strings_preserve_raw_lexemes_and_wire_positions() {
    // All keys are bare ASCII; raw quoted lexemes always include delimiters.
    let values = [
        ("", Vec::<(&str, &str)>::new()),
        ("# comment\r\n\t\n", vec![]),
        (
            "  alpha = \"# not comment\" # actual\r\nB-2='é😀'\n123 = \"\"",
            vec![
                ("alpha", "\"# not comment\""),
                ("B-2", "'é😀'"),
                ("123", "\"\""),
            ],
        ),
        (
            r#"a="\b\t\n\f\r\"\\\u0041\U0001F600"
b='\q # literal'
A='x'
"#,
            vec![
                ("a", r#""\b\t\n\f\r\"\\\u0041\U0001F600""#),
                ("b", r#"'\q # literal'"#),
                ("A", "'x'"),
            ],
        ),
        (
            "a='tab\tinside'\r\n# Unicode 😀\nlast=\"\u{10ffff}\"",
            vec![("a", "'tab\tinside'"), ("last", "\"\u{10ffff}\"")],
        ),
    ];
    let mut source = String::from(
        r#"import "phos_libs":format_toml as toml
import "phos_libs":text_string as text

def check(points List[Int]) -> Result[None,toml:TomlErr]:
    rows := toml:parse_strings(text:encode(points), 1048576, 4096)?
    print(len(rows))
    for row in rows:
        print(row.key, row.raw_value, row.key_offset, row.value_offset, row.line)
    return Ok(None)

def main():
"#,
    );
    let mut expected = String::new();
    for (input, entries) in values {
        writeln!(source, "    print(check({:?}))", points(input)).unwrap();
        writeln!(expected, "{}", entries.len()).unwrap();
        let mut cursor = 0;
        for (key, raw) in entries {
            let at = cursor + input[cursor..].find(key).unwrap();
            let start = at + key.len() + input[at + key.len()..].find(raw).unwrap();
            let line = input[..at].bytes().filter(|&b| b == b'\n').count() + 1;
            writeln!(expected, "{key} {raw} {at} {start} {line}").unwrap();
            cursor = start + raw.len();
        }
        writeln!(expected, "Ok(())").unwrap();
    }
    let p = Project::new("toml-flat-raw");
    p.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn toml_flat_errors_are_typed_absolute_and_limits_fail_closed() {
    let bad = [
        ("[table]\na='x'", 1048576, 4096, "UnsupportedSyntax(0, 1)"),
        ("a.b='x'", 1048576, 4096, "UnsupportedSyntax(1, 1)"),
        ("\"a\"='x'", 1048576, 4096, "UnsupportedSyntax(0, 1)"),
        ("a=42", 1048576, 4096, "UnsupportedSyntax(2, 1)"),
        ("a = '''x'''", 1048576, 4096, "UnsupportedSyntax(4, 1)"),
        (
            "a=\"\"\"\nx\n\"\"\"",
            1048576,
            4096,
            "UnsupportedSyntax(2, 1)",
        ),
        ("a='x'\na='y'", 1048576, 4096, "DuplicateKey(6, 2)"),
        ("a='x'\r\na='y'", 1048576, 4096, "DuplicateKey(7, 2)"),
        ("a='x'\r\na='y'", 1048576, 1, "EntryLimitExceeded(7, 2)"),
        (r#"a="\e""#, 1048576, 4096, "InvalidEscape(3, 1)"),
        (r#"a="\x41""#, 1048576, 4096, "InvalidEscape(3, 1)"),
        ("a=\"\\", 1048576, 4096, "InvalidEscape(3, 1)"),
        ("a=\"é\\q\"", 1048576, 4096, "InvalidEscape(5, 1)"),
        ("a=\"\\uD800\"", 1048576, 4096, "InvalidEscape(3, 1)"),
        ("a=\"\\U00110000\"", 1048576, 4096, "InvalidEscape(3, 1)"),
        ("a=\"\\u12x4\"", 1048576, 4096, "InvalidEscape(3, 1)"),
        ("a=\"\\u12\"", 1048576, 4096, "InvalidEscape(3, 1)"),
        (
            "x='é'\r\n  a=\"unterminated",
            1048576,
            4096,
            "UnterminatedString(12, 2)",
        ),
        ("a='x' b='y'", 1048576, 4096, "TrailingText(6, 1)"),
        ("a x", 1048576, 4096, "ExpectedEquals(2, 1)"),
        ("a", 1048576, 4096, "ExpectedEquals(1, 1)"),
        ("a=", 1048576, 4096, "ExpectedString(2, 1)"),
        ("#é\r\n =", 1048576, 4096, "InvalidKey(6, 2)"),
        ("a = #x", 1048576, 4096, "ExpectedString(4, 1)"),
        ("a = 'x'\r# bad", 1048576, 4096, "InvalidCharacter(7, 1)"),
        ("#bad\u{7f}", 1048576, 4096, "InvalidCharacter(4, 1)"),
        ("\0", 1048576, 4096, "InvalidCharacter(0, 1)"),
        ("a='x'", 4, 4096, "InputLimitExceeded(4)"),
        ("a='é'", 5, 1, "InputLimitExceeded(5)"),
        ("a='x'\nb='y'", 1048576, 1, "EntryLimitExceeded(6, 2)"),
        ("", -1, 4096, "InvalidLimits"),
        ("", 1048576, -1, "InvalidLimits"),
        ("", 1048577, 4096, "InvalidLimits"),
        ("", 1048576, 4097, "InvalidLimits"),
    ];
    let mut source = String::from(
        r#"import "phos_libs":format_toml as toml
import "phos_libs":text_string as text

def exact() -> Result[None,toml:TomlErr]:
    rows := toml:parse_strings("a='é'", 6, 1)?
    for row in rows:
        print(row.key, row.raw_value, row.key_offset, row.value_offset, row.line)
    return Ok(None)

def main():
    print(exact())
"#,
    );
    let mut expected = String::from("a 'é' 0 2 1\nOk(())\n");
    for (input, bytes, entries, err) in bad {
        writeln!(
            source,
            "    print(toml:parse_strings(text:encode({:?}), {bytes}, {entries}))",
            points(input)
        )
        .unwrap();
        writeln!(expected, "Err({err})").unwrap();
    }
    source.push_str(
        "    print(toml:parse_strings(\"\",0,0))\n    print(toml:parse_strings(\"# empty\",7,0))\n",
    );
    expected.push_str("Ok([])\nOk([])\n");
    let p = Project::new("toml-flat-negative");
    p.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
#[ignore = "full TOML input and entry ceilings in dev and prod"]
fn toml_actual_ceilings() {
    let p = Project::new("toml-ceilings");
    let mut rows = String::new();
    for i in 0..4096 {
        writeln!(rows, "{i:04}=''").unwrap();
    }
    p.write("full", &rows);
    rows.push_str("4096=''");
    p.write("extra", &rows);
    for size in [1048575, 1048576, 1048577] {
        p.write(&size.to_string(), &format!("a='{}'", "x".repeat(size - 4)));
    }
    p.write(
        "main.phos",
        r#"import "phos_libs":fs_file as fs
import "phos_libs":format_toml as toml

def count(source Str) -> Result[Int,toml:TomlErr]:
    rows := toml:parse_strings(source, 1048576, 4096)?
    return len(rows)

def main() -> Result[None,Str]:
    for path in ["full", "extra", "1048575", "1048576", "1048577"]:
        data := fs:read_text(path)?
        print(count(data))
    return Ok(None)
"#,
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(4096)\nErr(EntryLimitExceeded(32768, 4097))\nOk(1)\nOk(1)\nErr(InputLimitExceeded(1048576))\n",
            "{profile}"
        );
    }
}

#[test]
fn toml_handbook_example_executes_exactly() {
    let source = include_str!("examples-toml.md")
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let p = Project::new("toml-handbook");
    p.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "name \"Hallo # Welt\" 0 7 1\nErr(DuplicateKey(7, 2))\n"
        );
    }
}
