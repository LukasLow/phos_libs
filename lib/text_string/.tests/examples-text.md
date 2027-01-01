# Text, Bytes und Kommandozeile

```phos
import "phos_libs":text_string as text
import "phos_libs":prim_byte as byte

def main():
    value := "é"
    print(text:byte_len(value), text:code_point_count(value), text:grapheme_count(value))
    data List[U8] := [0, 255]
    print(byte:read_u16_be(data, 0))
```

## UTF-8 und Unicode

## Suchen und Ersetzen

## Binärformate

## Puffer, Sichten und Cursor

## Kommandozeile

## Typisierte UTF-8-Fehler
