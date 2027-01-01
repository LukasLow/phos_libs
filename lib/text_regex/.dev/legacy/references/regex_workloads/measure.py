"""Optional local short-pattern compile/reuse benchmark; no product dependency."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MOD = 1_000_000_007
PATTERNS = [
    ("café", ["Ein café am Markt", "Ein Tee am Markt"], 4),
    ("[A-C]ä", ["Plan Bäcker", "Plan Döner"], 6),
    ("^Grün$", ["Grün", "Heute Grün"], 6),
    ("blau|rot", ["Farbe rot und blau", "Farbe grün"], 8),
]
MODES = ("compile", "compile_find", "reuse_find")
LANGUAGES = ("dev", "prod", "go")


def literal(value):
    return json.dumps(value, ensure_ascii=False)


def source(mode, rounds):
    lines = [
        "import regex", "",
        "def fold(digest Int, value Int) -> Int:",
        "    return (digest * 131 + value) % 1000000007", "",
        "def main() -> Result[None, regex:RegexErr]:",
        "    digest := 0",
        "    compiles := 0",
    ]
    if mode != "compile":
        lines += ["    hits := 0", "    matches := 0"]
    if mode == "reuse_find":
        for i, (pattern, _, _,) in enumerate(PATTERNS):
            lines += [
                f"    pattern{i} := regex:compile({literal(pattern)},64)?",
                "    compiles += 1",
            ]
    lines += [f"    for _round in 0..{rounds}:"]
    for i, (pattern, texts, _) in enumerate(PATTERNS):
        for j, text in enumerate(texts):
            compiled = f"pattern{i}" if mode == "reuse_find" else f"compiled{i}{j}"
            if mode != "reuse_find":
                lines += [
                    f"        {compiled} := regex:compile({literal(pattern)},64)?",
                    "        compiles += 1",
                ]
            if mode == "compile":
                lines += [f"        digest = fold(digest, len({compiled}.atoms))"]
                continue
            result = f"result{i}{j}"
            lines += [
                f"        {result} := regex:find({compiled},{literal(text)},0,64,4096)?",
                "        matches += 1",
                f"        match {result}!take:",
                "            Some(hit):",
                "                hits += 1",
                "                digest = fold(fold(digest, hit.begin + 1), hit.end + 1)",
                "            None:",
                "                digest = fold(fold(digest, 0), 0)",
            ]
    lines += [
        "    print(digest, compiles)" if mode == "compile" else
        "    print(digest, hits, matches, compiles)",
        "    return None",
    ]
    return "\n".join(lines) + "\n"


def span_source():
    lines = ["import regex", "", "def main() -> Result[None, regex:RegexErr]:"]
    for i, (pattern, texts, _) in enumerate(PATTERNS):
        lines += [f"    pattern{i} := regex:compile({literal(pattern)},64)?"]
        for j, text in enumerate(texts):
            result = f"result{i}{j}"
            lines += [
                f"    {result} := regex:find(pattern{i},{literal(text)},0,64,4096)?",
                f"    match {result}!take:",
                "        Some(hit):",
                "            print(hit.begin, hit.end)",
                "        None:",
                "            print(-1, -1)",
            ]
    lines += ["    return None"]
    return "\n".join(lines) + "\n"


def fold(digest, value):
    return (digest * 131 + value) % MOD


def spans():
    result = []
    for pattern, texts, _ in PATTERNS:
        # A true absolute end is shared by this fixed subset. None of the
        # chosen strings contain a newline, but use Python's absolute end
        # assertion instead of relying on its broader default $ semantics.
        reference = pattern.replace("$", r"\Z")
        for text in texts:
            found = re.search(reference, text)
            span = None if found is None else [
                len(text[:found.start()].encode()), len(text[:found.end()].encode())
            ]
            result.append({"pattern": pattern, "text": text, "span": span})
    return result


def oracle(mode, rounds, language, cases):
    digest = 0
    hits = 0
    if mode == "compile":
        for _ in range(rounds):
            for pattern, texts, atoms in PATTERNS:
                for _ in texts:
                    digest = fold(digest, len(pattern.encode()) if language == "go" else atoms)
        return [digest, rounds * len(cases)]
    for _ in range(rounds):
        for case in cases:
            span = case["span"]
            if span is None:
                digest = fold(fold(digest, 0), 0)
            else:
                hits += 1
                digest = fold(fold(digest, span[0] + 1), span[1] + 1)
    compiles = len(PATTERNS) if mode == "reuse_find" else rounds * len(cases)
    return [digest, hits, rounds * len(cases), compiles]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def command(args, cwd=None, env=None):
    run = subprocess.run(args, cwd=cwd, env=env, text=True, capture_output=True)
    if run.returncode:
        raise RuntimeError(f"command failed ({run.returncode}): {run.stderr}")
    return run.stdout.strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--legacy", required=True, type=Path)
    parser.add_argument("--go", required=True, type=Path)
    parser.add_argument("--product-commit", required=True)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--rounds", type=int, default=5000)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--cpu", type=int)
    args = parser.parse_args()
    if args.rounds < 1 or args.rounds > 5000 or args.repeats < 1 or args.repeats > 5:
        parser.error("rounds must be 1..5000 and repeats 1..5 for this ordinary fixture")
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
    cases = spans()
    evidence = {
        "schema": 1, "product_head": product,
        "product_legacy_tree": command(["git", "rev-parse", f"{product}:legacy"], cwd=ROOT),
        "product_stdlib_tree": command(["git", "rev-parse", f"{product}:stdlib"], cwd=ROOT),
        "legacy_version": version, "legacy_sha256": sha(legacy),
        "rustc_version": command(["rustc", "--version"]),
        "go_version": command([str(go), "version"], env=env),
        "platform": {"system": platform.system(), "machine": platform.machine(), "kernel": platform.release()},
        "cpu": args.cpu, "rounds": args.rounds, "repeats": args.repeats,
        "source_sha256": {"measure.py": sha(HERE / "measure.py"), "reference.go": sha(HERE / "reference.go")},
        "patterns": [{"source": p, "legacy_atoms": a, "go_source_bytes": len(p.encode())} for p, _, a in PATTERNS],
        "cases": cases, "match_limits": {"pattern_bytes": 64, "text_bytes": 64, "work": 4096},
        "modes": {},
    }
    output = args.output.resolve()
    with tempfile.TemporaryDirectory(prefix="regex-workloads-") as directory:
        work = Path(directory)
        env["LEGACY_CACHE"] = str(work / "cache")
        (work / "legacy.toml").write_text('name = "regex_workloads"\n')
        reference = work / "reference"
        command([str(go), "build", "-trimpath", "-o", str(reference), str(HERE / "reference.go")], env=env)
        evidence["go_binary_sha256"] = sha(reference)
        # Untimed individual witness for each exact ordinary byte span.
        expected_spans = [case["span"] if case["span"] is not None else [-1, -1] for case in cases]
        verify_src = work / "verify_spans.hl"
        verify_src.write_text(span_source())
        evidence["span_reference"] = {
            "generated_source_sha256": sha(verify_src), "expected": expected_spans, "observed": {}, "binary_sha256": {},
        }
        verify_binaries = {"go": [str(reference), "verify", "1"]}
        for profile in ("dev", "prod"):
            binary = work / f"verify_spans_{profile}"
            command([str(legacy), "build", verify_src.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
            evidence["span_reference"]["binary_sha256"][profile] = sha(binary)
            verify_binaries[profile] = [str(binary)]
        for language in LANGUAGES:
            run = subprocess.run([*prefix, *verify_binaries[language]], cwd=work, env=env, text=True, capture_output=True, check=True, timeout=90)
            observed = [[int(v) for v in line.split()] for line in run.stdout.splitlines()]
            if run.stderr or observed != expected_spans:
                raise ValueError((language, observed, expected_spans, run.stderr))
            evidence["span_reference"]["observed"][language] = observed
        for mode in MODES:
            src = work / f"{mode}.hl"
            src.write_text(source(mode, args.rounds))
            row = {
                "generated_source_sha256": sha(src), "binary_sha256": {},
                "expected": {language: oracle(mode, args.rounds, language, cases) for language in LANGUAGES},
                "warmups": [], "timings": [],
            }
            binaries = {"go": [str(reference), mode, str(args.rounds)]}
            for profile in ("dev", "prod"):
                binary = work / f"{mode}_{profile}"
                command([str(legacy), "build", src.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
                row["binary_sha256"][profile] = sha(binary)
                binaries[profile] = [str(binary)]

            def measure(language):
                begin = time.perf_counter_ns()
                run = subprocess.run([*prefix, *binaries[language]], cwd=work, env=env, text=True, capture_output=True, check=True, timeout=90)
                elapsed = time.perf_counter_ns() - begin
                observed = [int(value) for value in run.stdout.split()]
                if elapsed <= 0 or run.stderr or observed != row["expected"][language]:
                    raise ValueError((mode, language, observed, row["expected"][language], run.stderr))
                return {"language": language, "ns": elapsed, "observed": observed}

            for language in LANGUAGES:
                row["warmups"].append(measure(language))
            for iteration in range(args.repeats):
                order = LANGUAGES[iteration % 3:] + LANGUAGES[:iteration % 3]
                for language in order:
                    measured = measure(language)
                    measured["round"] = iteration
                    row["timings"].append(measured)
            row["summary_ns"] = {
                language: {"median": statistics.median(times), "min": min(times), "max": max(times)}
                for language in LANGUAGES
                for times in [[m["ns"] for m in row["timings"] if m["language"] == language]]
            }
            evidence["modes"][mode] = row
            evidence["complete"] = list(evidence["modes"]) == list(MODES)
            output.write_text(json.dumps(evidence, ensure_ascii=False, indent=2) + "\n")
            print(mode, row["expected"], row["summary_ns"], flush=True)


if __name__ == "__main__":
    main()
