# Independent std:log JSON comparison

This optional check uses the Go standard library's `encoding/json` to read
the actual output of the shared Legacy fixture. It is not a dependency of the
compiler, standard library, Cargo tests or ordinary builds. The Rust suite
also executes this fixture using its own internal reader.

From `legacy/`, with Legacy's supported Rust toolchain and a locally installed
Go (no downloads or third-party packages):

```sh
cargo build --locked
root="$PWD"
scratch="$(mktemp -d)"
trap 'rm -rf -- "$scratch"' EXIT
cp "$root/tests/references/log/fixture.hl" "$root/tests/references/log/legacy.toml" "$scratch/"
for profile in dev prod; do
    (cd "$scratch" &&
        LEGACY_CACHE="$scratch/cache" "$root/target/debug/legacy" run fixture.hl -p "$profile") >"$scratch/$profile.jsonl"
    GOTOOLCHAIN=local GO111MODULE=off GOPROXY=off GOSUMDB=off \
        go run "$root/tests/references/log/check.go" <"$scratch/$profile.jsonl"
done
```

The expected result per profile is:

```text
one JSON document; 6 fields in order; control round-trip; no decoded secret
```

The check requires exactly one printed line and exactly one JSON document
(`Decode` followed by EOF). It compares the ordered array of all six fields,
including three identical names with different Public/Redacted values,
checks control, line-separator and Unicode text after decoding, and checks
for the synthetic secret marker in raw JSON and all decoded string tokens,
even values that struct decoding would overwrite on duplicate object keys. The
message and field name markers remain visible: using a payload-free Redacted marker does
not redact the public message or field name. No real secrets are used.

Negative controls for the checker: concatenate two copies of the output
(with and without their intervening newline), swap the first and third entries,
replace a redaction with the synthetic marker spelled entirely as JSON Unicode
escapes (raw marker absent), precede the real message key with a duplicate
message key containing that encoded marker, or substitute an unescaped
U+0085 for an escaped one. Each must fail. These are deliberately malformed or
unexpected synthetic inputs to the reference checker, not Legacy output.

## Typed bounded records

The optional independent typed record check decodes numbers without lossy
float conversion, compares context-first field order and the payload-free
redaction marker, then compares all 25 severity combinations with
`slog.Handler.Enabled`. Go's standard Debug level is -4 and the reference
uses -8 as Trace. This is a threshold comparison, not byte-compatible Go
logging or a performance comparison.

With the same shell setup and scratch project above:

```sh
cp "$root/tests/references/log/record.hl" "$scratch/"
for profile in dev prod; do
    (cd "$scratch" &&
        LEGACY_CACHE="$scratch/cache" "$root/target/debug/legacy" run record.hl -p "$profile") >"$scratch/$profile.records"
    GOTOOLCHAIN=local GO111MODULE=off GOPROXY=off GOSUMDB=off \
        go run "$root/tests/references/log/record.go" <"$scratch/$profile.records"
done
```

The ordinary compiler integration tests separately assert exact inclusive
65,536-byte record and 64-field limits, UTF-8 byte lengths and refusal
without a partial log line; those tests do not require Go.

## Both payload-free markers

`redacted.hl` exercises both APIs with the same public field name
`access_token`, a synthetic application-only secret and direct Debug
output of each field and the typed event. `redacted_check.py` independently
parses both JSON lines and checks the Debug shapes and absence of the
synthetic marker. Neither redacted enum accepts a payload. The ordinary
Rust integration test also rejects the retired `LogValue.Sensitive(text)`
and attempted payload arguments to either Redacted marker in both profiles.

```sh
cp "$root/tests/references/log/redacted.hl" "$scratch/"
for profile in dev prod; do
    (cd "$scratch" &&
        LEGACY_CACHE="$scratch/cache" "$root/target/debug/legacy" run redacted.hl -p "$profile") >"$scratch/$profile.redacted"
    python3 "$root/tests/references/log/redacted_check.py" <"$scratch/$profile.redacted"
done
```

Public labels and messages are intentionally visible; never put actual
secrets in them or in public values.

The Rust integration suite also embeds three local Legacy fixtures in both
profiles. `writers.hl` checks short writes, failures and ordered contexts.
`parallel.hl` writes two streams of long escaped records to the same stderr.
`metadata.hl` checks a fixed pre-epoch instant, a live clock sample without
a timing threshold, source validation, and exact JSON Lines escaping. These
fixtures require neither Go nor Python.
