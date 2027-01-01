use super::cli_project::Project;

// Independent reference writer for RFC 1951 bit order, not a compressor.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    used: u8,
}

impl Bits {
    fn bit(&mut self, bit: u16) {
        if self.used == 0 {
            self.bytes.push(0);
        }
        *self.bytes.last_mut().unwrap() |= (bit as u8 & 1) << self.used;
        self.used = (self.used + 1) % 8;
    }

    fn little(&mut self, value: u16, count: u8) {
        for index in 0..count {
            self.bit(value >> index);
        }
    }

    fn huffman(&mut self, value: u16, count: u8) {
        for index in (0..count).rev() {
            self.bit(value >> index);
        }
    }

    fn fixed(&mut self, last: bool) {
        self.little(u16::from(last), 1);
        self.little(1, 2);
    }

    fn symbol(&mut self, symbol: u16) {
        let (code, width) = match symbol {
            0..=143 => (48 + symbol, 8),
            144..=255 => (400 + symbol - 144, 9),
            256..=279 => (symbol - 256, 7),
            280..=287 => (192 + symbol - 280, 8),
            _ => panic!("test symbol out of range"),
        };
        self.huffman(code, width);
    }

    fn stored(&mut self, payload: &[u8], last: bool) {
        self.little(u16::from(last), 1);
        self.little(0, 2);
        self.used = 0;
        let count = u16::try_from(payload.len()).unwrap();
        self.bytes.extend(count.to_le_bytes());
        self.bytes.extend((!count).to_le_bytes());
        self.bytes.extend(payload);
    }
}

#[test]
fn compression_fixed_all_codes_and_cross_block_history() {
    let project = Project::new("compression-fixed");
    let mut stream = Bits::default();
    let mut expected = Vec::new();
    stream.fixed(false);
    for value in 0..=255_u16 {
        stream.symbol(value);
        expected.push(value as u8);
    }
    stream.symbol(256);
    // Stored block begins mid-byte after fixed end symbol.
    let history: Vec<u8> = (0..32_768_u32).map(|i| (i * 41) as u8).collect();
    stream.stored(&history, false);
    expected.extend(history);
    stream.fixed(false);
    // All valid literal/length and distance codes; use an independent table
    // of RFC bases and extra widths, choose last value of each range.
    let lengths = [
        3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115,
        131, 163, 195, 227, 258,
    ];
    let length_extra = [
        0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
    ];
    let distances = [
        1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
        2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
    ];
    let distance_extra = [
        0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12,
        13, 13,
    ];
    for index in 0..30 {
        let li = index % lengths.len();
        let mut le = (1_u16 << length_extra[li]) - 1;
        if li == 27 {
            le -= 1;
        } // canonical range ends at 257
        let de = (1_u16 << distance_extra[index]) - 1;
        stream.symbol((257 + li) as u16);
        stream.little(le, length_extra[li]);
        stream.huffman(index as u16, 5);
        stream.little(de, distance_extra[index]);
        let length = lengths[li] + usize::from(le);
        let distance = distances[index] + usize::from(de);
        for _ in 0..length {
            expected.push(expected[expected.len() - distance]);
        }
    }
    // Explicit overlapping match length 258 at distance 1.
    stream.symbol(285);
    stream.huffman(0, 5);
    for _ in 0..258 {
        expected.push(*expected.last().unwrap());
    }
    // A long periodic run, then a different seed. Neither a literal nor
    // a stored block may leave the preceding period eligible for reuse.
    for (index, seed) in [b"abc", b"XYZ", b"123"].iter().enumerate() {
        if index == 2 {
            stream.symbol(256);
            stream.stored(*seed, false);
            stream.fixed(true);
        } else {
            for &value in *seed {
                stream.symbol(u16::from(value));
            }
        }
        expected.extend_from_slice(*seed);
        for _ in 0..50 {
            stream.symbol(285);
            stream.huffman(2, 5); // distance 3, followed by a nonintegral period
            for _ in 0..258 {
                expected.push(expected[expected.len() - 3]);
            }
            stream.symbol(284);
            stream.little(30, 5);
            stream.huffman(2, 5);
            for _ in 0..257 {
                expected.push(expected[expected.len() - 3]);
            }
        }
    }
    stream.symbol(256);
    std::fs::write(project.0.join("stream.bin"), &stream.bytes).unwrap();
    std::fs::write(project.0.join("expected.bin"), &expected).unwrap();
    project.write(
        "main.phos",
        r#"from "phos_libs":archive_compression import decode_stored_fixed, deflate_reader, reader_update, RawDeflateErr

def check_stream(data Slice[U8], expected Slice[U8], cap Int) -> Result[Bool, RawDeflateErr]:
    state := deflate_reader(len(expected), len(data), 1000000, [])?
    dest List[U8] := []
    for _index in 0..cap + 1:
        dest.append(165)
    pos := 0
    size := 0
    while not state.done:
        end := pos + 31
        if end > len(data):
            end = len(data)
        reader_update(state!mut, data[pos..end], dest[0..cap]!mut, end == len(data))?
        if state.consumed + state.written == 0:
            return false
        if dest[0..state.written] != expected[size..size + state.written]:
            return false
        pos += state.consumed
        size += state.written
    if cap in 0..len(dest):
        return dest[cap] == 165 and pos == len(data) and size == len(expected) and len(state.window) == 32768
    return false

def main():
    data := @embed("stream.bin")
    expected := @embed("expected.bin")
    limit := len(expected)
    size := len(data)
    work := size * 8 + limit
    result := decode_stored_fixed(data, limit, size, work) || []
    print(result == expected)
    print(check_stream(data, expected, 1))
    print(check_stream(data, expected, 258))
    print(check_stream(data, expected, 1024))
    print(decode_stored_fixed(data, limit - 1, size, work))
    print(decode_stored_fixed(data, limit, size - 1, work))
    print(decode_stored_fixed(data, limit, size, work - 1))
    # Go flate and zlib accept length code 284 + extra=31 as alias of 285.
    alias := decode_stored_fixed([115, 28, 249, 0, 0], 259, 5, 299) || []
    print(len(alias))
    index := 258
    if index in 0..len(alias):
        print(alias[index])
"#,
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "true\nOk(true)\nOk(true)\nOk(true)\nErr(CompressionErr(OutputLimitExceeded))\nErr(InputLimitExceeded)\nErr(WorkLimitExceeded)\n259\n65\n"
        );
    }
}

