"""Check complete sliding windows against independently summed binary rationals."""
from fractions import Fraction
import math
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile

from online import f64_bits
from revision import HEADER, row, run

BASE = "3bd5420f88b289b618d07a806aa4b2d6ea3ad562"


def series():
    maximum = sys.float_info.max
    tiny = math.ulp(0.)
    unit = 2.**1023
    half = unit / 2
    yield [maximum]*65
    yield [-maximum]*65
    yield ([maximum]*6 + [-maximum]*2 + [3*tiny]*2 + [maximum]*2)*4
    yield [maximum, maximum, 2.**110, 2.**55, 1., 1.,
           -maximum, -maximum, -2.**110, -2.**55]*5
    # Cover both neighbours of the carry thresholds, both signs and
    # carries reversing when the outgoing observation leaves the window.
    boundaries = [math.nextafter(v, d) for v in (half, unit, 1.5*unit)
                  for d in (0., v, maximum)]
    yield (boundaries + [tiny]*10 + [-x for x in boundaries])*3
    rng = random.Random(20261229)
    values = [maximum, -maximum, tiny, -tiny, 1., -1., 0.]
    values += boundaries + [-x for x in boundaries]
    for _ in range(3):
        data = [rng.choice(values) if rng.random() < 0.6
                else math.ldexp(rng.uniform(-1., 1.), rng.randrange(-1074, 1025))
                for _ in range(128)]
        yield data + [-x for x in data]


def cases():
    source = [HEADER]
    expected = []
    for index, xs in enumerate(series()):
        source.append(f"    data{index} := {row(xs)}\n")
        exact = list(map(Fraction, xs))
        widths = [1, 2, 3, 4, 6, 7, 10, 15, 16, 31, len(xs)//2, len(xs)-1, len(xs)]
        for width in widths:
            source.append(f"    windows(data{index}, {width})\n")
            for start in range(len(xs)-width+1):
                target = float(sum(exact[start:start+width])/width)
                expected.append((index, width, start, target))
    return "".join(source), expected


def rank(value):
    # Signed count of representable steps from zero, including subnormals.
    assert math.isfinite(value)
    bits = f64_bits(abs(value))
    return -bits if value < 0 else bits


def main():
    source, expected = cases()
    compiler = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root/"legacy.toml").write_text('name = "stats_windows"\n')
        archive = subprocess.check_output(["git", "archive", BASE, "stdlib"],
                                          cwd=Path(__file__).resolve().parents[4],
                                          env=dict(os.environ, GIT_NO_LAZY_FETCH="1",
                                                   GIT_TERMINAL_PROMPT="0"))
        subprocess.run(["tar", "-xf", "-"], cwd=root, input=archive, check=True)
        for profile in ("dev", "prod"):
            previous = run(compiler, root, profile, source, previous=True)
            current = run(compiler, root, profile, source)
            errors = []
            for old, new, case in zip(previous, current, expected, strict=True):
                target = case[-1]
                before = abs(rank(float(old)) - rank(target))
                after = abs(rank(float(new)) - rank(target))
                assert after <= min(1, before), (case, old, new, before, after)
                errors.append((before, after))
            print(profile, len(errors), "windows, max steps before/after",
                  max(a for a, _ in errors), max(b for _, b in errors),
                  "improved", sum(b < a for a, b in errors),
                  "exact", sum(b == 0 for _, b in errors))


if __name__ == "__main__":
    main()
