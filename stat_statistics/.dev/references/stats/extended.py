"""Optional Python 3.11+ oracle for the stat_statistics package."""
from fractions import Fraction
import math
import os
from pathlib import Path
import random
import statistics
import subprocess
import sys
import tempfile

import online


def literal(value):
    return f"from_bits({online.f64_bits(value)})"


def series(values):
    return "[" + ", ".join(map(literal, values)) + "]"


HEADER = """import "stat_statistics" as stats

def!rs from_bits(bits U64) -> F64:
    return rs(bits) -> F64 { f64::from_bits(bits) }

def part(data Slice[F64]) -> Result[stats:Accumulator, stats:StatsErr]:
    state := stats:accumulator()
    for value in data:
        _ := stats:push(state!mut, value)?
    return state

def combine(data Slice[F64], cut Int):
    left := part(data[0..cut]) || stats:accumulator()
    right := part(data[cut..len(data)]) || stats:accumulator()
    state := stats:merge(left, right) || stats:accumulator()
    match stats:finish(state):
        Ok(result):
            print(result.count, result.sum, result.min, result.max, result.mean, result.sample_variance, result.population_variance, result.sample_stddev, result.population_stddev)
        Err(error): print(error)

def describe(xs Slice[F64], ys Slice[F64], weights Slice[F64]):
    match stats:weighted(xs, weights):
        Ok(result):
            sample := result.sample_variance || -1.0
            print(result.mean, result.population_variance, sample)
        Err(error): print(error)
    match stats:quartiles(xs):
        Ok(result): print(result.lower, result.median, result.upper, result.iqr)
        Err(error): print(error)
    dispersion := stats:variance(xs, None, 1) || -1.0
    deviation := stats:stddev(xs, None, 0) || -1.0
    center := stats:mean(xs) || -1.0
    print(dispersion, deviation, center)
    match stats:linear_regression(xs, ys):
        Ok(line):
            covariance := stats:covariance(xs, ys, 1) || -1.0
            correlation := stats:correlation(xs, ys) || -2.0
            print(line.slope, line.intercept, covariance, correlation)
        Err(error): print(error)

def means(data Slice[F64]):
    geometric := stats:geometric_mean(data) || -1.0
    harmonic := stats:harmonic_mean(data) || -1.0
    print(geometric, harmonic)

def normal(score F64, probability F64):
    dist := stats:NormalDist(0.0, 1.0)
    density := stats:pdf(dist, score) || -1.0
    cumulative := stats:cdf(dist, score) || -1.0
    quantile := stats:inv_cdf(dist, probability) || -99.0
    print(density, cumulative, quantile)

def main():
"""


def moments(values, weights):
    xs = list(map(Fraction, values))
    ws = list(map(Fraction, weights))
    mass = sum(ws)
    center = sum(x*w for x, w in zip(xs, ws)) / mass
    numerator = sum(w*(x-center)**2 for x, w in zip(xs, ws))
    divisor = mass - sum(w*w for w in ws) / mass
    return float(center), float(numerator/mass), float(numerator/divisor) if divisor else -1.0


def fixtures():
    code = [HEADER]
    merged, expected = [], []
    for row in online.cases():
        for cut in sorted({0, 1, len(row)//2, len(row)-1, len(row)}):
            code.append(f"    combine({series(row)}, {cut})\n")
            merged.append(row)
    rng = random.Random(20261229)
    for count in range(2, 35):
        xs = rng.sample(range(-1000, 1000), count)
        ys = rng.sample(range(-1000, 1000), count)
        weights = [rng.randrange(8) for _ in xs]
        weights[0] = 3
        code.append(f"    describe({series(xs)}, {series(ys)}, {series(weights)})\n")
        expected.append(moments(xs, weights))
        lower, middle, upper = statistics.quantiles(xs, method="inclusive")
        expected.append((lower, middle, upper, upper - lower))
        expected.append((statistics.variance(xs), statistics.pstdev(xs), statistics.mean(xs)))
        line = statistics.linear_regression(xs, ys)
        expected.append((*line, statistics.covariance(xs, ys), statistics.correlation(xs, ys)))
    for xs, ws in [
        ([1e16, 1, -1e16], [1, 1, 1]),
        ([3e16, 1, -1e16], [1, 1, 3]),
        ([1e16, 1e16+2, 1e16+6], [1, 2, 3]),
        ([1, 3], [1e-300, 1]),
        ([1, 3], [1e308, 1e308]),
        ([1, 3], [5e-324, 5e-324]),
        ([0, 1.8e154], [1, 1]),
        ([1, 3], [1, 0]),
    ]:
        code.append(f"""    match stats:weighted({series(xs)}, {series(ws)}):
        Ok(result):
            sample := result.sample_variance || -1.0
            print(result.mean, result.population_variance, sample)
        Err(error): print(error)
""")
        expected.append(moments(xs, ws))
    for values in [[1, 2, 4], [1e-200, 1e200], [2, 3, 5, 6, 9], [0.1]*7]:
        code.append(f"    means({series(values)})\n")
        expected.append((statistics.geometric_mean(values), statistics.harmonic_mean(values)))
    dist = statistics.NormalDist()
    for score, prob in zip([-37, -12, -8, -2, -0.5, 0, 1, 2, 12, 37],
                           [1e-300, 1e-30, 1e-12, 0.001, 0.25, 0.5, 0.75, 0.95, 0.999, 1-2**-53]):
        code.append(f"    normal({literal(score)}, {literal(prob)})\n")
        # NormalDist.cdf via 1+erf would round the negative tail to zero.
        expected.append((dist.pdf(score), math.erfc(-score/math.sqrt(2))/2, dist.inv_cdf(prob)))
    # Include the branch transition, both adjacent floats at 1/2,
    # and the full binary exponent range including the least subnormal.
    grid = [i/256 for i in range(1, 256)] + [2.0**-k for k in range(1, 1075, 7)]
    grid += [5e-324, 0.01, 0.99, math.nextafter(0.01, 0.0), math.nextafter(0.5, 0.0),
             math.nextafter(0.5, 1.0)]
    for prob in grid:
        code.append(f"    normal(0.0, {literal(prob)})\n")
        expected.append((dist.pdf(0.0), 0.5, dist.inv_cdf(prob)))
    return "".join(code), merged, expected


def main():
    compiler = Path(sys.argv[1]).resolve()
    source, merged, expected = fixtures()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "phos.toml").write_text('name = "stats_extended"\n')
        packages = Path(__file__).resolve().parents[4]
        for package in ["stat_statistics"]:
            subprocess.run([compiler, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        (root / "main.phos").write_text(source)
        env = dict(os.environ, PHOS_HOME=str(root / "cache"))
        env.pop("PHOS_STDLIB", None)
        for profile in ("dev", "prod"):
            output = subprocess.check_output([compiler, "run", "main.phos", "-p", profile],
                                             cwd=root, env=env, text=True)
            rows = output.splitlines()
            assert len(rows) == len(merged) + len(expected)
            for index, values in enumerate(merged):
                online.check(rows[index], values, index)
            for line, targets in zip(rows[len(merged):], expected, strict=True):
                for actual, target in zip(map(float, line.split()), targets, strict=True):
                    assert math.isclose(actual, target, rel_tol=2e-12, abs_tol=0), (line, targets)
            print(profile, len(merged), "partitions,", len(expected), "independent rows passed")


if __name__ == "__main__":
    main()
