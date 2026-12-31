"""Run with the CLI path and optionally an earlier stdlib directory on macOS/Linux."""
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time


def measure(binary, args, loops):
    with tempfile.TemporaryFile() as output:
        redirect = [(os.POSIX_SPAWN_DUP2, output.fileno(), 1)]
        before = time.perf_counter_ns()
        pid = os.posix_spawn(binary, [binary, *args], os.environ, file_actions=redirect)
        _, status, usage = os.wait4(pid, 0)
        elapsed = (time.perf_counter_ns() - before) / 1e6
        if status:
            raise RuntimeError(f"{binary} exited with status {status}")
        output.seek(0)
        if loops:
            checksum, timings = output.read().splitlines()
            offset, intersect, cursor = map(int, timings.split())
            return checksum, (offset / 1e6, intersect / 1e6, cursor / 1e6)
        rss = usage.ru_maxrss / (1024 if sys.platform == "darwin" else 1)
        return output.read(), (elapsed, rss)


def report(samples, loops):
    for key, values in samples.items():
        columns = list(zip(*values))
        memory = "" if loops else f", peak RSS {max(columns.pop()):.0f} KiB"
        stats = [f"{statistics.median(v):.2f} [{min(v):.2f}, {max(v):.2f}]" for v in columns]
        print(f"{key}: {', '.join(stats)}{memory}")


def benchmark(root, cli, previous, loops):
    source = Path(__file__).resolve().parent
    stem = "ranges_loops" if loops else "ranges"
    (root / "phos.toml").write_text('name = "ranges_probe"\n')
    packages = Path(__file__).resolve().parents[3]
    for package in ["data_ranges", "prim_core"]:
        subprocess.run([cli, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
    (root / "main.phos").write_bytes((source / f"{stem}.phos").read_bytes())
    env = dict(os.environ, PHOS_HOME=str(root / "cache"))
    env.pop("PHOS_STDLIB", None)
    binaries = ["go", "dev", "prod"]
    if previous:
        binaries.append("previous")
    for key in binaries[1:]:
        profile = "dev" if key == "dev" else "prod"
        build_env = dict(env, PHOS_STDLIB=previous) if key == "previous" else env
        subprocess.run([cli, "build", "main.phos", "-p", profile, "-o", f"./{key}"],
                       cwd=root, env=build_env, check=True)
    subprocess.run(["go", "build", "-o", root / "go", source / f"{stem}.go",
                    source / "ranges_interval.go"], check=True)

    print("offset, intersect, cursor (ms)" if loops else "application (ms)")
    for mode, name in enumerate(["empty", "ordinary", "full"]):
        args = ["x"] * mode
        expected, _ = measure(str(root / "go"), args, loops)
        samples = {key: [] for key in binaries}
        for iteration in range(12):  # Three warmups, then nine rotating rounds.
            shift = iteration % len(binaries)
            for key in binaries[shift:] + binaries[:shift]:
                result, metrics = measure(str(root / key), args, loops)
                if result != expected:
                    raise ValueError(f"{name} {key}: {result!r} != {expected!r}")
                if iteration >= 3:
                    samples[key].append(metrics)
        print(name, expected.decode().strip())
        report(samples, loops)


if __name__ == "__main__":
    previous = Path(sys.argv[2]).resolve() if len(sys.argv) > 2 else None
    for loops in (False, True):
        with tempfile.TemporaryDirectory() as directory:
            benchmark(Path(directory), Path(sys.argv[1]).resolve(), previous, loops)
