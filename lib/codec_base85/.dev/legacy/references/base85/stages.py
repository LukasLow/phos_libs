"""Isolate ASCII85 block costs. Same CLI arguments as compare.py."""
import base64
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile


def main():
    root = Path(__file__).resolve().parent
    data = bytes((73 * i + 19) % 256 for i in range(65536))
    encoded = base64.a85encode(data)
    if len(encoded) != 81920 or b"z" in encoded:
        raise ValueError("the block experiment requires complete, uncompressed groups")
    names = ("copy4", "digits", "copy5", "word", "checked-word")
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        for name in ("legacy.toml", "main.hl"):
            shutil.copyfile(root / name, tmp / name)
        shutil.copyfile(root / "stages.hl.in", tmp / "stages.hl")
        shutil.copytree(root.parents[3] / "stdlib/codec/base85", tmp / "local85")
        (tmp / "input.bin").write_bytes(data)
        (tmp / "encoded.bin").write_bytes(encoded)
        (tmp / "digits.bin").write_bytes(bytes(code - 33 for code in encoded))
        for profile in ("dev", "prod"):
            exe = tmp / profile
            subprocess.run([*sys.argv[1:], "build", tmp / "stages.hl", "-p", profile,
                            "-o", exe], check=True,
                           env=dict(os.environ, LEGACY_CACHE=str(tmp / "cache")))
            lines = subprocess.check_output([exe], cwd=tmp).splitlines()
            if len(lines) != 8 * len(names):
                raise ValueError(f"{profile}: incomplete or incorrect stage output")
            for index, name in enumerate(names):
                start = index * 8 + 1
                samples = [int(ns) / 16000 for ns in lines[start:start + 7]]
                print(profile, name, f"{statistics.median(samples):.1f}",
                      f"[{min(samples):.1f}, {max(samples):.1f}] µs")


if __name__ == "__main__":
    main()
