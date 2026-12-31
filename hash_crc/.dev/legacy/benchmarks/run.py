#!/usr/bin/env python3
"""Offline comparison of the actual Prod-loaded Legacy rlib and Go CRC32."""
import argparse
import csv
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import zlib

HERE = Path(__file__).resolve().parent
SIZES = (0, 64, 4096, 1048576)


def exactly_one(path, glob):
    files = list(path.glob(glob))
    if len(files) != 1:
        raise RuntimeError(f"Expected one fresh artifact in {path}, got {files}")
    return files[0]


def build_legacy(work, name, stdlib, compiler, env):
    cache = work / f"cache-{name}"
    proc_env = env | {"LEGACY_CACHE": str(cache), "LEGACY_STDLIB": str(stdlib)}
    probe = work / f"probe-{name}"
    subprocess.run(
        [compiler, "build", "probe.hl", "-p", "prod", "-o", str(probe)],
        cwd=work, env=proc_env, check=True,
    )
    output = subprocess.check_output([str(probe)], cwd=work, text=True)
    if output != "3421780262\n3421780262\n":
        raise RuntimeError(f"{name} produced incorrect Legacy probe output: {output}")
    library = exactly_one(cache / "std/pkgs/checksum", "lib*.rlib")
    runtime = exactly_one(cache / "std/runtime", "lib*.rlib")
    executable = work / name
    # Link the EXACT library selected by the real Legacy Prod build. Do not
    # recompile generated stdlib code with different optimization flags.
    subprocess.run([
        "rustc", "--edition=2024", "-C", "opt-level=3",
        "-C", "overflow-checks=yes",
        *(["--cfg", "portable"] if name == "portable" else []),
        "--extern", f"legacy_std_checksum={library}",
        "-L", f"dependency={runtime.parent}", "-o", str(executable),
        str(HERE / "benchmark.rs"),
    ], env=env, check=True)
    subprocess.run(["size", str(executable)], check=True)
    return executable


def run(args, work):
    env = os.environ | {"GOMAXPROCS": "1", "GOGC": "off", "GOTOOLCHAIN": "local"}
    prefix = ["taskset", "-c", str(args.cpu)] if args.cpu is not None else []
    (work / "legacy.toml").write_text('name = "checksum_bench"\n', encoding="utf-8")
    shutil.copyfile(HERE / "probe.hl.txt", work / "probe.hl")
    variants = {"before": build_legacy(work, "before", args.baseline_stdlib, args.compiler, env)}
    for name in ("portable", "dispatch"):
        variants[name] = build_legacy(work, name, args.candidate_stdlib, args.compiler, env)
    go_reference = work / "go-reference"
    subprocess.run(
        ["go", "build", "-trimpath", "-o", str(go_reference), str(HERE / "benchmark.go")],
        env=env, check=True,
    )
    variants["go-reference"] = go_reference
    samples = []
    names = list(variants)
    for size in SIZES:
        data = work / f"data-{size}"
        # Deterministic non-secret bytes, generated before measurements.
        data.write_bytes(bytes((i * 73 + 19 ^ (i >> 8)) & 255 for i in range(size)))
        expected = zlib.crc32(data.read_bytes())

        def invoke(name, reps):
            fields = list(map(int, subprocess.check_output(
                prefix + [str(variants[name]), str(data), str(reps)],
                env=env, text=True,
            ).split()))
            if len(fields) != 6 or fields[0] != expected or fields[1] != reps:
                raise RuntimeError(f"CRC mismatch or invalid benchmark: {name} {fields}")
            return fields

        reps = {}
        for name in names:
            count = 1 if size == 1048576 else (64 if size == 4096 else 1024)
            while True:
                result = invoke(name, count)
                if result[2] >= 20_000_000:
                    break
                count *= 10
            reps[name] = max(1, round(args.target_ms * 1_000_000 * count / result[2]))
        for repeat in range(args.samples):
            order = names[repeat % len(names):] + names[:repeat % len(names)]
            for name in order:
                crc, n, elapsed, allocs, bytes_, rss = invoke(name, reps[name])
                samples.append(dict(
                    size=size, variant=name, run=repeat + 1, crc=crc,
                    reps=n, ns=elapsed, allocs=allocs, alloc_bytes=bytes_, rss_kib=rss,
                ))
        print(f"{size} bytes, CRC {expected}", flush=True)
        for name in names:
            rows = [r for r in samples if r["size"] == size and r["variant"] == name]
            lat = [r["ns"] / r["reps"] for r in rows]
            speed = [size * 1e9 / t / 1_048_576 for t in lat]
            print(name, "reps", reps[name],
                  "ns/op med/min/max", *(round(x, 2) for x in (statistics.median(lat), min(lat), max(lat))),
                  "MiB/s med/min/max", *(round(x, 2) for x in (statistics.median(speed), min(speed), max(speed))),
                  "max allocs/op", max(r["allocs"] / r["reps"] for r in rows),
                  "max B/op", max(r["alloc_bytes"] / r["reps"] for r in rows),
                  "RSS KiB min/max", min(r["rss_kib"] for r in rows), max(r["rss_kib"] for r in rows),
                  flush=True)
    with args.output.open("w", newline="", encoding="utf-8") as file:
        writer = csv.DictWriter(file, fieldnames=list(samples[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(samples)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, required=True)
    parser.add_argument("--baseline-stdlib", type=Path, required=True)
    parser.add_argument("--candidate-stdlib", type=Path, required=True)
    parser.add_argument("--cpu", type=int, help="Optional Linux taskset CPU")
    parser.add_argument("--samples", type=int, default=7)
    parser.add_argument("--target-ms", type=int, default=250)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.samples < 1 or args.target_ms < 1:
        parser.error("samples and target-ms must be positive")
    args.compiler = str(args.compiler.resolve(strict=True))
    args.baseline_stdlib = args.baseline_stdlib.resolve(strict=True)
    args.candidate_stdlib = args.candidate_stdlib.resolve(strict=True)
    args.output = args.output.resolve()
    for cmd in ([args.compiler, "--version"], ["rustc", "--version"], ["go", "version"]):
        subprocess.run(cmd, check=True)
    with tempfile.TemporaryDirectory(prefix="legacy-crc32-bench-") as directory:
        run(args, Path(directory))


if __name__ == "__main__":
    main()
