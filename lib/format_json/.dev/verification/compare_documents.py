"""Independent Python stdlib reference for small selected byte documents."""
import json
from pathlib import Path


def reject_constant(token):
    raise ValueError(token)


def pairs(members):
    seen = set()
    for name, _ in members:
        if name in seen:
            raise ValueError("duplicate")
        seen.add(name)
    return ("object", members)


def parse(data):
    return json.loads(
        data.decode("utf-8", errors="strict"),
        parse_int=lambda s: ("number", s),
        parse_float=lambda s: ("number", s),
        parse_constant=reject_constant,
        object_pairs_hook=pairs,
    )


invalid_offsets = {
    "n_array_a_invalid_utf8.json": 2,
    "n_string_invalid-utf-8-in-escape.json": 4,
}
count = 0
for path in ("json_documents_jts.tsv", "json_documents_generated.tsv"):
    for row in ((Path(__file__).resolve().parents[1] / "references") / path).read_text(encoding="utf-8").splitlines():
        name, expected, data, _ = row.split("\t")
        try:
            parse(bytes.fromhex(data))
            accepted = True
        except UnicodeDecodeError as error:
            if name in invalid_offsets:
                offset = invalid_offsets.pop(name)
                if error.start != offset:
                    raise ValueError(f"{name}: expected invalid UTF-8 at {offset}")
            accepted = False
        except ValueError:
            accepted = False
        assert accepted == (expected == "true"), name
        count += 1
if invalid_offsets:
    raise ValueError(f"missing malformed UTF-8 cases: {invalid_offsets}")
assert parse(br'{"name": -0e+1,"x":[null,true,false, "\uD83D\uDE00"],"z":{}}') == (
    "object",
    [
        ("name", ("number", "-0e+1")),
        ("x", [None, True, False, "😀"]),
        ("z", ("object", [])),
    ],
)
print(f"{count} selected byte documents and nested semantic witness matched Python")
