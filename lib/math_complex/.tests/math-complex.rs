use super::cli_project::Project;
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, LN_2, PI};
use std::fmt::Write;

const PROGRAM: &str = r#"import "phos_libs":math_numerics as math
import "phos_libs":math_big_numbers as num
import "phos_libs":math_complex as c
from "phos_libs":math_complex import Complex

def show(value Complex):
    print(value.real, value.imaginary)

def exercise() -> Result[Bool, Str]:
    sample := c:checked(0.75, -1.25)?
    legacy := num:Complex(sample.real, sample.imaginary)
    converted := c:checked(legacy.real, legacy.imaginary)?
    coords := c:polar(converted)?
    zero := Complex(0.0, 0.0)
    one := Complex(1.0, 0.0)
    above := Complex(-2.0, 0.0)
    below := Complex(-2.0, -0.0)
    power := math:ldexp(1.0, 1023)?
    huge := math:ldexp(1.9999999999999998, 1023)?
    infinity := power * 2.0
    invalid := infinity - infinity
    tiny := math:nextafter(0.0, 1.0)?
    maximum := Complex(huge, huge)
    minimum := Complex(tiny, tiny)
    small := math:ldexp(1.125, -537)?
    short_axis := math:ldexp(1.0, -26)?
    bound := math:ldexp(1.0, 128)?
    lower := math:ldexp(1.0, -128)?
    wide := math:ldexp(1.0, 900)?
    thin := math:ldexp(1.0, -200)?
    high := math:ldexp(1.0, 600)?
    low := math:ldexp(1.0, -900)?
    last := math:ldexp(1.0, -397)?
    medium := math:ldexp(1.0, 400)?
    edge := math:ldexp(1.0, 768)?
    exponent := 1.3333333333333333
    successor := math:nextafter(exponent, 2.0)?
    epsilon := 0.0000000000000000000000000001
    print(c:phase(Complex(-0.0, -0.0))? == -math:pi(), math:signbit(c:phase(Complex(0.0, -0.0))?))
    print(c:magnitude(Complex(3.0, 4.0))?, c:compare_magnitude(Complex(3.0, 4.0), Complex(5.0, 0.0))?)
    print(c:compare_magnitude(maximum, Complex(huge, huge * 0.75))?, c:compare_magnitude(Complex(huge, 0.0), Complex(huge, tiny))?)
    print(c:compare_magnitude(minimum, Complex(tiny, 0.0))?, c:compare_magnitude(Complex(3.0, 4.0), Complex(5.0, tiny))?)
    ordinary := c:project(sample)
    flipped := c:conjugate(above)
    print(ordinary.real, ordinary.imaginary, flipped.real, math:signbit(flipped.imaginary))
    projected := c:project(Complex(-infinity, -2.0))
    other := c:project(Complex(invalid, -infinity))
    unchanged := c:project(Complex(invalid, 2.0))
    print(projected.real == infinity, projected.imaginary == 0.0, math:signbit(projected.imaginary))
    print(other.real == infinity, other.imaginary == 0.0, math:signbit(other.imaginary))
    print(math:is_nan(unchanged.real), unchanged.imaginary, c:finite(maximum), c:finite(other))
    show(c:pow(Complex(edge, 1.0), Complex(exponent, 0.0))?)
    show(c:pow(Complex(edge, -1.0), Complex(exponent, 0.0))?)
"#;

