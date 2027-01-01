"""From legacy/: python3 benchmarks/path/compare.py /path/to/legacy output.csv"""
import argparse
import csv
import os
from pathlib import Path
from statistics import median
import subprocess as sp
import tempfile

HERE = Path(__file__).resolve().parent
STDLIB = HERE.parents[2] / "stdlib"
BASE = "45ae678a0f459ed06e93b30ed3130fa526b22c15"
PREFIX_BASE = "4b91c2693b6fd380bf68ce9aba41b2c066681e66"
ENV = dict(os.environ, GOTOOLCHAIN="local", GOMAXPROCS="1", GOPROXY="off",
           GIT_NO_LAZY_FETCH="1", GIT_TERMINAL_PROMPT="0")


def fixtures():
    yield "empty", "normalize", "", "", "", 30000
    for size, n in [(4, 8000), (4096, 12)]:
        chain = "/".join(["文dir"] * size)
        target = chain + "/leaf"
        yield size, "normalize", chain + "/./gone/..", "", chain, n
        yield size, "relative", target, chain + "/other", "../leaf", n
        yield size, "join", chain, "leaf", target, n
        yield size, "prefix", target, chain, "true", n
        yield size, "strip", target, chain, "leaf", n
        yield size, "windows", chain.replace("/", "\\"), "", chain, n
        yield size, "invalid", chain + "\0", "", len(chain.encode()), n
    chain = "/".join(["dir"] * 4096)
    yield "mixed", "prefix", chain + "/leaf", chain.replace("/", "//"), "true", 12
    yield "mixed", "strip", chain + "/leaf", chain.replace("/", "//"), "leaf", 12
    yield "mismatch", "prefix", chain + "/leaf", chain + "/le", "false", 12
    yield "dots", "relative", chain + "/./leaf.txt", chain + "/other", "../leaf.txt", 12
    yield "cancel", "normalize", "piece/../" * 4096, "", "", 12


def prefix_fixtures():
    for size, n in [(4, 8000), (4096, 16)]:
        chain = "/".join(["文dir"] * size)
        yield size, "prefix", chain + "/leaf", chain, "true", n
        yield size, "strip", chain + "/leaf", chain, "leaf", n
        yield size, "invalid", chain + "\0", "", len(chain.encode()), n
    yield "equal", "prefix", chain, chain, "true", n
    yield "equal", "strip", chain, chain, "", n
    yield "partial", "prefix", chain + "é", chain, "false", n
    yield "different", "prefix", chain + "/a", chain + "/b", "false", n
    yield "mixed", "prefix", chain + "/leaf", chain.replace("/", "//"), "true", n
    yield "mixed", "strip", chain + "/leaf", chain.replace("/", "//"), "leaf", n
    # A POSIX host's filepath cannot act as the Windows timing reference.
    for name, root, other in [("drive", "C:/", "c:/"), ("unc", "//主机/共享/", "//主机/共享/")]:
        yield name, "win-prefix", root + chain + "/leaf", other + chain, "true", n
        yield name, "win-strip", root + chain + "/leaf", other + chain, "leaf", n


def build(work, compiler, name, stdlib, profile):
    cache = work / name
    sp.run([compiler, "build", "main.hl", "-p", profile], check=True, cwd=work,
           env=dict(ENV, LEGACY_CACHE=str(cache), LEGACY_STDLIB=str(stdlib)))
    packages = cache / "std/pkgs"
    lib, = (packages / "path").glob("lib*.rlib")
    search = [cache / "std/runtime", *packages.iterdir()]
    for mode in ["time", "count"]:
        sp.run(["rustc", "--edition=2024", "-O", HERE / "operations.rs",
                "--extern", f"legacy_std_path={lib}",
                *[f"-Ldependency={d}" for d in search if d.is_dir()],
                "--cfg", mode, "-o", work / f"{name}-{mode}"], check=True, env=ENV)


def run(work, compiler, output, prefix=False):
    base = PREFIX_BASE if prefix else BASE
    (work / "legacy.toml").write_text('name = "path_bench"\n')
    (work / "main.hl").write_text('import path\ndef main():\n    print(path:lexical_parse("a", path:PathFlavor.Posix))\n')
    # Only the path package varies. Reuse identical core, str and runtime sources.
    old = work / "original"
    (old / "path").mkdir(parents=True)
    for entry in STDLIB.iterdir():
        if entry.name != "path":
            (old / entry.name).symlink_to(entry)
    for file in sp.check_output(["git", "ls-tree", "-r", "--name-only", base, "stdlib/path"],
                                cwd=STDLIB.parent, text=True, env=ENV).splitlines():
        (old / "path" / Path(file).name).write_bytes(sp.check_output(
            ["git", "show", f"{base}:{file}"], cwd=STDLIB.parent, env=ENV))
    names = ["go"]
    sp.run(["go", "build", "-trimpath", "-o", work / "go", HERE / "operations.go"], check=True, env=ENV)
    for profile in ["dev", "prod"]:
        for label, src in [("before", old), ("after", STDLIB)]:
            name = f"{label}-{profile}"
            build(work, compiler, name, src, profile)
            names.append(name)
    cases = list(prefix_fixtures() if prefix else fixtures())
    measure(work, output, cases, names)


def measure(work, output, cases, names):
    def read(binary):
        selected = {i: row for i, row in enumerate(cases)
                    if binary != "go" or not row[1].startswith("win-")}
        data = "".join("\t".join(map(str, row[1:])) + "\n" for row in selected.values())
        rows = sp.check_output([work / binary], input=data, text=True, env=ENV).splitlines()
        return {i: list(map(int, row.split(","))) for i, row in zip(selected, rows, strict=True)}

    samples = {name: [] for name in names}
    for _ in range(7):
        for name in names:
            if name == "go":
                batch = read(name)
            else:
                timings, counts = read(name + "-time"), read(name + "-count")
                batch = {i: timings[i] + counts[i] for i in timings}
            samples[name].append(batch)
        names.append(names.pop(0))
    with output.open("w") as f:
        writer = csv.writer(f, lineterminator="\n")
        writer.writerow("size,op,source,n,min_ns,median_ns,max_ns,allocs,bytes".split(","))
        for index, (size, op, *_, n) in enumerate(cases):
            for name, batches in samples.items():
                if index not in batches[0]:
                    continue
                ns, allocs, allocated = zip(*(batch[index] for batch in batches))
                writer.writerow([size, op, name, n, min(ns), median(ns), max(ns),
                                 median(allocs), median(allocated)])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compiler", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--prefix", action="store_true", help="compare exact prefixes to 4b91c26")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as tmp:
        run(Path(tmp), args.compiler.resolve(), args.output, args.prefix)
