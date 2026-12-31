"""Feed independent offsets from a matching IANA zoneinfo directory to zone_audit.rs."""
from datetime import datetime, timedelta, timezone
from pathlib import Path
import sys
from zoneinfo import ZoneInfo, _common

base = datetime(1970, 1, 1, tzinfo=timezone.utc)
root = Path(sys.argv[1])
lines = (root / "tzdata.zi").read_text().splitlines()
assert lines[0] == "# version 2026f"
for row in lines:
    if not row.startswith(("Z ", "L ")):
        continue
    name = row.split()[1 if row.startswith("Z ") else -1]
    with (root / name).open("rb") as source:
        zone = ZoneInfo.from_file(source)
        source.seek(0)
        transitions = _common.load_data(source)[1]
    instants = {-5364662400, 4133980799}
    for sec in transitions:
        instants.update((sec - 1, sec))
    # Sample POSIX footer rules as well as the explicit TZif transitions.
    for year in range(1800, 2101):
        for month in (1, 4, 7, 10):
            instants.add(int(datetime(year, month, 15, tzinfo=timezone.utc).timestamp()))
    for sec in sorted(instants):
        if -5364662400 <= sec < 4133980800:
            local = (base + timedelta(seconds=sec)).astimezone(zone)
            # A local time obtained from UTC exists. The other fold either
            # selects the same instant or identifies the second occurrence.
            other = local.replace(fold=1 - local.fold).astimezone(timezone.utc)
            alternate = (other - base) // timedelta(seconds=1)
            print(name, sec, int(local.utcoffset().total_seconds()), alternate)
