# Pfadkomponenten

## Kurzformen für Dateinamen

```phos
import "phos_libs":fs_path as path

def main():
    print(path:file_name("/tmp/archive.tar.gz/"))
    print(path:extension("/tmp/archive.tar.gz/"))
    print(path:extension(".env"))
    print(path:extension("file."))
    print(path:file_name("/"))
```

```text
Some("archive.tar.gz")
Some("gz")
None
Some("")
None
```

## Explizite Pfadsyntax (Alpha, Schritt 1)

```phos
import "phos_libs":fs_path as path

def describe() -> Result[Bool, path:PathErr]:
    relative := path:lexical_parse("C:dir\\archive.tar.gz", path:PathFlavor.Windows)?
    print(relative.root, relative.components, relative.trailing_separator)
    print(path:lexical_is_absolute(relative), path:lexical_basename(relative))
    print(path:lexical_stem(relative), path:lexical_extension(relative))
    print(path:lexical_parent(relative))
    unc := path:lexical_parse("//host/share/dir/", path:PathFlavor.Windows)?
    print(unc.root, unc.components, unc.trailing_separator)
    print(path:lexical_is_absolute(unc))
    return true

def main():
    print(describe())
```

## Rein lexikalische Transformationen (Alpha, Schritt 1b)

```phos
import "phos_libs":fs_path as path

def describe() -> Result[Bool, path:PathErr]:
    clean := path:lexical_normalize("C:/a/./b/../c/", path:PathFlavor.Windows)?
    print(path:lexical_render(clean))
    route := path:lexical_relative_to("C:/base/target", "c:/base/other", path:PathFlavor.Windows)?
    print(path:lexical_render(route))
    extended := path:lexical_with_extension("archive.tar.gz", path:PathFlavor.Posix, None)?
    print(path:lexical_render(extended))
    print(path:lexical_normalize("/../a", path:PathFlavor.Posix))
    print(path:lexical_join("C:/base", "D:other", path:PathFlavor.Windows))
    return true

def main():
    print(describe())
```

## Komponentenpräfix und restriktive relative Form (Alpha, Schritt 2)

```phos
import "phos_libs":fs_path as path

def describe() -> Result[Bool, path:PathErr]:
    print(path:lexical_starts_with("/a/b", "/a", path:PathFlavor.Posix))
    print(path:lexical_starts_with("/ab", "/a", path:PathFlavor.Posix))
    suffix := path:lexical_strip_prefix("C:/base/child/", "c:/base", path:PathFlavor.Windows)?
    print(path:lexical_render(suffix))
    print(path:lexical_safe_relative("a/../b", path:PathFlavor.Posix))
    print(path:lexical_safe_relative("NUL.txt", path:PathFlavor.Windows))
    safe := path:lexical_safe_relative("photos/2026", path:PathFlavor.Posix)?
    print(path:lexical_render(safe))
    return true

def main():
    print(describe())
```

## Arbeitsverzeichnis, gemeinsame Pfade und Namen (Alpha)

```phos
import "phos_libs":fs_path as path

def describe() -> Result[Bool, path:PathErr]:
    here := path:lexical_absolute("c:../src", "C:/work/build", path:PathFlavor.Windows)?
    print(path:lexical_render(here))
    shared := path:lexical_common("/a/b", "/a/beta", path:PathFlavor.Posix)?
    print(path:lexical_render(shared))
    print(path:lexical_valid_name("NUL.txt", path:PathFlavor.Windows))
    print(path:lexical_absolute("D:logs", "C:/work", path:PathFlavor.Windows))
    return true

def main():
    print(describe())
```

## Home und Variablen (Alpha)

```phos
import "phos_libs":fs_path as path

def lookup(key Str) -> Str?:
    if key == "USER":
        return "Mira"
    return None

def describe() -> Result[Bool, path:PathErr]:
    value := path:expand_variables("~/$USER/docs", lookup, path:MissingVariable.Reject)?
    expanded := path:lexical_expand_home(value, "/home", path:PathFlavor.Posix)?
    print(path:lexical_render(expanded))
    print(path:expand_variables("$UNKNOWN", lookup, path:MissingVariable.Reject))
    return true

def main():
    print(describe())
```

## Native Pfaddaten (Alpha)

```phos
import "phos_libs":fs_path as path

def preserve() -> Result[path:NativeUnits, path:PathErr]:
    raw List[U8] := [47, 255]
    native := path:from_native(path:NativeUnits.Unix(raw!take))?
    return path:to_native(native!take)

def main():
    print(preserve())
    wide List[U16] := [55296, 0]
    print(path:from_native(path:NativeUnits.Windows(wide!take)))
```
