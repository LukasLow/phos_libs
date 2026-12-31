#!/usr/bin/env python3
"""Independent healthy in-memory JSON Lines event-journal oracle."""
import json
from pathlib import Path

records = [
    {"label": "Notiz März", "meta": {"done": False, "id": 9007199254740993}},
    {"label": "Arbeit fertig", "meta": {"done": True, "id": 9007199254740994}},
    {"label": "Zusammenfassung 😀", "meta": {"done": True, "id": 9007199254740995}},
]
lines = [json.dumps(record, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n" for record in records]
assert all(len(line.encode()) <= 96 and line.count("\n") == 1 for line in lines)
journal = "".join(lines)
assert len(journal.encode()) <= 256
assert [json.loads(line) for line in journal.splitlines()] == records
outputs = [journal + "\n"]  # Legacy print adds LF to the already complete journal.
offset = 0
for index, (record, line) in enumerate(zip(records, lines), 1):
    identifier = record["meta"]["id"]
    assert identifier > 2**53
    label = json.dumps(record["label"], ensure_ascii=False)
    done = str(record["meta"]["done"]).lower()
    outputs.append(f'{index} {offset} Ok({label}) Ok({identifier}) Ok("{identifier}") Ok({done})\n')
    offset += len(line.encode())
outputs.append("Ok(None)\nOk(())\n")
expected = "".join(outputs)
path = Path(__file__).resolve().parents[1] / "references/json_event_journal.expected"
if __name__ == "__main__":
    assert path.read_text(encoding="utf-8") == expected
    print(f"PASS: {len(records)} ordinary records, {offset} UTF-8 bytes, exact values and offsets")
