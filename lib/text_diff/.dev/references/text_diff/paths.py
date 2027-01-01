"""Optional end-to-end measurements. Only Python's standard library is needed."""

import argparse
import difflib
import io
import os
from pathlib import Path
import re
import resource
import statistics
import subprocess
import sys
import tempfile
import time


def documents(size, changes):
    before = [f"Eintrag {i:06d} — Zürich\n" for i in range(size)]
    after = before.copy()
    for pos in changes:
        after[pos] = f"Neu {pos} — 東京\n"
    return before, after


def cases():
    yield "compare", "empty", 600_000, [], []
    yield "unified", "empty", 600_000, [], []
    mixed = ["Kopf 😀\r\n", "\n", "alt\r\n", "a\n", "\r\n", "é"]
    changed = ["Kopf 😀\r\n", "\n", "neu\n", "a\r\n", "\r\n", "é\n"]
    yield "unified", "mixed", 12_000, mixed, changed
    yield "unified", "insert", 12_000, [], mixed
    yield "unified", "delete", 12_000, mixed, []
    for label, size, steps, repeats in [
        ("typical", 1000, [10, 15, 17, 100, 202, 350, 497, 820, 910, 990], (4500, 360)),
        ("large", 20_000, range(250, 20_000, 500), (180, 18)),
    ]:
        left, right = documents(size, steps)
        del right[60]
        right.insert(75, "eingefügt\n")
        yield "compare", label, repeats[0], left, right
        yield "unified", label, repeats[1], left, right
    yield "compare", "dense", 300, *documents(128, range(128))
    pool = ["Straße 😀", "Strasse 😀", "Straße 🙂", "Strand", "straße", "東京", "Straßen", "Straße"]
    for label, size, runs in [("empty", 0, 300_000), ("typical", 100, 1400), ("large", 4000, 40)]:
        choices = [f"Straße {i}" if i % 3 else f"語 {i}" for i in range(size)]
        if size:
            choices[5:13] = pool
            choices[-2:] = ["Straße 😀", "Straße 🏡"]
        yield "close", label, runs, ["Straße 😀"], [word + "\n" for word in choices]


def trace_cases():
    # The only matching line follows 2*n edits. Two final edits bring
    # n=511 exactly to the search limit. Neither last line ends in LF.
    for n, runs in [(31, 1000), (63, 400), (127, 100), (255, 25), (511, 8)]:
        before, after = ["a\n"] * n, ["b\n"] * n
        yield "unified", f"late-{n}", runs, before + ["X\n", "!"], after + ["X\n", "?"]
        if n == 511:
            yield "unified", "none-511", runs, before + ["!"], after + ["?"]
            early = ["a\n", "X\n"] + before[1:] + ["!"]
            other = ["b\n", "X\n"] + after[1:] + ["?"]
            yield "unified", "early-511", runs, early, other


def expected(op, left, right):
    if op == "compare":
        tags = {"equal": "Equal", "delete": "Remove", "insert": "Insert", "replace": "Replace"}
        rows = difflib.SequenceMatcher(None, left, right, autojunk=False).get_opcodes()
        output = "".join(f"{tags[tag]} {a} {b} {c} {d}\n" for tag, a, b, c, d in rows)
        return len(rows), output.encode()
    if op == "unified":
        rows = difflib.unified_diff(left, right, "a", "b", n=3)
        patch = "".join(
            row if row.endswith("\n") else row + "\n\\ No newline at end of file\n"
            for row in rows
        ).encode()
        return len(patch), patch + b"\n"
    # Bit-parallel LCS over Python integers. Keep duplicates in input order.
    query = left[0]
    masks = {}
    for i, char in enumerate(query):
        masks[char] = masks.get(char, 0) | (1 << i)

    def score(word):
        bits = 0
        for char in word:
            hits = bits | masks.get(char, 0)
            bits = hits & ~(hits - ((bits << 1) | 1))
        return 2 * bits.bit_count() / (len(query) + len(word))

    ranked = [(score(row[:-1]), row) for row in right]
    ranked.sort(key=lambda hit: -hit[0])
    selected = [row for value, row in ranked if value >= 0.6][:10]
    return len(selected), "".join(selected).encode()


def check(result, expected_output, command):
    if result != expected_output:
        raise ValueError((command, result[:150], expected_output[:150]))


