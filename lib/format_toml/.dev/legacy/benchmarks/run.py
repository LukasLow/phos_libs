"""Check both parsers. Only --measure DIR starts the repeated comparison."""
import argparse
import csv
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import tempfile

from cases import checks, fixtures

HERE = Path(__file__).resolve().parent
STDLIB = HERE.parents[2] / "stdlib"


def build(work, cli):
    (work / "legacy.toml").write_text('name = "toml_bench"\n')
    (work / "main.hl").write_text(
        'import toml\ndef main():\n    print(toml:parse_strings("", 0, 0))\n')
    go = work / "go"
    subprocess.run(["go", "build", "-trimpath", "-o", go, HERE / "parser.go",
                    HERE / "main.go"], check=True)
    programs = {"go": (go, go)}
    for profile in ("dev", "prod"):
        cache = work / profile
        subprocess.run([cli, "build", "main.hl", "-p", profile, "-o", work / "probe"],
                       cwd=work, check=True, env=os.environ | {
                           "LEGACY_CACHE": str(cache), "LEGACY_STDLIB": str(STDLIB)})
        pkgs = cache / "std/pkgs"
        library, = (pkgs / "toml").glob("lib*.rlib")
        flags = ["rustc", "--edition=2024", "-Copt-level=3", "-Coverflow-checks=yes",
                 "--extern", f"legacy_std_toml={library}", HERE / "main.rs"]
        for path in [cache / "std/runtime", *pkgs.iterdir()]:
            flags.extend(["-L", f"dependency={path}"])
        timed = work / f"run-{profile}"
        counted = work / f"alloc-{profile}"
        subprocess.run(flags + ["-o", timed], check=True)
        subprocess.run(flags + ["--cfg", "count_alloc", "-o", counted], check=True)
        programs[profile] = (timed, counted)
    return programs


def validate(programs, data, case):
    data.write_bytes(case.source)
    for binary in dict.fromkeys(p for pair in programs.values() for p in pair):
        actual = subprocess.check_output(
            [binary, data, str(case.limit), str(case.entries), "0"])
        if actual != case.expected:
            raise ValueError(f"{binary.name} {case.name} {actual[:120]!r} "
                             f"expected {case.expected[:120]!r}")


def invoke(binary, data, case, reps):
    # wait4 reports the individual child, unlike cumulative RUSAGE_CHILDREN.
    cmd = [str(binary), str(data), str(case.limit), str(case.entries), str(reps)]
    with tempfile.TemporaryFile() as output:
        pid = os.posix_spawn(cmd[0], cmd, os.environ,
                             file_actions=[(os.POSIX_SPAWN_DUP2, output.fileno(), 1)])
        _, status, usage = os.wait4(pid, 0)
        if status:
            raise RuntimeError(f"{cmd} failed with status {status}")
        output.seek(0)
        ns, calls, size = map(int, output.read().split())
    rss = usage.ru_maxrss * (1 if platform.system() == "Darwin" else 1024)
    return dict(ns=ns, allocs=calls, alloc_bytes=size, peak_rss_bytes=rss,
                user_s=usage.ru_utime, system_s=usage.ru_stime)


def measure(programs, data, case, samples):
    # Calibrate each implementation separately. Never make latency a pass gate.
    reps = {}
    for name, (binary, _) in programs.items():
        n = 1
        while True:
            ns = invoke(binary, data, case, n)["ns"]
            if ns >= 10_000_000:
                break
            n *= 4
        reps[name] = max(1, round(100_000_000 * n / ns))

    rows = []
    order = list(programs)
    for i in range(samples):
        for name in order:
            timed, counted = programs[name]
            n = reps[name]
            stats = invoke(timed, data, case, n)
            if counted != timed:
                allocation = invoke(counted, data, case, n)
                for key in ("allocs", "alloc_bytes"):
                    stats[key] = allocation[key]
            rows.append(dict(case=case.name, source_bytes=len(case.source), profile=name,
                             sample=i+1, reps=n, **stats))
        order = order[1:] + order[:1]
    for name in programs:
        group = [r for r in rows if r["profile"] == name]
        times = [r["ns"]/r["reps"] for r in group]
        print(case.name, name, "ns/op median min max", statistics.median(times),
              min(times), max(times), "median allocations/op and bytes/op",
              *(statistics.median(r[k]/r["reps"] for r in group)
                for k in ("allocs", "alloc_bytes")),
              "peak RSS bytes", max(r["peak_rss_bytes"] for r in group), flush=True)
    return rows


def metadata(cli):
    def read(*cmd):
        return subprocess.check_output(cmd, cwd=HERE, text=True).strip()

    cpu = (read("sysctl", "-n", "machdep.cpu.brand_string") if platform.system() == "Darwin"
           else read("lscpu"))
    return dict(head=read("git", "rev-parse", "HEAD"), status=read("git", "status", "--short"),
                cpu=cpu, os=platform.platform(), arch=platform.machine(),
                python=platform.python_version(), legacy=read(cli, "--version"),
                rust=read("rustc", "-Vv"), go=read("go", "version"),
                go_env={key: os.environ[key] for key in ("GOMAXPROCS", "GOGC", "GOFLAGS")},
                profiles="Legacy dev O0, prod O3, overflow checks on, Rust drivers O3, Go default")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check-large", action="store_true", help="also check large fixtures once")
    mode.add_argument("--measure", type=Path, help="new directory for raw samples and metadata")
    parser.add_argument("--samples", type=int, default=9)
    args = parser.parse_args()
    if args.samples < 3:
        parser.error("at least three samples required")
    os.environ.update(GOMAXPROCS="1", GOGC="100", GOTOOLCHAIN="local", GOFLAGS="")
    cli = args.compiler.resolve(strict=True)
    if args.measure:
        info = metadata(cli)
        args.measure.mkdir(parents=True)
        (args.measure / "environment.json").write_text(json.dumps(info, indent=2) + "\n")
    with tempfile.TemporaryDirectory(prefix="toml-bench-") as tmp:
        work = Path(tmp)
        programs = build(work, cli)
        data = work / "input"
        for case in checks():
            validate(programs, data, case)
        rows = []
        for case in fixtures(args.check_large or args.measure):
            validate(programs, data, case)
            if args.measure:
                rows.extend(measure(programs, data, case, args.samples))
        print("Exact result checks passed for dev, prod and Go.")
        if args.measure:
            with (args.measure / "samples.csv").open("w", newline="") as output:
                writer = csv.DictWriter(output, fieldnames=rows[0])
                writer.writeheader()
                writer.writerows(rows)


if __name__ == "__main__":
    main()
