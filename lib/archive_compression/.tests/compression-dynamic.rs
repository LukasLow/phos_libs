use super::cli_project::Project;
use std::fmt::Write;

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

    fn dynamic(&mut self, last: bool, hlit: u16, hdist: u16) {
        self.little(u16::from(last), 1);
        self.little(2, 2);
        self.little(hlit - 257, 5);
        self.little(hdist - 1, 5);
        self.little(15, 4); // 19 code-length widths; no implicit ordering.
        let order = [
            16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
        ];
        for symbol in order {
            let width = if [0, 1, 2, 3, 15, 16, 17, 18].contains(&symbol) {
                3
            } else {
                0
            };
            self.little(width, 3);
        }
    }

    fn length_symbol(&mut self, symbol: u16) {
        let rank = [0, 1, 2, 3, 15, 16, 17, 18]
            .iter()
            .position(|v| *v == symbol)
            .unwrap();
        self.huffman(rank as u16, 3);
    }

    fn zeros(&mut self, mut count: usize) {
        while count >= 11 {
            let repeat = count.min(138);
            self.length_symbol(18);
            self.little((repeat - 11) as u16, 7);
            count -= repeat;
        }
        if count >= 3 {
            self.length_symbol(17);
            self.little((count - 3) as u16, 3);
        } else {
            for _ in 0..count {
                self.length_symbol(0);
            }
        }
    }

    fn lengths(&mut self, lengths: &[u16]) {
        let mut i = 0;
        while i < lengths.len() {
            if lengths[i] == 0 {
                let start = i;
                while i < lengths.len() && lengths[i] == 0 {
                    i += 1;
                }
                self.zeros(i - start);
            } else {
                let symbol = lengths[i];
                i += 1;
                self.length_symbol(symbol);
                let mut repeat = 0;
                while i < lengths.len() && lengths[i] == symbol && repeat < 6 {
                    i += 1;
                    repeat += 1;
                }
                if repeat >= 3 {
                    self.length_symbol(16);
                    self.little((repeat - 3) as u16, 2);
                } else {
                    for _ in 0..repeat {
                        self.length_symbol(symbol);
                    }
                }
            }
        }
    }

    fn stored(&mut self, last: bool, payload: &[u8]) {
        self.little(u16::from(last), 1);
        self.little(0, 2);
        self.used = 0;
        let n = u16::try_from(payload.len()).unwrap();
        self.bytes.extend(n.to_le_bytes());
        self.bytes.extend((!n).to_le_bytes());
        self.bytes.extend(payload);
    }
}

fn singleton() -> Vec<u8> {
    let mut bits = Bits::default();
    bits.dynamic(true, 257, 1);
    let mut lengths = vec![0; 258];
    lengths[256] = 1; // EOB is sole literal symbol; distance tree empty.
    bits.lengths(&lengths);
    bits.huffman(0, 1);
    bits.bytes
}

