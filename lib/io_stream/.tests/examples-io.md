# Bytefolgen lesen

```phos
from "phos_libs":io_stream import IoErr, ReadOutcome

type Source all:
    done Bool

def Source.read(self!mut, buf Slice[U8]!mut) -> Result[ReadOutcome, IoErr]:
    if self.done:
        return ReadOutcome.Eof
    pos := 0
    if pos in 0..len(buf):
        buf[pos] = 65
        self.done = true
        return ReadOutcome.Data(1)
    return Err(IoErr.UnexpectedEof)

def pull[Reader](source Reader!mut, buf Slice[U8]!mut) -> Result[ReadOutcome, IoErr]:
    return source.read(buf!mut)?

def main():
    source := Source(false)
    buf List[U8] := [0]
    print(pull(source!mut, buf[0..1]!mut))
    print(buf)
    print(pull(source!mut, buf[0..1]!mut))
```
