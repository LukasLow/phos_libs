"""Independent Python CSV exact writer and Go compatible-reader comparison."""
import argparse
import ast
import csv
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--compiler", required=True, type=Path)
    compiler = parser.parse_args().compiler.resolve()
    data = [["alpha", "", "a,b"], ["x\r\ny", 'a"b', "🙂"], [" ", "=A1", "\n"], [""], ["", ""]]
    cases = []
    for rows in ([], data, data * 24):
        for delimiter, quote in ((",", '"'), (";", "'"), ("🙂", "«")):
            for ending, ending_name in (("\r\n", "CrLf"), ("\n", "Lf")):
                for mode in ("Minimal", "All"):
                    stream = io.StringIO(newline="")
                    csv.writer(stream, delimiter=delimiter, quotechar=quote, lineterminator=ending,
                               quoting=csv.QUOTE_ALL if mode == "All" else csv.QUOTE_MINIMAL).writerows(rows)
                    cases.append((rows, delimiter, quote, ending_name, mode, stream.getvalue()))
    with tempfile.TemporaryDirectory(prefix="csv-writer-reference-") as directory:
        root = Path(directory)
        go = root / "go-reference"
        subprocess.run(["go", "build", "-trimpath", "-o", str(go), str(HERE / "multi-reference.go")], check=True)
        (root / "phos.toml").write_text('name = "csv_writer_reference"\n')
        packages = Path(__file__).resolve().parents[3]
        for package in ["format_csv"]:
            subprocess.run([compiler, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        source = ['import "format_csv" as csv', "", "def main():"]
        for rows, delimiter, quote, ending, mode, _ in cases:
            source.append(f"    print(csv:write_all({json.dumps(rows,ensure_ascii=False)}, csv:CsvWriteOptions(csv:CsvDialect({ord(delimiter)},{ord(quote)}), csv:CsvLimits(100,1000,10,100000,1000), csv:CsvQuoteMode.{mode}, csv:CsvLineEnding.{ending}, csv:CsvSpreadsheetMode.Preserve, -1)))")
        (root / "main.phos").write_text("\n".join(source) + "\n")
        env = dict(os.environ, PHOS_HOME=str(root / "cache"))
        env.pop("PHOS_STDLIB", None)
        for profile in ("dev", "prod"):
            output = subprocess.run([compiler, "run", "main.phos", "-p", profile], cwd=root,
                                    env=env, text=True, capture_output=True, check=True)
            assert not output.stderr, output.stderr
            lines = output.stdout.splitlines()
            assert len(lines) == len(cases)
            for i, (line, case) in enumerate(zip(lines, cases)):
                rows, delimiter, quote, _, _, expected = case
                assert line.startswith("Ok(") and line.endswith(")"), (i, line)
                actual = ast.literal_eval(line[3:-1])
                assert actual == expected, (i, actual, expected)
                assert list(csv.reader(io.StringIO(actual, newline=""), delimiter=delimiter, quotechar=quote, strict=True)) == rows
                if delimiter == "," and quote == '"':
                    decoded = json.loads(subprocess.check_output([go], input=actual.encode()))
                    assert decoded == [[field.replace("\r\n", "\n") for field in row] for row in rows]
            print(f"{profile}: {len(cases)} Python exact writer cases, {len(cases)//3} compatible Go Reader cases PASS")


if __name__ == "__main__":
    main()
