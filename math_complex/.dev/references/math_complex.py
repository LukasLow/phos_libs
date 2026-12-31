"""Check every result and compare warm batches, or entire processes with --cold."""

import argparse
import cmath
import math
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path


BLOCKS = 10  # includes the warm-up block
REPEATS = 8
TOLERANCE = 5e-14


def reference_sum(count, operation):
    """Independent check of the selected workload, including the Go baseline."""
    total = 0.0
    for index in range(count):
        x = (index % 1024) / 512 - 1
        z = complex(x, 0.75)
        if operation == "combined":
            ratio = cmath.sin(z) / cmath.sqrt(z)
            angle = cmath.log(z)
            total += ratio.real + ratio.imag + angle.real + angle.imag
            continue
        if operation in ("scalar", "pair", "call", "checked"):
            result = z
        elif operation in ("divide", "reciprocal"):
            result = (x + 0.75) * (1.0 / 41.0)
        elif operation in ("mul", "raw", "compensated"):
            result = z * complex(1.125, x - 0.5)
        elif operation == "div":
            result = z / complex(1.125, x - 0.5)
        else:
            result = getattr(cmath, operation)(z)
        total += result.real + result.imag
    return total


def run_warm(binary, count, operation):
    command = [str(binary), str(count), operation, "warm"]
    if sys.platform not in ("darwin", "linux"):
        return subprocess.check_output(command, text=True), None
    # wait4 reports the peak for this specific child, including process startup.
    # A file keeps the output independent of pipe capacity while we wait.
    with tempfile.TemporaryFile(mode="w+") as output:
        actions = [(os.POSIX_SPAWN_DUP2, output.fileno(), 1)]
        pid = os.posix_spawn(command[0], command, os.environ, file_actions=actions)
        _, status, usage = os.wait4(pid, 0)
        code = os.waitstatus_to_exitcode(status)
        if code:
            raise subprocess.CalledProcessError(code, command)
        output.seek(0)
        rss_bytes = usage.ru_maxrss * (1024 if sys.platform == "linux" else 1)
        return output.read(), rss_bytes


def parse_blocks(output, count, reference, label):
    lines = output.splitlines()
    if len(lines) != BLOCKS * (1 + REPEATS):
        raise ValueError(f"{label}: expected {BLOCKS} blocks of {REPEATS} results")
    samples = []
    for block in range(BLOCKS):
        offset = block * (1 + REPEATS)
        number, nanos = map(int, lines[offset].split())
        if number != block or nanos < 0 or (count and nanos == 0):
            raise ValueError(f"{label}: invalid block {block}: {lines[offset]}")
        for repeat in range(REPEATS):
            result = float(lines[offset + 1 + repeat])
            if not math.isclose(result, reference, rel_tol=TOLERANCE):
                raise ValueError(
                    f"{label} block={block} repeat={repeat}: {result} != {reference}"
                )
        if block:
            samples.append(nanos / REPEATS / 1e6)
    return samples


def report(label, samples, rss=None):
    memory = "" if rss is None else f" peak_RSS={rss} B"
    print(f"{label} {statistics.median(samples):.6f} ms "
          f"[{min(samples):.6f}, {max(samples):.6f}]{memory}")


def cold_comparison(programs, count, operation, reference):
    samples = {name: [] for name in programs}
    order = list(programs)
    for run in range(BLOCKS):
        for name in order:
            start = time.perf_counter_ns()
            output = subprocess.check_output([programs[name], str(count), operation])
            elapsed = (time.perf_counter_ns() - start) / 1e6
            if not math.isclose(float(output), reference, rel_tol=TOLERANCE):
                raise ValueError((name, operation, count, run, output, reference))
            if run:
                samples[name].append(elapsed)
        order = order[1:] + order[:1]
    for label, series in samples.items():
        report(label, series)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--cold", action="store_true", help="include process startup")
    mode.add_argument("--costs", action="store_true", help="warm Legacy probes, DEV PROD")
    parser.add_argument("binaries", nargs="+", metavar="BINARY", type=Path,
                        help="DEV PROD GO [OLD_DEV OLD_PROD]")
    args = parser.parse_args()
    if args.costs:
        if len(args.binaries) != 2:
            parser.error("--costs expects DEV PROD")
        for operation in ("scalar", "pair", "call", "checked", "raw", "compensated",
                          "mul", "phase", "log", "divide", "reciprocal"):
            expected = reference_sum(65536, operation)
            print(f"{operation} n=65536 checksum={expected:.17g}")
            for label, path in zip(("dev", "prod"), args.binaries):
                output, rss = run_warm(path.resolve(), 65536, operation)
                samples = parse_blocks(output, 65536, expected, f"{label} {operation}")
                report(label, samples, rss)
        return
    if len(args.binaries) not in (3, 5):
        parser.error("expected DEV PROD GO [OLD_DEV OLD_PROD]")
    labels = ["dev", "prod", "Go", "old-dev", "old-prod"]
    programs = {label: path.resolve() for label, path in zip(labels, args.binaries)}
    cases = [(count, "combined") for count in (0, 4096, 65536)]
    cases.extend((65536, op) for op in ("sqrt", "log", "sin", "div", "mul"))
    print("Including startup" if args.cold else "Warm batches, ms per repetition")
    order = list(programs)
    for count, operation in cases:
        reference = float(subprocess.check_output([programs["Go"], str(count), operation]))
        expected = reference_sum(count, operation)
        if not math.isclose(reference, expected, rel_tol=TOLERANCE):
            raise ValueError(("Go", operation, count, reference, expected))
        print(f"{operation} n={count} checksum={reference:.17g}")
        if args.cold:
            cold_comparison(programs, count, operation, reference)
            continue
        for label in order:
            output, rss = run_warm(programs[label], count, operation)
            samples = parse_blocks(output, count, reference, f"{label} {operation} {count}")
            report(label, samples, rss)
        if operation in ("sqrt", "div"):
            output, rss = run_warm(programs["Go"], count, f"direct-{operation}")
            samples = parse_blocks(output, count, reference, f"Go direct {operation}")
            report("Go-direct", samples, rss)
        order = order[1:] + order[:1]


if __name__ == "__main__":
    main()
