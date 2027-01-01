use super::cli_project::Project;
use std::fmt::Write;

fn literal(n: i64) -> String {
    if n == i64::MIN {
        "-9223372036854775807 - 1".into()
    } else {
        n.to_string()
    }
}

#[test]
fn monotone_instant_checked_arithmetic_matches_signed_reference() {
    let p = Project::new("time-instant");
    let mut source = String::from(
        r#"import "phos_libs":time_clock as time
import "phos_libs":time_duration as duration

def show_instant(value Result[time:Instant, time:InstantErr]):
    match value:
        Ok(point):
            print(point.nanoseconds, point.clock_id)
        Err(error):
            print(error)

def show_duration(value Result[duration:Duration, time:InstantErr]):
    match value:
        Ok(span):
            print(span.nanoseconds)
        Err(error):
            print(error)

def main():
"#,
    );
    let mut expected = String::new();
    let mut pairs = vec![
        (0, 0),
        (0, 1),
        (10, -5),
        (-10, 5),
        (i64::MAX, 1),
        (i64::MIN, -1),
        (i64::MAX, i64::MIN),
        (i64::MIN, i64::MAX),
        (0, i64::MIN),
        (i64::MIN, i64::MIN),
        (i64::MAX, i64::MAX),
        (i64::MIN + 1, i64::MAX - 1),
    ];
    let mut word = 0xa53c_d3e4_729b_81f0_u64;
    for _ in 0..32 {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        let a = word as i64;
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        pairs.push((a, word as i64));
    }
    for (i, (a, b)) in pairs.into_iter().enumerate() {
        writeln!(source,"    a_{i} I64 := {}\n    b_{i} I64 := {}\n    p_{i} := time:Instant(a_{i}, 7)\n    q_{i} := time:Instant(b_{i}, 7)\n    show_instant(time:checked_add(p_{i}, duration:Duration(b_{i})))\n    show_instant(time:checked_sub(p_{i}, duration:Duration(b_{i})))\n    show_duration(time:difference(p_{i}, q_{i}))\n    show_duration(time:elapsed_at(q_{i}, p_{i}))",literal(a),literal(b)).unwrap();
        for r in [a.checked_add(b), a.checked_sub(b)] {
            if let Some(n) = r {
                writeln!(expected, "{n} 7").unwrap();
            } else {
                writeln!(expected, "Overflow").unwrap();
            }
        }
        match a.checked_sub(b) {
            Some(n) => writeln!(expected, "{n}").unwrap(),
            None => writeln!(expected, "Overflow").unwrap(),
        }
        if a < b {
            writeln!(expected, "Reversed").unwrap();
        } else {
            match a.checked_sub(b) {
                Some(n) => writeln!(expected, "{n}").unwrap(),
                None => writeln!(expected, "Overflow").unwrap(),
            }
        }
    }
    source.push_str("    show_duration(time:difference(time:Instant(3, 7), time:Instant(3, 8)))\n    show_duration(time:elapsed_at(time:Instant(0, 7), time:Instant(1, 0)))\n");
    expected.push_str("DifferentClock\nDifferentClock\n");
    p.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn monotone_live_clock_and_elapsed_use_same_process_domain() {
    let p = Project::new("time-clock");
    p.write(
        "main.phos",
        r#"import "phos_libs":time_clock as time

def main() -> Result[None, time:InstantErr]:
    earlier := time:monotonic()?
    later := time:monotonic()?
    span := time:elapsed_at(earlier, later)?
    live := time:elapsed(earlier)?
    print(earlier.clock_id == 0 and later.clock_id == 0)
    print(span.nanoseconds >= 0 and live.nanoseconds >= 0)
    print(time:elapsed_at(time:Instant(0, 1), later))
    return Ok(None)
"#,
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "true\ntrue\nErr(DifferentClock)\n",
            "{profile}"
        );
    }
}

#[test]
fn monotone_handbook_and_manual_domain_boundary() {
    let p = Project::new("time-handbook");
    let doc = include_str!("examples-time.md");
    let code = doc
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    p.write("main.phos", code);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "25\nErr(Reversed)\ntrue\n"
        );
    }
    p.write(
        "main.phos",
        r#"import "phos_libs":time_clock as time

def main() -> Result[None, time:InstantErr]:
    print(time:manual_instant(0, 0))
    point := time:manual_instant(9, -1)?
    print(time:elapsed(point))
    return Ok(None)
"#,
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Err(DifferentClock)\nErr(DifferentClock)\n"
        );
    }
    p.write(
        "main.phos",
        "import \"phos_libs\":time_clock as time\n\ndef main():\n    print(time:read_monotonic_ns())\n",
    );
    let hidden = p.invoke("check", &["main.phos"]);
    assert!(
        !hidden.status.success(),
        "raw native helper is not a public export: {hidden:?}"
    );
}

#[test]
fn one_monotonic_target_survives_partial_operations() {
    let p = Project::new("time-deadline");
    p.write(
        "main.phos",
        r#"import "phos_libs":time_clock as time
import "phos_libs":time_duration as duration

def remaining(target time:Instant, ticks I64) -> Result[None, time:InstantErr]:
    sample := time:manual_instant(42, ticks)?
    delta := time:difference(target, sample)?
    print(delta.nanoseconds, delta.nanoseconds <= 0)
    return Ok(None)

def main() -> Result[None, time:InstantErr]:
    origin := time:manual_instant(42, 999999999)?
    target := time:checked_add(origin, duration:Duration(11))?
    remaining(target, 1000000000)?
    remaining(target, 1000000008)?
    remaining(target, 1000000010)?
    remaining(target, 1000000011)?
    return Ok(None)
"#,
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "10 false\n2 false\n0 true\n-1 true\n"
        );
    }
}
