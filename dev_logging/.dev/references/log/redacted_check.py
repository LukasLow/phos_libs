"""Independent Python JSON + Debug check of actual Legacy marker output."""
import json
import sys

raw = sys.stdin.read()
assert "SYNTHETIC-SECRET-NOT-FOR-LOG" not in raw
lines = raw.splitlines()
assert len(lines) == 5
assert lines[0] == 'LogField { name: "access_token", value: Redacted }'
assert lines[2] == 'EventField { name: "access_token", value: Redacted }'
assert 'name: "access_token", value: Redacted' in lines[4]
fields = [{"name": "access_token", "value": "[REDACTED]"}]
assert json.loads(lines[1]) == {"level": "INFO", "message": "public message", "fields": fields}
assert json.loads(lines[3]) == {"level": "INFO", "target": "worker", "message": "public message", "fields": fields}
print("both APIs: public access_token name; payload-free Debug; exact redaction JSON")
