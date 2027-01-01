"""Ordinary JSON Lines reference, physical LF/CRLF records, stdout only."""
import json

documents = [
    b"",
    b"1\n",
    b"true\nnull",
    '{"name":"März"}\r\n[1,true]\n"last"'.encode("utf-8"),
    b'{"note":"line 1\\nline 2"}\n{}\n[]\n',
    b" 1\r\n2\r",
]

for data in documents:
    records = []
    offset = 0
    fields = data.split(b"\n")
    for index, field in enumerate(fields):
        terminated = index < len(fields) - 1
        if not terminated and not field:
            break
        content = field[:-1] if terminated and field.endswith(b"\r") else field
        value = json.loads(content)
        canonical = json.dumps(value, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
        records.append((index + 1, offset, len(content), canonical.encode("utf-8").hex()))
        offset += len(field) + int(terminated)
    max_line = max((record[2] for record in records), default=0)
    encoded = ",".join(f"{line}:{start}:{canonical}" for line, start, _, canonical in records) or "-"
    print(data.hex() or "-", max_line, len(records), encoded, sep="\t")
