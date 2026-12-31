"""Reproduce the three Legacy inverse-normal rational approximations.

Optional offline tool, no third-party imports. Fit P/Q at Chebyshev nodes
in Decimal, splitting the final coefficients into binary64 high and low parts.
"""
from decimal import Decimal as D, getcontext
from math import cos, pi
from statistics import NormalDist

getcontext().prec = 80
HALF = D("0.5")
ROOT = D("2.506628274631000502415765284811045253006986740609938316629923576342293654607842")


def upper(z, density):
    if z >= 5:
        # Laplace's continued fraction for the Mills ratio.
        ratio = z
        for k in range(400, 0, -1):
            ratio = z + k / ratio
        return density / ratio
    # Integrate the power series of exp(-x^2/2).
    term = total = z
    for k in range(1, 200):
        term *= -z*z / (2*k)
        total += term / (2*k+1)
        if abs(term) < D("1e-75"):
            break
    return HALF - total / ROOT


def quantile(p):
    z = D(-NormalDist().inv_cdf(float(p)))
    for _ in range(4):
        density = (-z*z/2).exp() / ROOT
        z += (upper(z, density) - p) / density
    return z


def fit(start, stop, degree, target):
    size = 2*degree + 1
    rows = []
    for i in range(size):
        x = (stop - start) * (1 + D(cos((i+0.5)*pi/size))) / 2
        y = target(start+x)
        powers = [x**j for j in range(degree+1)]
        rows.append(powers + [-y*v for v in powers[1:]] + [y])
    # Interpolate P - y Q = 0 with Q(0) = 1.
    for i in range(size):
        pivot = max(range(i, size), key=lambda k: abs(rows[k][i]))
        rows[i], rows[pivot] = rows[pivot], rows[i]
        rows[i] = [v / rows[i][i] for v in rows[i]]
        for k in range(size):
            if k != i:
                rows[k] = [a-rows[k][i]*b for a, b in zip(rows[k], rows[i])]
    coeff = [row[-1] for row in rows]
    return coeff[:degree+1], [D(1)] + coeff[degree+1:]


def central(x):
    delta = (D("0.19140625")-x).sqrt()
    return quantile(HALF-delta) / delta


def tail(x):
    return quantile((-x*x).exp())


def emit(name, start, stop, degree, target):
    top, bottom = fit(D(start), D(stop), degree, target)
    assert all(v > 0 for v in bottom)
    def split(c):
        def literal(v):
            number = format(D(str(float(v))), 'f')
            return number if '.' in number else number+'.0'
        return literal(c) + ', ' + literal(c-D(float(c)))

    print(f"def {name}(arg F64, multiplier F64) -> F64:")
    for var, coefficients in [("top", top), ("bottom", bottom)]:
        print(f"    {var} := Total({split(coefficients[-1])})")
        for value in reversed(coefficients[:-1]):
            print(f"    advance({var}!mut, arg, {split(value)})")
    print("    return quotient(top, bottom, multiplier)\n")


if __name__ == "__main__":
    emit("central_score", "0", "0.19140625", 9, central)
    emit("moderate_score", "1.6", "6", 9, tail)
    emit("outer_score", "6", "27.3", 8, tail)
