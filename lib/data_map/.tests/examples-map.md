# map · Symbole und Dateistände

```phos
import "phos_libs":data_map as map

def main():
    symbols Map[Str, Int] := {"src/main.phos": 2}
    path := "src/main.phos"
    previous := map:put(symbols!mut, path!copy, 3) || -1
    current := map:remove(symbols!mut, path) || -1
    missing := map:remove(symbols!mut, path) || -1
    print(previous, current, missing)
    print(path, map:len(symbols))
```

## Besitz und Konflikte

## Reihenfolge und Speicher

## Überlagerungen und feste Tabellen
