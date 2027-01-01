use super::cli_project::Project;

fn profiles(tag: &str, source: &str, verify: impl Fn(&str)) {
    let project = Project::new(tag);
    project.write("app.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{out:?}");
        verify(std::str::from_utf8(&out.stdout).unwrap());
    }
}

#[test]
fn handbook() {
    profiles(
        "diff-handbook",
        include_str!("examples-text-diff.md")
            .split_once("```phos\n")
            .unwrap()
            .1
            .split_once("```")
            .unwrap()
            .0,
        |output| {
            assert_eq!(
                output,
                "0.75\nOk([\"cat\", \"cut\"])\nErr(InvalidContext)\n--- a\n+++ b\n@@ -1,2 +1,2 @@\n oben\n-rot\n+blau\n\n"
            )
        },
    );
}

// Quadratic dynamic programming, independent of the diagonal frontier.
fn lcs(left: &[u8], right: &[u8]) -> usize {
    let mut table = vec![vec![0; right.len() + 1]; left.len() + 1];
    for (i, a) in left.iter().enumerate() {
        for (j, b) in right.iter().enumerate() {
            table[i + 1][j + 1] = if a == b {
                table[i][j] + 1
            } else {
                table[i][j + 1].max(table[i + 1][j])
            };
        }
    }
    table[left.len()][right.len()]
}

#[test]
fn shortest_scripts_for_binary_words() {
    // All pairs through length five, including ambiguous repeated tokens.
    let mut words: Vec<_> = (1..64)
        .map(|bits| format!("{bits:b}")[1..].to_string())
        .collect();
    // Cross both sides of the block boundary and force long interior runs
    // with uneven unmatched tails. The scalar LCS oracle is unchanged.
    for size in [31, 32, 33, 65] {
        let run = "0".repeat(size);
        words.push(format!("1{run}10"));
        words.push(format!("00{run}011"));
    }
    let source = r#"import "phos_libs":text_string as text
import "phos_libs":text_diff as diff

def main():
    words := WORDS
    for left in words:
        for right in words:
            old := text:code_points(left)
            new := text:code_points(right)
            spans := diff:compare(old, new) || []
            for part in spans:
                print(part.kind, part.old_start, part.old_end, part.new_start, part.new_end)
            score := diff:similarity(old, new) || -1.0
            print(score)
"#
    .replace("WORDS", &format!("{words:?}"));
    profiles("diff-scripts", &source, |output| {
        let mut lines = output.lines();
        for left in &words {
            for right in &words {
                let (mut old, mut new, mut matched) = (0, 0, 0);
                let mut last_equal = None;
                let score = loop {
                    let line = lines.next().unwrap();
                    if let Ok(value) = line.parse::<f64>() {
                        break value;
                    }
                    let (kind, coords) = line.split_once(' ').unwrap();
                    let [a, b, c, d]: [usize; 4] = coords
                        .split_whitespace()
                        .map(|x| x.parse().unwrap())
                        .collect::<Vec<_>>()
                        .try_into()
                        .unwrap();
                    assert_eq!((a, c), (old, new));
                    let removed = &left[a..b];
                    let added = &right[c..d];
                    let equal = kind == "Equal";
                    assert_ne!(last_equal, Some(equal), "{left} -> {right}");
                    last_equal = Some(equal);
                    match kind {
                        "Equal" => {
                            assert_eq!(removed, added);
                            assert!(!removed.is_empty());
                            matched += removed.len();
                        }
                        "Replace" => assert!(!removed.is_empty() && !added.is_empty()),
                        "Insert" => assert!(removed.is_empty() && !added.is_empty()),
                        "Remove" => assert!(!removed.is_empty() && added.is_empty()),
                        _ => panic!("unexpected kind {kind}"),
                    }
                    (old, new) = (b, d);
                };
                assert_eq!((old, new), (left.len(), right.len()));
                assert_eq!(
                    matched,
                    lcs(left.as_bytes(), right.as_bytes()),
                    "{left} -> {right}"
                );
                let expected = if old + new == 0 {
                    1.0
                } else {
                    (2 * matched) as f64 / (old + new) as f64
                };
                assert_eq!(score, expected, "{left} -> {right}");
            }
        }
        assert!(lines.next().is_none());
    });
}

