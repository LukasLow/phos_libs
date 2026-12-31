"""Count identical regex reuse loops with literal versus prebound input text."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import sys
import tempfile

sys.dont_write_bytecode = True
from measure import HERE, ROOT, PATTERNS, command, literal, oracle, sha, spans
from measure_allocations import COUNTER, CONTROL, TIMING_RAW, counted_source, run_counted

PRIOR = HERE / "allocations-2026-12-29.json"
VARIANTS = ("literal", "prebound")


def prebound_source(original):
    declarations = []
    generated = original
    for i, (_, texts, _) in enumerate(PATTERNS):
        for j, text in enumerate(texts):
            name = f"input{i}{j}"
            declarations.append(f"    {name} := {literal(text)}\n")
            old = f"regex:find(pattern{i},{literal(text)},0,64,4096)?"
            new = f"regex:find(pattern{i},{name},0,64,4096)?"
            if generated.count(old) != 1:
                raise ValueError("unexpected literal call anchor")
            generated = generated.replace(old, new, 1)
    reset = "    probe(false)\n"
    if generated.count(reset) != 1:
        raise ValueError("unexpected reset anchor")
    return generated.replace(reset, "".join(declarations) + reset, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--legacy", required=True, type=Path)
    parser.add_argument("--product-commit", required=True)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--repeats", type=int, default=3)
    args = parser.parse_args()
    if not 1 <= args.repeats <= 3:
        parser.error("repeats must be 1..3 for this fixed ordinary fixture")
    legacy = args.legacy.resolve()
    product = command(["git", "rev-parse", args.product_commit], cwd=ROOT)
    version = command([str(legacy), "--version"])
    if f"git {product[:12]}" not in version:
        parser.error("debug CLI version does not match product-commit")
    prior = json.loads(PRIOR.read_text())
    cases = spans()
    if (
        not prior.get("complete")
        or prior["product_head"] != product
        or prior["source_sha256"]["measure_allocations.py"] != sha(HERE / "measure_allocations.py")
        or prior["source_sha256"]["measure.py"] != sha(HERE / "measure.py")
        or prior["source_sha256"]["allocations.rs"] != sha(COUNTER)
        or prior["source_sha256"]["timing_raw"] != sha(TIMING_RAW)
        or prior["cases"] != cases
        or prior["rounds"] != 1000
    ):
        parser.error("previous counted evidence does not match the fixed ordinary fixture")
    rounds = prior["rounds"]
    expected = oracle("reuse_find", rounds, "dev", cases)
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
            "measure_prebound_text.py": sha(HERE / "measure_prebound_text.py"),
            "measure_allocations.py": sha(HERE / "measure_allocations.py"),
            "measure.py": sha(HERE / "measure.py"),
            "allocations.rs": sha(COUNTER),
            "timing_raw": sha(TIMING_RAW),
            "prior_allocation_raw": sha(PRIOR),
        },
        "rounds": rounds, "repeats": args.repeats,
        "cases": cases, "match_limits": prior["match_limits"],
        "input_literal_utf8_bytes_per_round": sum(len(case["text"].encode()) for case in cases),
        "allocation_control": {"expected": [32, 496], "profiles": {}},
        "variants": {},
    }
    with tempfile.TemporaryDirectory(prefix="regex-prebound-") as directory:
        work = Path(directory)
        env["LEGACY_CACHE"] = str(work / "cache")
        (work / "legacy.toml").write_text('name = "regex_prebound"\n')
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
        original = counted_source("reuse_loop", rounds)
        for variant in VARIANTS:
            src = work / f"{variant}.hl"
            src.write_text(original if variant == "literal" else prebound_source(original))
            source_hash = sha(src)
            if variant == "literal" and source_hash != prior["variants"]["reuse_loop"]["generated_source_sha256"]:
                raise ValueError("literal control source differs from previous measured reuse loop")
            result = {
                "region": "loop_after_pattern_setup" if variant == "literal" else "loop_after_pattern_and_prebound_text_setup",
                "expected": expected,
                "generated_source_sha256": source_hash,
                "profiles": {},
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
