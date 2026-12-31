#!/usr/bin/env python3
"""Summarize actual paired CSV and Go process counters; no timing gates."""
import collections
import csv
import pathlib
import statistics
import sys

root = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "r3-2026-12-28"


def describe(rows):
    n = [elapsed / (reps * inputs) for _, reps, inputs, elapsed, _, _, _ in rows]
    calls = [calls / (reps * inputs) for _, reps, inputs, _, calls, _, _ in rows]
    sizes = [size / (reps * inputs) for _, reps, inputs, _, _, size, _ in rows]
    return (f"{statistics.median(n):.1f} ({min(n):.1f}–{max(n):.1f})", f"{statistics.median(calls):.2f}", f"{statistics.median(sizes):.2f}")


def signature(rows):
    assert sorted(row[0] for row in rows) == list(range(1, 6))
    signatures = {(r[1], r[2], r[-1]) for r in rows}
    assert len(signatures) == 1, "input count or digest changed between samples"
    reps, inputs, digest = signatures.pop()
    assert reps * inputs == 300_000
    return reps, inputs, digest


def read_paired(profile):
    grouped = collections.defaultdict(list)
    with (root / f"paired-{profile}.csv").open() as reader:
        for sample, variant, name, *numbers in csv.reader(reader):
            grouped[variant, name].append((int(sample), *map(int, numbers)))
    assert len(grouped) in (64, 74)
    for name in sorted(name for variant, name in grouped if variant == "baseline"):
        prior = grouped["baseline", name]
        new = grouped["candidate", name]
        assert signature(prior) == signature(new), name
        p = {r[0]: r[3] / (r[1] * r[2]) for r in prior}
        n = {r[0]: r[3] / (r[1] * r[2]) for r in new}
        ratio = statistics.median(n[sample] / p[sample] for sample in p)
        print("|", name, "|", " / ".join(describe(prior)), "|", " / ".join(describe(new)), "|", f"{ratio:.2f}", "|")
    # Compare digests of corresponding operations for each language.
    for variant in ("baseline", "candidate"):
        for name in ("parse", "format", "invalid", "endpoint-parse", "endpoint-format", "endpoint-invalid"):
            assert signature(grouped[variant, "legacy-" + name]) == signature(grouped[variant, "rust-" + name]), name
        if (variant, "legacy-append") in grouped:
            assert signature(grouped[variant, "legacy-append"]) == signature(grouped[variant, "rust-format"])
        for index in range(6):
            expected = signature(grouped[variant, f"rust-parse-{index}"])
            for kind in ("direct", "generic"):
                assert signature(grouped[variant, f"legacy-{kind}-{index}"]) == expected
    return grouped


print("# Paired local samples: Legacy / Rust")
for profile in ("dev", "prod"):
    print(f"\n## {profile}\n\n| Operation | Baseline: ns (range) / calls / bytes | Candidate | Median per-sample new/prior ratio |\n|---|---:|---:|---:|")
    paired = read_paired(profile)
    if profile == "dev":
        dev = paired
    else:
        assert dev.keys() == paired.keys()
        for key in paired:
            assert signature(dev[key]) == signature(paired[key]), key

print("\n## Go (separate process runs)\n\n| Operation | ns/call (min–max) / allocations / allocated bytes |\n|---|---:|")
go = collections.defaultdict(list)
with (root / "go-detailed.csv").open() as reader:
    for sample, name, *numbers in csv.reader(reader):
        go[name].append((int(sample), *map(int, numbers)))
assert len(go) == (18 if ("candidate", "legacy-append") in paired else 14)
for name, rows in sorted(go.items()):
    measured = signature(rows)
    hel_name = "legacy-" + name.removeprefix("go-")
    if name.startswith("go-parse-"):
        hel_name = "legacy-generic-" + name.rsplit("-", 1)[1]
    # The historical R3 fixture uses five rejects for Go and six for Rust.
    if name != "go-invalid-common":
        assert measured == signature(paired["candidate", hel_name]), name
    print("|", name, "|", " / ".join(describe(rows)), "|")
