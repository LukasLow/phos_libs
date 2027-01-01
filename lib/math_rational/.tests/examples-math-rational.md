# Exakte Brüche mit math:rational

```phos
import "phos_libs":math_rational as rat

def portion() -> Result[Int, rat:RationalErr]:
    third := rat:ratio(-2, -6)?
    sixth := rat:ratio(1, 6)?
    half := rat:add(third, sixth)?
    print(f"{half.numerator}/{half.denominator}")
    return rat:to_int(half)?

def main():
    print(portion())
    print(rat:ratio(1, 0))
```
