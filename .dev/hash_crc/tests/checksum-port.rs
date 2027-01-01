use super::cli_project::Project;
use std::fmt::Write;

// Independent, most-significant-bit-first implementation using the normal
// polynomial, with reflection at the input and output rather than the
// right-shifting reflected polynomial used by the Phos implementation.
fn reference(data: &[u8]) -> u32 {
    reference_update(0, data)
}

fn reference_update(previous: u32, data: &[u8]) -> u32 {
    let mut register = (!previous).reverse_bits();
    for byte in data {
        register ^= u32::from(byte.reverse_bits()) << 24;
        for _ in 0..8 {
            let high = register & 0x8000_0000 != 0;
            register <<= 1;
            if high {
                register ^= 0x04C1_1DB7;
            }
        }
    }
    !register.reverse_bits()
}

#[test]
fn crc32_agrees_with_reference_for_whole_and_incremental_inputs() {
    assert_eq!(reference(b""), 0);
    assert_eq!(reference(b"123456789"), 0xCBF4_3926);
    let all: Vec<u8> = (0..=255).collect();
    let fixture: Vec<u8> = (0..513).map(|i| ((i * 73 + 19) % 256) as u8).collect();
    let cases: &[&[u8]] = &[b"", b"123456789", &[0], &[255], &all, &fixture];
    let mut source = String::from("import \"phos_libs\":hash_crc as checksum\n\ndef main():\n");
    let mut expected = String::new();
    for (index, data) in cases.iter().enumerate() {
        let crc = reference(data);
        writeln!(source, "    data_{index} List[U8] := {data:?}").unwrap();
        writeln!(source, "    print(checksum:crc32(data_{index}))").unwrap();
        writeln!(expected, "{crc}").unwrap();
        // Reusing the list confirms that the public function only borrows it.
        writeln!(source, "    print(checksum:crc32(data_{index}))").unwrap();
        writeln!(expected, "{crc}").unwrap();
        let stride = if data.len() > 9 { 31 } else { 1 };
        for split in (0..data.len()).step_by(stride).chain([data.len()]) {
            writeln!(
                source,
                "    part_{index}_{split} := checksum:crc32(data_{index}[0..{split}])"
            )
            .unwrap();
            writeln!(
                source,
                "    print(checksum:crc32_update(part_{index}_{split}, data_{index}[{split}..{}]))",
                data.len()
            )
            .unwrap();
            writeln!(expected, "{crc}").unwrap();
        }
    }
    // Check each possible low/high nibble combination as a single byte,
    // from a fresh stream and from an independent nonzero finalized CRC.
    for value in 0..=u8::MAX {
        writeln!(source, "    print(checksum:crc32([{value}]))").unwrap();
        writeln!(expected, "{}", reference(&[value])).unwrap();
        writeln!(
            source,
            "    print(checksum:crc32_update(305419896, [{value}]))"
        )
        .unwrap();
        writeln!(expected, "{}", reference_update(0x1234_5678, &[value])).unwrap();
    }
    source.push_str("    rolling U32 := 0\n");
    for chunk in fixture.chunks(19) {
        writeln!(
            source,
            "    rolling = checksum:crc32_update(rolling, {chunk:?})"
        )
        .unwrap();
        writeln!(source, "    rolling = checksum:crc32_update(rolling, [])").unwrap();
    }
    source.push_str("    print(rolling)\n");
    writeln!(expected, "{}", reference(&fixture)).unwrap();

    for seed in [0_u32, 1, 0x8000_0000, u32::MAX, 0x1234_5678] {
        writeln!(source, "    print(checksum:crc32_update({seed}, []))").unwrap();
        writeln!(expected, "{seed}").unwrap();
        writeln!(source, "    print(checksum:crc32_update({seed}, {all:?}))").unwrap();
        writeln!(expected, "{}", reference_update(seed, &all)).unwrap();
    }

    source.push_str("    wrapped List[U8] := [255, 49, 50, 51, 52, 53, 54, 55, 56, 57, 0]\n");
    source.push_str("    view Slice[U8] := wrapped[1..10]\n");
    source.push_str("    print(checksum:crc32(view))\n    print(checksum:crc32(view[2..7]))\n");
    writeln!(expected, "{}", reference(b"123456789")).unwrap();
    writeln!(expected, "{}", reference(b"34567")).unwrap();

    let project = Project::new("checksum-crc32");
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
    }
}

#[test]
fn crc32_portable_and_dispatched_paths_agree_on_unaligned_tails() {
    let project = Project::new("checksum-paths");
    // Import the fallback as a local module so ARM hosts exercise it too.
    let module = include_str!("../../../lib/hash_crc/crc32_update.phos");
    project.write("portable.phos", module);
    let bytes: Vec<u8> = (0..=255).collect();
    let mut source = format!(
        "import \"phos_libs\":hash_crc as checksum\nimport .portable\n\ndef main():\n    data List[U8] := {bytes:?}\n    seed U32 := 305419896\n"
    );
    let mut expected = String::new();
    for value in 0..=u8::MAX {
        writeln!(
            source,
            "    print(portable:crc32_software(seed, [{value}]))"
        )
        .unwrap();
        writeln!(expected, "{}", reference_update(0x1234_5678, &[value])).unwrap();
    }
    for len in (0..=24).chain([63, 64, 65, 255]) {
        let end = 1 + len;
        let crc = reference_update(0x1234_5678, &bytes[1..end]);
        for function in ["checksum:crc32_update", "portable:crc32_software"] {
            writeln!(source, "    print({function}(seed, data[1..{end}]))").unwrap();
            writeln!(expected, "{crc}").unwrap();
        }
    }
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}
