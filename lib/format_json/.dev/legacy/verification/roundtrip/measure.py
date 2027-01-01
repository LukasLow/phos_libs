"""Reproducible optional healthy JSON document roundtrip evidence."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COUNTER = ROOT / "legacy/tests/references/text_diff/allocations.rs"
DOCUMENTS = [
    '{ "active": true, "count": 12, "name": "München", "note": null, "price": 12.5 }',
    '[ "Berlin", 3, 0.125, false, null, {"a":[1,2],"z":"Grün"} ]',
    '{ "ok": true, "station": {"city":"東京","open":false}, "values":[{"label":"café","v":-4},{"label":"rot","v":2}] }',
]
PARSE_LIMITS = (512, 8, 128, 128, 128, 16)
WRITE_LIMITS = (512, 8, 128, 16, 128, 128, 128)
LANGUAGES = ("dev", "prod", "go")
NATIVE = '''\ndef!rs probe(done Bool):
    extern "./allocations.rs"
    rs(done) { allocations::probe(done) }
'''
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


def literal(value):
    return json.dumps(value, ensure_ascii=False)


def source(rounds, verify=False, counted=False):
    lines = ["import json", "import core", "import text", ""]
    if counted:
        lines += NATIVE.splitlines()
    lines += [
        "def roundtrip(source Str, plimits json:JsonLimits, wlimits json:JsonWriteLimits, options json:JsonWriteOptions) -> Result[Str, Str]:",
        "    parsed := json:parse(source, plimits)",
        "    match parsed!take:",
        "        Ok(value):",
        "            written := json:stringify(value, wlimits, options)",
        "            match written!take:",
        "                Ok(output):",
        "                    return output!take",
        "                Err(_error):",
        '                    return Err("write failed")',
        "        Err(_error):",
        '            return Err("parse failed")',
        "",
        "def fold_bytes(digest Int, output Str) -> Int:",
        "    checksum := digest",
        "    for pos in 0..text:byte_len(output):",
        "        byte := core:text_byte(output, pos) || 0",
        "        checksum = (checksum * 131 + byte) % 1000000007",
        "    return checksum",
        "",
        "def main() -> Result[None, Str]:",
        "    plimits := json:JsonLimits(" + ",".join(map(str, PARSE_LIMITS)) + ")",
        "    wlimits := json:JsonWriteLimits(" + ",".join(map(str, WRITE_LIMITS)) + ")",
        "    options := json:JsonWriteOptions(0,true)",
    ]
    for i, document in enumerate(DOCUMENTS):
        lines += [f"    document{i} := {literal(document)}"]
    if verify:
        for i in range(len(DOCUMENTS)):
            lines += [
                f"    encoded{i} := roundtrip(document{i}, plimits, wlimits, options)?",
                f"    print(encoded{i})",
            ]
    else:
        lines += ["    digest := 0", "    docs := 0", "    total := 0"]
        if counted:
            lines += ["    probe(false)"]
        lines += [f"    for _round in 0..{rounds}:"]
        for i in range(len(DOCUMENTS)):
            lines += [
                f"        encoded{i} := roundtrip(document{i}, plimits, wlimits, options)?",
                f"        digest = fold_bytes(digest, encoded{i})",
                "        docs += 1",
                f"        total += text:byte_len(encoded{i})",
            ]
        if counted:
            lines += ["    probe(true)"]
        lines += ["    print(digest, docs, total)"]
    lines += ["    return None"]
    return "\n".join(lines) + "\n"


def canonical_cases():
    cases = []
    for document in DOCUMENTS:
        decoded = json.loads(document)
        # Selected ordinary number spellings have the same compact form
        # under these engines; this is NOT general numeric/canonical parity.
        canonical = json.dumps(decoded, ensure_ascii=False, sort_keys=True, separators=(",", ":"), allow_nan=False)
        if json.loads(canonical) != decoded:
            raise ValueError("Python value roundtrip mismatch")
        if len(document.encode()) > PARSE_LIMITS[0] or len(canonical.encode()) > WRITE_LIMITS[0]:
            raise ValueError("fixture exceeds intended small bounds")
        cases.append({"source": document, "canonical": canonical, "decoded": decoded,
                      "input_bytes": len(document.encode()), "output_bytes": len(canonical.encode())})
    return cases


def oracle(cases, rounds):
    digest = 0
    docs = total = 0
    for _ in range(rounds):
        for case in cases:
            encoded = case["canonical"].encode()
            for value in encoded:
                digest = (digest * 131 + value) % 1000000007
            docs += 1
            total += len(encoded)
    return [digest, docs, total]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def command(args, cwd=None, env=None):
    run = subprocess.run(args, cwd=cwd, env=env, text=True, capture_output=True)
    if run.returncode:
        raise RuntimeError(f"command failed ({run.returncode}): {run.stderr}")
    return run.stdout.strip()


def counted(binary, work, env, expected, prefix):
    # No time measurement is taken for opted-in counted executables.
    run = subprocess.run([*prefix, str(binary)], cwd=work, env=env, text=True,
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
    parser.add_argument("--go", required=True, type=Path)
    parser.add_argument("--product-commit", required=True)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--rounds", type=int, default=1000)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--skip-count", action="store_true", help="omit separate counted builds")
    args = parser.parse_args()
    if not 1 <= args.rounds <= 1000 or not 1 <= args.repeats <= 3:
        parser.error("rounds must be 1..1000 and repeats 1..3 for these ordinary documents")
    if args.cpu is not None and args.cpu not in os.sched_getaffinity(0):
        parser.error("cpu not in the allowed affinity set")
    prefix = [] if args.cpu is None else ["taskset", "-c", str(args.cpu)]
    legacy = args.legacy.resolve()
    go = args.go.resolve()
    env = dict(os.environ, GOMAXPROCS="1", GOTOOLCHAIN="local", GOPROXY="off", GOSUMDB="off")
    env.pop("LEGACY_STDLIB", None)
    product = command(["git", "rev-parse", args.product_commit], cwd=ROOT)
    version = command([str(legacy), "--version"])
    if f"git {product[:12]}" not in version:
        parser.error("debug CLI version does not match product-commit")
    cases = canonical_cases()
    expected = oracle(cases, args.rounds)
    output = args.output.resolve()
    evidence = {
        "schema": 1,
        "product_head": product,
        "product_legacy_tree": command(["git", "rev-parse", f"{product}:legacy"], cwd=ROOT),
        "product_stdlib_tree": command(["git", "rev-parse", f"{product}:stdlib"], cwd=ROOT),
        "legacy_version": version, "legacy_sha256": sha(legacy),
        "rustc_version": command(["rustc", "--version"]),
        "go_version": command([str(go), "version"], env=env),
        "platform": {"system": platform.system(), "machine": platform.machine(), "kernel": platform.release()},
        "source_sha256": {"measure.py": sha(HERE / "measure.py"), "reference.go": sha(HERE / "reference.go"), "allocations.rs": sha(COUNTER)},
        "cpu": args.cpu, "rounds": args.rounds, "repeats": args.repeats,
        "parse_limits": PARSE_LIMITS, "write_limits": WRITE_LIMITS,
        "write_options": {"indent": 0, "sort_keys": True},
        "cases": cases, "expected": expected,
        "direct_witness": {"observed": {}, "binary_sha256": {}},
        "timed": {"warmups": [], "timings": [], "binary_sha256": {}},
        "allocation_control": {"expected": [32, 496], "profiles": {}},
        "counted": {"region": "loop_after_input_and_limits_setup", "profiles": {}},
    }
    with tempfile.TemporaryDirectory(prefix="json-roundtrip-") as directory:
        work = Path(directory)
        env["LEGACY_CACHE"] = str(work / "cache")
        (work / "legacy.toml").write_text('name = "json_roundtrip"\n')
        reference = work / "reference"
        command([str(go), "build", "-trimpath", "-o", str(reference), str(HERE / "reference.go")], env=env)
        evidence["go_binary_sha256"] = sha(reference)
        witness_src = work / "verify_docs.hl"
        witness_src.write_text(source(args.rounds, verify=True))
        evidence["direct_witness"]["generated_source_sha256"] = sha(witness_src)
        witness = {"go": [str(reference), "verify", "1"]}
        for profile in ("dev", "prod"):
            binary = work / f"verify_{profile}"
            command([str(legacy), "build", witness_src.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
            evidence["direct_witness"]["binary_sha256"][profile] = sha(binary)
            witness[profile] = [str(binary)]
        canonical = [case["canonical"] for case in cases]
        for language in LANGUAGES:
            run = subprocess.run([*prefix, *witness[language]], cwd=work, env=env, text=True,
                                 capture_output=True, check=True, timeout=90)
            observed = run.stdout.splitlines()
            if run.stderr or observed != canonical or [json.loads(v) for v in observed] != [c["decoded"] for c in cases]:
                raise ValueError((language, observed, canonical, run.stderr))
            evidence["direct_witness"]["observed"][language] = observed

        timed_src = work / "roundtrip_timed.hl"
        timed_src.write_text(source(args.rounds))
        evidence["timed"]["generated_source_sha256"] = sha(timed_src)
        binaries = {"go": [str(reference), "roundtrip", str(args.rounds)]}
        for profile in ("dev", "prod"):
            binary = work / f"roundtrip_{profile}"
            command([str(legacy), "build", timed_src.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
            evidence["timed"]["binary_sha256"][profile] = sha(binary)
            binaries[profile] = [str(binary)]

        def measure(language):
            begin = time.perf_counter_ns()
            run = subprocess.run([*prefix, *binaries[language]], cwd=work, env=env, text=True,
                                 capture_output=True, check=True, timeout=90)
            elapsed = time.perf_counter_ns() - begin
            observed = [int(value) for value in run.stdout.split()]
            if elapsed <= 0 or run.stderr or observed != expected:
                raise ValueError((language, observed, expected, run.stderr))
            return {"language": language, "ns": elapsed, "observed": observed}

        for language in LANGUAGES:
            evidence["timed"]["warmups"].append(measure(language))
        for iteration in range(args.repeats):
            order = LANGUAGES[iteration % 3:] + LANGUAGES[:iteration % 3]
            for language in order:
                row = measure(language)
                row["round"] = iteration
                evidence["timed"]["timings"].append(row)
        evidence["timed"]["summary_ns"] = {
            language: {"median": statistics.median(times), "min": min(times), "max": max(times)}
            for language in LANGUAGES
            for times in [[r["ns"] for r in evidence["timed"]["timings"] if r["language"] == language]]
        }
        evidence["complete"] = args.skip_count
        output.write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n")
        print("timed", expected, evidence["timed"]["summary_ns"], flush=True)

        if not args.skip_count:
            shutil.copyfile(COUNTER, work / "allocations.rs")
            control = work / "calibration.hl"
            control.write_text(CONTROL)
            evidence["allocation_control"]["generated_source_sha256"] = sha(control)
            counted_src = work / "roundtrip_counted.hl"
            counted_src.write_text(source(args.rounds, counted=True))
            evidence["counted"]["generated_source_sha256"] = sha(counted_src)
            for profile in ("dev", "prod"):
                binary = work / f"calibration_{profile}"
                command([str(legacy), "build", control.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
                sample = counted(binary, work, env, [32, 496], prefix)
                if sample["calls"] <= 0 or sample["requested_bytes"] <= 0:
                    raise ValueError((profile, "counter positive control", sample))
                evidence["allocation_control"]["profiles"][profile] = {"binary_sha256": sha(binary), **sample}

                binary = work / f"counted_{profile}"
                command([str(legacy), "build", counted_src.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
                samples = [counted(binary, work, env, expected, prefix) for _ in range(args.repeats)]
                counts = {(s["calls"], s["requested_bytes"]) for s in samples}
                evidence["counted"]["profiles"][profile] = {
                    "binary_sha256": sha(binary), "samples": samples,
                    "counts_observed_identical": len(counts) == 1,
                }
            evidence["complete"] = True
            output.write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n")
            print("counted", evidence["counted"]["profiles"], flush=True)


if __name__ == "__main__":
    main()
