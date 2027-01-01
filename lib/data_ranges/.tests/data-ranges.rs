use crate::cli_project::Project;

fn check_profiles(tag: &str, source: &str, expected: &str) {
    let project = Project::new(tag);
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        let actual = String::from_utf8(output.stdout).unwrap();
        let mut lines = actual.lines();
        for (index, line) in expected.lines().enumerate() {
            assert_eq!(lines.next(), Some(line), "{profile} line {}", index + 1);
        }
        assert_eq!(lines.next(), None, "{profile}");
        assert!(output.stderr.is_empty(), "{profile}: {:?}", output.stderr);
    }
}

#[test]
fn handbook() {
    let source = include_str!("examples-ranges.md")
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    check_profiles("ranges-handbook", source, "4\n5\ntrue\n1\nfalse\ntrue\n");
}

#[test]
fn signed_domain_against_rust_range_bounds() {
    use std::fmt::Write;
    use std::ops::{Bound::*, RangeBounds};

    // Every possible first and last member is either an endpoint or its
    // immediate neighbour. Include both neighbours even at the signed edges.
    let endpoints = [i64::MIN, i64::MIN + 1, -2, 0, 2, i64::MAX - 1, i64::MAX];
    let mut bounds = vec![Unbounded];
    let mut probes = Vec::new();
    for x in endpoints {
        bounds.extend([Included(x), Excluded(x)]);
        probes.extend(
            [x.checked_sub(1), Some(x), x.checked_add(1)]
                .into_iter()
                .flatten(),
        );
    }
    probes.sort_unstable();
    probes.dedup();

    let mut source = String::from(
        r#"import "phos_libs":data_ranges as ranges
from "phos_libs":data_ranges import Bound, Range

def main():
    cases List[Range] := []
"#,
    );
    let mut cases = Vec::new();
    for &lower in &bounds {
        for &upper in &bounds {
            cases.push((lower, upper));
            writeln!(
                source,
                "    cases.append(ranges:bounds(Bound.{lower:?}, Bound.{upper:?}))"
            )
            .unwrap();
        }
    }
    for (first, last) in [(i64::MIN, i64::MIN), (3, -2), (-2, 2), (i64::MAX, i64::MAX)] {
        cases.push((Included(first), Excluded(last)));
        cases.push((Included(first), Included(last)));
        writeln!(
            source,
            "    cases.append(ranges:half_open({first}, {last}))"
        )
        .unwrap();
        writeln!(
            source,
            "    cases.append(ranges:inclusive({first}, {last}))"
        )
        .unwrap();
    }
    writeln!(source, "    probes List[Int] := {probes:?}").unwrap();
    source.push_str(
        r#"    for left in cases:
        for point in probes:
            print(ranges:contains(left, point), ranges:index_offset(left, point))
        cursor := ranges:iter(left)
        other := ranges:iter(left)
        for _step in 0..10:
            print(ranges:next(cursor!mut))
        print(ranges:next(other!mut))
        for right in cases:
            clipped := ranges:view(left, right)
            overlap := ranges:intersect(left, right)
            if overlap != None:
                print(overlap.first, overlap.last, clipped.first, clipped.last)
            else:
                print(clipped.first > clipped.last)
"#,
    );

    let mut expected = String::new();
    for left in &cases {
        let first = probes.iter().copied().find(|x| left.contains(x));
        for &x in &probes {
            let present = left.contains(&x);
            let offset = present.then(|| x.abs_diff(first.unwrap()));
            writeln!(expected, "{present} {offset:?}").unwrap();
        }
        let mut values = first
            .into_iter()
            .flat_map(|x| x..=i64::MAX)
            .take_while(|x| left.contains(x));
        for _ in 0..10 {
            writeln!(expected, "{:?}", values.next()).unwrap();
        }
        writeln!(expected, "{first:?}").unwrap();
        for right in &cases {
            // Derive overlaps by filtering witness points, independently of
            // Phos's normalization and endpoint comparisons.
            let mut common = probes
                .iter()
                .filter(|x| left.contains(x) && right.contains(x));
            if let Some(lo) = common.next() {
                let hi = common.next_back().unwrap_or(lo);
                writeln!(expected, "{lo} {hi} {lo} {hi}").unwrap();
            } else {
                writeln!(expected, "true").unwrap();
            }
        }
    }
    check_profiles("ranges-bounds", &source, &expected);
}
