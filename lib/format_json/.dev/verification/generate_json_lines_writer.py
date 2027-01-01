"""Independent ordinary one-record JSON Lines writer reference; stdout only."""
import json

records = [
    None,
    True,
    12.5,
    "",
    "März\nKeller",
    ["A", 2, None],
    {"z": "März\nKeller", "a": {"b": True, "a": "😀"}},
    {},
]

def encoded(value, sorted_keys=False):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"), sort_keys=sorted_keys, allow_nan=False).encode("utf-8")

for value in records:
    compact = encoded(value)
    ordered = encoded(value, True)
    print(compact.hex(), (compact + b"\n").hex(), (ordered + b"\n").hex(), sep="\t")
