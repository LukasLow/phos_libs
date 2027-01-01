# Raw-DEFLATE komprimieren und begrenzt entpacken

## Strikt gespeicherte Blöcke lesen

```phos
import "phos_libs":archive_compression as compression

def main():
    data List[U8] := [1, 3, 0, 252, 255, 65, 66, 67]
    print(compression:decode_stored(data, 3))
    print(compression:decode_stored(data, 2))
```

## Begrenztes Stored- und Fixed-Huffman-Subset

```phos
from "phos_libs":archive_compression import decode_stored_fixed

def main():
    data List[U8] := [203, 72, 205, 201, 201, 87, 200, 64, 144, 138, 0]
    print(decode_stored_fixed(data, 18, 11, 106))
    print(decode_stored_fixed(data, 17, 11, 106))
```

## Vollständiger begrenzter Raw-DEFLATE-Strom

```phos
from "phos_libs":archive_compression import decode_deflate

def main():
    empty List[U8] := [3,0]
    print(decode_deflate(empty, 0, 2, 16))
    print(decode_deflate(empty, 0, 2, 15))
```

## Raw-DEFLATE-Präfix mit verbrauchten Bytes

```phos
from "phos_libs":archive_compression import decode_deflate_prefix, RawDeflateErr

def main() -> Result[None, RawDeflateErr]:
    data List[U8] := [3,252,222,173]
    decoded := decode_deflate_prefix(data, 0, 2, 16)?
    print(decoded.output)
    print(decoded.consumed)
    print(data[decoded.consumed..len(data)])
    return None
```

## Inkrementeller Raw-DEFLATE-Stored-Writer

```phos
import "phos_libs":archive_compression as compression

def main() -> Result[None, compression:StoredWriterErr]:
    writer := compression:stored_writer(3, 13)?
    data List[U8] := [65, 66, 67]
    buffer List[U8] := [0, 0, 0, 0, 0, 0, 0, 0]
    print(compression:stored_writer_update(writer!mut, data, buffer!mut))
    print(buffer)
    print(compression:stored_writer_finish(writer!mut, buffer!mut))
    print(buffer[0..5])
    return None
```

## Komprimieren und begrenzen

```phos
import "phos_libs":archive_compression as compression

def main() -> Result[None, compression:EncodeErr]:
    data List[U8] := [65, 66, 67, 65, 66, 67]
    raw := compression:encode_deflate(data, compression:auto_level, 64, 100000, [])?
    print(compression:decode_deflate(raw, 6, len(raw), 10000))
    print(compression:encode_deflate(data, compression:auto_level, len(raw) - 1, 100000, []))
    return None
```

## Reader mit Ringfenster

```phos
import "phos_libs":archive_compression as compression

def main() -> Result[None, compression:RawDeflateErr]:
    data List[U8] := [1, 3, 0, 252, 255, 65, 66, 67, 222]
    reader := compression:deflate_reader(3, 8, 100, [])?
    dest List[U8] := [0, 0]
    pos := 0
    while not reader.done:
        compression:reader_update(reader!mut, data[pos..len(data)], dest[0..2]!mut, true)?
        print(dest[0..reader.written])
        pos += reader.consumed
    print(data[pos..len(data)])
    return None
```

## Gepufferter Writer

```phos
import "phos_libs":archive_compression as compression

def main() -> Result[None, compression:EncodeErr]:
    writer := compression:deflate_writer(compression:fixed_level, 3, 64, 100000, [])?
    data List[U8] := [65, 66, 67]
    buf List[U8] := [0, 0, 0, 0]
    raw List[U8] := []
    compression:writer_update(writer!mut, data, buf[0..4]!mut)?
    print(writer.consumed)
    while not writer.done:
        compression:writer_finish(writer!mut, buf[0..4]!mut)?
        for index in 0..writer.written:
            if index in 0..len(buf):
                raw.append(buf[index])
    print(compression:decode_deflate(raw, 3, len(raw), 100))
    return None
```
