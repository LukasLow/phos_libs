"""Generate inputs and expected wire bytes together, without parsing them."""
from dataclasses import dataclass

MIB = 1 << 20


@dataclass
class Case:
    name: str
    source: bytes
    expected: bytes
    limit: int = MIB
    entries: int = 4096


def document(name, records, header=b"", ending=b"\n"):
    source = bytearray(header)
    lines = [str(len(records)).encode()]
    for line, (key, raw, tail) in enumerate(records, header.count(b"\n") + 1):
        offset = len(source)
        source.extend(key + b"=")
        lines.append(f"{offset} {len(source)} {line} ".encode() + key + b" " + raw)
        source.extend(raw + tail + ending)
    return Case(name, bytes(source), b"\n".join(lines) + b"\n")


def fixtures(full):
    yield document("empty", [])
    yield document("typical", [
        (b"name", '"Café #1"'.encode(), b" # title"),
        (b"Name", br"'C:\tmp'", b""),
        (b"msg-2", br'"\t\n\u0041\U0001F600\"\\"', b""),
    ], "# 設定\r\n".encode(), b"\r\n")
    if not full:
        return
    yield document("large", [(b"a", b"'" + b"x" * (MIB-5) + b"'", b"")])
    keys = [b"k" * 247 + f"{i:04}".encode() for i in range(4096)]
    unique = document("prefix", [(key, b"''", b"") for key in keys])
    yield unique
    # Replace the last key with its immediate predecessor. The collision
    # must occur within the entry cap, otherwise the limit wins.
    yield Case("late", unique.source[:-255] + unique.source[-510:-255],
               b"DuplicateKey(1044225, 4096)\n")


def checks():
    yield Case("six", "a='é'".encode(), "1\n0 2 1 a 'é'\n".encode(), 6, 1)
    yield Case("five", "a='é'".encode(), b"InputLimitExceeded(5)\n", 5, 1)
    for limits in [(-1, 0), (0, -1), (MIB + 1, 0), (0, 4097)]:
        yield Case("limit", b"", b"InvalidLimits\n", *limits)
    yield Case("cap", b"a='x'\r\na='y'", b"EntryLimitExceeded(7, 2)\n", MIB, 1)
    yield Case("syntax-first", b"a='x'\r\na=", b"ExpectedString(9, 2)\n", MIB, 1)
    yield Case("spaces", b"\ta \t= '' # ok", b"1\n1 6 1 a ''\n")
    for source, error in [
        (b"a='x'\r\na='y'", "DuplicateKey(7, 2)"),
        (b"=1", "InvalidKey(0, 1)"),
        (b"a.b=''", "UnsupportedSyntax(1, 1)"),
        (b"a='''x'''", "UnsupportedSyntax(2, 1)"),
        (b"a", "ExpectedEquals(1, 1)"),
        (b"a=", "ExpectedString(2, 1)"),
        (b"a='", "UnterminatedString(2, 1)"),
        (b"a=''x", "TrailingText(4, 1)"),
        (b"#\r", "InvalidCharacter(1, 1)"),
        (b"[bad]\x7f", "InvalidCharacter(5, 1)"),
        ('a="é\\q"'.encode(), "InvalidEscape(5, 1)"),
    ]:
        yield Case(error, source, (error + "\n").encode())
    for esc in [b"e", b"x41", b"uD800", b"U00110000", b"u+001", b"u1"]:
        yield Case("escape", b'a="\\' + esc + b'"', b"InvalidEscape(3, 1)\n")
