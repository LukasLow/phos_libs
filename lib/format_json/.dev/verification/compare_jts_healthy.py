"""Verify the additional, ordinary valid pinned JSONTestSuite fixtures.

No external retrieval, no negative or large fixtures. Blob IDs record exact
upstream input bytes; Python preserves numeric lexemes and object order.
"""
import hashlib
import json
from pathlib import Path


class Number(str):
    pass


class Object(list):
    pass


def pairs(members):
    if len({key for key, _ in members}) != len(members):
        raise ValueError("duplicate key")
    return Object(members)


def reject(token):
    raise ValueError(token)


def decode(data):
    return json.loads(
        data.decode("utf-8"),
        parse_int=Number,
        parse_float=Number,
        parse_constant=reject,
        object_pairs_hook=pairs,
    )


def encode(value):
    if isinstance(value, Number):
        return str(value)
    if isinstance(value, Object):
        return "{" + ",".join(
            json.dumps(key, ensure_ascii=False) + ":" + encode(child)
            for key, child in value
        ) + "}"
    if isinstance(value, list):
        return "[" + ",".join(encode(child) for child in value) + "]"
    return json.dumps(value, ensure_ascii=False)


def blob_id(data):
    prefix = f"blob {len(data)}\0".encode("ascii")
    return hashlib.sha1(prefix + data).hexdigest()


def main():
    source = (Path(__file__).resolve().parents[1] / "references/json_documents_jts_healthy.tsv")
    seen = set()
    for line in source.read_text(encoding="utf-8").splitlines():
        name, blob, input_hex, compact_hex = line.split("\t")
        assert name.startswith("y_") and name.endswith(".json"), name
        raw = bytes.fromhex(input_hex)
        compact = bytes.fromhex(compact_hex)
        assert len(raw) <= 64 and raw not in seen, name
        seen.add(raw)
        assert blob_id(raw) == blob, name
        assert encode(decode(raw)).encode("utf-8") == compact, name
        assert encode(decode(compact)).encode("utf-8") == compact, name
    assert len(seen) == 14
    print(f"{len(seen)} healthy pinned exact-lexeme compact references matched Python")


if __name__ == "__main__":
    main()
