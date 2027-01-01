use crate::cli_project::Project;

fn verify(name: &str, program: &str, expected: &str) {
    let project = Project::new(name);
    project.write("main.phos", program);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn csv_comments_and_reusable_output_commit_only_complete_records() {
    verify(
        "csv-rows",
        r##"import "phos_libs":format_csv as csv

def main():
    source := "#\"bad\r\n\"x\n#y\",2\n #z\n#trailer"
    options := csv:CsvReadOptions(csv:csv_dialect(), csv:CsvLimits(12,16,2,64,2), -1, 35)
    cursor := csv:csv_reader()
    buffer := csv:csv_buffer()
    for _index in 0..3:
        print(csv:next_into(source, cursor!mut, options, buffer!mut))
        print(buffer.row.fields)
    print(cursor)
    other := csv:csv_reader()
    print(csv:next_into("#a\nx,\"y", other!mut, options, buffer!mut))
    print(buffer.row.fields)
    print(other)
    options.comment = 44
    print(csv:next_into("", other!mut, options, buffer!mut))
"##,
        concat!(
            "Ok(true)\n[\"x\\n#y\", \"2\"]\nOk(true)\n[\" #z\"]\nOk(false)\n[\" #z\"]\n",
            "CsvReader { byte_offset: 28, scalar_offset: 28, line: 5, column: 9, records: 2 }\n",
            "Err(Syntax(UnclosedQuote(5), CsvPosition { byte_offset: 5, scalar_offset: 5, line: 2, column: 3, record: 0, field: 1 }))\n[\" #z\"]\n",
            "CsvReader { byte_offset: 0, scalar_offset: 0, line: 1, column: 1, records: 0 }\nErr(InvalidDialect)\n"
        ),
    );
}

const SOURCE: &str = r#"import "phos_libs":format_csv as csv
from "phos_libs":io_stream import IoErr, ReadOutcome

type Source all:
    data List[U8]
    offset Int
    chunk Int
    fail Bool

def Source.read(self!mut, buf Slice[U8]!mut) -> Result[ReadOutcome, IoErr]:
    if self.offset == len(self.data):
        if self.fail:
            return Err(IoErr.PermissionDenied)
        return ReadOutcome.Eof
    if self.chunk < 0:
        return ReadOutcome.Data(self.chunk)
    if self.chunk == 5000:
        return ReadOutcome.Data(len(buf) + 1)
    data Slice[U8] := self.data[0..len(self.data)]
    count := 0
    while self.offset < len(self.data) and count < self.chunk and count < len(buf):
        index := self.offset
        if index in 0..len(data):
            if count in 0..len(buf):
                buf[count] = data[index]
        count += 1
        self.offset += 1
    return ReadOutcome.Data(count)
"#;

#[test]
fn csv_stream_every_byte_cut_and_repeated_eof() {
    use std::fmt::Write;
    let mut program = format!("{SOURCE}\ndef main():\n");
    let mut expected = String::new();
    for (wire, delimiter, quote, comment, fields) in [
        (
            "#\"hi\r\n\"ä🙂\"\"x\r\ny\",b\r\nz,",
            44,
            34,
            35,
            ["ä🙂\"x\r\ny", "b"],
        ),
        ("※skip\n«a««🙂«界b\r\nz界", 30028, 171, 8251, ["a«🙂", "b"]),
    ] {
        writeln!(program, r#"    for chunk in 1..{}:
        source := Source({:?}, 0, chunk, false)
        state := csv:csv_input()
        buffer := csv:csv_buffer()
        opts := csv:CsvReadOptions(csv:CsvDialect({delimiter},{quote}), csv:CsvLimits(32,40,2,{},2), 2, {comment})
        for step in 0..4:
            print(csv:read_stream(source!mut, state!mut, opts, buffer!mut))
            if step < 2:
                print(buffer.row.fields)
"#,wire.len()+1,wire.as_bytes(),wire.len()).unwrap();
        for _ in 0..wire.len() {
            writeln!(
                expected,
                "Ok(true)\n{fields:?}\nOk(true)\n[\"z\", \"\"]\nOk(false)\nOk(false)"
            )
            .unwrap();
        }
    }
    verify("csv-cuts", &program, &expected);
}

#[test]
fn csv_stream_runs_preserve_positions_and_error_precedence() {
    use std::fmt::Write;
    let mut program = format!("{SOURCE}\ndef main():\n");
    let mut expected = String::new();
    // The source fails if the parser attempts a refill after a complete row or
    // a conclusive error. Include single-byte reads and every larger chunk.
    let wire = "\"ab🙂\"\"é\nZ\",tail\r\n";
    writeln!(
        program,
        r#"    for chunk in 1..{}:
        src := Source({:?},0,chunk,true)
        input := csv:csv_input()
        buf := csv:csv_buffer()
        opts := csv:CsvReadOptions(csv:csv_dialect(),csv:CsvLimits(11,21,2,21,1),2,0)
        print(csv:read_stream(src!mut,input!mut,opts,buf!mut))
        print(buf.row.fields)
        print(buf.row.starts)
        print(input.cursor)"#,
        wire.len() + 1,
        wire.as_bytes(),
    )
    .unwrap();
    for _ in 0..wire.len() {
        expected.push_str(concat!(
            "Ok(true)\n[\"ab🙂\\\"é\\nZ\", \"tail\"]\n",
            "[CsvPosition { byte_offset: 0, scalar_offset: 0, line: 1, column: 1, record: 0, field: 0 }, ",
            "CsvPosition { byte_offset: 15, scalar_offset: 11, line: 2, column: 4, record: 0, field: 1 }]\n",
            "CsvReader { byte_offset: 21, scalar_offset: 17, line: 3, column: 1, records: 1 }\n"
        ));
    }
    let emoji =
        "CsvPosition { byte_offset: 3, scalar_offset: 3, line: 1, column: 4, record: 0, field: 0 }";
    let escape =
        "CsvPosition { byte_offset: 7, scalar_offset: 4, line: 1, column: 5, record: 0, field: 0 }";
    let suffix = "CsvPosition { byte_offset: 14, scalar_offset: 10, line: 2, column: 3, record: 0, field: 0 }";
    for (bytes, field, record, error) in [
        (
            wire.as_bytes().to_vec(),
            5,
            21,
            format!("CsvReadErr(LimitExceeded(FieldBytes, {emoji}, 5))"),
        ),
        (
            wire.as_bytes().to_vec(),
            6,
            21,
            format!("CsvReadErr(LimitExceeded(FieldBytes, {escape}, 6))"),
        ),
        (
            wire.as_bytes().to_vec(),
            6,
            8,
            format!("CsvReadErr(LimitExceeded(RecordBytes, {escape}, 8))"),
        ),
        (
            "\"ab🙂\"\"é\nZ\"x".as_bytes().to_vec(),
            11,
            21,
            format!("CsvReadErr(Syntax(AfterQuote(10), {suffix}))"),
        ),
        (
            ["\"ab🙂\"\"é\nZa".as_bytes(), &[0xe0, 0x80]].concat(),
            12,
            21,
            format!("InvalidUtf8({suffix})"),
        ),
    ] {
        writeln!(
            program,
            r#"    for chunk in 1..{}:
        src := Source({bytes:?},0,chunk,true)
        input := csv:csv_input()
        buf := csv:csv_buffer()
        opts := csv:CsvReadOptions(csv:csv_dialect(),csv:CsvLimits({field},{record},2,21,1),2,0)
        print(csv:read_stream(src!mut,input!mut,opts,buf!mut))
        print(input.cursor.byte_offset)
        print(buf.row.fields)"#,
            bytes.len() + 1
        )
        .unwrap();
        for _ in 0..bytes.len() {
            writeln!(expected, "Err({error})\n0\n[]").unwrap();
        }
    }
    verify("csv-runs", &program, &expected);
}

#[test]
fn csv_stream_errors_preserve_last_row_and_stop() {
    use std::fmt::Write;
    let mut program = format!("{SOURCE}\ndef main():\n");
    let mut expected = String::new();
    let start =
        "CsvPosition { byte_offset: 2, scalar_offset: 2, line: 2, column: 1, record: 1, field: 0 }";
    let next =
        "CsvPosition { byte_offset: 4, scalar_offset: 3, line: 2, column: 2, record: 1, field: 0 }";
    let second =
        "CsvPosition { byte_offset: 5, scalar_offset: 4, line: 2, column: 3, record: 1, field: 1 }";
    for (index,(tail,fail,limits,error)) in [
        (vec![0xc3,0xa9,44,0xf0,0x9f],false,"8,16,2,64,3",format!("IncompleteUtf8({second})")),
        (vec![0xc3,0xa9,44,0xe0,0x80],false,"8,16,2,64,3",format!("InvalidUtf8({second})")),
        (vec![0xc3,0xa9,44,0xc0],false,"8,16,2,64,3",format!("InvalidUtf8({second})")),
        (vec![0xc3,0xa9,44,0xf0],true,"8,16,2,64,3",format!("Io(PermissionDenied, {second})")),
        (vec![13],false,"8,16,2,64,3",format!("CsvReadErr(Syntax(BareCarriageReturn(2), {start}))")),
        (vec![34,10],false,"8,16,2,64,3",format!("CsvReadErr(Syntax(UnclosedQuote(2), {start}))")),
        (vec![0xc3,0xa9],false,"8,16,2,3,3",format!("CsvReadErr(LimitExceeded(TotalBytes, {start}, 3))")),
        (vec![0xc3,0xa9],false,"1,16,2,64,3",format!("CsvReadErr(LimitExceeded(FieldBytes, {start}, 1))")),
        (vec![0xc3,0xa9,10],false,"8,2,2,64,3",format!("CsvReadErr(LimitExceeded(RecordBytes, {next}, 2))")),
        (vec![0xc3,0xa9,44],false,"8,16,1,64,3",format!("CsvReadErr(LimitExceeded(Columns, {next}, 1))")),
        (vec![10],false,"8,16,2,64,1",format!("CsvReadErr(LimitExceeded(Records, {start}, 1))")),
        (vec![35,97,10],false,"8,2,2,64,1","CsvReadErr(LimitExceeded(RecordBytes, CsvPosition { byte_offset: 4, scalar_offset: 4, line: 2, column: 3, record: 1, field: 0 }, 2))".to_owned()),
    ].into_iter().enumerate() {
        let data = [vec![65,10],tail].concat();
        writeln!(program,r#"    for chunk in [1, 4096]:
        src{index} := Source({data:?}, 0, chunk, {fail})
        state := csv:csv_input()
        buf := csv:csv_buffer()
        opts := csv:CsvReadOptions(csv:csv_dialect(), csv:CsvLimits({limits}), -1, 35)
        for _step in 0..3:
            print(csv:read_stream(src{index}!mut, state!mut, opts, buf!mut))
        print(buf.row.fields)"#).unwrap();
        for _ in 0..2 {
            writeln!(expected,"Ok(true)\nErr({error})\nErr(Stopped)\n[\"A\"]").unwrap();
        }
    }
    program.push_str(
        r#"    for count in [-1,0,5000]:
        bad := Source([1],0,count,false)
        input := csv:csv_input()
        buffer := csv:csv_buffer()
        options := csv:CsvReadOptions(csv:csv_dialect(), csv:CsvLimits(8,16,2,64,3), -1, 0)
        print(csv:read_stream(bad!mut, input!mut, options, buffer!mut))
"#,
    );
    for kind in ["InvalidCount", "NoProgress", "InvalidCount"] {
        writeln!(expected,"Err({kind}(CsvPosition {{ byte_offset: 0, scalar_offset: 0, line: 1, column: 1, record: 0, field: 0 }}))").unwrap();
    }
    verify("csv-input-errors", &program, &expected);
}

#[test]
fn csv_stream_writes_split_scalars_and_account_for_partial_failure() {
    let source = r#"import "phos_libs":format_csv as csv
from "phos_libs":io_stream import IoErr

type Sink all:
    data List[U8]
    chunk Int
    fail_at Int

def Sink.write(self!mut, buf Slice[U8]) -> Result[Int, IoErr]:
    if len(self.data) >= self.fail_at:
        return Err(IoErr.PermissionDenied)
    if self.chunk < 0:
        return -1
    if self.chunk == 5000:
        return len(buf) + 1
    count := 0
    while count < self.chunk and count < len(buf) and len(self.data) < self.fail_at:
        if count in 0..len(buf):
            self.data.append(buf[count])
        count += 1
    return count

def main():
    options := csv:CsvWriteOptions(csv:csv_dialect(), csv:CsvLimits(16,24,2,18,2), csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.CrLf, csv:CsvSpreadsheetMode.Preserve, 2)
    for chunk in 1..13:
        sink := Sink([],chunk,64)
        output := csv:csv_output()
        print(csv:write_stream(sink!mut, output!mut, ["🙂","a\"b"], options))
        print(csv:write_stream(sink!mut, output!mut, ["short"], options))
        print(csv:write_stream(sink!mut, output!mut, ["","xy"], options))
        print(csv:write_stream(sink!mut, output!mut, ["",""], options))
        print(sink.data)
    for chunk in [-1,0,5000,2]:
        sink := Sink([],chunk,3)
        output := csv:csv_output()
        print(csv:write_stream(sink!mut, output!mut, ["🙂","a\"b"], options))
        print(csv:write_stream(sink!mut, output!mut, ["",""], options))
        print(sink.data)
    sink := Sink([],1,64)
    state := csv:csv_output()
    options.limits.total_bytes = 5
    print(csv:write_stream(sink!mut, state!mut, ["",""], options))
    print(csv:write_stream(sink!mut, state!mut, ["",""], options))
    print(sink.data)
    text := "old"
    print(csv:write_into(text!mut, ["A","B"], options))
    print(csv:write_into(text!mut, ["bad"], options))
    print(text)
"#;
    let wire = "🙂,\"a\"\"b\"\r\n,xy\r\n".as_bytes();
    let mut expected = format!("Ok(13)\nErr(CsvWriteErr(WrongColumnCount(2, 1, 1)))\nOk(5)\nErr(CsvWriteErr(LimitExceeded(Records, 2, 0, 2)))\n{wire:?}\n").repeat(12);
    for kind in ["InvalidCount", "NoProgress", "InvalidCount"] {
        expected.push_str(&format!("Err({kind}(0, 0))\nErr(Stopped)\n[]\n"));
    }
    expected.push_str("Err(Io(PermissionDenied, 0, 3))\nErr(Stopped)\n[240, 159, 153]\nOk(3)\nErr(CsvWriteErr(LimitExceeded(TotalBytes, 1, 0, 5)))\n[44, 13, 10]\nOk(5)\nErr(WrongColumnCount(2, 1, 0))\nA,B\r\n\n");
    verify("csv-short-writes", source, &expected);
}

#[test]
fn csv_schema_exact_conversions_and_header_width() {
    verify("csv-schema", r##"import "phos_libs":format_csv as csv

def main():
    opts := csv:CsvReadOptions(csv:CsvDialect(59,34), csv:CsvLimits(40,128,4,512,8), -1, 35)
    schema := [csv:CsvColumn.Text,csv:CsvColumn.Integer,csv:CsvColumn.Boolean,csv:CsvColumn.Number]
    print(csv:read_delimited("#x\r\nname;age;ok;v\nä;\"-9223372036854775808\";true;1.5e2\n#y\n;9223372036854775807;false;0", opts, true, schema))
    print(csv:read_delimited("#x", opts, true, []))
    print(csv:read_delimited("a;b\na", opts, true, []))
    print(csv:read_delimited("a;a\n1;2", opts, true, []))
    print(csv:read_delimited("a\n;#x", opts, false, []))
    print(csv:read_delimited("#x\n\"ä\r\nb\";\"9223372036854775808\";true;0", opts, false, schema))
    print(csv:read_delimited("a;1;True;0", opts, false, schema))
    print(csv:read_delimited("a;1;false;1e999", opts, false, schema))
    for value in ["-9223372036854775809"," 42","1.0","+",""]:
        print(csv:read_delimited(value, opts, false, [csv:CsvColumn.Integer]))
    opts.expected_columns = 1
    print(csv:read_delimited("", opts, false, schema))
"##, &format!("{}{}{}",concat!(
    "Ok(CsvTable { header: CsvHeader { names: [\"name\", \"age\", \"ok\", \"v\"] }, rows: [[Text(\"ä\"), Integer(-9223372036854775808), Boolean(true), Number(150.0)], [Text(\"\"), Integer(9223372036854775807), Boolean(false), Number(0.0)]] })\n",
    "Err(CsvHeaderErr(MissingHeader))\n",
    "Err(CsvReadErr(WrongColumnCount(2, 1, CsvPosition { byte_offset: 5, scalar_offset: 5, line: 2, column: 2, record: 1, field: 0 })))\n",
    "Err(CsvHeaderErr(DuplicateName(0, 1)))\n",
    "Ok(CsvTable { header: CsvHeader { names: [] }, rows: [[Text(\"a\")], [Text(\"\"), Text(\"#x\")]] })\n",
    "Err(Conversion(Integer, CsvPosition { byte_offset: 11, scalar_offset: 10, line: 3, column: 4, record: 0, field: 1 }))\n",
    "Err(Conversion(Boolean, CsvPosition { byte_offset: 4, scalar_offset: 4, line: 1, column: 5, record: 0, field: 2 }))\n",
    "Err(Conversion(Number, CsvPosition { byte_offset: 10, scalar_offset: 10, line: 1, column: 11, record: 0, field: 3 }))\n"),
    "Err(Conversion(Integer, CsvPosition { byte_offset: 0, scalar_offset: 0, line: 1, column: 1, record: 0, field: 0 }))\n".repeat(4),
    "Ok(CsvTable { header: CsvHeader { names: [] }, rows: [] })\nErr(SchemaWidth(1, 4))\n"));
}

#[test]
fn csv_stream_handbook_example() {
    let section = include_str!("examples-csv.md")
        .split_once("## Wiederverwendung")
        .unwrap()
        .1;
    let (source, output) = section
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap();
    let expected = output
        .split_once("```text\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    verify("csv-stream-doc", source, expected);
}

#[test]
fn csv_stream_buffer_edge_and_atomic_retry() {
    let program = format!(
        r#"{SOURCE}
def main():
    data List[U8] := []
    for _index in 0..4095:
        data.append(97)
    suffix List[U8] := [240,159,153,130,13,10,98,10]
    for byte in suffix:
        data.append(byte)
    src := Source(data!take,0,4096,false)
    input := csv:csv_input()
    buf := csv:csv_buffer()
    opts := csv:CsvReadOptions(csv:csv_dialect(),csv:CsvLimits(4099,4101,1,4103,3),1,0)
    print(csv:read_stream(src!mut,input!mut,opts,buf!mut))
    print(input.cursor)
    print(csv:read_stream(src!mut,input!mut,opts,buf!mut))
    print(buf.row.fields)
    print(csv:read_stream(src!mut,input!mut,opts,buf!mut))
    state := csv:csv_reader()
    print(csv:next_into("a\nb,c\nd\n",state!mut,opts,buf!mut))
    opts.limits.columns = 2
    print(csv:next_into("a\nb,c\nd\n",state!mut,opts,buf!mut))
    print(buf.row.fields)
    opts.expected_columns = -1
    print(csv:next_into("a\nb,c\nd\n",state!mut,opts,buf!mut))
    print(buf.row.fields)
    print(csv:next_into("a\nb,c\nd\n",state!mut,opts,buf!mut))
    print(buf.row.fields)
"#
    );
    verify(
        "csv-edge",
        &program,
        concat!(
            "Ok(true)\nCsvReader { byte_offset: 4101, scalar_offset: 4098, line: 2, column: 1, records: 1 }\nOk(true)\n[\"b\"]\nOk(false)\n",
            "Ok(true)\nErr(WrongColumnCount(1, 2, CsvPosition { byte_offset: 6, scalar_offset: 6, line: 3, column: 1, record: 1, field: 1 }))\n[\"a\"]\nOk(true)\n[\"b\", \"c\"]\nOk(true)\n[\"d\"]\n"
        ),
    );
}

#[test]
fn csv_stream_budgets_are_checked_before_publishing_or_overreading() {
    let source = format!(
        r#"{SOURCE}
def main():
    empty := Source([], 0, 1, false)
    input := csv:csv_input()
    buf := csv:csv_buffer()
    opts := csv:CsvReadOptions(csv:csv_dialect(), csv:CsvLimits(0,0,0,0,0), -1, 0)
    print(csv:read_stream(empty!mut, input!mut, opts, buf!mut))
    src := Source([65,10,66,10,67,10], 0, 4096, false)
    other := csv:csv_input()
    opts.comment = 34
    print(csv:read_stream(src!mut, other!mut, opts, buf!mut))
    print(src.offset)
    opts.comment = 0
    opts.limits = csv:CsvLimits(1,2,1,2,1)
    print(csv:read_stream(src!mut, other!mut, opts, buf!mut))
    print(src.offset)
    print(csv:read_stream(src!mut, other!mut, opts, buf!mut))
    print(src.offset)
    print(buf.row.fields)
    cursor := csv:csv_reader()
    opts.limits.record_bytes = 0
    print(csv:next_into("A",cursor!mut,opts,buf!mut))
    print(buf.row.fields)
    print(csv:read_all("\"\"\r\"", opts.dialect, csv:CsvLimits(4,4,1,4,1), 1))
"#
    );
    verify(
        "csv-budget",
        &source,
        concat!(
            "Ok(false)\nErr(CsvReadErr(InvalidDialect))\n0\nOk(true)\n3\n",
            "Err(CsvReadErr(LimitExceeded(TotalBytes, CsvPosition { byte_offset: 2, scalar_offset: 2, line: 2, column: 1, record: 1, field: 0 }, 2)))\n3\n[\"A\"]\n",
            "Err(LimitExceeded(RecordBytes, CsvPosition { byte_offset: 0, scalar_offset: 0, line: 1, column: 1, record: 0, field: 0 }, 0))\n[\"A\"]\n",
            "Err(Syntax(BareCarriageReturn(2), CsvPosition { byte_offset: 2, scalar_offset: 2, line: 1, column: 3, record: 0, field: 0 }))\n"
        ),
    );
}
