#!/usr/bin/env python3
"""Compare restricted literal-placeholder grammar to Python format_map."""
import argparse
import ast
import itertools
import json
import os
from pathlib import Path
import subprocess
import tempfile

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler",type=Path,required=True)
    compiler=parser.parse_args().compiler.resolve()
    parts=["a","ä🙂","{{","}}","{name}","{empty}","{next}"]
    first={"name":"ä🙂","empty":"","next":"{name}"}
    second={"name":"A","empty":"x","next":"{empty}"}
    patterns=["".join(items) for items in itertools.product(parts,repeat=3)]
    source=['import "markup_template" as template',"","def check(pattern Str!take, cap Int):",
            '    compiled := template:compile_template(pattern!take, 1000, 1000) || template:CompiledTemplate("", [])',
            '    first Map[Str, Str] := {"name": "ä🙂", "empty": "", "next": "{name}"}',
            '    second Map[Str, Str] := {"name": "A", "empty": "x", "next": "{empty}"}',
            "    print(template:render_compiled(compiled, first, cap))",
            "    print(template:render_compiled(compiled, second, 1000))",
            "    print(template:render_limited(compiled.pattern, first, cap))",
            "    if cap > 0:",
            "        print(template:render_compiled(compiled, first, cap - 1))",
            "        print(template:render_limited(compiled.pattern, first, cap - 1))",
            "","def main():"]
    expected=[]
    for pattern in patterns:
        current=pattern.format_map(first)
        alternate=pattern.format_map(second)
        cap=len(current.encode())
        source.append(f"    check({json.dumps(pattern,ensure_ascii=False)}, {cap})")
        expected.append((current,alternate,cap))
    with tempfile.TemporaryDirectory(prefix="template-compiled-reference-") as directory:
        work=Path(directory)
        (work/"phos.toml").write_text('name = "template_reference"\n')
        packages = Path(__file__).resolve().parents[3]
        for package in ["markup_template"]:
            subprocess.run([compiler, "mod", "get", packages / package], cwd=work, check=True, stdout=subprocess.DEVNULL)
        (work/"main.phos").write_text("\n".join(source)+"\n")
        env=os.environ.copy()
        env.pop("PHOS_STDLIB",None)
        for profile in ["dev","prod"]:
            out=subprocess.check_output([compiler,"run","main.phos","-p",profile],cwd=work,env=env|{"PHOS_HOME":str(work/profile)},text=True)
            lines=iter(out.splitlines())
            def value(line):
                assert line.startswith("Ok(") and line.endswith(")"),line
                return ast.literal_eval(line[3:-1])
            for current,alternate,cap in expected:
                assert value(next(lines))==current
                assert value(next(lines))==alternate
                assert value(next(lines))==current
                if cap:
                    compiled=next(lines)
                    bounded=next(lines)
                    assert bounded.startswith(f"Err(OutputLimitExceeded({cap-1}, "),bounded
                    assert compiled=="Err(BoundedTemplateErr("+bounded[4:-1]+"))",(compiled,bounded)
            assert next(lines,None) is None
            print(f"{profile}: {len(patterns)} patterns, reused maps and exact/one-byte-short limits agree")
if __name__=="__main__":
    main()
