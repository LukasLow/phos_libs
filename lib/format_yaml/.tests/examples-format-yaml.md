# format:yaml

```phos
import "phos_libs":format_yaml as yaml

def main():
    source := "space:\n  - api\n  - 42\n---\ntrue"
    docs := yaml:parse(source, yaml:Schema.Json) || []
    print(len(docs))
    output := yaml:encode(docs) || "error"
    print(output)
    print(yaml:parse("id: 1\nid: 2", yaml:Schema.Json))
```

## Datenmodell und Skalarregeln

## Unterstützter Umfang in Alpha

## Grenzen und Fehler
