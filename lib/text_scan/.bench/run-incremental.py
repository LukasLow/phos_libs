#!/usr/bin/env python3
"""Measure actual incremental scan rlibs: scalar/line, chunk sizes and scaling.

Only scanner calls plus deterministic digest are in the measured window;
fixture and independent Rust references are outside. Counts are requested
allocation/reallocation bytes, not peak memory or physical capacity.
"""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

HERE=Path(__file__).resolve().parent

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler",type=Path,required=True)
    parser.add_argument("--output",type=Path,required=True)
    parser.add_argument("--sizes",type=int,nargs="+",default=[65536,262144])
    parser.add_argument("--chunks",type=int,nargs="+",default=[1,64,4096])
    parser.add_argument("--samples",type=int,default=3)
    args=parser.parse_args()
    assert min(args.sizes)>0 and min(args.chunks)>0 and args.samples>0
    rows=["fixture,bytes,profile,sample,mode,chunk,ns,allocs,reallocs,alloc_bytes,hash,count,byte_offset,line,column"]
    with tempfile.TemporaryDirectory(prefix="scan-incremental-bench-") as directory:
        work=Path(directory)
        for profile in ("dev","prod"):
            binary=work/f"incremental-{profile}"
            subprocess.run(["python3", "-B", HERE.parents[2] / ".dev/probe.py",
                            "-p", profile, "--output", binary, HERE / "incremental.rs"],
                           env=dict(os.environ, PHOS=str(args.compiler.resolve())), check=True)
            for name,pattern in (("ascii","abc\r\n\tz\n"),("unicode","aé中😀e\u0301\r\n\t")):
                fixture=work/name
                raw=pattern.encode()
                for target in args.sizes:
                    data=raw*(target//len(raw))
                    fixture.write_bytes(data)
                    for chunk in args.chunks:
                        for sample in range(1,args.samples+1):
                            output=subprocess.check_output([binary,str(fixture),str(chunk),str(sample)],text=True)
                            rows.extend(f"{name},{len(data)},{profile},{row}" for row in output.splitlines())
    args.output.write_text("\n".join(rows)+"\n")

if __name__=="__main__":
    main()