#[test]
fn boundaries_and_ranking() {
    profiles(
        "diff-limits",
        r#"import "phos_libs":prim_core as core
import "phos_libs":text_string as text
import "phos_libs":text_diff as diff

def main():
    items := [9, 1, 2, 1, 9]
    print(diff:similarity(items[1..4], [1, 1]))
    print(diff:similarity(["é"], ["é"]))
    print(diff:close_matches("é", ["é", "ä", "é", "é"], 2, 1.0))
    print(diff:close_matches("", ["a", "", "ab"], 3, 0.0))
    print(diff:close_matches("😀x", ["xx", "xy", "😀y", "😀x"], 3, 0.5))
    print(diff:close_matches("cat", ["bat", "cut"], 1, 0.9))
    print(diff:close_matches("hi", ["hi"], 0, 0.0))
    print(diff:close_matches("hi", ["hi"], 257, 0.0))
    print(diff:close_matches("hi", ["hi"], 1, -0.1))
    print(diff:close_matches("hi", ["hi"], 1, 1.1))
    print(diff:close_matches("hi", ["hi"], 1, core:from_bits64(9221120237041090560)))
    print(diff:unified("", "", -1))
    print(diff:patch_lines("a\r\n\nb"))
    a_run := text:repeat("a", 70) || ""
    b_run := text:repeat("b", 50) || ""
    late := f"{a_run}!a"
    other := f"{b_run}!b"
    blocks := diff:compare(text:code_points(late), text:code_points(other)) || []
    for span in blocks:
        print(span.kind, span.old_start, span.old_end, span.new_start, span.new_end)
    # Multiple optimal paths across gaps, bordered by a common prefix and suffix.
    tied := diff:compare(text:code_points("KabPxxabZ"), text:code_points("KbaQyybaZ")) || []
    for span in tied:
        print(span.kind, span.old_start, span.old_end, span.new_start, span.new_end)
    left_run := text:repeat("a", 511) || ""
    right_run := text:repeat("b", 511) || ""
    left := f"{left_run}X!"
    right := f"{right_run}X?"
    beyond := f"b{right}"
    limit := diff:compare(text:code_points(left), text:code_points(right)) || []
    for span in limit:
        print(span.kind, span.old_start, span.old_end, span.new_start, span.new_end)
    print(diff:compare(text:code_points(left), text:code_points(beyond)))
    many := text:repeat("a", 100000) || ""
    changed := f"{many}b{many}"
    base := f"{many}a{many}"
    print(diff:similarity(text:code_points(base), text:code_points(changed)))
    long := text:repeat("a", 1048577) || ""
    print(diff:similarity(text:code_points(long), [1]))
    print(diff:close_matches("a", [long!copy], 1, 0.0))
    rows := text:repeat("\n", 262145) || ""
    print(diff:unified(rows, "", 3))
    prefix := text:repeat("\n", 262143) || ""
    last := f"{prefix}x"
    terminated := f"{last}\n"
    too_many := f"{terminated}y"
    print(diff:unified("", too_many, 0))
    row_patch := diff:unified(last, terminated, 0) || ""
    print(row_patch)
    edge_left := text:repeat("a", 512) || ""
    edge_right := text:repeat("b", 512) || ""
    print(diff:similarity(text:code_points(edge_left), text:code_points(edge_right)))
    lhs := text:repeat("a", 513) || ""
    rhs := text:repeat("b", 513) || ""
    print(diff:similarity(text:code_points(lhs), text:code_points(rhs)))
    print(diff:close_matches(lhs, [lhs!copy, rhs!copy], 1, 0.0))
    repeated := text:repeat("ab", 16384) || ""
    shifted := text:repeat("ba", 16384) || ""
    print(diff:similarity(text:code_points(repeated), text:code_points(shifted)))
    block := text:repeat("z", 1048576) || ""
    choices List[Str] := []
    for _index in 0..5:
        choices.append(block!copy)
    print(diff:close_matches(block, choices, 1, 1.0))
    oversized := text:repeat("a", 8388609) || ""
    print(diff:unified(oversized, "", 0))
    large := text:repeat("a", 8388606) || ""
    left_big := f"{large}\na"
    right_big := f"{large}\nb"
    byte_patch := diff:unified(left_big, right_big, 0) || ""
    print(byte_patch)
"#,
        |output| {
            assert_eq!(
                output,
                r#"Ok(0.8)
Ok(0.0)
Ok(["é", "é"])
Ok(["", "a", "ab"])
Ok(["😀x", "xx", "xy"])
Ok([])
Err(InvalidLimit)
Err(InvalidLimit)
Err(InvalidCutoff)
Err(InvalidCutoff)
Err(InvalidCutoff)
Err(InvalidContext)
Ok(["a\r\n", "\n", "b"])
Replace 0 70 0 50
Equal 70 71 50 51
Replace 71 72 51 52
Equal 0 1 0 1
Remove 1 2 1 1
Equal 2 3 1 2
Remove 3 6 2 2
Equal 6 7 2 3
Insert 7 7 3 6
Equal 7 8 6 7
Insert 8 8 7 8
Equal 8 9 8 9
Replace 0 511 0 511
Equal 511 512 511 512
Replace 512 513 512 513
Err(WorkLimit)
Ok(0.9999950000249999)
Err(InputLimit)
Err(InputLimit)
Err(InputLimit)
Err(InputLimit)
--- a
+++ b
@@ -262144 +262144 @@
-x
\ No newline at end of file
+x

Ok(0.0)
Err(WorkLimit)
Err(WorkLimit)
Ok(0.999969482421875)
Err(WorkLimit)
Err(InputLimit)
--- a
+++ b
@@ -2 +2 @@
-a
\ No newline at end of file
+b
\ No newline at end of file

"#
            )
        },
    );
}

