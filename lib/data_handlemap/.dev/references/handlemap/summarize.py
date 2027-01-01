"""Check and summarize one or more logs, each containing complete runs."""

from collections import defaultdict
from pathlib import Path
from statistics import median, quantiles
import sys


def checksums(count, repeats, sample, variant):
    # Reuse advances each generation and value once per repetition. The
    # table persists between samples. The end-to-end loop starts afresh.
    operations = count * repeats
    offset = sample * repeats
    indices = operations * (count - 1) // 2
    yield "total", operations * (count + repeats - 1)
    if count:
        yield "keys", indices + (operations * (offset + 1) << 32)
        suffixes = {
            "F1": [""],
            "F2 go": ["", "_wrap", "_fn"],
            "F2 legacy": ["", "_wrap", "_direct", "_inline", "_direct_inline"],
        }[variant]
        for suffix in suffixes:
            yield "pack" + suffix, indices + (operations * (repeats + 1) << 31)
            yield "unpack" + suffix, indices + operations * (offset + 1)
        if variant != "F1":
            yield "check", operations // 4
            yield "valid", operations // 4
        yield "reuse", indices + operations * offset + operations * (repeats - 1) // 2


def summarize(path):
    times = defaultdict(list)
    storage = {}
    lines = iter(path.read_text().splitlines())
    runs = 0
    variant = None
    for first in lines:
        # Older logs begin directly with the empty-table storage report.
        mode = "F1" if first.startswith("storage ") else first
        if mode not in ("F1", "F2 legacy", "F2 go") or (variant and mode != variant):
            raise ValueError(f"{path}: inconsistent benchmark format {first}")
        variant = mode
        runs += 1
        for n, repeats in [(0, 65536), (128, 512), (16384, 4)]:
            header = first if variant == "F1" and n == 0 else next(lines)
            tag, count, growth, slots, keys = header.split()
            memory = int(growth), int(slots), int(keys)
            if (tag, int(count)) != ("storage", n) or storage.setdefault(n, memory) != memory:
                raise ValueError(f"{path}: inconsistent storage row {header}")
            expected = {
                (phase, sample): checksum
                for sample in range(8)
                for phase, checksum in checksums(n, repeats, sample, variant)
            }
            for _ in range(len(expected)):
                row = next(lines)
                phase, count, sample, checksum, ns = row.split()
                if int(count) != n or expected.pop((phase, int(sample)), None) != int(checksum):
                    raise ValueError(f"{path}: unexpected result {row}")
                if int(sample) != 0:  # sample zero warms each phase
                    times[n, phase].append(int(ns))
    if not runs:
        raise ValueError(f"{path}: no runs")
    print(path, variant, runs, "runs, checksums OK")
    for n, (growth, slots, keys) in storage.items():
        print(n, "growth", growth, "slots", slots, "keys", keys, "bytes", slots + keys)
    print("count phase samples min/q1/median/q3/max (ns)")
    for (n, phase), data in times.items():
        q1, _, q3 = quantiles(data, n=4, method="inclusive")
        print(n, phase, len(data), min(data), q1, median(data), q3, max(data))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: python3 summarize.py LOG [LOG ...]")
    for name in sys.argv[1:]:
        summarize(Path(name))
