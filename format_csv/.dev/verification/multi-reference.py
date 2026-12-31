#!/usr/bin/env python3
"""Verify bounded multi-record CSV against independent Python/Go references."""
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

def encode(rows, delimiter=",", quote='"', ending="\r\n", quote_all=False):
    stream = io.StringIO(newline="")
    writer = csv.writer(stream, delimiter=delimiter, quotechar=quote,
                        lineterminator=ending, quoting=csv.QUOTE_ALL if quote_all else csv.QUOTE_MINIMAL)
    writer.writerows(rows)
    text = stream.getvalue()
    assert list(csv.reader(io.StringIO(text, newline=""), delimiter=delimiter,
                           quotechar=quote, strict=True)) == rows
    return text

def literal(value):
    return json.dumps(value, ensure_ascii=False)

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, required=True)
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    cases = []
    rows = [["alpha","", "a,b"], ["x\r\ny",'a"b',"🙂"], [" ","=A1","\r"]]
    for data in [[], [[""]], rows, rows * 24]:
        for quote_all in [False, True]:
            encoded = encode(data, quote_all=quote_all)
            cases.append((encoded,44,34,data,True))
    custom = [["ä","x;y","it’s"], ["a'b", "", "embedded\nnewline"]]
    cases.append((encode(custom,delimiter=";",quote="'",quote_all=True),59,39,custom,False))
    unicode = [["§","«","😀"],["a§b","c«d","é"]]
    cases.append((encode(unicode,delimiter="§",quote="«",quote_all=True),167,171,unicode,False))
    # Python blank physical lines are [] and Go skips them; Legacy intentionally
    # preserves blank physical records as one empty field, like parse_record.
    cases.append(("\n\r\n,",44,34,[[""],[""],["",""]],False))
    with tempfile.TemporaryDirectory(prefix="csv-multi-reference-") as directory:
        work = Path(directory)
        go = work / "go-reference"
        subprocess.run(["go","build","-trimpath","-o",str(go),str(HERE/"multi-reference.go")],check=True)
        for text, _, _, expected, go_compare in cases:
            if go_compare:
                output = subprocess.check_output([go],input=text.encode())
                # Go normalizes embedded CRLF, including within quotes. The
                # fixture's quoted lone CR remains data.
                assert json.loads(output) == [[field.replace("\r\n","\n") for field in row] for row in expected]
        (work / "phos.toml").write_text('name = "csv_reference"\n')
        packages = Path(__file__).resolve().parents[3]
        for package in ["format_csv"]:
            subprocess.run([compiler, "mod", "get", packages / package], cwd=work, check=True, stdout=subprocess.DEVNULL)
        program = ['import "format_csv" as csv', "", "def main():", "    limits := csv:CsvLimits(100000,100000,100,1000000,1000)"]
        for text, delimiter, quote, _, _ in cases:
            program.append(f"    print(csv:read_all({literal(text)}, csv:CsvDialect({delimiter},{quote}), limits, -1))")
        (work / "main.phos").write_text("\n".join(program)+"\n")
        env = os.environ.copy()
        env.pop("PHOS_STDLIB",None)
        for profile in ["dev","prod"]:
            cache=work / profile
            out=subprocess.check_output([compiler,"run","main.phos","-p",profile],cwd=work,env=env | {"PHOS_HOME":str(cache)},text=True)
            actual=[]
            for line in out.splitlines():
                assert line.startswith("Ok(") and line.endswith(")"), line
                actual.append(ast.literal_eval(line[3:-1]))
            assert actual == [case[3] for case in cases]
            generated = (cache / "cache").rglob("*.rs")
            signatures = [line for path in generated for line in path.read_text().splitlines()
                          if "fn next_record(" in line]
            assert any("source: &String" in line and "state: &mut CsvReader" in line
                       for line in signatures), signatures
            print(f"{profile}: {len(cases)} cases, {sum(len(case[3]) for case in cases)} rows; borrowed source signature verified")
    print("Python strict CSV + compatible Go CSV matches; documented blank-line/CRLF differences remain.")
if __name__ == "__main__":
    main()
