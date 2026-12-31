"""Optional independent exact-rational F64 reference; standard Python only."""
import argparse
from fractions import Fraction
import itertools
import math
from pathlib import Path
import random
import struct
import subprocess
import tempfile
import os

HEADER = """from "stat_statistics" import accumulator, push, finish

def!rs from_bits(bits U64) -> F64:
    return rs(bits) -> F64 { f64::from_bits(bits) }

def report(data Slice[F64]):
    state := accumulator()
    for value in data:
        accepted := push(state!mut, value) || false
        if not accepted:
            print("unexpected rejected push")
            return
    snapshot := finish(state)
    match snapshot!take:
        Ok(result):
            print(result.count, result.sum, result.min, result.max, result.mean, result.sample_variance, result.population_variance, result.sample_stddev, result.population_stddev)
        Err(error): print(error)

def main():
"""


def cases():
    maximum = float.fromhex("0x1.fffffffffffffp1023")
    result = [list(p) for sign in (1, -1) for p in itertools.permutations(
        [sign * 1e16, sign * 1.0, -sign * 1e16])]
    result += [[maximum], [maximum, maximum], [-maximum] * 7,
               [1e16 + i for i in (0, 2, 4, 6)],
               [1e16 + i for i in (6, 4, 2, 0)],
               [0.0, 1.8e154], [1e-150, 2e-150, 3e-150],
               [float.fromhex("0x0.0000000000001p-1022")] * 3,
               [7.0], [42.0] * 257]
    rng = random.Random(20261228)
    for i in range(32):
        offset = (0, 1e12, -1e15, 1e16)[i % 4]
        result.append([float(offset + rng.randint(-10000, 10000)) for _ in range(2 + i)])
    return result


def f64_bits(value):
    return struct.unpack(">Q", struct.pack(">d", value))[0]


def optional(token):
    if token == "None":
        return None
    if not (token.startswith("Some(") and token.endswith(")")):
        raise AssertionError(f"invalid optional: {token}")
    return float(token[5:-1])


def rounded(value):
    try:
        return float(value)
    except OverflowError:
        return None


def check(line, values, index):
    count, total, low, high, mean, sample, pop, sample_std, pop_std = line.split()
    data = list(map(Fraction.from_float, values))
    n = len(data)
    expected_total = sum(data)
    expected_mean = expected_total / n
    centered = sum((x - expected_mean) ** 2 for x in data)
    expected_sample = rounded(centered / (n - 1)) if n > 1 else None
    expected_pop = rounded(centered / n)
    assert int(count) == n
    assert float(low) == min(values) and float(high) == max(values)
    got_total = optional(total)
    want_total = rounded(expected_total)
    if want_total is None:
        assert got_total is None, (index, line)
    else:
        assert got_total is not None and abs(got_total - want_total) <= 4 * math.ulp(want_total), (index, line)
    want_mean = rounded(expected_mean)
    assert abs(float(mean) - want_mean) <= 4 * math.ulp(want_mean), (index, line)
    for actual, expected in ((optional(sample), expected_sample),
                             (float(pop), expected_pop),
                             (optional(sample_std), None if expected_sample is None else math.sqrt(expected_sample)),
                             (float(pop_std), math.sqrt(expected_pop))):
        if expected is None:
            assert actual is None, (index, line)
        else:
            assert actual is not None and math.isfinite(actual) and math.isclose(actual, expected, rel_tol=1e-12, abs_tol=0), (index, actual, expected)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--compiler", type=Path, required=True)
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    rows = cases()
    with tempfile.TemporaryDirectory(prefix="legacy-stats-online-") as directory:
        root = Path(directory)
        (root / "phos.toml").write_text('name = "stats_reference"\n')
        packages = Path(__file__).resolve().parents[4]
        for package in ["stat_statistics"]:
            subprocess.run([compiler, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        (root / "main.phos").write_text(HEADER + "".join(
            "    report([" + ", ".join(f"from_bits({f64_bits(value)})" for value in row) + "])\n"
            for row in rows))
        env = dict(os.environ, PHOS_HOME=str(root / "cache"))
        env.pop("PHOS_STDLIB", None)
        for profile in ("dev", "prod"):
            result = subprocess.run([compiler, "run", "main.phos", "-p", profile], cwd=root,
                                    env=env, capture_output=True, text=True, check=True)
            assert not result.stderr, result.stderr
            lines = result.stdout.splitlines()
            assert len(lines) == len(rows)
            for index, (line, values) in enumerate(zip(lines, rows)):
                check(line, values, index)
            print(f"{profile}: {len(rows)} exact-rational reference cases PASS")


if __name__ == "__main__":
    main()
