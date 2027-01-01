use super::cli_project::Project;
use std::fmt::Write;

// A separate two-pass reference: calculate a mean of shifted observations,
// then scale centered differences before squaring to avoid overflow.
fn reference(values: &[f64]) -> (f64, Option<f64>) {
    let origin = values[0];
    let count = values.len() as f64;
    let shifted_mean: f64 = values.iter().map(|v| (v - origin) / count).sum();
    let variance = (values.len() > 1).then(|| {
        let scale = (count - 1.0).sqrt();
        values
            .iter()
            .map(|v| ((v - origin - shifted_mean) / scale).powi(2))
            .sum()
    });
    (origin + shifted_mean, variance)
}

fn literal(value: f64) -> String {
    format!("from_bits({})", value.to_bits())
}

#[test]
fn stats_summary_matches_two_pass_reference() {
    let project = Project::new("stats-summary");
    let mut source = String::from(
        r#"from "phos_libs":stat_statistics import Summary, StatsErr, summarize

type AppErr one:
    from StatsErr

def wrapped(values Slice[F64]) -> Result[Summary, AppErr]:
    return summarize(values)?

def!rs from_bits(bits U64) -> F64:
    return rs(bits) -> F64 { f64::from_bits(bits) }

def report(values Slice[F64]):
    result := summarize(values) || Summary(-1, 0.0, None)
    variance := result.sample_variance || -1.0
    print(result.count, result.mean, variance)

def main():
    print(summarize([]))
    print(wrapped([]))
    nan := from_bits(9221120237041090560)
    positive_inf := from_bits(9218868437227405312)
    negative_inf := from_bits(18442240474082181120)
    maximum := from_bits(9218868437227405311)
    minimum := from_bits(18442240474082181119)
    huge := from_bits(7598952565167317594)
    print(summarize([nan]))
    print(summarize([1.0, positive_inf]))
    print(summarize([negative_inf, 1.0]))
    print(summarize([maximum, minimum]))
    print(summarize([huge, 0.0]))
    full List[F64] := [99.0, 1.0, 2.0, 3.0, 99.0]
    report(full[1..4])
    print(full)
"#,
    );
    let cases = [
        vec![7.0],
        vec![f64::MAX],
        vec![f64::MAX; 3],
        vec![f64::MAX; 7],
        vec![f64::MAX; 32],
        vec![-f64::MAX; 3],
        vec![-f64::MAX; 32],
        vec![42.0; 257],
        vec![0.1; 3],
        vec![f64::from_bits(1); 3],
        vec![1.0, 2.0, 3.0],
        vec![-2.0, -1.0, 1.0, 2.0],
        vec![1e16, 1e16 + 2.0, 1e16 + 4.0, 1e16 + 6.0],
        vec![1e16 + 6.0, 1e16 + 4.0, 1e16 + 2.0, 1e16],
        vec![0.0, 1.8e154],
        vec![0.0, 1.5e154, 0.0, 1.5e154, 0.0, 1.5e154],
        vec![1e-150, 2e-150, 3e-150],
    ];
    let mut cases = cases.into_iter().collect::<Vec<_>>();
    // Deterministic varied sizes, signs, shifts and input ordering.
    let mut state = 0x75b3_e312_u32;
    for index in 0..64 {
        let offset = match index % 4 {
            0 => 0.0,
            1 => 1e12,
            2 => -1e15,
            _ => 1e16,
        };
        let mut values = Vec::new();
        for _ in 0..(2 + index * 3) {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            values.push(offset + f64::from((state % 20_001) as i32 - 10_000));
        }
        cases.push(values);
    }
    for values in &cases {
        let input = values
            .iter()
            .copied()
            .map(literal)
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(source, "    report([{input}])").unwrap();
    }
    project.write("app.phos", &source);
    let prefix = concat!(
        "Err(Empty)\nErr(StatsErr(Empty))\n",
        "Err(NonFiniteInput)\nErr(NonFiniteInput)\nErr(NonFiniteInput)\n",
        "Err(NumericOverflow)\nErr(NumericOverflow)\n",
        "3 2 1\n[99.0, 1.0, 2.0, 3.0, 99.0]\n",
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let actual = stdout
            .strip_prefix(prefix)
            .unwrap_or_else(|| panic!("{profile}: {stdout}"));
        assert_eq!(actual.lines().count(), cases.len());
        for (index, (line, values)) in actual.lines().zip(&cases).enumerate() {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            assert_eq!(fields.len(), 3, "{profile}: {line}");
            assert_eq!(
                fields[0].parse::<usize>().unwrap(),
                values.len(),
                "{profile} case {index}"
            );
            let mean = fields[1].parse::<f64>().unwrap();
            let variance = fields[2].parse::<f64>().unwrap();
            let (expected_mean, expected_variance) = reference(values);
            assert!(mean.is_finite(), "{profile} case {index}: {line}");
            let spread = values
                .iter()
                .map(|v| (v - values[0]).abs())
                .fold(0.0_f64, f64::max);
            if expected_mean == f64::MAX || spread == 0.0 {
                assert_eq!(mean, expected_mean, "{profile} case {index}");
            } else {
                let tolerance =
                    2.0 * (expected_mean.next_up() - expected_mean).abs() + spread * 1e-12;
                assert!(
                    (mean - expected_mean).abs() <= tolerance,
                    "{profile} case {index}: mean {mean}, expected {expected_mean}"
                );
            }
            if let Some(expected) = expected_variance {
                assert!(
                    variance.is_finite() && variance >= 0.0,
                    "{profile} case {index}: {line}"
                );
                assert!(
                    (variance - expected).abs() <= expected.abs() * 1e-12,
                    "{profile} case {index}: variance {variance}, expected {expected}"
                );
            } else {
                assert_eq!(variance, -1.0, "{profile} case {index}: single observation");
            }
        }
    }
}

