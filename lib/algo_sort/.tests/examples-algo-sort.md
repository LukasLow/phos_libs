# Listen sortieren und mischen

```phos
import "phos_libs":algo_sort as sort

def priority(number Int!read) -> Int:
    return number // 10

def higher(left Int!read, right Int!read) -> Bool:
    return left > right

def main():
    jobs := [23, 12, 21, 10]
    sort:sort_by_key(jobs!mut, priority)
    print(jobs)
    sort:sort_by(jobs!mut, higher)
    print(jobs, sort:is_sorted_by(jobs, higher))
    empty List[Int] := []
    print(sort:is_sorted(empty))
    state := sort:shuffle(jobs!mut, 0) || -1
    print(state, jobs)
```

```text
[12, 10, 23, 21]
[23, 21, 12, 10] true
true
-1 [23, 21, 12, 10]
```
