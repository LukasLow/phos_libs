use super::cli_project::Project;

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
fn zone_transitions_and_local_candidates() {
    both(
        "time-zones",
        r#"import "phos_libs":time_datetime as datetime
import "phos_libs":time_zone as zone

def main() -> Result[None, datetime:DateTimeErr]:
    berlin := zone:load("Europe/Berlin")?
    print(zone:database_version())
    print(zone:load("Europe/Missing"))
    print(zone:offset_at(berlin, datetime:Epoch(-2422054409, 999999999)))
    print(zone:offset_at(berlin, datetime:Epoch(-2422054408, 0)))
    print(zone:offset_at(berlin, datetime:Epoch(-775828800, 0)))
    print(zone:offset_at(berlin, datetime:Epoch(1711846799, 999999999)))
    print(zone:offset_at(berlin, datetime:Epoch(1711846800, 0)))
    print(zone:offset_at(berlin, datetime:Epoch(1729990799, 999999999)))
    print(zone:offset_at(berlin, datetime:Epoch(1729990800, 0)))
    print(zone:offset_at(berlin, datetime:Epoch(-5364662401, 0)))
    print(zone:offset_at(berlin, datetime:Epoch(4133980800, 0)))
    print(zone:offset_at(berlin, datetime:Epoch(0, 1000000000)))
    utc := zone:load("Etc/UTC")?
    print(zone:offset_at(utc, datetime:Epoch(-5364662400, 0)))
    print(zone:offset_at(utc, datetime:Epoch(4133980799, 999999999)))
    print(zone:convert(berlin, datetime:Epoch(4133980799, 0)))
    print(zone:resolve(berlin, datetime:DateTime(datetime:Date(1800, 1, 1), datetime:TimeOfDay(0, 0, 0, 0))))
    print(zone:resolve(berlin, datetime:DateTime(datetime:Date(2025, 2, 29), datetime:TimeOfDay(0, 0, 0, 0))))
    half := datetime:TimeOfDay(2, 30, 0, 123)
    gap := zone:resolve(berlin, datetime:DateTime(datetime:Date(2024, 3, 31), half!take))?
    print(len(gap))
    fold := zone:resolve(berlin, datetime:DateTime(datetime:Date(2024, 10, 27), datetime:TimeOfDay(2, 30, 0, 123)))?
    kathmandu := zone:load("Asia/Kathmandu")?
    india := zone:load("Asia/Kolkata")?
    print(len(fold))
    for candidate in fold:
        here := zone:convert(berlin, candidate)?
        print(candidate.seconds, candidate.nanosecond, datetime:format(here)?)
        stamp := datetime:to_utc(here)?
        nepal := zone:convert(kathmandu, stamp)?
        delhi := zone:convert(india, stamp)?
        print(datetime:format(nepal)?, datetime:format(delhi)?)
    # Berlin's 1945 return from double summer time spans UTC midnight.
    autumn := datetime:DateTime(datetime:Date(1945, 9, 24), datetime:TimeOfDay(2, 30, 0, 999999999))
    repeated := zone:resolve(berlin, autumn)?
    for moment in repeated:
        value := zone:convert(berlin, moment)?
        print(moment.seconds, datetime:format(value)?)
    # A fold can also repeat just half an hour.
    island := zone:load("Australia/Lord_Howe")?
    local := datetime:DateTime(datetime:Date(2024, 4, 7), datetime:TimeOfDay(1, 45, 0, 0))
    twice := zone:resolve(island, local)?
    for moment in twice:
        value := zone:convert(island, moment)?
        print(moment.seconds, datetime:format(value)?)
    noon := zone:convert(berlin, datetime:Epoch(1711796400, 0))?
    tomorrow := datetime:add_calendar(noon.local.date, 0, 1, datetime:MonthEnd.Reject)?
    next_day := zone:resolve(berlin, datetime:DateTime(tomorrow!take, datetime:TimeOfDay(12, 0, 0, 0)))?
    for moment in next_day:
        print(len(next_day), moment.seconds - 1711796400)
    apia := zone:load("Pacific/Apia")?
    skip := zone:resolve(apia, datetime:DateTime(datetime:Date(2011, 12, 30), datetime:TimeOfDay(12, 0, 0, 0)))?
    print(len(skip))
    return Ok(None)
"#,
        "2026f
Err(UnknownZone)
Ok(3208)
Ok(3600)
Ok(10800)
Ok(3600)
Ok(7200)
Ok(7200)
Ok(3600)
Err(OutOfRange)
Err(OutOfRange)
Err(InvalidTime)
Ok(0)
Ok(0)
Err(OutOfRange)
Err(OutOfRange)
Err(InvalidDate)
0
2
1729989000 123 2024-10-27T02:30:00.000000123+02:00
2024-10-27T06:15:00.000000123+05:45 2024-10-27T06:00:00.000000123+05:30
1729992600 123 2024-10-27T02:30:00.000000123+01:00
2024-10-27T07:15:00.000000123+05:45 2024-10-27T07:00:00.000000123+05:30
-765937800 1945-09-24T02:30:00.999999999+03:00
-765934200 1945-09-24T02:30:00.999999999+02:00
1712414700 2024-04-07T01:45:00+11:00
1712416500 2024-04-07T01:45:00+10:30
1 82800
0
",
    );
}

#[test]
fn civil_handbook_examples() {
    for (topic, outputs) in [
        (
            include_str!("examples-time-datetime.md"),
            &[
                "1969 12 31\n23 59 59 500000000\n-1 500000000\n2020 53 5\n",
                "-1\n1970-01-01T05:44:59.999999999+05:45\nErr(InvalidDate)\n",
            ][..],
        ),
        (
            include_str!("examples-time-zone.md"),
            &["2024-10-27T02:30:00+02:00\n2024-10-27T02:30:00+01:00\nErr(UnknownZone)\n"][..],
        ),
    ] {
        let text = topic;
        let examples: Vec<_> = text
            .split("```phos\n")
            .skip(1)
            .map(|part| part.split("```").next().unwrap())
            .collect();
        assert_eq!(examples.len(), outputs.len());
        for (code, expected) in examples.into_iter().zip(outputs) {
            both("civil-example", code, expected);
        }
    }
}
