use super::cli_project::Project;
use std::fmt::Write as _;

#[test]
fn format_integer_reference_vectors_dev_prod() {
    // Rust's signed nondecimal formatting is two's complement; use the
    // independent unsigned-magnitude formatter plus our documented policy.
    let values = [
        i64::MIN,
        i64::MIN + 1,
        -65536,
        -255,
        -42,
        -1,
        0,
        1,
        7,
        8,
        15,
        16,
        42,
        255,
        65536,
        i64::MAX - 1,
        i64::MAX,
    ];
    let mut source = String::from("import \"phos_libs\":text_format as format\n\ndef main():\n");
    let mut expected = String::new();
    for value in values {
        let v = if value == i64::MIN {
            "-9223372036854775807 - 1".to_string()
        } else {
            value.to_string()
        };
        let magnitude = value.unsigned_abs();
        for (base, prefix, digits) in [
            ("Binary", "0b", format!("{magnitude:b}")),
            ("Octal", "0o", format!("{magnitude:o}")),
            ("Decimal", "", format!("{magnitude}")),
            ("HexLower", "0x", format!("{magnitude:x}")),
            ("HexUpper", "0X", format!("{magnitude:X}")),
        ] {
            for (sign, alternate, width, precision, zero) in [
                ("NegativeOnly", false, 0usize, 0usize, false),
                ("Always", true, 12, 0, true),
                ("Space", true, 11, 6, false),
                ("NegativeOnly", true, 67, 65, true),
                ("Always", false, 4, 8, false),
            ] {
                let sign_str = if value < 0 {
                    "-"
                } else if sign == "Always" {
                    "+"
                } else if sign == "Space" {
                    " "
                } else {
                    ""
                };
                let pre = if alternate { prefix } else { "" };
                let padded_digits = format!("{digits:0>precision$}");
                let occupied = sign_str.len() + pre.len() + padded_digits.len();
                let padding = width.saturating_sub(occupied);
                let result = if zero {
                    format!("{sign_str}{pre}{}{padded_digits}", "0".repeat(padding))
                } else {
                    format!("{}{sign_str}{pre}{padded_digits}", " ".repeat(padding))
                };
                let budget = result.len();
                writeln!(
                    source,
                    "    print(format:format_integer({v}, format:IntegerBase.{base}, {alternate}, format:IntegerSign.{sign}, {width}, {precision}, {zero}, {budget}))"
                )
                .unwrap();
                writeln!(expected, "Ok({result:?})").unwrap();
            }
        }
    }
    let p = Project::new("format-integer-ref");
    p.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn format_integer_digit_thresholds_and_budget() {
    // All representable powers of two and ten and adjacent values: exercise
    // both signs plus MIN/MAX and their neighbours with exact/short budgets.
    let mut values = vec![i64::MIN, i64::MIN + 1, i64::MAX - 1, i64::MAX, 0];
    for power in (0..63)
        .map(|p| 1i64 << p)
        .chain((0..19).map(|p| 10i64.pow(p)))
    {
        for value in [power - 1, power, power + 1] {
            values.extend([value, -value]);
        }
    }
    values.sort_unstable();
    values.dedup();
    assert_eq!(values.len(), 481);
    let mut source = String::from(
        r#"import "phos_libs":text_format as format

def check(value Int, base format:IntegerBase, budget Int):
    print(format:format_integer(value, base, false, format:IntegerSign.NegativeOnly, 0, 0, false, budget))
    print(format:format_integer(value, base, false, format:IntegerSign.NegativeOnly, 0, 0, false, budget - 1))

def main():
"#,
    );
    let mut expected = String::new();
    for value in values {
        let v = if value == i64::MIN {
            "-9223372036854775807 - 1".to_string()
        } else {
            value.to_string()
        };
        let magnitude = value.unsigned_abs();
        let marker = if value < 0 { "-" } else { "" };
        for (base, digits) in [
            ("Binary", format!("{magnitude:b}")),
            ("Octal", format!("{magnitude:o}")),
            ("Decimal", format!("{magnitude}")),
            ("HexLower", format!("{magnitude:x}")),
            ("HexUpper", format!("{magnitude:X}")),
        ] {
            let result = format!("{marker}{digits}");
            let budget = result.len();
            writeln!(
                source,
                "    check({v}, format:IntegerBase.{base}, {budget})"
            )
            .unwrap();
            writeln!(
                expected,
                "Ok({result:?})\nErr(OutputLimitExceeded({}))",
                budget - 1
            )
            .unwrap();
        }
    }
    let p = Project::new("format-integer-thresholds");
    p.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn format_integer_handbook_and_limits() {
    let source = include_str!("examples-format.md")
        .split("## Ganze Zahlen")
        .nth(1)
        .unwrap()
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let p = Project::new("format-integer-limits");
    p.write("handbook.phos", source);
    p.write(
        "errors.phos",
        r#"import "phos_libs":text_format as format

def main():
    print(format:format_integer(0, format:IntegerBase.Decimal, false, format:IntegerSign.NegativeOnly, 0, 0, false, 0))
    print(format:format_integer(42, format:IntegerBase.HexLower, true, format:IntegerSign.Always, 8, 0, true, 7))
    print(format:format_integer(42, format:IntegerBase.HexLower, true, format:IntegerSign.Always, 8, 0, true, 8))
    print(format:format_integer(42, format:IntegerBase.Decimal, false, format:IntegerSign.NegativeOnly, -1, 0, false, 8))
    print(format:format_integer(42, format:IntegerBase.Decimal, false, format:IntegerSign.NegativeOnly, 0, -1, false, 8))
    print(format:format_integer(42, format:IntegerBase.Decimal, false, format:IntegerSign.NegativeOnly, 0, 0, false, -1))
    print(format:format_integer(0, format:IntegerBase.Decimal, false, format:IntegerSign.NegativeOnly, 9223372036854775807, 0, true, 64))
    print(format:format_integer(0, format:IntegerBase.Decimal, false, format:IntegerSign.NegativeOnly, 0, 9223372036854775807, false, 64))
    print(format:format_integer(-1, format:IntegerBase.Binary, true, format:IntegerSign.Always, 0, 9223372036854775807, true, 9223372036854775807))
    print(format:format_integer(-9223372036854775807 - 1, format:IntegerBase.Binary, true, format:IntegerSign.Always, 0, 0, false, 66))
    print(format:format_integer(0, format:IntegerBase.Decimal, true, format:IntegerSign.NegativeOnly, 0, 0, false, 1))
"#,
    );
    for profile in ["dev", "prod"] {
        let book = p.invoke("run", &["handbook.phos", "-p", profile]);
        assert!(book.status.success(), "{profile}: {book:?}");
        assert!(book.stderr.is_empty(), "{profile}: {book:?}");
        assert_eq!(
            String::from_utf8_lossy(&book.stdout),
            "Ok(\"-0x00002a\")\nOk(\"   +0o052\")\nOk(\"0\")\nErr(OutputLimitExceeded(8))\n"
        );
        let out = p.invoke("run", &["errors.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Err(OutputLimitExceeded(0))\nErr(OutputLimitExceeded(7))\nOk(\"+0x0002a\")\nErr(FormatErr(NegativeWidth(-1)))\nErr(NegativePrecision(-1))\nErr(InvalidByteLimit(-1))\nErr(OutputLimitExceeded(64))\nErr(OutputLimitExceeded(64))\nErr(OutputLimitExceeded(9223372036854775807))\nErr(OutputLimitExceeded(66))\nOk(\"0\")\n",
            "{profile}"
        );
    }
}
