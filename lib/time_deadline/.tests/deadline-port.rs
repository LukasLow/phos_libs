use super::cli_project::Project;
use std::fmt::Write;

fn literal(n: i64) -> String {
    if n == i64::MIN {
        "-9223372036854775807 - 1".into()
    } else {
        n.to_string()
    }
}

fn profiles(project: &Project, expected: &str) {
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn deadline_checked_coordinates_match_independent_i128_oracle() {
    let project = Project::new("deadline-oracle");
    let mut source = String::from(
        r#"import "phos_libs":time_clock as time
import "phos_libs":time_duration as duration
import "phos_libs":time_deadline as deadline

def show_deadline(result Result[deadline:Deadline, deadline:DeadlineErr]):
    match result:
        Ok(limit):
            print(limit.expires_at.nanoseconds, limit.expires_at.clock_id)
        Err(error): print(error)

def show_remaining(result Result[duration:Duration, deadline:DeadlineErr]):
    match result:
        Ok(span): print(span.nanoseconds)
        Err(error): print(error)

def show_check(result Result[None, deadline:DeadlineErr]):
    match result:
        Ok(_value): print("ok")
        Err(error): print(error)

def main():
"#,
    );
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
        (i64::MAX, 0),
        (i64::MIN, 0),
        (i64::MAX, -1),
        (-1, i64::MAX),
        (0, i64::MAX),
    ];
    let mut word = 0x4ab7_630c_8cc2_9f4d_u64;
    for _ in 0..32 {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        let a = word as i64;
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1);
        pairs.push((a, word as i64));
    }
    let mut expected = String::new();
    for (index, (a, b)) in pairs.into_iter().enumerate() {
        writeln!(
            source,
            "    left_{index} I64 := {}\n    right_{index} I64 := {}\n    point_{index} := time:Instant(left_{index}, 7)\n    sample_{index} := time:Instant(right_{index}, 7)\n    show_deadline(deadline:after_at(point_{index}, duration:Duration(right_{index})))\n    limit_{index} := deadline:at(point_{index})\n    show_remaining(deadline:remaining_at(limit_{index}, sample_{index}))\n    print(deadline:expired_at(limit_{index}, sample_{index}))\n    show_check(deadline:check_at(limit_{index}, sample_{index}))",
            literal(a), literal(b)
        ).unwrap();
        if b < 0 {
            writeln!(expected, "NegativeTimeout").unwrap();
        } else if let Ok(expiry) = i64::try_from(i128::from(a) + i128::from(b)) {
            writeln!(expected, "{expiry} 7").unwrap();
        } else {
            writeln!(expected, "Overflow").unwrap();
        }
        let remaining = (i128::from(a) - i128::from(b)).max(0);
        if let Ok(value) = i64::try_from(remaining) {
            writeln!(expected, "{value}").unwrap();
        } else {
            writeln!(expected, "Overflow").unwrap();
        }
        let expired = b >= a;
        writeln!(
            expected,
            "Ok({expired})\n{}",
            if expired { "Expired" } else { "ok" }
        )
        .unwrap();
    }
    project.write("main.phos", &source);
    profiles(&project, &expected);
}

#[test]
fn deadline_reuses_one_absolute_limit_and_rejects_mixed_clocks() {
    let project = Project::new("deadline-sequence");
    project.write(
        "main.phos",
        r#"import "phos_libs":time_clock as time
import "phos_libs":time_duration as duration
import "phos_libs":time_deadline as deadline

def main() -> Result[None, deadline:DeadlineErr]:
    beginning := time:Instant(100, 4)
    limit := deadline:after_at(beginning, duration:Duration(10))?
    for ticks in [100, 103, 107, 110, 150]:
        sample := time:Instant(ticks, 4)
        remaining := deadline:remaining_at(limit, sample)?
        print(remaining.nanoseconds, deadline:expired_at(limit, sample))
    print(deadline:remaining_at(limit, time:Instant(110, 5)))
    print(deadline:expired_at(limit, time:Instant(110, 5)))
    print(deadline:check_at(limit, time:Instant(111, 0)))
    zero := deadline:after_at(beginning, duration:Duration(0))?
    print(deadline:expired_at(zero, beginning))
    print(deadline:check_at(zero, beginning))
    print(limit.expires_at.nanoseconds, limit.expires_at.clock_id)
    return Ok(None)
"#,
    );
    profiles(
        &project,
        "10 Ok(false)\n7 Ok(false)\n3 Ok(false)\n0 Ok(true)\n0 Ok(true)\nErr(DifferentClock)\nErr(DifferentClock)\nErr(DifferentClock)\nOk(true)\nErr(Expired)\n110 4\n",
    );
}

#[test]
fn deadline_handbook_example() {
    let project = Project::new("deadline-handbook");
    let text = include_str!("examples-deadline.md");
    let code = text
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    project.write("main.phos", code);
    profiles(
        &project,
        "5 ForUnits(1)\n1 ForUnits(1)\n0 Timeout\nErr(DifferentClock)\n",
    );
}