def replay(left, patch):
    # Split on LF alone so a CR always stays part of the original bytes.
    source = io.BytesIO("".join(left).encode()).readlines()
    result = []
    cursor = 0
    rows = io.BytesIO(patch)
    if patch and (rows.readline(), rows.readline()) != (b"--- a\n", b"+++ b\n"):
        raise ValueError("missing file headers")
    while header := rows.readline():
        match = re.fullmatch(rb"@@ -(\d+)(?:,(\d+))? \+(\d+)(?:,(\d+))? @@\n", header)
        if not match:
            raise ValueError(header)
        start, removed, offset, added = map(int, match.groups(b"1"))
        start -= int(removed > 0)
        offset -= int(added > 0)
        if not cursor <= start <= len(source) or len(result) + start - cursor != offset:
            raise ValueError("incorrect hunk position")
        result.extend(source[cursor:start])
        cursor = start
        while cursor < start + removed or len(result) < offset + added:
            row = rows.readline()
            tag, data = row[:1], row[1:]
            if tag not in (b" ", b"-", b"+") or not data.endswith(b"\n"):
                raise ValueError(row)
            if patch.startswith(b"\\", rows.tell()):
                if rows.readline() != b"\\ No newline at end of file\n":
                    raise ValueError("incorrect newline marker")
                data = data[:-1]
            if tag != b"+":
                if source[cursor] != data:
                    raise ValueError("incorrect source line")
                cursor += 1
            if tag != b"-":
                result.append(data)
        if cursor != start + removed or len(result) != offset + added:
            raise ValueError("incorrect hunk size")
    return b"".join(result + source[cursor:])


def peak_rss(cmd, cwd, output):
    # Collect just this child's high-water mark, without a timing wrapper.
    with tempfile.TemporaryFile() as stream, subprocess.Popen(cmd, cwd=cwd, stdout=stream) as child:
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise subprocess.CalledProcessError(child.returncode, cmd)
        stream.seek(0)
        check(stream.read(), output, cmd)
        return usage.ru_maxrss * (1 if sys.platform == "darwin" else 1024)


def child_cpu_ms():
    usage = resource.getrusage(resource.RUSAGE_CHILDREN)
    return 1000 * (usage.ru_utime + usage.ru_stime)


def measure(cwd, args, op, label, runs, left, right):
    for name, value in [("operation", op), ("left", "".join(left)), ("right", "".join(right))]:
        (cwd / name).write_bytes(value.encode())
    size, body = expected(op, left, right)
    runs = 1 if args.check else runs
    output = f"{size * runs}\n".encode() + body
    programs = [args.legacy, args.go]
    if args.baseline:
        programs.insert(0, args.baseline)
    times = {prog: [] for prog in programs}
    cpu = {prog: [] for prog in programs}
    for iteration in range(1 if args.check else 11):
        for prog in programs[::1 if iteration % 2 == 0 else -1]:
            cmd = [prog, str(runs)]
            previous_cpu = child_cpu_ms()
            start = time.perf_counter_ns()
            result = subprocess.check_output(cmd, cwd=cwd)
            elapsed = (time.perf_counter_ns() - start) / 1e6
            check(result, output, cmd)
            if not iteration and op == "unified":
                patch = result.split(b"\n", 1)[1][:-1]
                check(replay(left, patch), "".join(right).encode(), cmd)
            if iteration:
                times[prog].append(elapsed)
                cpu[prog].append(child_cpu_ms() - previous_cpu)
    print(op, label, runs, size)
    if args.check:
        return
    for prog, samples in times.items():
        rss = peak_rss([prog, str(runs)], cwd, output)
        print(prog.name, f"{statistics.median(samples):.2f}",
              f"[{min(samples):.2f}, {max(samples):.2f}]",
              "CPU", f"{statistics.median(cpu[prog]):.2f}", "RSS", rss)
    counters = [args.count, args.go]
    if args.base_count:
        counters.insert(0, args.base_count)
    for prog in counters:
        cmd = [prog, str(runs)] + (["count"] if prog == args.go else [])
        counted = subprocess.run(cmd, cwd=cwd, capture_output=True, check=True)
        check(counted.stdout, output, cmd)
        calls, volume = map(int, counted.stderr.split())
        print(prog.name, "alloc/op", f"{calls/runs:.2f}", "bytes/op", f"{volume/runs:.1f}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for binary in ["legacy", "go", "count"]:
        parser.add_argument(binary, type=lambda s: Path(s).resolve())
    parser.add_argument("--baseline", type=lambda s: Path(s).resolve())
    parser.add_argument("--base-count", type=lambda s: Path(s).resolve())
    parser.add_argument("--check", action="store_true", help="one correctness run, no measurements")
    parser.add_argument("--unified", action="store_true", help="run only the patch cases")
    parser.add_argument("--trace", action="store_true", help="measure first interior matches")
    options = parser.parse_args()
    with tempfile.TemporaryDirectory() as work:
        for case in trace_cases() if options.trace else cases():
            if not options.unified or case[0] == "unified":
                measure(Path(work), options, *case)
