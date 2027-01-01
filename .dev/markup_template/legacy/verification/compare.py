"""Run from legacy/. Requires the checkout compiler, Go and rustc. No network."""
import argparse
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

HERE = Path(__file__).resolve().parent
BASE = "e1fe9f19099c0c1079df7db9529659001bc4c4e4"
KEYS_BASE = "f34a1e6fa3204ad4e841333d72e0aad686db00f1"
SHAPES_BASE = "2382d6677d3b92b0a449afd6dc2e3e53d03821ed"


def command(args, **kwargs):
    return subprocess.check_output(args, text=True, **kwargs)


def benchmark(args, **kwargs):
    lock = os.environ.get("LEGACY_BENCH_LOCK")
    if not lock:
        return command(args, **kwargs)
    import fcntl
    import time
    with open(lock, "a") as handle:
        deadline = time.monotonic() + 12
        while True:
            try:
                fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
                break
            except BlockingIOError:
                if time.monotonic() >= deadline:
                    raise TimeoutError("benchmark lock busy") from None
                time.sleep(0.1)
        return command(args, **kwargs)


def shapes(path):
    # Both languages read the same source and independent first-use oracle.
    fixtures = {"empty": [], "one": ["x"], "repeat": ["a"] * 8}
    for size in (8, 9, 256, 4096):
        short = [f"k{i:04d}" for i in reversed(range(size))]
        for kind, prefix in [("short", ""), ("long", "p" * 63)]:
            names = [prefix + name for name in short]
            fixtures[f"{kind}-{size}"] = [names[i % size] for i in range(4096)]
            if size <= 9:
                fixtures[f"tiny-{kind}-{size}"] = names
        if size == 256:
            fixtures["runs-256"] = [name for name in short for _ in range(16)]
            fixtures["skew-256"] = short + [short[-1]] * (4096 - size)
        if size == 9:
            fixtures["late-9"] = [short[0]] * (4096 - size) + short
    rows = set()
    with path.open("w") as out:
        for label, names in fixtures.items():
            source = "".join("{" + name + "}" for name in names)
            expected = " ".join(dict.fromkeys(names))
            print("shape-" + label, source, expected, sep="\t", file=out)
            rows.add((str(len(names)), "shape-" + label))
    return rows


def cases(go):
    source = ["""import template
import io

type Sink all:
    data List[U8]

def Sink.write(self!mut, buf Slice[U8]) -> Result[Int, io:IoErr]:
    count := len(buf)
    if count > 3:
        count = 3
    for pos in 0..count:
        if pos in 0..len(buf):
            self.data.append(buf[pos])
    return count

def write_case(source Str!take, cap Int):
    values Map[Str, Str] := {"v": "<ä&>\\"'"}
    plan := template:compile_template(source!take, 64, 64) || template:CompiledTemplate("", [])
    sink := Sink([])
    print(template:write_compiled(plan, values, cap, sink!mut))
    print(sink.data)

def check(source Str, name Str!take, cap Int):
    values Map[Str, Str] := {"v": "<ä&>\\"'", "u.name": name!take, "blank": "", "raw": "{v}"}
    lists Map[Str, List[Str]] := {"items": ["A", "<", "🙂"]}
    match template:compile_blocks(source, 256, 64, 3):
        Ok(plan):
            match template:render_blocks(plan, values, lists, cap, 24):
                Ok(text):
                    print(text)
                Err(error):
                    print(error)
        Err(error):
            print(error)

def main():"""]
    expected = []
    for line in command([go, "vectors"]).splitlines():
        pattern, name, result = json.loads(line)
        length = len(result.encode())
        source.append(f'    check("{pattern}", "{name}", {length})')
        expected.append(result)
        if name == "" and not any(mark in pattern for mark in ("?", "#", ".", ":")):
            source.append(f'    write_case("{pattern}", {length})')
            expected.extend([f"Ok({length})", str(list(result.encode()))])
    assert len(expected) == 232
    return "\n".join(source) + "\n", expected


