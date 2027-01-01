"""Optional reproducible local simulation benchmark; no production dependency."""
import argparse
import hashlib
import json
import math
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
MASK = (1 << 64) - 1
INCREMENT = 0x9e3779b97f4a7c15
MOD = 1_000_000_007

# Setup lives outside the counted region. Each timed/counted workload is
# generated from the same public Legacy calls and fixed output checksum.
CASES = {
    "raw": (1_000_000, "checksum U64 := 0", """
        checksum = checksum ^ generator.next_u64()
""", "print(checksum, generator.state)", "Str"),
    "range": (200_000, "checksum U64 := 0", """
        value := generator.range_u64(7, 104)?
        checksum = (checksum * 131 + value) % 1000000007
""", "print(checksum, generator.state)", "random:RandomErr"),
    "choice": (20_000, "checksum Int := 0\n    values := [0, 1, 2, 3, 4, 5, 6, 7]", """
        value := random:choice_index(generator!mut, values)?
        checksum = (checksum * 131 + value) % 1000000007
""", "print(checksum, generator.state)", "random:RandomErr"),
    "shuffle": (2_000, "checksum Int := 0\n    values := [0, 1, 2, 3, 4, 5, 6, 7]", """
        _ := random:shuffle(generator!mut, values!mut)?
        for value in values:
            checksum = (checksum * 131 + value) % 1000000007
""", "print(checksum, generator.state)", "random:RandomErr"),
    "sample": (2_000, "checksum Int := 0\n    values := [0, 1, 2, 3, 4, 5, 6, 7]\n    output := [-1, -1, -1, -1]", """
        _ := random:sample_indices(generator!mut, values, output!mut, random:SampleMode.WithoutReplacement)?
        for value in output:
            checksum = (checksum * 131 + value) % 1000000007
""", "print(checksum, generator.state)", "random:RandomErr"),
    "weighted": (20_000, "checksum Int := 0\n    weights List[U64] := [0, 1, 3, 7, 0, 9, 2, 4]", """
        value := random:weighted_choice_index(generator!mut, weights)?
        checksum = (checksum * 131 + value) % 1000000007
""", "print(checksum, generator.state)", "random:RandomErr"),
    "weighted_distinct": (2_000, "checksum Int := 0\n    weights List[U64] := [0, 1, 3, 7, 0, 9, 2, 4]\n    output := [-1, -1, -1, -1]", """
        _ := random:weighted_sample_indices_without_replacement(generator!mut, weights, output!mut)?
        for value in output:
            checksum = (checksum * 131 + value) % 1000000007
""", "print(checksum, generator.state)", "random:RandomErr"),
    "normal": (2_000, "first F64 := 0.0\n    second F64 := 0.0", """
        pair := random:normal_pair(generator!mut, 10.0, 2.0)?
        first += pair.first
        second += pair.second
""", "print(first, second, generator.state)", "Str"),
}
COUNTER = HERE.parent / "text_diff" / "allocations.rs"


def source(name, counted):
    runs, setup, body, output, error = CASES[name]
    native = '''\ndef!rs probe(done Bool):
    extern "./allocations.rs"
    rs(done) { allocations::probe(done) }
''' if counted else ""
    start = "    probe(false)\n" if counted else ""
    stop = "    probe(true)\n" if counted else ""
    return (
        f"import random\n{native}\ndef main() -> Result[None, {error}]:\n"
        f"    generator := random:seeded(42)\n    {setup}\n{start}"
        f"    for _index in 0..{runs}:\n{body.strip(chr(10))}\n{stop}"
        f"    {output}\n    return None\n"
    )


