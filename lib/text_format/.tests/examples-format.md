# Text und Zahlen formatieren

```phos
import "phos_libs":text_format as format

def main():
    print(format:pad_left("ä😀", 4))
    print(format:pad_right("ä😀", 4))
    print(format:pad_left("", 2))
    print(format:pad_right("abc", 1))
    print(format:pad_left("abc", -1))
```

## Ausgabe-Bytebudget

```phos
import "phos_libs":text_format as format
import "phos_libs":text_string as text

def fits_padding_budget(value Str, width Int, budget Int) -> Bool:
    if width < 0 or budget < 0:
        return false
    input_bytes := text:byte_len(value)
    if input_bytes > budget:
        return false
    scalar_count := len(value)
    if width <= scalar_count:
        return true
    return width - scalar_count <= budget - input_bytes

def main():
    value := "ä😀"
    if fits_padding_budget(value, 4, 8):
        print(format:pad_left(value, 4))
        print(format:pad_right(value, 4))
    print(fits_padding_budget(value, 4, 7))
    print(fits_padding_budget("abc", 1, 2))
    print(fits_padding_budget("abc", 1, 3))
    print(fits_padding_budget("", 0, 0))
    print(fits_padding_budget("", 1, 0))
    print(fits_padding_budget("", -1, 8))
    print(fits_padding_budget("", 0, -1))
    print(fits_padding_budget("😀", 9223372036854775807, 65536))
```

## Skalare Präzision, Füllzeichen und Ausrichtung

```phos
import "phos_libs":text_format as format

def main():
    print(format:format_text("é𐐀", 4, format:TextPrecision.Limit(1), format:TextAlignment.Center, 128512, 14))
    print(format:format_text("é𐐀", 4, format:TextPrecision.Limit(1), format:TextAlignment.Center, 128512, 13))
    print(format:format_text("ab", 3, format:TextPrecision.Unlimited, format:TextAlignment.Center, 42, 3))
    print(format:format_text("é", 0, format:TextPrecision.Limit(1), format:TextAlignment.Left, 32, 1))
```

## Ganze Zahlen

```phos
import "phos_libs":text_format as format

def main():
    print(format:format_integer(-42, format:IntegerBase.HexLower, true, format:IntegerSign.Always, 9, 0, true, 9))
    print(format:format_integer(42, format:IntegerBase.Octal, true, format:IntegerSign.Always, 9, 3, false, 9))
    print(format:format_integer(0, format:IntegerBase.Decimal, true, format:IntegerSign.NegativeOnly, 0, 0, false, 1))
    print(format:format_integer(-42, format:IntegerBase.HexLower, true, format:IntegerSign.Always, 9, 0, true, 8))
```

## Ganze Grapheme erhalten

```phos
import "phos_libs":text_format as format

def main():
    print(format:format_graphemes("🇩🇪Berlin", 3, 1, format:TextAlignment.Center, 46, 10))
    print(format:format_graphemes("🇩🇪Berlin", 3, 1, format:TextAlignment.Center, 46, 9))
```

## Dezimaldarstellung und Debug-Ausgabe

```phos
import "phos_libs":text_format as format

def main():
    print(format:format_float(-0.0, format:FloatStyle.Short, 2))
    print(format:format_float(12.25, format:FloatStyle.Fixed(1), 4))
    print(format:format_float(125.0, format:FloatStyle.Scientific(2), 6))
    print(format:format_bool(false, 5))
    print(format:quote("\n", 3))
```

## An einen Writer ausgeben

```phos
import "phos_libs":text_format as format
from "phos_libs":io_stream import IoErr

type Counter all:
    received Int

def Counter.write(self!mut, data Slice[U8]) -> Result[Int, IoErr]:
    count := len(data)
    if count > 2:
        count = 2
    self.received += count
    return count

def main():
    sink := Counter(0)
    result := format:format_float(12.375, format:FloatStyle.Fixed(2), 5)
    match result!take:
        Ok(field):
            print(format:write(sink!mut, field!take, 5), sink.received)
        Err(cause):
            print(cause)
    print(format:write(sink!mut, "12.38", 4), sink.received)
```
