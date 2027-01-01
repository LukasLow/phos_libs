use crate::cli_project::Project;
use std::fs;

#[test]
fn standard_modules_in_dev_and_prod() {
    let project = Project::new("math-port");
    let dir = &project.0;
    fs::write(dir.join("bytes"), [0, 255, 128]).unwrap();
    fs::write(dir.join("empty"), []).unwrap();
    fs::File::create(dir.join("limit"))
        .unwrap()
        .set_len(64 * 1024 * 1024)
        .unwrap();
    fs::File::create(dir.join("large"))
        .unwrap()
        .set_len(64 * 1024 * 1024 + 1)
        .unwrap();
    let main = dir.join("main.phos");
    let mut source = PROGRAM.replace("DIR", &dir.to_string_lossy().replace('\\', "/"));
    let reference = reference_values();
    for (index, (call, _)) in reference.iter().enumerate() {
        source.push_str(&format!(
            "    result_{index} := math:{call} || -999.0\n    print(result_{index})\n"
        ));
    }
    fs::write(&main, source).unwrap();
    for prod in [false, true] {
        let output = project.invoke(
            "run",
            &["main.phos", "-p", if prod { "prod" } else { "dev" }],
        );
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        let actual = stdout
            .strip_prefix(EXPECTED)
            .unwrap_or_else(|| panic!("prod={prod}\n{stdout}"));
        assert_eq!(actual.lines().count(), reference.len());
        for ((call, expected), line) in reference.iter().zip(actual.lines()) {
            let value = line.parse::<f64>().unwrap();
            assert!(
                (value - expected).abs() <= 1e-12 * expected.abs().max(1.0),
                "{call} gave {value}, expected {expected}, prod={prod}"
            );
        }
    }
}

const PROGRAM: &str = r#"import "phos_libs":math_numerics as math
import "phos_libs":prim_bit as bit
import "phos_libs":fs_file as fs

def numbers() -> Result[Int, Str]:
    narrow U8 := 7
    wide U8 := 9
    print(math:min(narrow, wide), math:max(narrow, wide))
    print(math:min(-1, 2), math:max(-1, 2), math:sign(-3), math:clamp(7, 0, 5), math:fast_sum(4))
    print(math:abs(-7)?, math:gcd(-48, 18)?, math:lcm(-4, 6)?, math:isqrt(9223372036854775807)?)
    print(math:pow_int(-2, 63)?, math:factorial(20)?, math:comb(66, 33)?, math:perm(5, 2)?)
    lowest := -9223372036854775807 - 1
    bad_abs := math:abs(lowest) || -1
    bad_gcd := math:gcd(lowest, 0) || -1
    bad_lcm := math:lcm(9223372036854775807, 2) || -1
    bad_pow := math:pow_int(2, 63) || -1
    bad_comb := math:comb(67, 33) || -1
    bad_fact := math:factorial(21) || -1
    print(bad_abs, bad_gcd, bad_lcm, bad_pow, bad_comb, bad_fact)
    print(math:round(-2.5), math:round(2.5), math:round_even(2.5), math:round_even(-3.5))
    print(math:floor(-1.25), math:ceil(-1.25), math:trunc(-1.25), math:fract(-1.25))
    print(math:round_digits(1.125, 2)?, math:round_digits(250.0, -2)?)
    bad_places := math:round_digits(1.0, 16) || -1.0
    bad_angle := math:atan2(0.0, 0.0) || -1.0
    bad_asin := math:asin(1.01) || -1.0
    bad_log := math:log_base(2.0, 1.0) || -1.0
    bad_root := math:sqrt(-1.0) || -1.0
    overflow := math:exp(1000.0) || -1.0
    print(bad_places, bad_angle, bad_asin, bad_log, bad_root, overflow)
    print(math:signbit(math:copysign(0.0, -1.0)), math:signbit(math:fract(-2.0)))
    tiny := math:nextafter(0.0, 1.0)?
    print(tiny > 0.0, math:ulp(0.0)? == tiny, math:is_normal(tiny), math:is_finite(tiny))
    parts := math:frexp(12.0)?
    fraction := math:modf(-1.25)?
    pair := math:sincos(0.0)?
    print(parts.mantissa, parts.exponent, math:ldexp(parts.mantissa, parts.exponent)?)
    print(fraction.whole, fraction.fraction, pair.sine, pair.cosine)
    print(math:fmod(7.0, 2.0)?, math:remainder(7.0, 2.0)?, math:lerp(-5.0, 5.0, 0.75)?)
    print(math:fsum([10000000000000000.0, 1.0, -10000000000000000.0])?, math:prod([2.0, 3.0])?)
    print(math:sumprod([2.0, 3.0], [4.0, 5.0])?, math:dist([0.0, 0.0], [3.0, 4.0])?)
    print(math:sigmoid(-1000.0)?, math:softplus(1000.0)?, math:logaddexp(1.0, -1000.0)?)
    huge := math:ldexp(1.0, 1023)?
    infinity := huge * 2.0
    invalid := infinity - infinity
    nonfinite := math:sin(infinity) || -1.0
    print(math:is_inf(infinity), math:is_nan(invalid), math:is_finite(invalid), nonfinite)
    print(math:degrees(math:pi()), math:radians(180.0) == math:pi(), math:tau() == 2.0 * math:pi())
    print(math:is_close(math:sqrt2() * math:sqrt2(), 2.0, 0.000000000001, 0.0), math:is_nan(0.0), math:is_inf(0.0))
    print(math:euler() > 2.7, math:ln2() < 0.7, math:fabs(-1.0), math:fma(2.0, 3.0, 4.0))
    return 1

