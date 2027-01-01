# ASCII85, Base85 und Z85

```phos
import "phos_libs":codec_base85 as base85

def main():
    data List[U8] := [134, 79, 210, 111, 181, 89, 247, 91]
    encoded := base85:encode(data, base85:Variant.ZeroMq85) || "Fehler"
    print(encoded)
    short := base85:encode(data[0..3], base85:Variant.ZeroMq85) || "Längenfehler"
    print(short)
    zeros := base85:encode([0, 0, 0, 0], base85:Variant.Ascii85) || "Fehler"
    print(zeros)
    decoded := base85:decode("<~z~>", base85:Variant.Ascii85) || []
    print(decoded)
    tail := base85:encode([102], base85:Variant.Base85) || "Fehler"
    print(tail)
    print(base85:validate("~~~~~", base85:Variant.Base85))
```

## Varianten

## Fehler