#[test]
fn stats_summary_preserves_cancelled_residual() {
    // All six permutations and their negatives. The exact mean is ±1/3;
    // the exact sample variance is 10^32 + 1/3 (10^32 in F64).
    // Do not derive the mean from the shifted two-pass reference: that
    // reference also loses the unit residual, and its spread tolerance
    // would mask the error.
    let project = Project::new("stats-cancellation");
    let mut source = String::from(
        r#"from "phos_libs":stat_statistics import Summary, summarize

def report(values Slice[F64]):
    result := summarize(values) || Summary(-1, 0.0, None)
    variance := result.sample_variance || -1.0
    print(result.count, result.mean, variance)

def main():
"#,
    );
    let permutations = [
        [1e16, 1.0, -1e16],
        [1e16, -1e16, 1.0],
        [1.0, 1e16, -1e16],
        [1.0, -1e16, 1e16],
        [-1e16, 1e16, 1.0],
        [-1e16, 1.0, 1e16],
    ];
    for sign in [1.0, -1.0] {
        for values in permutations {
            let input = values
                .iter()
                .map(|&v| format!("{:.1}", sign * v))
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(source, "    report([{input}])").unwrap();
        }
    }
    project.write("app.phos", &source);
    let mut mean_failures = Vec::new();
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(stdout.lines().count(), 12);
        for (index, line) in stdout.lines().enumerate() {
            let mut fields = line.split_whitespace();
            assert_eq!(fields.next(), Some("3"), "{profile}: {line}");
            let mean = fields.next().unwrap().parse::<f64>().unwrap();
            let variance = fields.next().unwrap().parse::<f64>().unwrap();
            let expected = if index < 6 { 1.0 / 3.0 } else { -1.0 / 3.0 };
            if !mean.is_finite() || (mean - expected).abs() > f64::EPSILON {
                mean_failures.push(format!(
                    "{profile} permutation {index}: mean {mean}, expected {expected}"
                ));
            }
            assert!(
                variance.is_finite() && (variance - 1e32).abs() <= 1e20,
                "{profile} permutation {index}: variance {variance}"
            );
            assert!(fields.next().is_none(), "{profile}: {line}");
        }
    }
    assert!(mean_failures.is_empty(), "{}", mean_failures.join("\n"));
}

#[test]
fn stats_online_preserves_state_and_reports_typed_boundaries() {
    let project = Project::new("stats-online");
    project.write(
        "app.phos",
        r#"from "phos_libs":stat_statistics import accumulator, push, finish, Summary, summarize

def!rs from_bits(bits U64) -> F64:
    return rs(bits) -> F64 { f64::from_bits(bits) }

def main():
    state := accumulator()
    print(finish(state))
    print(push(state!mut, 7.0))
    print(finish(state))
    print(push(state!mut, from_bits(9221120237041090560)))
    print(finish(state))
    print(push(state!mut, 3.0))
    print(finish(state))
    max := from_bits(9218868437227405311)
    min := from_bits(18442240474082181119)
    extreme := accumulator()
    print(push(extreme!mut, max))
    print(push(extreme!mut, min))
    print(finish(extreme))
    print(push(extreme!mut, max))
    print(finish(extreme))
    print(summarize([1.0, 2.0, 3.0]))
"#,
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        let stdout = String::from_utf8(out.stdout).unwrap();
        let lines = stdout.lines().collect::<Vec<_>>();
        assert_eq!(lines[0], "Err(Empty)");
        assert_eq!(lines[1], "Ok(true)");
        assert_eq!(
            lines[2],
            "Ok(OnlineSummary { count: 1, sum: Some(7.0), min: 7.0, max: 7.0, mean: 7.0, sample_variance: None, population_variance: 0.0, sample_stddev: None, population_stddev: 0.0 })"
        );
        assert_eq!(lines[3], "Err(NonFiniteInput)");
        assert_eq!(lines[4], lines[2], "rejected push must be atomic");
        assert_eq!(lines[5], "Ok(true)");
        assert_eq!(
            lines[6],
            "Ok(OnlineSummary { count: 2, sum: Some(10.0), min: 3.0, max: 7.0, mean: 5.0, sample_variance: Some(8.0), population_variance: 4.0, sample_stddev: Some(2.8284271247461903), population_stddev: 2.0 })"
        );
        assert_eq!(lines[7], "Ok(true)");
        assert_eq!(lines[8], "Err(NumericOverflow)");
        assert!(lines[9].contains("count: 1, sum: Some("));
        assert_eq!(lines[10], "Ok(true)");
        assert!(lines[11].contains("count: 2, sum: None"));
        assert!(lines[11].contains("sample_variance: Some(0.0), population_variance: 0.0"));
        assert_eq!(
            lines[12],
            "Ok(Summary { count: 3, mean: 2.0, sample_variance: Some(1.0) })"
        );
    }
}

