# data:ranges · Ganzzahlbereiche

```phos
import "phos_libs":data_ranges as ranges
from "phos_libs":data_ranges import Bound

def main():
    seats := ranges:half_open(2, 6)
    later := ranges:bounds(Bound.Excluded(3), Bound.Unbounded)
    available := ranges:view(seats, later)
    cursor := ranges:iter(available)
    first := ranges:next(cursor!mut) || -1
    second := ranges:next(cursor!mut) || -1
    end := ranges:next(cursor!mut)
    position := ranges:index_offset(available, 5) || -1
    print(first)
    print(second)
    print(end == None)
    print(position)
    print(ranges:contains(seats, 6))
    overlap := ranges:intersect(seats, ranges:inclusive(6, 8))
    print(overlap == None)
```
