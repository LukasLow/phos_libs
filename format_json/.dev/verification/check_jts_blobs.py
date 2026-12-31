"""Check both TSVs against GitHub's recursive Git tree on stdin, byte for byte."""
import hashlib
import json
from pathlib import Path
import sys

REV = "1ef36fa01286573e846ac449e8683f8833c5b26a"
tree = json.load(sys.stdin)
if tree["sha"] != REV or tree["truncated"]:
    sys.exit("wrong or incomplete JSONTestSuite revision")
blobs = {item["path"]: item["sha"] for item in tree["tree"] if item["type"] == "blob"}
seen = set()
errors = []
for suffix, count in (("", 23), ("_healthy", 14)):
    path = (Path(__file__).resolve().parents[1] / "references") / f"json_documents_jts{suffix}.tsv"
    lines = path.read_text().splitlines()
    if len(lines) != count:
        sys.exit(f"expected {count} rows in {path}")
    for line in lines:
        name, field, raw, _ = line.split("\t")
        payload = bytes.fromhex(raw)
        digest = hashlib.sha1(f"blob {len(payload)}\0".encode() + payload).hexdigest()
        expected = blobs["test_parsing/" + name]
        if name in seen or digest != expected or (suffix and field != expected):
            errors.append(f"{name}: computed {digest}, upstream {expected}")
        seen.add(name)
if errors:
    sys.exit("\n".join(errors))
print(f"{len(seen)} matching JSONTestSuite blobs at {REV}")
