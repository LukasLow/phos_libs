#!/usr/bin/env python3
"""Offline Go strict Base64 comparison, allocation identity and throughput."""
import argparse
import csv
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
SIZES = (0, 1, 2, 3, 1048576, 1048577, 1048578)
ALPHABET = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
# Go Strict still ignores CR and LF; Legacy requires the original input
# itself to be canonical, including its length and alphabet.
DIFFERENCES = {
    "crlf_tail", "crlf_inside", "crlf_after_group", "lf_after_group",
    "only_crlf", "crlf_inside_padding",
}
FIELDNAMES = [
    "reps", "ns", "allocs", "alloc_bytes", "reallocs", "rss_kib",
    "out_len", "out_capacity", "witness_allocs", "witness_reallocs",
    "witness_bytes", "witness_same_ptr",
]


def table_trial(stdlib):
    # Recreate the optional alternative in a separate stdlib copy. It is
    # not imported by the actual library and does not change validation.
    root = stdlib / "encoding"
    path = root / "base64_encode.hl"
    source = path.read_text(encoding="utf-8")
    start = source.index("def base64_symbol(")
    end = source.index("# Der fertige ASCII-Puffer", start)
    replacement = """def base64_symbol(value U8) -> U8:
    return match value:
"""
    replacement += "".join(f"        {i}: {b}\n" for i, b in enumerate(ALPHABET[:-1]))
    replacement += f"        _: {ALPHABET[-1]}\n\n"
    path.write_text(source[:start] + replacement + source[end:], encoding="utf-8")
    path = root / "base64_decode.hl"
    source = path.read_text(encoding="utf-8")
    start = source.index("def!rs base64_value(")
    end = source.index("def!rs encoded_byte(", start)
    replacement = """def base64_value(symbol Int, offset Int) -> Result[U8, Base64Err]:
    if symbol == 61:
        return Err(Base64Err.InvalidPadding(offset))
    value U8 := match symbol:
"""
    replacement += "".join(f"        {b}: {i}\n" for i, b in enumerate(ALPHABET))
    replacement += """        _: 255
    if value == 255:
        return Err(Base64Err.InvalidCharacter(offset))
    return value

"""
    path.write_text(source[:start] + replacement + source[end:], encoding="utf-8")


def exactly_one(path, glob):
    files = list(path.glob(glob))
    if len(files) != 1:
        raise RuntimeError(f"Expected one fresh artifact in {path}, got {files}")
    return files[0]


def build_legacy(work, name, stdlib, compiler, env):
    probe = work / f"probe-{name}"
    for profile in ("dev", "prod"):
        # Keep distinct profile caches so the measured rlib is explicitly
        # the one from the last (Prod) build, never a Dev artifact.
        cache = work / f"cache-{name}-{profile}"
        proc_env = env | {"LEGACY_CACHE": str(cache), "LEGACY_STDLIB": str(stdlib)}
        subprocess.run(
            [compiler, "build", "probe.hl", "-p", profile, "-o", str(probe)],
            cwd=work, env=proc_env, check=True,
        )
        output = subprocess.check_output([str(probe)], cwd=work, text=True)
        if output != 'Ok("Zm9v")\nOk([102, 111, 111])\nErr(NonZeroRestBits(1))\n':
            raise RuntimeError(f"{name} {profile}: wrong Legacy probe output: {output}")
    library = exactly_one(cache / "std/pkgs/encoding", "lib*.rlib")
    runtime = exactly_one(cache / "std/runtime", "lib*.rlib")
    executable = work / name
    # Link the same rlib used by Legacy's Prod build; no alternate
    # optimization flags or manually translated algorithm for the rlib.
    subprocess.run([
        "rustc", "--edition=2024", "-C", "opt-level=3",
        "-C", "overflow-checks=yes",
        "--extern", f"legacy_std_encoding={library}",
        "-L", f"dependency={runtime.parent}", "-o", str(executable),
        str(HERE / "benchmark.rs"),
    ], env=env, check=True)
    subprocess.run(["size", str(executable)], check=True)
    return executable


