# Monotone Zeit

```phos
import "phos_libs":time_clock as time
import "phos_libs":time_duration as duration

def main() -> Result[None, time:InstantErr]:
    earlier := time:manual_instant(7, 100)?
    later := time:checked_add(earlier, duration:Duration(25))?
    span := time:elapsed_at(earlier, later)?
    print(span.nanoseconds)
    print(time:elapsed_at(later, earlier))
    live := time:monotonic()?
    measured := time:elapsed(live)?
    print(measured.nanoseconds >= 0)
    return Ok(None)
```
