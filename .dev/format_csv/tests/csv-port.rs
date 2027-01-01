use super::cli_project::Project;
use std::fmt::Write;

// Independent serializer: quote every field or only fields that need it.
// A single blank field is quoted even in the minimal form.
fn encode(fields: &[&str], quote_all: bool) -> String {
    fields
        .iter()
        .map(|field| {
            if quote_all
                || fields.len() == 1 && field.is_empty()
                || field.contains([',', '"', '\n', '\r'])
            {
                format!("\"{}\"", field.replace('"', "\"\""))
            } else {
                field.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn phos_literal(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\r', "\\r")
            .replace('\n', "\\n")
    )
}

#[test]
fn csv_roundtrip_and_strict_errors_in_both_profiles() {
    let mut source = String::from("import \"phos_libs\":format_csv as csv\n\ndef main():\n");
    let mut expected = String::new();
    let fields = [
        "",
        "alpha",
        " ",
        "x,y",
        "\"",
        "a\"b",
        "a\r\nb",
        "\n",
        "\r",
        "ä🙂中",
        "e\u{301}",
    ];
    for first in fields {
        for second in fields {
            let record = [first, second];
            for (quote_all, terminator) in [(true, "\r\n"), (false, ""), (false, "\n")] {
                let encoded = format!("{}{terminator}", encode(&record, quote_all));
                writeln!(
                    source,
                    "    print(csv:parse_record({}))",
                    phos_literal(&encoded)
                )
                .unwrap();
                writeln!(expected, "Ok({record:?})").unwrap();
            }
        }
    }
    let fixed = [
        ("", "Ok([\"\"])"),
        ("\n", "Ok([\"\"])"),
        ("\r\n", "Ok([\"\"])"),
        (",,", "Ok([\"\", \"\", \"\"])"),
        ("a,", "Ok([\"a\", \"\"])"),
        ("\"\"", "Ok([\"\"])"),
        ("\"\"\"\"", "Ok([\"\\\"\"])"),
        ("\"", "Err(UnclosedQuote(0))"),
        ("\"\"\"", "Err(UnclosedQuote(0))"),
        ("x,\"y\r\nz", "Err(UnclosedQuote(2))"),
        ("ä🙂\"", "Err(UnexpectedQuote(2))"),
        ("x, y\"a", "Err(UnexpectedQuote(4))"),
        ("\"a\" ", "Err(AfterQuote(3))"),
        ("\"a\"b", "Err(AfterQuote(3))"),
        ("x\r", "Err(BareCarriageReturn(1))"),
        ("x\ry", "Err(BareCarriageReturn(1))"),
        ("x\ny", "Err(TrailingData(2))"),
        ("x\r\ny", "Err(TrailingData(3))"),
        ("x\r\n\r\n", "Err(TrailingData(3))"),
        ("\"x\"\n,", "Err(TrailingData(4))"),
        ("ä🙂,x\r", "Err(BareCarriageReturn(4))"),
        ("ä🙂\r\n中", "Err(TrailingData(4))"),
        ("\"ä🙂\"\"\"ß", "Err(AfterQuote(6))"),
        (
            "\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}\"",
            "Err(UnexpectedQuote(7))",
        ),
    ];
    for (record, result) in fixed {
        writeln!(
            source,
            "    print(csv:parse_record({}))",
            phos_literal(record)
        )
        .unwrap();
        writeln!(expected, "{result}").unwrap();
    }
    let boundaries = [
        "\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}",
        "",
        "\"",
    ];
    let encoded = encode(&boundaries, true);
    writeln!(
        source,
        "    print(csv:parse_record({}))",
        phos_literal(&encoded)
    )
    .unwrap();
    writeln!(expected, "Ok({boundaries:?})").unwrap();
    let large = "ä,\"\r\n🙂".repeat(256);
    let record = [large.as_str(), "", "ending"];
    let encoded = encode(&record, false);
    writeln!(
        source,
        "    print(csv:parse_record({}))",
        phos_literal(&encoded)
    )
    .unwrap();
    writeln!(expected, "Ok({record:?})").unwrap();

    let project = Project::new("csv-parse-record");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        let actual = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            actual.lines().count(),
            expected.lines().count(),
            "{profile}"
        );
        for (index, (got, want)) in actual.lines().zip(expected.lines()).enumerate() {
            assert_eq!(got, want, "{profile}, case {index}");
        }
    }
}

#[test]
fn csv_multi_record_matches_independent_serialization() {
    let mut source = String::from(
        "import \"phos_libs\":format_csv as csv\n\ndef main():\n    dialect := csv:csv_dialect()\n    limits := csv:CsvLimits(100000,100000,10,1000000,1000)\n",
    );
    let mut expected = String::new();
    let cases: Vec<Vec<Vec<&str>>> = vec![
        vec![],
        vec![vec![""]],
        vec![vec!["", "", ""]],
        vec![vec!["alpha", ""], vec!["", "beta"], vec!["", ""]],
        vec![
            vec!["a,b", "a\"b"],
            vec!["x\r\ny", "z\n"],
            vec!["\r", "ä🙂中"],
        ],
        vec![
            vec!["e\u{301}", " "],
            vec!["=A1", "@foo"],
            vec!["\t", "-12"],
        ],
    ];
    for rows in cases {
        for (quote_all, separator, final_terminator) in [
            (true, "\r\n", true),
            (false, "\n", true),
            (false, "\r\n", false),
        ] {
            let mut input = rows
                .iter()
                .map(|record| encode(record, quote_all))
                .collect::<Vec<_>>()
                .join(separator);
            if final_terminator && !rows.is_empty() {
                input.push_str(separator);
            }
            writeln!(
                source,
                "    print(csv:read_all({}, dialect, limits, -1))",
                phos_literal(&input)
            )
            .unwrap();
            writeln!(expected, "Ok({rows:?})").unwrap();
        }
    }
    source.push_str(
        r#"    print(csv:read_all("\n\r\n,\na,b\r\n", dialect, limits, -1))
    print(csv:read_all("a;b\n'x;y';'it''s'\r\n", csv:CsvDialect(59,39), limits, 2))
    print(csv:read_all("ä§🙂\n«a§b«§«c««d«", csv:CsvDialect(167,171), limits, 2))
    print(csv:read_all("=A1,+B2,-1,@x", dialect, limits, 4))
    print(csv:parse_record("x\ny"))
"#,
    );
    expected.push_str(concat!(
        "Ok([[\"\"], [\"\"], [\"\", \"\"], [\"a\", \"b\"]])\n",
        "Ok([[\"a\", \"b\"], [\"x;y\", \"it's\"]])\n",
        "Ok([[\"ä\", \"🙂\"], [\"a§b\", \"c«d\"]])\n",
        "Ok([[\"=A1\", \"+B2\", \"-1\", \"@x\"]])\n",
        "Err(TrailingData(2))\n",
    ));
    let project = Project::new("csv-multi-record");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn csv_multi_record_limits_and_positions_are_atomic() {
    let project = Project::new("csv-multi-limits");
    project.write(
        "main.phos",
        r#"import "phos_libs":format_csv as csv

def main():
    source := "a,b\r\n\"c\r\nd\",é\n\n"
    limits := csv:CsvLimits(8,20,2,100,10)
    dialect := csv:csv_dialect()
    state := csv:csv_reader()
    print(csv:next_record(source, state!mut, dialect, limits, 2))
    print(csv:next_record(source, state!mut, dialect, limits, 2))
    print(csv:next_record(source, state!mut, dialect, limits, 2))
    print(csv:csv_read_position(state, 0))
    print(csv:next_record(source, state!mut, dialect, limits, -1))
    print(csv:next_record(source, state!mut, dialect, limits, -1))
    print(csv:csv_read_position(state, 0))
    probe := csv:csv_reader()
    print(csv:next_record("ä🙂,x", probe!mut, dialect, csv:CsvLimits(5,20,2,100,10), -1))
    print(csv:csv_read_position(probe, 0))
    print(csv:next_record("ä🙂,x", probe!mut, dialect, csv:CsvLimits(6,7,2,100,10), -1))
    print(csv:csv_read_position(probe, 0))
    print(csv:next_record("ä🙂,x", probe!mut, dialect, csv:CsvLimits(6,8,2,100,10), -1))
    print(csv:csv_read_position(probe, 0))
    print(csv:read_all("a,b", dialect, csv:CsvLimits(10,10,1,100,10), -1))
    print(csv:read_all("a\r\n", dialect, csv:CsvLimits(1,2,1,100,10), -1))
    print(csv:read_all("a\r\n", dialect, csv:CsvLimits(1,3,1,3,1), -1))
    print(csv:read_all("a\n", dialect, csv:CsvLimits(1,2,1,1,1), -1))
    print(csv:read_all("a\nb", dialect, csv:CsvLimits(1,2,1,3,1), -1))
    print(csv:read_all("", dialect, csv:CsvLimits(0,0,0,0,0), -1))
    print(csv:read_all("\n", dialect, csv:CsvLimits(0,1,1,1,1), -1))
    print(csv:read_all("a", csv:CsvDialect(44,44), limits, -1))
    print(csv:read_all("a", csv:CsvDialect(10,34), limits, -1))
    print(csv:read_all("a", csv:CsvDialect(55296,34), limits, -1))
    print(csv:read_all("a", dialect, csv:CsvLimits(-1,1,1,1,1), -1))
    print(csv:read_all("a", dialect, limits, 0))
    print(csv:read_all("x\nä🙂\"", dialect, limits, -1))
    print(csv:read_all("x\n\"y\r\nz", dialect, limits, -1))
    print(csv:read_all("x\n\"y\"z", dialect, limits, -1))
    print(csv:read_all("x\n\"y\"\r", dialect, limits, -1))
    print(csv:read_all("\"\"\"\"", dialect, csv:CsvLimits(0,4,1,4,1), -1))
    print(csv:read_all("\"\"\"\"", dialect, csv:CsvLimits(1,4,1,4,1), -1))
    malformed := csv:CsvReader(1,1,1,2,0)
    print(csv:next_record("ä", malformed!mut, dialect, limits, -1))
    print(csv:csv_read_position(malformed, 0))
    over := csv:CsvReader(0,0,1,9223372036854775807,0)
    print(csv:next_record("a", over!mut, dialect, limits, -1))
    print(csv:csv_read_position(over, 0))
"#,
    );
    let p = |b, s, l, c, r, f| {
        format!(
            "CsvPosition {{ byte_offset: {b}, scalar_offset: {s}, line: {l}, column: {c}, record: {r}, field: {f} }}"
        )
    };
    let mut expected = String::new();
    let lines = vec![
        "Ok(Record([\"a\", \"b\"]))".into(),
        "Ok(Record([\"c\\r\\nd\", \"é\"]))".into(),
        format!("Err(WrongColumnCount(2, 1, {}))", p(16, 15, 5, 1, 2, 0)),
        p(15, 14, 4, 1, 2, 0),
        "Ok(Record([\"\"]))".into(),
        "Ok(EndOfInput)".into(),
        p(16, 15, 5, 1, 3, 0),
        format!("Err(LimitExceeded(FieldBytes, {}, 5))", p(2, 1, 1, 2, 0, 0)),
        p(0, 0, 1, 1, 0, 0),
        format!(
            "Err(LimitExceeded(RecordBytes, {}, 7))",
            p(7, 3, 1, 4, 0, 1)
        ),
        p(0, 0, 1, 1, 0, 0),
        "Ok(Record([\"ä🙂\", \"x\"]))".into(),
        p(8, 4, 1, 5, 1, 0),
        format!("Err(LimitExceeded(Columns, {}, 1))", p(1, 1, 1, 2, 0, 0)),
        format!(
            "Err(LimitExceeded(RecordBytes, {}, 2))",
            p(2, 2, 1, 3, 0, 0)
        ),
        "Ok([[\"a\"]])".into(),
        format!("Err(LimitExceeded(TotalBytes, {}, 1))", p(0, 0, 1, 1, 0, 0)),
        format!("Err(LimitExceeded(Records, {}, 1))", p(2, 2, 2, 1, 1, 0)),
        "Ok([])".into(),
        "Ok([[\"\"]])".into(),
        "Err(InvalidDialect)".into(),
        "Err(InvalidDialect)".into(),
        "Err(InvalidDialect)".into(),
        "Err(InvalidLimits)".into(),
        "Err(InvalidLimits)".into(),
        format!("Err(Syntax(UnexpectedQuote(4), {}))", p(8, 4, 2, 3, 1, 0)),
        format!("Err(Syntax(UnclosedQuote(2), {}))", p(2, 2, 2, 1, 1, 0)),
        format!("Err(Syntax(AfterQuote(5), {}))", p(5, 5, 2, 4, 1, 0)),
        format!(
            "Err(Syntax(BareCarriageReturn(5), {}))",
            p(5, 5, 2, 4, 1, 0)
        ),
        format!("Err(LimitExceeded(FieldBytes, {}, 0))", p(1, 1, 1, 2, 0, 0)),
        "Ok([[\"\\\"\"]])".into(),
        format!("Err(InvalidPosition({}))", p(1, 1, 1, 2, 0, 0)),
        p(1, 1, 1, 2, 0, 0),
        format!("Err(PositionOverflow({}))", p(0, 0, 1, i64::MAX, 0, 0)),
        p(0, 0, 1, i64::MAX, 0, 0),
    ];
    for line in lines {
        writeln!(expected, "{line}").unwrap();
    }
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn csv_header_mapping_atomic_and_exact_names() {
    let project = Project::new("csv-header");
    project.write(
        "main.phos",
        r#"import "phos_libs":format_csv as csv

def main():
    source := "Name,name,é\r\nA,B,C\nshort\n"
    dialect := csv:csv_dialect()
    limits := csv:CsvLimits(16, 40, 4, 100, 8)
    state := csv:csv_reader()
    header := csv:read_header(source, state!mut, dialect, limits)
    match header!take:
        Ok(names):
            print(csv:header_index(names, "Name"))
            print(csv:header_index(names, "name"))
            print(csv:header_index(names, "é"))
            print(csv:header_index(names, "missing"))
            print(csv:next_header_record(source, state!mut, dialect, limits, names))
            print(csv:next_header_record(source, state!mut, dialect, limits, names))
        Err(error):
            print(error)
    duplicate := csv:csv_reader()
    print(csv:read_header("x,y,x\n", duplicate!mut, dialect, limits))
    print(csv:csv_read_position(duplicate, 0))
    empty := csv:csv_reader()
    print(csv:read_header("x,\n", empty!mut, dialect, limits))
    print(csv:csv_read_position(empty, 0))
    print(csv:read_header("", empty!mut, dialect, limits))
"#,
    );
    let expected = concat!(
        "Some(0)\nSome(1)\nSome(2)\nNone\nOk(Record([\"A\", \"B\", \"C\"]))\n",
        "Err(WrongColumnCount(3, 1, CsvPosition { byte_offset: 26, scalar_offset: 25, line: 4, column: 1, record: 2, field: 0 }))\n",
        "Err(DuplicateName(0, 2))\nCsvPosition { byte_offset: 0, scalar_offset: 0, line: 1, column: 1, record: 0, field: 0 }\n",
        "Err(EmptyName(1))\nCsvPosition { byte_offset: 0, scalar_offset: 0, line: 1, column: 1, record: 0, field: 0 }\nErr(MissingHeader)\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn csv_writer_explicit_modes_limits_roundtrip_and_no_silent_changes() {
    let project = Project::new("csv-writer");
    project.write("main.phos", r#"import "phos_libs":format_csv as csv

def main():
    dialect := csv:csv_dialect()
    options := csv:CsvWriteOptions(dialect!copy, csv:CsvLimits(40,100,8,300,8), csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.Lf, csv:CsvSpreadsheetMode.Preserve, -1)
    rows List[List[Str]] := [["a,b","x\"y","é","a\r\nb","=A1"],[""],["",""]]
    result := csv:write_all(rows, options)
    print(result)
    text := result || ""
    print(csv:read_all(text, dialect, options.limits, -1))
    print(csv:write_all([], options))
    print(csv:write_record([], options))
    print(csv:write_record([""], options))
    all := csv:CsvWriteOptions(dialect!copy, csv:CsvLimits(40,100,8,300,8), csv:CsvQuoteMode.All, csv:CsvLineEnding.CrLf, csv:CsvSpreadsheetMode.Preserve, -1)
    print(csv:write_record(["a","", "x\"y"], all))
    custom := csv:CsvWriteOptions(csv:CsvDialect(128578,171), csv:CsvLimits(40,100,8,300,8), csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.Lf, csv:CsvSpreadsheetMode.Preserve, -1)
    print(csv:write_record(["a🙂b","x«y"], custom))
    safe := csv:CsvWriteOptions(dialect!copy, csv:CsvLimits(40,100,8,300,8), csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.Lf, csv:CsvSpreadsheetMode.RejectFormulaLike, -1)
    print(csv:write_all([["safe"],["  =A1"]], safe))
    print(csv:write_record(["-1"], safe))
    exact := csv:CsvWriteOptions(dialect!copy, csv:CsvLimits(2,3,1,6,2), csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.Lf, csv:CsvSpreadsheetMode.Preserve, 1)
    print(csv:write_all([["é"],["é"]], exact))
    print(csv:write_record(["éx"], exact))
    print(csv:write_record(["a","b"], exact))
    print(csv:write_all([["x"],["y"],["z"]], exact))
    tiny := csv:CsvWriteOptions(dialect!copy, csv:CsvLimits(2,2,1,6,2), csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.Lf, csv:CsvSpreadsheetMode.Preserve, 1)
    print(csv:write_record(["é"], tiny))
    total := csv:CsvWriteOptions(dialect!copy, csv:CsvLimits(2,3,1,5,2), csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.Lf, csv:CsvSpreadsheetMode.Preserve, 1)
    print(csv:write_all([["é"],["é"]], total))
"#);
    let expected = concat!(
        r#"Ok("\"a,b\",\"x\"\"y\",é,\"a\r\nb\",=A1\n\"\"\n,\n")"#,
        "\n",
        r#"Ok([["a,b", "x\"y", "é", "a\r\nb", "=A1"], [""], ["", ""]])"#,
        "\n",
        "Ok(\"\")\nErr(EmptyRecord(0))\n",
        r#"Ok("\"\"\n")"#,
        "\n",
        r#"Ok("\"a\",\"\",\"x\"\"y\"\r\n")"#,
        "\n",
        r#"Ok("«a🙂b«🙂«x««y«\n")"#,
        "\n",
        "Err(SpreadsheetField(1, 0))\nErr(SpreadsheetField(0, 0))\n",
        r#"Ok("é\né\n")"#,
        "\n",
        "Err(LimitExceeded(FieldBytes, 0, 0, 2))\nErr(LimitExceeded(Columns, 0, 1, 1))\nErr(LimitExceeded(Records, 2, 0, 2))\nErr(LimitExceeded(RecordBytes, 0, 0, 2))\nErr(LimitExceeded(TotalBytes, 1, 0, 5))\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}
