# Sequenzen vergleichen

```phos
import "phos_libs":text_diff as diff
import "phos_libs":text_string as text

def main():
    before := text:code_points("Türm")
    after := text:code_points("Turm")
    score := diff:similarity(before, after) || -1.0
    print(score)
    print(diff:close_matches("cat", ["cut", "cat", "dog"], 2, 0.6))
    print(diff:unified("alt", "neu", -1))
    patch := diff:unified("oben\nrot\n", "oben\nblau\n", 1) || ""
    print(patch)
```

```text
0.75
Ok(["cat", "cut"])
Err(InvalidContext)
--- a
+++ b
@@ -1,2 +1,2 @@
 oben
-rot
+blau
```

## Welche Elemente stimmen überein?

## Änderungen ausgeben

## Wie ähnlich sind zwei Folgen?

## Grenzen
