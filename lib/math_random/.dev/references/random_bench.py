"""Measure prebuilt Legacy Prod and Go SplitMix64 processes; no build/test dependency."""
from pathlib import Path
import statistics
import subprocess
import sys
import time
import os

STEPS = 10_000_000

if len(sys.argv) != 4:
    raise SystemExit("usage: random_bench.py CPU LEGACY_EXECUTABLE GO_EXECUTABLE")

cpu, legacy, go = sys.argv[1:]
executables = {
    "legacy": [str(Path(legacy).resolve())],
    "go": [str(Path(go).resolve()), "bench"],
}
env = dict(os.environ, GOMAXPROCS="1")


def run(language):
    start = time.perf_counter_ns()
    result = subprocess.run(
        ["taskset", "-c", cpu, *executables[language]],
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        check=True,
    )
    elapsed = (time.perf_counter_ns() - start) / 1e9
    if result.stderr:
        raise RuntimeError(result.stderr.decode())
    return result.stdout, elapsed


# Warm-up both executables and independently require the exact result to match.
expected, _ = run("go")
actual, _ = run("legacy")
if actual != expected:
    raise RuntimeError(f"mismatch: {actual!r} != {expected!r}")
print("checksum,state:", expected.decode().strip())
measurements = {"legacy": [], "go": []}
for index in range(7):
    order = ("go", "legacy") if index % 2 == 0 else ("legacy", "go")
    for language in order:
        output, seconds = run(language)
        if output != expected:
            raise RuntimeError("checksum/state mismatch")
        throughput = STEPS / seconds / 1e6
        measurements[language].append(throughput)
        print(f"sample {index + 1} {language}: {seconds:.6f}s, {throughput:.2f} Msteps/s")
for language, rates in measurements.items():
    print(
        f"{language}: median {statistics.median(rates):.2f}, "
        f"min {min(rates):.2f}, max {max(rates):.2f} Msteps/s"
    )
