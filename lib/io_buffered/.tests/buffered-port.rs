use crate::cli_project::Project;

fn example() -> &'static str {
    include_str!("examples-io-buffered.md")
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap()
}

fn run(name: &str, source: &str, expected: &str) {
    let p = Project::new(name);
    p.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile} {out:?}");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn bounded_lines_and_readahead() {
    run(
        "line-example",
        example(),
        "Ok(Some([65]))\nErr(LineTooLong)\n",
    );
    let (reader, _) = example().split_once("def main():").unwrap();
    let mut source = format!("{reader}def main():\n");
    let mut expected = String::new();
    for (index, (data, limit, chunk, results)) in [
        (vec![], 0, 1, "None;None"),
        (vec![10, 13, 10], 0, 1, "Some([]);Some([]);None"),
        (
            vec![65, 13, 10, 66, 10, 67],
            1,
            1,
            "Some([65]);Some([66]);Some([67]);None;None",
        ),
        (
            vec![65, 13, 10, 66, 10, 67],
            1,
            2,
            "Some([65]);Some([66]);Some([67]);None",
        ),
        (vec![13, 65, 13], 3, 1, "Some([13, 65, 13]);None"),
        (vec![0, 195, 169, 10], 3, 2, "Some([0, 195, 169]);None"),
        (vec![65, 13], 1, 2, "!LineTooLong;!Stopped"),
        (vec![65, 66, 10, 67], 1, 4, "!LineTooLong;!Stopped"),
        (vec![65], 0, 1, "!LineTooLong"),
        (vec![65], 1, 0, "!NoProgress;!Stopped"),
        (vec![65], -1, 1, "!InvalidLimit"),
    ]
    .into_iter()
    .enumerate()
    {
        source.push_str(&format!(
            "    src{index} := Source({data:?}, 0, {chunk})\n    buf{index} := line_buffer()\n"
        ));
        for result in results.split(';') {
            source.push_str(&format!(
                "    print(read_line(src{index}!mut, buf{index}!mut, {limit}))\n"
            ));
            if let Some(err) = result.strip_prefix('!') {
                expected.push_str(&format!("Err({err})\n"));
            } else {
                expected.push_str(&format!("Ok({result})\n"));
            }
        }
        if limit < 0 {
            source.push_str(&format!("    print(src{index}.offset)\n"));
            expected.push_str("0\n");
        }
    }
    run("line-cases", &source, &expected);
}

#[test]
fn delayed_error_and_invalid_counts() {
    let source = r#"from "phos_libs":io_stream import IoErr, ReadOutcome
from "phos_libs":io_buffered import read_line, line_buffer

type Stream all:
    calls Int
    count Int

def Stream.read(self!mut, buf Slice[U8]!mut) -> Result[ReadOutcome, IoErr]:
    self.calls += 1
    if self.calls > 1:
        return Err(IoErr.PermissionDenied)
    for pos in 0..5:
        if pos in 0..len(buf):
            if pos == 1 or pos == 3:
                buf[pos] = 10
            else:
                buf[pos] = 65
    return ReadOutcome.Data(self.count)

def main():
    source := Stream(0, 5)
    state := line_buffer()
    for _index in 0..4:
        print(read_line(source!mut, state!mut, 1))
        print(source.calls)
    for count in [-1, 4097]:
        broken := Stream(0, count)
        other := line_buffer()
        print(read_line(broken!mut, other!mut, 1))
"#;
    run(
        "line-errors",
        source,
        "Ok(Some([65]))\n1\nOk(Some([65]))\n1\nErr(Io(PermissionDenied))\n2\nErr(Stopped)\n2\nErr(InvalidCount)\nErr(InvalidCount)\n",
    );
}

#[test]
fn crlf_across_full_buffer_boundary() {
    let (reader, _) = example().split_once("def main():").unwrap();
    let source = format!(
        r#"{reader}def main():
    data List[U8] := []
    for _index in 0..4095:
        data.append(65)
    data.append(13)
    data.append(10)
    data.append(66)
    source := Source(data!take, 0, 4096)
    state := line_buffer()
    print(read_line(source!mut, state!mut, 4095))
    print(read_line(source!mut, state!mut, 1))
    print(read_line(source!mut, state!mut, 1))
"#
    );
    run(
        "line-boundary",
        &source,
        &format!("Ok(Some({:?}))\nOk(Some([66]))\nOk(None)\n", vec![65; 4095]),
    );
}
