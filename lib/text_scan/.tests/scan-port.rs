use super::cli_project::Project;
use std::fmt::Write;

fn position(input: &str, offset: usize) -> String {
    // Independent reference: derive coordinates from the prefix rather than
    // accumulating scanner state. Rust validates the UTF-8 boundary.
    let prefix = &input[..offset];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
    let column = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
    format!("Position {{ byte_offset: {offset}, line: {line}, column: {column} }}")
}

#[test]
fn scan_matches_rust_unicode_boundaries_and_prefix_coordinates() {
    let repeated = "aé😀\r\n\t◌́\r".repeat(32);
    let inputs = [
        "",
        "a\0\t a\r",
        "\r\n\r\n\n",
        "\r\nX\rY\n\r\n", // CRLF and isolated CR/LF boundaries for parsers
        "é😀e\u{301}\r\n中\u{2028}\u{feff}",
        "\u{7f}\u{80}\u{7ff}\u{800}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}",
        repeated.as_str(),
    ];
    let mut source = String::from(
        r#"import "phos_libs":text_scan as scan
import "phos_libs":text_string as text

def check(points List[Int]):
    state := scan:cursor(text:encode(points))
    for _index in 0..len(points):
        print(scan:cursor_position(state))
        print(scan:cursor_peek(state), scan:cursor_peek(state))
        print(scan:cursor_read(state!mut))
    print(scan:cursor_position(state))
    print(scan:cursor_peek(state))
    print(scan:cursor_read(state!mut))
    print(scan:cursor_read(state!mut))
    print(scan:cursor_position(state))

def main():
"#,
    );
    let mut expected = String::new();
    for input in inputs {
        let points: Vec<_> = input.chars().map(u32::from).collect();
        writeln!(source, "    check({points:?})").unwrap();
        for (offset, point) in input.char_indices() {
            writeln!(
                expected,
                "{}\nSome({}) Some({})\nOk({})",
                position(input, offset),
                u32::from(point),
                u32::from(point),
                u32::from(point)
            )
            .unwrap();
        }
        let end = position(input, input.len());
        writeln!(
            expected,
            "{end}\nNone\nErr(EndOfInput({end}))\nErr(EndOfInput({end}))\n{end}"
        )
        .unwrap();
    }
    let project = Project::new("scan-reference");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn scan_handbook_and_out_of_bounds() {
    let project = Project::new("scan-handbook");
    let source = include_str!("examples-scan.md")
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    project.write("handbook.phos", source);
    project.write(
        "bounds.phos",
        r#"import "phos_libs":text_scan as scan

def main():
    state := scan:cursor("ä")
    state.index = -1
    print(scan:cursor_peek(state), scan:cursor_read(state!mut))
    print(scan:cursor_position(state))
    state.index = 2
    print(scan:cursor_peek(state), scan:cursor_read(state!mut))
    print(scan:cursor_position(state))
"#,
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["handbook.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Position { byte_offset: 0, line: 1, column: 1 }\nSome(228)\nOk(228)\nOk(13)\nOk(10)\nOk(128512)\nPosition { byte_offset: 8, line: 2, column: 2 }\nNone\nErr(EndOfInput(Position { byte_offset: 8, line: 2, column: 2 }))\n",
            "{profile}"
        );
        let out = project.invoke("run", &["bounds.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "None Err(InvalidIndex(-1))\nPosition { byte_offset: 0, line: 1, column: 1 }\nNone Err(InvalidIndex(2))\nPosition { byte_offset: 0, line: 1, column: 1 }\n",
            "{profile}"
        );
    }
}

#[test]
fn scan_rejects_malformed_public_state_atomically() {
    let project = Project::new("scan-malformed");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_scan as scan

def check(state scan:Cursor!mut):
    print(scan:cursor_peek(state), scan:cursor_read(state!mut))
    print(state.index, scan:cursor_position(state))

def main():
    state := scan:cursor("ä")
    state.byte_offset = -1
    check(state!mut)
    state.byte_offset = 0
    state.line = 0
    check(state!mut)
    state.line = 1
    state.column = 0
    check(state!mut)
    state.column = 1
    state.byte_offset = 9223372036854775806
    check(state!mut)
    state.byte_offset = 0
    state.column = 9223372036854775807
    check(state!mut)
    state.column = 1
    surrogate List[U32] := [55296]
    state.points = surrogate!take
    check(state!mut)
    outside List[U32] := [1114112]
    state.points = outside!take
    check(state!mut)
    newline := scan:cursor("\n")
    newline.line = 9223372036854775807
    check(newline!mut)
    valid := scan:cursor("a")
    valid.byte_offset = 9223372036854775806
    check(valid!mut)
    check(valid!mut)
    last_line := scan:cursor("a")
    last_line.line = 9223372036854775807
    check(last_line!mut)
    last_column := scan:cursor("\n")
    last_column.column = 9223372036854775807
    check(last_column!mut)
"#,
    );
    let zero = "Position { byte_offset: 0, line: 1, column: 1 }";
    let p = |offset, line, column| {
        format!("Position {{ byte_offset: {offset}, line: {line}, column: {column} }}")
    };
    let max = i64::MAX;
    let invalid = [p(-1, 1, 1), p(0, 0, 1), p(0, 1, 0)];
    let overflow = [p(max - 1, 1, 1), p(0, 1, max)];
    let mut expected = String::new();
    for pos in invalid {
        writeln!(expected, "Some(228) Err(InvalidPosition({pos}))\n0 {pos}").unwrap();
    }
    for pos in overflow {
        writeln!(expected, "Some(228) Err(PositionOverflow({pos}))\n0 {pos}").unwrap();
    }
    for _ in 0..2 {
        writeln!(expected, "None Err(InvalidScalar(0))\n0 {zero}").unwrap();
    }
    let line_overflow = p(0, max, 1);
    let at_end = p(max, 1, 2);
    writeln!(
        expected,
        "Some(10) Err(PositionOverflow({line_overflow}))\n0 {line_overflow}\nSome(97) Ok(97)\n1 {at_end}\nNone Err(EndOfInput({at_end}))\n1 {at_end}"
    )
    .unwrap();
    writeln!(
        expected,
        "Some(97) Ok(97)\n1 {}\nSome(10) Ok(10)\n1 {}",
        p(1, max, 2),
        p(1, 2, 1)
    )
    .unwrap();
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn utf8_cursor_borrowed_source_matches_independent_reference() {
    let repeated = "aé😀\r\n\t◌́\r".repeat(32);
    let inputs = [
        "",
        "a\0\t a\r",
        "\r\n\r\n\n",
        "\u{feff}é😀e\u{301}\r\n中\u{2028}",
        "\u{7f}\u{80}\u{7ff}\u{800}\u{d7ff}\u{e000}\u{ffff}\u{10000}\u{10ffff}",
        repeated.as_str(),
    ];
    let mut source = String::from(
        r#"import "phos_libs":text_scan as scan
import "phos_libs":text_string as text

def check(points List[Int]):
    source := text:encode(points)
    state := scan:utf8_cursor()
    for _index in 0..len(points):
        mark := scan:utf8_mark(state)
        print(scan:utf8_position(state))
        print(scan:utf8_peek(source, state), scan:utf8_peek(source, state))
        print(scan:utf8_next(source, state!mut))
        print(scan:utf8_span(source, state, mark))
    print(scan:utf8_position(state))
    print(scan:utf8_eof(source, state))
    print(scan:utf8_peek(source, state))
    print(scan:utf8_next(source, state!mut))
    print(scan:utf8_position(state))

def main():
"#,
    );
    let mut expected = String::new();
    for input in inputs {
        let points: Vec<_> = input.chars().map(u32::from).collect();
        writeln!(source, "    check({points:?})").unwrap();
        for (offset, point) in input.char_indices() {
            writeln!(
                expected,
                "{}\nOk({}) Ok({})\nOk({})\nOk(Utf8Span {{ begin: {offset}, end: {} }})",
                position(input, offset),
                u32::from(point),
                u32::from(point),
                u32::from(point),
                offset + point.len_utf8()
            )
            .unwrap();
        }
        let end = position(input, input.len());
        writeln!(
            expected,
            "{end}\nOk(true)\nErr(EndOfInput({end}))\nErr(EndOfInput({end}))\n{end}"
        )
        .unwrap();
    }
    let project = Project::new("scan-utf8-reference");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn utf8_cursor_atomic_marks_and_ranges() {
    let project = Project::new("scan-utf8-marks");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_scan as scan

def main():
    source := "ä\r\n😀"
    state := scan:utf8_cursor()
    zero := scan:utf8_mark(state)
    print(scan:utf8_starts_with(source, state, "ä\r"))
    print(scan:utf8_consume_if(source, state!mut, 13))
    print(scan:utf8_position(state))
    print(scan:utf8_consume_if(source, state!mut, 228))
    after := scan:utf8_mark(state)
    print(scan:utf8_advance(source, state!mut, -1))
    print(scan:utf8_advance(source, state!mut, 4))
    print(scan:utf8_position(state))
    print(scan:utf8_advance(source, state!mut, 2))
    print(scan:utf8_position(state))
    print(scan:utf8_reset(source, state!mut, scan:Position(1,1,1)))
    print(scan:utf8_reset(source, state!mut, scan:Position(2,3,7)))
    print(scan:utf8_position(state))
    span := scan:utf8_span(source, state, after) || scan:Utf8Span(0,0)
    print(span, scan:utf8_copy_span(source, span))
    print(scan:utf8_copy_span(source, scan:Utf8Span(1,2)))
    print(scan:utf8_copy_span(source, scan:Utf8Span(-1,4)))
    print(scan:utf8_copy_span(source, scan:Utf8Span(4,2)))
    print(scan:utf8_reset(source, state!mut, after))
    print(scan:utf8_reset(source, state!mut, zero))
    print(scan:utf8_span(source, state, after))
    print(scan:utf8_position(state))
    state.byte_offset = 1
    print(scan:utf8_next(source, state!mut))
    print(scan:utf8_position(state))
    state.byte_offset = 0
    state.column = 9223372036854775807
    print(scan:utf8_next(source, state!mut))
    print(scan:utf8_position(state))
"#,
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        let expected = concat!(
            "Ok(true)\nOk(false)\nPosition { byte_offset: 0, line: 1, column: 1 }\nOk(true)\n",
            "Err(InvalidCount(-1))\nErr(EndOfInput(Position { byte_offset: 8, line: 2, column: 2 }))\n",
            "Position { byte_offset: 2, line: 1, column: 2 }\nOk(true)\nPosition { byte_offset: 4, line: 2, column: 1 }\n",
            "Err(InvalidMark(Position { byte_offset: 1, line: 1, column: 1 }))\n",
            "Err(InvalidMark(Position { byte_offset: 2, line: 3, column: 7 }))\n",
            "Position { byte_offset: 4, line: 2, column: 1 }\nUtf8Span { begin: 2, end: 4 } Ok(\"\\r\\n\")\n",
            "Err(InvalidSpan(1, 2))\nErr(InvalidSpan(-1, 4))\nErr(InvalidSpan(4, 2))\nOk(true)\nOk(true)\n",
            "Err(InvalidSpan(2, 0))\nPosition { byte_offset: 0, line: 1, column: 1 }\n",
            "Err(InvalidOffset(1))\nPosition { byte_offset: 1, line: 1, column: 1 }\n",
            "Err(PositionOverflow(Position { byte_offset: 0, line: 1, column: 9223372036854775807 }))\n",
            "Position { byte_offset: 0, line: 1, column: 9223372036854775807 }\n",
        );
        assert_eq!(text, expected, "{profile}");
    }
}

#[test]
fn utf8_cursor_handbook_example() {
    let source = include_str!("examples-scan.md")
        .split("```phos\n")
        .nth(2)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("scan-utf8-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(228)\nOk(true)\nOk(true)\nOk(true)\nPosition { byte_offset: 4, line: 2, column: 1 }\nUtf8Span { begin: 0, end: 4 } Ok(\"ä\\r\\n\")\nOk(true)\nPosition { byte_offset: 0, line: 1, column: 1 }\n",
            "{profile}"
        );
    }
}

#[test]
fn utf8_bounded_lines_match_independent_rust_spans() {
    let repeated = "\u{feff}é😀\r\n\n\t中\rX\n".repeat(24);
    let inputs = [
        "",
        "\n",
        "\r\n",
        "\r",
        "\r\r\n",
        "a\n",
        "a\r\nb",
        "\u{feff}é😀\r\n\n\t中\rX",
        "a\0\n\u{2028}x",
        repeated.as_str(),
    ];
    let mut source = String::from(
        r#"import "phos_libs":text_scan as scan
import "phos_libs":text_string as text

def check(points List[Int], count Int):
    source := text:encode(points)
    state := scan:utf8_cursor()
    for _index in 0..count:
        print(scan:utf8_take_line(source, state!mut, 100000))
        print(scan:utf8_position(state))
    print(scan:utf8_take_line(source, state!mut, 0))

def main():
"#,
    );
    let mut expected = String::new();
    for input in inputs {
        let points: Vec<_> = input.chars().map(u32::from).collect();
        let segments: Vec<_> = input.split_inclusive('\n').collect();
        writeln!(source, "    check({points:?}, {})", segments.len()).unwrap();
        let mut begin = 0;
        for segment in segments {
            let (content, ending) = if let Some(content) = segment.strip_suffix("\r\n") {
                (content, "CrLf")
            } else if let Some(content) = segment.strip_suffix('\n') {
                (content, "Lf")
            } else {
                (segment, "Unterminated")
            };
            let end = begin + content.len();
            writeln!(
                expected,
                "Ok(Line(Utf8Span {{ begin: {begin}, end: {end} }}, {ending}))"
            )
            .unwrap();
            begin += segment.len();
            writeln!(expected, "{}", position(input, begin)).unwrap();
        }
        writeln!(expected, "Ok(EndOfInput)").unwrap();
    }
    let project = Project::new("scan-bounded-lines");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn utf8_bounded_tokens_and_lines_are_atomic_and_contextual() {
    let project = Project::new("scan-token-limits");
    project.write("main.phos", r#"import "phos_libs":text_scan as scan

def all(point U32) -> Bool:
    return true

def unicode(point U32) -> Bool:
    return point >= 128

def main():
    source := "ä😀\r\n\n123 x\r"
    state := scan:utf8_cursor()
    print(scan:utf8_take_while(source, state!mut, unicode, 3))
    print(scan:utf8_position(state))
    print(scan:utf8_take_while(source, state!mut, unicode, 0))
    print(scan:utf8_take_while(source, state!mut, unicode, -1))
    print(scan:utf8_take_line(source, state!mut, 5))
    print(scan:utf8_position(state))
    print(scan:utf8_take_line(source, state!mut, 6))
    print(scan:utf8_position(state))
    print(scan:utf8_take_line(source, state!mut, 0))
    print(scan:utf8_take_while(source, state!mut, scan:utf8_ascii_digit, 3))
    print(scan:utf8_take_while(source, state!mut, unicode, 0))
    print(scan:utf8_skip_whitespace(source, state!mut, 1))
    print(scan:utf8_take_line(source, state!mut, 1))
    print(scan:utf8_position(state))
    print(scan:utf8_take_line(source, state!mut, 2))
    print(scan:utf8_take_line(source, state!mut, 0))
    print(scan:utf8_skip_while(source, state!mut, all, 0))
    print(scan:utf8_take_while(source, state!mut, all, 0))
    print(scan:utf8_position(state))
    tabs := scan:utf8_cursor()
    print(scan:utf8_skip_whitespace("\t\r\n x", tabs!mut, 3))
    print(scan:utf8_position(tabs))
    print(scan:utf8_skip_whitespace("\t\r\n x", tabs!mut, 4))
    print(scan:utf8_position(tabs))
    bad := scan:Utf8Cursor(1,1,1)
    print(scan:utf8_take_while("ä", bad!mut, all, 10))
    print(scan:utf8_position(bad))
    bad.byte_offset = 0
    bad.column = 9223372036854775807
    print(scan:utf8_take_line("x", bad!mut, 10))
    print(scan:utf8_position(bad))
    edge := scan:Utf8Cursor(0,9223372036854775807,1)
    print(scan:utf8_take_line("\r\n", edge!mut, 0))
    print(scan:utf8_position(edge))
    points List[U32] := [0,9,10,11,12,13,14,32,47,48,57,58,64,65,70,71,90,91,96,97,102,103,122,123,160,65279]
    for point in points:
        print(scan:utf8_ascii_whitespace(point), scan:utf8_ascii_digit(point), scan:utf8_ascii_alpha(point), scan:utf8_ascii_alnum(point), scan:utf8_ascii_hex(point))
"#);
    let mut expected = String::from(concat!(
        "Err(LimitExceeded(Position { byte_offset: 2, line: 1, column: 2 }, 3))\n",
        "Position { byte_offset: 0, line: 1, column: 1 }\n",
        "Err(LimitExceeded(Position { byte_offset: 0, line: 1, column: 1 }, 0))\n",
        "Err(InvalidLimit(-1))\n",
        "Err(LimitExceeded(Position { byte_offset: 2, line: 1, column: 2 }, 5))\n",
        "Position { byte_offset: 0, line: 1, column: 1 }\n",
        "Ok(Line(Utf8Span { begin: 0, end: 6 }, CrLf))\n",
        "Position { byte_offset: 8, line: 2, column: 1 }\n",
        "Ok(Line(Utf8Span { begin: 8, end: 8 }, Lf))\n",
        "Ok(Utf8Span { begin: 9, end: 12 })\n",
        "Ok(Utf8Span { begin: 12, end: 12 })\n",
        "Ok(1)\n",
        "Err(LimitExceeded(Position { byte_offset: 14, line: 3, column: 6 }, 1))\n",
        "Position { byte_offset: 13, line: 3, column: 5 }\n",
        "Ok(Line(Utf8Span { begin: 13, end: 15 }, Unterminated))\n",
        "Ok(EndOfInput)\n",
        "Ok(0)\n",
        "Ok(Utf8Span { begin: 15, end: 15 })\n",
        "Position { byte_offset: 15, line: 3, column: 7 }\n",
        "Err(LimitExceeded(Position { byte_offset: 3, line: 2, column: 1 }, 3))\n",
        "Position { byte_offset: 0, line: 1, column: 1 }\n",
        "Ok(4)\n",
        "Position { byte_offset: 4, line: 2, column: 2 }\n",
        "Err(Utf8Err(InvalidOffset(1)))\n",
        "Position { byte_offset: 1, line: 1, column: 1 }\n",
        "Err(Utf8Err(PositionOverflow(Position { byte_offset: 0, line: 1, column: 9223372036854775807 })))\n",
        "Position { byte_offset: 0, line: 1, column: 9223372036854775807 }\n",
        "Err(Utf8Err(PositionOverflow(Position { byte_offset: 1, line: 9223372036854775807, column: 2 })))\n",
        "Position { byte_offset: 0, line: 9223372036854775807, column: 1 }\n",
    ));
    for point in [
        0, 9, 10, 11, 12, 13, 14, 32, 47, 48, 57, 58, 64, 65, 70, 71, 90, 91, 96, 97, 102, 103,
        122, 123, 160, 65279,
    ] {
        let c = char::from_u32(point).unwrap();
        // Explicit ASCII whitespace incl vertical tab (Rust ASCII method
        // intentionally excludes VT under the WHATWG ASCII definition).
        let whitespace = matches!(point, 9..=13 | 32);
        writeln!(
            expected,
            "{whitespace} {} {} {} {}",
            c.is_ascii_digit(),
            c.is_ascii_alphabetic(),
            c.is_ascii_alphanumeric(),
            c.is_ascii_hexdigit()
        )
        .unwrap();
    }
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn scan_incremental_utf8_split_progress_and_atomic_errors() {
    let project = Project::new("scan-incremental-raw");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_scan as scan

def report(result scan:Utf8ChunkResult):
    match result.outcome:
        scan:Utf8ChunkOutcome.NeedInput:
            print("need",result.consumed)
        scan:Utf8ChunkOutcome.EndOfInput:
            print("end",result.consumed)
        scan:Utf8ChunkOutcome.Scalar(point,span,position):
            print("scalar",result.consumed,point,span.begin,span.end,position.line,position.column)

def main() -> Result[None, scan:Utf8ChunkErr]:
    state := scan:utf8_chunk_cursor(16)?
    raw List[U8] := [195,169,240,159,152,128,13,10,13,65]
    for index in 0..len(raw):
        report(scan:utf8_chunk_next(state!mut,raw[index..index+1],false)?)
    report(scan:utf8_chunk_next(state!mut,[],true)?)
    report(scan:utf8_chunk_next(state!mut,[],true)?)
    print(scan:utf8_chunk_position(state))
    print(scan:utf8_chunk_next(state!mut,[65],true))
    exhausted := scan:utf8_chunk_cursor(0)?
    report(scan:utf8_chunk_next(exhausted!mut,[],true)?)
    print(scan:utf8_chunk_next(exhausted!mut,[255],true))
    split := scan:utf8_chunk_cursor(2)?
    report(scan:utf8_chunk_next(split!mut,[195],false)?)
    print(scan:utf8_chunk_next(split!mut,[40],false))
    print(scan:utf8_chunk_position(split))
    report(scan:utf8_chunk_next(split!mut,[169],true)?)
    report(scan:utf8_chunk_next(split!mut,[],true)?)
    truncated := scan:utf8_chunk_cursor(4)?
    report(scan:utf8_chunk_next(truncated!mut,[240,159],false)?)
    print(scan:utf8_chunk_next(truncated!mut,[],true))
    report(scan:utf8_chunk_next(truncated!mut,[152,128],true)?)
    report(scan:utf8_chunk_next(truncated!mut,[],true)?)
    limited := scan:utf8_chunk_cursor(1)?
    print(scan:utf8_chunk_next(limited!mut,[195,169],false))
    print(scan:utf8_chunk_position(limited))
    report(scan:utf8_chunk_next(limited!mut,[195],false)?)
    print(scan:utf8_chunk_next(limited!mut,[169],false))
    invalid := scan:utf8_chunk_cursor(10)?
    print(scan:utf8_chunk_next(invalid!mut,[192,128],false))
    print(scan:utf8_chunk_next(invalid!mut,[237,160,128],false))
    print(scan:utf8_chunk_next(invalid!mut,[244,144,128,128],false))
    print(scan:utf8_chunk_next(invalid!mut,[128],false))
    print(scan:utf8_chunk_cursor(-1))
    overflow := scan:utf8_chunk_cursor(1)?
    overflow.column = 9223372036854775807
    print(scan:utf8_chunk_next(overflow!mut,[65],false))
    print(scan:utf8_chunk_position(overflow))
    return None
"#,
    );
    let pos = "Position { byte_offset: 0, line: 1, column: 1 }";
    let expected = format!(
        concat!(
            "need 1\nscalar 1 233 0 2 1 1\nneed 1\nneed 1\nneed 1\n",
            "scalar 1 128512 2 6 1 2\nscalar 1 13 6 7 1 3\nscalar 1 10 7 8 1 4\n",
            "scalar 1 13 8 9 2 1\nscalar 1 65 9 10 2 2\nend 0\nend 0\n",
            "Position {{ byte_offset: 10, line: 2, column: 3 }}\n",
            "Err(AfterEnd(Position {{ byte_offset: 10, line: 2, column: 3 }}))\n",
            "end 0\nErr(AfterEnd({pos}))\n",
            "need 1\nErr(InvalidUtf8({pos}))\n{pos}\nscalar 1 233 0 2 1 1\nend 0\n",
            "need 2\nErr(TruncatedUtf8({pos}, 2))\nscalar 2 128512 0 4 1 1\nend 0\n",
            "Err(InputLimit({pos}, 1, 1))\n{pos}\nneed 1\nErr(InputLimit({pos}, 1, 1))\n",
            "Err(InvalidUtf8({pos}))\nErr(InvalidUtf8({pos}))\nErr(InvalidUtf8({pos}))\nErr(InvalidUtf8({pos}))\n",
            "Err(InvalidLimit(-1))\n",
            "Err(PositionOverflow(Position {{ byte_offset: 0, line: 1, column: 9223372036854775807 }}))\n",
            "Position {{ byte_offset: 0, line: 1, column: 9223372036854775807 }}\n"
        ),
        pos = pos
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn scan_incremental_lines_split_crlf_and_lone_cr() {
    let project = Project::new("scan-incremental-lines");
    project.write("main.phos", r#"import "phos_libs":text_scan as scan

def report(result scan:Utf8ChunkLineResult):
    match result.outcome:
        scan:Utf8ChunkLineOutcome.NeedInput:
            print("need",result.consumed)
        scan:Utf8ChunkLineOutcome.EndOfInput:
            print("end",result.consumed)
        scan:Utf8ChunkLineOutcome.Line(span,ending):
            print("line",result.consumed,span.begin,span.end,ending)

def main() -> Result[None, scan:Utf8ChunkErr]:
    state := scan:utf8_chunk_line_cursor(16,3)?
    raw List[U8] := [195,169,13,10,10,13,65,13]
    for index in 0..len(raw):
        report(scan:utf8_chunk_take_line(state!mut,raw[index..index+1],false)?)
    report(scan:utf8_chunk_take_line(state!mut,[],true)?)
    report(scan:utf8_chunk_take_line(state!mut,[],true)?)
    print(scan:utf8_chunk_line_position(state))
    empty := scan:utf8_chunk_line_cursor(2,0)?
    report(scan:utf8_chunk_take_line(empty!mut,[13],false)?)
    report(scan:utf8_chunk_take_line(empty!mut,[10],true)?)
    report(scan:utf8_chunk_take_line(empty!mut,[],true)?)
    cr := scan:utf8_chunk_line_cursor(2,0)?
    report(scan:utf8_chunk_take_line(cr!mut,[13],false)?)
    print(scan:utf8_chunk_take_line(cr!mut,[],true))
    print(scan:utf8_chunk_line_position(cr))
    limited := scan:utf8_chunk_line_cursor(10,2)?
    print(scan:utf8_chunk_take_line(limited!mut,[65,66,67],false))
    print(scan:utf8_chunk_line_position(limited))
    multi := scan:utf8_chunk_line_cursor(10,10)?
    raw2 List[U8] := [65,13,10,66,10,67]
    first := scan:utf8_chunk_take_line(multi!mut,raw2,true)?
    report(first)
    second := scan:utf8_chunk_take_line(multi!mut,raw2[first.consumed..len(raw2)],true)?
    report(second)
    report(scan:utf8_chunk_take_line(multi!mut,raw2[first.consumed+second.consumed..len(raw2)],true)?)
    report(scan:utf8_chunk_take_line(multi!mut,[],true)?)
    return None
"#);
    let expected = concat!(
        "need 1\nneed 1\nneed 1\nline 1 0 2 CrLf\nline 1 4 4 Lf\nneed 1\nneed 1\nneed 1\n",
        "line 0 5 8 Unterminated\nend 0\nPosition { byte_offset: 8, line: 3, column: 4 }\n",
        "need 1\nline 1 0 0 CrLf\nend 0\nneed 1\n",
        "Err(LineLimit(Position { byte_offset: 0, line: 1, column: 1 }, 0))\n",
        "Position { byte_offset: 1, line: 1, column: 2 }\n",
        "Err(LineLimit(Position { byte_offset: 2, line: 1, column: 3 }, 2))\n",
        "Position { byte_offset: 0, line: 1, column: 1 }\n",
        "line 3 0 1 CrLf\nline 2 3 4 Lf\nline 1 5 6 Unterminated\nend 0\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn scan_incremental_line_rejects_forged_overlimit_or_finished_state() {
    let project = Project::new("scan-incremental-forged");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_scan as scan

def main() -> Result[None, scan:Utf8ChunkErr]:
    state := scan:utf8_chunk_line_cursor(16,1)?
    state.input.byte_offset = 10
    print(scan:utf8_chunk_take_line(state!mut,[],true))
    print(scan:utf8_chunk_line_position(state))
    ended := scan:utf8_chunk_line_cursor(16,16)?
    ended.input.byte_offset = 1
    ended.input.finished = true
    print(scan:utf8_chunk_take_line(ended!mut,[],true))
    print(scan:utf8_chunk_line_position(ended))
    return None
"#,
    );
    let expected = concat!(
        "Err(InvalidState(Position { byte_offset: 10, line: 1, column: 1 }))\n",
        "Position { byte_offset: 10, line: 1, column: 1 }\n",
        "Err(InvalidState(Position { byte_offset: 1, line: 1, column: 1 }))\n",
        "Position { byte_offset: 1, line: 1, column: 1 }\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn scan_incremental_rejects_complete_scalar_with_partial_carry() {
    let project = Project::new("scan-incremental-forged-carry");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_scan as scan

def main() -> Result[None, scan:Utf8ChunkErr]:
    state := scan:utf8_chunk_cursor(16)?
    state.carry = [65,194]
    print(scan:utf8_chunk_next(state!mut,[169,170,171,172],false))
    print(state.carry)
    state.carry = [195,169,194]
    print(scan:utf8_chunk_next(state!mut,[169],false))
    print(state.carry)
    lines := scan:utf8_chunk_line_cursor(16,16)?
    lines.input.carry = [65,194]
    print(scan:utf8_chunk_take_line(lines!mut,[169,10],false))
    print(lines.input.carry)
    return None
"#,
    );
    let expected = concat!(
        "Err(InvalidState(Position { byte_offset: 0, line: 1, column: 1 }))\n[65, 194]\n",
        "Err(InvalidState(Position { byte_offset: 0, line: 1, column: 1 }))\n[195, 169, 194]\n",
        "Err(InvalidState(Position { byte_offset: 0, line: 1, column: 1 }))\n[65, 194]\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn utf8_context_handbook_and_invalid_boundaries() {
    let source = include_str!("examples-scan.md")
        .split("```phos\n")
        .nth(5)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("scan-context");
    project.write(
        "main.phos",
        &format!(
            "{source}{}",
            r#"    print(scan:utf8_error_context(source, scan:Position(10,2,4), 3))
    print(scan:utf8_error_context(source, scan:Position(5,2,3), 6))
    print(scan:utf8_context(source, scan:Utf8Span(0,10), 9223372036854775807))
    print(scan:utf8_context(source, scan:Utf8Span(3,10), 0))
    print(scan:utf8_context(source, scan:Utf8Span(3,10), -1))
    print(scan:utf8_context(source, scan:Utf8Span(3,6), 10))
    print(scan:utf8_context("", scan:Utf8Span(0,0), 1))
    print(scan:utf8_span_equals(source, scan:Utf8Span(3,9), "ä"))
    print(scan:utf8_span_equals(source, scan:Utf8Span(10,10), ""))
    print(scan:utf8_span_equals(source, scan:Utf8Span(5,3), ""))
"#
        ),
    );
    let expected = concat!(
        "Ok(Utf8Context { focus: Utf8Span { begin: 5, end: 9 }, excerpt: Utf8Span { begin: 5, end: 10 } })\n",
        "Ok(Utf8Context { focus: Utf8Span { begin: 5, end: 9 }, excerpt: Utf8Span { begin: 5, end: 5 } })\n",
        "Ok(true)\nErr(InvalidSpan(6, 9))\n",
        "Ok(Utf8Context { focus: Utf8Span { begin: 10, end: 10 }, excerpt: Utf8Span { begin: 9, end: 10 } })\n",
        "Err(Utf8Err(InvalidMark(Position { byte_offset: 5, line: 2, column: 3 })))\n",
        "Ok(Utf8Context { focus: Utf8Span { begin: 0, end: 10 }, excerpt: Utf8Span { begin: 0, end: 10 } })\n",
        "Ok(Utf8Context { focus: Utf8Span { begin: 3, end: 10 }, excerpt: Utf8Span { begin: 3, end: 3 } })\n",
        "Err(InvalidLimit(-1))\nErr(Utf8Err(InvalidSpan(3, 6)))\n",
        "Ok(Utf8Context { focus: Utf8Span { begin: 0, end: 0 }, excerpt: Utf8Span { begin: 0, end: 0 } })\n",
        "Ok(false)\nOk(true)\nErr(InvalidSpan(5, 3))\n",
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn scan_incremental_reuses_only_committed_prefixes() {
    let project = Project::new("scan-prefix-rollback");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_scan as scan

def main() -> Result[None, scan:Utf8ChunkErr]:
    state := scan:utf8_chunk_line_cursor(16, 7)?
    print(scan:utf8_chunk_take_line(state!mut, [240,159], false))
    print(scan:utf8_chunk_take_line(state!mut, [], false))
    print(scan:utf8_chunk_take_line(state!mut, [152,128,65,66,67,13,65], false))
    print(state.input.carry, scan:utf8_chunk_line_position(state))
    print(scan:utf8_chunk_take_line(state!mut, [152,128,226,130], false))
    print(state.input.carry, scan:utf8_chunk_line_position(state))
    print(scan:utf8_chunk_take_line(state!mut, [172,13,255], false))
    print(state.input.carry, scan:utf8_chunk_line_position(state))
    print(scan:utf8_chunk_take_line(state!mut, [172,13], false))
    print(scan:utf8_chunk_take_line(state!mut, [10], true))
    print(state.input.carry, scan:utf8_chunk_line_position(state))
    return None
"#,
    );
    let expected = concat!(
        "Ok(Utf8ChunkLineResult { consumed: 2, outcome: NeedInput })\n",
        "Ok(Utf8ChunkLineResult { consumed: 0, outcome: NeedInput })\n",
        "Err(LineLimit(Position { byte_offset: 7, line: 1, column: 5 }, 7))\n",
        "[240, 159] Position { byte_offset: 0, line: 1, column: 1 }\n",
        "Ok(Utf8ChunkLineResult { consumed: 4, outcome: NeedInput })\n",
        "[226, 130] Position { byte_offset: 4, line: 1, column: 2 }\n",
        "Err(InvalidUtf8(Position { byte_offset: 8, line: 1, column: 4 }))\n",
        "[226, 130] Position { byte_offset: 4, line: 1, column: 2 }\n",
        "Ok(Utf8ChunkLineResult { consumed: 2, outcome: NeedInput })\n",
        "Ok(Utf8ChunkLineResult { consumed: 1, outcome: Line(Utf8Span { begin: 0, end: 7 }, CrLf) })\n",
        "[] Position { byte_offset: 9, line: 2, column: 1 }\n",
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn utf8_long_line_and_many_speculative_tokens() {
    let line = "😀a".repeat(4096);
    let words = "a ".repeat(8192);
    let project = Project::new("scan-long");
    let source = format!(
        r#"import "phos_libs":text_scan as scan

def main() -> Result[None, scan:Utf8TokenErr]:
    line := "{line}\r\n"
    state := scan:utf8_cursor()
    print(scan:utf8_take_line(line, state!mut, {}))
    print(scan:utf8_position(state))
    print(scan:utf8_take_line(line, state!mut, {}))
    print(scan:utf8_position(state))
    words := "{words}"
    cursor := scan:utf8_cursor()
    count := 0
    while not (scan:utf8_eof(words, cursor)?):
        trial := cursor!copy
        word := scan:utf8_take_while(words, trial!mut, scan:utf8_ascii_alpha, 1)?
        if not (scan:utf8_span_equals(words, word, "a")?) or word.begin != cursor.byte_offset:
            break
        if scan:utf8_skip_whitespace(words, trial!mut, 1)? != 1:
            break
        cursor = trial!take
        count += 1
    print(count, scan:utf8_position(cursor))
    return None
"#,
        line.len() - 1,
        line.len()
    );
    project.write("main.phos", &source);
    let expected = format!(
        "Err(LimitExceeded({}, {}))\n{}\nOk(Line(Utf8Span {{ begin: 0, end: {} }}, CrLf))\n{}\n{} {}\n",
        position(&line, line.len() - 1),
        line.len() - 1,
        position("", 0),
        line.len(),
        position(&format!("{line}\r\n"), line.len() + 2),
        words.split_ascii_whitespace().count(),
        position(&words, words.len())
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn utf8_context_keeps_exact_focus_and_whole_scalars() {
    let source = "aé中😀\r\n";
    let project = Project::new("scan-context-bounds");
    project.write("main.phos", r#"import "phos_libs":text_scan as scan

def main() -> Result[None, scan:Utf8TokenErr]:
    source := "aé中😀\r\n"
    edges List[Int] := [0,1,3,6,10,11,12]
    for left in edges:
        for right in edges:
            if right >= left:
                for budget in 0..14:
                    value := scan:utf8_context(source, scan:Utf8Span(left,right), budget)?
                    print(value.focus.begin, value.focus.end, value.excerpt.begin, value.excerpt.end)
    return None
"#);
    let edges: Vec<_> = (0..=source.len())
        .filter(|&i| source.is_char_boundary(i))
        .collect();
    let mut expected = String::new();
    for &left in &edges {
        for &right in edges.iter().filter(|&&i| i >= left) {
            for budget in 0usize..14 {
                let spare = budget.saturating_sub(right - left);
                let from = left
                    .saturating_sub(spare / 2)
                    .min(source.len().saturating_sub(budget));
                let begin = edges.iter().find(|&&i| i >= from).unwrap();
                let end = edges.iter().rev().find(|&&i| i <= from + budget).unwrap();
                writeln!(expected, "{left} {right} {begin} {end}").unwrap();
            }
        }
    }
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn utf8_reset_rechecks_the_supplied_source_and_public_coordinates() {
    let project = Project::new("scan-reset-source");
    let mut source = String::from(
        r#"import "phos_libs":text_scan as scan

def check(source Str, offset Int, line Int, column Int):
    state := scan:Utf8Cursor(offset, line, column)
    mark := scan:utf8_mark(state)
    print(scan:utf8_reset(source, state!mut, mark))
    print(scan:utf8_position(state))

def main():
    source := "a\näb"
    state := scan:utf8_cursor()
    print(scan:utf8_advance(source, state!mut, 4))
    mark := scan:utf8_mark(state)
    source = "a\nxyz"
    print(scan:utf8_reset(source, state!mut, mark))
    source = "xxäb"
    print(scan:utf8_reset(source, state!mut, mark))
    source = "b\nöc"
    state.line = 99
    state.column = 99
    print(scan:utf8_reset(source, state!mut, mark))
    print(scan:utf8_position(state))
    mark.line = 99
    mark.column = 99
    print(scan:utf8_reset(source, state!mut, mark))
    print(scan:utf8_position(state))
    check("äxy", 1, 1, 2)
    check("x", 1, 0, 0)
    check("x", 1, 9223372036854775807, 9223372036854775807)
"#,
    );
    let mut expected = String::from("Ok(true)\n");
    let end = position("a\näb", 5);
    writeln!(
        expected,
        "Err(InvalidMark({end}))\nErr(InvalidMark({end}))\nOk(true)\n{end}"
    )
    .unwrap();
    writeln!(
        expected,
        "Err(InvalidMark(Position {{ byte_offset: 5, line: 99, column: 99 }}))\n{end}"
    )
    .unwrap();
    for (offset, line, column) in [(1, 1, 2), (1, 0, 0), (1, i64::MAX, i64::MAX)] {
        let pos = format!("Position {{ byte_offset: {offset}, line: {line}, column: {column} }}");
        writeln!(expected, "Err(InvalidMark({pos}))\n{pos}").unwrap();
    }
    // Include a block made entirely of LF and both types of partial tail.
    for prefix in [
        "\n".repeat(256),
        "a\r\né😀".repeat(32),
        "a".repeat(31) + "中\r\nä",
    ] {
        let literal = prefix.replace('\r', "\\r").replace('\n', "\\n");
        for offset in [
            0,
            1,
            30,
            31,
            32,
            33,
            63,
            64,
            65,
            127,
            128,
            255,
            256,
            prefix.len(),
        ] {
            let Some(text) = prefix.get(..offset) else {
                continue;
            };
            let line = text.split('\n').count();
            let column = text.chars().rev().take_while(|&ch| ch != '\n').count() + 1;
            for (row, col) in [(line, column), (line + 1, column), (line, column + 1)] {
                writeln!(source, "    check(\"{literal}\", {offset}, {row}, {col})").unwrap();
                let pos =
                    format!("Position {{ byte_offset: {offset}, line: {row}, column: {col} }}");
                if (row, col) == (line, column) {
                    writeln!(expected, "Ok(true)\n{pos}").unwrap();
                } else {
                    writeln!(expected, "Err(InvalidMark({pos}))\n{pos}").unwrap();
                }
            }
        }
    }
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn utf8_chunk_line_validates_before_committing_ascii_or_partial_input() {
    let project = Project::new("scan-line-commit");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_scan as scan

def main() -> Result[None, scan:Utf8ChunkErr]:
    lines := scan:utf8_chunk_line_cursor(4, 2)?
    print(scan:utf8_chunk_take_line(lines!mut, [195], false))
    print(scan:utf8_chunk_take_line(lines!mut, [10], false))
    print(scan:utf8_chunk_take_line(lines!mut, [], true))
    print(lines.input.carry, scan:utf8_chunk_line_position(lines))
    print(scan:utf8_chunk_take_line(lines!mut, [169,13], false))
    print(scan:utf8_chunk_take_line(lines!mut, [], false))
    print(scan:utf8_chunk_take_line(lines!mut, [], true))
    print(scan:utf8_chunk_take_line(lines!mut, [10], true))
    print(scan:utf8_chunk_take_line(lines!mut, [], true))
    print(scan:utf8_chunk_take_line(lines!mut, [], false))
    print(scan:utf8_chunk_take_line(lines!mut, [10], false))
    short := scan:utf8_chunk_line_cursor(2, 1)?
    print(scan:utf8_chunk_take_line(short!mut, [97,13,10], true))
    print(scan:utf8_chunk_line_position(short))
    print(scan:utf8_chunk_take_line(short!mut, [97,10], true))
    huge := scan:utf8_chunk_line_cursor(10, 10)?
    huge.input.column = 9223372036854775807
    print(scan:utf8_chunk_take_line(huge!mut, [65], false))
    print(scan:utf8_chunk_line_position(huge))
    huge.input.column = 1
    huge.input.line = 9223372036854775807
    print(scan:utf8_chunk_take_line(huge!mut, [65,13,10], true))
    print(scan:utf8_chunk_line_position(huge))
    return None
"#,
    );
    let expected = concat!(
        "Ok(Utf8ChunkLineResult { consumed: 1, outcome: NeedInput })\n",
        "Err(InvalidUtf8(Position { byte_offset: 0, line: 1, column: 1 }))\n",
        "Err(TruncatedUtf8(Position { byte_offset: 0, line: 1, column: 1 }, 1))\n",
        "[195] Position { byte_offset: 0, line: 1, column: 1 }\n",
        "Ok(Utf8ChunkLineResult { consumed: 2, outcome: NeedInput })\n",
        "Ok(Utf8ChunkLineResult { consumed: 0, outcome: NeedInput })\n",
        "Err(LineLimit(Position { byte_offset: 2, line: 1, column: 2 }, 2))\n",
        "Ok(Utf8ChunkLineResult { consumed: 1, outcome: Line(Utf8Span { begin: 0, end: 2 }, CrLf) })\n",
        "Ok(Utf8ChunkLineResult { consumed: 0, outcome: EndOfInput })\n",
        "Ok(Utf8ChunkLineResult { consumed: 0, outcome: EndOfInput })\n",
        "Err(AfterEnd(Position { byte_offset: 4, line: 2, column: 1 }))\n",
        "Err(InputLimit(Position { byte_offset: 2, line: 1, column: 3 }, 2, 2))\n",
        "Position { byte_offset: 0, line: 1, column: 1 }\n",
        "Ok(Utf8ChunkLineResult { consumed: 2, outcome: Line(Utf8Span { begin: 0, end: 1 }, Lf) })\n",
        "Err(PositionOverflow(Position { byte_offset: 0, line: 1, column: 9223372036854775807 }))\n",
        "Position { byte_offset: 0, line: 1, column: 9223372036854775807 }\n",
        "Err(PositionOverflow(Position { byte_offset: 2, line: 9223372036854775807, column: 3 }))\n",
        "Position { byte_offset: 0, line: 9223372036854775807, column: 1 }\n",
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}