def write_csv(path, rows):
    with path.open("w", newline="", encoding="utf-8") as file:
        writer = csv.DictWriter(file, fieldnames=list(rows[0]), lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def run(args, work):
    env = os.environ | {"GOMAXPROCS": "1", "GOGC": "100", "GOTOOLCHAIN": "local"}
    prefix = ["taskset", "-c", str(args.cpu)] if args.cpu is not None else []
    (work / "legacy.toml").write_text('name = "encoding_bench"\n', encoding="utf-8")
    shutil.copyfile(HERE / "probe.hl.txt", work / "probe.hl")

    before = build_legacy(work, "before", args.stdlib, args.compiler, env)
    trial_stdlib = work / "trial-stdlib"
    shutil.copytree(args.stdlib, trial_stdlib)
    table_trial(trial_stdlib)
    table = build_legacy(work, "table", trial_stdlib, args.compiler, env)
    go_reference = work / "go-reference"
    subprocess.run(
        ["go", "build", "-trimpath", "-o", str(go_reference), str(HERE / "benchmark.go")],
        env=env, check=True,
    )
    variants = {"before": before, "table": table, "go-reference": go_reference}

    def cases(executable):
        lines = subprocess.check_output(
            [str(executable), "cases", str(HERE / "cases.csv")], env=env, text=True
        ).splitlines()
        return dict((key, (status, result)) for key, status, result in
                    (line.split("\t") for line in lines))

    actual = cases(before)
    assert cases(table) == actual, "trial changed Base64 semantics"
    go_cases = cases(go_reference)
    rows = []
    for line in (HERE / "cases.csv").read_text(encoding="utf-8").splitlines():
        key, input_hex = line.split(",")
        legacy_status, legacy_result = actual[key]
        go_status, go_result = go_cases[key]
        if key in DIFFERENCES:
            assert legacy_status == "err" and go_status == "ok", key
        else:
            assert legacy_status == go_status, key
            if legacy_status == "ok":
                assert legacy_result == go_result, key
        rows.append(dict(case=key, input_hex=input_hex, legacy_status=legacy_status,
                         legacy_result_or_error=legacy_result, go_status=go_status,
                         go_partial_or_result_hex=go_result))
    write_csv(args.output / "reference-cases.csv", rows)

    fixture_paths = {}
    for raw_size in SIZES:
        raw = work / f"data-{raw_size}"
        raw.write_bytes(bytes((i * 73 + 19 ^ (i >> 8)) & 255 for i in range(raw_size)))
        encoded = work / f"data-{raw_size}.b64"
        encoded.write_bytes(subprocess.check_output(
            [str(go_reference), "reference", str(raw)], env=env
        ))
        fixture_paths[raw_size] = (raw, encoded)

    def invoke(variant, direction, size, reps):
        raw, encoded = fixture_paths[size]
        fields = list(map(int, subprocess.check_output(
            prefix + [str(variants[variant]), direction, str(raw), str(encoded), str(reps)],
            env=env, text=True,
        ).split()))
        if len(fields) != len(FIELDNAMES):
            raise RuntimeError(f"Unexpected output: {fields}")
        record = dict(zip(FIELDNAMES, fields))
        out_len = encoded.stat().st_size if direction == "encode" else size
        assert record["reps"] == reps and record["out_len"] == out_len
        if variant != "go-reference":
            if size == 0:
                assert record["allocs"] == record["alloc_bytes"] == 0
            else:
                assert record["allocs"] == reps and record["reallocs"] == 0
                assert record["witness_allocs"] == 1 and record["witness_reallocs"] == 0
                assert record["witness_same_ptr"] == 1
                assert record["alloc_bytes"] == reps * record["out_capacity"] == reps * record["witness_bytes"]
        return record

    witnesses = []
    for variant in ("before", "table"):
        for size in SIZES:
            for direction in ("encode", "decode"):
                record = invoke(variant, direction, size, 1)
                witnesses.append(dict(
                    variant=variant, direction=direction, raw_size=size,
                    output_length=record["out_len"], output_capacity=record["out_capacity"],
                    allocations=record["witness_allocs"], reallocations=record["witness_reallocs"],
                    requested_bytes=record["witness_bytes"], same_reserved_pointer=record["witness_same_ptr"],
                ))
    write_csv(args.output / "reservation-witness.csv", witnesses)

    samples = []
    names = list(variants)
    size = 1048576
    for direction in ("encode", "decode"):
        reps = {}
        for variant in names:
            count = 1
            while True:
                result = invoke(variant, direction, size, count)
                if result["ns"] >= 20_000_000:
                    break
                count *= 10
            reps[variant] = max(1, round(args.target_ms * 1_000_000 * count / result["ns"]))
        for repeat in range(args.samples):
            order = names[repeat % len(names):] + names[:repeat % len(names)]
            for variant in order:
                record = invoke(variant, direction, size, reps[variant])
                input_bytes = size if direction == "encode" else fixture_paths[size][1].stat().st_size
                samples.append(dict(direction=direction, variant=variant,
                                    run=repeat + 1, input_bytes=input_bytes, **record))
        for variant in names:
            records = [r for r in samples if r["direction"] == direction and r["variant"] == variant]
            speed = [r["input_bytes"] * r["reps"] * 1e9 / r["ns"] / 1048576 for r in records]
            allocations = [r["allocs"]/r["reps"] for r in records]
            allocated_bytes = [r["alloc_bytes"]/r["reps"] for r in records]
            print(direction, variant, "input MiB/s med/min/max",
                  *(round(x, 2) for x in (statistics.median(speed), min(speed), max(speed))),
                  "allocs/op min/max", min(allocations), max(allocations),
                  "B/op min/max", min(allocated_bytes), max(allocated_bytes), flush=True)
    write_csv(args.output / "results.csv", samples)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, required=True)
    parser.add_argument("--stdlib", type=Path, required=True)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--samples", type=int, default=7)
    parser.add_argument("--target-ms", type=int, default=250)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.samples < 1 or args.target_ms < 1:
        parser.error("samples and target-ms must be positive")
    args.compiler = str(args.compiler.resolve(strict=True))
    args.stdlib = args.stdlib.resolve(strict=True)
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    for cmd in ([args.compiler, "--version"], ["rustc", "--version"], ["go", "version"]):
        subprocess.run(cmd, check=True)
    with tempfile.TemporaryDirectory(prefix="legacy-base64-bench-") as directory:
        run(args, Path(directory))


if __name__ == "__main__":
    main()