def run(cli, root, profile, baseline, source, expected, extra):
    keys = bool(extra)
    label = ("base-" if baseline else "") + profile
    work = root / label
    work.mkdir()
    cache = work / "cache"
    stdlib = root / "stdlib" if baseline else HERE.parents[1] / "stdlib"
    env = dict(os.environ, LEGACY_CACHE=str(cache), LEGACY_STDLIB=str(stdlib))
    (work / "legacy.toml").write_text('name = "tpl"\n')
    if baseline or keys:
        source = 'import template\n\ndef main():\n    print(template:compile_template("", 0, 0))\n'
    (work / "main.hl").write_text(source)
    result = command([cli, "run", "main.hl", "-p", profile], cwd=work, env=env)
    if not baseline and not keys:
        assert result.splitlines() == expected, label
        print(label, "200 Go block outputs and 16 short-writer byte sequences match")
    pkgs = cache / "std" / "pkgs"
    lib, = (pkgs / "template").glob("*.rlib")
    generated = lib.with_name(lib.name[3:]).with_suffix(".rs").read_text()
    assert ("pub fn write_compiled" in generated) == (keys or not baseline)
    if keys:
        assert "pub fn required_keys" in generated
    args = ["rustc", "--edition=2024", HERE / "measure.rs", "--extern", f"lib={lib}",
            "-L", f"dependency={pkgs.parent / 'runtime'}", "-L", f"dependency={pkgs / 'io'}",
            "-C", "opt-level=3" if profile == "prod" else "opt-level=0"]
    if baseline and not keys:
        args += ["--cfg", "baseline"]
    rows = {}
    for mode in ["time", "count"]:
        exe = work / mode
        subprocess.run(args + (["--cfg", "count"] if mode == "count" else []) + ["-o", exe], check=True)
        for line in benchmark([exe, *extra]).splitlines():
            n, op, *data = line.split()
            rows.setdefault((n, op), []).extend(data)
    for (n, op), data in rows.items():
        assert len(data) == 5, (label, n, op, data)
        print(label, n, op, *data, flush=True)
    return set(rows)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, required=True)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--keys", action="store_true", help="compare distinct names against f34a1e6 and Go")
    mode.add_argument("--shapes", action="store_true", help="compare key distributions against 2382d66 and Go")
    args = parser.parse_args()
    cli = args.compiler.resolve()
    keys = args.keys or args.shapes
    base = SHAPES_BASE if args.shapes else KEYS_BASE if args.keys else BASE
    with tempfile.TemporaryDirectory(prefix="tpl-check-") as directory:
        root = Path(directory)
        checkout = HERE.parents[1]
        shutil.copytree(checkout / "stdlib", root / "stdlib", ignore=shutil.ignore_patterns("template"))
        archive = subprocess.check_output(
            ["git", "archive", base, "stdlib/template"], cwd=checkout,
            env=dict(os.environ, GIT_NO_LAZY_FETCH="1", GIT_TERMINAL_PROMPT="0"),
        )
        with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
            tar.extractall(root, filter="data")
        go = root / "reference"
        subprocess.run(["go", "build", "-o", go, HERE / "reference.go"], check=True)
        source, expected = ("", []) if keys else cases(go)
        print("profile n operation median_ns min_ns max_ns allocations bytes")
        required = {("4096", f"keys-{n}") for n in (1, 8, 9, 256, 4096)}
        extra = ["keys"] if args.keys else []
        probes = set()
        if args.shapes:
            required = shapes(root / "shapes.tsv")
            extra = ["shapes", root / "shapes.tsv"]
            probes = {("4096", f"probe-{op}-{width}-256")
                      for op in ("validate", "index") for width in ("short", "long")}
        for profile in ["dev", "prod"]:
            for baseline in [True, False]:
                rows = run(cli, root, profile, baseline, source, expected, extra)
                if keys:
                    assert rows == required | probes
        rows = set()
        for line in benchmark([go, *extra], env=dict(os.environ, GOMAXPROCS="1")).splitlines():
            n, op, *data = line.split()
            assert len(data) == 5, line
            rows.add((n, op))
            print("go", line)
        if keys:
            assert rows == required


if __name__ == "__main__":
    main()
