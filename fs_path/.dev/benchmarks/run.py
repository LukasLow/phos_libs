#!/usr/bin/env python3
"""Measure actual emitted path rlibs and a narrower owned Go comparison."""
import argparse
import os
from pathlib import Path
import tempfile
import subprocess
HERE = Path(__file__).resolve().parent

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler",type=Path,required=True)
    parser.add_argument("--output",type=Path,required=True)
    args = parser.parse_args()
    args.compiler = args.compiler.resolve()
    env = os.environ | {"GOMAXPROCS":"1","GOTOOLCHAIN":"local"}
    rows = ["fixture,flavor,profile,sample,ns,allocs,reallocs,alloc_bytes,components,payload_bytes"]
    with tempfile.TemporaryDirectory(prefix="path-lexical-") as directory:
        work = Path(directory)
        go = work/"go-reference"
        subprocess.run(["go","build","-trimpath","-o",str(go),str(HERE/"reference.go")],check=True,env=env)
        for profile in ["dev","prod"]:
            binary=work/f"path-{profile}"
            subprocess.run(["python3", "-B", HERE.parents[2] / ".dev/probe.py",
                            "-p", profile, "--output", binary, HERE / "lexical.rs"],
                           env=dict(os.environ, PHOS=str(args.compiler.resolve())), check=True)
            for flavor in ["posix","windows"]:
                for fixture in ["many","long"]:
                    body = ("a/bé/" if flavor=="posix" else "a\\bé/")*8192 if fixture=="many" else "文"*100000+"/"
                    value = ("/" if flavor=="posix" else "C:/")+body
                    file = work/"fixture"; file.write_text(value)
                    expected = ["16384","32768"] if fixture=="many" else ["1","300000"]
                    for sample in range(1,6):
                        if profile=="prod":
                            go_fields=subprocess.check_output([str(go),str(file),flavor,str(sample)],env=env,text=True).strip().split(",")
                            assert go_fields[-2:]==expected,go_fields
                            rows.append(",".join([fixture,flavor,"go",*go_fields]))
                        data=subprocess.check_output([str(binary),str(file),flavor,str(sample)],env=env,text=True).strip().split(",")
                        assert data[-2:]==expected,data
                        rows.append(",".join([fixture,flavor,profile,*data]))
        args.output.write_text("\n".join(rows)+"\n")
        print(f"{len(rows)-1} records; independent component/payload equality")
if __name__=="__main__":
    main()
