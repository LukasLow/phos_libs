"""Optional binary64 comparison. Invoke with the checkout's Legacy CLI."""
import ctypes
import locale
import math
import os
from pathlib import Path
import random
import struct
import subprocess as sp
import sys
import tempfile

GO = """package main
import ("bufio"; "fmt"; "math"; "os"; "strconv")
func main() {
    input := bufio.NewReader(os.Stdin)
    var bits uint64
    var places int
    for {
        if _, err := fmt.Fscan(input, &bits, &places); err != nil { break }
        x := math.Float64frombits(bits)
        fmt.Println(strconv.FormatFloat(x,'f',places,64),
                    strconv.FormatFloat(x,'e',places,64),
                    strconv.FormatFloat(x,'g',-1,64))
    }
}
"""

SOURCE = """import "prim_core" as core
import "text_format" as format

def show(value Float, places Int):
    fixed := format:format_float(value, format:FloatStyle.Fixed(places), 1385) || "failed"
    sci := format:format_float(value, format:FloatStyle.Scientific(places), 1385) || "failed"
    short := format:format_float(value, format:FloatStyle.Short, 1385) || "failed"
    print(fixed, sci, short)

def main():
"""

locale.setlocale(locale.LC_NUMERIC, "C")
snprintf = ctypes.CDLL(None).snprintf
snprintf.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p]


def libc(value, places, kind):
    buffer = ctypes.create_string_buffer(1400)
    size = snprintf(buffer, len(buffer), b"%.*" + kind, ctypes.c_int(places),
                    ctypes.c_double(value))
    if not 0 < size < len(buffer):
        raise ValueError(size)
    return buffer.value.decode()


def bits(value):
    return int.from_bytes(struct.pack(">d", value), "big")


def cases():
    rng = random.Random(11)
    for places in [0, 1, 2, 3, 4, 5, 17, 100, 1074]:
        for x in [0., 0.125, 0.375, 0.5, 1.005, 2.675, 9.99995, 1e-5,
                  1e16, 5e-324, sys.float_info.min, sys.float_info.max]:
            yield x, places
            yield -x, places
    for _ in range(400):
        yield math.ldexp(rng.uniform(-1, 1), rng.randrange(-18, 54)), rng.randrange(6)


def compare(case, go, actual):
    x, places = case
    fixed, sci, short = actual.split()
    go_fixed, go_sci, go_short = go.split()
    mantissa, exp = go_sci.split("e")
    if not (fixed == go_fixed == format(x, f".{places}f") == libc(x, places, b"f")
            and sci == f"{mantissa}e{int(exp)}"
            and go_sci == format(x, f".{places}e") == libc(x, places, b"e")):
        raise ValueError((case, go, actual))
    # Shortest spellings may differ in the last digit or choice of exponent.
    def significant(s):
        return len(s.split("e")[0].replace(".", "").lstrip("-").strip("0"))
    if bits(float(short)) != bits(x) or significant(short) != significant(go_short):
        raise ValueError((case, go_short, short))


cli = Path(sys.argv[1]).resolve()
rows = list(cases())
with tempfile.TemporaryDirectory() as name:
    root = Path(name)
    (root / "reference.go").write_text(GO)
    reference = sp.check_output(["go", "run", "reference.go"], cwd=root, text=True,
                                input="".join(f"{bits(x)} {p}\n" for x, p in rows))
    (root / "phos.toml").write_text('name = "decimals"\n')
    packages = Path(__file__).resolve().parents[4]
    for package in ["prim_core", "text_format"]:
        sp.run([cli, "mod", "get", packages / package], cwd=root, check=True, stdout=sp.DEVNULL)
    program = SOURCE
    for value, precision in rows:
        sign = "-" if math.copysign(1, value) < 0 else ""
        program += f"    show({sign}core:from_bits64({bits(abs(value))}), {precision})\n"
    (root / "main.phos").write_text(program)
    env = dict(os.environ, PHOS_HOME=str(root / "cache"))
    env.pop("PHOS_STDLIB", None)
    for profile in ["dev", "prod"]:
        results = sp.check_output([cli, "run", "main.phos", "-p", profile], cwd=root, text=True, env=env)
        for group in zip(rows, reference.splitlines(), results.splitlines(), strict=True):
            compare(*group)
        print(profile, len(rows), "fixed, scientific and short values passed")
