"""Check CPython vectors, then measure the generated Legacy libraries and Go."""
import binascii
import os
import shutil
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
LEGACY = HERE.parents[1]
COUNT = 50_000
BASELINE = "929c94e7cdea38b27b2ebc6bda6c493b3ab368c4"


def fixture(size):
    raw = bytes((size * 17 + i * 73 + 19) % 256 for i in range(size))
    line = binascii.b2a_uu(raw)
    alternate = binascii.b2a_uu(raw, backtick=True)
    assert binascii.a2b_uu(line) == binascii.a2b_uu(alternate) == raw
    assert alternate.replace(b"`", b" ") == line
    return raw, line, alternate


def original_module(work):
    # Only replace the UU module. Keep compiler, runtime and core identical.
    root = work / "stdlib"
    current = LEGACY.parent / "stdlib"
    shutil.copytree(current / "core", root / "core")
    shutil.copyfile(current / "legacy_runtime.rs", root / "legacy_runtime.rs")
    target = root / "codec/uuencode"
    target.mkdir(parents=True)
    for name in ("__init__", "sextet", "encode_line", "decode_line"):
        source = subprocess.check_output(
            ["git", "show", f"{BASELINE}:stdlib/codec/uuencode/{name}.hl"], cwd=LEGACY,
        )
        (target / f"{name}.hl").write_bytes(source)
    return root


def build(work, profile, name, stdlib):
    cache = work / f"cache-{name}"
    env = os.environ | {"LEGACY_CACHE": str(cache), "LEGACY_STDLIB": str(stdlib)}
    cargo = sys.argv[1:] or ["cargo"]
    subprocess.run(
        [*cargo, "run", "--locked", "--", "build", work / "main.hl", "-p", profile],
        cwd=LEGACY, env=env, check=True, stdout=sys.stderr,
    )
    packages = cache / "std/pkgs"
    library, = (packages / "codec__uuencode").glob("lib*.rlib")
    command = [
        "rustc", "--edition=2024", "-O", HERE / "benchmark.rs",
        "--extern", f"legacy_std_codec__uuencode={library}",
        "-L", f"dependency={packages / 'core'}",
        "-L", f"dependency={cache / 'std/runtime'}",
    ]
    if name.endswith("-before"):
        command.extend(["--cfg", "original"])
    subprocess.run([*command, "-o", work / name], check=True)
    subprocess.run([*command, "--cfg", "allocations", "-o", work / f"{name}-alloc"], check=True)


def cases():
    for size in (0, 17, 45):
        data, line, _ = fixture(size)
        for mode in ("encode", "decode", "roundtrip"):
            yield str(size), mode, data, line, ""
        if size:
            for mode in ("pack", "unpack", "output", "handoff"):
                yield str(size), mode, data, line, ""
    yield "64", "alphabet", b"", bytes(range(32, 96)), ""
    yield "46", "encode", bytes(46), b"", "Line exceeds 45 bytes"
    data, _, alternate = fixture(17)
    assert b"`" in alternate
    yield "backtick-crlf", "decode", data, alternate[:-1] + b"\r\n", ""
    data, line, _ = fixture(45)
    yield "extra", "decode", data, line + b" ", "Invalid line ending"
    yield "prefix", "decode", data, b"N" + line[1:], "Invalid length prefix"
    yield "short", "decode", data, line[:-2], "Truncated line"
    for mode in ("decode", "unpack"):
        yield "digit", mode, data, line[:-2] + b"a\n", "Invalid digit"
    data, line, _ = fixture(17)
    # Flip just one unused bit of the final partial sextet.
    bad = line[:-3] + bytes([line[-3] | 1]) + line[-2:]
    for mode in ("decode", "unpack"):
        yield "padding", mode, data, bad, "Invalid padding"


def run(work):
    vectors = b"".join(fixture(n)[2] for n in range(46))
    assert vectors == (LEGACY / "tests/uuencode-vectors.txt").read_bytes()
    (work / "legacy.toml").write_text('name = "uuencode_probe"\n')
    (work / "main.hl").write_text(
        "import codec:uuencode\n\ndef main():\n    print(uuencode:encode_line([]))\n"
    )
    names = []
    original = original_module(work)
    for profile in ("dev", "prod"):
        for label, root in (("before", original), ("after", LEGACY.parent / "stdlib")):
            name = f"{profile}-{label}"
            build(work, profile, name, root)
            names.append(name)
    subprocess.run(["go", "build", "-o", work / "go", HERE / "benchmark.go"],
                   env=os.environ | {"GOTOOLCHAIN": "local"}, check=True)
    names.append("go")
    print("case,mode,implementation,median_ns,min_ns,max_ns,calls,bytes")
    for case, mode, data, line, error in cases():
        (work / "data").write_bytes(data)
        (work / "line").write_bytes(line)
        variants = names
        if mode in ("pack", "unpack", "output", "handoff"):
            variants = [n for n in variants if not n.endswith("-before")]
        if mode in ("alphabet", "output", "handoff"):
            variants = [n for n in variants if n != "go"]
        samples = {name: [] for name in variants}
        for rep in range(5):
            offset = rep % len(variants)
            for name in variants[offset:] + variants[:offset]:
                elapsed = subprocess.check_output(
                    [work / name, str(COUNT), mode, error], cwd=work,
                    env=os.environ | {"GOMAXPROCS": "1"},
                )
                samples[name].append(int(elapsed) / COUNT)
        for name, times in samples.items():
            probe = "go" if name == "go" else f"{name}-alloc"
            calls, size = subprocess.check_output(
                [work / probe, "100", mode, error, "allocations"], cwd=work,
                env=os.environ | {"GOMAXPROCS": "1"},
            ).split()
            counts = f"{int(calls) / 100:g},{int(size) / 100:g}"
            print(f"{case},{mode},{name},{statistics.median(times):.1f},"
                  f"{min(times):.1f},{max(times):.1f},{counts}", flush=True)


with tempfile.TemporaryDirectory() as directory:
    run(Path(directory))
