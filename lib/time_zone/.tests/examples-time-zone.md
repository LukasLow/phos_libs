# Ortszeiten und IANA-Zonen

```phos
import "phos_libs":time_datetime as datetime
import "phos_libs":time_zone as zone

def main() -> Result[None, datetime:DateTimeErr]:
    berlin := zone:load("Europe/Berlin")?
    autumn := datetime:DateTime(datetime:Date(2024, 10, 27), datetime:TimeOfDay(2, 30, 0, 0))
    candidates := zone:resolve(berlin, autumn)?
    for stamp in candidates:
        value := zone:convert(berlin, stamp)?
        print(datetime:format(value)?)
    print(zone:load("Europe/Missing"))
    return Ok(None)
```

```text
2024-10-27T02:30:00+02:00
2024-10-27T02:30:00+01:00
Err(UnknownZone)
```
