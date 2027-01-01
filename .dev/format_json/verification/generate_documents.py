"""Regenerate the deterministic synthetic document corpus, no dependencies."""
import json
from pathlib import Path
import random

random.seed(8259)
rows = []


def enc_val(depth):
    kind = random.randrange(6 if depth < 4 else 4)
    if kind == 0:
        return "null"
    if kind == 1:
        return random.choice(["true", "false"])
    if kind == 2:
        return random.choice(["-0", "0e+999", "9007199254740993", "1.20E-04", "-123", "5e-324"])
    if kind == 3:
        return json.dumps(random.choice(["", "a", "é", "😀", "\\\"\n", "e\u0301", "\x00"]), ensure_ascii=random.choice([True, False]))
    if kind == 4:
        return "[" + ", ".join(enc_val(depth + 1) for _ in range(random.randrange(4))) + "]"
    return "{" + ", ".join(json.dumps(f"k{n}") + ":" + enc_val(depth + 1) for n in range(random.randrange(4))) + "}"


def accept(s):
    try:
        def obj(pairs):
            if len(set(k for k, _ in pairs)) != len(pairs):
                raise ValueError()
            return pairs

        def invalid(_s):
            raise ValueError()

        json.loads(s, object_pairs_hook=obj, parse_constant=invalid)
        return True
    except (ValueError, UnicodeError):
        return False


for i in range(80):
    s = enc_val(0)
    for tag, t in (("valid", " \t" + s + "\r\n"), ("truncated", s[:-1]), ("suffix", s + " {}")):
        rows.append(f'{tag}-{i}\t{str(accept(t)).lower()}\t{t.encode().hex()}\t.')
alphabet = '[]{}:,"0-1tfnue\\ \n'
for i in range(120):
    s = ''.join(random.choice(alphabet) for _ in range(random.randrange(1, 13)))
    rows.append(f'random-{i}\t{str(accept(s)).lower()}\t{s.encode().hex()}\t.')
(Path(__file__).resolve().parents[1] / "references/json_documents_generated.tsv").write_text('\n'.join(rows)+'\n')
