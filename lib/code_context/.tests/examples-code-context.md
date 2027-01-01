# Abbruch und Fristen

```phos
import "phos_libs":code_context as context
import "phos_libs":time_deadline as deadline
import "phos_libs":time_clock as time

def label(active context:Context) -> Str:
    return context:value(active, "job") || "?"

def main() -> Result[None, deadline:DeadlineErr]:
    base := context:root(deadline:at(time:Instant(110, 7)))
    parent := context:with_value(base, "job", "parent")
    request := context:derive(parent, deadline:at(time:Instant(200, 7)))?
    child := context:with_value(request, "job", "worker")
    print(context:bind_callback(child, label))
    print(label(parent))
    print(deadline:expired_at(child.limit, time:Instant(109, 7)))
    print(deadline:expired_at(child.limit, time:Instant(110, 7)))
    context:cancel(parent)
    print(context:cancelled(child))
    return Ok(None)
```

## Vertrag des Alpha-Entwurfs
