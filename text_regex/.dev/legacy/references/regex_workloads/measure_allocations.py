"""Count requested Rust allocator operations in only the local regex fixtures."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile

# Import the unchanged timing fixture and independent Python oracle without
# creating a Python cache inside the checked-out evidence directory.
sys.dont_write_bytecode = True
from measure import HERE, ROOT, command, oracle, sha, source, spans

COUNTER = HERE.parent / "text_diff" / "allocations.rs"
TIMING_RAW = HERE / "results-2026-12-29.json"
NATIVE = '''\ndef!rs probe(done Bool):
    extern "./allocations.rs"
    rs(done) { allocations::probe(done) }
'''
VARIANTS = {
    "compile": ("compile", "loop"),
    "compile_find": ("compile_find", "loop"),
    "reuse_loop": ("reuse_find", "loop"),
    "reuse_total": ("reuse_find", "precompile_and_loop"),
}

# Positive witness from the same existing local System counter method:
# allocate/grow a normal integer list and read it after the count snapshot.
CONTROL = '''def!rs probe(done Bool):
    extern "./allocations.rs"
    rs(done) { allocations::probe(done) }

def main():
    values List[Int] := []
    probe(false)
    for index in 0..32:
        values.append(index)
    probe(true)
    total := 0
    for value in values:
        total += value
    print(len(values), total)
'''


def counted_source(variant, rounds):
    mode, region = VARIANTS[variant]
    original = source(mode, rounds)
    import_line = "import regex\n"
    if original.count(import_line) != 1:
        raise ValueError("unexpected import anchor")
    generated = original.replace(import_line, import_line + NATIVE, 1)
    start = "    pattern0 := " if region == "precompile_and_loop" else f"    for _round in 0..{rounds}:"
    if generated.count(start) != 1:
        raise ValueError((variant, "unexpected count start"))
    generated = generated.replace(start, "    probe(false)\n" + start, 1)
    end = "    print(digest, "
    if generated.count(end) != 1:
        raise ValueError((variant, "unexpected count end"))
    generated = generated.replace(end, "    probe(true)\n" + end, 1)
    return generated


def run_counted(binary, work, env, expected):
    # No time measurement is taken for opted-in counted executables.
    run = subprocess.run([str(binary)], cwd=work, env=env, text=True,
                         capture_output=True, check=True, timeout=90)
    observed = [int(value) for value in run.stdout.split()]
    fields = run.stderr.strip().split()
    if observed != expected or len(fields) != 2 or not all(field.isdecimal() for field in fields):
        raise ValueError((observed, expected, run.stderr))
    calls, requested_bytes = map(int, fields)
    return {"calls": calls, "requested_bytes": requested_bytes, "observed": observed}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--legacy", required=True, type=Path)
    parser.add_argument("--product-commit", required=True)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--rounds", type=int, default=1000)
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    if not 1 <= args.rounds <= 1000 or not 1 <= args.repeats <= 3:
        parser.error("rounds must be 1..1000 and repeats 1..3 for this fixed ordinary fixture")
    legacy = args.legacy.resolve()
    product = command(["git", "rev-parse", args.product_commit], cwd=ROOT)
    version = command([str(legacy), "--version"])
    if f"git {product[:12]}" not in version:
        parser.error("debug CLI version does not match product-commit")
    timing = json.loads(TIMING_RAW.read_text())
    if not timing.get("complete") or timing["product_head"] != product or timing["source_sha256"]["measure.py"] != sha(HERE / "measure.py"):
        parser.error("original timing evidence does not match the product and fixture")
    cases = spans()
    if cases != timing["cases"]:
        parser.error("ordinary cases differ from timing evidence")
    env = dict(os.environ)
    env.pop("LEGACY_STDLIB", None)
    output = args.output.resolve()
    evidence = {
        "schema": 1,
        "product_head": product,
        "product_legacy_tree": command(["git", "rev-parse", f"{product}:legacy"], cwd=ROOT),
        "product_stdlib_tree": command(["git", "rev-parse", f"{product}:stdlib"], cwd=ROOT),
        "legacy_version": version, "legacy_sha256": sha(legacy),
        "rustc_version": command(["rustc", "--version"]),
        "platform": {"system": platform.system(), "machine": platform.machine(), "kernel": platform.release()},
        "source_sha256": {
            "measure_allocations.py": sha(HERE / "measure_allocations.py"),
            "measure.py": sha(HERE / "measure.py"),
            "allocations.rs": sha(COUNTER),
            "timing_raw": sha(TIMING_RAW),
        },
        "rounds": args.rounds, "repeats": args.repeats,
        "cases": cases, "match_limits": timing["match_limits"],
        "allocation_control": {"expected": [32, 496], "profiles": {}},
        "variants": {},
    }
    with tempfile.TemporaryDirectory(prefix="regex-allocations-") as directory:
        work = Path(directory)
        env["LEGACY_CACHE"] = str(work / "cache")
        (work / "legacy.toml").write_text('name = "regex_allocations"\n')
        shutil.copyfile(COUNTER, work / "allocations.rs")
        control = work / "calibration.hl"
        control.write_text(CONTROL)
        evidence["allocation_control"]["generated_source_sha256"] = sha(control)
        for profile in ("dev", "prod"):
            binary = work / f"calibration_{profile}"
            command([str(legacy), "build", control.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
            sample = run_counted(binary, work, env, [32, 496])
            if sample["calls"] <= 0 or sample["requested_bytes"] <= 0:
                raise ValueError((profile, "counter positive control", sample))
            evidence["allocation_control"]["profiles"][profile] = {
                "binary_sha256": sha(binary), **sample,
            }
        for variant, (mode, region) in VARIANTS.items():
            src = work / f"{variant}.hl"
            src.write_text(counted_source(variant, args.rounds))
            expected = oracle(mode, args.rounds, "dev", cases)
            result = {
                "mode": mode, "region": region, "expected": expected,
                "generated_source_sha256": sha(src), "profiles": {},
            }
            for profile in ("dev", "prod"):
                binary = work / f"{variant}_{profile}"
                command([str(legacy), "build", src.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
                samples = [run_counted(binary, work, env, expected) for _ in range(args.repeats)]
                counts = {(s["calls"], s["requested_bytes"]) for s in samples}
                result["profiles"][profile] = {
                    "binary_sha256": sha(binary), "samples": samples,
                    "counts_observed_identical": len(counts) == 1,
                }
            evidence["variants"][variant] = result
            evidence["complete"] = list(evidence["variants"]) == list(VARIANTS)
            output.write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n")
            print(variant, {p: v["samples"] for p, v in result["profiles"].items()}, flush=True)


if __name__ == "__main__":
    main()
