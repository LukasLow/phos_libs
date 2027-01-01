"""Positive UTF-8 form component reference; no whole query or URL parsing."""
from urllib.parse import quote_plus, unquote_plus

values = [
    "",
    "Mira Example",
    "A+B",
    "März",
    "café",
    "こんにちは",
    "😀",
    "100%",
    "space  plus+ percent%",
    "*-._~",
    "A&B=ready",
    "R&D / notes?",
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789",
]

for value in values:
    # WHATWG leaves '*' raw, whereas Python ordinarily quotes it;
    # Python always leaves '~' raw, whereas WHATWG quotes it.
    encoded = quote_plus(value, safe="*").replace("~", "%7E")
    assert unquote_plus(encoded, errors="strict") == value
    print(value.encode("utf-8").hex() or "-", encoded.encode("ascii").hex() or "-", sep="\t")
