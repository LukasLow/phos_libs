"""Optional deque comparison. Timings require --measure."""

import argparse
import os
from collections import deque
from pathlib import Path
from statistics import median
import subprocess

BENCH = Path(__file__).resolve().parent
WIDTHS = [(0, 64, 65536), (0, 64, 65535, 65536), (0, 64, 65536), (512, 1024, 2048)]


def checksum(mode, n):
    if mode == 0:
        # Every accepted value is removed exactly once, including the final drain.
        pairs = 262144
        return sum(range(n + pairs)) + sum(range(pairs)) if n else -2 * pairs
    if mode == 3:
        return sum(step // 2 for step in range(n))
    q = deque(range(n))
    total = 0
    for step in range(8192 if n <= 64 else 16):
        if mode == 1:
            for distance in (1 + n // 4, 1 - n // 4):
                q.rotate(distance)
                total += q[-1] if n else -1
        elif n:
            total += q.pop()
            q.appendleft(n + step)
            total += q[n // 2]
        else:
            total -= 1
    return total + sum(i * value for i, value in enumerate(reversed(q), 1))


def phos(program, profile):
    return subprocess.check_output(
        [os.environ.get("PHOS", "phos"), "run", BENCH / program, "-p", profile],
        text=True,
    )


def report(profile, output, measure):
    samples = ["alloc", *map(str, range(8))] if measure else ["alloc"]
    rows = {}
    for line in output.splitlines():
        mode, width, sample, total, *counts, slots = line.split()
        key = int(mode), int(width), sample
        fields = 2 if sample == "alloc" and profile != "go" else 1
        if len(counts) != fields:
            raise ValueError(f"{profile}: malformed row {line}")
        if key in rows:
            raise ValueError(f"{profile}: duplicate {key}")
        rows[key] = int(total), int(slots), list(map(int, counts))

    for mode, widths in enumerate(WIDTHS):
        for n in widths:
            expected = checksum(mode, n)
            capacity = 65536 if n == 65535 and profile != "go" else n
            times = []
            for sample in samples:
                key = mode, n, sample
                total, slots, counts = rows.pop(key)
                if (total, slots) != (expected, capacity):
                    raise ValueError(
                        f"{profile} {key}: got {total}, {slots}, expected {expected}, {capacity}"
                    )
                if sample == "alloc":
                    allocations = "+".join(map(str, counts))
                elif sample != "0":
                    ns, = counts
                    times.append(ns / 1000)
            timing = f"{median(times):.3f} [{min(times):.3f}, {max(times):.3f}]" if times else ""
            print(profile, mode, n, expected, allocations, capacity, 8 * capacity, timing)
    if rows:
        raise ValueError(f"{profile}: unexpected rows {list(rows)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--measure", action="store_true", help="also time eight samples per case")
    measure = parser.parse_args().measure
    print("profile mode width checksum alloc slots bytes", "median_us [min, max]" if measure else "")
    for profile in ("dev", "prod"):
        output = phos("allocations.phos", profile)
        if measure:
            output += phos("main.phos", profile)
        report(profile, output, measure)
        motion = phos("rotation.phos", profile)
        expected = [
            "0 0 0 0",
            "64 64 0 0",
            f"65535 65536 {16 * 16384} {16 * 16382}",
            "65536 65536 0 0",
        ]
        if motion.splitlines() != expected:
            raise ValueError(f"{profile}: unexpected rotation movement\n{motion}")
        print(profile, "rotation: width slots moved_right moved_left")
        print(motion, end="")
        print(profile, "growing views: width changes moved")
        print(phos("movement.phos", profile), end="")
    go = ["go", "run", BENCH / "main.go"]
    report("go", subprocess.check_output(go if measure else go + ["-check"], text=True), measure)


if __name__ == "__main__":
    main()
