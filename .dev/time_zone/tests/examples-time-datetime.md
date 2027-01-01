# Kalender und Zeitstempel

```phos
import "phos_libs":time_datetime as datetime

def main() -> Result[None, datetime:DateTimeErr]:
    value := datetime:from_epoch(-1, 500000000)?
    print(value.date.year, value.date.month, value.date.day)
    print(value.time.hour, value.time.minute, value.time.second, value.time.nanosecond)
    epoch := datetime:to_epoch(value)?
    print(epoch.seconds, epoch.nanosecond)
    week := datetime:weekday(datetime:Date(2021, 1, 1))?
    print(week.week_year, week.week, week.day)
    return Ok(None)
```

```text
1969 12 31
23 59 59 500000000
-1 500000000
2020 53 5
```

## Zeitstempel und Offsets

```phos
import "phos_libs":time_datetime as datetime

def main() -> Result[None, datetime:DateTimeErr]:
    local := datetime:parse("1970-01-01T05:44:59.999999999+05:45")?
    stamp := datetime:to_utc(local)?
    print(datetime:to_unix(stamp, datetime:Precision.Nanoseconds)?)
    print(datetime:format(local)?)
    date := datetime:Date(2024, 1, 31)
    print(datetime:add_calendar(date, 1, 0, datetime:MonthEnd.Reject))
    return Ok(None)
```
