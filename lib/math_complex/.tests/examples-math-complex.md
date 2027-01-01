# Komplexe Zahlen mit math:complex

```phos
import "phos_libs":math_complex as c
from "phos_libs":math_complex import Complex

def example() -> Result[Bool, Str]:
    value := Complex(3.0, 4.0)
    coordinates := c:polar(value)?
    print(coordinates.radius)
    upper := c:sqrt(Complex(-4.0, 0.0))?
    lower := c:sqrt(Complex(-4.0, -0.0))?
    print(upper.imaginary, lower.imaginary)
    quotient := c:div(value, Complex(0.0, 0.0))
    match quotient!take:
        Err(reason):
            print(reason)
            return true
        Ok(_unexpected):
            return false

def main():
    success := example() || false
    print(success)
```

```text
5
2 -2
Division durch Null
true
```

## Koordinaten und Rechnen

## Hauptwerte
