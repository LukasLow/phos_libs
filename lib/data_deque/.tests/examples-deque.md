# Doppelseitige Warteschlangen mit data:deque

```phos
import "phos_libs":data_deque as deque

def main():
    jobs deque:Deque[Str] := deque:bounded(2)
    jobs.push_back("Bericht")
    jobs.push_front("Alarm")
    rejected := jobs.push_back("Archiv") || ""
    print(rejected)
    deque:rotate(jobs!mut, 1)
    view := jobs.make_contiguous()
    for index in 0..len(view):
        if index in 0..len(view):
            print(view[index])
    last := jobs.pop_back() || "leer"
    first := jobs.pop_front() || "leer"
    empty := jobs.pop_front() || "leer"
    print(last)
    print(first)
    print(empty)
```
