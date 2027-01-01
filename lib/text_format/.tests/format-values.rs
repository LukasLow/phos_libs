use super::cli_project::Project;

fn check(name: &str, source: &str, expected: &str) {
    let project = Project::new(name);
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn clusters_preserve_complete_input_prefixes() {
    check(
        "format-graphemes",
        r#"import "phos_libs":text_format as format

def main():
    print(format:format_graphemes("👩🏽‍💻X", 3, 1, format:TextAlignment.Center, 128512, 23))
    print(format:format_graphemes("👩🏽‍💻X", 3, 1, format:TextAlignment.Center, 128512, 22))
    print(format:format_graphemes("éx", 2, 1, format:TextAlignment.Left, 46, 4))
    print(format:format_graphemes("éx", 2, 2, format:TextAlignment.Left, 46, 4))
    print(format:format_graphemes("éx", 2, 3, format:TextAlignment.Left, 46, 4))
    print(format:format_graphemes("🇩🇪y", 2, 1, format:TextAlignment.Right, 32, 9))
    print(format:format_graphemes("", 0, 0, format:TextAlignment.Right, 32, 0))
    print(format:format_graphemes("x", 9223372036854775807, 0, format:TextAlignment.Left, 128512, 9))
    print(format:format_graphemes("x", 0, -1, format:TextAlignment.Left, 32, 1))
"#,
        &format!(
            "Ok({:?})\nErr(OutputLimitExceeded(22))\nOk({:?})\nOk({:?})\nOk({:?})\nOk({:?})\nOk(\"\")\nErr(OutputLimitExceeded(9))\nErr(NegativePrecision(-1))\n",
            "😀👩🏽‍💻😀", "é.", "éx", "éx", " 🇩🇪"
        ),
    );
}

fn handbook(section: &str, name: &str, expected: &str) {
    let source = include_str!("examples-format.md")
        .split_once(section)
        .unwrap()
        .1
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    check(name, source, expected);
}

#[test]
fn grapheme_handbook() {
    handbook(
        "## Ganze Grapheme",
        "cluster-handbook",
        "Ok(\".🇩🇪.\")\nErr(OutputLimitExceeded(9))\n",
    );
}

#[test]
fn float_rounding_and_limits() {
    check(
        "float-values",
        r#"import "phos_libs":text_format as format

def main():
    print(format:format_float(-0.0, format:FloatStyle.Short, 2))
    print(format:format_float(2.5, format:FloatStyle.Fixed(0), 1))
    print(format:format_float(3.5, format:FloatStyle.Fixed(0), 1))
    print(format:format_float(-0.125, format:FloatStyle.Fixed(2), 5))
    print(format:format_float(9.999, format:FloatStyle.Scientific(2), 6))
    print(format:format_float(9.999, format:FloatStyle.Scientific(2), 5))
    print(format:format_float(1.0, format:FloatStyle.Fixed(-1), 0))
    print(format:format_float(1.0, format:FloatStyle.Short, -1))
    print(format:format_float(1.0, format:FloatStyle.Scientific(9223372036854775807), 9223372036854775807))
"#,
        "Ok(\"-0\")\nOk(\"2\")\nOk(\"4\")\nOk(\"-0.12\")\nOk(\"1.00e1\")\nErr(OutputLimitExceeded(5))\nErr(InvalidPrecision(-1))\nErr(InvalidByteLimit(-1))\nErr(InvalidPrecision(9223372036854775807))\n",
    );
}

#[test]
fn debug_and_bool() {
    check(
        "debug-values",
        r#"import "phos_libs":text_format as format
import "phos_libs":text_string as text

def main():
    print(format:format_bool(true, 4), format:format_bool(false, 4))
    print(format:format_bool(false, 5), format:format_bool(true, -1))
    print(format:quote("", 2), format:quote("", 1))
    debug := format:quote(text:encode([0, 9, 10, 13, 34, 39, 92, 27, 128512]), 64) || "failed"
    print(debug)
    print(format:quote("😀", 6), format:quote("😀", 5))
"#,
        "Ok(\"true\") Err(OutputLimitExceeded(4))\nOk(\"false\") Err(InvalidByteLimit(-1))\nOk(\"\\\"\\\"\") Err(OutputLimitExceeded(1))\n\"\\0\\t\\n\\r\\\"'\\\\\\u{1b}😀\"\nOk(\"\\\"😀\\\"\") Err(OutputLimitExceeded(5))\n",
    );
}

#[test]
fn float_extremes_and_fast_path_boundaries() {
    use std::fmt::Write;
    let mut source = String::from(
        r#"import "phos_libs":prim_core as core
import "phos_libs":text_format as format

def show(value Float, style format:FloatStyle, size Int):
    print(format:format_float(value, style, size))
    print(format:format_float(value, style, size - 1))

def main():
"#,
    );
    let mut expected = String::new();
    let mut show = |value: f64, style: &str, result: &str| {
        let sign = if value.is_sign_negative() { "-" } else { "" };
        let bits = value.abs().to_bits();
        let size = result.len();
        writeln!(
            source,
            "    show({sign}core:from_bits64({bits}), format:FloatStyle.{style}, {size})"
        )
        .unwrap();
        writeln!(
            expected,
            "Ok({result:?})\nErr(OutputLimitExceeded({}))",
            size - 1
        )
        .unwrap();
    };
    for (value, result) in [
        (f64::NAN, "NaN"),
        (f64::INFINITY, "inf"),
        (f64::NEG_INFINITY, "-inf"),
        (-0.0, "-0"),
        (f64::from_bits(1), "5e-324"),
        (f64::MAX, "1.7976931348623157e308"),
    ] {
        show(value, "Short", result);
        for places in [0, 4, 17, 1074] {
            show(
                value,
                &format!("Fixed({places})"),
                &format!("{value:.places$}"),
            );
            show(
                value,
                &format!("Scientific({places})"),
                &format!("{value:.places$e}"),
            );
        }
    }
    for places in 0..=5 {
        for center in [
            0.125_f64,
            1.005,
            2.675,
            9.99995,
            2.0_f64.powi(52 - places),
            2.0_f64.powi(-11 - places),
        ] {
            for value in [center.next_down(), center, center.next_up()] {
                for signed in [value, -value] {
                    let precision = places as usize;
                    show(
                        signed,
                        &format!("Fixed({places})"),
                        &format!("{signed:.precision$}"),
                    );
                }
            }
        }
    }
    check("float-extremes", &source, &expected);
}

#[test]
fn quote_counts_expansion_before_reserving() {
    use std::fmt::Write;
    let mut source = String::from(
        r#"import "phos_libs":text_string as text
import "phos_libs":text_format as format

def show(points List[Int], size Int):
    value := text:encode(points)
    print(format:quote(value, size))
    print(format:quote(value, size - 1))

def main():
    print(format:quote("", -1))
"#,
    );
    let mut expected = String::from("Err(InvalidByteLimit(-1))\n");
    for value in [
        "\0",
        "\n\r\t",
        "\u{1b}",
        "\\\"",
        "e\u{301}",
        "👩🏽‍💻",
        "\u{10ffff}",
        &"\n".repeat(63),
        &"\n".repeat(64),
        &"界".repeat(100),
        &"a".repeat(126),
        &"b".repeat(127),
        &"request accepted".repeat(20),
        &(0u8..=127).map(char::from).collect::<String>(),
        &"Ä😀Berlin".repeat(128),
        &"a\\b\n".repeat(64),
        &format!("{}\u{301}", "a".repeat(127)),
        &format!("{}\0", "b".repeat(126)),
    ] {
        let quoted = format!("{value:?}");
        let points: Vec<_> = value.chars().map(u32::from).collect();
        writeln!(source, "    show({points:?}, {})", quoted.len()).unwrap();
        writeln!(
            expected,
            "Ok({quoted:?})\nErr(OutputLimitExceeded({}))",
            quoted.len() - 1
        )
        .unwrap();
    }
    check("quote-size", &source, &expected);
}

#[test]
fn values_handbook() {
    handbook(
        "## Dezimaldarstellung",
        "values-handbook",
        "Ok(\"-0\")\nOk(\"12.2\")\nOk(\"1.25e2\")\nOk(\"false\")\nErr(OutputLimitExceeded(3))\n",
    );
}

#[test]
fn write_reports_byte_offsets() {
    check(
        "format-write",
        r#"import "phos_libs":text_format as format
from "phos_libs":io_stream import IoErr

type Sink all:
    data List[U8]
    stop Int
    result Int

def Sink.write(self!mut, bytes Slice[U8]) -> Result[Int, IoErr]:
    if len(self.data) == self.stop:
        if self.result == 99:
            return Err(IoErr.PermissionDenied)
        return self.result
    pos := 0
    if pos in 0..len(bytes):
        item := bytes[pos]
        self.data.append(item)
        return 1
    return 0

def send(stop Int, result Int, limit Int):
    sink := Sink(data=[], stop=stop, result=result)
    field := "a😀"
    print(format:write(sink!mut, field!take, limit), sink.data)

def main():
    send(5, 0, 5)
    send(2, 0, 5)
    send(2, 99, 5)
    send(2, -1, 5)
    send(2, 4, 5)
    send(0, 99, 4)
    send(0, 99, -1)
    sink := Sink(data=[], stop=0, result=99)
    print(format:write(sink!mut, "", 0))
"#,
        "Ok(5) [97, 240, 159, 152, 128]\nErr(NoProgress(2)) [97, 240]\nErr(Io(2, PermissionDenied)) [97, 240]\nErr(InvalidCount(2, -1)) [97, 240]\nErr(InvalidCount(2, 4)) [97, 240]\nErr(OutputLimitExceeded(4, 5)) []\nErr(InvalidByteLimit(-1)) []\nOk(0)\n",
    );
}

#[test]
fn writer_handbook() {
    handbook(
        "## An einen Writer",
        "writer-handbook",
        "Ok(5) 5\nErr(OutputLimitExceeded(4, 5)) 5\n",
    );
}

#[test]
fn quoted_fields_keep_bytes_and_offsets_across_short_writes() {
    let source = r#"import "phos_libs":text_format as format
import "phos_libs":text_string as text
from "phos_libs":io_stream import IoErr

type Sink all:
    data List[U8]
    stop Int

def Sink.write(self!mut, bytes Slice[U8]) -> Result[Int, IoErr]:
    if len(self.data) == self.stop:
        return Err(IoErr.PermissionDenied)
    count := 0
    for pos in 0..len(bytes):
        if count == 3 or len(self.data) == self.stop:
            return count
        if pos in 0..len(bytes):
            item := bytes[pos]
            self.data.append(item)
            count += 1
    return count

def run(value Str, size Int, stop Int):
    sink := Sink(data=[], stop=stop)
    result := format:quote(value, size)
    match result!take:
        Ok(field):
            print(format:write(sink!mut, field!take, size), sink.data)
        Err(cause):
            print(cause, sink.data)

def main():
    clean := text:repeat("Ä😀Berlin", 16) || "failed"
    run(clean, 194, 194)
    run(clean, 194, 136)
    run(clean, 193, 194)
    escaped := f"{clean}\n"
    run(escaped, 196, 196)
    run(escaped, 195, 196)
"#;
    let clean = "Ä😀Berlin".repeat(16);
    let quoted = format!("{clean:?}");
    let line = format!("{clean}\n");
    let escaped = format!("{line:?}");
    let expected = format!(
        "Ok(194) {:?}\nErr(Io(136, PermissionDenied)) {:?}\nOutputLimitExceeded(193) []\nOk(196) {:?}\nOutputLimitExceeded(195) []\n",
        quoted.as_bytes(),
        &quoted.as_bytes()[..136],
        escaped.as_bytes()
    );
    check("format-write-quote", source, &expected);
}