#[test]
fn compression_fixed_malformed_and_empty_budget() {
    let project = Project::new("compression-fixed-errors");
    let mut cases = vec![
        (vec![3, 0], 0, 2, 16, "Ok([])"),
        (vec![3, 0], 0, 2, 15, "Err(WorkLimitExceeded)"),
        (vec![3, 0], 0, 1, 16, "Err(InputLimitExceeded)"),
        (vec![3, 0], -1, 2, 16, "Err(CompressionErr(InvalidLimit))"),
        (vec![3, 0, 0], 0, 3, 24, "Err(CompressionErr(TrailingData))"),
        (
            vec![5, 0],
            100,
            2,
            100,
            "Err(CompressionErr(UnsupportedBlockType))",
        ),
        (
            vec![7, 0],
            100,
            2,
            100,
            "Err(CompressionErr(UnsupportedBlockType))",
        ),
        (vec![1, 0, 0, 255, 255], 0, 5, 40, "Ok([])"),
        (
            vec![1, 0, 0, 255, 254],
            0,
            5,
            40,
            "Err(CompressionErr(InvalidLengthComplement))",
        ),
    ];
    let raw = [203, 72, 205, 201, 201, 87, 200, 64, 144, 138, 0];
    for shortened in 0..raw.len() {
        cases.push((
            raw[..shortened].to_vec(),
            18,
            100,
            1000,
            "Err(CompressionErr(Truncated))",
        ));
    }
    for code in [286, 287] {
        let mut bits = Bits::default();
        bits.fixed(true);
        bits.symbol(code);
        cases.push((bits.bytes, 100, 100, 100, "Err(InvalidSymbol)"));
    }
    for code in [0, 30, 31] {
        let mut bits = Bits::default();
        bits.fixed(true);
        bits.symbol(257);
        bits.huffman(code, 5);
        cases.push((bits.bytes, 100, 100, 100, "Err(InvalidDistance)"));
    }
    let mut src =
        String::from("from \"phos_libs\":archive_compression import decode_stored_fixed\ndef main():\n");
    let mut expected = String::new();
    for (data, out, input, work, value) in cases {
        use std::fmt::Write;
        writeln!(
            src,
            "    print(decode_stored_fixed({data:?}, {out}, {input}, {work}))"
        )
        .unwrap();
        writeln!(expected, "{value}").unwrap();
    }
    project.write("main.phos", &src);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}
