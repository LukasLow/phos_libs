# UUencode für einzelne Zeilen

```phos
import "phos_libs":codec_uuencode as uuencode

def main():
    print(uuencode:alphabet)
    data List[U8] := [67, 97, 116]
    line := uuencode:encode_line(data) || ""
    print(line == "#0V%T\n")
    print(uuencode:decode_line(line))
    print(uuencode:decode_line("!` ` "))
    print(uuencode:decode_line("! !  "))
```
