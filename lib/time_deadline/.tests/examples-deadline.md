# Absolute monotone Fristen

```phos
import "phos_libs":time_clock as time
import "phos_libs":time_duration as duration
import "phos_libs":time_deadline as deadline
from "phos_libs":time_deadline import Limit

def main() -> Result[None, deadline:DeadlineErr]:
    beginning := time:Instant(100, 7)
    parent := deadline:after_at(beginning, duration:Duration(10))?
    child := deadline:at(time:Instant(120, 7))
    outer := deadline:Limit.Finite(parent!take)
    inner := deadline:Limit.Finite(child!take)
    limit deadline:Limit := deadline:min(outer, inner)?
    ms := duration:Unit.Millisecond
    match limit:
        Limit.Finite(bound):
            for ticks in [105, 109, 110]:
                sample := time:Instant(ticks, 7)
                rest := deadline:remaining_at(bound, sample)?
                plan := deadline:wait_at(limit, sample, ms, deadline:Event.Pending)?
                print(rest.nanoseconds, plan)
            print(deadline:check_at(bound, time:Instant(110, 8)))
        Limit.Unlimited: print("unlimited")
    return Ok(None)
```

```text
5 ForUnits(1)
1 ForUnits(1)
0 Timeout
Err(DifferentClock)
```

## Endliche Fristen

## Grenzen kombinieren

## Vor jedem blockierenden Schritt
