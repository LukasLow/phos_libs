"""From legacy/: python3 benchmarks/stats/compare.py /absolute/path/to/legacy"""
from collections import defaultdict
import math
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

SOURCE = Path(__file__).resolve().parent
REVISION = "e8a52848b51df3943f55f21e5e7a565b92dfadf2"
WINDOWS = "3bd5420f88b289b618d07a806aa4b2d6ea3ad562"
BASE = "26499daaa7700a8771f503ef39dd82e6aeb55940"


def build(root, cli, label, profile, revision):
    cache = root / label
    env = dict(os.environ, LEGACY_CACHE=str(cache))
    env.pop("LEGACY_STDLIB", None)
    flags = []
    if label.startswith("previous"):
        env["LEGACY_STDLIB"] = str(root / "stdlib")
        flags = ["--cfg", "previous"]
    if revision:
        flags = ["--cfg", "revision"]
    subprocess.run([cli, "build", "main.hl", "-p", profile], check=True, cwd=root, env=env,
                   stdout=subprocess.DEVNULL)
    lib, = (cache / "std/pkgs/stats").glob("lib*.rlib")
    command = ["rustc", "--edition", "2024", "-O", *flags, SOURCE / "compare.rs",
               "--extern", f"legacy_std_stats={lib}", "-o", root / (label + ".bin")]
    for path in ["runtime", "pkgs/core", "pkgs/math"]:
        command.extend(["-L", "dependency=" + str(cache / "std" / path)])
    subprocess.run(command, check=True)


def run(root, cli, mode):
    revision = mode != "original"
    baseline = {"original": BASE, "revision": REVISION, "windows": WINDOWS}[mode]
    (root / "legacy.toml").write_text('name = "stats_probe"\n')
    (root / "main.hl").write_text("import stats\ndef main():\n    print(stats:summarize([1.0]))\n")
    # Use the original PR sources without switching the caller's worktree.
    archive = subprocess.check_output(
        ["git", "archive", baseline, "stdlib"], cwd=SOURCE.parents[2],
        env=dict(os.environ, GIT_NO_LAZY_FETCH="1", GIT_TERMINAL_PROMPT="0"))
    subprocess.run(["tar", "-xf", "-"], cwd=root, input=archive, check=True)
    subprocess.run(["go", "build", "-o", root / "go.bin", SOURCE / "compare.go"], check=True)
    labels = ["go", "dev", "prod", "previous-dev", "previous-prod"]
    for label in labels[1:]:
        build(root, cli, label, label.split("-")[-1], revision)
    times = defaultdict(list)
    memory = {}
    reference = {}
    for label in labels:
        rows = subprocess.check_output([root / (label + ".bin"), mode, label], text=True)
        for row in rows.splitlines():
            op, size, reps, elapsed, calls, allocated, digest = row.split()
            key = (op, size)
            if label == "go":
                reference[key] = float(digest)
            assert math.isclose(float(digest), reference[key], rel_tol=2e-12, abs_tol=1e-15), row
            times[key, label].append(int(elapsed) / int(reps))
            memory[key, label] = f"{float(calls):g}/{float(allocated):g}"
    assert len(reference) == {"original": 40, "revision": 10, "windows": 11}[mode]
    print("| operation | n | " + " | ".join(labels) + " |")
    print("|---|---:|" + "---:|" * len(labels))
    for key in reference:
        fields = []
        for label in labels:
            if not revision and label.startswith("previous") and key[0] not in ("batch", "online"):
                fields.append("–")
                continue
            values = times[key, label]
            assert len(values) == 7
            fields.append(f"{statistics.median(values):.1f} [{min(values):.1f}, {max(values):.1f}] "
                          + memory[key, label])
        print("| " + " | ".join([*key, *fields]) + " |")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        mode = sys.argv[2].removeprefix("--") if len(sys.argv) > 2 else "original"
        run(Path(directory), Path(sys.argv[1]).resolve(), mode)
