# Dateien im Programm mitführen

```phos
import "phos_libs":code_embed as embed
from "phos_libs":code_embed import EmbedErr

def main() -> Result[None, EmbedErr]:
    help := embed:resource("de/hilfe", @embed("hilfe.txt"), "text/plain")
    files := embed:filesystem([help!take])?
    print(embed:assets(files))
    print(embed:read_range(files, "de/hilfe", 0, 3))
    print(embed:read(files, "../hilfe"))
    return None
```

```text
["de/hilfe"]
Ok([72, 97, 108])
Err(InvalidName)
```

## Welche Dateien enthält das Programm?

```phos
    index := embed:open(files, "de/hilfe")?
    entries := files.value!read
    if index in 0..len(entries):
        raw Slice[U8] := entries[index].raw()
        print(raw)
```

## Namen und Fehler

## Eine Sammlung ausgeben
