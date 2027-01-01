# CSV lesen und schreiben

## Einen Datensatz lesen

```phos
import "phos_libs":format_csv as csv

def main():
    print(csv:parse_record("a,\"b,c\",\"d\"\"e\",\"f\r\ng\",h\r\n"))
    print(csv:parse_record(""))
    print(csv:parse_record("\"offen"))
    print(csv:parse_record("a\r\nb"))
```

```text
Ok(["a", "b,c", "d\"e", "f\r\ng", "h"])
Ok([""])
Err(UnclosedQuote(0))
Err(TrailingData(3))
```

## Begrenzter Mehrdatensatz-Reader

```phos
import "phos_libs":format_csv as csv

def main():
    source := "a,b\r\n\"c\r\nd\",é\n\n"
    limits := csv:CsvLimits(8,20,2,100,10)
    dialect := csv:csv_dialect()
    state := csv:csv_reader()
    print(csv:next_record(source, state!mut, dialect, limits, 2))
    print(csv:next_record(source, state!mut, dialect, limits, 2))
    print(csv:next_record(source, state!mut, dialect, limits, 2))
    print(csv:csv_read_position(state, 0))
    print(csv:read_all(source, dialect, limits, -1))
    print(csv:read_all("", dialect, limits, -1))
```

```text
Ok(Record(["a", "b"]))
Ok(Record(["c\r\nd", "é"]))
Err(WrongColumnCount(2, 1, CsvPosition { byte_offset: 16, scalar_offset: 15, line: 5, column: 1, record: 2, field: 0 }))
CsvPosition { byte_offset: 15, scalar_offset: 14, line: 4, column: 1, record: 2, field: 0 }
Ok([["a", "b"], ["c\r\nd", "é"], [""]])
Ok([])
```

## Header-Namenszuordnung

```phos
import "phos_libs":format_csv as csv

def main():
    source := "Name,name\nA,B\n"
    state := csv:csv_reader()
    dialect := csv:csv_dialect()
    limits := csv:CsvLimits(20,40,4,100,10)
    result := csv:read_header(source, state!mut, dialect, limits)
    match result!take:
        Ok(header):
            print(csv:header_index(header, "Name"))
            print(csv:header_index(header, "missing"))
            print(csv:next_header_record(source, state!mut, dialect, limits, header))
        Err(error): print(error)
```

## Begrenzter Writer

```phos
import "phos_libs":format_csv as csv

def main():
    options := csv:CsvWriteOptions(csv:csv_dialect(), csv:CsvLimits(20,100,4,200,10), csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.CrLf, csv:CsvSpreadsheetMode.Preserve, -1)
    print(csv:write_record(["a,b","x\"y",""], options))
    print(csv:write_all([[""],["A","B"]], options))
    print(csv:write_all([], options))
```

## Kommentare und typisierte Spalten

```phos
import "phos_libs":format_csv as csv

def main():
    options := csv:CsvReadOptions(csv:CsvDialect(59,34), csv:CsvLimits(32,80,2,200,4), -1, 35)
    schema := [csv:CsvColumn.Text, csv:CsvColumn.Integer]
    print(csv:read_delimited("# Quelle\nName;Wert\nÄpfel;12", options, true, schema))
    print(csv:read_delimited("Birnen;?", options, false, schema))
```

## Wiederverwendung und kurze Übertragungen

```phos
import "phos_libs":format_csv as csv
from "phos_libs":io_stream import IoErr, ReadOutcome

type Pipe all:
    data List[U8]
    offset Int
    chunk Int

def Pipe.read(self!mut, buf Slice[U8]!mut) -> Result[ReadOutcome, IoErr]:
    if self.offset == len(self.data):
        return ReadOutcome.Eof
    data Slice[U8] := self.data[0..len(self.data)]
    count := 0
    while self.offset < len(data) and count < len(buf) and count < self.chunk:
        index := self.offset
        if index in 0..len(data):
            if count in 0..len(buf):
                buf[count] = data[index]
        self.offset += 1
        count += 1
    return ReadOutcome.Data(count)

def Pipe.write(self!mut, buf Slice[U8]) -> Result[Int, IoErr]:
    count := 0
    while count < len(buf) and count < self.chunk:
        if count in 0..len(buf):
            self.data.append(buf[count])
        count += 1
    return count

def main():
    pipe := Pipe([], 0, 1)
    dialect := csv:csv_dialect()
    limits := csv:CsvLimits(8,16,2,64,3)
    write := csv:CsvWriteOptions(dialect!copy, limits!copy, csv:CsvQuoteMode.Minimal, csv:CsvLineEnding.CrLf, csv:CsvSpreadsheetMode.Preserve, 2)
    output := csv:csv_output()
    print(csv:write_stream(pipe!mut, output!mut, ["é","a,b"], write))
    print(csv:write_stream(pipe!mut, output!mut, ["kurz"], write))
    read := csv:CsvReadOptions(dialect!copy, limits!copy, 2, 0)
    input := csv:csv_input()
    buffer := csv:csv_buffer()
    print(csv:read_stream(pipe!mut, input!mut, read, buffer!mut))
    print(buffer.row.fields)
    print(csv:read_stream(pipe!mut, input!mut, read, buffer!mut))
```

```text
Ok(10)
Err(CsvWriteErr(WrongColumnCount(2, 1, 1)))
Ok(true)
["é", "a,b"]
Ok(false)
```
