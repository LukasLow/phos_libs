"""Generate and run paired total-loop controls from the F2 probes."""

from collections import defaultdict
from pathlib import Path
from statistics import median, quantiles
import os
import shutil
import subprocess
import sys

from summarize import checksums


HERE = Path(__file__).resolve().parent
SIZES = [(0, 65536), (128, 512), (16384, 4)]
HL_BUFFERS = """
def!rs release(table handlemap:HandleMap[Int, U64]!mut, indices List[Int]!mut, current List[handlemap:Key[U64]]!mut) -> Bool:
    return rs(table, indices, current) -> Bool {
        match std::env::var("FRAME").as_deref() {
            Ok("drop") => {
                drop(std::mem::take(&mut table.slots));
                drop(std::mem::take(indices));
                drop(std::mem::take(current));
                false
            }
            Ok("phases") => true,
            _ => false
        }
    }

def!rs keep(table handlemap:HandleMap[Int, U64], indices List[Int]!mut, current List[handlemap:Key[U64]]!mut):
    rs(table, indices, current) { std::hint::black_box((&table.slots, indices, current)); }

"""


def replace_once(text, old, new):
    if text.count(old) != 1:
        raise ValueError(f"expected a unique marker: {old}")
    return text.replace(old, new)


def generate(directory, calls, phases):
    """Leave workload, table operations, size sequence and setup intact."""
    directory.mkdir()
    package = HERE.parents[2]
    (directory / "phos.toml").write_text(f'name = "frames"\n[deps]\ndata_handlemap = {{ path = "{package.as_posix()}" }}\n')
    for name in ("validation.phos",):
        shutil.copyfile(HERE / name, directory / name)
    hl = (HERE / "main.phos").read_text()
    go = (HERE / "baseline.go").read_text()
    hl = replace_once(hl, "def measure(", HL_BUFFERS + "def measure(")
    go = replace_once(go, '"reflect"', '"reflect"\n\t"os"\n\t"runtime"')

    # Either one loop 0..8 or two loops 0..1 and 1..8. The timed body
    # (including printing sample zero afterwards) is identical.
    a = hl.index("    for sample in 0..8:")
    b = hl.index("    if count == 0:", a)
    loop = hl[a:b]
    if calls == "split":
        loop = loop.replace("0..8", "0..1") + loop.replace("0..8", "1..8")
    elif calls == "indirect":
        # One call per block, hide just the target from the optimizer.
        loop = replace_once(loop, "workload(count, repeats)", "dispatch(count, repeats)")
        hl += """
def!rs dispatch(count Int, repeats Int) -> Int:
    return rs(count, repeats) -> Int { std::hint::black_box(workload as fn(i64, i64) -> i64)(count, repeats) }
"""
    end = hl[b:] if phases else hl[hl.index("\ndef main():"):]
    if phases:
        end = replace_once(end, "if count == 0:", "if not _phases or count == 0:")
    hl = (hl[:a] + "    _phases := release(table!mut, indices!mut, current!mut)\n"
          + loop + "    keep(table, indices!mut, current!mut)\n" + end)
    (directory / "main.phos").write_text(hl)

    a = go.index("\tfor sample := 0; sample < 8; sample++ {")
    b = go.index("\tif count == 0 {", a)
    loop = go[a:b]
    if calls == "split":
        loop = loop.replace("sample < 8", "sample < 1") + loop.replace("sample := 0", "sample := 1")
    elif calls == "indirect":
        loop = replace_once(loop, "workload(count, repeats)", "dispatch(count, repeats)")
        go += "\nvar dispatch = workload\n"
    end = go[b:] if phases else "}\n" + go[go.index("\nfunc main()"):]
    if phases:
        end = replace_once(end, "if count == 0 {", 'if mode != "phases" || count == 0 {')
        end = replace_once(end, "\t\tmeasureValidation(count, repeats)",
                           '\t\tif os.Getenv("FRAME") == "phases" { measureValidation(count, repeats) }')
    else:
        end = replace_once(end, "\t\tmeasureValidation(count, repeats)\n", "")
    go = go[:a] + """
    mode := os.Getenv("FRAME")
    if mode == "drop" {
        t.slots, indices, current = nil, nil, nil
    }
""" + loop + """
    runtime.KeepAlive(t.slots)
    runtime.KeepAlive(indices)
    runtime.KeepAlive(current)
""" + end
    (directory / "baseline.go").write_text(go)


