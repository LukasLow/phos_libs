"""Check every probe against an integer model before reporting serial measurements."""
import argparse
from pathlib import Path
from statistics import median
import subprocess

parser = argparse.ArgumentParser()
parser.add_argument("root", type=Path)
parser.add_argument("--smoke", action="store_true", help="only check small inputs")
args = parser.parse_args()
models = {
    "after": lambda x: x + 17,
    "expired": lambda x: int(x <= 0),
    "remaining": lambda x: max(0, x),
    "min": lambda x: min(0, x),
    "wait_ms": lambda x: (max(0, x) + 999_999) // 1_000_000,
}


def probe(binary, operation, size, reps, expected):
    command = [args.root / binary, operation, str(size), str(reps)]
    output = subprocess.check_output(command, text=True)
    total, ns, calls, allocated = map(int, output.split())
    if total != expected or min(ns, calls, allocated) < 0:
        raise SystemExit(f"{command}: expected sum {expected}, got {output!r}")
    return ns, calls, allocated


cases = [(0, 1), (64, 1)] if args.smoke else [(0, 1), (256, 1024), (262144, 1)]
if not args.smoke:
    print("operation size reps language ns_median ns_min ns_max allocs bytes sum")
for size, reps in cases:
    values = [i * 123457 % 4000001 - 2000000 for i in range(size)]
    for name, model in models.items():
        expected = sum(map(model, values)) * reps
        samples = {"time_only": [], "go": []}
        for trial in range(1 if args.smoke else 8):
            for binary in samples if trial % 2 else reversed(samples):
                ns, _, _ = probe(binary, name, size, reps, expected)
                if trial:
                    samples[binary].append(ns / max(1, size * reps))
        for binary, times in samples.items():
            memory = "memory" if binary == "time_only" else "go"
            _, calls, allocated = probe(memory, name, size, reps, expected)
            if times:
                print(name, size, reps, "legacy" if memory == "memory" else "go",
                      *(round(f(times), 3) for f in (median, min, max)),
                      calls, allocated, expected, flush=True)
if args.smoke:
    print("PASS deadline benchmark smoke checks")
