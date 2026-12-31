"""Optional same-input process benchmark. No build or test depends on it."""

import math
import statistics
import subprocess
import sys
import time

# (length, number of substitutions, runs) for the deterministic fixtures.
CASES = {
    "empty": (0, 0, 2_000_000),
    "typical": (1000, 10, 10_000),
    "large": (100_000, 1, 500),
    "disjoint": (128, 128, 200),
}


def sample(binary, name, expected):
    begin = time.perf_counter_ns()
    result = subprocess.check_output([binary, name])
    elapsed = (time.perf_counter_ns() - begin) / 1e6
    if not math.isclose(float(result), expected, rel_tol=1e-10):
        raise ValueError((binary, name, result, expected))
    return elapsed


def report(binaries):
    for name, (size, differences, runs) in CASES.items():
        expected = runs * (1 - differences / max(1, size))
        times = {binary: [] for binary in binaries}
        for binary in binaries:
            sample(binary, name, expected)
        for iteration in range(10):
            for binary in binaries[::(-1 if iteration % 2 else 1)]:
                times[binary].append(sample(binary, name, expected))
        for binary, samples in times.items():
            print(name, binary, "ms", f"{statistics.median(samples):.2f}",
                  f"[{min(samples):.2f}, {max(samples):.2f}]")


if __name__ == "__main__":
    report(sys.argv[1:])
