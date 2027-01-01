"""Interleave timed processes, compare checksums and report heap traffic."""
from pathlib import Path
from statistics import median
import subprocess
import sys

root = Path(sys.argv[1])
samples = {}
sums = {}
memory = {}
programs = ['baseline-time', 'current-time', 'go']
for trial in range(8):
    for name in programs if trial % 2 else programs[::-1]:
        out = subprocess.check_output([root / name], text=True)
        for row in out.splitlines():
            case, size, ns, calls, total, digest = row.split(',')
            assert sums.setdefault((case, size), digest) == digest
            key = case, size, name
            if trial:
                samples.setdefault(key, []).append(int(ns))
                if name == 'go':
                    memory[key] = (calls, total)
for name in ['baseline', 'current']:
    out = subprocess.check_output([root / (name + '-memory')], text=True)
    for row in out.splitlines():
        case, size, _, calls, total, digest = row.split(',')
        assert sums[case, size] == digest
        memory[case, size, name + '-time'] = calls, total
for key, data in sorted(samples.items()):
    unit = 262144 if key[1] != '0' else 1
    print(*key, *(round(f(data)/unit, 2) for f in (median, min, max)),
          *memory[key], sums[key[:2]])
