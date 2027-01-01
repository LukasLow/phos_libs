"""Independent Python stdlib lexical reference; run from checkout root."""
import json
from pathlib import Path


def reject_constant(token):
    raise ValueError(token)


count = 0
for row in (Path(__file__).resolve().parents[1] / "references/json_numbers.tsv").read_text(
    encoding="utf-8"
).splitlines():
    expected, token = row.removesuffix("\t.").split("\t", 1)
    try:
        # Capture exact number source instead of binary floating conversion.
        value = json.loads(
            token,
            parse_int=lambda s: ("number", s),
            parse_float=lambda s: ("number", s),
            parse_constant=reject_constant,
        )
        valid = value == ("number", token)
    except ValueError:
        valid = False
    assert valid == (expected == "Ok(())"), (count, token, valid)
    count += 1
print(f"{count} exact JSON number-token cases matched Python json")
