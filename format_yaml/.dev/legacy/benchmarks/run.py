"""Offline reference experiment. No benchmark dependencies enter Legacy or its tests."""
import csv
import json
import os
from pathlib import Path
import shutil
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
ENV = os.environ | {"GOMAXPROCS": "1", "GOTOOLCHAIN": "local", "GOPROXY": "off",
                    "GOWORK": "off", "LEGACY_STDLIB": str(HERE.parents[2] / "stdlib")}


def build(work, compiler):
    # Use only an already cached, standalone Go reference. Never fetch modules.
    shutil.copy(HERE / "bench.go", work / "bench.go")
    (work / "go.mod").write_text("module reference\n\ngo 1.22\n\nrequire go.yaml.in/yaml/v3 v3.0.5\n")
    subprocess.run(["go", "build", "-mod=mod", "-o", "reference", "bench.go"],
                   cwd=work, env=ENV, check=True)
    (work / "legacy.toml").write_text('name = "yamlbench"\n')
    (work / "probe.hl").write_text('import format:yaml\n\ndef main():\n    print(yaml:parse("[]", yaml:Schema.Json))\n')
    for profile in ["dev", "prod"]:
        cache = work / profile / "cache"
        subprocess.run([compiler, "build", "probe.hl", "-p", profile], check=True,
                       cwd=work, env=ENV | {"LEGACY_CACHE": str(cache)})
        packages = cache / "std/pkgs"
        library, = (packages / "format__yaml").glob("lib*.rlib")
        paths = [cache / "std/runtime", *packages.iterdir()]
        for memory in [False, True]:
            target = work / (profile + ("-mem" if memory else "-time"))
            subprocess.run(["rustc", "--edition=2024", "-Copt-level=3", "-Coverflow-checks=yes",
                            "--extern", f"legacy_std_format__yaml={library}",
                            *[f"-Ldependency={path}" for path in paths if path.is_dir()],
                            *(["--cfg", "memory"] if memory else []),
                            HERE / "bench.rs", "-o", target], check=True, env=ENV)


def run(*args):
    lines = subprocess.check_output(args, text=True, env=ENV).splitlines()
    result = {}
    for line in lines:
        op, *fields = line.split(",")
        result[op] = list(map(int, fields))
    assert set(result) == {"parse", "encode"}
    return result


def compare(work, count, rounds, writer):
    rows = [dict(active=True, image="svc:1", ports=[80, 443], zone=f"z{i}") for i in range(count)]
    canonical = work / "compact"
    canonical.write_text(json.dumps(rows, separators=(",", ":")))
    block = work / "block"
    run(work / "reference", canonical, canonical, "1", "yaml", block)
    for source in [canonical, block]:
        engines = ["yaml", "dev", "prod"]
        if source == canonical:
            engines.append("json")
        samples = {}
        for sample in range(7):
            for engine in engines:
                if engine in ("dev", "prod"):
                    args = [source, canonical, str(count)]
                    timed = run(work / (engine + "-time"), *args, str(rounds))
                    memory = run(work / (engine + "-mem"), *args, "1")
                else:
                    timed = memory = run(work / "reference", source, canonical, str(rounds),
                                         engine, work / "out")
                    expected = canonical if engine == "json" else block
                    assert expected.read_bytes() == (work / "out").read_bytes()
                for op in timed:
                    if source == block and op == "encode":
                        continue
                    label = (source.name, count, source.stat().st_size, engine, op)
                    values = [timed[op][0], *memory[op][1:]]
                    samples.setdefault(label, []).append(values)
                    writer.writerow([*label, sample + 1, *values])
            engines = engines[1:] + engines[:1]
        for label, results in samples.items():
            times, calls, size = zip(*results)
            print(*label, statistics.median(times), min(times), max(times),
                  statistics.median(calls), statistics.median(size), flush=True)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp, open(sys.argv[2], "w") as stream:
        work = Path(temp)
        build(work, Path(sys.argv[1]).resolve())
        writer = csv.writer(stream, lineterminator="\n")
        writer.writerow("input,rows,bytes,engine,operation,sample,ns,allocations,allocated_bytes".split(","))
        for count, rounds in [(0, 1000), (3, 250), (1024, 3)]:
            compare(work, count, rounds, writer)
