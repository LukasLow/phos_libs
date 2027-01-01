use super::cli_project::Project;
use std::fmt::Write;

// Reference encoder: RFC 1951 stored block header and little-endian lengths.
fn stored_block(payload: &[u8], final_block: bool, padding: u8) -> Vec<u8> {
    let len = u16::try_from(payload.len()).unwrap();
    let mut result = vec![(padding & 0xf8) | u8::from(final_block)];
    result.extend(len.to_le_bytes());
    result.extend((!len).to_le_bytes());
    result.extend(payload);
    result
}

#[test]
fn compression_stored_blocks_match_reference() {
    let project = Project::new("compression-stored");
    // Maximal LEN, all byte values, multiple blocks, empty blocks and padding.
    let expected: Vec<u8> = (0..70_000_u32).map(|i| (i * 41) as u8).collect();
    let mut stream = stored_block(&[], false, 0xf8);
    stream.extend(stored_block(&expected[..65_535], false, 0xa8));
    stream.extend(stored_block(&expected[65_535..], false, 0));
    stream.extend(stored_block(&[], true, 0xf8));
    std::fs::write(project.0.join("compressed.bin"), &stream).unwrap();
    std::fs::write(project.0.join("expected.bin"), &expected).unwrap();
    let mut source = String::from(
        r#"from "phos_libs":archive_compression import decode_stored, CompressionErr

type AppErr one:
    from CompressionErr

def wrapped(data Slice[U8]) -> Result[List[U8], AppErr]:
    return decode_stored(data, 0)?

def main():
    input := @embed("compressed.bin")
    expected := @embed("expected.bin")
    result := decode_stored(input, 70000) || []
    print(result == expected)
    print(len(input))
    print(decode_stored(input, 69999))
    print(decode_stored(input, -1))
    full List[U8] := [99, 1, 1, 0, 254, 255, 65, 99]
    print(decode_stored(full[1..7], 1))
    print(full)
    print(wrapped(full[1..7]))
    print(decode_stored([1, 0, 0, 255, 255], 0))
"#,
    );
    let mut expected_output = format!(
        "true\n{}\nErr(OutputLimitExceeded)\nErr(InvalidLimit)\nOk([65])\n[99, 1, 1, 0, 254, 255, 65, 99]\nErr(CompressionErr(OutputLimitExceeded))\nOk([])\n",
        stream.len()
    );
    let valid = stored_block(&[1, 2, 3], true, 0);
    for shortened in 0..valid.len() {
        let bytes = &valid[..shortened];
        let suffix = if bytes.is_empty() {
            "[]".to_owned()
        } else {
            format!("{bytes:?}")
        };
        writeln!(source, "    print(decode_stored({suffix}, 3))").unwrap();
        expected_output.push_str("Err(Truncated)\n");
    }
    for (bytes, error) in [
        (vec![1, 1, 0, 255, 255, 1], "InvalidLengthComplement"),
        (vec![0, 0, 0, 255, 255], "Truncated"),
        (vec![1, 0, 0, 255, 255, 0], "TrailingData"),
        (vec![3, 0], "UnsupportedBlockType"),
        (vec![5, 0], "UnsupportedBlockType"),
        (vec![7, 0], "UnsupportedBlockType"),
    ] {
        writeln!(source, "    print(decode_stored({bytes:?}, 8))").unwrap();
        writeln!(expected_output, "Err({error})").unwrap();
    }
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected_output,
            "{profile}"
        );
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
    }
}

#[test]
fn compression_stored_many_empty_and_short_blocks() {
    let project = Project::new("compression-many");
    // Match the independently checked Go fixture, but do not require Go in CI.
    // 4096 groups, each with three empty blocks followed by 1..=3 data bytes.
    // The final one-byte block is precisely the byte beyond the smaller limit.
    let mut stream = Vec::new();
    let mut expected = Vec::new();
    for group in 0..4096_u32 {
        for _ in 0..3 {
            stream.extend(stored_block(&[], false, 0xf8));
        }
        let payload: Vec<u8> = (0..=group % 3)
            .map(|index| (group * 41 + index * 17) as u8)
            .collect();
        stream.extend(stored_block(&payload, false, 0xa8));
        expected.extend(payload);
    }
    stream.extend(stored_block(&[170], true, 0xf8));
    expected.push(170);
    assert_eq!(expected.len(), 8192);
    assert_eq!(stream.len(), 90117);

    let mut empty = Vec::new();
    for _ in 0..16_384 {
        empty.extend(stored_block(&[], false, 0xf8));
    }
    empty.extend(stored_block(&[], true, 0));
    std::fs::write(project.0.join("compressed.bin"), &stream).unwrap();
    std::fs::write(project.0.join("expected.bin"), &expected).unwrap();
    std::fs::write(project.0.join("empty.bin"), &empty).unwrap();
    project.write(
        "app.phos",
        r#"from "phos_libs":archive_compression import decode_stored

def main():
    input := @embed("compressed.bin")
    expected := @embed("expected.bin")
    empty := @embed("empty.bin")
    result := decode_stored(input, len(expected)) || []
    print(result == expected)
    print(len(result))
    print(decode_stored(input, len(expected) - 1))
    print(decode_stored(empty, 0))
"#,
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "true\n8192\nErr(OutputLimitExceeded)\nOk([])\n",
            "{profile}"
        );
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
    }
}
