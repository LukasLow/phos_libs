"""Optional independent Python canonical Base64 comparison with Go fixtures."""
import argparse
import ast
import base64
import os
from pathlib import Path
import random
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--compiler", required=True, type=Path)
    args = parser.parse_args()
    compiler = args.compiler.resolve()
    rows = []
    rng = random.Random(20261228)
    for line in Path(__file__).with_name("base64_variants.psv").read_text().splitlines():
        mode, raw_hex, encoded = line.split("|")
        if mode != "Standard":
            continue
        raw = bytes.fromhex(raw_hex)
        assert base64.b64encode(raw).decode() == encoded
        # Independently construct decorated wire lines, including splits
        # within a quantum, SP/HTAB and optional trailing CRLF.
        expanded = bytearray()
        for glyph in encoded.encode("ascii"):
            if rng.randrange(3) == 0:
                expanded.extend(b" \t")
            expanded.append(glyph)
        lines = []
        while expanded:
            length = min(len(expanded), rng.randint(1, 76))
            lines.append(bytes(expanded[:length]))
            del expanded[:length]
        wire = b"\r\n".join(lines)
        if rng.randrange(2):
            wire += b"\r\n"
        compact = wire.replace(b"\r\n", b"").replace(b" ", b"").replace(b"\t", b"")
        decoded = base64.b64decode(compact, validate=True)
        assert decoded == raw and base64.b64encode(decoded) == compact
        rows.append((wire, decoded))
    with tempfile.TemporaryDirectory(prefix="legacy-mime-reference-") as directory:
        root = Path(directory)
        (root / "phos.toml").write_text('name = "mime_reference"\n')
        packages = Path(__file__).resolve().parents[3]
        for package in ["codec_encoding"]:
            subprocess.run([compiler, "mod", "get", packages / package], cwd=root, check=True, stdout=subprocess.DEVNULL)
        (root / "main.phos").write_text("import \"codec_encoding\" as encoding\n\ndef main():\n" + "".join(
            f"    print(encoding:base64_decode_mime({list(wire)}, {len(raw)}))\n"
            for wire, raw in rows))
        env = dict(os.environ, PHOS_HOME=str(root / "cache"))
        env.pop("PHOS_STDLIB", None)
        for profile in ("dev", "prod"):
            result = subprocess.run([compiler, "run", "main.phos", "-p", profile], cwd=root,
                                    env=env, capture_output=True, text=True, check=True)
            assert not result.stderr, result.stderr
            lines = result.stdout.splitlines()
            assert len(lines) == len(rows)
            for index, (line, (_, expected)) in enumerate(zip(lines, rows)):
                assert line.startswith("Ok(") and line.endswith(")"), (index, line)
                assert bytes(ast.literal_eval(line[3:-1])) == expected, index
            print(f"{profile}: {len(rows)} independently decorated Go/Python canonical vectors PASS")


if __name__ == "__main__":
    main()
