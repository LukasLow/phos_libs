"""Verify by default. Only --measure runs timing and allocation samples."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
BASE = "2f6f8c2920718a7e22fb23999592a51a7a1f1c94"


class Number(str):
    """Preserve even 8192 digits without a Python integer conversion."""


def render(value):
    if isinstance(value, Number):
        return str(value)
    if isinstance(value, dict):
        return "{" + ",".join(render(k) + ":" + render(value[k]) for k in sorted(value)) + "}"
    if isinstance(value, list):
        return "[" + ",".join(map(render, value)) + "]"
    return json.dumps(value, ensure_ascii=False, allow_nan=False)


def fixtures():
    for length in (1, 32, 8192):
        yield f"digits-{length}", "9" * length, True
    yield "empty-array", "[]", False
    yield "nested", ' { "z": [true, null, {"ä": "東京\\n😀"}], "a": -0.125e+009 } ', False
    for size in (1, 32, 512):
        item = '{"name":"é","id":9007199254740993,"flag":true}'
        yield f"records-{size}", "[" + ",".join([item] * size) + "]", False
    yield "escaped", json.dumps('ä"\\\n😀' * 1024, ensure_ascii=False), False
    yield "depth-64", "[" * 64 + "0" + "]" * 64, False


def cases():
    for name, source, number in fixtures():
        value = json.loads(source, parse_int=Number, parse_float=Number)
        sorted_text = render(value)
        # Reconstruct the lexical stream separately from key-sorted DOM output.
        tokens = re.findall(r'"(?:[^"\\]|\\.)*"|[\[\]{},:]|[^\s\[\]{},:"]+', source)
        compact = "".join(tokens)
        if json.loads(compact, parse_int=Number, parse_float=Number) != value:
            raise ValueError(name)
        if number:
            if not isinstance(value, Number) or value != source:
                raise ValueError(name)
            yield name, source, "number", 64, "true\n"
        for op in ("parse", "write", "roundtrip"):
            yield name, source, op, 64, sorted_text + "\n"
        yield name, source, "fragments", 64, compact + "\n"
        for width in (1, 64, 4096):
            yield name, source, "read", width, tokens
    for name, source in (("empty", ""), ("adjacent", '1 2 null false "é"')):
        yield name, source, "fragments", 64, source + "\n"


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def command(*args, **kwargs):
    return subprocess.check_output(args, text=True, **kwargs).strip()


def build(work, cli, label, profile):
    directory = work / (label + "-" + profile)
    directory.mkdir()
    cache = directory / "cache"
    (directory / "legacy.toml").write_text('name = "json_matrix"\n')
    (directory / "main.hl").write_text('import json\ndef main():\n    print(json:encode_string("probe"))\n')
    command(cli, "build", "main.hl", "-p", profile, "-o", "probe", cwd=directory,
            env=dict(os.environ, LEGACY_CACHE=str(cache)))
    std = cache / "std"
    lib, = (std / "pkgs/json").glob("liblegacy_std_json-*.rlib")
    flags = ["--edition", "2024", "-D", "warnings", "-C", "overflow-checks=yes",
             "-C", "opt-level=" + ("3" if profile == "prod" else "0"),
             "--extern", f"legacy_std_json={lib}"]
    for folder in [std / "runtime", *sorted((std / "pkgs").iterdir())]:
        if folder.is_dir():
            flags.extend(["-L", f"dependency={folder}"])
    binaries = {}
    for mode, extra in (("time", []), ("count", ["--cfg", "count_allocations"])):
        binary = directory / mode
        command("rustc", HERE / "benchmark_documents.rs", *flags, *extra, "-o", binary)
        binaries[mode] = binary
    return binaries


def invoke(binary, mode, op, path, rounds, width):
    return subprocess.run([binary, mode, op, path, str(rounds), str(width)],
                          capture_output=True, check=True, timeout=180)


def verify(binaries, case, path):
    name, source, op, width, expected = case
    path.write_bytes(source.encode())
    totals = {}
    for label, builds in binaries.items():
        witness = expected
        if op == "read":
            tokens = [t for t in expected if label != "go" or t not in (",", ":")]
            witness = "".join(t + "\n" for t in tokens)
            totals[label] = len(tokens)
        else:
            totals[label] = 1 if op in ("parse", "number") else len(expected.encode()) - 1
        for binary in set(builds.values()):
            run = invoke(binary, "verify", op, path, 1, width)
            if run.stderr or run.stdout != witness.encode():
                raise ValueError((label, name, op, width, run.stderr, run.stdout[:100], witness[:100]))
    return totals


def sample(binaries, case, path, totals):
    name, source, op, width, _ = case
    path.write_bytes(source.encode())
    rounds = min(100000, max(10, (4_000_000 if op == "number" else 300_000) // max(1, path.stat().st_size)))
    row = dict(case=name, operation=op, chunk=width, input_bytes=path.stat().st_size,
               input_sha256=sha(path), iterations=rounds, samples={})
    labels = list(binaries)
    for mode, repeats in (("time", 2 * len(labels)), ("count", 3)):
        for i in range(repeats):
            offset = i % len(labels)
            for label in labels[offset:] + labels[:offset]:
                run = invoke(binaries[label][mode], mode, op, path, rounds, width)
                fields = list(map(int, run.stdout.split()))
                if fields[0] != rounds * totals[label]:
                    raise ValueError((label, name, op, fields))
                metrics = row["samples"].setdefault(label, dict(ns=[], calls=[], bytes=[]))
                if mode == "time":
                    if len(fields) != 2 or fields[1] <= 0 or run.stderr:
                        raise ValueError(run)
                    metrics["ns"].append(fields[1])
                else:
                    calls, size = map(int, run.stderr.split())
                    if len(fields) != 1 or min(calls, size) < 0 or (op == "write" and min(calls, size) == 0):
                        raise ValueError(run)
                    metrics["calls"].append(calls)
                    metrics["bytes"].append(size)
    row["per_call_min_median_max"] = {
        label: {unit: [f(values) / rounds for f in (min, statistics.median, max)]
                for unit, values in metrics.items()} for label, metrics in row["samples"].items()}
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--legacy", required=True, type=Path)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--measure", metavar="OUTPUT_JSON", type=Path)
    args = parser.parse_args()
    os.environ.update(GOMAXPROCS="1", GOTOOLCHAIN="local", GOPROXY="off", GOSUMDB="off", GOEXPERIMENT="", GOFLAGS="")
    os.environ.pop("LEGACY_STDLIB", None)
    head = command("git", "rev-parse", "HEAD", cwd=ROOT)
    products = [("candidate", args.legacy.resolve(), head)]
    if args.baseline:
        products.append(("baseline", args.baseline.resolve(), BASE))
    if args.measure and args.measure.exists():
        parser.error("output already exists")
    if args.measure and (not args.baseline or command("git", "status", "--porcelain", cwd=ROOT)):
        parser.error("measurement requires a clean checkout and --baseline")
    with tempfile.TemporaryDirectory(prefix="json-matrix-") as directory:
        work = Path(directory)
        binaries = {}
        evidence = dict(products={}, rust=command("rustc", "--version"), go=command("go", "version"),
                        platform=platform.platform(), cpu=platform.processor(), samples=[])
        for label, cli, revision in products:
            version = command(cli, "--version")
            if args.measure and revision[:12] not in version:
                parser.error(f"{label} CLI revision mismatch: {version}")
            evidence["products"][label] = dict(commit=revision, cli=version, sha256=sha(cli))
            for profile in ("dev", "prod"):
                binaries[label + "-" + profile] = build(work, cli, label, profile)
        go = work / "go"
        command("go", "build", "-trimpath", "-o", go, HERE / "benchmark_documents.go")
        binaries["go"] = {"time": go, "count": go}
        evidence["binary_sha256"] = {k: {m: sha(p) for m, p in v.items()} for k, v in binaries.items()}
        path = work / "input"
        checked = [(case, verify(binaries, case, path)) for case in cases()]
        print(f"{len(checked)} cases matched Python for {', '.join(binaries)}", flush=True)
        if args.measure:
            for case, totals in checked:
                evidence["samples"].append(sample(binaries, case, path, totals))
            with args.measure.open("x") as output:
                json.dump(evidence, output, indent=2)
                output.write("\n")


if __name__ == "__main__":
    main()
