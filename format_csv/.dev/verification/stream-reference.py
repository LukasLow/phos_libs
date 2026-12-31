"""Exercise handbook programs and independent chunked CSV readers/writers."""
import argparse
import ast
import csv
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
DOC = HERE.parent / "tests/examples-csv.md"


class Split(io.RawIOBase):
    def __init__(self, data, cut):
        self.parts = [data[:cut], data[cut:]]

    def readable(self):
        return True

    def readinto(self, dest):
        part = self.parts.pop(0) if self.parts else b""
        assert len(part) <= len(dest)
        dest[:len(part)] = part
        return len(part)


def cases(go):
    rows = [["alpha", "é🙂", ""], ['a"b', "c,d", "y\r\nz"], ["\n", "", "42"]]
    for delimiter, quote in [(",", '"'), ("界", "«")]:
        values = rows + [[delimiter + quote, quote * 2, "終"]]
        for ending, mode in [("\r\n", "CrLf"), ("\n", "Lf")]:
            sink = io.StringIO(newline="")
            csv.writer(sink, delimiter=delimiter, quotechar=quote,
                       lineterminator=ending).writerows(values)
            wire = sink.getvalue().encode()
            if delimiter == ",":
                lines = subprocess.check_output([go], input=wire).splitlines()
                assert len(lines) == len(wire)
                normalized = [[s.replace("\r\n", "\n") for s in row] for row in values]
                assert all(json.loads(line) == normalized for line in lines)
            for cut in range(1, len(wire)+1):
                source = io.TextIOWrapper(io.BufferedReader(Split(wire, cut)),
                                          encoding="utf-8", newline="")
                assert list(csv.reader(source, delimiter=delimiter, quotechar=quote,
                                       strict=True)) == values
            yield wire, values, ord(delimiter), ord(quote), mode


def program(pipe, fixtures):
    lines = [pipe, "def main():", "    limits := csv:CsvLimits(64,128,3,1024,4)"]
    for wire, rows, sep, quote, mode in fixtures:
        lines.append(f"""    for chunk in 1..{len(wire)+1}:
        src := Pipe({list(wire)}, 0, chunk)
        sink := Pipe([], 0, chunk)
        input := csv:csv_input()
        output := csv:csv_output()
        buffer := csv:csv_buffer()
        opts := csv:CsvReadOptions(csv:CsvDialect({sep},{quote}), limits!copy, 3, 0)
        config := csv:CsvWriteOptions(csv:CsvDialect({sep},{quote}), limits!copy, csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.{mode}, csv:CsvSpreadsheetMode.Preserve, 3)
        for _row in 0..{len(rows)}:
            print(csv:read_stream(src!mut, input!mut, opts, buffer!mut))
            print(buffer.row.fields)
            print(csv:write_stream(sink!mut, output!mut, buffer.row.fields, config))
        print(csv:read_stream(src!mut, input!mut, opts, buffer!mut))
        print(sink.data)""")
    return "\n".join(lines)+"\n"


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--compiler", required=True, type=Path)
    compiler = parser.parse_args().compiler.resolve()
    examples = re.findall(r"```phos\n(.*?)```", DOC.read_text(), re.S)
    pipe = next(code for code in examples if "type Pipe all:" in code).split("def main():")[0]
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        (root / "phos.toml").write_text('name = "stream_reference"\n')
        packages = Path(__file__).resolve().parents[3]
        for package in ["format_csv", "io_stream"]:
            subprocess.run([compiler, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        go = root / "reference"
        subprocess.run(["go", "build", "-o", go, HERE / "stream-reference.go"], check=True)
        fixtures = list(cases(go))
        total = sum(len(case[0]) for case in fixtures)
        common = sum(len(case[0]) for case in fixtures if case[2] == 44)
        print(f"Python {total} splits, Go {common} compatible splits")
        for profile in ["dev", "prod"]:
            env = dict(os.environ, PHOS_HOME=str(root / profile))
            env.pop("PHOS_STDLIB", None)

            def run(source):
                (root / "main.phos").write_text(source)
                return subprocess.check_output([compiler, "run", "main.phos", "-p", profile],
                                               text=True, cwd=root, env=env).splitlines()

            for source in examples:
                assert run(source)
            results = iter(run(program(pipe, fixtures)))
            for wire, rows, *_ in fixtures:
                for cut in range(1, len(wire)+1):
                    written = 0
                    for row in rows:
                        assert next(results) == "Ok(true)"
                        assert ast.literal_eval(next(results)) == row, (profile, cut, row)
                        written += int(re.fullmatch(r"Ok\((\d+)\)", next(results))[1])
                    assert next(results) == "Ok(false)"
                    assert bytes(ast.literal_eval(next(results))) == wire, (profile, cut)
                    assert written == len(wire)
            assert next(results, None) is None
            print(f"{profile}: {len(examples)} examples and {total} read/write splits passed")


if __name__ == "__main__":
    main()
