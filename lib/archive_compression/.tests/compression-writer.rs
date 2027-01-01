use super::cli_project::Project;
use std::fmt::Write;

fn expected_stored(count: usize, chunk: usize) -> Vec<u8> {
    let input: Vec<_> = (0..count).map(|i| [0, 1, 255, 42][i % 4]).collect();
    let mut result = Vec::new();
    for offered in input.chunks(chunk) {
        for block in offered.chunks(65535) {
            let len = u16::try_from(block.len()).unwrap();
            result.push(0);
            result.extend(len.to_le_bytes());
            result.extend((!len).to_le_bytes());
            result.extend(block);
        }
    }
    result.extend([1, 0, 0, 255, 255]);
    result
}

#[test]
fn compression_stored_writer_small_destinations_and_full_block_boundary() {
    let p = Project::new("compression-stored-writer");
    p.write(
        "main.phos",
        include_str!("../.dev/references/compression_stored_writer.phos"),
    );
    let mut expected = String::new();
    for (count, chunk) in [(0, 1), (3, 3), (8, 1), (12, 7), (65536, 65536)] {
        writeln!(expected, "true\n{:?}\ntrue", expected_stored(count, chunk)).unwrap();
    }
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(
            out.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let actual = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            actual.len(),
            expected.len(),
            "{profile}: unexpected stdout length"
        );
        assert!(
            actual == expected,
            "{profile}: raw stored bytes or roundtrip differ"
        );
    }
}

#[test]
fn compression_stored_writer_limits_partial_finish_and_terminal_states() {
    let p = Project::new("compression-stored-writer-errors");
    p.write(
        "main.phos",
        include_str!("../.dev/references/compression_stored_writer_errors.phos"),
    );
    let expected = concat!(
        "Err(InvalidLimit)\nErr(InvalidLimit)\n",
        "Failed(0, 0, OutputLimitExceeded)\n[165, 165, 165, 165, 165, 165, 165, 165]\nFailed(0, 0, InvalidState)\n",
        "Progress(0, 0)\nFailed(0, 0, OutputLimitExceeded)\n[165, 165, 165, 165, 165, 165, 165, 165]\nFailed(0, 0, InvalidState)\n",
        "Failed(0, 0, InputLimitExceeded)\n[165, 165, 165, 165, 165, 165, 165, 165]\nFailed(0, 0, InvalidState)\n",
        "Progress(0, 2)\n[0, 3]\nFailed(0, 0, IncompleteInput)\nFailed(0, 0, InvalidState)\n",
        "Progress(0, 0)\nFailed(0, 0, InvalidState)\nProgress(0, 2)\n[1, 0]\nFinished(3)\n[0, 255, 255, 165, 165, 165, 165, 165]\nFinished(0)\nFailed(0, 0, InvalidState)\n",
        "Failed(65535, 65540, InputLimitExceeded)\n[165, 165, 165, 165, 165, 165, 165, 165, 165, 165, 165]\nFailed(0, 0, InvalidState)\n",
        "Failed(65535, 65540, OutputLimitExceeded)\n[165, 165, 165, 165, 165, 165, 165, 165, 165, 165, 165]\nFailed(0, 0, InvalidState)\n",
        "Progress(3, 8)\nFinished(5)\nFailed(0, 0, InputLimitExceeded)\nFailed(0, 0, OutputLimitExceeded)\nFailed(0, 0, InvalidState)\n"
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}