def oracle(name):
    """Independent Python bigint wrapping/rejection + observable result."""
    state = 42
    digest = 0
    values = list(range(8))

    def next_word():
        nonlocal state
        state = (state + INCREMENT) & MASK
        z = state
        z = ((z ^ (z >> 30)) * 0xbf58476d1ce4e5b9) & MASK
        z = ((z ^ (z >> 27)) * 0x94d049bb133111eb) & MASK
        return z ^ (z >> 31)

    def below(bound):
        threshold = (1 << 64) % bound
        while True:
            sample = next_word()
            if sample >= threshold:
                return sample % bound

    def fold(value):
        nonlocal digest
        digest = (digest * 131 + value) % MOD

    first = second = 0.0
    weights = (0, 1, 3, 7, 0, 9, 2, 4)
    for _ in range(CASES[name][0]):
        if name == "raw":
            digest ^= next_word()
        elif name == "range":
            fold(7 + below(97))
        elif name == "choice":
            fold(below(8))
        elif name == "shuffle":
            for size in range(8, 1, -1):
                chosen = below(size)
                values[chosen], values[size - 1] = values[size - 1], values[chosen]
            for value in values:
                fold(value)
        elif name == "sample":
            pool = values.copy()
            for _ in range(4):
                chosen = below(len(pool))
                fold(pool[chosen])
                pool[chosen] = pool[-1]
                pool.pop()
        elif name == "weighted":
            ticket = below(sum(weights))
            for index, weight in enumerate(weights):
                if ticket < weight:
                    fold(index)
                    break
                ticket -= weight
        elif name == "weighted_distinct":
            remaining = list(weights)
            for _ in range(4):
                ticket = below(sum(remaining))
                for index, weight in enumerate(remaining):
                    if ticket < weight:
                        fold(index)
                        remaining[index] = 0
                        break
                    ticket -= weight
        elif name == "normal":
            radial = ((next_word() >> 12) * 2 + 1) / (1 << 53)
            angular = ((next_word() >> 12) * 2 + 1) / (1 << 53)
            radius = math.sqrt(-2 * math.log(radial))
            theta = math.tau * angular
            first += 10 + 2 * (radius * math.cos(theta))
            second += 10 + 2 * (radius * math.sin(theta))
        else:
            raise ValueError(name)
    return [first, second, state] if name == "normal" else [digest, state]


