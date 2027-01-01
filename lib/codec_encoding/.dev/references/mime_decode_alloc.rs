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

// Add only profile-approved whitespace, arbitrarily splitting quanta and
// padding. The oracle is a previously independently generated canonical vector.
fn decorate(encoded: &[u8]) -> Vec<u8> {
    let mut wire = Vec::new();
    for (i, glyph) in encoded.iter().enumerate() {
        if i % 11 == 0 {
            wire.extend(b"\r\n\t");
        }
        wire.push(*glyph);
        if i % 3 == 0 {
            wire.push(b' ');
        }
    }
    wire.extend(b"\r\n");
    wire
}

fn assert_stream(wire: &[u8], expected: &[u8], chunk: usize, cap: usize) {
    use lib::MimeDecodeStep::*;
    let mut state = lib::base64_mime_decoder(expected.len() as i64).unwrap();
    let mut result: Vec<u8> = Vec::with_capacity(expected.len());
    let mut pos = 0;
    while pos < wire.len() {
        let end = (pos + chunk).min(wire.len());
        while pos < end {
            let mut out = [165; 9];
            reset();
            let step = lib::mime_decoder_update(&mut state, &wire[pos..end], &mut out[..cap]);
            let measured = counts();
            assert_eq!(measured, (0, 0));
            let Progress(consumed, written) = step else {
                panic!("{step:?}")
            };
            assert!(consumed > 0 && consumed as usize <= end - pos);
            assert!(written >= 0 && written as usize <= cap);
            assert!(out[written as usize..].iter().all(|&b| b == 165));
            pos += consumed as usize;
            result.extend(&out[..written as usize]);
        }
    }
    reset();
    let end = lib::mime_decoder_finish(&mut state);
    let measured = counts();
    assert_eq!(measured, (0, 0));
    assert!(matches!(end, Finished(0)));
    assert_eq!(result, expected);
    assert!(matches!(lib::mime_decoder_finish(&mut state), Finished(0)));
}

fn main() {
    for line in include_str!("base64_variants.psv").lines() {
        let fields = line.split('|').collect::<Vec<_>>();
        if fields[0] != "Standard" {
            continue;
        }
        let raw: Vec<u8> = (0..fields[1].len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&fields[1][i..i + 2], 16).unwrap())
            .collect();
        let wire = decorate(fields[2].as_bytes());
        reset();
        let result = lib::base64_decode_mime(&wire, raw.len() as i64);
        let measured = counts();
        assert_eq!(measured, (usize::from(!raw.is_empty()), 0));
        assert_eq!(result.unwrap(), raw);
        for (chunk, cap) in [(1, 1), (3, 2), (7, 1), (99, 7)] {
            assert_stream(&wire, &raw, chunk, cap);
        }
        if !raw.is_empty() {
            reset();
            let error = lib::base64_decode_mime(&wire, raw.len() as i64 - 1);
            let measured = counts();
            assert!(matches!(
                error,
                Err(lib::MimeDecodeErr::OutputLimitExceeded(_))
            ));
            assert_eq!(measured, (0, 0));
        }
    }

    let mut line_state = lib::base64_mime_decoder(57).unwrap();
    let mut line_out = [165; 58];
    let line = [b'A'; 76];
    assert!(matches!(
        lib::mime_decoder_update(&mut line_state, &line[..37], &mut line_out),
        lib::MimeDecodeStep::Progress(37, 27)
    ));
    assert!(matches!(
        lib::mime_decoder_update(&mut line_state, &line[37..], &mut line_out[27..]),
        lib::MimeDecodeStep::Progress(39, 30)
    ));
    assert!(matches!(
        lib::mime_decoder_update(&mut line_state, b" ", &mut line_out[57..]),
        lib::MimeDecodeStep::Failed(0, 0, lib::MimeDecodeErr::LineTooLong(76))
    ));
    assert!(matches!(
        lib::mime_decoder_finish(&mut line_state),
        lib::MimeDecodeStep::Failed(0, 0, lib::MimeDecodeErr::InvalidState)
    ));
    assert_eq!(line_out[..57], [0; 57]);
    assert_eq!(line_out[57], 165);

    // Large valid, late invalid and limit failure. Input generation occurs
    // before counting; validation must not allocate a stripped input or output.
    let raw: Vec<u8> = (0..1 << 20).map(|i| (i % 251) as u8).collect();
    let wire = lib::base64_encode_mime(&raw, i64::MAX)
        .unwrap()
        .into_bytes();
    reset();
    let result = lib::base64_decode_mime(&wire, raw.len() as i64);
    let measured = counts();
    assert_eq!(measured, (1, 0));
    assert_eq!(result.unwrap(), raw);
    reset();
    let small = lib::base64_decode_mime(&wire, raw.len() as i64 - 1);
    let measured = counts();
    assert!(matches!(
        small,
        Err(lib::MimeDecodeErr::OutputLimitExceeded(_))
    ));
    assert_eq!(measured, (0, 0));
    let mut invalid = wire.clone();
    invalid.push(b'\r');
    reset();
    let bad = lib::base64_decode_mime(&invalid, i64::MAX);
    let measured = counts();
    assert!(matches!(bad, Err(lib::MimeDecodeErr::InvalidLineEnding(_))));
    assert_eq!(measured, (0, 0));
}
