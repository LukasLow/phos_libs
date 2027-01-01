"""Independent integer-mask oracle; regenerate random_derived.{phos,expected}."""
from pathlib import Path
MASK = (1 << 64) - 1
MIN = -(1 << 63)
MAX = (1 << 63) - 1
GAMMA = 0x9E3779B97F4A7C15

class Generator:
    def __init__(self, seed): self.state = seed
    def next(self):
        self.state = (self.state + GAMMA) & MASK
        v = self.state
        v = ((v ^ (v >> 30)) * 0xBF58476D1CE4E5B9) & MASK
        v = ((v ^ (v >> 27)) * 0x94D049BB133111EB) & MASK
        return v ^ (v >> 31)
    def below(self, n):
        reject = (1 << 64) % n
        while True:
            v = self.next()
            if v >= reject: return v % n
    def unsigned(self, a, b, inclusive):
        count = b - a + int(inclusive)
        return a + (self.next() if count == 1 << 64 else self.below(count))
    def signed(self, a, b, inclusive):
        return self.unsigned(a - MIN, b - MIN, inclusive) + MIN
    def fill(self, count):
        data = bytearray()
        for _ in range((count + 7) // 8): data.extend(self.next().to_bytes(8, "little"))
        return data[:count]

def word(n): return f"word({n >> 32}, {n & 0xFFFFFFFF})"

lines = ['import "phos_libs":math_random as random', "", "def word(high U64, low U64) -> U64:", "    return (high << 32) | low", "", "def main():"]
expected = []
def line(s): lines.append("    " + s)
def emit(expr, result):
    if " || " in expr:
        name = f"answer_{len(expected)}"
        line(f"{name} := {expr}")
        line(f"print({name})")
    else:
        line(f"print({expr})")
    expected.append(str(result).lower() if isinstance(result, bool) else str(result))

for i, seed in enumerate([0, MASK, (-GAMMA) & MASK, 42]):
    g = Generator(seed)
    var = f"g_{i}"
    line(f"{var} := random:seeded({word(seed)})")
    # First below(3) forces rejection when the first raw value is zero.
    emit(f"{var}.below(3) || 0", g.below(3))
    emit(f"{var}.state", g.state)
    emit(f"{var}.next_bool()", bool(g.next() >> 63))
    v = g.next()
    emit(f"{var}.next_int()", v if v <= MAX else v - (1 << 64))
    value = g.next() >> 11
    emit(f"{var}.next_f64() * 9007199254740992.0 == {value}.0", True)
    emit(f"{var}.below(1) || 9", g.below(1))
    emit(f"{var}.range_u64({word(MASK-100)}, {word(MASK)}) || 0", g.unsigned(MASK-100, MASK, False))
    emit(f"{var}.range_u64_inclusive(0, {word(MASK)}) || 0", g.unsigned(0, MASK, True))
    emit(f"{var}.range_u64_inclusive({word(MASK)}, {word(MASK)}) || 0", g.unsigned(MASK, MASK, True))
    emit(f"{var}.range_int(-7, 9) || 0", g.signed(-7, 9, False))
    emit(f"{var}.range_int_inclusive(-9223372036854775807 - 1, 9223372036854775807) || 0", g.signed(MIN, MAX, True))
    emit(f"{var}.range_int_inclusive(-9223372036854775807 - 1, -9223372036854775807 - 1) || 0", g.signed(MIN, MIN, True))
    for size in [0, 1, 7, 8, 9, 17]:
        buf = f"buf_{i}_{size}"
        line(f"{buf} List[U8] := [" + ", ".join(["255"] * size) + "]")
        line(f"{var}.fill_bytes({buf}!mut)")
        for v in g.fill(size): expected.append(str(v))
        line(f"for octet in {buf}:")
        line("    print(octet)")
        emit(f"{var}.state", g.state)
    emit(f"{var}.below(0) || 29", 29)
    emit(f"{var}.range_u64(2, 2) || 30", 30)
    emit(f"{var}.range_u64_inclusive(2, 1) || 31", 31)
    emit(f"{var}.range_int(2, 2) || 32", 32)
    emit(f"{var}.range_int_inclusive(2, 1) || 33", 33)
    emit(f"{var}.state", g.state)
    emit(f"{var}.next_u64()", g.next())
    line(f"{var}.restart({word(seed)})")
    g = Generator(seed)
    emit(f"{var}.next_u64()", g.next())

# Construct exact output endpoints by inverting the published bijection,
# independent of the Legacy conversion loops.
def undo_xor_shift(v, k):
    out = v
    for shift in range(k, 64, k): out ^= v >> shift
    return out

def seed_for_output(v):
    v = undo_xor_shift(v, 31)
    v = (v * pow(0x94D049BB133111EB, -1, 1 << 64)) & MASK
    v = undo_xor_shift(v, 27)
    v = (v * pow(0xBF58476D1CE4E5B9, -1, 1 << 64)) & MASK
    v = undo_xor_shift(v, 30)
    return (v - GAMMA) & MASK

for i, raw in enumerate([0, (1 << 63)-1, 1 << 63, MASK]):
    seed = seed_for_output(raw)
    assert Generator(seed).next() == raw
    line(f"endpoint_{i} := random:seeded({word(seed)})")
    emit(f"endpoint_{i}.next_int()", raw if raw <= MAX else raw - (1 << 64))
    line(f"endpoint_{i}.restart({word(seed)})")
    emit(f"endpoint_{i}.next_f64() * 9007199254740992.0 == {raw >> 11}.0", True)
    line(f"endpoint_{i}.restart({word(seed)})")
    emit(f"endpoint_{i}.next_bool()", bool(raw >> 63))

for i, n in enumerate([2, 3, 7, (1 << 32)-1, 1 << 32, 1 << 63, (1 << 63)+1, MASK]):
    seed = (-GAMMA) & MASK
    g = Generator(seed)
    line(f"bound_{i} := random:seeded({word(seed)})")
    emit(f"bound_{i}.below({word(n)}) || 0", g.below(n))
    emit(f"bound_{i}.state", g.state)

line("typed := random:seeded(42)")
line("invalid Result[U64, random:RandomErr] := typed.below(0)")
line("match invalid!take:")
line("    Ok(value):")
line("        print(value)")
line("    Err(error):")
line("        print(error)")
expected.append("InvalidRange")
emit("typed.state", 42)
emit("random:stream_version()", "splitmix64-v1")

here = Path(__file__).parent
(here / "random_derived.phos").write_text("\n".join(lines) + "\n")
(here / "random_derived.expected").write_text("\n".join(expected) + "\n")