# "solo" omits the phase loops. In the extended binary the runtime switch
# changes only buffer lifetime or whether later phases actually execute.
CASES = [(calls, mode) for calls in ("one", "split", "indirect")
         for mode in ("solo", "keep", "drop", "phases")
         if calls != "indirect" or mode in ("solo", "phases")]


def binary(root, calls, mode, language):
    return root / (calls + ("-solo" if mode == "solo" else "-extended")) / language


def build(root, legacy):
    for calls in ("one", "split", "indirect"):
        for phases in (False, True):
            directory = binary(root, calls, "phases" if phases else "solo", "go").parent
            generate(directory, calls, phases)
            for profile in ("dev", "prod"):
                subprocess.run([legacy, "build", directory / "main.phos", "-p", profile,
                                "-o", directory / profile], check=True)
            subprocess.run(["go", "build", "-o", directory / "go", directory / "baseline.go"],
                           check=True)


def read_run(path, language, phases, storage):
    header = "F2 go" if language == "go" else "F2 legacy"
    rows = iter(path.read_text().splitlines())
    if next(rows, None) != header:
        raise ValueError(f"{path}: wrong program")
    for n, repeats in SIZES:
        row = next(rows).split()
        key = header, n
        if (len(row) != 5 or row[:2] != ["storage", str(n)]
                or storage.setdefault(key, row[2:]) != row[2:]):
            raise ValueError(f"{path}: inconsistent setup {row}")
        expected = {(phase, sample): value for sample in range(8)
                    for phase, value in checksums(n, repeats, sample, header)
                    if phases or phase == "total"}
        times = []
        for _ in range(len(expected)):
            phase, count, sample, value, ns = next(rows).split()
            if (int(count) != n or expected.pop((phase, int(sample)), None) != int(value)
                    or int(ns) <= 0):
                raise ValueError(f"{path}: unexpected {phase} {count} {sample} {value} {ns}")
            if phase == "total" and int(sample) != 0:
                times.append(int(ns))
        yield n, median(times)
    if next(rows, None) is not None:
        raise ValueError(f"{path}: extra output")


def run(root):
    storage = {}
    results = defaultdict(list)

    def trial(calls, mode, language, number):
        path = root / f"{number}-{calls}-{mode}-{language}.log"
        output = subprocess.check_output([binary(root, calls, mode, language)],
                                         env=dict(os.environ, FRAME=mode, GOMAXPROCS="1"))
        path.write_bytes(output)
        for n, ns in read_run(path, language, mode == "phases", storage):
            if language != "dev":
                results[n, calls, mode, language].append(ns)

    for calls, mode in CASES:
        trial(calls, mode, "dev", 0)
    # Balanced Latin square: each case occupies every position once and
    # follows every other case once. Reverse the pair order by position.
    size = len(CASES)
    for number in range(size):
        for pos in range(size):
            offset = (pos + 1) // 2 if pos % 2 else -(pos // 2)
            calls, mode = CASES[(number + offset) % size]
            for language in (("go", "prod") if pos % 2 else ("prod", "go")):
                trial(calls, mode, language, number)
    report(results, storage)


def report(results, storage):
    print("All checksums OK. Storage (growth, slot bytes, key bytes):", storage)
    print("size calls mode language processes min/q1/median/q3/max of process medians (ns)")
    for (n, calls, mode, language), times in sorted(results.items()):
        q1, mid, q3 = quantiles(times, n=4, method="inclusive")
        print(n, calls, mode, language, len(times), min(times), q1, mid, q3, max(times))
    print("size mode language min/median/max split minus one by round (ns)")
    for (n, calls, mode, language), times in sorted(results.items()):
        if calls == "split":
            one = results[n, "one", mode, language]
            delta = [a - b for a, b in zip(times, one, strict=True)]
            print(n, mode, language, min(delta), median(delta), max(delta))


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: python3 -B frames.py PHOS NEW_DIRECTORY")
    root = Path(sys.argv[2]).resolve()
    root.mkdir()
    build(root, sys.argv[1])
    run(root)