#[test]
fn stats_online_reports_exact_cancelled_sum_and_high_offset_variance() {
    let project = Project::new("stats-online-numeric");
    let mut source = String::from(
        r#"from "phos_libs":stat_statistics import accumulator, push, finish

def!rs from_bits(bits U64) -> F64:
    return rs(bits) -> F64 { f64::from_bits(bits) }

def report(data Slice[F64]):
    state := accumulator()
    for value in data:
        accepted := push(state!mut, value) || false
        if not accepted:
            print("push-error")
            return
    snapshot := finish(state)
    match snapshot!take:
        Ok(result):
            sum := result.sum || 0.0
            variance := result.sample_variance || -1.0
            stddev := result.sample_stddev || -1.0
            print(result.count, sum, result.min, result.max, result.mean, variance, result.population_variance, stddev, result.population_stddev)
        Err(error):
            print(error)

def main():
"#,
    );
    let mut cases = Vec::new();
    for sign in [1.0, -1.0] {
        for values in [
            [1e16, 1.0, -1e16],
            [1e16, -1e16, 1.0],
            [1.0, 1e16, -1e16],
            [1.0, -1e16, 1e16],
            [-1e16, 1e16, 1.0],
            [-1e16, 1.0, 1e16],
        ] {
            cases.push(values.map(|v| sign * v).to_vec());
        }
    }
    cases.extend([
        vec![1e16, 1e16 + 2.0, 1e16 + 4.0, 1e16 + 6.0],
        vec![1e16 + 6.0, 1e16 + 4.0, 1e16 + 2.0, 1e16],
        vec![f64::from_bits(1); 3],
        vec![0.0, 1.8e154],
        vec![1e-150, 2e-150, 3e-150],
        vec![7.0],
    ]);
    for values in &cases {
        let input = values
            .iter()
            .copied()
            .map(literal)
            .collect::<Vec<_>>()
            .join(", ");
        writeln!(source, "    report([{input}])").unwrap();
    }
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout.lines().count(), cases.len());
        for (index, (line, values)) in stdout.lines().zip(&cases).enumerate() {
            let actual = line
                .split_whitespace()
                .map(|s| s.parse::<f64>().unwrap())
                .collect::<Vec<_>>();
            assert_eq!(actual.len(), 9);
            assert_eq!(actual[0], values.len() as f64);
            assert_eq!(
                actual[2],
                values.iter().copied().fold(f64::INFINITY, f64::min)
            );
            assert_eq!(
                actual[3],
                values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            );
            let (mut mean, mut sample) = reference(values);
            let sum = if index < 12 {
                let residual = if index < 6 { 1.0 } else { -1.0 };
                mean = residual / 3.0;
                sample = Some(1e32);
                residual
            } else {
                values.iter().sum::<f64>()
            };
            // Sum rounded in one finite F64, compensated accumulation may
            // differ from naive reference by one ULP for high-offset input.
            assert!(
                (actual[1] - sum).abs() <= 2.0 * (sum.next_up() - sum).abs(),
                "{profile} case {index}: {line}"
            );
            assert!(
                (actual[4] - mean).abs() <= 2.0 * (mean.next_up() - mean).abs(),
                "{profile} case {index}: {line}"
            );
            let population =
                sample.unwrap_or(0.0) * (values.len() - 1) as f64 / values.len() as f64;
            let population = if population.is_finite() {
                population
            } else {
                sample.unwrap() * ((values.len() - 1) as f64 / values.len() as f64)
            };
            for (got, want) in [
                (actual[5], sample.unwrap_or(-1.0)),
                (actual[6], population),
                (actual[7], sample.map_or(-1.0, f64::sqrt)),
                (actual[8], population.sqrt()),
            ] {
                assert!(
                    got.is_finite() && (got - want).abs() <= want.abs() * 1e-12,
                    "{profile} case {index}: got {got}, expected {want}"
                );
            }
        }
    }
}
