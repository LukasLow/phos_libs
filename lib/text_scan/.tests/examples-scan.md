# Text-Cursor mit Quellpositionen

```phos
import "phos_libs":text_scan as scan

def main():
    source := scan:cursor("ä\r\n😀")
    print(scan:cursor_position(source))
    print(scan:cursor_peek(source))
    for _index in 0..4:
        print(scan:cursor_read(source!mut))
    print(scan:cursor_position(source))
    print(scan:cursor_peek(source))
    print(scan:cursor_read(source!mut))
```

## UTF-8-Quelle ohne Vollkopie (Alpha)

```phos
import "phos_libs":text_scan as scan

def main():
    source := "ä\r\n😀"
    state := scan:utf8_cursor()
    origin := scan:utf8_mark(state)
    print(scan:utf8_peek(source, state))
    print(scan:utf8_consume_if(source, state!mut, 228))
    print(scan:utf8_starts_with(source, state, "\r\n"))
    print(scan:utf8_advance(source, state!mut, 2))
    print(scan:utf8_position(state))
    span := scan:utf8_span(source, state, origin) || scan:Utf8Span(0,0)
    print(span, scan:utf8_copy_span(source, span))
    print(scan:utf8_reset(source, state!mut, origin))
    print(scan:utf8_position(state))
```

## Begrenzte Token und Zeilen

```phos
import "phos_libs":text_scan as scan

def non_ascii(point U32) -> Bool:
    return point >= 128

def main():
    source := "ä😀\r\n\n123 x\r"
    state := scan:utf8_cursor()
    print(scan:utf8_take_while(source, state!mut, non_ascii, 3))
    print(scan:utf8_position(state))
    print(scan:utf8_take_line(source, state!mut, 6))
    print(scan:utf8_take_line(source, state!mut, 0))
    print(scan:utf8_take_while(source, state!mut, scan:utf8_ascii_digit, 3))
    print(scan:utf8_skip_whitespace(source, state!mut, 1))
    print(scan:utf8_take_line(source, state!mut, 2))
    print(scan:utf8_take_line(source, state!mut, 0))
```

```text
Err(LimitExceeded(Position { byte_offset: 2, line: 1, column: 2 }, 3))
Position { byte_offset: 0, line: 1, column: 1 }
Ok(Line(Utf8Span { begin: 0, end: 6 }, CrLf))
Ok(Line(Utf8Span { begin: 8, end: 8 }, Lf))
Ok(Utf8Span { begin: 9, end: 12 })
Ok(1)
Ok(Line(Utf8Span { begin: 13, end: 15 }, Unterminated))
Ok(EndOfInput)
```

## Inkrementelle geliehene Rohbytes

```phos
import "phos_libs":text_scan as scan

def main() -> Result[None, scan:Utf8ChunkErr]:
    cursor := scan:utf8_chunk_cursor(4)?
    print(scan:utf8_chunk_next(cursor!mut,[195],false))
    print(scan:utf8_chunk_next(cursor!mut,[169],true))
    print(scan:utf8_chunk_next(cursor!mut,[],true))
    lines := scan:utf8_chunk_line_cursor(4,0)?
    print(scan:utf8_chunk_take_line(lines!mut,[13],false))
    print(scan:utf8_chunk_take_line(lines!mut,[10],true))
    print(scan:utf8_chunk_take_line(lines!mut,[],true))
    return None
```

## Fehlerstellen anzeigen und Ausschnitte vergleichen

```phos
import "phos_libs":text_scan as scan

def main():
    source := "x\r\nä😀!"
    position := scan:Position(5,2,2)
    print(scan:utf8_error_context(source, position, 5))
    print(scan:utf8_error_context(source, position, 3))
    print(scan:utf8_span_equals(source, scan:Utf8Span(5,9), "😀"))
    print(scan:utf8_span_equals(source, scan:Utf8Span(6,9), "😀"))
```
