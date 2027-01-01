use super::cli_project::Project;
use std::fmt::Write;

fn check(tag: &str, source: &str, expected: &str) {
    let project = Project::new(tag);
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
    }
}

#[test]
fn handbook() {
    let example = include_str!("examples-codec-uuencode.md")
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("\n```")
        .unwrap()
        .0;
    let alphabet: String = (' '..='_').collect();
    check(
        "uuencode-doc",
        example,
        &format!("{alphabet}\ntrue\nOk([67, 97, 116])\nOk([0])\nErr(\"Invalid padding\")\n"),
    );
}

// CPython binascii.b2a_uu(..., backtick=True), one vector per input
// length. Backticks preserve trailing zeros in editors. Regeneration
// and the independent a2b_uu cross-check are in the module TODO.
#[test]
fn binascii_lines() {
    let mut source = String::from(
        r#"import "phos_libs":codec_uuencode as uuencode

def probe(data Slice[U8], canonical Str, alternate Str):
    encoded := uuencode:encode_line(data) || ""
    print(encoded == canonical)
    print(uuencode:decode_line(canonical))
    print(uuencode:decode_line(alternate))
    print(uuencode:decode_line(alternate + "\r\n"))

def main():
"#,
    );
    let mut expected = String::new();
    let vectors = include_str!("../.dev/references/uuencode-vectors.txt");
    assert_eq!(vectors.lines().count(), 46);
    for (size, alternate) in vectors.lines().enumerate() {
        let data: Vec<u8> = (0..size).map(|i| (size * 17 + i * 73 + 19) as u8).collect();
        let canonical = alternate.replace('`', " ") + "\n";
        assert_eq!(canonical.as_bytes()[0], 32 + size as u8);
        assert_eq!(canonical.len(), 2 + 4 * size.div_ceil(3));
        writeln!(source, "    probe({data:?}, {canonical:?}, {alternate:?})").unwrap();
        writeln!(expected, "true\nOk({data:?})\nOk({data:?})\nOk({data:?})").unwrap();
    }
    source.push_str(
        r##"    wrapped List[U8] := [99, 0, 128, 255, 88]
    probe(wrapped[1..4], "# (#_\n", "#`(#_")
    print(wrapped)
"##,
    );
    expected.push_str(
        "true\nOk([0, 128, 255])\nOk([0, 128, 255])\nOk([0, 128, 255])\n[99, 0, 128, 255, 88]\n",
    );
    // Exercise every possible octet in each of the three positions. Build
    // the reference as one 24-bit word independently of the byte masks.
    let values: Vec<u8> = (0..=255).collect();
    writeln!(source, "    values List[U8] := {values:?}").unwrap();
    source.push_str(
        r#"    for octet in values:
        for index in 0..3:
            sample List[U8] := [0, 0, 0]
            if index in 0..len(sample):
                sample[index] = octet
            line := uuencode:encode_line(sample) || ""
            print(line)
            print(uuencode:decode_line(line))
"#,
    );
    for value in values {
        for index in 0..3 {
            let mut sample = [0; 3];
            sample[index] = value;
            let word = u32::from(value) << (16 - 8 * index);
            expected.push('#');
            for shift in [18, 12, 6, 0] {
                expected.push(char::from(32 + ((word >> shift) & 63) as u8));
            }
            writeln!(expected, "\n\nOk({sample:?})").unwrap();
        }
    }
    check("uuencode-vectors", &source, &expected);
}

#[test]
fn rejects_malformed_lines() {
    let mut source = String::from(
        "import \"phos_libs\":codec_uuencode as uuencode\nfrom \"phos_libs\":prim_core import text_from_bytes\n\ndef main():\n",
    );
    let mut expected = String::new();
    for size in [46, 256] {
        writeln!(
            source,
            "    print(uuencode:encode_line({:?}))",
            vec![0; size]
        )
        .unwrap();
        expected.push_str("Err(\"Line exceeds 45 bytes\")\n");
    }
    let mut reject = |line: &str, reason: &str| {
        writeln!(source, "    print(uuencode:decode_line({line:?}))").unwrap();
        writeln!(expected, "Err({reason:?})").unwrap();
    };
    for line in ["", "\n", "\t", "a", "ä"] {
        reject(line, "Invalid length prefix");
    }
    for size in 46_u8..=63 {
        let line = format!(
            "{}{}",
            char::from(size + 32),
            " ".repeat(4 * usize::from(size).div_ceil(3))
        );
        reject(&line, "Invalid length prefix");
    }
    let full = include_str!("../.dev/references/uuencode-vectors.txt")
        .lines()
        .next_back()
        .unwrap();
    for cut in 1..full.len() {
        reject(&full[..cut], "Truncated line");
    }
    for line in ["!", "!\n", "!   ", "$1234", "M1234\n"] {
        reject(line, "Truncated line");
    }
    for line in [
        "  ",
        "`\r",
        "#0V%T ",
        "#0V%T\n\n",
        "#0V%T\r\n ",
        "!        ",
        "#0V%T\n#0V%T",
    ] {
        reject(line, "Invalid line ending");
    }
    for line in ["#ä  ", "!   a", "#0V%\n"] {
        reject(line, "Invalid digit");
    }
    // A one-byte tail leaves four unused bits and two empty sextets.
    // A two-byte tail leaves two bits and one empty sextet.
    for (size, digit, unused) in [(1, 2, 4), (1, 3, 6), (1, 4, 6), (2, 3, 2), (2, 4, 6)] {
        for bit in 0..unused {
            let mut line = [32; 5];
            line[0] += size;
            line[digit] += 1 << bit;
            reject(std::str::from_utf8(&line).unwrap(), "Invalid padding");
        }
    }
    for line in ["$0V%T_P`!", "%0V%T__Y`"] {
        reject(line, "Invalid padding");
    }
    // Generate the control bytes at runtime, including NUL and DEL.
    // The mask used to undo the ASCII offset must never hide an invalid byte.
    let invalid: Vec<u8> = (0..32).chain(97..=127).collect();
    writeln!(source, "    invalid List[U8] := {invalid:?}").unwrap();
    source.push_str(
        r#"    for code in invalid:
        for index in 1..5:
            group List[U8] := [35, 48, 86, 37, 84]  # Cat
            if index in 0..len(group):
                group[index] = code
            line := text_from_bytes(group) || ""
            print(uuencode:decode_line(line))
"#,
    );
    expected.push_str(&"Err(\"Invalid digit\")\n".repeat(4 * invalid.len()));
    check("uuencode-malformed", &source, &expected);
}
