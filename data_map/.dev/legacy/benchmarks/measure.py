"""Compare a local baseline with the working tree from a legacy legacy/ directory."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("compiler", help="Path to the legacy compiler")
parser.add_argument("--base", required=True, help="Local Git revision for the baseline")
parser.add_argument("--overlays", action="store_true")
args = parser.parse_args()
HERE = Path(__file__).resolve().parents[2] / "benchmarks"
ROOT = Path.cwd().parent
SOURCE = Path.cwd() / "benchmarks/map/main.hl"
if not SOURCE.is_file() or not (ROOT / "stdlib").is_dir():
    parser.error("run from the legacy/ directory of a local legacy checkout")
OVERLAYS = args.overlays
BASE = subprocess.check_output(
    ["git", "rev-parse", "--verify", "--end-of-options", args.base + "^{commit}"],
    cwd=ROOT, text=True,
).strip()
os.environ["GOMAXPROCS"] = "1"


def build(folder, revision, stdlib):
    cache = folder / revision
    env = dict(os.environ, LEGACY_CACHE=str(cache), LEGACY_STDLIB=str(stdlib))
    subprocess.run([args.compiler, "build", SOURCE, "-p", "prod"],
                   check=True, env=env)
    lib, = cache.glob("std/pkgs/map/liblegacy_std_map-*.rlib")
    for mode in ("prod", "mem"):
        flags = ["--cfg", "memory"] if mode == "mem" else []
        if revision == "after" or OVERLAYS:
            flags.extend(["--cfg", "current"])
        subprocess.run(["rustc", "--edition=2021", "-O", HERE / "workload.rs",
                        "--extern", f"map={lib}", "-L", str(cache / "std/runtime"),
                        *flags, "-o", cache / mode], check=True)


def sample(program, mode, size, repeats, expected):
    args = [program, mode, str(size), str(repeats)]
    # wait4 gives the high-water mark of this one process, not all prior children.
    with subprocess.Popen(args, stdout=subprocess.PIPE, text=True) as child:
        result = child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise subprocess.CalledProcessError(child.returncode, args)
    peak_kib = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
    checksum, *rows = result.splitlines()
    if int(checksum) != expected:
        raise ValueError(f"{program} {mode} {size} returned {checksum}, want {expected}")
    costs = {}
    for row in rows:
        stage, nanos, count, allocated = row.split()
        costs[stage] = int(nanos), int(count), int(allocated)
    return costs, peak_kib


def measure(folder, size, repeats, shape=None):
    before = [("before", name) for name in ("dense", "overlay")]
    after = [("after", name) for name in ("dense", "overlay", "fused", "tree", "legacy")]
    cases = before + [("go", "symbols"), ("go", "overlay")] + after
    costs = {}
    peak = {}
    overlay_sum = sum(-i - 1 if i % 4 == 0 else i for i in range(size))
    symbol_sum = 3 * sum(range(size))
    if shape:
        cases = [("before", "fused"), ("after", "fused"), ("after", "overlay"),
                 ("go", "overlay"), ("go", "ordered")]
        # Oracle uses a separate ordinary mapping, never an implementation's sum.
        expected = dict(enumerate(range(size)))
        if shape == "replace":
            expected.update({i: -i - 1 for i in range(0, size, 4)})
        elif shape == "one":
            expected[size] = -size - 1
        elif shape == "sparse":
            for j, i in enumerate(range(0, size, 256)):
                expected[i] = -i - 1
                expected[size + j] = -size - j - 1
        elif shape == "disjoint":
            expected.update({i: -i - 1 for i in range(size, 2 * size)})
        overlay_sum = sum(expected.values())
    for revision in ([] if shape else ["before", "after"]):
        counts = subprocess.check_output(
            [folder / revision / "prod", "chains", str(size), "1"], text=True
        )
        print("# size revision collisions max_depth lookup_comparisons", size, revision, counts.strip())
    for iteration in range(9):
        for revision, mode in (cases if iteration % 2 == 0 else reversed(cases)):
            overlay = mode in ("overlay", "fused", "ordered")
            job = f"{mode}/{shape}" if shape else mode
            expected = overlay_sum if overlay else symbol_sum
            directory = folder / revision
            program = directory if revision == "go" else directory / "prod"
            timed, rss = sample(program, job, size, repeats, expected)
            peak.setdefault((revision, job), []).append(rss)
            if revision == "go":
                mem = timed
            else:
                mem, _ = sample(directory / "mem", job, size, 1, expected)
            stages = ["build"]
            if overlay:
                stages.append("changes")
                if mode == "overlay":
                    stages.extend(["clone", "merge"])
                stages.extend(["materialize", "remove"])
            else:
                stages.append("lookup")
            for stage in stages + ["total"]:
                key = (revision, job, stage)
                costs.setdefault(key, []).append((timed[stage][0], *mem[stage][1:]))
    for key, samples in costs.items():
        times, counts, sizes = map(sorted, zip(*samples))
        rss = sorted(peak[key[:2]])[4] if key[2] == "total" else "-"
        print(size, *key, times[4], times[2], times[6], counts[4], sizes[4], rss, flush=True)


with tempfile.TemporaryDirectory() as work:
    folder = Path(work)
    # Read the baseline without checking it out or changing any Git ref.
    archive = subprocess.check_output(["git", "archive", BASE, "stdlib"], cwd=ROOT)
    subprocess.run(["tar", "-xf", "-", "-C", folder], input=archive, check=True)
    build(folder, "before", folder / "stdlib")
    build(folder, "after", ROOT / "stdlib")
    subprocess.run(["go", "build", "-o", folder / "go", HERE / "benchmark.go",
                    HERE / "ordered.go"], check=True)
    print("size revision case stage median_ns q1_ns q3_ns allocations bytes peak_rss_KiB")
    if OVERLAYS:
        for n, rounds in [(512, 64), (32768, 3)]:
            for shape in ["replace", "one", "sparse", "disjoint"]:
                measure(folder, n, rounds, shape)
    else:
        for n, rounds in [(0, 10000), (512, 96), (32768, 6)]:
            measure(folder, n, rounds)