#[test]
fn compression_dynamic_valid_degenerate_and_overlap() {
    let mut literal_only = Bits::default();
    literal_only.dynamic(true, 257, 1);
    let mut lengths = vec![0; 258];
    lengths[65] = 1;
    lengths[256] = 1;
    literal_only.lengths(&lengths);
    literal_only.huffman(0, 1);
    literal_only.huffman(1, 1);
    let mut overlap = Bits::default();
    overlap.dynamic(false, 258, 1);
    let mut lengths = vec![0; 259];
    lengths[65] = 1;
    lengths[256] = 2;
    lengths[257] = 2;
    lengths[258] = 1;
    overlap.lengths(&lengths);
    overlap.huffman(0, 1); // A
    overlap.huffman(3, 2); // length 3
    overlap.huffman(0, 1); // distance 1
    overlap.huffman(2, 2); // EOB
    overlap.stored(true, b"BC");
    let empty = singleton();
    // 38 code-length init slots + (8 + 19 + 7 + 7 + 8 + 19) code tree +
    // 258 decoded widths + (16+257+15+15+1+257) literal tree + (16+1) distance.
    let work = empty.len() * 8 + 942;
    let project = Project::new("compression-dynamic");
    let source = format!(
        r#"from "phos_libs":archive_compression import decode_deflate, decode_stored_fixed
def main():
    print(decode_deflate({empty:?}, 0, {}, {work}))
    print(decode_deflate({empty:?}, 0, {}, {}))
    print(decode_stored_fixed({empty:?}, 0, {}, {work}))
    print(decode_deflate({literal:?}, 1, {}, 10000))
    print(decode_deflate({overlap:?}, 6, {}, 10000))
    print(decode_deflate({overlap:?}, 5, {}, 10000))
    print(decode_deflate({overlap:?}, 6, {}, 10000))
"#,
        empty.len(),
        empty.len(),
        work - 1,
        empty.len(),
        literal_only.bytes.len(),
        overlap.bytes.len(),
        overlap.bytes.len(),
        overlap.bytes.len() - 1,
        literal = literal_only.bytes,
        overlap = overlap.bytes
    );
    project.write("main.phos", &source);
    let expected = "Ok([])\nErr(DeflateErr(WorkLimitExceeded))\nErr(CompressionErr(UnsupportedBlockType))\nOk([65])\nOk([65, 65, 65, 65, 66, 67])\nErr(DeflateErr(CompressionErr(OutputLimitExceeded)))\nErr(DeflateErr(InputLimitExceeded))\n";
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

#[test]
fn compression_dynamic_maximum_code_length_and_repeat_cross_alphabets() {
    // All nineteen metadata symbols, canonical 13 width-4 and six width-5
    // codes, then a complete literal tree reaching the RFC max of 15 bits.
    let mut bits = Bits::default();
    bits.little(5, 3);
    bits.little(0, 5); // 257 literals/lengths
    bits.little(0, 5); // one distance
    bits.little(15, 4);
    for symbol in [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ] {
        bits.little(if symbol <= 12 { 4 } else { 5 }, 3);
    }
    let metadata = |bits: &mut Bits, symbol: u16| {
        if symbol <= 12 {
            bits.huffman(symbol, 4);
        } else {
            bits.huffman(symbol + 13, 5);
        }
    };
    for width in 1..=15 {
        metadata(&mut bits, width);
    }
    // Zero after literal symbol 14 through symbol 255, then EOB length 15.
    metadata(&mut bits, 18);
    bits.little(127, 7); // 138
    metadata(&mut bits, 18);
    bits.little(92, 7); // 103
    metadata(&mut bits, 15);
    metadata(&mut bits, 0); // empty distance tree
    bits.huffman(32766, 15); // literal 14
    bits.huffman(32767, 15); // EOB

    // A repeat-16 can cross literal/distance boundary. Four final width-2
    // lengths form a distance table, while literal widths end at EOB.
    let mut crossing = Bits::default();
    crossing.dynamic(true, 259, 4);
    crossing.zeros(256);
    crossing.length_symbol(1); // symbol 256, EOB, length 1
    crossing.length_symbol(2); // length code 257, width 2
    crossing.length_symbol(16);
    crossing.little(4 - 3, 2);
    // repeat four: length code 258 + first three distances
    crossing.length_symbol(2); // fourth distance
    crossing.huffman(0, 1); // EOB, no length or distance needed

    let project = Project::new("compression-dynamic-max");
    let source = format!(
        "from \"phos_libs\":archive_compression import decode_deflate\ndef main():\n    print(decode_deflate({:?}, 1, 1000, 100000))\n    print(decode_deflate({:?}, 0, 1000, 100000))\n",
        bits.bytes, crossing.bytes
    );
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            "Ok([14])\nOk([])\n"
        );
    }
}

