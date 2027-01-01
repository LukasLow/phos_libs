use super::cli_project::Project;
use std::fmt::Write;

fn both(tag: &str, source: &str, expected: &str) {
    let project = Project::new(tag);
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn signed_unix_counts_use_floor_and_check_both_edges() {
    let mut source = String::from(
        r#"import "phos_libs":time_datetime as datetime

def show(count I64, unit datetime:Precision) -> Result[None, datetime:DateTimeErr]:
    stamp := datetime:from_unix(count, unit)
    print(stamp.seconds, stamp.nanosecond, datetime:to_unix(stamp, unit)?)
    return Ok(None)

def main() -> Result[None, datetime:DateTimeErr]:
"#,
    );
    let mut expected = String::new();
    for (unit, scale) in [
        ("Seconds", 1_i64),
        ("Milliseconds", 1000),
        ("Microseconds", 1_000_000),
        ("Nanoseconds", 1_000_000_000),
    ] {
        for count in [
            i64::MIN,
            i64::MIN + 1,
            -1_000_000_001,
            -1,
            0,
            1,
            1_000_000_001,
            i64::MAX,
        ] {
            let literal = if count == i64::MIN {
                "-9223372036854775807 - 1".into()
            } else {
                count.to_string()
            };
            writeln!(source, "    show({literal}, datetime:Precision.{unit})?").unwrap();
            writeln!(
                expected,
                "{} {} {count}",
                count.div_euclid(scale),
                count.rem_euclid(scale) * (1_000_000_000 / scale)
            )
            .unwrap();
        }
    }
    source.push_str(r#"    print(datetime:to_unix(datetime:Epoch(-9223372037, 145224191), datetime:Precision.Nanoseconds))
    print(datetime:to_unix(datetime:Epoch(9223372036, 854775808), datetime:Precision.Nanoseconds))
    print(datetime:to_unix(datetime:Epoch(-1, 999999999), datetime:Precision.Milliseconds))
    print(datetime:to_unix(datetime:Epoch(0, -1), datetime:Precision.Seconds))
    return Ok(None)
"#);
    expected.push_str("Err(OutOfRange)\nErr(OutOfRange)\nOk(-1)\nErr(InvalidTime)\n");
    both("time-unix", &source, &expected);
}

#[test]
fn wall_sample_matches_the_host_epoch() {
    use std::time::{SystemTime, UNIX_EPOCH};

    fn host_nanos() -> i128 {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(span) => span.as_nanos() as i128,
            Err(before) => -(before.duration().as_nanos() as i128),
        }
    }

    let project = Project::new("time-wall");
    project.write(
        "main.phos",
        r#"import "phos_libs":time_datetime as datetime

def main() -> Result[None, datetime:DateTimeErr]:
    now := datetime:wall()?
    print(now.seconds, now.nanosecond)
    return Ok(None)
"#,
    );
    for profile in ["dev", "prod"] {
        let before = host_nanos();
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        let after = host_nanos();
        assert!(out.status.success(), "{profile}: {out:?}");
        let line = String::from_utf8(out.stdout).unwrap();
        let (whole, fraction) = line.trim().split_once(' ').unwrap();
        let fraction: i128 = fraction.parse().unwrap();
        assert!((0..1_000_000_000).contains(&fraction));
        let sample = whole.parse::<i128>().unwrap() * 1_000_000_000 + fraction;
        // A wall clock can also jump backwards between observations.
        assert!(
            (before.min(after)..=before.max(after)).contains(&sample),
            "{profile}: {sample} outside {before}..{after}"
        );
    }
}

#[test]
fn calendar_month_policy_and_day_bounds() {
    both(
        "time-calendar",
        r#"import "phos_libs":time_datetime as datetime

def show(date datetime:Date, months I64, days I64) -> Result[None, datetime:DateTimeErr]:
    shifted := datetime:add_calendar(date, months, days, datetime:MonthEnd.Clamp)?
    print(shifted.year, shifted.month, shifted.day)
    return Ok(None)

def main() -> Result[None, datetime:DateTimeErr]:
    jan := datetime:Date(2000, 1, 31)
    show(jan, 1, 0)?
    show(jan, 1, 1)?
    show(jan, -1, 1)?
    show(datetime:Date(1900, 3, 1), 0, -1)?
    show(datetime:Date(1, 1, 1), 0, 3652058)?
    print(datetime:days_in_month(1900, 2), datetime:days_in_month(2000, 2))
    print(datetime:days_in_month(2000, 13))
    print(datetime:add_calendar(jan, 1, 1, datetime:MonthEnd.Reject))
    print(datetime:add_calendar(jan, -9223372036854775807 - 1, 0, datetime:MonthEnd.Clamp))
    print(datetime:add_calendar(jan, 0, 9223372036854775807, datetime:MonthEnd.Clamp))
    print(datetime:add_calendar(datetime:Date(9999, 12, 31), 0, 1, datetime:MonthEnd.Clamp))
    return Ok(None)
"#,
        "2000 2 29\n2000 3 1\n2000 1 1\n1900 2 28\n9999 12 31\nOk(28) Ok(29)\nErr(InvalidDate)\nErr(InvalidDate)\nErr(OutOfRange)\nErr(OutOfRange)\nErr(OutOfRange)\n",
    );
}

#[test]
fn rfc3339_requires_an_exact_known_offset() {
    let mut source = String::from(
        r#"import "phos_libs":time_datetime as datetime

def show(text Str) -> Result[None, datetime:DateTimeErr]:
    value := datetime:parse(text)?
    stamp := datetime:to_utc(value)?
    print(datetime:format(value)?, stamp.seconds, stamp.nanosecond)
    return Ok(None)

def main() -> Result[None, datetime:DateTimeErr]:
    show("1969-12-31t23:59:59.999999999z")?
    show("1970-01-01T05:45:00.0100+05:45")?
    show("1969-12-31T20:30:00-03:30")?
    show("0001-01-01T00:00:00+00:00")?
    show("9999-12-31T23:59:59.9Z")?
    old := datetime:at_offset(datetime:Epoch(0, 0), 3208)?
    print(datetime:format(old))
    print(datetime:at_offset(datetime:Epoch(0, 0), 86400))
"#,
    );
    let mut expected = String::from(
        "1969-12-31T23:59:59.999999999Z -1 999999999\n1970-01-01T05:45:00.01+05:45 0 10000000\n1969-12-31T20:30:00-03:30 0 0\n0001-01-01T00:00:00Z -62135596800 0\n9999-12-31T23:59:59.9Z 253402300799 900000000\nErr(InvalidOffset)\nErr(InvalidOffset)\n",
    );
    for (text, error) in [
        ("", "InvalidSyntax"),
        ("2000-02-29T12:00:00", "InvalidSyntax"),
        ("2000-02-29T12:00:00.Z", "InvalidSyntax"),
        ("2000-02-29T12:00:00.1234567890Z", "InvalidSyntax"),
        ("2000-02-29T12:00:00Z ", "InvalidSyntax"),
        ("2000-02-29T12:00:00+01:00Z", "InvalidSyntax"),
        ("2000-02-29T12:00:00-00:00", "InvalidOffset"),
        ("2000-02-29T12:00:00+24:00", "InvalidOffset"),
        ("2000-02-29T12:00:00-01:60", "InvalidOffset"),
        ("1900-02-29T12:00:00Z", "InvalidDate"),
        ("2016-12-31T23:59:60Z", "InvalidTime"),
        ("0001-01-01T00:00:00+00:01", "OutOfRange"),
        ("9999-12-31T23:59:59-00:01", "OutOfRange"),
    ] {
        writeln!(source, "    print(datetime:parse({text:?}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    source.push_str("    return Ok(None)\n");
    both("time-format", &source, &expected);
}

#[test]
fn every_gregorian_day_matches_a_sequential_calendar() {
    both(
        "time-calendar-cycle",
        r#"import "phos_libs":time_datetime as datetime

# Exercise all four quarter-days as well as the last fractional second.
def check_clock(midnight I64, year I64, month I64, day I64) -> Result[None, datetime:DateTimeErr]:
    tick I64 := 0
    while tick < 86400:
        value := datetime:from_epoch(midnight + tick, 999999999)?
        if value.date.year != year or value.date.month != month or value.date.day != day:
            return Err(datetime:DateTimeErr.InvalidDate)
        if value.time.hour * 3600 + value.time.minute * 60 + value.time.second != tick or value.time.nanosecond != 999999999:
            return Err(datetime:DateTimeErr.InvalidTime)
        epoch := datetime:to_epoch(value)?
        if epoch.seconds != midnight + tick:
            return Err(datetime:DateTimeErr.InvalidTime)
        tick += 1
    return Ok(None)

def main() -> Result[None, datetime:DateTimeErr]:
    check_clock(-62135596800, 1, 1, 1)?
    check_clock(-11670998400, 1600, 2, 29)?
    check_clock(-86400, 1969, 12, 31)?
    check_clock(951782400, 2000, 2, 29)?
    check_clock(253402214400, 9999, 12, 31)?
    seconds I64 := -62135596800
    year I64 := 1
    while year <= 9999:
        month I64 := 1
        while month <= 12:
            last I64 := match month:
                2: 28
                4: 30
                6: 30
                9: 30
                11: 30
                _: 31
            if month == 2 and year % 4 == 0 and (year % 100 != 0 or year % 400 == 0):
                last += 1
            day I64 := 1
            while day <= last:
                value := datetime:from_epoch(seconds, 0)?
                if value.date.year != year or value.date.month != month or value.date.day != day:
                    return Err(datetime:DateTimeErr.InvalidDate)
                epoch := datetime:to_epoch(value)?
                if epoch.seconds != seconds:
                    return Err(datetime:DateTimeErr.InvalidTime)
                seconds += 86400
                day += 1
            month += 1
        year += 1
    print(seconds)
    return Ok(None)
"#,
        "253402300800\n",
    );
}