def words() -> Result[Int, Str]:
    word U64 := 1
    zero U64 := 0
    high := bit:set(zero, 63)?
    full := bit:mask(zero, 0, 64)?
    print(bit:count_ones(full), bit:count_zeros(zero), bit:bit_len(high), bit:leading_zeros(word), bit:trailing_zeros(high))
    print(bit:reverse(word) == high, bit:swap_bytes(word), bit:is_power_of_two(high), bit:is_set(high, 63)?)
    print(bit:rotate_left(high, 65)?, bit:rotate_right(word, 1)? == high, bit:toggle(word, 0)?, bit:clear(high, 63)?)
    field U64 := 7
    packed := bit:insert(word, 5, 3, field)?
    print(packed, bit:extract(packed, 5, 3)?, bit:extract(full, 64, 0)?, bit:insert(word, 64, 0, zero)?)
    print(bit:ceil_power_of_two(zero)?, bit:floor_power_of_two(field)?, bit:ceil_power_of_two(field)?)
    for position in 0..64:
        single := bit:set(zero, position)?
        if bit:count_ones(single) != 1 or bit:trailing_zeros(single) != position:
            return Err("Falsche Bitposition")
        if bit:rotate_right(single, position)? != word or bit:reverse(single) != bit:set(zero, 63 - position)?:
            return Err("Falsche Bitreihenfolge")
    bad_pos := bit:set(word, 64) || zero
    bad_rot := bit:rotate_left(word, -1) || zero
    bad_mask := bit:mask(word, 63, 2) || zero
    bad_field := bit:insert(word, 1, 2, field) || zero
    bad_ceil := bit:ceil_power_of_two(full) || word
    bad_floor := bit:floor_power_of_two(zero) || word
    print(bad_pos, bad_rot, bad_mask, bad_field, bad_ceil, bad_floor)
    return 1

def main():
    numeric := numbers() || -1
    binary := words() || -1
    print(numeric, binary)
    data := fs:read("DIR/bytes") || [42]
    empty := fs:read("DIR/empty") || [42]
    missing := fs:read("DIR/missing") || [42]
    folder := fs:read("DIR") || [42]
    limit := fs:read("DIR/limit") || [42]
    large := fs:read("DIR/large") || [42]
    blank := fs:read("") || [42]
    print(data, len(empty), len(limit), missing, folder, large, blank)
"#;

const EXPECTED: &str = "7 9
-1 2 -1 5 10
7 6 12 3037000499
-9223372036854775808 2432902008176640000 7219428434016265740 20
-1 -1 -1 -1 -1 -1
-3 3 2 -4
-2 -1 -1 -0.25
1.12 200
-1 -1 -1 -1 -1 -1
true true
true true false true
0.75 4 12
-1 -0.25 0 1
1 -1 2.5
1 6
23 5
0 1000 1
true true false -1
180 true true
true false false
true true 1 10
64 64 64 63 63
true 72057594037927936 true true
1 true 0 0
225 7 0 1
1 4 8
0 0 0 0 1 1
1 1
[0, 255, 128] 0 67108864 [42] [42] [42] [42]
";

fn reference_values() -> [(&'static str, f64); 38] {
    [
        ("sin(0.7)", 0.7_f64.sin()),
        ("cos(0.7)", 0.7_f64.cos()),
        ("tan(0.7)", 0.7_f64.tan()),
        ("sin(100000000000000000000.0)", 1e20_f64.sin()),
        ("asin(0.7)", 0.7_f64.asin()),
        ("acos(0.7)", 0.7_f64.acos()),
        ("atan(0.7)", 0.7_f64.atan()),
        ("atan2(-1.0, -1.0)", (-1.0_f64).atan2(-1.0)),
        ("sinh(0.7)", 0.7_f64.sinh()),
        ("cosh(0.7)", 0.7_f64.cosh()),
        ("tanh(0.7)", 0.7_f64.tanh()),
        ("asinh(0.7)", 0.7_f64.asinh()),
        ("atanh(0.7)", 0.7_f64.atanh()),
        ("exp(0.7)", 0.7_f64.exp()),
        ("exp2(0.7)", 0.7_f64.exp2()),
        ("log(0.7)", 0.7_f64.ln()),
        ("log2(0.7)", 0.7_f64.log2()),
        ("log10(0.7)", 0.7_f64.log10()),
        ("sqrt(0.7)", 0.7_f64.sqrt()),
        ("cbrt(0.7)", 0.7_f64.cbrt()),
        ("acosh(2.0)", 2.0_f64.acosh()),
        ("log1p(0.01)", 0.01_f64.ln_1p()),
        ("expm1(0.01)", 0.01_f64.exp_m1()),
        ("pow(2.0, 0.3)", 2.0_f64.powf(0.3)),
        ("hypot(3.0, 4.0)", 5.0),
        ("log_base(8.0, 2.0)", 3.0),
        ("erf(1.0)", 0.8427007929497149),
        ("erfc(2.0)", 0.004677734981047266),
        ("erf_inv(0.5)", 0.4769362762044699),
        ("erfc_inv(0.5)", 0.4769362762044699),
        ("gamma(0.5)", std::f64::consts::PI.sqrt()),
        ("lgamma(5.0)", 24.0_f64.ln()),
        ("j0(1.0)", 0.7651976865579666),
        ("j1(1.0)", 0.4400505857449335),
        ("jn(2, 1.0)", 0.1149034849319005),
        ("y0(1.0)", 0.08825696421567696),
        ("y1(1.0)", -0.7812128213002887),
        ("yn(2, 1.0)", -1.6506826068162543),
    ]
}
