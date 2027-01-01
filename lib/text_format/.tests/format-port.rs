use super::cli_project::Project;
use std::fmt::Write;

#[test]
fn format_padding_matches_rust_formatter_by_unicode_scalar() {
    let repeated = "aé😀e\u{301}\t中".repeat(12);
    let inputs = [
        "",
        "a",
        "abc",
        "ä😀",
        "e\u{301}",
        "👩🏽‍💻",
        "🇩🇪",
        "a\0\n\r\t",
        "\u{7f}\u{80}\u{7ff}\u{800}\u{10000}\u{10ffff}",
        repeated.as_str(),
    ];
    let mut source = String::from(
        r#"import "phos_libs":text_format as format
import "phos_libs":text_string as text

def check(points List[Int], width Int):
    value := text:encode(points)
    print(format:pad_left(value, width), format:pad_right(value, width))

def main():
"#,
    );
    let mut expected = String::new();
    for input in inputs {
        let points: Vec<_> = input.chars().map(u32::from).collect();
        let size = points.len();
        for width in [0, 1, 2, size.saturating_sub(1), size, size + 1, 128] {
            writeln!(source, "    check({points:?}, {width})").unwrap();
            let left = format!("{input:>width$}");
            let right = format!("{input:<width$}");
            writeln!(expected, "Ok({left:?}) Ok({right:?})").unwrap();
        }
    }
    let project = Project::new("format-reference");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn format_padding_handbook_and_errors() {
    let project = Project::new("format-handbook");
    let source = include_str!("examples-format.md")
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    project.write("handbook.phos", source);

    // Non-ASCII input makes the byte capacity exceed Int::MAX for the
    // requested width. The implementation rejects before allocation.
    project.write(
        "errors.phos",
        r#"import "phos_libs":text_format as format

def main():
    print(format:pad_left("", -1), format:pad_right("abc", -1))
    print(format:pad_left("ä", 9223372036854775807))
    print(format:pad_right("😀", 9223372036854775807))
    print(format:pad_left("👩🏽‍💻", 9223372036854775804))
    print(format:pad_right("👩🏽‍💻", 9223372036854775804))
    print(format:pad_left("", 0), format:pad_right("", 0))
"#,
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["handbook.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(\"  ä😀\")\nOk(\"ä😀  \")\nOk(\"  \")\nOk(\"abc\")\nErr(NegativeWidth(-1))\n",
            "{profile}"
        );

        let out = project.invoke("run", &["errors.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Err(NegativeWidth(-1)) Err(NegativeWidth(-1))\nErr(OutputTooLarge(9223372036854775807))\nErr(OutputTooLarge(9223372036854775807))\nErr(OutputTooLarge(9223372036854775804))\nErr(OutputTooLarge(9223372036854775804))\nOk(\"\") Ok(\"\")\n",
            "{profile}"
        );
    }
}

#[test]
fn format_padding_caller_byte_budget() {
    let project = Project::new("format-budget");
    let source = include_str!("examples-format.md")
        .split("```phos\n")
        .nth(2)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    project.write("budget.phos", source);

    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["budget.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(\"  ä😀\")\nOk(\"ä😀  \")\nfalse\nfalse\ntrue\ntrue\nfalse\nfalse\nfalse\nfalse\n",
            "{profile}"
        );
    }
}

#[test]
fn format_text_alignment_precision_and_fill_match_rust_scalars() {
    let inputs = ["", "abc", "ä😀", "e\u{301}", "👩🏽‍💻", "🇩🇪", "a\0\n", "中𐀀"];
    let mut source = String::from(
        r#"import "phos_libs":text_format as format
import "phos_libs":text_string as text

def check(points List[Int], width Int, precision format:TextPrecision, alignment format:TextAlignment, fill U32, budget Int):
    value := text:encode(points)
    print(format:format_text(value, width, precision, alignment, fill, budget))

def main():
"#,
    );
    let mut expected = String::new();
    for input in inputs {
        let points: Vec<_> = input.chars().map(u32::from).collect();
        for (width, precision) in [(0, None), (7, None), (4, Some(0)), (5, Some(2))] {
            let maximum = precision.unwrap_or_else(|| input.chars().count());
            let mode = precision.map_or("format:TextPrecision.Unlimited".to_owned(), |n| {
                format!("format:TextPrecision.Limit({n})")
            });
            for (alignment, fill, reference) in [
                ("Left", '*', format!("{input:*<width$.maximum$}")),
                ("Right", '界', format!("{input:界>width$.maximum$}")),
                ("Center", '🦀', format!("{input:🦀^width$.maximum$}")),
                ("Center", ' ', format!("{input:^width$.maximum$}")),
            ] {
                writeln!(
                    source,
                    "    check({points:?}, {width}, {mode}, format:TextAlignment.{alignment}, {}, {})",
                    u32::from(fill),
                    reference.len()
                )
                .unwrap();
                writeln!(expected, "Ok({reference:?})").unwrap();
            }
        }
    }
    let project = Project::new("format-text-scalar");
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
fn format_text_budget_errors_and_legacy_contract() {
    let project = Project::new("format-text-budget");
    let handbook = include_str!("examples-format.md")
        .split("```phos\n")
        .nth(3)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    project.write("handbook.phos", handbook);
    project.write(
        "main.phos",
        r#"import "phos_libs":text_format as format

def main():
    print(format:format_text("é𐐀", 4, format:TextPrecision.Limit(1), format:TextAlignment.Center, 128512, 14))
    print(format:format_text("é𐐀", 4, format:TextPrecision.Limit(1), format:TextAlignment.Center, 128512, 13))
    print(format:format_text("é𐐀", 0, format:TextPrecision.Unlimited, format:TextAlignment.Left, 32, 5))
    print(format:format_text("é𐐀", 0, format:TextPrecision.Limit(1), format:TextAlignment.Left, 32, 2))
    print(format:format_text("é𐐀", 0, format:TextPrecision.Limit(0), format:TextAlignment.Right, 32, 0))
    print(format:format_text("", 0, format:TextPrecision.Unlimited, format:TextAlignment.Left, 0, 0))
    print(format:format_text("", 2, format:TextPrecision.Unlimited, format:TextAlignment.Left, 0, 2))
    print(format:format_text("", -1, format:TextPrecision.Unlimited, format:TextAlignment.Left, 32, 0))
    print(format:format_text("", 0, format:TextPrecision.Limit(-1), format:TextAlignment.Left, 32, 0))
    print(format:format_text("", 0, format:TextPrecision.Unlimited, format:TextAlignment.Left, 55296, 0))
    print(format:format_text("", 0, format:TextPrecision.Unlimited, format:TextAlignment.Left, 1114112, 0))
    print(format:format_text("", 0, format:TextPrecision.Unlimited, format:TextAlignment.Left, 4294967295, 0))
    print(format:format_text("", 0, format:TextPrecision.Unlimited, format:TextAlignment.Left, 32, -1))
    print(format:format_text("ä", 9223372036854775807, format:TextPrecision.Unlimited, format:TextAlignment.Right, 32, 9223372036854775807))
    print(format:format_text("", 9223372036854775807, format:TextPrecision.Unlimited, format:TextAlignment.Center, 128512, 1024))
    print(format:format_text("abc", 1, format:TextPrecision.Limit(9223372036854775807), format:TextAlignment.Right, 32, 3))
    print(format:pad_left("é", 2), format:pad_right("é", 2))
    print(format:pad_left("", -1))
"#,
    );
    let expected = concat!(
        "Ok(\"😀é😀😀\")\n",
        "Err(OutputLimitExceeded(13))\n",
        "Err(OutputLimitExceeded(5))\n",
        "Ok(\"é\")\nOk(\"\")\nOk(\"\")\nOk(\"\\0\\0\")\n",
        "Err(FormatErr(NegativeWidth(-1)))\n",
        "Err(NegativePrecision(-1))\n",
        "Err(InvalidFill(55296))\nErr(InvalidFill(1114112))\nErr(InvalidFill(4294967295))\n",
        "Err(InvalidByteLimit(-1))\n",
        "Err(OutputLimitExceeded(9223372036854775807))\n",
        "Err(OutputLimitExceeded(1024))\n",
        "Ok(\"abc\")\nOk(\" é\") Ok(\"é \")\nErr(NegativeWidth(-1))\n"
    );
    for profile in ["dev", "prod"] {
        let handbook = project.invoke("run", &["handbook.phos", "-p", profile]);
        assert!(handbook.status.success(), "{profile}: {handbook:?}");
        assert!(handbook.stderr.is_empty(), "{profile}: {handbook:?}");
        assert_eq!(
            String::from_utf8_lossy(&handbook.stdout),
            "Ok(\"😀é😀😀\")\nErr(OutputLimitExceeded(13))\nOk(\"ab*\")\nOk(\"e\")\n",
            "{profile}"
        );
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
