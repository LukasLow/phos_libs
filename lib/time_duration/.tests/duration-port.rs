use super::cli_project::Project;
use std::fmt::Write;

#[test]
fn duration_matches_checked_integer_reference_in_dev_and_prod() {
    const SCALE: i64 = 1_000_000_000;
    const UNSIGNED_SCALE: u64 = 1_000_000_000;
    let project = Project::new("duration-port");
    let mut source = String::from("import \"phos_libs\":time_duration as duration\n\ndef main():\n");
    let mut expected = String::new();

    let mut signed = vec![
        i64::MIN,
        i64::MIN + 1,
        i64::MIN / SCALE - 1,
        i64::MIN / SCALE,
        i64::MIN / SCALE + 1,
        -2 * SCALE + 1,
        -SCALE - 1,
        -SCALE,
        -SCALE + 1,
        -1,
        0,
        1,
        SCALE - 1,
        SCALE,
        SCALE + 1,
        2 * SCALE - 1,
        i64::MAX / SCALE - 1,
        i64::MAX / SCALE,
        i64::MAX / SCALE + 1,
        i64::MAX - 1,
        i64::MAX,
    ];
    let mut unsigned = vec![
        0,
        1,
        UNSIGNED_SCALE - 1,
        UNSIGNED_SCALE,
        UNSIGNED_SCALE + 1,
        2 * UNSIGNED_SCALE - 1,
        u64::MAX / UNSIGNED_SCALE - 1,
        u64::MAX / UNSIGNED_SCALE,
        u64::MAX / UNSIGNED_SCALE + 1,
        u64::MAX - 1,
        u64::MAX,
    ];

    // Reproducible word-sized examples plus seconds inside the valid range.
    let mut word = 0xb5e0_a12b_c634_27fa_u64;
    for _ in 0..64 {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        signed.push(word as i64);
        signed.push((word as i64) / SCALE);
        unsigned.push(word);
        unsigned.push(word / UNSIGNED_SCALE);
    }

    for (index, seconds) in signed.into_iter().enumerate() {
        let literal = if seconds == i64::MIN {
            "-9223372036854775807 - 1".to_owned()
        } else {
            seconds.to_string()
        };
        writeln!(
            source,
            "    signed_{index} I64 := {literal}\n    print(duration:seconds_to_nanoseconds(signed_{index}))\n    print(duration:nanoseconds_to_seconds(signed_{index}))"
        )
        .unwrap();
        match seconds.checked_mul(SCALE) {
            Some(ns) => writeln!(expected, "Ok({ns})").unwrap(),
            None => writeln!(expected, "Err(Overflow)").unwrap(),
        }
        writeln!(expected, "{}", seconds / SCALE).unwrap();
    }
    for (index, seconds) in unsigned.into_iter().enumerate() {
        writeln!(
            source,
            "    unsigned_{index} U64 := {seconds}\n    print(duration:seconds_to_nanoseconds_u64(unsigned_{index}))\n    print(duration:nanoseconds_to_seconds_u64(unsigned_{index}))"
        )
        .unwrap();
        match seconds.checked_mul(UNSIGNED_SCALE) {
            Some(ns) => writeln!(expected, "Ok({ns})").unwrap(),
            None => writeln!(expected, "Err(Overflow)").unwrap(),
        }
        writeln!(expected, "{}", seconds / UNSIGNED_SCALE).unwrap();
    }

    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert!(result.stderr.is_empty(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn negative_partial_second_boundaries_match_go_time() {
    // Fixed independent Go time.Duration / time.Second reference, documented
    // in stdlib/time/duration/TODO.md. No Go process or dependency in the tests.
    let source = r#"import "phos_libs":time_duration as duration

def main():
    print(duration:nanoseconds_to_seconds(-1))
    print(duration:nanoseconds_to_seconds(-999999999))
    print(duration:nanoseconds_to_seconds(-1000000000))
    print(duration:nanoseconds_to_seconds(-1000000001))
"#;
    let project = Project::new("duration-go-negative-boundaries");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert!(result.stderr.is_empty(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            "0\n0\n-1\n-1\n",
            "{profile}"
        );
    }
}

#[test]
fn duration_signed_units_and_rounding_in_dev_and_prod() {
    let mut source = String::from(
        "import \"phos_libs\":time_duration as duration\n\ndef show(value I64, unit duration:Unit):\n    result := duration:from_units(value, unit)\n    match result!take:\n        Ok(span):\n            print(span.nanoseconds)\n        Err(error):\n            print(error)\n    raw := duration:Duration(value)\n    parts := duration:split_units(raw, unit)\n    print(parts.whole)\n    print(parts.fractional_nanoseconds)\n    print(duration:whole_units(raw, unit, duration:Rounding.TowardZero))\n    print(duration:whole_units(raw, unit, duration:Rounding.Floor))\n    print(duration:whole_units(raw, unit, duration:Rounding.Ceil))\n    print(duration:whole_units(raw, unit, duration:Rounding.Nearest))\n\ndef main():\n",
    );
    let mut expected = String::new();
    for (unit, scale) in [
        ("Nanosecond", 1_i64),
        ("Microsecond", 1_000),
        ("Millisecond", 1_000_000),
        ("Second", 1_000_000_000),
        ("Minute", 60_000_000_000),
        ("Hour", 3_600_000_000_000),
        ("Day24h", 86_400_000_000_000),
    ] {
        let mut values = vec![
            i64::MIN,
            i64::MIN + 1,
            i64::MAX - 1,
            i64::MAX,
            0,
            1,
            -1,
            scale - 1,
            1 - scale,
            scale,
            -scale,
            scale + 1,
            -scale - 1,
            scale / 2,
            -(scale / 2),
            scale / 2 + 1,
            -(scale / 2 + 1),
            i64::MIN / scale,
            i64::MAX / scale,
        ];
        values.extend((i64::MIN / scale).checked_sub(1));
        values.extend((i64::MAX / scale).checked_add(1));
        let mut word = 0xb5e0_a12b_c634_27fa_u64;
        for _ in 0..16 {
            word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
            values.push(word as i64);
        }
        for value in values {
            let literal = if value == i64::MIN {
                "-9223372036854775807 - 1".to_owned()
            } else {
                value.to_string()
            };
            writeln!(source, "    show({literal}, duration:Unit.{unit})").unwrap();
            let wide = i128::from(value);
            let divisor = i128::from(scale);
            match i64::try_from(wide * divisor) {
                Ok(ns) => writeln!(expected, "{ns}").unwrap(),
                Err(_) => writeln!(expected, "Overflow").unwrap(),
            }
            let quotient = wide / divisor;
            let remainder = wide % divisor;
            let floor = wide.div_euclid(divisor);
            let ceil = floor + i128::from(wide.rem_euclid(divisor) != 0);
            let nearest = quotient
                + if remainder.abs() * 2 >= divisor {
                    remainder.signum()
                } else {
                    0
                };
            for output in [quotient, remainder, quotient, floor, ceil, nearest] {
                writeln!(expected, "{output}").unwrap();
            }
        }
    }

    let project = Project::new("duration-signed-unit-rounding");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert!(result.stderr.is_empty(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn duration_signed_checked_arithmetic_matches_wide_reference() {
    fn output(expected: &mut String, wide: Option<i128>, error: &str) {
        match wide.map(i64::try_from) {
            Some(Ok(value)) => writeln!(expected, "{value}").unwrap(),
            Some(Err(_)) => writeln!(expected, "Overflow").unwrap(),
            None => writeln!(expected, "{error}").unwrap(),
        }
    }

    fn literal(value: i64) -> String {
        if value == i64::MIN {
            "-9223372036854775807 - 1".to_owned()
        } else {
            value.to_string()
        }
    }

    let mut source = String::from(
        "import \"phos_libs\":time_duration as duration\n\ndef show(result Result[duration:Duration, duration:ArithmeticErr]!take):\n    match result!take:\n        Ok(span):\n            print(span.nanoseconds)\n        Err(error):\n            print(error)\n\ndef show_pair(lhs I64, rhs I64):\n    left := duration:Duration(lhs)\n    right := duration:Duration(rhs)\n    print(duration:compare(left, right))\n    show(duration:checked_add(left, right))\n    show(duration:checked_sub(left, right))\n    show(duration:checked_mul(left, rhs))\n    show(duration:checked_div(left, rhs))\n    show(duration:checked_abs(left))\n    show(duration:checked_neg(left))\n    show(duration:remainder(left, right))\n    result := duration:ratio(left, right)\n    match result!take:\n        Ok(ratio):\n            print(ratio.whole)\n            print(ratio.remainder)\n            print(ratio.divisor)\n        Err(error):\n            print(error)\n    show(duration:round_multiple(left, right, duration:Rounding.TowardZero))\n    show(duration:round_multiple(left, right, duration:Rounding.Floor))\n    show(duration:round_multiple(left, right, duration:Rounding.Ceil))\n    show(duration:round_multiple(left, right, duration:Rounding.Nearest))\n\ndef main():\n",
    );
    let mut expected = String::new();
    let boundary = [
        i64::MIN,
        i64::MIN + 1,
        i64::MIN / 2 - 1,
        i64::MIN / 2,
        -3,
        -2,
        -1,
        0,
        1,
        2,
        3,
        i64::MAX / 2,
        i64::MAX / 2 + 1,
        i64::MAX - 1,
        i64::MAX,
    ];
    let mut pairs = Vec::new();
    for left in boundary {
        for right in boundary {
            pairs.push((left, right));
        }
    }
    let mut word = 0xb5e0_a12b_c634_27fa_u64;
    for _ in 0..64 {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        let left = word as i64;
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        pairs.push((left, word as i64));
        pairs.push((left, (word >> 32) as i32 as i64));
    }
    for (left, right) in pairs {
        writeln!(
            source,
            "    show_pair({}, {})",
            literal(left),
            literal(right)
        )
        .unwrap();
        let lhs = i128::from(left);
        let rhs = i128::from(right);
        writeln!(expected, "{}", left.cmp(&right) as i8).unwrap();
        output(&mut expected, Some(lhs + rhs), "");
        output(&mut expected, Some(lhs - rhs), "");
        output(&mut expected, Some(lhs * rhs), "");
        output(&mut expected, (rhs != 0).then(|| lhs / rhs), "ZeroDivisor");
        output(&mut expected, Some(lhs.abs()), "");
        output(&mut expected, Some(-lhs), "");
        output(&mut expected, (rhs != 0).then(|| lhs % rhs), "ZeroDivisor");
        if rhs == 0 {
            writeln!(expected, "ZeroDivisor").unwrap();
        } else if i64::try_from(lhs / rhs).is_err() {
            writeln!(expected, "Overflow").unwrap();
        } else {
            writeln!(expected, "{}\n{}\n{}", lhs / rhs, lhs % rhs, rhs).unwrap();
        }
        if rhs <= 0 {
            for _ in 0..4 {
                writeln!(expected, "InvalidMultiple").unwrap();
            }
        } else {
            let quotient = lhs / rhs;
            let remainder = lhs % rhs;
            let floor = lhs.div_euclid(rhs);
            let ceil = floor + i128::from(lhs.rem_euclid(rhs) != 0);
            let nearest = quotient
                + if remainder.abs() * 2 >= rhs {
                    remainder.signum()
                } else {
                    0
                };
            for count in [quotient, floor, ceil, nearest] {
                output(&mut expected, Some(count * rhs), "");
            }
        }
    }

    let project = Project::new("duration-signed-checked-arithmetic");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert!(result.stderr.is_empty(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn duration_compound_parse_and_format_exact_roundtrip() {
    fn canonical(value: i64) -> String {
        let abs = i128::from(value).abs();
        let hours = abs / 3_600_000_000_000;
        let minutes = abs / 60_000_000_000 % 60;
        let seconds = abs / 1_000_000_000 % 60;
        let fraction = abs % 1_000_000_000;
        let mut text = if value < 0 {
            "-".to_owned()
        } else {
            String::new()
        };
        if hours != 0 {
            write!(text, "{hours}h{minutes}m").unwrap();
        } else if minutes != 0 {
            write!(text, "{minutes}m").unwrap();
        }
        write!(text, "{seconds}").unwrap();
        if fraction != 0 {
            let digits = format!("{fraction:09}");
            write!(text, ".{}", digits.trim_end_matches('0')).unwrap();
        }
        text.push('s');
        text
    }

    fn literal(value: i64) -> String {
        if value == i64::MIN {
            "-9223372036854775807 - 1".to_owned()
        } else {
            value.to_string()
        }
    }

    let mut source = String::from(
        "import \"phos_libs\":time_duration as duration\n\ndef parse(text Str):\n    result := duration:parse_duration(text)\n    match result!take:\n        Ok(span):\n            print(span.nanoseconds)\n        Err(error):\n            print(error)\n\ndef roundtrip(value I64):\n    text := duration:format_duration(duration:Duration(value))\n    print(text)\n    parse(text)\n\ndef main():\n",
    );
    let mut expected = String::new();
    let mut values = vec![
        i64::MIN,
        i64::MIN + 1,
        i64::MAX - 1,
        i64::MAX,
        0,
        -1,
        1,
        -1_000_000_000,
        1_000_000_000,
        -999,
        999,
        -1000,
        1000,
        -1_000_000,
        1_000_000,
        -60_000_000_000,
        60_000_000_000,
        -3_600_000_000_000,
        3_600_000_000_000,
        -86_400_000_000_000,
        86_400_000_000_000,
        -3_723_004_000_000,
        3_723_004_000_000,
    ];
    let mut word = 0xb5e0_a12b_c634_27fa_u64;
    for _ in 0..256 {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        values.push(word as i64);
    }
    for value in values {
        writeln!(source, "    roundtrip({})", literal(value)).unwrap();
        writeln!(expected, "{}\n{}", canonical(value), value).unwrap();
    }

    let accepted = [
        ("0", 0),
        ("+0", 0),
        ("-0", 0),
        ("0s", 0),
        (".5s", 500_000_000),
        ("1.s", 1_000_000_000),
        ("+1h2m3.004s", 3_723_004_000_000),
        ("-1h2m3.004s", -3_723_004_000_000),
        ("3s2m1h", 3_723_000_000_000),
        ("24h", 86_400_000_000_000),
        ("1ns1us1ms1s1m1h", 3_661_001_001_001),
        ("1µs", 1000),
        ("1μs", 1000),
        ("0.000000000005h", 18),
        ("0.0000000001m", 6),
        ("1.000000000000000000ns", 1),
        ("9223372036854775807ns", i64::MAX),
        ("-9223372036854775808ns", i64::MIN),
        ("9223372036.854775807s", i64::MAX),
        ("-9223372036.854775808s", i64::MIN),
        ("2562047h47m16.854775807s", i64::MAX),
        ("-2562047h47m16.854775808s", i64::MIN),
    ];
    for (text, result) in accepted {
        writeln!(source, "    parse({text:?})").unwrap();
        writeln!(expected, "{result}").unwrap();
    }
    // Independent exact decimal numerator/denominator model; the
    // implementation instead streams each fraction right-to-left.
    for (unit, scale) in [
        ("ns", 1_i128),
        ("us", 1000),
        ("ms", 1_000_000),
        ("s", 1_000_000_000),
        ("m", 60_000_000_000),
        ("h", 3_600_000_000_000),
    ] {
        for digits in 1..=18 {
            let denominator = 10_i128.pow(digits);
            for numerator in [1, denominator / 2, denominator - 1] {
                for sign in ["", "-"] {
                    let text =
                        format!("{sign}2.{numerator:0width$}{unit}", width = digits as usize);
                    writeln!(source, "    parse({text:?})").unwrap();
                    let scaled = numerator * scale;
                    if scaled % denominator != 0 {
                        writeln!(expected, "Precision").unwrap();
                    } else {
                        let value = 2 * scale + scaled / denominator;
                        writeln!(expected, "{}", if sign == "-" { -value } else { value }).unwrap();
                    }
                }
            }
        }
    }

    let rejected = [
        ("", "InvalidSyntax"),
        ("+", "InvalidSyntax"),
        ("-", "InvalidSyntax"),
        ("00", "InvalidSyntax"),
        ("1", "InvalidSyntax"),
        (".s", "InvalidSyntax"),
        ("1..2s", "InvalidSyntax"),
        ("1s-2m", "InvalidSyntax"),
        ("-1s+2m", "InvalidSyntax"),
        ("1s+2m", "InvalidSyntax"),
        ("1s 2m", "InvalidSyntax"),
        (" 1s", "InvalidSyntax"),
        ("1d", "UnknownUnit"),
        ("1y", "UnknownUnit"),
        ("1month", "UnknownUnit"),
        ("1xs", "UnknownUnit"),
        ("1sec", "UnknownUnit"),
        ("1s€", "UnknownUnit"),
        ("1µ", "UnknownUnit"),
        ("1s2s", "DuplicateUnit"),
        ("1us2µs", "DuplicateUnit"),
        ("1µs2μs", "DuplicateUnit"),
        ("0s0s", "DuplicateUnit"),
        ("-.5ns", "Precision"),
        ("0.1ns", "Precision"),
        ("0.000000000001h", "Precision"),
        ("1.0000000001s", "Precision"),
        ("0.1ns0.9us", "Precision"),
        ("9223372036854775808ns", "Overflow"),
        ("-9223372036854775809ns", "Overflow"),
        ("9223372036.854775808s", "Overflow"),
        ("-9223372036.854775809s", "Overflow"),
        ("9223372036854775807ns1us", "Overflow"),
        ("-9223372036854775808ns1us", "Overflow"),
        ("9223372036854775807h", "Overflow"),
        (
            "9999999999999999999999999999999999999999999999999ns",
            "Overflow",
        ),
    ];
    for (text, error) in rejected {
        writeln!(source, "    parse({text:?})").unwrap();
        writeln!(expected, "{error}").unwrap();
    }
    for (len, output) in [(128, "1"), (129, "TooLong")] {
        let input = format!("{}1ns", "0".repeat(len - 3));
        writeln!(source, "    parse({input:?})").unwrap();
        writeln!(expected, "{output}").unwrap();
    }

    let project = Project::new("duration-compound-text");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert!(result.stderr.is_empty(), "{profile}: {result:?}");
        let actual = String::from_utf8_lossy(&result.stdout);
        let expected_lines = expected.lines().collect::<Vec<_>>();
        let actual_lines = actual.lines().collect::<Vec<_>>();
        assert_eq!(expected_lines.len(), actual_lines.len(), "{profile}");
        for (index, (got, want)) in actual_lines.iter().zip(expected_lines).enumerate() {
            assert_eq!(got, &want, "{profile} line {index}");
        }
    }
}

#[test]
fn duration_fixed_precision_matches_wide_integer_reference_in_dev_and_prod() {
    fn reference(value: i64, precision: u32, mode: usize) -> String {
        let raw = i128::from(value);
        let scale = 10_i128.pow(9 - precision);
        let quotient = match mode {
            0 => raw / scale,
            1 => raw.div_euclid(scale),
            2 => -(-raw).div_euclid(scale),
            3 => raw.signum() * ((raw.abs() + scale / 2) / scale),
            _ => unreachable!(),
        };
        let rounded = quotient * scale;
        if i64::try_from(rounded).is_err() {
            return "Overflow".into();
        }
        let magnitude = rounded.abs();
        let seconds = magnitude / 1_000_000_000;
        let hours = seconds / 3600;
        let minutes = seconds / 60 % 60;
        let seconds = seconds % 60;
        let mut text = String::new();
        if rounded < 0 {
            text.push('-');
        }
        if hours != 0 {
            write!(text, "{hours}h").unwrap();
        }
        if hours != 0 || minutes != 0 {
            write!(text, "{minutes}m").unwrap();
        }
        write!(text, "{seconds}").unwrap();
        if precision != 0 {
            let fraction = magnitude % 1_000_000_000 / scale;
            write!(text, ".{fraction:0width$}", width = precision as usize).unwrap();
        }
        text.push('s');
        text
    }
    let mut source = String::from(
        "import \"phos_libs\":time_duration as duration\n\ndef show(value I64, precision Int, rounding duration:Rounding):\n    result := duration:format_duration_with_precision(duration:Duration(value), precision, rounding)\n    match result!take:\n        Ok(text):\n            print(text)\n        Err(error):\n            print(error)\n\ndef all_modes(value I64, precision Int):\n    show(value, precision, duration:Rounding.TowardZero)\n    show(value, precision, duration:Rounding.Floor)\n    show(value, precision, duration:Rounding.Ceil)\n    show(value, precision, duration:Rounding.Nearest)\n\ndef main():\n",
    );
    let mut expected = String::new();
    for precision in 0..=9 {
        let scale = 10_i64.pow(9 - precision);
        let half = scale / 2;
        let values = [
            i64::MIN,
            i64::MIN + 1,
            i64::MIN + scale,
            -3_600_000_000_000 + 1,
            -60_000_000_000 + 1,
            -1_000_000_000 - half,
            -1_000_000_000,
            -half - 1,
            -half,
            -1,
            0,
            1,
            half.saturating_sub(1),
            half,
            half + 1,
            scale - 1,
            scale,
            1_234_567_890,
            59_999_999_999,
            60_000_000_000,
            3_599_999_999_999,
            3_600_000_000_000,
            i64::MAX - scale,
            i64::MAX - 1,
            i64::MAX,
        ];
        for value in values {
            let literal = if value == i64::MIN {
                "-9223372036854775807 - 1".into()
            } else {
                value.to_string()
            };
            writeln!(source, "    all_modes({literal}, {precision})").unwrap();
            for mode in 0..4 {
                writeln!(expected, "{}", reference(value, precision, mode)).unwrap();
            }
        }
    }
    for precision in [
        "-9223372036854775807 - 1",
        "-1",
        "10",
        "9223372036854775807",
    ] {
        writeln!(source, "    all_modes(0, {precision})").unwrap();
        for _ in 0..4 {
            writeln!(expected, "InvalidPrecision").unwrap();
        }
    }
    let project = Project::new("duration-fixed-precision");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert!(result.stderr.is_empty(), "{profile}: {result:?}");
        let actual = String::from_utf8_lossy(&result.stdout);
        let actual_lines = actual.lines().collect::<Vec<_>>();
        let expected_lines = expected.lines().collect::<Vec<_>>();
        assert_eq!(actual_lines.len(), expected_lines.len(), "{profile}");
        for (index, (got, want)) in actual_lines.iter().zip(expected_lines).enumerate() {
            assert_eq!(*got, want, "{profile}: case {index}");
        }
    }
}
