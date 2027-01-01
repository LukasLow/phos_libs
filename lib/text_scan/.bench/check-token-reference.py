#!/usr/bin/env python3
"""Compare benchmark spans/checksums with independent Python and Go references."""
import csv
from pathlib import Path
import re
import subprocess
import sys

MASK = (1 << 64) - 1
def rotate(value, count):
    return ((value << count) | (value >> (64-count))) & MASK

def digest(spans):
    result = 14695981039346656037
    for begin, end, ending in spans:
        result = ((result * 1099511628211) & MASK) ^ begin ^ rotate(end,21) ^ rotate(ending,42)
    return result

def expected():
    for name, pattern in [("ascii","abc\r\n\tz\n"), ("unicode","aé中😀e\u0301\r\n\t")]:
        raw = pattern.encode()
        source = raw * (1048576 // len(raw))
        tokens = [(match.start(), match.end(), 0) for match in re.finditer(rb"[^\x09-\x0d\x20]+", source)]
        lines = []
        begin = 0
        for match in re.finditer(rb"\n", source):
            end = match.start()
            ending = 2 if end > begin and source[end-1:end] == b"\r" else 1
            lines.append((begin, end-(ending==2), ending))
            begin = match.end()
        if begin < len(source):
            lines.append((begin, len(source), 0))
        for mode, spans in [("tokens",tokens), ("lines",lines)]:
            yield (name,mode), (digest(spans), len(spans), len(source), source.count(b"\n")+1, len(source.rsplit(b"\n",1)[-1].decode())+1)

def main():
    reference = dict(expected())
    go = subprocess.check_output(["go","run",str(Path(__file__).with_name("tokens-reference.go"))],text=True)
    parsed = {}
    for row in csv.reader(go.splitlines()):
        parsed[tuple(row[:2])] = tuple(map(int,row[2:]))
    assert parsed == reference, (parsed,reference)
    with open(sys.argv[1]) as file:
        rows = list(csv.DictReader(file))
    for row in rows:
        actual = tuple(int(row[key]) for key in ["hash","count","byte_offset","line","column"])
        assert actual == reference[row["fixture"],row["mode"]], row
    print(f"{len(rows)} actual Legacy measurements match Python and Go reference spans/positions")
if __name__ == "__main__":
    main()