#[test]
fn deadline_min_preserves_the_earliest_finite_coordinate() {
    let project = Project::new("deadline-min");
    project.write(
        "main.phos",
        r#"import "phos_libs":time_clock as time
import "phos_libs":time_duration as duration
import "phos_libs":time_deadline as deadline
from "phos_libs":time_deadline import Limit

def show(limit deadline:Limit) -> Result[None, deadline:DeadlineErr]:
    match limit:
        Limit.Finite(bound):
            rest := deadline:remaining_at(bound, time:Instant(105, 7))?
            print(bound.expires_at.nanoseconds, rest.nanoseconds)
        Limit.Unlimited: print("unlimited")
    return Ok(None)

def main() -> Result[None, deadline:DeadlineErr]:
    parent := deadline:Limit.Finite(deadline:at(time:Instant(110, 7)))
    free := deadline:Limit.Unlimited
    for ticks in [120, 108, 110]:
        child := deadline:Limit.Finite(deadline:at(time:Instant(ticks, 7)))
        show(deadline:min(parent, child)?)?
        show(deadline:min(child, parent)?)?
    show(deadline:min(free, parent)?)?
    show(deadline:min(parent, free)?)?
    show(deadline:min(free, free)?)?
    other := deadline:Limit.Finite(deadline:at(time:Instant(110, 8)))
    print(deadline:min(parent, other))
    print(deadline:min(other, parent))
    last := time:Instant(9223372036854775807, 7)
    maximum := deadline:Limit.Finite(deadline:after_at(last, duration:Duration(0))?)
    show(deadline:min(maximum, free)?)?
    show(deadline:min(free, maximum)?)?
    show(deadline:min(maximum, parent)?)?
    print(deadline:after_at(last, duration:Duration(-1)))
    print(deadline:after_at(last, duration:Duration(1)))
    return Ok(None)
"#,
    );
    profiles(
        &project,
        concat!(
            "110 5\n110 5\n108 3\n108 3\n110 5\n110 5\n110 5\n110 5\nunlimited\n",
            "Err(DifferentClock)\nErr(DifferentClock)\n",
            "9223372036854775807 9223372036854775702\n",
            "9223372036854775807 9223372036854775702\n110 5\n",
            "Err(NegativeTimeout)\nErr(Overflow)\n"
        ),
    );
}

#[test]
fn deadline_adapter_rechecks_after_progress_and_early_wake() {
    let project = Project::new("deadline-adapter");
    project.write(
        "main.phos",
        r#"import "phos_libs":time_clock as time
import "phos_libs":time_duration as duration
import "phos_libs":time_deadline as deadline

type Transfer all:
    ticks I64
    wall I64
    transferred I64

def step(state Transfer!mut, limit deadline:Limit, elapsed I64, wall_jump I64, bytes I64):
    state.ticks += elapsed
    state.wall += wall_jump
    state.transferred += bytes
    sample := time:Instant(state.ticks, 7)
    plan := deadline:wait_at(limit, sample, duration:Unit.Millisecond, deadline:Event.Pending)
    print(state.wall, state.transferred, plan)

def main() -> Result[None, deadline:DeadlineErr]:
    state := Transfer(100, 0, 0)
    origin := time:Instant(state.ticks, 7)
    parent := deadline:Limit.Finite(deadline:after_at(origin, duration:Duration(2000001))?)
    child := deadline:Limit.Finite(deadline:at(time:Instant(9000000, 7)))
    limit := deadline:min(parent, child)?
    step(state!mut, limit, 0, 0, 0)
    step(state!mut, limit, 1000001, 9000000, 3)
    step(state!mut, limit, 0, -18000000, 0)
    step(state!mut, limit, 999999, 0, 2)
    step(state!mut, limit, 1, 0, 0)
    step(state!mut, limit, 1, 0, 0)
    end := time:Instant(2000101, 7)
    ms := duration:Unit.Millisecond
    pending := deadline:Event.Pending
    print(deadline:wait_at(limit, end, ms, deadline:Event.Cancelled))
    print(deadline:wait_at(limit, end, ms, deadline:Event.Eof))
    print(deadline:wait_at(limit, time:Instant(0, 8), ms, pending))
    print(deadline:wait_at(deadline:Limit.Unlimited, end, ms, pending))
    zero := deadline:Limit.Finite(deadline:after_at(origin, duration:Duration(0))?)
    print(deadline:wait_at(zero, origin, ms, pending))
    last := time:Instant(9223372036854775807, 7)
    maximum := deadline:Limit.Finite(deadline:at(last))
    print(deadline:wait_at(maximum, time:Instant(-1, 7), ms, pending))
    print(deadline:wait_at(maximum, time:Instant(0, 7), ms, pending))
    print(deadline:wait_at(maximum, time:Instant(0, 7), duration:Unit.Nanosecond, pending))
    print(deadline:wait_at(maximum, time:Instant(9223372036854775806, 7), ms, pending))
    print(deadline:wait_at(maximum, last, ms, pending))
    return Ok(None)
"#,
    );
    profiles(
        &project,
        concat!(
            "0 0 Ok(ForUnits(3))\n9000000 3 Ok(ForUnits(1))\n",
            "-9000000 3 Ok(ForUnits(1))\n-9000000 5 Ok(ForUnits(1))\n",
            "-9000000 5 Ok(Timeout)\n-9000000 5 Ok(Timeout)\n",
            "Ok(Cancelled)\nOk(Eof)\nErr(DifferentClock)\nOk(Unlimited)\n",
            "Ok(Timeout)\nErr(Overflow)\nOk(ForUnits(9223372036855))\n",
            "Ok(ForUnits(9223372036854775807))\nOk(ForUnits(1))\nOk(Timeout)\n"
        ),
    );
}
