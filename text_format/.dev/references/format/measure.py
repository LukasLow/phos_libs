"""python3 text_format/.dev/references/format/measure.py [BEFORE] AFTER.

Use embedded CLIs with the format API. --smoke checks the harness without
a benchmark. Run the full comparison only on an otherwise idle machine.
"""
import argparse
import os
from pathlib import Path
import platform
import statistics
import subprocess as sp
import tempfile

HERE = Path(__file__).resolve().parent
DEBUG = {"quote": 200000, "writer": 200000, "writer-only": 200000,
         "plain": 200000, "plain-long": 500, "utf8-long": 100,
         "writer-long": 100, "escaped": 200}
CASES = {"empty": 200000, "text": 200000, "large": 500, "integer": 200000,
         "float": 200000, "short": 200000, "scientific": 200000,
         "graphemes": 200000, **DEBUG}

TIMER = """def!rs probe(done Bool):
    rs(done) {
        use std::time::Instant;
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        if done {
            eprintln!("{}", START.get().unwrap().elapsed().as_nanos());
        } else {
            START.set(Instant::now()).unwrap();
        }
    }
"""
COUNTER = """def!rs probe(done Bool):
    extern "./allocations.rs"
    rs(done) { allocations::probe(done) }
"""


def build(root, cli, name):
    (root / "phos.toml").write_text('name = "fields"\n')
    packages = Path(__file__).resolve().parents[4]
    for package in ["cli_args", "prim_core", "text_format", "io_stream", "text_string"]:
        sp.run([cli, "mod", "get", packages / package], cwd=root, check=True, stdout=sp.DEVNULL)
    (root / "allocations.rs").write_bytes((HERE.parent / "text_diff/allocations.rs").read_bytes())
    source = (HERE / "fields.phos").read_text() + "\n" + (HERE / "render.phos").read_text()
    env = dict(os.environ, PHOS_HOME=str(root / (name + "-cache")))
    for suffix, code in [("", TIMER), ("-count", COUNTER)]:
        (root / "main.phos").write_text(source + "\n" + code)
        sp.run([cli, "build", "main.phos", "-p", "prod", "-o", name + suffix],
               check=True, cwd=root, env=env)


def compare(case, key, expected, actual):
    if actual != expected:
        offset = next((i for i, (a, b) in enumerate(zip(expected, actual)) if a != b),
                      min(len(expected), len(actual)))
        raise ValueError(f"{case} {key} byte {offset}: expected {expected[offset:offset+40]!r}, "
                         f"got {actual[offset:offset+40]!r}")


def verify(root, case, runs, names):
    # No field in this corpus contains a raw LF. Writers also emit the
    # bytes accepted by the sink and the returned byte count for each field.
    def output(key):
        return sp.run([root / key, case, str(runs), "verify"], check=True,
                      capture_output=True).stdout

    reference = output("go")
    rows = runs * (2 if case in ("writer", "writer-long") else 1)
    if reference.count(b"\n") != rows + 1 or not reference.endswith(b"\n"):
        raise ValueError(f"{case}: incomplete Go reference")
    for name in names:
        for key in (name, name + "-count"):
            compare(case, key, reference, output(key))
    print(case, runs, "fields verified", flush=True)
    return reference.rsplit(b"\n", 2)[-2] + b"\n"


def run(root, key, case, runs, action, expected, prefix=()):
    binary = key + "-count" if action == "count" and key != "go" else key
    result = sp.run([*prefix, root / binary, case, str(runs), action],
                    check=True, capture_output=True, env=dict(os.environ, LC_ALL="C"))
    compare(case, key, expected, result.stdout)
    return result.stderr


def peak_rss(root, key, case, runs, expected):
    # Separate process, including startup and fixture preparation.
    if not Path("/usr/bin/time").is_file():
        return "n/a"
    if platform.system() == "Darwin":
        report = run(root, key, case, runs, "rss", expected, ["/usr/bin/time", "-l"])
        for line in report.splitlines():
            if b"maximum resident set size" in line:
                return int(line.split()[0])
        raise ValueError(report)
    if platform.system() == "Linux":
        report = run(root, key, case, runs, "rss", expected, ["/usr/bin/time", "-f", "%M"])
        return int(report.splitlines()[-1]) * 1024
    return "n/a"


def measure(root, case, runs, names, expected):
    order = list(names)
    if case != "graphemes":
        order.append("go")
    times = {key: [] for key in order}
    for iteration in range(8):
        for key in order:
            ns = int(run(root, key, case, runs, "time", expected))
            if iteration:
                times[key].append(ns / 1e6)
        order.reverse()
    for key, series in times.items():
        calls, size = map(int, run(root, key, case, runs, "count", expected).split())
        rss = peak_rss(root, key, case, runs, expected)
        print(case, key, f"{statistics.median(series):.2f} [{min(series):.2f}, {max(series):.2f}]",
              f"{calls/runs:.3f} {size/runs:.2f}", rss, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("before", nargs="?", type=Path)
    parser.add_argument("after", type=Path)
    parser.add_argument("--debug", action="store_true", help="only quoting and writing cases")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--smoke", action="store_true", help="four fields per case, no benchmark")
    mode.add_argument("--verify-only", action="store_true", help="full comparison without timing")
    parser.add_argument("--lock", type=Path, help="exclusive nonblocking benchmark lock")
    args = parser.parse_args()
    if args.lock:
        import fcntl
        lock = args.lock.open("a")
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        os.environ.pop("PHOS_STDLIB", None)
        os.environ["PHOS_HOME"] = str(root / "cache")
        sp.run(["go", "build", "-o", root / "go", HERE / "fields.go"], check=True)
        names = []
        for name, cli in [("before", args.before), ("after", args.after)]:
            if cli:
                build(root, cli.resolve(), name)
                names.append(name)
        cases = DEBUG if args.debug else CASES
        if args.smoke:
            cases = dict.fromkeys(cases, 4)
        totals = {case: verify(root, case, runs, names) for case, runs in cases.items()}
        if args.smoke or args.verify_only:
            return
        print("case implementation median_ms [min, max] allocs/field bytes/field peak_RSS_bytes")
        for case, runs in cases.items():
            measure(root, case, runs, names, totals[case])


if __name__ == "__main__":
    main()
