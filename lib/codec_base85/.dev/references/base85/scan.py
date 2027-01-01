"""Measure ASCII85 decoding and validation. Use --pair OLD_PHOS_LIBS PHOS to compare checkouts."""
import base64
import json
import os
import shutil
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile


def fixtures():
    for size in (4, 64, 65536):
        data = bytes((73 * i + 19) % 256 for i in range(size))
        encoded = base64.a85encode(data)
        yield f"{size}-plain", data, encoded
        for stride in (1, 2, 16):
            if size < 4 * stride:
                continue
            # A space after digit two of every Nth complete group.
            groups = (encoded[i:i+5] for i in range(0, len(encoded), 5))
            spaced = b"".join(group[:2] + b" " + group[2:] if pos % stride == 0 else group
                              for pos, group in enumerate(groups, 1))
            yield f"{size}-space{stride}", data, spaced
        if size == 4:
            continue
        for name, pos in (("early-z", 0), ("late-z", len(data) - 4)):
            changed = data[:pos] + bytes(4) + data[pos + 4:]
            yield f"{size}-{name}", changed, base64.a85encode(changed)
        yield f"{size}-lf", data, encoded[:5] + b"\n" + encoded[5:]
        if size > 64:
            wrapped = b"\n".join(encoded[i:i+76] for i in range(0, len(encoded), 76))
            yield f"{size}-wrap76", data, wrapped
            yield f"{size}-zeros", bytes(len(data)), b"z" * (len(data) // 4)


def sample_ns(times, size):
    repeats = 10000 if size <= 64 else 32
    return [int(ns) / repeats for ns in times]


def run(exe, *args):
    return subprocess.check_output([exe, *args], cwd=exe.parent).splitlines()


def report(name, profile, operation, times, usage, size):
    if len(times) != 8:
        raise ValueError(f"{name} {profile} {operation}: incomplete or incorrect output")
    samples = sample_ns(times[1:], size)
    print(name, profile, operation, f"{statistics.median(samples):.1f}",
          f"[{min(samples):.1f}, {max(samples):.1f}] ns", usage.decode(), flush=True)


def paired(tmp, root, baseline, command):
    """Interleave production binaries to control for drift between runs."""
    for label, library in (("before", baseline), ("after", root.parents[4])):
        project = tmp / (label + "-project")
        project.mkdir()
        for filename in ("main.phos", "scan.phos"):
            shutil.copyfile(root / filename, project / filename)
        (project / "phos.toml").write_text(
            'name = "bench85"\n[deps]\nphos_libs = { path = '
            + json.dumps(library.as_posix(), ensure_ascii=False) + ' }\n'
        )
        env = dict(os.environ, PHOS_HOME=str(tmp / (label + "-cache")))
        subprocess.run([*command, "build", project / "scan.phos", "-p", "prod",
                        "-o", tmp / label], check=True, env=env)
    for name, data, encoded in fixtures():
        (tmp / "input.bin").write_bytes(data)
        (tmp / "encoded.bin").write_bytes(encoded)
        medians = {"before": [[], []], "after": [[], []]}
        for pair in range(4):
            for label in (("before", "after") if pair % 2 == 0 else ("after", "before")):
                times = run(tmp / label)
                if len(times) != 16:
                    raise ValueError(f"{name} {label}: incomplete or incorrect output")
                for values, start in zip(medians[label], (1, 9)):
                    values.append(statistics.median(sample_ns(times[start:start+7], len(data))))
        for label, results in medians.items():
            for operation, values in zip(("decode", "validate"), results):
                print(name, label, operation, f"{statistics.median(values):.1f}",
                      f"[{min(values):.1f}, {max(values):.1f}] ns", flush=True)


def main():
    root = Path(__file__).resolve().parent
    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        if sys.argv[1:2] == ["--pair"]:
            paired(tmp, root, Path(sys.argv[2]).resolve(), sys.argv[3:])
            return
        for profile in ("dev", "prod"):
            for source in ("scan", "scan_memory"):
                subprocess.run([*sys.argv[1:], "build", root / (source + ".phos"),
                                "-p", profile, "-o", tmp / f"{profile}-{source}"],
                               check=True, env=dict(os.environ, PHOS_HOME=str(tmp / "cache")))
        subprocess.run(["go", "build", "-o", tmp / "go", root / "ascii85.go"], check=True)
        for name, data, encoded in fixtures():
            if base64.a85decode(encoded) != data:
                raise ValueError(f"{name}: bad fixture")
            (tmp / "input.bin").write_bytes(data)
            (tmp / "encoded.bin").write_bytes(encoded)
            for profile in ("dev", "prod"):
                times = run(tmp / f"{profile}-scan")
                decode_mem, validate_mem = run(tmp / f"{profile}-scan_memory")
                report(name, profile, "decode", times[:8], decode_mem, len(data))
                report(name, profile, "validate", times[8:], validate_mem, len(data))
            go = run(tmp / "go", "scan")
            report(name, "go", "decode", go[:-1], go[-1], len(data))


if __name__ == "__main__":
    main()
