"""Repeat matched cases with warm-up and alternating order. Run from legacy/."""
from pathlib import Path
import statistics
import subprocess
import time

root = Path("target/os-study").resolve()
programs = {"go": (root / "go-snapshot",) * 2, "go-copy": (root / "go-snapshot",) * 2}
for version in ("before", "after"):
    for profile in ("dev", "prod"):
        folder = root / version
        programs[f"{version}-{profile}"] = (folder / f"snapshot-{profile}", folder / f"count-{profile}")


def check(label, operation, runs, env, count=False):
    program = programs[label][int(count)]
    args = [program, str(runs), operation]
    if label.startswith("go"):
        args.append("copy" if label == "go-copy" else "shared")
        if count:
            args.append("count")
    begin = time.perf_counter_ns()
    result = subprocess.run(args, env=env, capture_output=True, check=True, timeout=15)
    elapsed = time.perf_counter_ns() - begin
    if operation != "snapshot":
        key = "K0000" if operation == "lookup" else "END_KEY"
        expected = f"{runs if key in env else 0}\n{env.get(key, '')}\n"
    else:
        expected = f"{runs * len(env)}\n" + "".join(f"{key} {env[key]}\n" for key in sorted(env))
    if result.stdout != expected.encode():
        raise ValueError(f"{program} returned a different {operation} result")
    if count:
        calls, size = map(int, result.stderr.split())
        return calls, size
    if result.stderr:
        raise ValueError(result.stderr)
    return elapsed / runs


def measure(operation, size, runs):
    env = {f"K{(i * 37) % size:04}": f"v{i:04} ä=😀" for i in range(size)}
    if operation == "late":
        env.popitem()
        env["END_KEY"] = env["K0000"]
    times = {key: [] for key in programs}
    for repeat in range(8):
        for key in list(programs)[::(-1 if repeat % 2 else 1)]:
            elapsed = check(key, operation, runs, env)
            if repeat:
                times[key].append(elapsed)
    for key, samples in times.items():
        counts = [check(key, operation, 1, env, count=True) for _ in range(3)]
        print(operation, size, key, "ns/op median [min max]",
              round(statistics.median(samples)), round(min(samples)), round(max(samples)),
              "calls/bytes", counts[0] if len(set(counts)) == 1 else counts, flush=True)


for size, runs in [(0, 1000000), (32, 15000), (1024, 500)]:
    measure("snapshot", size, runs)
    measure("lookup", size, 500000)
    if size:
        measure("late", size, 250000 if size == 32 else 100000)