const ERRORS: &[&str] = &[
    "sin(Complex(invalid, 0.5))",
    "sin(Complex(0.5, infinity))",
    "log(Complex(0.5, invalid))",
    "div(sample, unchanged)",
    "div(other, sample)",
    "mul(unchanged, sample)",
    "cot(zero)",
    "checked(invalid, 1.0)",
    "div(one, zero)",
    "inverse(zero)",
    "inverse(minimum)",
    "add(maximum, maximum)",
    "sub(maximum, Complex(-huge, 0.0))",
    "mul(maximum, maximum)",
    "log(zero)",
    "root(one, 0)",
    "root(one, -1)",
    "pow(zero, below)",
    "pow(zero, sample)",
    "atanh(one)",
    "atanh(Complex(-1.0, 0.0))",
    "atan(Complex(0.0, 1.0))",
    "atan(Complex(-0.0, -1.0))",
    "exp(Complex(710.0, 0.0))",
    "sin(Complex(0.0, 800.0))",
    "rect(-1.0, 0.0)",
    "rect(0.0, infinity)",
    "phase(other)",
    "magnitude(maximum)",
    "polar(unchanged)",
    "compare_magnitude(other, one)",
    "asin(unchanged)",
    "sqrt(other)",
    "tanh(unchanged)",
    "mul(zero, other)",
    "pow(Complex(wide, thin), Complex(1.5, 0.0))",
    "pow(Complex(edge, 1.0), Complex(successor, 0.0))",
    "pow(Complex(edge, -1.0), Complex(successor, 0.0))",
    "pow(other, zero)",
];

#[test]
fn complex_in_dev_and_prod() {
    let project = Project::new("math-complex");
    let references = cases();
    let mut source = PROGRAM.to_owned();
    for (call, _, _) in &references {
        writeln!(source, "    show(c:{call}?)").unwrap();
    }
    for (index, call) in ERRORS.iter().enumerate() {
        writeln!(
            source,
            "    outcome_{index} := c:{call}
    match outcome_{index}!take:
        Err(reason):
            print(len(reason) > 0)
        Ok(_result):
            print(false)"
        )
        .unwrap();
    }
    // Reuse both operands after successful calculations and consumed errors.
    source.push_str(
        r#"    print(sample.real, sample.imaginary, one.real, one.imaginary)
    print(maximum.real == huge, maximum.imaginary == huge, math:signbit(below.imaginary))
    return true

def main():
    ok := exercise() || false
    print(ok)
"#,
    );
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(
            output.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        let mut lines = stdout.lines();
        for expected in [
            "true true",
            "5 0",
            "1 -1",
            "1 -1",
            "0.75 -1.25 -2 true",
            "true true true",
            "true true true",
            "true 2 true false",
        ] {
            assert_eq!(lines.next(), Some(expected), "{profile}");
        }
        // For x = 2^768 and binary64 p = 4/3 rounded down, 768p = 1024 - 2^-44.
        // Decimal (90 digits) gives x^p and p*x^(p-1) below. Higher terms
        // change each component by less than 2^-1535 relatively.
        for sign in [1.0, -1.0] {
            let mut fields = lines.next().unwrap().split_whitespace();
            for expected in [1.797693134862245e308_f64, sign * 1.543894523164155e77] {
                let actual = fields.next().unwrap().parse::<f64>().unwrap();
                assert!(
                    actual.to_bits().abs_diff(expected.to_bits()) <= 4,
                    "{profile}: pow near overflow got {actual:e}, expected {expected:e}"
                );
            }
            assert_eq!(fields.next(), None);
        }
        for &(call, real, imag) in &references {
            let line = lines
                .next()
                .unwrap_or_else(|| panic!("{profile}: missing {call}"));
            let mut fields = line.split_whitespace();
            for expected in [real, imag] {
                let actual = fields
                    .next()
                    .and_then(|s| s.parse::<f64>().ok())
                    .unwrap_or_else(|| panic!("{profile}: {call} returned {line}"));
                assert_component(actual, expected, call, profile);
            }
            assert_eq!(fields.next(), None);
        }
        for call in ERRORS {
            assert_eq!(
                lines.next(),
                Some("true"),
                "{profile}: expected error for {call}"
            );
        }
        assert_eq!(lines.next(), Some("0.75 -1.25 1 0"), "{profile}");
        assert_eq!(lines.next(), Some("true true true"), "{profile}");
        assert_eq!(lines.next(), Some("true"));
        assert_eq!(lines.next(), None);
    }
}

