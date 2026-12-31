use codec_uuencode::{decode_line, encode_line};
use std::hint::black_box;
use std::time::Instant;

#[cfg(allocations)]
mod allocations;

fn main() {
    let count: usize = std::env::args().nth(1).unwrap().parse().unwrap();
    let mode = std::env::args().nth(2).unwrap();
    let error = std::env::args().nth(3).unwrap();
    let data = std::fs::read("data").unwrap();
    let line = std::fs::read_to_string("line").unwrap();
    let expected_error = (!error.is_empty()).then_some(error.as_str());

    // Scratch storage and the source of the UTF-8 transfer are prepared
    // outside both the measurement and the allocator snapshot.
    #[cfg(not(original))]
    let mut scratch = match mode.as_str() {
        "pack" => vec![0; line.len() - 2],
        "unpack" => vec![0; data.len()],
        _ => Vec::new(),
    };
    #[cfg(not(original))]
    let mut owned = if mode == "handoff" {
        line.clone().into_bytes()
    } else {
        Vec::new()
    };

    #[cfg(allocations)]
    let before = allocations::snapshot();
    let start = Instant::now();
    match mode.as_str() {
        "encode" => {
            for _ in 0..count {
                let actual = encode_line(black_box(&data));
                assert_eq!(
                    actual.as_deref().map_err(String::as_str),
                    expected_error.map_or(Ok(line.as_str()), Err)
                );
            }
        }
        "decode" => {
            for _ in 0..count {
                let actual = decode_line(black_box(&line));
                assert_eq!(
                    actual.as_deref().map_err(String::as_str),
                    expected_error.map_or(Ok(data.as_slice()), Err)
                );
            }
        }
        #[cfg(not(original))]
        "pack" => {
            use codec_uuencode::encode_line::encode_bytes;
            let payload = &line.as_bytes()[1..line.len() - 1];
            for _ in 0..count {
                encode_bytes(black_box(&data), black_box(&mut scratch));
                assert_eq!(scratch, payload);
            }
        }
        #[cfg(not(original))]
        "unpack" => {
            use codec_uuencode::decode_line::{GroupStatus, unpack};
            let payload = &line.as_bytes()[1..line.len() - 1];
            for _ in 0..count {
                match unpack(black_box(payload), black_box(&mut scratch)) {
                    GroupStatus::Valid => {
                        assert!(error.is_empty());
                        assert_eq!(scratch, data);
                    }
                    GroupStatus::InvalidDigit => assert_eq!(error, "Invalid digit"),
                    GroupStatus::InvalidPadding => assert_eq!(error, "Invalid padding"),
                }
            }
        }
        #[cfg(not(original))]
        "output" => {
            use codec_uuencode::sextet::buffer;
            for _ in 0..count {
                let encoded = buffer(black_box(line.len() as i64)).unwrap();
                let decoded = buffer(black_box(data.len() as i64)).unwrap();
                assert_eq!(black_box(&encoded).len(), line.len());
                assert_eq!(black_box(&decoded).len(), data.len());
            }
        }
        #[cfg(not(original))]
        "handoff" => {
            for _ in 0..count {
                let text = String::from_utf8(black_box(owned)).unwrap();
                assert_eq!(black_box(&text).as_bytes(), line.as_bytes());
                owned = text.into_bytes();
            }
        }
        // Isolate digit conversion from allocation, framing and packing.
        "alphabet" => {
            for _ in 0..count {
                for (offset, code) in line.bytes().enumerate() {
                    #[cfg(original)]
                    let digit =
                        codec_uuencode::decode_line::digit(black_box(code)).unwrap();
                    #[cfg(not(original))]
                    let digit = codec_uuencode::decode_line::digit(black_box(code));
                    assert_eq!(black_box(digit), offset as u8);
                }
            }
        }
        "roundtrip" => {
            for _ in 0..count {
                let encoded = encode_line(black_box(&data)).unwrap();
                assert_eq!(encoded, line);
                assert_eq!(decode_line(black_box(&encoded)).unwrap(), data);
            }
        }
        _ => panic!("unknown mode"),
    }
    let _elapsed = start.elapsed().as_nanos();
    #[cfg(allocations)]
    {
        let after = allocations::snapshot();
        println!("{} {}", after.0 - before.0, after.1 - before.1);
    }
    #[cfg(not(allocations))]
    println!("{_elapsed}");
}
