"""Generate a small ordinary UTF-8 JSON writer reference; stdout only."""
import json

value = {
    "z": [{"day": "März", "rooms": ["Keller", "A&B"]}, {}, True],
    "a": {"note": "Zeile 1\nZeile 2", "amount": 12.5},
    "empty": [],
}

def encoded(indent, sorted_keys):
    options = dict(ensure_ascii=False, sort_keys=sorted_keys, allow_nan=False)
    if indent == 0:
        options["separators"] = (",", ":")
    else:
        options["indent"] = indent
    return json.dumps(value, **options).encode("utf-8").hex()

print(encoded(0, False))
for indent in range(9):
    for sorted_keys in (False, True):
        print(indent, str(sorted_keys).lower(), encoded(indent, sorted_keys), sep="\t")