def verify(name, stdout, expected):
    fields = stdout.strip().split()
    if name == "normal":
        if len(fields) != 3:
            raise ValueError((name, stdout))
        observed = [float(fields[0]), float(fields[1]), int(fields[2])]
        if observed[2] != expected[2] or not all(
            math.isfinite(value) and math.isclose(value, target, rel_tol=1e-12, abs_tol=1e-8)
            for value, target in zip(observed[:2], expected[:2])
        ):
            raise ValueError((name, observed, expected))
        return observed
    observed = [int(field) for field in fields]
    if observed != expected:
        raise ValueError((name, observed, expected))
    return observed


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def command(args, cwd=None, env=None):
    result = subprocess.run(args, cwd=cwd, env=env, text=True, capture_output=True)
    if result.returncode:
        raise RuntimeError(f"command failed ({result.returncode}): {result.stderr}")
    return result.stdout.strip()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--legacy", required=True, type=Path)
    parser.add_argument("--go", required=True, type=Path)
    parser.add_argument("--product-commit", required=True, help="exact source commit used to build the supplied Legacy CLI")
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--repeats", type=int, default=3)
    parser.add_argument("--cpu", type=int)
    parser.add_argument("--skip-count", action="store_true", help="omit separate allocator-counter builds")
    parser.add_argument("--cases", nargs="+", choices=list(CASES), default=list(CASES))
    args = parser.parse_args()
    if args.repeats < 1:
        parser.error("repeats must be at least one")
    if len(set(args.cases)) != len(args.cases):
        parser.error("cases must be unique")
    if args.cpu is not None and args.cpu not in os.sched_getaffinity(0):
        parser.error("cpu not in this process affinity set")
    legacy = args.legacy.resolve()
    go = args.go.resolve()
    env = dict(os.environ, GOMAXPROCS="1", GOTOOLCHAIN="local", GOPROXY="off", GOSUMDB="off")
    env.pop("LEGACY_STDLIB", None)
    prefix = [] if args.cpu is None else ["taskset", "-c", str(args.cpu)]
    output = args.output.resolve()
    product_head = command(["git", "rev-parse", args.product_commit], cwd=ROOT)
    legacy_version = command([str(legacy), "--version"])
    if f"git {product_head[:12]}" not in legacy_version:
        parser.error("debug CLI version does not match product-commit")
    evidence = {
        "schema": 1,
        "product_head": product_head,
        "product_legacy_tree": command(["git", "rev-parse", f"{product_head}:legacy"], cwd=ROOT),
        "product_stdlib_tree": command(["git", "rev-parse", f"{product_head}:stdlib"], cwd=ROOT),
        "legacy_version": legacy_version,
        "legacy_sha256": sha(legacy),
        "rustc_version": command(["rustc", "--version"]),
        "go_version": command([str(go), "version"], env=env),
        "platform": {"system": platform.system(), "machine": platform.machine(), "kernel": platform.release()},
        "cpu": args.cpu, "repeats": args.repeats, "seed": 42,
        "source_sha256": {
            "measure.py": sha(HERE / "measure.py"),
            "reference.go": sha(HERE / "reference.go"),
            "allocations.rs": sha(COUNTER),
        },
        "workloads": {},
    }
    with tempfile.TemporaryDirectory(prefix="random-workloads-") as directory:
        work = Path(directory)
        env["LEGACY_CACHE"] = str(work / "cache")
        reference = work / "reference"
        command([str(go), "build", "-trimpath", "-o", str(reference), str(HERE / "reference.go")], env=env)
        evidence["go_binary_sha256"] = sha(reference)
        (work / "legacy.toml").write_text('name = "random_workloads"\n')
        shutil.copyfile(COUNTER, work / "allocations.rs")
        # Positive counter control: a separate local executable grows an
        # ordinary integer list inside the measured region. No timing row.
        evidence["allocation_control"] = []
        if not args.skip_count:
            control = work / "allocation_control.hl"
            control.write_text('''def!rs probe(done Bool):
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
''')
            evidence["allocation_control_source_sha256"] = sha(control)
            for profile in ("dev", "prod"):
                binary = work / f"allocation_control_{profile}"
                command([str(legacy), "build", control.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
                run = subprocess.run([*prefix, str(binary)], cwd=work, env=env, text=True, capture_output=True, check=True)
                fields = run.stderr.strip().split()
                if run.stdout.strip() != "32 496" or len(fields) != 2 or not all(field.isdecimal() and int(field) > 0 for field in fields):
                    raise ValueError((profile, "allocation counter positive control", run.stdout, run.stderr))
                evidence["allocation_control"].append({
                    "profile": profile, "calls": int(fields[0]), "requested_bytes": int(fields[1]),
                    "observed": [32, 496], "binary_sha256": sha(binary),
                })
        for name in args.cases:
            expected = oracle(name)
            binaries = {"go": [str(reference), name]}
            result = {
                "calls": CASES[name][0], "python_expected": expected,
                "generated_source_sha256": {}, "binary_sha256": {}, "warmups": [],
                "timings": [], "allocation_counter": [],
            }
            for counted in ([False] if args.skip_count else [False, True]):
                mode = "counted" if counted else "timed"
                src = work / f"{name}_{mode}.hl"
                src.write_text(source(name, counted))
                result["generated_source_sha256"][mode] = sha(src)
                for profile in ("dev", "prod"):
                    binary = work / f"{name}_{profile}_{mode}"
                    command([str(legacy), "build", src.name, "-p", profile, "-o", str(binary)], cwd=work, env=env)
                    result["binary_sha256"][f"{profile}_{mode}"] = sha(binary)
                    if counted:
                        run = subprocess.run([*prefix, str(binary)], cwd=work, env=env, text=True, capture_output=True, check=True)
                        fields = run.stderr.strip().split()
                        if len(fields) != 2 or not all(field.isdecimal() for field in fields):
                            raise ValueError((name, profile, run.stderr))
                        result["allocation_counter"].append({
                            "profile": profile, "calls": int(fields[0]), "requested_bytes": int(fields[1]),
                            "observed": verify(name, run.stdout, expected),
                        })
                    else:
                        binaries[profile] = [str(binary)]
            def measure(language):
                begin = time.perf_counter_ns()
                run = subprocess.run([*prefix, *binaries[language]], cwd=work, env=env, text=True, capture_output=True, check=True)
                ns = time.perf_counter_ns() - begin
                if ns <= 0 or run.stderr:
                    raise ValueError((name, language, ns, run.stderr))
                return {"language": language, "ns": ns, "observed": verify(name, run.stdout, expected)}
            languages = ("dev", "prod", "go")
            for language in languages:
                result["warmups"].append(measure(language))
            for iteration in range(args.repeats):
                order = languages[iteration % 3:] + languages[:iteration % 3]
                for language in order:
                    row = measure(language)
                    row["round"] = iteration
                    result["timings"].append(row)
            result["summary_ns"] = {
                language: {
                    "median": statistics.median(times), "min": min(times), "max": max(times),
                }
                for language in languages
                for times in [[row["ns"] for row in result["timings"] if row["language"] == language]]
            }
            evidence["workloads"][name] = result
            print(name, result["summary_ns"], result["allocation_counter"], flush=True)
            # Archive each completed workload, never pretend a partial run is complete.
            evidence["complete"] = list(evidence["workloads"]) == args.cases
            output.write_text(json.dumps(evidence, indent=2) + "\n")


if __name__ == "__main__":
    main()