// CPython 3.15.3 cmath at 0.75 - 1.25i, plus exact arithmetic,
// limits and branch values. No runtime dependency on Python or Go.
fn cases() -> Vec<(&'static str, f64, f64)> {
    let tiny = f64::from_bits(1);
    let huge = f64::MAX;
    let cut = 2.0_f64.acosh();
    let pole = 0.5 * 3.0_f64.ln();
    vec![
        ("add(sample, one)", 1.75, -1.25),
        ("sub(sample, one)", -0.25, -1.25),
        ("mul(sample, sample)", -1.0, -1.875),
        ("div(sample, Complex(1.0, 1.0))", -0.25, -1.0),
        ("inverse(Complex(3.0, 4.0))", 0.12, -0.16),
        ("rect(coords.radius, coords.angle)", 0.75, -1.25),
        ("sqrt(sample)", 1.050651696260784, -0.594868882070379),
        ("log(sample)", 0.3768859011881901, -1.0303768265243125),
        ("log10(sample)", 0.16367946719316517, -0.44748697004049304),
        ("exp(sample)", 0.6675374464291316, -2.009000454940949),
        (
            "pow(sample, Complex(-0.5, 0.25))",
            0.8786955151528482,
            0.6133653649514162,
        ),
        ("root(sample, 3)", 1.0676384445154141, -0.38182318829770484),
        ("sin(sample)", 1.287222910026492, -1.1721063598927026),
        ("cos(sample)", 1.381738730634259, 1.0919301355539748),
        ("inverse(one)", 1.0, -0.0),
        ("cot(sample)", 0.16456098056351956, 0.9981279057845646),
        ("tan(sample)", 0.16080778591620648, -0.9753632850312357),
        ("asin(sample)", 0.4532761776387939, -1.1323936316053083),
        ("acos(sample)", 1.1175201491561026, 1.1323936316053083),
        ("atan(sample)", 1.1071487177940904, -0.5493061443340549),
        ("sinh(sample)", 0.2592948545511628, -1.2286345240950955),
        ("cosh(sample)", 0.40824259187796885, -0.7803659308458533),
        ("tanh(sample)", 1.3726075705337832, -0.38579595260975064),
        ("asinh(sample)", 1.0317185344477804, -0.9117382909684876),
        ("acosh(sample)", 1.1323936316053083, -1.1175201491561026),
        ("atanh(sample)", 0.26149213879567196, -0.9968251264639186),
        ("root(sample, 1)", 0.75, -1.25),
        ("root(below, 2)", 0.0, -2.0_f64.sqrt()),
        ("root(zero, 3)", 0.0, 0.0),
        ("pow(Complex(0.0, 1.0), Complex(4.0, 0.0))", 1.0, 0.0),
        ("atanh(Complex(-0.0, huge))", -0.0, FRAC_PI_2),
        ("log(Complex(1.0, -0.0))", 0.0, -0.0),
        ("sqrt(above)", 0.0, 2.0_f64.sqrt()),
        ("sqrt(below)", 0.0, -2.0_f64.sqrt()),
        ("sqrt(Complex(-0.0, -0.0))", 0.0, -0.0),
        ("log(above)", LN_2, PI),
        ("log(below)", LN_2, -PI),
        ("pow(below, Complex(0.5, 0.0))", 0.0, -2.0_f64.sqrt()),
        ("pow(above, Complex(-3.0, 0.0))", -0.125, -0.0),
        ("pow(zero, zero)", 1.0, 0.0),
        ("root(Complex(-8.0, -0.0), 3)", 1.0, -3.0_f64.sqrt()),
        ("asin(above)", -FRAC_PI_2, cut),
        ("asin(below)", -FRAC_PI_2, -cut),
        ("acos(above)", PI, -cut),
        ("acos(below)", PI, cut),
        ("acosh(above)", cut, PI),
        ("acosh(below)", cut, -PI),
        ("atanh(above)", -pole, FRAC_PI_2),
        ("atanh(below)", -pole, -FRAC_PI_2),
        ("asinh(Complex(0.0, 2.0))", cut, FRAC_PI_2),
        ("asinh(Complex(-0.0, 2.0))", -cut, FRAC_PI_2),
        ("atan(Complex(0.0, 2.0))", FRAC_PI_2, pole),
        ("atan(Complex(-0.0, 2.0))", -FRAC_PI_2, pole),
        ("asin(Complex(-0.0, -0.0))", -0.0, -0.0),
        ("acosh(Complex(1.0, -0.0))", 0.0, -0.0),
        ("exp(Complex(0.0, -0.0))", 1.0, -0.0),
        ("sin(Complex(-0.0, -0.0))", -0.0, -0.0),
        ("tan(Complex(-0.0, -0.0))", -0.0, -0.0),
        (
            "sqrt(maximum)",
            1.4730945569055655e154,
            6.101757441282702e153,
        ),
        (
            "sqrt(Complex(huge, -1.0))",
            1.3407807929942596e154,
            -3.729170365600104e-155,
        ),
        (
            "sqrt(minimum)",
            2.4421097261308304e-162,
            1.0115549693666347e-162,
        ),
        // The real component is (1 + 2^-52)(1 - 2^-52) - 1.
        (
            "mul(Complex(1.0000000000000002, 1.0), Complex(0.9999999999999998, 1.0))",
            -f64::EPSILON.powi(2),
            2.0,
        ),
        ("div(Complex(huge, 1.0), Complex(0.0, 1.0))", 1.0, -huge),
        // The rounded first product is one, its residual keeps the real quotient nonzero.
        (
            "div(Complex(1.0000000000000002, -1.0), Complex(0.9999999999999998, 1.0))",
            -f64::EPSILON.powi(2) / (1.0 + (1.0 - f64::EPSILON).powi(2)),
            -2.0 / (1.0 + (1.0 - f64::EPSILON).powi(2)),
        ),
        ("div(Complex(-0.0, -0.0), one)", -0.0, 0.0),
        ("mul(Complex(-0.0, 0.0), one)", -0.0, 0.0),
        (
            "div(Complex(bound, -bound), Complex(lower, lower))",
            0.0,
            -2.0_f64.powi(256),
        ),
        (
            "mul(Complex(bound, -bound), Complex(lower, lower))",
            2.0,
            0.0,
        ),
        (
            "div(Complex(2.0 * bound, lower), Complex(0.5 * lower, 0.0))",
            2.0_f64.powi(258),
            2.0,
        ),
        (
            "mul(Complex(2.0 * bound, lower), Complex(0.5 * lower, 0.0))",
            1.0,
            2.0_f64.powi(-257),
        ),
        ("sin(Complex(tiny, -tiny))", tiny, -tiny),
        ("div(maximum, maximum)", 1.0, 0.0),
        ("div(minimum, minimum)", 1.0, 0.0),
        ("div(Complex(huge, tiny), one)", huge, tiny),
        ("mul(Complex(huge, tiny), one)", huge, tiny),
        ("mul(minimum, Complex(0.5, 0.5))", 0.0, tiny),
        ("inverse(maximum)", 0.5 / huge, -0.5 / huge),
        ("log(Complex(1.0, small))", tiny, 1.125 * tiny.sqrt()),
        (
            "pow(Complex(tiny, 0.0), Complex(-0.5, 0.0))",
            1.0 / tiny.sqrt(),
            -0.0,
        ),
        ("pow(above, Complex(1.5, 0.0))", -0.0, -2.0_f64.powf(1.5)),
        ("pow(below, Complex(1.5, 0.0))", -0.0, 2.0_f64.powf(1.5)),
        // With |y/x| = 2^-1100 or 2^-1500, the next relative term in
        // Im(z^p) = p*y*x^(p-1) + ... is below 2^-2199.
        (
            "root(Complex(wide, thin), 3)",
            2.0_f64.powi(300),
            2.0_f64.powi(-800) / 3.0,
        ),
        (
            "root(Complex(wide, -thin), 3)",
            2.0_f64.powi(300),
            -2.0_f64.powi(-800) / 3.0,
        ),
        (
            "root(Complex(wide, thin), 4)",
            2.0_f64.powi(225),
            2.0_f64.powi(-877),
        ),
        (
            "root(Complex(wide, -thin), 4)",
            2.0_f64.powi(225),
            -2.0_f64.powi(-877),
        ),
        (
            "sqrt(c:sqrt(Complex(wide, thin))?)",
            2.0_f64.powi(225),
            2.0_f64.powi(-877),
        ),
        (
            "sqrt(c:sqrt(Complex(wide, -thin))?)",
            2.0_f64.powi(225),
            -2.0_f64.powi(-877),
        ),
        (
            "pow(Complex(wide, thin), Complex(0.25, 0.0))",
            2.0_f64.powi(225),
            2.0_f64.powi(-877),
        ),
        (
            "pow(Complex(wide, -thin), Complex(0.25, 0.0))",
            2.0_f64.powi(225),
            -2.0_f64.powi(-877),
        ),
        (
            "pow(Complex(wide, thin), Complex(0.75, 0.0))",
            2.0_f64.powi(675),
            0.75 * 2.0_f64.powi(-425),
        ),
        (
            "pow(Complex(wide, -thin), Complex(0.75, 0.0))",
            2.0_f64.powi(675),
            -0.75 * 2.0_f64.powi(-425),
        ),
        (
            "pow(Complex(high, low), Complex(1.5, 0.0))",
            2.0_f64.powi(900),
            1.5 * 2.0_f64.powi(-600),
        ),
        (
            "pow(Complex(high, -low), Complex(1.5, 0.0))",
            2.0_f64.powi(900),
            -1.5 * 2.0_f64.powi(-600),
        ),
        (
            "pow(Complex(-high, low), Complex(1.5, 0.0))",
            -1.5 * 2.0_f64.powi(-600),
            -2.0_f64.powi(900),
        ),
        (
            "pow(Complex(-high, -low), Complex(1.5, 0.0))",
            -1.5 * 2.0_f64.powi(-600),
            2.0_f64.powi(900),
        ),
        ("root(Complex(wide, last), 4)", 2.0_f64.powi(225), tiny),
        (
            "pow(Complex(wide, -last), Complex(0.25, 0.0))",
            2.0_f64.powi(225),
            -tiny,
        ),
        ("root(Complex(wide, -tiny), 3)", 2.0_f64.powi(300), -0.0),
        (
            "pow(Complex(-medium, -tiny), Complex(2.5, 0.0))",
            2.5 * 2.0_f64.powi(-474),
            -2.0_f64.powi(1000),
        ),
        (
            "pow(Complex(1.5 * high, low), Complex(1.5, 0.0))",
            1.5_f64.powf(1.5) * 2.0_f64.powi(900),
            1.5 * 1.5_f64.sqrt() * 2.0_f64.powi(-600),
        ),
        ("pow(Complex(0.25, tiny), Complex(1.5, 0.0))", 0.125, tiny),
        (
            "pow(Complex(-0.25, -tiny), Complex(1.5, 0.0))",
            -tiny,
            0.125,
        ),
        ("pow(Complex(low, tiny), Complex(1.25, 0.0))", 0.0, 0.0),
        ("log(maximum)", 710.1292864836639, FRAC_PI_4),
        ("log(minimum)", -744.0934983311014, FRAC_PI_4),
        // 90-digit Decimal evaluation using the exact binary64 inputs.
        (
            "log(Complex(0.8092544914183587, 0.5874582267014512))",
            1.584115805601458e-17,
            0.6279143641866427,
        ),
        (
            "log(Complex(0.9999999999999999, short_axis))",
            2.0_f64.powi(-107),
            2.0_f64.powi(-26),
        ),
        (
            "log(Complex(0.6, 0.8))",
            2.2204460492503132e-17,
            0.9272952180016123,
        ),
        (
            "exp(Complex(710.0, 0.75))",
            1.6345891035228982e308,
            1.522777422305087e308,
        ),
        (
            "sinh(Complex(710.6, 0.75))",
            1.4892077682213044e308,
            1.38734068499618e308,
        ),
        ("tanh(Complex(huge, -0.75))", 1.0, -0.0),
        ("tan(Complex(0.75, huge))", 0.0, 1.0),
        (
            "tan(Complex(1.5707963267948966, 0.0))",
            FRAC_PI_2.tan(),
            0.0,
        ),
        ("asin(maximum)", FRAC_PI_4, 710.8224336642239),
        ("acos(Complex(huge, -1.0))", 1.0 / huge, 710.475860073944),
        ("atanh(maximum)", 0.5 / huge, FRAC_PI_2),
        ("atanh(minimum)", tiny, tiny),
        ("atanh(Complex(1.0, tiny))", 372.5666095509706, FRAC_PI_4),
        ("acos(Complex(1.0, tiny))", tiny.sqrt(), -tiny.sqrt()),
        ("acosh(Complex(1.0, -tiny))", tiny.sqrt(), -tiny.sqrt()),
        (
            "asin(Complex(0.9999999999999999, epsilon))",
            1.5707963118937354,
            6.710886400000001e-21,
        ),
        (
            "acos(Complex(1.0000000000000002, epsilon))",
            4.745313281212577e-21,
            -2.1073424255447017e-8,
        ),
    ]
}

