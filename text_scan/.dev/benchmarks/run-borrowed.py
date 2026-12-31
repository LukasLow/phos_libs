#!/usr/bin/env python3
"""Measure exact emitted scan rlibs, with independent Go reference outputs."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.compiler = args.compiler.resolve()
    env = os.environ | {"GOMAXPROCS": "1", "GOTOOLCHAIN": "local"}
    rows = ["fixture,profile,sample,mode,ns,allocs,reallocs,alloc_bytes,hash,points,byte_offset,line,column,init_ns"]
    with tempfile.TemporaryDirectory(prefix="scan-borrowed-") as directory:
        work = Path(directory)
        go = work / "go-reference"
        subprocess.run(["go","build","-trimpath","-o",str(go),str(HERE/"benchmark.go")], env=env, check=True)
        for profile in ["dev","prod"]:
            binary = work / f"scan-{profile}"
            subprocess.run(["python3", "-B", HERE.parents[2] / ".dev/probe.py",
                            "-p", profile, "--output", binary, HERE / "borrowed.rs"],
                           env=dict(os.environ, PHOS=str(args.compiler.resolve())), check=True)
            for name, pattern in [("ascii","abc\r\n\tz\n"), ("unicode","aé中😀e\u0301\r\n\t")]:
                fixture = work / name
                raw = pattern.encode()
                fixture.write_bytes(raw * (1048576 // len(raw)))
                assert fixture.stat().st_size == 1048576
                reference = subprocess.check_output([str(go),"read",str(fixture),"1"],env=env,text=True).split()
                expected = reference[6:11]
                for sample in range(1,6):
                    if profile == "prod":
                        for mode, go_mode in [("next", "read"), ("peek_next", "peekread")]:
                            go_fields = subprocess.check_output([str(go),go_mode,str(fixture),"1"],env=env,text=True).split()
                            assert go_fields[6:11] == expected
                            rows.append(",".join([name,"go",str(sample),mode,*go_fields[1:5],*expected,"-1"]))
                    lines = subprocess.check_output([str(binary),str(fixture),str(sample)],env=env,text=True).splitlines()
                    for line in lines:
                        fields = line.split(",")
                        assert fields[3:6] == ["0","0","0"], fields
                        assert fields[6:11] == expected, (fields,expected)
                        rows.append(f"{name},{profile},{line}")
        args.output.write_text("\n".join(rows)+"\n")
        print(f"{len(rows)-1} records; Go and independent Rust references agree")
if __name__ == "__main__":
    main()
