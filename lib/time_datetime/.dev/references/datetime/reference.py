"""Regenerate epoch.tsv with Python stdlib only, run from any directory."""
from datetime import datetime, timezone, timedelta
from pathlib import Path
import random

base = datetime(1970, 1, 1, tzinfo=timezone.utc)
lo, hi = -62135596800, 253402300799
seconds = [
    lo, lo + 1, -2203977600, -2203891200, -86401, -86400, -86399,
    -1, 0, 1, 86399, 86400, 951782399, 951782400, 951868799,
    951868800, 1609459200, 1640995200, hi - 1, hi,
]
rng = random.Random(27491)
seconds += [rng.randint(lo, hi) for _ in range(32)]
with Path(__file__).with_name("epoch.tsv").open("w", encoding="ascii", newline="\n") as out:
    for i, sec in enumerate(seconds):
        value = base + timedelta(seconds=sec)
        wy, week, day = value.isocalendar()
        ns = [0, 1, 123456789, 999999999][i % 4]
        fields = [sec, ns, value.year, value.month, value.day, value.hour,
                  value.minute, value.second, wy, week, day]
        out.write("\t".join(map(str, fields)) + "\n")
