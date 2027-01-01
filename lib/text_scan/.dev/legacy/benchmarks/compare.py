"""Alternate two scan rlibs and a Go reference on identical, preloaded data."""
import argparse
import csv
import os
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ENV = dict(os.environ, GOTOOLCHAIN="local", GOPROXY="off", GOMAXPROCS="1")


def build(work, cli, name, stdlib, profile):
    cache = work / name
    subprocess.run([cli, "build", "main.hl", "-p", profile, "-o", work / "probe"],
                   cwd=work, check=True, env=dict(ENV, LEGACY_CACHE=str(cache),
                                                  LEGACY_STDLIB=str(stdlib)))
    lib, = (cache / "std/pkgs/scan").glob("lib*.rlib")
    for harness in ("borrowed", "tokens", "incremental", "peak"):
        flags = ["--cfg", "check_context"] if name.startswith("new-") else []
        src = harness
        if harness == "peak":
            flags = ["--cfg", "peak"]
            src = "incremental"
        subprocess.run(["rustc", "--edition=2024", *flags, "-C", "opt-level=3",
                        "--extern", f"legacy_std_scan={lib}",
                        "-L", f"dependency={cache / 'std/runtime'}",
                        "-o", cache / harness, HERE / f"{src}.rs"], check=True)


def measure(work, name, fixture, chunk, sample):
    def run(*cmd):
        return subprocess.check_output(cmd, env=ENV, text=True).splitlines()

    if name == "go":
        for row in run(work / "go-reference", fixture, str(chunk)):
            yield row.split(",")
    elif chunk:
        for row in run(work / name / "incremental", fixture, str(chunk), str(sample)):
            _, mode, size, *fields = row.split(",")
            assert int(size) == chunk
            yield [mode, *fields]
    else:
        for harness in ("borrowed", "tokens"):
            for row in run(work / name / harness, fixture, str(sample)):
                _, mode, *fields = row.split(",")
                if harness == "borrowed":
                    fields.pop()  # constructor time is a separate measurement
                if mode not in ("prefix", "mark_span"):
                    yield [mode, *fields]


def compare(work, args, writer):
    (work / "legacy.toml").write_text('name = "scan_compare"\n')
    (work / "main.hl").write_text('import scan\ndef main():\n    print(scan:utf8_cursor())\n')
    subprocess.run(["go", "build", "-trimpath", "-o", work / "go-reference",
                    HERE / "compare.go"], cwd=work, env=ENV, check=True)
    names = ["go"]
    for profile in ("dev", "prod"):
        for label, stdlib in (("base", args.baseline), ("new", args.stdlib)):
            name = f"{label}-{profile}"
            build(work, args.compiler.resolve(), name, stdlib.resolve(), profile)
            names.append(name)

    fixtures = [("empty", b""), ("short", "ä\r\n😀".encode()),
                ("tokens", b"x " * 32768), ("ascii", b"abc\r\n\tz\n" * 8192),
                ("unicode", "aé中😀e\u0301\r\n\t".encode() * 4096),
                ("flat", b"x" * 65536), ("long", b"x" * 262144)]
    if args.small_chunks:
        fixtures = [(label, raw) for label, raw in fixtures if label in ("ascii", "unicode", "flat")]
        fixtures.append(("dense", b"\n" * 65536))
    for label, raw in fixtures:
        fixture = work / label
        fixture.write_bytes(raw)
        sizes = [0, 1, 63, 4096] if label in ("ascii", "unicode") else [0, 63]
        if args.small_chunks:
            sizes = [0, 1, 3, 7, 63, 4096] if label in ("ascii", "unicode") else [0, 1, 63]
        for chunk in sizes:
            peaks = {}
            if chunk:
                for name in names[1:]:
                    rows = subprocess.check_output([work / name / "peak", fixture, str(chunk), "1"],
                                                   env=ENV, text=True).splitlines()
                    for value, row in zip(rows[::2], rows[1::2]):
                        marker, peak = value.split(",")
                        assert marker == "peak"
                        peaks[name, row.split(",")[1]] = int(peak)
            expected = {}
            for sample in range(1, args.samples + 1):
                for name in (names if sample % 2 else names[::-1]):
                    seen = set()
                    for row in measure(work, name, fixture, chunk, sample):
                        mode = row[0]
                        assert len(row) == 10 and mode not in seen
                        seen.add(mode)
                        assert expected.setdefault(mode, row[-5:]) == row[-5:], (label, name, row)
                        writer.writerow([label, len(raw), name, sample, chunk, *row, peaks.get((name, mode), "")])
                    assert seen == ({"scalar", "lines"} if chunk else
                                    {"next", "peek_next", "tokens", "lines", "reset_16_end_and_start"})
        print(label, len(raw), "verified", flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--compiler", type=Path, default=Path("target/debug/legacy"))
    parser.add_argument("--stdlib", type=Path, default=Path("../stdlib"))
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--small-chunks", action="store_true",
                        help="focus on 64 KiB inputs, short splits and LF density extremes")
    parser.add_argument("--samples", type=int, default=5)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("samples must be positive")
    with tempfile.TemporaryDirectory(prefix="scan-compare-") as directory, args.output.open("w") as out:
        writer = csv.writer(out, lineterminator="\n")
        writer.writerow("fixture bytes build sample chunk mode ns allocs reallocs alloc_bytes hash count offset line column peak_bytes".split())
        compare(Path(directory), args, writer)