// Interpret the emitted format without using the library's tokenization or spans.
// Verify both coordinates of each hunk and every removed or contextual byte.
fn parse_range(field: &str, sign: char) -> (usize, usize) {
    let range = field.strip_prefix(sign).unwrap();
    let (begin, count) = range.split_once(',').unwrap_or((range, "1"));
    let count = count.parse().unwrap();
    (
        begin.parse::<usize>().unwrap() - usize::from(count != 0),
        count,
    )
}

fn apply(before: &str, patch: &str) -> String {
    if patch.is_empty() {
        return before.to_owned();
    }
    let old: Vec<_> = before.split_inclusive('\n').collect();
    let mut lines = patch
        .strip_prefix("--- a\n+++ b\n")
        .unwrap()
        .split_inclusive('\n')
        .peekable();
    let mut cursor = 0;
    let mut result = Vec::new();
    while let Some(header) = lines.next() {
        let coords = header
            .strip_prefix("@@ ")
            .unwrap()
            .strip_suffix(" @@\n")
            .unwrap();
        let (left, right) = coords.split_once(' ').unwrap();
        let (begin, removed) = parse_range(left, '-');
        let (offset, added) = parse_range(right, '+');
        result.extend_from_slice(&old[cursor..begin]);
        assert_eq!(offset, result.len());
        cursor = begin;
        while lines.peek().is_some_and(|s| !s.starts_with("@@ ")) {
            let (tag, mut body) = lines.next().unwrap().split_at(1);
            if lines
                .next_if_eq(&"\\ No newline at end of file\n")
                .is_some()
            {
                body = body.strip_suffix('\n').unwrap();
            }
            assert!(matches!(tag, " " | "+" | "-"));
            if tag != "+" {
                assert_eq!(old[cursor], body);
                cursor += 1;
            }
            if tag != "-" {
                result.push(body);
            }
        }
        assert_eq!(cursor, begin + removed);
        assert_eq!(result.len(), offset + added);
    }
    result.extend_from_slice(&old[cursor..]);
    result.concat()
}

#[test]
fn unified_roundtrip() {
    let inputs = [
        "",
        "\n",
        "a",
        "a\n",
        "a\r\n",
        "a\n\n",
        "\n\n",
        "b\na\nb\n",
        "a\nb\na\n",
        "😀\né\n",
        "😀\né",
        "+\n---\n@@\n\\",
        "a\n1\n2\nb\n3\n4\n5\nc\n",
        "A\n1\n2\nB\n3\n4\n5\nC\n",
    ];
    let source = r#"import "phos_libs":text_diff as diff

def main():
    inputs := INPUTS
    for before in inputs:
        for after in inputs:
            for context in [0, 1, 3, 9223372036854775807]:
                patch := diff:unified(before, after, context) || "failed"
                print(patch)
                print("END-PATCH")
"#
    .replace(
        "INPUTS",
        &format!("{inputs:?}").replace(r"\u{301}", "\u{301}"),
    );
    profiles("diff-patch", &source, |output| {
        let mut patches = output.split_terminator("\nEND-PATCH\n");
        for before in inputs {
            for after in inputs {
                for context in [0, 1, 3, i64::MAX] {
                    let patch = patches.next().unwrap();
                    assert_eq!(patch.is_empty(), before == after);
                    assert_eq!(apply(before, patch), after, "{patch}");
                    if before == inputs[12] && after == inputs[13] {
                        let headers: Vec<_> =
                            patch.lines().filter(|s| s.starts_with("@@ ")).collect();
                        match context {
                            0 => assert_eq!(headers, ["@@ -1 +1 @@", "@@ -4 +4 @@", "@@ -8 +8 @@"]),
                            1 => assert_eq!(headers, ["@@ -1,5 +1,5 @@", "@@ -7,2 +7,2 @@"]),
                            _ => assert_eq!(headers, ["@@ -1,8 +1,8 @@"]),
                        }
                    }
                    if before == "a" && after == "a\n" {
                        assert_eq!(
                            patch,
                            "--- a\n+++ b\n@@ -1 +1 @@\n-a\n\\ No newline at end of file\n+a\n"
                        );
                    }
                    if before == "a\n" && after.is_empty() {
                        assert_eq!(patch, "--- a\n+++ b\n@@ -1 +0,0 @@\n-a\n");
                    }
                }
            }
        }
        assert!(patches.next().is_none());
    });
}
