use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counter;
static CALLS: AtomicUsize = AtomicUsize::new(0);
static REALLOCATIONS: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed);
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        REALLOCATIONS.fetch_add(1, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
}
#[global_allocator]
static ALLOC: Counter = Counter;

fn reset() {
    CALLS.store(0, Relaxed);
    REALLOCATIONS.store(0, Relaxed);
}
fn counts() -> (usize, usize) {
    (CALLS.load(Relaxed), REALLOCATIONS.load(Relaxed))
}

macro_rules! check {
    ($mode:expr, $len:path, $upper:path, $limited:path, $enc:path, $dec:path, $raw:expr, $bad:expr) => {{
        let mode = $mode;
        let input = $raw;
        let len = $len(input.len() as i64, &mode).unwrap() as usize;
        let encoded = $limited(input, &mode, len as i64).unwrap();
        let bound = $upper(encoded.len() as i64, &mode).unwrap() as usize;
        assert!(bound >= input.len());
        let mut buffer = vec![165; len + 3];
        let mut decoded = vec![165; input.len() + 3];
        let mut short = vec![165; len - 1];
        let mut small = vec![165; input.len() - 1];
        let mut invalid = String::from($bad);
        reset();
        let result = $enc(input, &mode, &mut buffer);
        let measured = counts();
        assert_eq!(measured, (0, 0));
        assert_eq!(result.unwrap() as usize, len);
        assert_eq!(&buffer[..len], encoded.as_bytes());
        assert_eq!(&buffer[len..], &[165; 3]);
        reset();
        let result = $dec(&encoded, &mode, &mut decoded);
        let measured = counts();
        assert_eq!(measured, (0, 0));
        assert_eq!(result.unwrap() as usize, input.len());
        assert_eq!(&decoded[..input.len()], input);
        assert_eq!(&decoded[input.len()..], &[165; 3]);
        reset();
        let result = $enc(input, &mode, &mut short);
        let measured = counts();
        assert!(result.is_err());
        assert_eq!(measured, (0, 0));
        assert!(short.iter().all(|&b| b == 165));
        reset();
        let result = $dec(&encoded, &mode, &mut small);
        let measured = counts();
        assert!(result.is_err());
        assert_eq!(measured, (0, 0));
        assert!(small.iter().all(|&b| b == 165));
        // Replace a later symbol by ASCII not present in any alphabet without
        // changing length; validation must leave earlier destination bytes alone.
        invalid.clear();
        invalid.push_str(&encoded);
        let pos = invalid.len() / 2;
        invalid.replace_range(pos..pos + 1, "!");
        reset();
        let result = $dec(&invalid, &mode, &mut small);
        let measured = counts();
        assert!(result.is_err());
        assert_eq!(measured, (0, 0));
        assert!(small.iter().all(|&b| b == 165));
    }};
}
fn main() {
    let data: Vec<u8> = (0..1 << 20).map(|i| (i % 251) as u8).collect();
    for mode in [
        lib::Base64Mode::Standard,
        lib::Base64Mode::StandardRaw,
        lib::Base64Mode::Url,
        lib::Base64Mode::UrlRaw,
    ] {
        check!(
            mode,
            lib::base64_encoded_len,
            lib::base64_decoded_upper_bound,
            lib::base64_encode_limited,
            lib::base64_encode_into,
            lib::base64_decode_into,
            &data,
            ""
        );
    }
    for mode in [
        lib::Base32Mode::Standard,
        lib::Base32Mode::StandardRaw,
        lib::Base32Mode::Hex,
        lib::Base32Mode::HexRaw,
    ] {
        check!(
            mode,
            lib::base32_encoded_len,
            lib::base32_decoded_upper_bound,
            lib::base32_encode_limited,
            lib::base32_encode_into,
            lib::base32_decode_into,
            &data,
            ""
        );
    }
    for line in include_str!("base64_variants.psv").lines() {
        let fields: Vec<_> = line.split('|').collect();
        let mode = match fields[0] {
            "Standard" => lib::Base64Mode::Standard,
            "StandardRaw" => lib::Base64Mode::StandardRaw,
            "Url" => lib::Base64Mode::Url,
            "UrlRaw" => lib::Base64Mode::UrlRaw,
            _ => panic!("fixture mode"),
        };
        let raw = unhex(fields[1]);
        let mut encoded_out = vec![165; fields[2].len() + 1];
        let mut decoded_out = vec![165; raw.len() + 1];
        let encoded = fields[2].to_owned();
        assert_eq!(
            lib::base64_encode_into(&raw, &mode, &mut encoded_out).unwrap() as usize,
            encoded.len()
        );
        assert_eq!(&encoded_out[..encoded.len()], encoded.as_bytes());
        assert_eq!(encoded_out[encoded.len()], 165);
        assert_eq!(
            lib::base64_decode_into(&encoded, &mode, &mut decoded_out).unwrap() as usize,
            raw.len()
        );
        assert_eq!(&decoded_out[..raw.len()], &raw);
        assert_eq!(decoded_out[raw.len()], 165);
    }
    for line in include_str!("base32_variants.psv").lines() {
        let fields: Vec<_> = line.split('|').collect();
        let mode = match fields[0] {
            "Standard" => lib::Base32Mode::Standard,
            "StandardRaw" => lib::Base32Mode::StandardRaw,
            "Hex" => lib::Base32Mode::Hex,
            "HexRaw" => lib::Base32Mode::HexRaw,
            _ => panic!("fixture mode"),
        };
        let raw = unhex(fields[1]);
        let mut encoded_out = vec![165; fields[2].len() + 1];
        let mut decoded_out = vec![165; raw.len() + 1];
        let encoded = fields[2].to_owned();
        assert_eq!(
            lib::base32_encode_into(&raw, &mode, &mut encoded_out).unwrap() as usize,
            encoded.len()
        );
        assert_eq!(&encoded_out[..encoded.len()], encoded.as_bytes());
        assert_eq!(encoded_out[encoded.len()], 165);
        assert_eq!(
            lib::base32_decode_into(&encoded, &mode, &mut decoded_out).unwrap() as usize,
            raw.len()
        );
        assert_eq!(&decoded_out[..raw.len()], &raw);
        assert_eq!(decoded_out[raw.len()], 165);
    }
    for (mode, alphabet, padded) in [
        (
            lib::Base64Mode::Standard,
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
            true,
        ),
        (
            lib::Base64Mode::StandardRaw,
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
            false,
        ),
        (
            lib::Base64Mode::Url,
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
            true,
        ),
        (
            lib::Base64Mode::UrlRaw,
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
            false,
        ),
    ] {
        for symbols in [2, 3] {
            for (index, &glyph) in alphabet.iter().enumerate() {
                let mut encoded = String::from("A".repeat(symbols - 1));
                encoded.push(char::from(glyph));
                if padded {
                    encoded.push_str(&"=".repeat(4 - symbols));
                }
                let mut dest = [165u8; 2];
                let result = lib::base64_decode_into(&encoded, &mode, &mut dest);
                let rest = symbols * 6 % 8;
                if index & ((1 << rest) - 1) == 0 {
                    let bytes = symbols * 6 / 8;
                    assert_eq!(result.unwrap() as usize, bytes);
                    assert_eq!(dest[bytes - 1], (index >> rest) as u8);
                    if bytes == 2 {
                        assert_eq!(dest[0], 0);
                    } else {
                        assert_eq!(dest[1], 165);
                    }
                } else {
                    assert!(result.is_err());
                    assert_eq!(dest, [165; 2]);
                }
            }
        }
    }
    for (mode, alphabet, padded) in [
        (
            lib::Base32Mode::Standard,
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567",
            true,
        ),
        (
            lib::Base32Mode::StandardRaw,
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567",
            false,
        ),
        (
            lib::Base32Mode::Hex,
            b"0123456789ABCDEFGHIJKLMNOPQRSTUV",
            true,
        ),
        (
            lib::Base32Mode::HexRaw,
            b"0123456789ABCDEFGHIJKLMNOPQRSTUV",
            false,
        ),
    ] {
        for symbols in [2, 4, 5, 7] {
            for (index, &glyph) in alphabet.iter().enumerate() {
                let mut encoded = char::from(alphabet[0]).to_string().repeat(symbols - 1);
                encoded.push(char::from(glyph));
                if padded {
                    encoded.push_str(&"=".repeat(8 - symbols));
                }
                let mut dest = [165u8; 5];
                let result = lib::base32_decode_into(&encoded, &mode, &mut dest);
                let rest = symbols * 5 % 8;
                if index & ((1 << rest) - 1) == 0 {
                    let bytes = symbols * 5 / 8;
                    assert_eq!(result.unwrap() as usize, bytes);
                    assert!(dest[..bytes - 1].iter().all(|&b| b == 0));
                    assert_eq!(dest[bytes - 1], (index >> rest) as u8);
                    assert!(dest[bytes..].iter().all(|&b| b == 165));
                } else {
                    assert!(result.is_err());
                    assert_eq!(dest, [165; 5]);
                }
            }
        }
    }
}

fn unhex(raw: &str) -> Vec<u8> {
    (0..raw.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&raw[i..i + 2], 16).unwrap())
        .collect()
}
