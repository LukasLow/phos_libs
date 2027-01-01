# Begrenzte HTTP-Header

```phos
import "phos_libs":web_headers as headers

def main() -> Result[None, headers:HeaderErr]:
    # X: 1\r\nx: 2\r\n\r\n gefolgt von einem Byte des Bodys.
    wire List[U8] := [88, 58, 32, 49, 13, 10, 120, 58, 32, 50, 13, 10, 13, 10, 0]
    block := headers:parse_headers(wire, 14)?
    print(block.consumed, len(block.fields), headers:header_name_eq([88], [120]))
    print(block.fields)
    print(headers:parse_headers([13, 10], 1))
    return None
```

## Geordnete Feldsammlung und begrenzte Serialisierung

```phos
import "phos_libs":web_headers as headers

def main():
    state := headers:headers()
    print(headers:header_append(state!mut, [88], [32,255,9,65,32]))
    print(headers:header_append(state!mut, [120], [66]))
    print(headers:header_get_all(state, [88]))
    print(headers:header_set(state!mut, [120], [67]))
    print(headers:serialize_headers(state, headers:HeaderLimits(8,6,1,1,1)))
    print(headers:serialize_headers(state, headers:HeaderLimits(7,6,1,1,1)))
    print(headers:header_set(state!mut, [120], [13,10]))
    print(headers:header_get(state, [88]))
```

```text
Ok(true)
Ok(true)
[[255, 9, 65], [66]]
Ok(true)
Ok([120, 58, 32, 67, 13, 10, 13, 10])
Err(LimitExceeded(TotalBytes, 0, 7))
Err(InvalidValue(-1, 0))
Some([67])
```

## Beispiel: gewöhnliche JSON-Metadaten im Speicher

```phos
import "phos_libs":web_headers as headers

# Lokale Umwandlung der fest vorgegebenen Beispiel-ASCII-Texte in Bytes.
def!rs metadata_bytes(value Str) -> List[U8]:
    return rs(value) -> List[U8] { value.as_bytes().to_vec() }

def inspect_metadata(wire List[U8]) -> Result[None,headers:HeaderErr]:
    block := headers:parse_headers(wire,106)?
    print(block.consumed)
    state := headers:headers_from_block(block!take)
    print(headers:header_count(state))
    print(headers:header_get(state,metadata_bytes("CONTENT-TYPE")))
    print(headers:header_get_all(state,metadata_bytes("aCcEpT")))
    print(headers:header_get(state,metadata_bytes("x-example-label")))
    print(headers:header_contains(state,metadata_bytes("Accept")))
    print(headers:header_get(state,metadata_bytes("X-Other-Example")))
    return None

def main() -> Result[None,headers:HeaderCollectionErr]:
    state := headers:headers()
    _ := headers:header_append(state!mut,metadata_bytes("Content-Type"),metadata_bytes("text/plain"))?
    _ := headers:header_append(state!mut,metadata_bytes("Accept"),metadata_bytes("application/json"))?
    _ := headers:header_append(state!mut,metadata_bytes("accept"),metadata_bytes("text/plain"))?
    _ := headers:header_append(state!mut,metadata_bytes("X-Example-Label"),metadata_bytes("journal"))?
    _ := headers:header_set(state!mut,metadata_bytes("content-type"),metadata_bytes("application/json"))?
    wire := headers:serialize_headers(state,headers:HeaderLimits(106,32,4,15,16))?
    print(wire)
    print(inspect_metadata(wire))
    return None
```
