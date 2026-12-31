"""Independent ordered form-pair reference, ordinary local strings only."""
from urllib.parse import quote_plus, unquote_plus

queries = [
    "",
    "flag",
    "flag=",
    "tag=heat&tag=&tag=power",
    "name=Mira+Example&note=A%2BB",
    "name=M%C3%A4rz&note=A%3DB",
    "a&&b=&",
    "&",
    "=value&=&&",
    "note=%25&word=%C3%A9",
    "label=%20&label=+&label=%2b",
    "label=~&label=%7e&label=%2A",
]

def hex_text(value):
    return value.encode("utf-8").hex() or "-"

def encode(value):
    return quote_plus(value, safe="*").replace("~", "%7E")

for query in queries:
    pairs = []
    if query:
        for field in query.split("&"):
            name, marker, value = field.partition("=")
            pairs.append((
                unquote_plus(name, errors="strict"),
                unquote_plus(value, errors="strict") if marker else None,
            ))
    canonical = "&".join(
        encode(name) + ("=" + encode(value) if value is not None else "")
        for name, value in pairs
    )
    representation = ",".join(
        hex_text(name) + ":" + (hex_text(value) if value is not None else "~")
        for name, value in pairs
    ) or "~"
    print(hex_text(query), hex_text(canonical), representation, sep="\t")
