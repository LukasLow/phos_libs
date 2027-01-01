use super::cli_project::Project;

fn check(name: &str, source: &str, expected: &str) {
    let project = Project::new(name);
    project.write("app.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn partitions_and_weights() {
    check(
        "stats-weights",
        r#"import "phos_libs":stat_statistics as stats

def main():
    left := stats:accumulator()
    right := stats:accumulator()
    print(stats:push(left!mut, 10000000000000000.0))
    print(stats:push(right!mut, 1.0))
    print(stats:push(right!mut, -10000000000000000.0))
    merged := stats:merge(left, right) || stats:accumulator()
    print(merged.count, left.count, right.count)
    match stats:finish(merged):
        Ok(result): print(result.sum, result.mean)
        Err(error): print(error)
    print(stats:weighted([1.0, 3.0, 99.0], [1.0, 1.0, 0.0]))
    print(stats:weighted([1.0], [0.0]))
    print(stats:weighted([1.0], [-1.0]))
    print(stats:weighted([1.0], []))
    print(stats:variance([2.0, 4.0], Some(2.0), 1))
    print(stats:stddev([2.0, 4.0], None, 0))
    print(stats:variance([1.0], None, 1))
"#,
        concat!(
            "Ok(true)\nOk(true)\nOk(true)\n3 1 2\nSome(1.0) 0.3333333333333333\n",
            "Ok(WeightedSummary { mean: 2.0, population_variance: 1.0, sample_variance: Some(2.0) })\n",
            "Err(InvalidWeight)\nErr(InvalidWeight)\nErr(LengthMismatch)\n",
            "Ok(4.0)\nOk(1.0)\nErr(InvalidCorrection)\n",
        ),
    );
}

#[test]
fn order_and_windows() {
    check(
        "stats-order",
        r#"import "phos_libs":stat_statistics as stats

def main():
    data := [9.0, 1.0, 4.0, 1.0, 4.0, 0.0]
    print(stats:median(data[1..5]))
    print(stats:quantile(data, 0.0), stats:percentile(data, 100.0))
    print(stats:quartiles(data))
    print(stats:modes(data))
    print(stats:histogram(data, [1.0, 4.0, 9.0]))
    print(stats:moving_mean(data, 3))
    print(data)
    print(stats:median([]), stats:quantile(data, -0.5), stats:percentile(data, 101.0))
    print(stats:moving_mean(data, 0), stats:moving_mean(data, 7))
    print(stats:histogram(data, [1.0, 1.0]))
    print(stats:moving_mean([10000000000000000.0, 1.0, -10000000000000000.0], 3))
"#,
        concat!(
            "Ok(2.5)\nOk(0.0) Ok(9.0)\n",
            "Ok(Quartiles { lower: 1.0, median: 2.5, upper: 4.0, iqr: 3.0 })\n",
            "Ok([1.0, 4.0])\nOk([1, 2, 2, 1])\n",
            "Ok([4.666666666666667, 2.0, 3.0, 1.6666666666666667])\n",
            "[9.0, 1.0, 4.0, 1.0, 4.0, 0.0]\n",
            "Err(Empty) Err(InvalidProbability) Err(InvalidProbability)\n",
            "Err(InvalidWindow) Err(InvalidWindow)\nErr(InvalidEdges)\n",
            "Ok([0.3333333333333333])\n",
        ),
    );
}

#[test]
fn pairs_and_normal() {
    check(
        "stats-pairs",
        r#"import "phos_libs":stat_statistics as stats

def main():
    xx := [1.0, 2.0, 3.0]
    yy := [8.0, 6.0, 4.0]
    print(stats:covariance(xx, yy, 1))
    print(stats:correlation(xx, yy))
    print(stats:linear_regression(xx, yy))
    print(stats:correlation(xx, [1.0, 1.0, 1.0]))
    print(stats:linear_regression([1.0, 1.0], [1.0, 2.0]))
    print(stats:covariance(xx, [1.0], 0))
    dist := stats:NormalDist(2.0, 3.0)
    print(stats:cdf(dist, 2.0), stats:inv_cdf(dist, 0.5))
    print(stats:pdf(stats:NormalDist(0.0, 0.0), 0.0))
    print(stats:inv_cdf(dist, 1.0))
    print(stats:samples(dist, [0.5, 0.5]))
    print(stats:samples(dist, [0.5, 0.0]))
"#,
        concat!(
            "Ok(-2.0)\nOk(-1.0)\nOk(Regression { slope: -2.0, intercept: 10.0 })\n",
            "Err(ConstantInput)\nErr(ConstantInput)\nErr(LengthMismatch)\n",
            "Ok(0.5) Ok(2.0)\nErr(InvalidScale)\nErr(InvalidProbability)\n",
            "Ok([2.0, 2.0])\nErr(InvalidProbability)\n",
        ),
    );
}

#[test]
fn extremes_and_borrowed_inputs() {
    check(
        "stats-extremes",
        r#"import "phos_libs":stat_statistics as stats

def!rs bits(number U64) -> F64:
    return rs(number) -> F64 { f64::from_bits(number) }

def main():
    maximum := bits(9218868437227405311)
    tiny := bits(1)
    nan := bits(9221120237041090560)
    infinity := bits(9218868437227405312)
    left := stats:accumulator()
    right := stats:accumulator()
    _ := stats:push(left!mut, maximum)
    _ := stats:push(right!mut, -maximum)
    print(stats:merge(left, right))
    print(left.count, right.count, left.origin == maximum, right.origin == -maximum)
    left.count = 9223372036854775807
    print(stats:merge(left, right))
    print(stats:median([-maximum, maximum]))
    print(stats:quartiles([-maximum, -maximum, maximum, maximum]))
    print(stats:quantile([1.0], nan), stats:median([nan]), stats:modes([infinity]))
    print(stats:variance([0.0], Some(infinity), 0), stats:variance([0.0], None, -1))
    print(stats:variance([maximum, -maximum], None, 0))
    large := stats:stddev([maximum, -maximum], None, 0) || -1.0
    small := stats:stddev([tiny, -tiny], None, 0) || -1.0
    print(large == maximum, small == tiny)
    print(stats:weighted([nan, 1.0], [0.0, 1.0]), stats:weighted([0.0], [infinity]))
    print(stats:weighted([0.0, 1.0], [tiny, maximum]))
    print(stats:histogram([], [0.0]), stats:histogram([nan], []), stats:moving_mean([1.0, nan], 1))
    print(stats:correlation([-maximum, maximum], [tiny, 0.0]))
    print(stats:covariance([maximum, -maximum], [maximum, -maximum], 0))
    print(stats:correlation([0.0, nan], [1.0, 2.0]))
    print(stats:cdf(stats:NormalDist(0.0, tiny), -maximum))
    print(stats:pdf(stats:NormalDist(0.0, tiny), 0.0))
    print(stats:samples(stats:NormalDist(0.0, -1.0), []))
    print(stats:inv_cdf(stats:NormalDist(0.0, maximum), 0.99))
    print(stats:geometric_mean([-1.0]), stats:harmonic_mean([0.0, -1.0]))
    print(stats:harmonic_mean([2.0, 0.0]), stats:geometric_mean([1.0, 1.0]))
    print(stats:mean([0.1, 0.1, 0.1]))
    values := [10000000000000000.0, 10000000000000002.0]
    weights := [1.0, 1.0]
    print(stats:variance(values, None, 1))
    print(stats:weighted(values, weights))
    print(values, weights)
"#,
        concat!(
            "Err(NumericOverflow)\n1 1 true true\nErr(NumericOverflow)\n",
            "Ok(0.0)\nErr(NumericOverflow)\n",
            "Err(InvalidProbability) Err(NonFiniteInput) Err(NonFiniteInput)\n",
            "Err(NonFiniteInput) Err(InvalidCorrection)\nErr(NumericOverflow)\ntrue true\n",
            "Err(NonFiniteInput) Err(NonFiniteInput)\nErr(NumericOverflow)\n",
            "Ok([0, 0]) Err(NonFiniteInput) Err(NonFiniteInput)\n",
            "Ok(-1.0)\nErr(NumericOverflow)\nErr(NonFiniteInput)\n",
            "Ok(0.0)\nErr(NumericOverflow)\nErr(InvalidScale)\nErr(NumericOverflow)\n",
            "Err(InvalidDomain) Err(InvalidDomain)\nOk(0.0) Ok(1.0)\nOk(0.1)\n",
            "Ok(2.0)\nOk(WeightedSummary { mean: 1e16, population_variance: 1.0, sample_variance: Some(2.0) })\n",
            "[1e16, 1.0000000000000002e16] [1.0, 1.0]\n"
        ),
    );
}

#[test]
fn handbook_examples() {
    let docs = include_str!("examples-stats.md");
    let examples: Vec<_> = docs
        .split("```phos\n")
        .skip(1)
        .map(|block| block.split_once("```").unwrap().0)
        .collect();
    assert_eq!(examples.len(), 4);
    check(
        "stats-doc-summary",
        examples[0],
        "2\nSome(1.0)\nErr(Empty)\n0.3333333333333333\n",
    );
    check(
        "stats-doc-online",
        examples[1],
        concat!(
            "Err(Empty)\nOk(true)\n",
            "Ok(OnlineSummary { count: 1, sum: Some(1.0), min: 1.0, max: 1.0, mean: 1.0, sample_variance: None, population_variance: 0.0, sample_stddev: None, population_stddev: 0.0 })\n",
            "Ok(true)\nOk(true)\n",
            "Ok(OnlineSummary { count: 3, sum: Some(6.0), min: 1.0, max: 3.0, mean: 2.0, sample_variance: Some(1.0), population_variance: 0.6666666666666666, sample_stddev: Some(1.0), population_stddev: 0.816496580927726 })\n",
        ),
    );
    check(
        "stats-doc-order",
        examples[2],
        concat!(
            "2 1 1\nOk(WeightedSummary { mean: 2.0, population_variance: 1.0, sample_variance: Some(2.0) })\n",
            "Ok(2.0) Ok(1.5)\nOk(1.0)\nOk(0.6666666666666666)\n",
            "Ok([1, 1, 1])\nOk([2.0, 1.5])\nErr(InvalidProbability)\n[3.0, 1.0, 2.0]\n",
        ),
    );
    check(
        "stats-doc-normal",
        examples[3],
        concat!(
            "Ok(Regression { slope: 2.0, intercept: 1.0 })\nOk(1.0)\nOk(2.0)\n",
            "Ok(0.5)\nOk([10.0])\nErr(InvalidProbability)\n",
        ),
    );
}

#[test]
fn split_offset_and_tail_references() {
    let project = Project::new("stats-split-reference");
    project.write(
        "app.phos",
        r#"import "phos_libs":stat_statistics as stats

def main():
    data := [10000000000000000.0, 10000000000000002.0, 10000000000000004.0, 10000000000000006.0]
    for cut in 0..=4:
        left := stats:accumulator()
        right := stats:accumulator()
        for value in data[0..cut]:
            _ := stats:push(left!mut, value) || false
        for value in data[cut..4]:
            _ := stats:push(right!mut, value) || false
        joined := stats:merge(left, right) || stats:accumulator()
        print(joined.count, joined.sample_variance)
    dist := stats:NormalDist(0.0, 1.0)
    density := stats:pdf(dist, 0.0) || -1.0
    tail := stats:cdf(dist, -8.0) || -1.0
    central := stats:inv_cdf(dist, 0.975) || -1.0
    rare := stats:inv_cdf(dist, 0.000001) || -1.0
    print(density, tail, central, rare)
"#,
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(
            out.status.success() && out.stderr.is_empty(),
            "{profile}: {out:?}"
        );
        let stdout = String::from_utf8(out.stdout).unwrap();
        let values = stdout
            .split_whitespace()
            .map(|s| s.parse::<f64>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(values.len(), 14);
        // Offsets 0,2,4,6 have squared deviations 9+1+1+9 at every cut.
        for pair in values[..10].as_chunks::<2>().0 {
            assert_eq!(pair[0], 4.0);
            assert!((pair[1] - 20.0 / 3.0).abs() <= 1e-14);
        }
        // Independent math.erfc and statistics.NormalDist references.
        let expected = [
            0.3989422804014327,
            6.220960574271819e-16,
            1.959963984540054,
            -4.753424308822899,
        ];
        for (&actual, target) in values[10..].iter().zip(expected) {
            assert!(
                (actual - target).abs() <= 2e-12 * target.abs(),
                "{profile}: {actual} vs {target}"
            );
        }
    }
}

#[test]
fn numeric_revision() {
    use std::fmt::Write;
    let project = Project::new("stats-revision");
    let mut source = String::from(
        r#"import "phos_libs":stat_statistics as stats

def!rs bits(number U64) -> F64:
    return rs(number) -> F64 { f64::from_bits(number) }

def main():
"#,
    );
    let literal = |x: f64| format!("bits({})", x.to_bits());
    let mut expected = Vec::new();
    let data = [
        2f64.powi(110),
        2f64.powi(55),
        1.,
        1.,
        1.,
        -2f64.powi(95),
        3.,
        2.,
        4.,
    ];
    let row = data.map(literal).join(", ");
    for width in 1..=data.len() {
        writeln!(
            source,
            r#"    windows{width} := stats:moving_mean([{row}], {width}) || []
    for value in windows{width}:
        print(value)"#
        )
        .unwrap();
        for window in data.windows(width) {
            let sum: i128 = window.iter().map(|&x| x as i128).sum();
            expected.push(sum as f64 / width as f64);
        }
    }
    // Even the least subnormal must survive repeated overflows and cancellation.
    let max = f64::MAX;
    let tiny = f64::from_bits(1);
    let extreme = [
        max,
        max,
        max,
        max,
        max,
        max,
        -max,
        -max,
        3. * tiny,
        3. * tiny,
        max,
        max,
    ];
    let row = extreme.map(literal).join(", ");
    writeln!(
        source,
        r#"    extreme := [{row}]
    means := stats:moving_mean(extreme, 6) || []
    for value in means:
        print(value)"#
    )
    .unwrap();
    let third = max / 3.;
    expected.extend([max, 2. * third, third, third * 0.5, tiny, tiny, tiny]);
    // The first two values alone put this mean exactly at the midpoint.
    let unit = 2f64.powi(1023);
    let midpoint_start = expected.len();
    for (tail, want) in [
        (0., unit / 2.),
        (tiny, (unit / 2.).next_up()),
        (-tiny, unit / 2.),
    ] {
        let row = [unit, unit.next_up(), tail, 0.].map(literal).join(", ");
        let id = expected.len();
        writeln!(
            source,
            r#"    ties{id} := stats:moving_mean([{row}], 4) || []
    for value in ties{id}:
        print(value)"#
        )
        .unwrap();
        expected.push(want);
    }
    let midpoint_end = expected.len();
    for shift in [-400, 0, 480] {
        let small = literal(2f64.powi(-600 + shift));
        let big = literal(1.5 * 2f64.powi(474 + shift));
        for (first, last) in [(&small, &big), (&big, &small)] {
            writeln!(
                source,
                r#"    match stats:weighted([0.0, 3.0], [{first}, {last}]):
        Ok(result):
            sample := result.sample_variance || -1.0
            print(sample)
        Err(error): print(error)"#
            )
            .unwrap();
            expected.push(4.5);
        }
    }
    let minimum = f64::MIN_POSITIVE;
    let next = minimum.next_up();
    let xs = format!(
        "[{}, {}, {}]",
        literal(minimum),
        literal(next),
        literal(next)
    );
    let ys = format!("[0.0, {}, {}]", literal(1e308), literal(1e308));
    for (first, last) in [(&xs, &ys), (&ys, &xs)] {
        let id = expected.len();
        writeln!(
            source,
            r#"    covariance{id} := stats:covariance({first}, {last}, 1) || -1.0
    print(covariance{id})"#
        )
        .unwrap();
        expected.push(f64::from_bits(1) * 1e308 / 3.);
    }
    for exponent in [0_u64, 1, 50, 500, 1000] {
        let base = f64::from_bits(minimum.to_bits() + (exponent << 52));
        let end = f64::from_bits(base.to_bits() + 3);
        for (x0, x1, y0, y1) in [(base, end, minimum, next), (minimum, next, base, end)] {
            let [a, b, c, d] = [x0, x1, y0, y1].map(literal);
            writeln!(
                source,
                r#"    match stats:linear_regression([{a}, {b}], [{c}, {d}]):
        Ok(line): print(line.slope)
        Err(error): print(error)"#
            )
            .unwrap();
            expected.push((y1 - y0) / (x1 - x0));
        }
    }
    // Decimal reference values from tests/references/stats/inverse_fit.py.
    let inverse_start = expected.len();
    source.push_str("    normal := stats:NormalDist(0.0, 1.0)\n");
    for (p, score) in [
        (f64::from_bits(1), -38.467405617144344),
        (f64::from_bits(0x3cb0_b6c3_afdd_e064), -8.120594767905024),
        (0.0625_f64.next_down(), -1.5341205443525463),
        (0.0625, -1.5341205443525463),
        (0.5, 0.0),
        (0.9375, 1.5341205443525463),
        (0.9375_f64.next_up(), 1.5341205443525472),
        (1_f64.next_down(), 8.209536151601387),
    ] {
        writeln!(
            source,
            r#"    match stats:inv_cdf(normal, {}):
        Ok(score): print(score)
        Err(error): print(error)"#,
            literal(p)
        )
        .unwrap();
        expected.push(score);
    }
    writeln!(
        source,
        r#"    print(stats:moving_mean(extreme, 0))
    print(stats:moving_mean([bits({}), bits({}), bits({})], 2))"#,
        max.to_bits(),
        max.to_bits(),
        f64::INFINITY.to_bits()
    )
    .unwrap();
    project.write("app.phos", &source);
    let mut failures = Vec::new();
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(
            out.status.success() && out.stderr.is_empty(),
            "{profile}: {out:?}"
        );
        let stdout = String::from_utf8(out.stdout).unwrap();
        let mut lines = stdout.lines();
        assert_eq!(lines.next_back(), Some("Err(NonFiniteInput)"));
        assert_eq!(lines.next_back(), Some("Err(InvalidWindow)"));
        assert_eq!(lines.clone().count(), expected.len());
        let mut previous = f64::NEG_INFINITY;
        for (index, (line, &want)) in lines.zip(&expected).enumerate() {
            let got = line.parse::<f64>().unwrap_or(f64::NAN);
            if want == tiny || want == max || (midpoint_start..midpoint_end).contains(&index) {
                assert_eq!(got, want, "{profile} extreme window {index}");
            }
            if index >= inverse_start {
                assert!(
                    got >= previous,
                    "{profile} inverse {index}: {got} < {previous}"
                );
                previous = got;
            }
            if !got.is_finite() || (got - want).abs() > 4.0 * (want.next_up() - want) {
                failures.push(format!("{profile} {index}: {line} vs {want:e}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}
