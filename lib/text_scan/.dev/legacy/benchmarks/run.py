#!/usr/bin/env python3
"""Offline exact stdlib scan rlib versus sequential Go UTF-8 comparison."""
import argparse
import csv
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
PATTERNS = {"ascii": "abc\r\n\tz\n", "unicode": "aé中😀e\u0301\r\n\t"}
FIELDS = ["reps", "ns", "allocs", "reallocs", "alloc_bytes", "rss_kib", "hash",
          "points", "byte_offset", "line", "column", "capacity", "init_allocs",
          "init_reallocs", "init_requested_bytes", "same_pointer"]


def exactly_one(path, glob):
    files = list(path.glob(glob))
    if len(files) != 1:
        raise RuntimeError(f"Expected one fresh artifact in {path}, got {files}")
    return files[0]


def build_legacy(work, profile, args, env):
    cache = work / f"cache-{profile}"
    probe = work / f"probe-{profile}"
    subprocess.run(
        [args.compiler, "build", "probe.hl", "-p", profile, "-o", str(probe)],
        cwd=work, env=env | {"LEGACY_CACHE": str(cache),
                            "LEGACY_STDLIB": str(args.stdlib)}, check=True,
    )
    expected = ("Some(228)\nOk(228)\nOk(13)\nOk(10)\nOk(128512)\n"
                "Position { byte_offset: 8, line: 2, column: 2 }\nNone\n")
    assert subprocess.check_output([str(probe)], cwd=work, text=True) == expected
    library = exactly_one(cache / "std/pkgs/scan", "lib*.rlib")
    runtime = exactly_one(cache / "std/runtime", "lib*.rlib")
    binary = work / f"legacy-scan-{profile}"
    subprocess.run([
        "rustc", "--edition=2024", "-C", "opt-level=3", "-C", "overflow-checks=yes",
        "--extern", f"legacy_std_scan={library}", "-L", f"dependency={runtime.parent}",
        "-o", str(binary), str(HERE / "benchmark.rs"),
    ], env=env, check=True)
    return binary


def run(args, work):
    env = os.environ | {"GOMAXPROCS": "1", "GOGC": "100", "GOTOOLCHAIN": "local"}
    prefix = ["taskset", "-c", str(args.cpu)] if args.cpu is not None else []
    (work / "legacy.toml").write_text('name = "scan_bench"\n', encoding="utf-8")
    shutil.copyfile(HERE / "probe.hl.txt", work / "probe.hl")
    dev = build_legacy(work, "dev", args, env)
    prod = build_legacy(work, "prod", args, env)
    go = work / "go-reference"
    subprocess.run(["go", "build", "-trimpath", "-o", str(go), str(HERE / "benchmark.go")],
                   env=env, check=True)
    binaries = {"legacy-scan": prod, "go-reference": go, "legacy-dev": dev}
    names = ["legacy-scan", "go-reference"]
    rows = []
    for fixture, pattern in PATTERNS.items():
        data = work / fixture
        encoded = pattern.encode()
        assert 1048576 % len(encoded) == 0
        data.write_bytes(encoded * (1048576 // len(encoded)))
        expected = None

        def invoke(var, mode, reps):
            raw = subprocess.check_output(
                prefix + [str(binaries[var]), mode, str(data), str(reps)], env=env, text=True
            )
            fields = list(map(int, raw.split()))
            assert len(fields) == len(FIELDS) and fields[0] == reps
            record = dict(zip(FIELDS, fields))
            if var.startswith("legacy"):
                assert record["same_pointer"] == 1
                if mode != "init":
                    assert record["allocs"] == record["reallocs"] == record["alloc_bytes"] == 0
            return record

        witness = invoke("legacy-dev", "peekread", 1)
        expected = tuple(witness[k] for k in ("hash", "points", "byte_offset", "line", "column"))
        for mode in ("init", "read", "peekread"):
            reps = {}
            for var in names:
                n = 1
                while True:
                    r = invoke(var, mode, n)
                    assert tuple(r[k] for k in ("hash", "points", "byte_offset", "line", "column")) == expected
                    if r["ns"] >= 20_000_000:
                        break
                    n *= 10
                reps[var] = max(1, round(args.target_ms * 1_000_000 * n / r["ns"]))
            for repeat in range(args.samples):
                for var in names[repeat % 2:] + names[:repeat % 2]:
                    r = invoke(var, mode, reps[var])
                    assert tuple(r[k] for k in ("hash", "points", "byte_offset", "line", "column")) == expected
                    rows.append(dict(fixture=fixture, mode=mode, variant=var, run=repeat + 1, **r))
            for var in names:
                group = [r for r in rows if r["fixture"] == fixture and r["mode"] == mode and r["variant"] == var]
                latency = [r["ns"] / r["reps"] for r in group]
                print(fixture, mode, var, "ns/op med/min/max", *(round(x, 2) for x in
                      (statistics.median(latency), min(latency), max(latency))),
                      "allocs/op", max(r["allocs"] / r["reps"] for r in group),
                      "B/op", max(r["alloc_bytes"] / r["reps"] for r in group), flush=True)
    with args.output.open("w", newline="", encoding="utf-8") as file:
        writer = csv.DictWriter(file, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, required=True)
    parser.add_argument("--stdlib", type=Path, required=True)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--samples", type=int, default=5)
    parser.add_argument("--target-ms", type=int, default=100)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.samples < 1 or args.target_ms < 1:
        parser.error("samples and target-ms must be positive")
    args.compiler = str(args.compiler.resolve(strict=True))
    args.stdlib = args.stdlib.resolve(strict=True)
    args.output = args.output.resolve()
    for cmd in ([args.compiler, "--version"], ["rustc", "--version"], ["go", "version"]):
        subprocess.run(cmd, check=True)
    with tempfile.TemporaryDirectory(prefix="legacy-scan-bench-") as directory:
        run(args, Path(directory))


if __name__ == "__main__":
    main()
