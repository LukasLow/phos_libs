# Reproduzierbare Zufallsfolgen

```phos
import "phos_libs":math_random as random

def main():
    first := random:seeded(0)
    second := random:seeded(0)
    print(first.next_u64())
    print(first.next_u64())
    print(second.next_u64())
```

```text
16294208416658607535
7960286522194355700
16294208416658607535
```

## Abgeleitete Simulationen (`splitmix64-v1`)

```phos
import "phos_libs":math_random as random

def main():
    generator := random:seeded(0)
    number := generator.range_int(1, 7) || 0
    print(number)
    data List[U8] := [0, 0, 0]
    generator.fill_bytes(data!mut)
    generator.restart(0)
    print(generator.next_u64())
```

## Einen Index auswählen

```phos
import "phos_libs":math_random as random

def main():
    generator := random:seeded(0)
    colors := ["rot", "grün", "blau"]
    index := random:choice_index(generator!mut, colors) || -1
    if index in 0..len(colors):
        print(colors[index])
```

## In einer Liste mischen

```phos
import "phos_libs":math_random as random

def main() -> Result[None, random:RandomErr]:
    generator := random:seeded(0)
    colors := ["rot", "grün", "blau"]
    _ := random:shuffle(generator!mut, colors!mut)?
    print(colors)
    return None
```

## Indizes als Stichprobe ziehen

```phos
import "phos_libs":math_random as random

def main() -> Result[None, random:RandomErr]:
    generator := random:seeded(0)
    colors := ["rot", "grün", "blau"]
    indices := [-1, -1]
    _ := random:sample_indices(generator!mut, colors, indices!mut, random:SampleMode.WithoutReplacement)?
    print(indices)
    return None
```

## Einen gewichteten Index ziehen

```phos
import "phos_libs":math_random as random

def main():
    generator := random:seeded(0)
    weights List[U64] := [0, 1, 3]
    index := random:weighted_choice_index(generator!mut, weights) || -1
    print(index)
```

## Ein Standardnormalpaar ziehen

```phos
import "phos_libs":math_random as random

def main() -> Result[None, Str]:
    generator := random:seeded(42)
    pair := random:standard_normal_pair(generator!mut)?
    print(pair.first, pair.second)
    return None
```

## Ein konfigurierbares Normalpaar ziehen

```phos
import "phos_libs":math_random as random

def main() -> Result[None, Str]:
    generator := random:seeded(42)
    pair := random:normal_pair(generator!mut, 10.0, 2.0)?
    print(pair.first, pair.second)
    return None
```

## Einen geklonten Wert ziehen

```phos
import "phos_libs":math_random as random

def main():
    generator := random:seeded(42)
    names := ["rot", "grün", "blau"]
    value := random:choice_value(generator!mut, names[1..2]) || ""
    print(value)
```

## Eigene geklonte Wertstichproben ziehen

```phos
import "phos_libs":math_random as random

def main() -> Result[None, random:RandomErr]:
    generator := random:seeded(0)
    colors := ["rot", "grün", "blau"]
    values := random:sample_values(generator!mut, colors, 2, random:SampleMode.WithoutReplacement)?
    print(values)
    return None
```

## Gewichtete Indexstichproben mit Zurücklegen

```phos
import "phos_libs":math_random as random

def main() -> Result[None, random:RandomErr]:
    generator := random:seeded(0)
    weights List[U64] := [0, 1, 0]
    output := [-1, -1]
    _ := random:weighted_sample_indices_with_replacement(generator!mut, weights, output!mut)?
    print(output)
    return None
```

## Gewichtete Indexstichproben ohne Zurücklegen

```phos
import "phos_libs":math_random as random

def main() -> Result[None, random:RandomErr]:
    generator := random:seeded(0)
    weights List[U64] := [0, 1, 0, 1]
    output := [-1, -1]
    _ := random:weighted_sample_indices_without_replacement(generator!mut, weights, output!mut)?
    print(output)
    return None
```
