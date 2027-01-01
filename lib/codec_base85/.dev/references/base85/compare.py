"""Pass the Phos CLI command as argv (Python >= 3.13)."""
import base64
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile


def measure(binary, data, encoders, memory=None):
    (binary.parent / "input.bin").write_bytes(data)
    lines = subprocess.check_output([binary], cwd=binary.parent).splitlines()
    if memory:
        usage = subprocess.check_output([memory], cwd=binary.parent).splitlines()
    else:
        usage = lines[-2:]
        lines = lines[:-2]
    if len(lines) != 25 * len(encoders) or len(usage) != 2 * len(encoders):
        raise ValueError(f"{binary.name}: missing samples or failed round trip")
    repeats = 10000 if len(data) <= 64 else 16
    for index, encode in enumerate(encoders):
        offset = 25 * index
        if lines[offset] != encode(data):
            raise ValueError(f"{binary.name}: {encode.__name__} differs from Python")
        for stage, name in enumerate(("encode", "decode", "both")):
            # First batch warms up the same input and is excluded.
            first = offset + 2 + stage * 8
            samples = [int(ns) / repeats for ns in lines[first:first + 7]]
            counts = usage[2 * index + stage].decode() if stage < 2 else "-"
            print(binary.name, encode.__name__, len(data), name,
                  f"{statistics.median(samples):.1f} [{min(samples):.1f}, {max(samples):.1f}] ns",
                  counts, flush=True)


def main():
    root = Path(__file__).resolve().parent
    encoders = [base64.a85encode, base64.b85encode, base64.z85encode]
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        for profile in ("dev", "prod"):
            for source, output in (("main", profile), ("memory", profile + "-memory")):
                subprocess.run([*sys.argv[1:], "build", root / (source + ".phos"),
                                "-p", profile, "-o", tmp / output], check=True,
                               env=dict(os.environ, PHOS_HOME=str(tmp / "cache")))
        subprocess.run(["go", "build", "-o", tmp / "go", root / "ascii85.go"], check=True)
        for size, zeros in ((0, False), (64, False), (65536, False), (65536, True)):
            if zeros:
                print("zero-filled input", flush=True)
                data = bytes(size)
            else:
                data = bytes((73 * i + 19) % 256 for i in range(size))
            for profile in ("dev", "prod"):
                measure(tmp / profile, data, encoders, tmp / (profile + "-memory"))
            measure(tmp / "go", data, [base64.a85encode])


if __name__ == "__main__":
    main()
