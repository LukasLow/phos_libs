"""Measure build costs separately from repeated exact-name lookups."""
from pathlib import Path
import argparse
import fcntl
import os
import statistics
import subprocess

root = Path("target/os-reads").resolve()


def sample(profile, mode, runs, env, keys, count=False):
    name = "count_reads" if count and profile != "go" else "reads"
    cmd = [root / f"{name}-{profile}", mode, str(runs)]
    if profile == "go":
        cmd.append("count" if count else "time")
    result = subprocess.run(cmd + keys, env=env, capture_output=True, timeout=5, check=True)
    total, elapsed = map(int, result.stdout.split())
    expected = len(env) if mode == "build" else sum(
        len(env[key].encode()) + 1 for key in keys if key in env
    )
    if total != expected * runs:
        raise ValueError((profile, mode, len(env), total, expected * runs))
    if count:
        calls, size = map(int, result.stderr.split())
        if mode in ("linear", "sorted", "reuse") and profile != "go" and (calls or size):
            raise ValueError("unexpected allocation during a borrowed lookup")
        return calls, size
    if result.stderr:
        raise ValueError(result.stderr)
    return elapsed / runs


def cases(size):
    first = ["K0000"]
    last = [f"K{max(size - 1, 0):04}"]
    mixed = [f"K{(i * 37) % max(size, 1):04}" if i % 8 else "K9999" for i in range(64)]
    yield "build", [], ["build"]
    yield "first", first, ["linear", "sorted"]
    yield "late", last, ["linear", "sorted", "direct", "fresh"] + (["reuse"] if size else [])
    yield "mixed", mixed, ["linear", "sorted", "direct", "fresh"]
    if size >= 32:
        yield "batch", mixed * 8, ["direct", "fresh"]
    if size == 1024:
        yield "many", mixed * 32, ["direct", "fresh"]


def measure(size, profile):
    # Vary lengths, keep the lexicographically last key last in the process too.
    order = [(i * 37) % size for i in range(size)]
    if size:
        order.remove(size - 1)
        order.append(size - 1)
    env = {f"K{i:04}": "ä=😀" + "v" * (i % 23) for i in order}
    for case, keys, modes in cases(size):
        if profile == "go":
            modes = [m for m in modes if m not in ("linear", "reuse")]
        times = {m: [] for m in modes}
        runs = {}
        for mode in modes:
            trial = sample(profile, mode, 32, env, keys)
            runs[mode] = max(3, min(500000, int(2500000 / max(1, trial))))
        for repeat in range(7):
            for mode in modes[::(-1 if repeat % 2 else 1)]:
                times[mode].append(sample(profile, mode, runs[mode], env, keys))
        for mode in modes:
            alloc = sample(profile, mode, 1, env, keys, count=True)
            data = times[mode]
            print(size, profile, case, mode, runs[mode],
                  *(round(x, 1) for x in (statistics.median(data), min(data), max(data))),
                  *alloc, flush=True)


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--lock", type=Path, default=root / "bench.lock")
with parser.parse_args().lock.open("a") as lock:
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        raise SystemExit("Benchmark lock busy, no timing collected")
    print("System load", os.getloadavg(), "CPUs", os.cpu_count())
    print("size profile case mode repetitions median_ns min_ns max_ns calls bytes")
    for size in (0, 4, 16, 32, 1024):
        for profile in ("dev", "prod", "go"):
            measure(size, profile)
    print("System load", os.getloadavg())
