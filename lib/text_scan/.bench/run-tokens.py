#!/usr/bin/env python3
"""Measure bounded scan operations against independent Rust reference spans."""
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
    rows = ["fixture,profile,sample,mode,ns,allocs,reallocs,alloc_bytes,hash,count,byte_offset,line,column"]
    with tempfile.TemporaryDirectory(prefix="scan-tokens-") as directory:
        work = Path(directory)
        for profile in ["dev", "prod"]:
            binary = work / f"tokens-{profile}"
            subprocess.run(["python3", "-B", HERE.parents[2] / ".dev/probe.py",
                            "-p", profile, "--output", binary, HERE / "tokens.rs"],
                           env=dict(os.environ, PHOS=str(args.compiler.resolve())), check=True)
            for name, pattern in [("ascii", "abc\r\n\tz\n"), ("unicode", "aé中😀e\u0301\r\n\t")]:
                fixture = work / name
                raw = pattern.encode()
                fixture.write_bytes(raw * (1048576 // len(raw)))
                for sample in range(1, 6):
                    for row in subprocess.check_output([str(binary), str(fixture), str(sample)], text=True).splitlines():
                        rows.append(f"{name},{profile},{row}")
    args.output.write_text("\n".join(rows) + "\n")

if __name__ == "__main__":
    main()
