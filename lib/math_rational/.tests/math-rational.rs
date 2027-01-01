use crate::cli_project::Project;
use std::fmt::Write;

#[test]
fn math_rational_matches_go_in_dev_and_prod() {
    let mut source = String::from(
        r#"import "phos_libs":math_rational as rat
import "phos_libs":prim_core as core

def show(result Result[rat:Rational, rat:RationalErr]!take):
    match result!take:
        Ok(value):
            print(f"{value.numerator}/{value.denominator}")
        Err(error):
            print(error)

def pair(top Int, bottom Int, num Int, den Int):
    left := rat:Rational(top, bottom)
    right := rat:Rational(num, den)
    rounded := rat:to_float(left) || 0.0
    print(core:bits64(rounded))
    show(rat:from_float(rounded))
    show(rat:ratio(top, bottom))
    show(rat:normalize(left))
    print(rat:compare(left, right))
    show(rat:add(left, right))
    show(rat:subtract(left, right))
    show(rat:multiply(left, right))
    show(rat:divide(left, right))

def main():
    show(rat:from_float(core:from_bits64(9218868437227405312)))
    show(rat:from_float(core:from_bits64(9221120237041090560)))
    show(rat:from_float(core:from_bits64(1)))
    show(rat:from_float(-0.0))
    smallest := rat:from_int(-9223372036854775807 - 1)
    print(rat:to_int(smallest))
    print(rat:to_int(rat:Rational(6, -3)))
    print(rat:to_int(rat:Rational(-3, 2)))
    print(rat:to_int(rat:Rational(-9223372036854775807 - 1, -1)))
    print(rat:to_int(rat:Rational(0, 0)))
    print(rat:to_float(rat:Rational(1, -4)))
    print(rat:to_float(rat:Rational(1, 0)))
"#,
    );
    let mut expected = String::from(
        "NonFinite\nNonFinite\nOverflow\n0/1\nOk(-9223372036854775808)\nOk(-2)\nErr(NotInteger)\nErr(Overflow)\nErr(ZeroDenominator)\nOk(-0.25)\nErr(ZeroDenominator)\n",
    );
    // Frozen math/big.Rat answers keep CI independent of the Go toolchain.
    for row in include_str!("../.dev/references/rational.txt").lines() {
        let fields: Vec<_> = row.split_whitespace().collect();
        assert_eq!(fields.len(), 12);
        let args = fields[..4]
            .join(", ")
            .replace("-9223372036854775808", "-9223372036854775807 - 1");
        writeln!(source, "    pair({args})").unwrap();
        // Both ratio and normalize must produce the canonical left operand.
        writeln!(expected, "{}", fields[4..6].join("\n")).unwrap();
        writeln!(expected, "{}", fields[6]).unwrap();
        writeln!(expected, "{}", fields[6..].join("\n")).unwrap();
    }
    let project = Project::new("math-rational");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn math_rational_handbook_in_dev_and_prod() {
    let project = Project::new("math-rational-manual");
    let manual = include_str!("examples-math-rational.md");
    let example = manual
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    project.write("main.phos", example);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            "1/2\nErr(NotInteger)\nErr(ZeroDenominator)\n",
            "{profile}"
        );
    }
}
