"""Generate exact compact/sorted writer reference with Python's JSON parser.

Only accepted, bounded stage-2 fixture rows. Number spelling is preserved by
parse callbacks, duplicate keys rejected by object_pairs_hook; stdlib dumps
encodes strings. Object ordering is independent of Legacy's writer.
"""
import json
from pathlib import Path


class Number(str):
    pass


class Object(list):
    pass


def pairs(members):
    if len({key for key, _ in members}) != len(members):
        raise ValueError("duplicate")
    return Object(members)


def reject(token):
    raise ValueError(token)


def encode(value, sorted_keys):
    if isinstance(value, Number):
        return str(value)
    if isinstance(value, Object):
        members = sorted(value) if sorted_keys else value
        return "{" + ",".join(
            json.dumps(key, ensure_ascii=False) + ":" + encode(child, sorted_keys)
            for key, child in members
        ) + "}"
    if isinstance(value, list):
        return "[" + ",".join(encode(child, sorted_keys) for child in value) + "]"
    return json.dumps(value, ensure_ascii=False)


root = (Path(__file__).resolve().parents[1] / "references")
rows = []
for path in ("json_documents_jts.tsv", "json_documents_generated.tsv"):
    for row in (root / path).read_text(encoding="utf-8").splitlines():
        name, accepted, data, _ = row.split("\t")
        if accepted != "true":
            continue
        value = json.loads(
            bytes.fromhex(data).decode("utf-8"),
            parse_int=Number,
            parse_float=Number,
            parse_constant=reject,
            object_pairs_hook=pairs,
        )
        compact = encode(value, False).encode("utf-8").hex()
        ordered = encode(value, True).encode("utf-8").hex()
        rows.append(f"{name}\t{data}\t{compact}\t{ordered}")
(root / "json_writer_expected.tsv").write_text("\n".join(rows) + "\n")
print(f"{len(rows)} exact compact/sorted writer fixtures generated")
