"""Independent exact references for F1-F4 and before/after inverse checks."""
from fractions import Fraction as F
import math
import os
from pathlib import Path
import random
from statistics import NormalDist
import subprocess
import sys
import tempfile

from extended import literal, series
from inverse_fit import D, quantile

BASE = "e8a52848b51df3943f55f21e5e7a565b92dfadf2"
HEADER = """import stats

def!rs bits(number U64) -> F64:
    return rs(number) -> F64 { f64::from_bits(number) }

def windows(xs Slice[F64], width Int):
    output := stats:moving_mean(xs, width) || []
    for value in output:
        print(value)

def corrected(xs Slice[F64], ws Slice[F64]):
    match stats:weighted(xs, ws):
        Ok(result):
            sample := result.sample_variance || -1.0
            print(sample)
        Err(error): print(error)

def paired(xs Slice[F64], ys Slice[F64]):
    first := stats:covariance(xs, ys, 1) || -1.0
    second := stats:covariance(ys, xs, 1) || -1.0
    print(first, second)

def slope(xs Slice[F64], ys Slice[F64]):
    match stats:linear_regression(xs, ys):
        Ok(line): print(line.slope)
        Err(error): print(error)

def inverse(probabilities Slice[F64]):
    normal := stats:NormalDist(0.0, 1.0)
    for probability in probabilities:
        value := stats:inv_cdf(normal, probability) || -999.0
        print(value)

def main():
"""


def row(xs):
    return series(xs).replace("from_bits(", "bits(")


def cases():
    source = [HEADER]
    expected = []
    rng = random.Random(20261229)
    values = [2.**110, 2.**55, 1., 1., 1., -2.**55, -2.**110]
    values += [math.ldexp(rng.choice([-3., 1., 5.]), rng.randrange(-970, 970))
               for _ in range(75)]
    values += [1e30, 1., 1e-30, -1e30, -1., 1e-30]
    for width in [1, 2, 3, 5, 6, 8, 17, 33, 64, len(values)]:
        source.append(f"    windows({row(values)}, {width})\n")
        for i in range(len(values)-width+1):
            total = sum(map(F, values[i:i+width]))
            expected.append(("F1", float(total/width)))
    for shift in [-450, -100, 0, 500]:
        for high in [1., 1.125, 1.5, 1.875]:
            small, large = math.ldexp(1., -600+shift), math.ldexp(high, 474+shift)
            for xs, ws in [([0., 3.], [small, large]), ([3., 0.], [large, small]),
                           ([7., -4., 1.], [small, 2*small, large])]:
                source.append(f"    corrected({row(xs)}, {row(ws)})\n")
                # Pairwise identity, independent of both mean and online divisors.
                pairs = [(F(ws[i])*F(ws[j]), (F(xs[i])-F(xs[j]))**2)
                         for i in range(len(xs)) for j in range(i)]
                expected.append(("F2", float(sum(w*d for w, d in pairs)/(2*sum(w for w, d in pairs)))))
    for exponent in [-1022, -1015, -985, -971, -800, -500]:
        base = 2.**exponent
        unit = math.ulp(base)
        for large in [1e308, -2.**700, 2.**220, 1.]:
            xs = [base, base+unit, base+unit]
            ys = [0., large, large]
            source.append(f"    paired({row(xs)}, {row(ys)})\n")
            expected.extend([("F3", float(F(unit)*F(large)/3))]*2)
        for step in [1, 3, 7, 17]:
            for delta in [0, 30, 400, 900]:
                xs = [base, base+step*unit]
                start = math.ldexp(base, delta)
                ys = [start, math.nextafter(start, 0.)]
                for aa, bb in [(xs, ys), (ys, xs)]:
                    source.append(f"    slope({row(aa)}, {row(bb)})\n")
                    exact = (F(bb[1])-F(bb[0]))/(F(aa[1])-F(aa[0]))
                    expected.append(("F4", float(exact)))
    return "".join(source), expected


def probabilities():
    grid = {i/1024 for i in range(1, 1024)}
    grid.update(2.**-i for i in range(1, 1075))
    for p in (0.0625, 0.075, 0.5, 0.925, 0.9375, math.exp(-36), 1-math.exp(-36), 0.01, 0.99):
        for direction in (0., 1.):
            value = p
            for _ in range(12):
                if 0.0 < value < 1.0:
                    grid.add(value)
                value = math.nextafter(value, direction)
    return sorted(grid)


def run(compiler, root, profile, text, previous=False):
    env = dict(os.environ, LEGACY_CACHE=str(root / ("old" if previous else "new")))
    env.pop("LEGACY_STDLIB", None)
    if previous:
        env["LEGACY_STDLIB"] = str(root/"stdlib")
    (root/"app.hl").write_text(text)
    return subprocess.check_output([compiler, "run", "app.hl", "-p", profile],
                                   cwd=root, env=env, text=True).splitlines()


def main():
    compiler = Path(sys.argv[1]).resolve()
    source, expected = cases()
    grid = probabilities()
    inverse = HEADER + "".join(f"    inverse({row(grid[i:i+100])})\n"
                               for i in range(0, len(grid), 100))
    reference = [NormalDist().inv_cdf(p) for p in grid]
    # Compute the full grid at 80 decimal digits as a second oracle.
    exact = []
    for p in grid:
        value = float(quantile(D(min(p, 1-p))))
        exact.append(-value if p < 0.5 else value)
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root/"legacy.toml").write_text('name = "stats_revision"\n')
        archive = subprocess.check_output(["git", "archive", BASE, "stdlib"],
                                          cwd=Path(__file__).resolve().parents[4],
                                          env=dict(os.environ, GIT_NO_LAZY_FETCH="1",
                                                   GIT_TERMINAL_PROMPT="0"))
        subprocess.run(["tar", "-xf", "-"], cwd=root, input=archive, check=True)
        for profile in ("dev", "prod"):
            rows = run(compiler, root, profile, source)
            results = []
            for line in rows:
                values = list(map(float, line.split()))
                if len(values) == 2:
                    assert values[0] == values[1], line
                results.extend(values)
            for i, (actual, (tag, target)) in enumerate(zip(results, expected, strict=True)):
                assert abs(actual-target) <= 5*math.ulp(target), (profile, tag, i, actual, target)
            print(profile, len(results), "exact F1–F4 values passed")
            for previous in [True, False]:
                actual = list(map(float, run(compiler, root, profile, inverse, previous)))
                errors = [abs(x-y)/math.ulp(y) for x, y in zip(actual, reference, strict=True)]
                assert max(errors) <= 8, (profile, max(errors), grid[errors.index(max(errors))])
                ulps = [abs(actual[i]-y)/math.ulp(y) for i, y in enumerate(exact)]
                assert max(ulps) <= 3, (profile, max(ulps))
                if not previous:
                    assert all(a <= b for a, b in zip(actual, actual[1:]))
                    assert max(ulps) <= previous_max and sum(ulps) <= previous_sum
                previous_max, previous_sum = max(ulps), sum(ulps)
                print(profile, "previous" if previous else "new", len(grid),
                      "max ULP vs statistics", max(errors), len(exact),
                      "max ULP vs Decimal", max(ulps), "mean", sum(ulps)/len(grid), "worst",grid[ulps.index(max(ulps))])


if __name__ == "__main__":
    main()
