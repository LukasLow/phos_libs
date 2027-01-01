use super::cli_project::Project;
use std::fmt::Write;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

// Independent reference: build a 24-bit word from each input block, then
// extract six-bit fields by shifts. Padded positions depend solely on length.
fn base64_reference(data: &[u8]) -> String {
    let mut result = String::new();
    for block in data.chunks(3) {
        let mut word = 0u32;
        for (index, &value) in block.iter().enumerate() {
            word |= u32::from(value) << (16 - 8 * index);
        }
        for index in 0..4 {
            let item = if index > block.len() {
                b'='
            } else {
                ALPHABET[((word >> (18 - index * 6)) & 63) as usize]
            };
            result.push(char::from(item));
        }
    }
    result
}

#[test]
fn base64_reference_and_strict_errors_in_dev_and_prod() {
    let project = Project::new("base64-reference");
    let mut source = String::from("import \"phos_libs\":codec_encoding as encoding\n\ndef main():\n");
    let mut expected = String::new();
    let canonical = [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foob", "Zm9vYg=="),
        ("fooba", "Zm9vYmE="),
        ("foobar", "Zm9vYmFy"),
    ];
    let mut cases: Vec<Vec<u8>> = Vec::new();
    for (plain, encoded) in canonical {
        assert_eq!(base64_reference(plain.as_bytes()), encoded);
        cases.push(plain.as_bytes().to_vec());
    }
    cases.extend((0..=u8::MAX).map(|value| vec![value]));
    cases.extend([
        vec![0, 0],
        vec![255, 255],
        vec![0, 255, 128],
        (0..=255).collect(),
    ]);
    let mut word = 0x4fe9b662u32;
    for length in 1..=64 {
        cases.push(
            (0..length)
                .map(|_| {
                    word = word.wrapping_mul(1664525).wrapping_add(1013904223);
                    (word >> 24) as u8
                })
                .collect(),
        );
    }
    cases.push((0..4096).map(|index| (index % 251) as u8).collect());
    for (index, data) in cases.iter().enumerate() {
        let encoded = base64_reference(data);
        writeln!(
            source,
            "    sample_{index} List[U8] := {data:?}\n    print(encoding:base64_encode(sample_{index}))\n    print(encoding:base64_decode({encoded:?}))"
        )
        .unwrap();
        writeln!(expected, "Ok({encoded:?})\nOk({data:?})").unwrap();
    }
    // Explicitly borrow a subslice of a larger list, not a copied input.
    source.push_str("    slice_data List[U8] := [99, 102, 111, 111, 99]\n    print(encoding:base64_encode(slice_data[1..4]))\n    print(slice_data)\n");
    expected.push_str("Ok(\"Zm9v\")\n[99, 102, 111, 111, 99]\n");

    let malformed = [
        ("A", "InvalidLength"),
        ("AA", "InvalidLength"),
        ("AAA", "InvalidLength"),
        ("AAAA=", "InvalidLength"),
        ("=AAA", "InvalidPadding(0)"),
        ("A=AA", "InvalidPadding(1)"),
        ("AA=A", "InvalidPadding(2)"),
        ("A===", "InvalidPadding(1)"),
        ("====", "InvalidPadding(0)"),
        ("AA==AAAA", "InvalidPadding(2)"),
        ("AAA=AAAA", "InvalidPadding(3)"),
        ("AAAA AA=", "InvalidCharacter(4)"),
        ("AA A", "InvalidCharacter(2)"),
        ("A!AA", "InvalidCharacter(1)"),
        ("AAA-", "InvalidCharacter(3)"),
        ("AAA_", "InvalidCharacter(3)"),
        ("éAA", "InvalidCharacter(0)"),
        ("AA\r\n", "InvalidCharacter(2)"),
        // Go StdEncoding.Strict accepts these CR/LF variants; Phos
        // deliberately requires the original text to be a canonical block.
        ("Zg==\r\n", "InvalidLength"),
        ("Z\r\ng==\r\n", "InvalidCharacter(1)"),
        ("Zm9v\r\n\r\n", "InvalidCharacter(4)"),
        ("Zm9v\n", "InvalidLength"),
        ("\r\n\r\n", "InvalidCharacter(0)"),
        ("Zg=\r\n=", "InvalidLength"),
        // A Go decoder can return earlier decoded bytes on these errors.
        // Phos promises only the typed error (never a partial list).
        ("Zm9vZh==", "NonZeroRestBits(5)"),
        ("Zg===", "InvalidLength"),
        ("Zg==Zm8=", "InvalidPadding(2)"),
        ("Zm8=AAAA", "InvalidPadding(3)"),
        ("AA\tA", "InvalidCharacter(2)"),
        ("AAAAAA=A", "InvalidPadding(6)"),
        ("AAAAZh==", "NonZeroRestBits(5)"),
        ("AAAAZm9=", "NonZeroRestBits(6)"),
    ];
    for (encoded, error) in malformed {
        writeln!(source, "    print(encoding:base64_decode({encoded:?}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    // Check every possible value of the last sextet in both tail shapes.
    for (value, &byte) in ALPHABET.iter().enumerate() {
        let symbol = char::from(byte);
        writeln!(source, "    print(encoding:base64_decode(\"A{symbol}==\"))").unwrap();
        if value % 16 == 0 {
            writeln!(expected, "Ok([{}])", value >> 4).unwrap();
        } else {
            expected.push_str("Err(NonZeroRestBits(1))\n");
        }
        writeln!(source, "    print(encoding:base64_decode(\"AA{symbol}=\"))").unwrap();
        if value % 4 == 0 {
            writeln!(expected, "Ok([0, {}])", value >> 2).unwrap();
        } else {
            expected.push_str("Err(NonZeroRestBits(2))\n");
        }
    }

    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let actual = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(actual.status.success(), "{profile}: {actual:?}");
        assert!(actual.stderr.is_empty(), "{profile}: {actual:?}");
        assert_eq!(
            String::from_utf8_lossy(&actual.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn base64_variants_go_reference_and_strict_errors() {
    let mut source = String::from("import \"phos_libs\":codec_encoding as encoding\n\ndef main():\n");
    let mut expected = String::new();
    for (index, line) in include_str!("../.dev/references/base64_variants.psv")
        .lines()
        .enumerate()
    {
        let fields: Vec<_> = line.split('|').collect();
        let [mode, raw, encoded] = fields.as_slice() else {
            panic!("reference");
        };
        let raw: Vec<u8> = (0..raw.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&raw[i..i + 2], 16).unwrap())
            .collect();
        writeln!(source, "    data_{index} List[U8] := {raw:?}\n    print(encoding:base64_encode_limited(data_{index}, encoding:Base64Mode.{mode}, {}))\n    print(encoding:base64_decode_limited({encoded:?}, encoding:Base64Mode.{mode}, {}))",encoded.len(),raw.len()).unwrap();
        writeln!(expected, "Ok({encoded:?})\nOk({raw:?})").unwrap();
        if !raw.is_empty() {
            writeln!(source, "    print(encoding:base64_encode_limited(data_{index}, encoding:Base64Mode.{mode}, {}))\n    print(encoding:base64_decode_limited({encoded:?}, encoding:Base64Mode.{mode}, {}))",encoded.len()-1,raw.len()-1).unwrap();
            writeln!(
                expected,
                "Err(OutputLimitExceeded({}))\nErr(OutputLimitExceeded({}))",
                encoded.len() - 1,
                raw.len() - 1
            )
            .unwrap();
        }
    }
    for (mode, input, cap, error) in [
        ("Standard", "A", 10, "InvalidLength(1)"),
        ("Standard", "AA", 10, "InvalidLength(2)"),
        ("Standard", "AA=A", 10, "InvalidPadding(2)"),
        ("Url", "AA==AAAA", 10, "InvalidPadding(2)"),
        ("UrlRaw", "A", 10, "InvalidLength(1)"),
        ("UrlRaw", "_w==", 10, "InvalidPadding(2)"),
        ("StandardRaw", "-w", 10, "InvalidCharacter(0)"),
        ("UrlRaw", "+w", 10, "InvalidCharacter(0)"),
        ("Url", "_x==", 10, "NonZeroRestBits(1)"),
        ("Standard", "/x==", 10, "NonZeroRestBits(1)"),
        ("UrlRaw", "__9", 10, "NonZeroRestBits(2)"),
        ("StandardRaw", "//9", 10, "NonZeroRestBits(2)"),
        ("UrlRaw", "é", 10, "InvalidCharacter(0)"),
        ("Standard", "AA\r\n", 10, "InvalidCharacter(2)"),
        ("StandardRaw", "AAAA\t", 10, "InvalidLength(5)"),
        ("StandardRaw", "AA A", 10, "InvalidCharacter(2)"),
        ("UrlRaw", "", -1, "InvalidLimit(-1)"),
    ] {
        writeln!(source,"    print(encoding:base64_decode_limited({input:?}, encoding:Base64Mode.{mode}, {cap}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    for (mode, alphabet, padded) in [
        ("Standard", ALPHABET, true),
        ("StandardRaw", ALPHABET, false),
        (
            "Url",
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
            true,
        ),
        (
            "UrlRaw",
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
            false,
        ),
    ] {
        for (index, &symbol) in alphabet.iter().enumerate() {
            let symbol = char::from(symbol);
            let one = format!("A{symbol}{}", if padded { "==" } else { "" });
            let two = format!("AA{symbol}{}", if padded { "=" } else { "" });
            writeln!(
                source,
                "    print(encoding:base64_decode_limited({one:?}, encoding:Base64Mode.{mode}, 1))"
            )
            .unwrap();
            if index % 16 == 0 {
                writeln!(expected, "Ok([{}])", index >> 4).unwrap();
            } else {
                expected.push_str("Err(NonZeroRestBits(1))\n");
            }
            writeln!(
                source,
                "    print(encoding:base64_decode_limited({two:?}, encoding:Base64Mode.{mode}, 2))"
            )
            .unwrap();
            if index % 4 == 0 {
                writeln!(expected, "Ok([0, {}])", index >> 2).unwrap();
            } else {
                expected.push_str("Err(NonZeroRestBits(2))\n");
            }
        }
    }
    let project = Project::new("base64-four-variants");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        let actual = String::from_utf8_lossy(&result.stdout);
        assert_eq!(
            actual.lines().count(),
            expected.lines().count(),
            "{profile}"
        );
        for (i, (a, b)) in actual.lines().zip(expected.lines()).enumerate() {
            assert_eq!(a, b, "{profile}: row {i}");
        }
    }
}

#[test]
fn base64_variants_actual_rlib_allocation() {
    use std::process::Command;
    for profile in ["dev", "prod"] {
        let project = Project::new(&format!("base64-variants-alloc-{profile}"));
        project.write("main.phos","import probe:codec_encoding as encoding\n\ndef main():\n    print(encoding:base64_decode_limited(\"\", encoding:Base64Mode.UrlRaw, 0))\n");
        let output = project.invoke_probe(&["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        let cache = project.0.join("cache/std");
        let lib = std::fs::read_dir(cache.join("pkgs/probe__codec_encoding"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "rlib"))
            .unwrap();
        project.write(
            "consumer.rs",
            include_str!("../.dev/references/base64_variants_alloc.rs"),
        );
        let output = Command::new("rustc")
            .current_dir(&project.0)
            .args(["--edition=2024", "consumer.rs", "--extern"])
            .arg(format!("lib={}", lib.display()))
            .arg("-L")
            .arg(format!("dependency={}", cache.join("runtime").display()))
            .output()
            .unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
        let output = Command::new(project.0.join("consumer")).output().unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
        eprintln!("{profile}: {}", String::from_utf8_lossy(&output.stdout));
    }
}

#[test]
fn base32_variants_go_reference_and_strict_errors() {
    let mut source = String::from("import \"phos_libs\":codec_encoding as encoding\n\ndef main():\n");
    let mut expected = String::new();
    for (index, line) in include_str!("../.dev/references/base32_variants.psv")
        .lines()
        .enumerate()
    {
        let fields: Vec<_> = line.split('|').collect();
        let [mode, raw, encoded] = fields.as_slice() else {
            panic!("reference");
        };
        let raw: Vec<u8> = (0..raw.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&raw[i..i + 2], 16).unwrap())
            .collect();
        writeln!(source,"    value_{index} List[U8] := {raw:?}\n    print(encoding:base32_encode_limited(value_{index}, encoding:Base32Mode.{mode}, {}))\n    print(encoding:base32_decode_limited({encoded:?}, encoding:Base32Mode.{mode}, {}))",encoded.len(),raw.len()).unwrap();
        writeln!(expected, "Ok({encoded:?})\nOk({raw:?})").unwrap();
        if !raw.is_empty() {
            writeln!(source,"    print(encoding:base32_encode_limited(value_{index}, encoding:Base32Mode.{mode}, {}))\n    print(encoding:base32_decode_limited({encoded:?}, encoding:Base32Mode.{mode}, {}))",encoded.len()-1,raw.len()-1).unwrap();
            writeln!(
                expected,
                "Err(OutputLimitExceeded({}))\nErr(OutputLimitExceeded({}))",
                encoded.len() - 1,
                raw.len() - 1
            )
            .unwrap();
        }
    }
    for (mode, input, cap, error) in [
        ("Standard", "A", 10, "InvalidLength(1)"),
        ("Standard", "MZXW6", 10, "InvalidLength(5)"),
        ("Standard", "M=======", 10, "InvalidPadding(1)"),
        ("Standard", "========", 10, "InvalidPadding(0)"),
        ("Hex", "000=====00000000", 10, "InvalidPadding(3)"),
        ("Standard", "MZ======", 10, "NonZeroRestBits(1)"),
        ("Hex", "01======", 10, "NonZeroRestBits(1)"),
        ("StandardRaw", "MZX", 10, "InvalidLength(3)"),
        ("HexRaw", "012345", 10, "InvalidLength(6)"),
        ("StandardRaw", "MY======", 10, "InvalidPadding(2)"),
        ("StandardRaw", "00", 10, "InvalidCharacter(0)"),
        ("HexRaw", "ZW", 10, "InvalidCharacter(0)"),
        ("StandardRaw", "my", 10, "InvalidCharacter(0)"),
        ("HexRaw", "cp", 10, "InvalidCharacter(0)"),
        ("Standard", "MZ\r\nAAAA", 10, "InvalidCharacter(2)"),
        ("StandardRaw", "é", 10, "InvalidCharacter(0)"),
        ("HexRaw", "", -1, "InvalidLimit(-1)"),
    ] {
        writeln!(source,"    print(encoding:base32_decode_limited({input:?}, encoding:Base32Mode.{mode}, {cap}))").unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    source.push_str("    print(encoding:base32_decode_limited(\"AAAAAAAA\", encoding:Base32Mode.Standard, 5))\n    print(encoding:base32_decode_limited(\"AAAAAAAA\", encoding:Base32Mode.Hex, 5))\n");
    expected.push_str("Ok([0, 0, 0, 0, 0])\nOk([82, 148, 165, 41, 74])\n");
    // All possible final symbol values for each legal partial quantum.
    for (mode, alphabet, padded) in [
        ("Standard", b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567", true),
        ("StandardRaw", b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567", false),
        ("Hex", b"0123456789ABCDEFGHIJKLMNOPQRSTUV", true),
        ("HexRaw", b"0123456789ABCDEFGHIJKLMNOPQRSTUV", false),
    ] {
        let zero = char::from(alphabet[0]);
        for symbols in [2, 4, 5, 7] {
            let bytes = symbols * 5 / 8;
            let rest = symbols * 5 % 8;
            for (index, &symbol) in alphabet.iter().enumerate() {
                let mut encoded = zero.to_string().repeat(symbols - 1);
                encoded.push(char::from(symbol));
                if padded {
                    encoded.push_str(&"=".repeat(8 - symbols));
                }
                writeln!(source,"    print(encoding:base32_decode_limited({encoded:?}, encoding:Base32Mode.{mode}, {bytes}))").unwrap();
                if index & ((1 << rest) - 1) == 0 {
                    let mut raw = vec![0; bytes];
                    raw[bytes - 1] = (index >> rest) as u8;
                    writeln!(expected, "Ok({raw:?})").unwrap();
                } else {
                    writeln!(expected, "Err(NonZeroRestBits({}))", symbols - 1).unwrap();
                }
            }
        }
    }
    let project = Project::new("base32-four-variants");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        let actual = String::from_utf8_lossy(&result.stdout);
        assert_eq!(
            actual.lines().count(),
            expected.lines().count(),
            "{profile}"
        );
        for (i, (a, b)) in actual.lines().zip(expected.lines()).enumerate() {
            assert_eq!(a, b, "{profile}: row {i}");
        }
    }
}

#[test]
fn base32_variants_actual_rlib_allocation() {
    use std::process::Command;
    for profile in ["dev", "prod"] {
        let project = Project::new(&format!("base32-variants-alloc-{profile}"));
        project.write("main.phos","import probe:codec_encoding as encoding\n\ndef main():\n    print(encoding:base32_decode_limited(\"\", encoding:Base32Mode.HexRaw, 0))\n");
        let output = project.invoke_probe(&["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        let cache = project.0.join("cache/std");
        let lib = std::fs::read_dir(cache.join("pkgs/probe__codec_encoding"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "rlib"))
            .unwrap();
        project.write(
            "consumer.rs",
            include_str!("../.dev/references/base32_variants_alloc.rs"),
        );
        let output = Command::new("rustc")
            .current_dir(&project.0)
            .args(["--edition=2024", "consumer.rs", "--extern"])
            .arg(format!("lib={}", lib.display()))
            .arg("-L")
            .arg(format!("dependency={}", cache.join("runtime").display()))
            .output()
            .unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
        let output = Command::new(project.0.join("consumer")).output().unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
        eprintln!(
            "{profile} base32: {}",
            String::from_utf8_lossy(&output.stdout)
        );
    }
}

#[test]
fn encoding_checked_sizes_and_atomic_into() {
    let mut source = String::from("import \"phos_libs\":codec_encoding as encoding\n\ndef main():\n");
    let mut expected = String::new();
    let mut case = 0;
    for (radix, fixture, input_quantum, output_quantum, bits) in [
        (
            "base64",
            include_str!("../.dev/references/base64_variants.psv"),
            3i128,
            4i128,
            6i128,
        ),
        (
            "base32",
            include_str!("../.dev/references/base32_variants.psv"),
            5,
            8,
            5,
        ),
    ] {
        let type_name = if radix == "base64" {
            "Base64Mode"
        } else {
            "Base32Mode"
        };
        let modes = if radix == "base64" {
            ["Standard", "StandardRaw", "Url", "UrlRaw"]
        } else {
            ["Standard", "StandardRaw", "Hex", "HexRaw"]
        };
        for mode in modes {
            let padded = !mode.ends_with("Raw");
            let mut sizes = vec![
                i64::MIN,
                -1,
                0,
                1,
                2,
                3,
                4,
                5,
                6,
                7,
                8,
                9,
                10,
                1024,
                i64::MAX - 1,
                i64::MAX,
            ];
            let pivot = (i128::from(i64::MAX) / output_quantum) * input_quantum;
            for delta in -1..=4 {
                sizes.push((pivot + delta) as i64);
            }
            for size in sizes {
                let v = if size == i64::MIN {
                    "(-9223372036854775807 - 1)".to_owned()
                } else {
                    size.to_string()
                };
                let full = i128::from(size).div_euclid(input_quantum);
                let rest = i128::from(size).rem_euclid(input_quantum);
                let tail = if rest == 0 {
                    0
                } else if padded {
                    output_quantum
                } else {
                    (rest * 8 + bits - 1) / bits
                };
                let len = full * output_quantum + tail;
                writeln!(
                    source,
                    "    print(encoding:{radix}_encoded_len({v}, encoding:{type_name}.{mode}))"
                )
                .unwrap();
                if size < 0 {
                    writeln!(expected, "Err(NegativeLength({size}))").unwrap();
                } else if len > i128::from(i64::MAX) {
                    expected.push_str("Err(Overflow)\n");
                } else {
                    writeln!(expected, "Ok({len})").unwrap();
                }
                writeln!(source,"    print(encoding:{radix}_decoded_upper_bound({v}, encoding:{type_name}.{mode}))").unwrap();
                let tail = i128::from(size).rem_euclid(output_quantum);
                let invalid = if padded {
                    tail != 0
                } else if radix == "base64" {
                    tail == 1
                } else {
                    matches!(tail, 1 | 3 | 6)
                };
                if size < 0 {
                    writeln!(expected, "Err(NegativeLength({size}))").unwrap();
                } else if invalid {
                    writeln!(expected, "Err(InvalidQuantumLength({size}))").unwrap();
                } else {
                    writeln!(
                        expected,
                        "Ok({})",
                        i128::from(size) / output_quantum * input_quantum + tail * bits / 8
                    )
                    .unwrap();
                }
            }
            let rows: Vec<_> = fixture
                .lines()
                .filter(|line| line.starts_with(&format!("{mode}|")))
                .collect();
            for (index, line) in rows.iter().enumerate() {
                if index > 9 && index + 1 != rows.len() {
                    continue;
                }
                let fields: Vec<_> = line.split('|').collect();
                let raw: Vec<u8> = (0..fields[1].len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&fields[1][i..i + 2], 16).unwrap())
                    .collect();
                let encoded = fields[2];
                writeln!(source, "    input_{case} List[U8] := {raw:?}").unwrap();
                for extra in [0, 2] {
                    let enc_dest = vec![165u8; encoded.len() + extra];
                    let raw_dest = vec![165u8; raw.len() + extra];
                    writeln!(source,"    buffer_{case}_{extra} List[U8] := {enc_dest:?}\n    print(encoding:{radix}_encode_into(input_{case}, encoding:{type_name}.{mode}, buffer_{case}_{extra}!mut))\n    print(buffer_{case}_{extra})").unwrap();
                    let mut enc_expected = encoded.as_bytes().to_vec();
                    enc_expected.extend(vec![165; extra]);
                    writeln!(expected, "Ok({})\n{enc_expected:?}", encoded.len()).unwrap();
                    writeln!(source,"    decoded_{case}_{extra} List[U8] := {raw_dest:?}\n    print(encoding:{radix}_decode_into({encoded:?}, encoding:{type_name}.{mode}, decoded_{case}_{extra}!mut))\n    print(decoded_{case}_{extra})").unwrap();
                    let mut out = raw.clone();
                    out.extend(vec![165; extra]);
                    writeln!(expected, "Ok({})\n{out:?}", raw.len()).unwrap();
                }
                if !raw.is_empty() {
                    let enc_short = vec![165u8; encoded.len() - 1];
                    let raw_short = vec![165u8; raw.len() - 1];
                    writeln!(source,"    shortenc_{case} List[U8] := {enc_short:?}\n    print(encoding:{radix}_encode_into(input_{case}, encoding:{type_name}.{mode}, shortenc_{case}!mut))\n    print(shortenc_{case})\n    shortdec_{case} List[U8] := {raw_short:?}\n    print(encoding:{radix}_decode_into({encoded:?}, encoding:{type_name}.{mode}, shortdec_{case}!mut))\n    print(shortdec_{case})").unwrap();
                    writeln!(expected,"Err(DestinationTooSmall({}, {}))\n{enc_short:?}\nErr(DestinationTooSmall({}, {}))\n{raw_short:?}",encoded.len(),encoded.len()-1,raw.len(),raw.len()-1).unwrap();
                }
                case += 1;
            }
        }
    }
    source.push_str("    sentinel List[U8] := [42, 42, 42, 42, 42, 42, 42, 42]\n    short List[U8] := [42]\n    slicesource List[U8] := [99, 102, 111, 111, 99]\n    print(encoding:base64_encode_into(slicesource[1..4], encoding:Base64Mode.Standard, sentinel[2..6]!mut))\n    print(sentinel)\n    print(slicesource)\n    print(encoding:base64_decode_into(\"Zm9vZh==\", encoding:Base64Mode.Standard, short!mut))\n    print(short)\n    print(encoding:base32_decode_into(\"MZXW6YTBMZ======\", encoding:Base32Mode.Standard, sentinel!mut))\n    print(sentinel)\n    print(encoding:base64_decode_into(\"Zm9v!AAA\", encoding:Base64Mode.Standard, sentinel!mut))\n    print(sentinel)\n    print(encoding:base32_decode_into(\"MY======\", encoding:Base32Mode.StandardRaw, sentinel!mut))\n    print(sentinel)\n");
    expected.push_str("Ok(4)\n[42, 42, 90, 109, 57, 118, 42, 42]\n[99, 102, 111, 111, 99]\nErr(Base64LimitErr(NonZeroRestBits(5)))\n[42]\nErr(Base32LimitErr(NonZeroRestBits(9)))\n[42, 42, 90, 109, 57, 118, 42, 42]\nErr(Base64LimitErr(InvalidCharacter(4)))\n[42, 42, 90, 109, 57, 118, 42, 42]\nErr(Base32LimitErr(InvalidPadding(2)))\n[42, 42, 90, 109, 57, 118, 42, 42]\n");
    let project = Project::new("encoding-into");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        let actual = String::from_utf8_lossy(&result.stdout);
        assert_eq!(actual.lines().count(), expected.lines().count());
        for (i, (a, b)) in actual.lines().zip(expected.lines()).enumerate() {
            assert_eq!(a, b, "{profile}: row {i}");
        }
    }
    let overlap = Project::new("encoding-into-overlap");
    overlap.write("main.phos","import \"phos_libs\":codec_encoding as encoding\n\ndef main():\n    data List[U8] := [1,2,3,4]\n    print(encoding:base64_encode_into(data[0..2], encoding:Base64Mode.UrlRaw, data[1..4]!mut))\n");
    for profile in ["dev", "prod"] {
        assert!(
            !overlap
                .invoke("run", &["main.phos", "-p", profile])
                .status
                .success()
        );
    }
}

#[test]
fn encoding_into_actual_rlib_no_allocations() {
    use std::process::Command;
    for profile in ["dev", "prod"] {
        let project = Project::new(&format!("encoding-into-alloc-{profile}"));
        project.write("main.phos","import probe:codec_encoding as encoding\n\ndef main():\n    print(encoding:base64_encoded_len(0, encoding:Base64Mode.UrlRaw))\n");
        let output = project.invoke_probe(&["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        let cache = project.0.join("cache/std");
        let lib = std::fs::read_dir(cache.join("pkgs/probe__codec_encoding"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "rlib"))
            .unwrap();
        project.write(
            "base64_variants.psv",
            include_str!("../.dev/references/base64_variants.psv"),
        );
        project.write(
            "base32_variants.psv",
            include_str!("../.dev/references/base32_variants.psv"),
        );
        project.write(
            "consumer.rs",
            include_str!("../.dev/references/encoding_into_alloc.rs"),
        );
        let output = Command::new("rustc")
            .current_dir(&project.0)
            .args(["--edition=2024", "consumer.rs", "--extern"])
            .arg(format!("lib={}", lib.display()))
            .arg("-L")
            .arg(format!("dependency={}", cache.join("runtime").display()))
            .output()
            .unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
        let output = Command::new(project.0.join("consumer")).output().unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
    }
}

#[test]
fn encoding_stream_boundaries_match_go_vectors_in_dev_and_prod() {
    let mut source = include_str!("../.dev/references/encoding_stream.phos").to_owned();
    source.push_str("\ndef run() -> Result[None, encoding:EncodingStreamErr]:\n");
    let mut expected = String::new();
    let mut cases = 0;
    for (radix, type_name, fixture) in [
        (
            "base64",
            "Base64Mode",
            include_str!("../.dev/references/base64_variants.psv"),
        ),
        (
            "base32",
            "Base32Mode",
            include_str!("../.dev/references/base32_variants.psv"),
        ),
    ] {
        for line in fixture.lines() {
            let fields: Vec<_> = line.split('|').collect();
            // Every partial quantum and multiple complete quanta, plus repeated empty inputs.
            if fields[1].len() > 30 {
                continue;
            }
            let mode = fields[0];
            let raw: Vec<u8> = (0..fields[1].len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&fields[1][i..i + 2], 16).unwrap())
                .collect();
            let encoded = fields[2].as_bytes();
            for (chunk, cap) in [(1, 1), (3, 2), (9, 8)] {
                writeln!(source, "    input_{cases} List[U8] := {raw:?}\n    encoded_{cases} List[U8] := {encoded:?}\n    en_{cases} := encoding:{radix}_encoder(encoding:{type_name}.{mode}, {})?\n    de_{cases} := encoding:{radix}_decoder(encoding:{type_name}.{mode}, {})?\n    print(encode_chunks(en_{cases}!mut, input_{cases}, {chunk}, {cap}))\n    print(decode_chunks(de_{cases}!mut, encoded_{cases}, {chunk}, {cap}))", encoded.len(), raw.len()).unwrap();
                writeln!(expected, "{encoded:?}\n{raw:?}").unwrap();
                cases += 1;
            }
        }
    }
    source.push_str("    return None\n\ndef main():\n    print(run())\n");
    expected.push_str("Ok(())\n");
    assert!(cases > 200);
    let project = Project::new("encoding-stream-boundaries");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        let actual = String::from_utf8_lossy(&output.stdout);
        assert_eq!(actual.lines().count(), expected.lines().count());
        for (index, (got, want)) in actual.lines().zip(expected.lines()).enumerate() {
            assert_eq!(got, want, "{profile}, row {index}");
        }
    }
}

#[test]
fn encoding_stream_progress_errors_and_mime_in_dev_and_prod() {
    let project = Project::new("encoding-stream-errors");
    project.write(
        "main.phos",
        include_str!("../.dev/references/encoding_stream_errors.phos"),
    );
    let expected = "Progress(1, 0)\nProgress(3, 1)\n[102]\nFinished(0)\nFinished(0)\nFailed(0, 0, InvalidState)\nProgress(2, 1)\nFailed(0, 0, NonZeroRestBits(1))\nFailed(0, 0, InvalidState)\nProgress(4, 1)\nFailed(0, 0, InvalidPadding(2))\nProgress(3, 1)\nFailed(0, 0, InvalidLength(3))\nFailed(1, 0, OutputLimitExceeded(0))\nProgress(1, 0)\nProgress(0, 1)\n[90]\nFailed(0, 2, OutputLimitExceeded(3))\n[103, 61, 165, 165, 165, 165, 165, 165]\nFailed(0, 0, InvalidState)\nProgress(4, 3)\nFailed(0, 0, InvalidCharacter(4))\nFailed(2, 1, NonZeroRestBits(1))\nProgress(1, 0)\nFailed(0, 0, InvalidLength(1))\nOk(())\n";
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
    let project = Project::new("base64-mime");
    let mut source = String::from("import \"phos_libs\":codec_encoding as encoding\n\ndef main():\n");
    let mut expected = String::new();
    for length in [0, 1, 56, 57, 58, 114, 115, 173] {
        let raw: Vec<u8> = (0..length).map(|i| (i * 13 + 251) as u8).collect();
        let encoded = base64_reference(&raw);
        let wrapped = encoded
            .as_bytes()
            .chunks(76)
            .map(|s| std::str::from_utf8(s).unwrap())
            .collect::<Vec<_>>()
            .join("\r\n");
        let size = wrapped.len();
        writeln!(source, "    data_{length} List[U8] := {raw:?}\n    print(encoding:base64_encode_mime(data_{length}, {size}))").unwrap();
        writeln!(expected, "Ok({wrapped:?})").unwrap();
        if size > 0 {
            writeln!(
                source,
                "    print(encoding:base64_encode_mime(data_{length}, {}))",
                size - 1
            )
            .unwrap();
            writeln!(expected, "Err(OutputLimitExceeded({}))", size - 1).unwrap();
        }
        if length == 58 {
            writeln!(source, "    print(encoding:base64_decode_limited({wrapped:?}, encoding:Base64Mode.Standard, {length}))").unwrap();
            writeln!(expected, "Err(InvalidLength({size}))").unwrap();
        }
    }
    source
        .push_str("    empty List[U8] := []\n    print(encoding:base64_encode_mime(empty, -1))\n");
    expected.push_str("Err(InvalidLimit(-1))\n");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn mime_decoder_explicit_policy_offsets_and_atomic_one_shot() {
    let project = Project::new("mime-decoder-policy");
    let mut source = String::from("import \"phos_libs\":codec_encoding as encoding\n\ndef main():\n");
    let cases: &[(&[u8], i64, &str)] = &[
        (b"", 0, "Ok([])"),
        (b"\t \r\n\r\n", 0, "Ok([])"),
        (b"Z g =\r\n=\t ", 1, "Ok([102])"),
        (b"Zm9v\r\n", 3, "Ok([102, 111, 111])"),
        (b"Zg==", -1, "Err(InvalidLimit(-1))"),
        (b"Zg==", 0, "Err(OutputLimitExceeded(0))"),
        (b"Zg\n==", 1, "Err(InvalidLineEnding(2))"),
        (b"Zg\r==", 1, "Err(InvalidLineEnding(2))"),
        (b"Zg==\r", 1, "Err(InvalidLineEnding(4))"),
        (b"Z h \r\n==", 1, "Err(NonZeroRestBits(2))"),
        (b"Zg=\r\nA", 2, "Err(InvalidPadding(2))"),
        (b"Zg= \r\n", 1, "Err(InvalidLength(6))"),
        (b"Zg?=", 1, "Err(InvalidCharacter(2))"),
        (b"Zg\x80=", 1, "Err(InvalidCharacter(2))"),
        (b"Zg-=", 1, "Err(InvalidCharacter(2))"),
        (b"Zg=== ", 1, "Err(InvalidPadding(4))"),
        (b"=AAA", 3, "Err(InvalidPadding(0))"),
    ];
    let mut expected = String::new();
    for (bytes, cap, result) in cases {
        writeln!(
            source,
            "    print(encoding:base64_decode_mime({bytes:?}, {cap}))"
        )
        .unwrap();
        writeln!(expected, "{result}").unwrap();
    }
    for octet in 0_u8..=255 {
        let wire = [octet, b'g', b'=', b'='];
        writeln!(
            source,
            "    print(encoding:base64_decode_mime({wire:?}, 1))"
        )
        .unwrap();
        if let Some(value) = ALPHABET.iter().position(|&b| b == octet) {
            writeln!(expected, "Ok([{}])", (value << 2) | 2).unwrap();
        } else {
            let error = match octet {
                b' ' | b'\t' => "InvalidPadding(2)",
                b'\r' | b'\n' => "InvalidLineEnding(0)",
                b'=' => "InvalidPadding(0)",
                _ => "InvalidCharacter(0)",
            };
            writeln!(expected, "Err({error})").unwrap();
        }
    }
    let line = vec![b'A'; 76];
    let mut over = line.clone();
    over.push(b' ');
    writeln!(
        source,
        "    print(encoding:base64_decode_mime({line:?}, 57))"
    )
    .unwrap();
    writeln!(expected, "Ok({:?})", vec![0_u8; 57]).unwrap();
    writeln!(
        source,
        "    print(encoding:base64_decode_mime({over:?}, 57))"
    )
    .unwrap();
    expected.push_str("Err(LineTooLong(76))\n");
    source.push_str(
        "    print(encoding:base64_decode_limited(\"Z g=\", encoding:Base64Mode.Standard, 2))\n",
    );
    expected.push_str("Err(InvalidCharacter(1))\n");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn mime_stream_raw_positions_progress_and_poisoning() {
    let project = Project::new("mime-stream");
    project.write("main.phos", include_str!("../.dev/references/mime_stream.phos"));
    let expected = concat!(
        "Progress(3, 0)\nProgress(1, 0)\nProgress(4, 1)\n[102, 165, 165]\nProgress(2, 0)\nFinished(0)\nFinished(0)\nFailed(0, 0, InvalidState)\n",
        "Progress(3, 1)\nFailed(0, 0, InvalidLineEnding(2))\nFailed(0, 0, InvalidState)\n",
        "Progress(6, 1)\nFailed(0, 0, NonZeroRestBits(4))\nFailed(0, 0, InvalidState)\n",
        "Progress(6, 1)\nFailed(0, 0, InvalidPadding(2))\n",
        "Failed(3, 0, OutputLimitExceeded(0))\n[102, 165, 165]\n",
        "Progress(1, 0)\nFailed(0, 0, InvalidLineEnding(0))\nFailed(0, 0, InvalidState)\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn mime_decoder_actual_rlib_allocation_and_chunk_boundaries() {
    use std::process::Command;
    for profile in ["dev", "prod"] {
        let project = Project::new(&format!("mime-alloc-{profile}"));
        project.write(
            "main.phos",
            "import probe:codec_encoding as encoding\n\ndef main():\n    print(encoding:base64_decode_mime([], 0))\n",
        );
        let output = project.invoke_probe(&["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        let cache = project.0.join("cache/std");
        let lib = std::fs::read_dir(cache.join("pkgs/probe__codec_encoding"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "rlib"))
            .unwrap();
        project.write(
            "base64_variants.psv",
            include_str!("../.dev/references/base64_variants.psv"),
        );
        project.write(
            "consumer.rs",
            include_str!("../.dev/references/mime_decode_alloc.rs"),
        );
        let output = Command::new("rustc")
            .current_dir(&project.0)
            .args(["--edition=2024", "consumer.rs", "--extern"])
            .arg(format!("lib={}", lib.display()))
            .arg("-L")
            .arg(format!("dependency={}", cache.join("runtime").display()))
            .output()
            .unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
        let output = Command::new(project.0.join("consumer")).output().unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
    }
}
