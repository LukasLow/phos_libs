# TOML: striktes, flaches String-Teilformat (Alpha)

```phos
import "phos_libs":format_toml as toml

def main() -> Result[None,toml:TomlErr]:
    rows := toml:parse_strings("name = \"Hallo # Welt\" # Kommentar\n", 128, 8)?
    for row in rows:
        print(row.key, row.raw_value, row.key_offset, row.value_offset, row.line)
    print(toml:parse_strings("a='x'\r\na='y'", 128, 8))
    return Ok(None)
```

```text
name "Hallo # Welt" 0 7 1
Err(DuplicateKey(7, 2))
```
