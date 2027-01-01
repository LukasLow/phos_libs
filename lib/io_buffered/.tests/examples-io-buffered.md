# Begrenzte Zeilen aus einem Reader

```phos
from "phos_libs":io_stream import IoErr, ReadOutcome
from "phos_libs":io_buffered import line_buffer, read_line

type Source all:
    data List[U8]
    offset Int
    chunk Int

def Source.read(self!mut, buf Slice[U8]!mut) -> Result[ReadOutcome, IoErr]:
    if self.offset == len(self.data):
        return ReadOutcome.Eof
    data Slice[U8] := self.data[0..len(self.data)]
    count := 0
    while count < len(buf) and count < self.chunk and self.offset < len(self.data):
        pos := self.offset
        if pos in 0..len(data):
            item := data[pos]
            if count in 0..len(buf):
                buf[count] = item
        count += 1
        self.offset += 1
    return ReadOutcome.Data(count)

def main():
    source := Source([65, 13, 10, 66, 67, 10], 0, 2)
    state := line_buffer()
    print(read_line(source!mut, state!mut, 1))
    print(read_line(source!mut, state!mut, 1))
```
