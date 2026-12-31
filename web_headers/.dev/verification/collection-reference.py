#!/usr/bin/env python3
"""Compare local raw HTTP field serialization to Python/Go reference readers."""
import argparse
import ast
import http.client
import io
import json
import os
from pathlib import Path
import subprocess
import tempfile

HERE=Path(__file__).resolve().parent

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler",type=Path,required=True)
    compiler=parser.parse_args().compiler.resolve()
    cases=[
        [],
        [(b"X",b"")],
        [(b"Set-Cookie",b"a=1"),(b"X-Raw",b" one\t\xff "),(b"set-cookie",b"b=2")],
        [(b"Mixed",b"\t a\t b "), (b"MIXED",b""), (b"Mixed",b"\x80\xff")],
        [(b"X-A",b"alpha"),(b"X-B",b"beta"),(b"X-A",b"gamma")]*12,
    ]
    expected=[]
    source=['import "web_headers" as headers',"","def main():"]
    for fields in cases:
        wire=b"".join(name+b": "+value.strip(b" \t")+b"\r\n" for name,value in fields)+b"\r\n"
        expected.append(wire)
        entries=", ".join(f"headers:HeaderField({list(name)}, {list(value)})" for name,value in fields)
        source.append(f"    print(headers:serialize_headers(headers:Headers([{entries}]), headers:HeaderLimits({len(wire)}, 100, {len(fields)}, 100, 100)))")
    with tempfile.TemporaryDirectory(prefix="header-reference-") as directory:
        work=Path(directory)
        go=work/"go-reference"
        subprocess.run(["go","build","-trimpath","-o",str(go),str(HERE/"collection-reference.go")],check=True)
        for fields,wire in zip(cases,expected):
            python=http.client.parse_headers(io.BytesIO(wire))
            assert [(name.encode("ascii"),value.encode("latin-1")) for name,value in python.raw_items()]==[(name,value.strip(b" \t")) for name,value in fields]
            grouped={}
            for name,value in fields:
                grouped.setdefault(name.decode("ascii").lower(),[]).append(value.strip(b" \t").hex())
            actual=json.loads(subprocess.check_output([go],input=wire))
            assert actual==grouped,(actual,grouped)
        (work/"phos.toml").write_text('name = "header_reference"\n')
        packages = Path(__file__).resolve().parents[3]
        for package in ["web_headers"]:
            subprocess.run([compiler, "mod", "get", packages / package], cwd=work, check=True, stdout=subprocess.DEVNULL)
        (work/"main.phos").write_text("\n".join(source)+"\n")
        env=os.environ.copy()
        env.pop("PHOS_STDLIB",None)
        for profile in ["dev","prod"]:
            out=subprocess.check_output([compiler,"run","main.phos","-p",profile],cwd=work,env=env|{"PHOS_HOME":str(work/profile)},text=True)
            actual=[]
            for line in out.splitlines():
                assert line.startswith("Ok(") and line.endswith(")"),line
                actual.append(bytes(ast.literal_eval(line[3:-1])))
            assert actual==expected
            print(f"{profile}: {len(cases)} wire sections, {sum(map(len,cases))} field lines; Python raw order and Go grouped value order agree")
if __name__=="__main__":
    main()
