use super::cli_project::Project;
use std::fmt::Write;

#[test]
fn datetime_epoch_and_iso_calendar_vectors() {
    let p = Project::new("datetime-epoch");
    let mut source = String::from(
        "import \"phos_libs\":time_datetime as datetime\n\ndef main() -> Result[None, datetime:DateTimeErr]:\n",
    );
    let mut expected = String::new();
    for (i, row) in include_str!("../.dev/references/datetime/epoch.tsv")
        .lines()
        .enumerate()
    {
        let fields: Vec<_> = row.split('\t').collect();
        let [
            seconds,
            nanos,
            year,
            month,
            day,
            hour,
            minute,
            second,
            week_year,
            week,
            iso_day,
        ] = fields.as_slice()
        else {
            panic!("bad fixture")
        };
        writeln!(source, "    t_{i} := datetime:from_epoch({seconds}, {nanos})?\n    print(t_{i}.date.year, t_{i}.date.month, t_{i}.date.day, t_{i}.time.hour, t_{i}.time.minute, t_{i}.time.second, t_{i}.time.nanosecond)\n    e_{i} := datetime:to_epoch(t_{i})?\n    print(e_{i}.seconds, e_{i}.nanosecond)\n    w_{i} := datetime:weekday(t_{i}.date)?\n    print(w_{i}.week_year, w_{i}.week, w_{i}.day)").unwrap();
        writeln!(expected, "{year} {month} {day} {hour} {minute} {second} {nanos}\n{seconds} {nanos}\n{week_year} {week} {iso_day}").unwrap();
    }
    source.push_str("    return Ok(None)\n");
    p.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn datetime_rejects_bounds_even_when_records_constructed_directly() {
    let p = Project::new("datetime-bounds");
    p.write("main.phos", r#"import "phos_libs":time_datetime as datetime

def main():
    print(datetime:from_epoch(-62135596801, 0))
    print(datetime:from_epoch(253402300800, 0))
    print(datetime:from_epoch(-9223372036854775807 - 1, 0))
    print(datetime:from_epoch(9223372036854775807, 0))
    print(datetime:from_epoch(0, -1))
    print(datetime:from_epoch(0, 1000000000))
    print(datetime:make_date(1900, 2, 29))
    print(datetime:make_date(2000, 2, 29))
    print(datetime:make_date(0, 1, 1))
    print(datetime:make_date(10000, 1, 1))
    print(datetime:make_date(2026, 13, 1))
    print(datetime:make_date(2026, 4, 31))
    print(datetime:make_date(2026, 1, 0))
    print(datetime:make_time(24, 0, 0, 0))
    print(datetime:make_time(23, 60, 0, 0))
    print(datetime:make_time(23, 59, 60, 0))
    print(datetime:make_time(0, 0, 0, 1000000000))
    print(datetime:to_epoch(datetime:DateTime(datetime:Date(2026, 2, 30), datetime:TimeOfDay(0, 0, 0, 0))))
    print(datetime:to_epoch(datetime:DateTime(datetime:Date(2026, 1, 1), datetime:TimeOfDay(0, -1, 0, 0))))
    print(datetime:weekday(datetime:Date(0, 1, 1)))
    print(datetime:days_in_year(1900))
    print(datetime:days_in_year(2000))
    print(datetime:days_in_year(10000))
"#);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        let actual = String::from_utf8_lossy(&out.stdout);
        let lines: Vec<_> = actual.lines().collect();
        assert_eq!(lines.len(), 23, "{actual}");
        assert_eq!(&lines[..4], &["Err(OutOfRange)"; 4]);
        assert_eq!(&lines[4..6], &["Err(InvalidTime)"; 2]);
        assert_eq!(lines[6], "Err(InvalidDate)");
        assert!(lines[7].starts_with("Ok("), "{actual}");
        assert_eq!(&lines[8..13], &["Err(InvalidDate)"; 5]);
        assert_eq!(&lines[13..17], &["Err(InvalidTime)"; 4]);
        assert_eq!(
            &lines[17..],
            &[
                "Err(InvalidDate)",
                "Err(InvalidTime)",
                "Err(InvalidDate)",
                "Ok(365)",
                "Ok(366)",
                "Err(InvalidDate)"
            ]
        );
    }
}
