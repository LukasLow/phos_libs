# UUID-Textformat und feste Werte

```phos
import "phos_libs":serialize_uuid as uuid

def main():
    data := uuid:parse("F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6") || []
    print(data)
    print(uuid:format(data))
    print(uuid:parse("invalid"))
```

```text
[248, 29, 79, 174, 125, 236, 17, 208, 167, 101, 0, 160, 201, 30, 107, 246]
Ok("f81d4fae-7dec-11d0-a765-00a0c91e6bf6")
Err(InvalidTextLength(7))
```

## Fester UUID-Wert und explizite Textformen

## Reine Konstruktoren aus gelieferten Bytes/Zeitwerten

```phos
import "phos_libs":serialize_uuid as uuid

def main():
    v4 := uuid:v4_from_bytes([145,145,8,247,82,209,51,32,91,172,248,71,219,65,72,168]) || uuid:nil()
    v7 := uuid:v7_from_bytes(1645557742000,[204,195,88,196,220,12,12,7,57,143]) || uuid:nil()
    print(uuid:format_value(v4),uuid:version(v4),uuid:variant(v4))
    print(uuid:format_value(v7),uuid:v7_timestamp(v7))
    print(uuid:format_urn(v7))
    print(uuid:v7_from_bytes(-1,[0,0,0,0,0,0,0,0,0,0]))
```