#[test]
fn compression_dynamic_invalid_trees_and_truncation() {
    let mut cases: Vec<(Vec<u8>, &str)> = Vec::new();
    let invalid = "Err(InvalidTree)";
    let mut forbidden = Bits::default();
    forbidden.dynamic(true, 287, 1); // reserved HLIT field.
    cases.push((forbidden.bytes, invalid));
    // Oversubscribed / incomplete code-length alphabet (4 widths provided).
    for widths in [[1, 1, 1, 0], [1, 0, 0, 0], [0, 0, 0, 0]] {
        let mut bits = Bits::default();
        bits.little(5, 3);
        bits.little(0, 5);
        bits.little(0, 5);
        bits.little(0, 4);
        for width in widths {
            bits.little(width, 3);
        }
        cases.push((bits.bytes, invalid));
    }
    let mut start_repeat = Bits::default();
    start_repeat.dynamic(true, 257, 1);
    start_repeat.length_symbol(16);
    start_repeat.little(0, 2);
    cases.push((start_repeat.bytes, invalid));
    let mut overrun = Bits::default();
    overrun.dynamic(true, 257, 1);
    overrun.zeros(276);
    cases.push((overrun.bytes, invalid));
    for variant in 0..4 {
        let mut bits = Bits::default();
        bits.dynamic(true, 257, 2);
        let mut lengths = vec![0; 259];
        match variant {
            0 => {
                lengths[65] = 1;
            } // EOB missing
            1 => {
                lengths[64] = 1;
                lengths[65] = 1;
                lengths[256] = 1;
            } // oversubscribed
            2 => {
                lengths[65] = 2;
                lengths[256] = 2;
            } // incomplete multi-symbol
            3 => {
                lengths[256] = 1;
                lengths[257] = 2;
                lengths[258] = 2;
            } // incomplete distance
            _ => unreachable!(),
        }
        bits.lengths(&lengths);
        cases.push((bits.bytes, invalid));
    }
    let mut no_distance = Bits::default();
    no_distance.dynamic(true, 258, 1);
    let mut lengths = vec![0; 259];
    lengths[256] = 1;
    lengths[257] = 1;
    no_distance.lengths(&lengths);
    no_distance.huffman(1, 1); // length requires an absent distance tree.
    cases.push((no_distance.bytes, "Err(DeflateErr(InvalidDistance))"));
    let mut reserved_distance = Bits::default();
    reserved_distance.dynamic(true, 258, 31);
    let mut lengths = vec![0; 289];
    lengths[256] = 1;
    lengths[257] = 1;
    lengths[288] = 1;
    reserved_distance.lengths(&lengths);
    reserved_distance.huffman(1, 1);
    reserved_distance.huffman(0, 1);
    cases.push((reserved_distance.bytes, "Err(DeflateErr(InvalidDistance))"));
    let valid = singleton();
    for size in 0..valid.len() {
        cases.push((
            valid[..size].to_vec(),
            "Err(DeflateErr(CompressionErr(Truncated)))",
        ));
    }
    let mut trailing = valid.clone();
    trailing.push(0);
    cases.push((trailing, "Err(DeflateErr(CompressionErr(TrailingData)))"));
    let project = Project::new("compression-dynamic-errors");
    let mut source =
        String::from("from \"phos_libs\":archive_compression import decode_deflate\ndef main():\n");
    let mut expected = String::new();
    for (raw, error) in cases {
        writeln!(
            source,
            "    print(decode_deflate({raw:?}, 10000, 1000, 100000))"
        )
        .unwrap();
        writeln!(expected, "{error}").unwrap();
    }
    project.write("main.phos", &source);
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

#[test]
fn compression_prefix_reports_boundary_and_preserves_strict_limits() {
    let empty = singleton();
    let dynamic_work = empty.len() * 8 + 942;
    let dynamic_size = empty.len();
    let mut dynamic = empty;
    dynamic.extend([0xDE, 0xAD, 0xBE, 0xEF]);
    let project = Project::new("compression-prefix");
    let source = format!(
        r#"from "phos_libs":archive_compression import decode_deflate_prefix, decode_deflate, RawDeflateErr

def examine(data Slice[U8], output_limit Int, input_limit Int, work_limit Int):
    result := decode_deflate_prefix(data, output_limit, input_limit, work_limit)
    match result!take:
        Ok(decoded):
            print(decoded.output)
            print(decoded.consumed)
            print(data[decoded.consumed..len(data)])
        Err(error):
            print(error)

def main():
    examine([3,252,222,173], 0, 2, 16)
    examine([3,252,222,173], 0, 1, 16)
    examine([3,252,222,173], 0, 3, 16)
    examine([3,252,222,173], 0, 2, 15)
    examine([3,252], 0, 2, 16)
    examine([3], 0, 2, 16)
    examine([3], 0, 1, 16)
    examine([1,3,0,252,255,65,66,67,13,10], 3, 8, 67)
    examine([1,3,0,252,255,65,66,67,13,10], 3, 7, 67)
    examine([1,3,0,252,255,65,66,67,13,10], 2, 8, 67)
    examine([1,3,0,252,255,65,66,67,13,10], 3, 8, 66)
    examine([203,72,205,201,201,87,200,64,144,138,0,3,0], 18, 11, 106)
    examine({dynamic:?}, 0, {dynamic_size}, {dynamic_work})
    examine({dynamic:?}, 0, {}, {dynamic_work})
    examine({dynamic:?}, 0, {dynamic_size}, {})
    examine([7,0,222], 0, 3, 100)
    examine([1,3,0,0,0,65,66,67,222], 3, 9, 100)
    examine([3,0], 0, -1, 16)
    examine([3,0], -1, 2, 16)
    examine([3,0], 0, 2, -1)
    examine([3,0], 0, 0, 16)
    examine([], 0, 0, 16)
    print(decode_deflate([3,252,222,173], 0, 4, 16))
    print(decode_deflate([3,252,222,173], 0, 2, 16))
"#,
        dynamic_size - 1,
        dynamic_work - 1
    );
    project.write("main.phos", &source);
    let expected = format!(
        "[]\n2\n[222, 173]\nDeflateErr(InputLimitExceeded)\n[]\n2\n[222, 173]\nDeflateErr(WorkLimitExceeded)\n[]\n2\n[]\nDeflateErr(CompressionErr(Truncated))\nDeflateErr(CompressionErr(Truncated))\n[65, 66, 67]\n8\n[13, 10]\nDeflateErr(InputLimitExceeded)\nDeflateErr(CompressionErr(OutputLimitExceeded))\nDeflateErr(WorkLimitExceeded)\n[104, 101, 108, 108, 111, 32, 104, 101, 108, 108, 111, 32, 104, 101, 108, 108, 111, 33]\n11\n[3, 0]\n[]\n{dynamic_size}\n[222, 173, 190, 239]\nDeflateErr(InputLimitExceeded)\nDeflateErr(WorkLimitExceeded)\nDeflateErr(CompressionErr(UnsupportedBlockType))\nDeflateErr(CompressionErr(InvalidLengthComplement))\nDeflateErr(CompressionErr(InvalidLimit))\nDeflateErr(CompressionErr(InvalidLimit))\nDeflateErr(CompressionErr(InvalidLimit))\nDeflateErr(InputLimitExceeded)\nDeflateErr(CompressionErr(Truncated))\nErr(DeflateErr(CompressionErr(TrailingData)))\nErr(DeflateErr(InputLimitExceeded))\n"
    );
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