#[test]
fn handbook_in_dev_and_prod() {
    let project = Project::new("complex-handbook");
    let text = include_str!("examples-math-complex.md");
    let block = |language: &str| {
        text.split_once(&format!("```{language}\n"))
            .unwrap()
            .1
            .split_once("```")
            .unwrap()
            .0
    };
    project.write("example.phos", block("phos"));
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["example.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            block("text"),
            "{profile}"
        );
    }
}

fn assert_component(actual: f64, expected: f64, call: &str, profile: &str) {
    let close = if expected == 0.0 || expected.is_subnormal() {
        actual.to_bits() == expected.to_bits()
    } else {
        (actual - expected).abs() <= 5e-14 * expected.abs()
    };
    assert!(
        close,
        "{profile}: {call} got {actual:e}, expected {expected:e}"
    );
}

// Exercise both sides of the short-series boundaries and the phase quadrants.
// Keep these independent of the Phos math functions and the benchmark checksum.
#[test]
fn elementary_grid_in_dev_and_prod() {
    let project = Project::new("complex-grid");
    let axis = [
        -2.0_f64,
        -1.0000000000000002,
        -1.0,
        -0.9999999999999999,
        -0.75,
        -0.5,
        -0.41421356237309503,
        -0.25,
        -0.0,
        0.0,
        0.25,
        0.4142135623730951,
        0.5,
        0.75,
        0.9999999999999999,
        1.0,
        1.0000000000000002,
        2.0,
    ];
    let source = format!(
        r#"import "phos_libs":math_complex as c
from "phos_libs":math_complex import Complex

def show(value Complex):
    print(value.real, value.imaginary)

def run_grid() -> Result[Bool, Str]:
    axis := {axis:?}
    for horizontal in axis:
        for vertical in axis:
            if horizontal != 0.0 or vertical != 0.0:
                value := Complex(horizontal, vertical)
                show(c:sqrt(value)?)
                show(c:log(value)?)
                show(c:sin(value)?)
                show(c:cos(value)?)
                show(c:sinh(value)?)
                show(c:cosh(value)?)
    return true

def main():
    ok := run_grid() || false
    print(ok)
"#
    );
    project.write("grid.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["grid.phos", "-p", profile]);
        assert!(
            output.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        let mut lines = stdout.lines();
        for x in axis {
            for y in axis {
                if x == 0.0 && y == 0.0 {
                    continue;
                }
                let radius = x.hypot(y);
                let angle = y.atan2(x);
                let major = ((radius + x.abs()) * 0.5).sqrt();
                let minor = y.abs() / (2.0 * major);
                let (u, v) = if x < 0.0 {
                    (minor, major)
                } else {
                    (major, minor)
                };
                for (name, re, im) in [
                    ("sqrt", u, v.copysign(y)),
                    ("log", radius.ln(), angle),
                    ("sin", x.sin() * y.cosh(), x.cos() * y.sinh()),
                    ("cos", x.cos() * y.cosh(), -x.sin() * y.sinh()),
                    ("sinh", x.sinh() * y.cos(), x.cosh() * y.sin()),
                    ("cosh", x.cosh() * y.cos(), x.sinh() * y.sin()),
                ] {
                    let context = format!("{name}({x}, {y})");
                    let mut fields = lines.next().unwrap().split_whitespace();
                    for expected in [re, im] {
                        let actual = fields.next().unwrap().parse().unwrap();
                        assert_component(actual, expected, &context, profile);
                    }
                    assert_eq!(fields.next(), None);
                }
            }
        }
        assert_eq!(lines.next(), Some("true"));
        assert_eq!(lines.next(), None);
    }
}
