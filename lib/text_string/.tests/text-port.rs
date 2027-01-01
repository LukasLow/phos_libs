use super::cli_project::Project;
use std::process::Command;

fn check_profiles(tag: &str, source: &str, expected: &str) {
    let project = Project::new(tag);
    project.write("app.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
        assert!(out.stderr.is_empty(), "{out:?}");
    }
}

#[test]
fn utf8_and_unicode() {
    check_profiles(
        "text-unicode",
        r#"import "phos_libs":text_string as text

def main():
    data List[U8] := [195, 164, 0, 255, 226, 130]
    print(text:from_utf8(data))
    print(text:from_utf8_lossy(data))
    print(text:slice_bytes("a😀", 1, 5), text:slice_bytes("a😀", 1, 3))
    print(text:find("😀é", "é"), text:rfind("😀é", ""))
    print(text:code_points("a😀"), text:code_point_count("é"))
    print(text:grapheme_count("🇩🇪👩🏽‍💻é"), text:grapheme_count(""))
    print(text:join(text:graphemes("🇩🇪👩🏽‍💻é"), "|"))
    print(text:nfc("é각"), text:nfd("é각"))
    print(text:nfkc("①ﬁ"), text:nfkd("ﬁé"))
    print(text:casefold("Straße İΣς"), text:lower("ΟΣ"), text:upper("ß"))
    print(text:ascii_lower("ÄB"), text:ascii_upper("ßa"), text:is_ascii("é"))
    print(text:words("  a　b "), text:lines("a\r\n\nb\n"))
    print(text:trim_whitespace("　Rand　"))
"#,
        "Err(\"Ungültiges UTF-8 bei Byte 3\")\nä\0��\nOk(\"😀\") Err(\"Ungültige UTF-8-Grenze\")\nSome(4) Some(6)\n[97, 128512] 2\n3 0\n🇩🇪|👩🏽‍💻|é\né각 é각\n1fi fié\nstrasse i̇σσ ος SS\nÄb ßA false\n[\"a\", \"b\"] [\"a\", \"\", \"b\"]\nRand\n",
    );
}

#[test]
fn patterns_and_builder() {
    check_profiles(
        "text-patterns",
        r#"import "phos_libs":text_string as text

def main():
    print(text:split_n(",a,,", ",", 1), text:split("a,,", ","))
    print(text:replace_n("aaa", "a", "b", 0), text:replace("aaa", "aa", "x"))
    print(text:count("aaa", "aa"), text:count("aa", ""))
    print(text:repeat("ab", -1), text:repeat("ab", 9223372036854775807))
    print(text:strip_prefix("ab", "a"), text:strip_suffix("ab", "c"))
    print(text:starts_with("ab", ""), text:ends_with("ab", "b"))
    print(text:cut("a:b:c", ":"))
    print(text:cut("é😀abc", "😀"), text:repeat("é", 2))
    print(text:split_n("a", "a", -1), text:replace("", "", "x"))
    builder := text:builder()
    text:builder_append(builder!mut, "ä")
    print(text:builder_reserve(builder!mut, -1), text:builder_reserve(builder!mut, 42))
    print(text:builder_append_code_point(builder!mut, 55296))
    print(text:builder_append_code_point(builder!mut, 128512))
    print(text:builder_byte_len(builder), text:builder_finish(builder!mut))
    print(text:builder_byte_len(builder))
    source := text:view("ä")
    part := text:view_slice(source, 1, 2) || source
    print(text:view_get(part, 0), text:view_to_text(part))
"#,
        r#"Ok(["", "a,,"]) Ok(["a", "", ""])
Ok("aaa") Ok("xa")
Ok(1) Err("Leeres Muster")
Err("Negative Anzahl") Err("Text zu groß")
Some("b") None
true true
Some(Cut { before: "a", after: "b:c" })
Some(Cut { before: "é", after: "abc" }) Ok("éé")
Err("Negatives Limit") Err("Leeres Muster")
Err("Negative Kapazität") Ok(())
Err("Ungültiger Unicode-Skalarwert")
Ok(())
6 ä😀
0
Some(164) Err("Ungültiges UTF-8 bei Byte 0")
"#,
    );
}

#[test]
fn embedded_documentation_example() {
    let page = include_str!("examples-text.md");
    let source = page
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    check_profiles("text-example", source, "3 2 1\nOk(255)\n");
}

/// Set UNICODE_TEST_DIR to the extracted Unicode 17 UCD directory.
#[test]
#[ignore = "requires NormalizationTest.txt and auxiliary/GraphemeBreakTest.txt"]
fn unicode_conformance() {
    let root = std::env::var_os("UNICODE_TEST_DIR")
        .expect("Set UNICODE_TEST_DIR to the Unicode 17 UCD directory");
    let dir = std::path::PathBuf::from(root);
    let project = Project::new("text-conformance");
    project.write(
        "app.phos",
        r#"import "phos_libs":text_string as text
import "phos_libs":data_list as list

def!rs vectors() -> List[List[Str]]:
    return rs() -> List[List[Str]] {
        std::io::stdin().lines().map(|line| {
            line.unwrap().split(';').map(|field| {
                field.split_whitespace().map(|hex| {
                    char::from_u32(u32::from_str_radix(hex, 16).unwrap()).unwrap()
                }).collect()
            }).collect()
        }).collect()
    }

def main():
    rows := vectors()
    for index in 0..len(rows):
        empty List[Str] := []
        row := list:get(rows, index) || empty
        head := list:get(row, 0) || ""
        if head == "":
            for column in 1..6:
                target := 2
                if column >= 4:
                    target = 4
                source := list:get(row, column) || ""
                composed := list:get(row, target) || ""
                decomposed := list:get(row, target + 1) || ""
                compat := list:get(row, 4) || ""
                compat_parts := list:get(row, 5) || ""
                if text:nfc(source) != composed or text:nfd(source) != decomposed:
                    print("canonical", index, column)
                if text:nfkc(source) != compat or text:nfkd(source) != compat_parts:
                    print("compatibility", index, column)
        else:
            parts := text:graphemes(head)
            if len(parts) != len(row) - 1:
                print("grapheme count", index)
            else:
                for part in 0..len(parts):
                    actual := list:get(parts, part) || ""
                    expected := list:get(row, part + 1) || ""
                    if actual != expected:
                        print("grapheme", index, part)
"#,
    );
    let mut vectors = String::new();
    for file in ["NormalizationTest.txt", "auxiliary/GraphemeBreakTest.txt"] {
        let contents = std::fs::read_to_string(dir.join(file)).unwrap();
        assert!(contents.lines().next().unwrap().contains("17.0.0"));
        for line in contents.lines() {
            let raw = line.split('#').next().unwrap().trim();
            if raw.is_empty() || raw.starts_with('@') {
                continue;
            }
            if raw.starts_with('÷') {
                let clusters = raw.trim_matches('÷').replace('×', " ");
                vectors.push_str(&clusters.replace('÷', " "));
                vectors.push(';');
                vectors.push_str(&clusters.replace('÷', ";"));
            } else {
                vectors.push(';');
                vectors.push_str(raw.trim_end_matches(';'));
            }
            vectors.push('\n');
        }
    }
    assert_eq!(vectors.lines().count(), 20_034 + 766);
    project.write("vectors.txt", &vectors);
    for profile in ["dev", "prod"] {
        let build = project.invoke("build", &["app.phos", "-p", profile, "-o", "app"]);
        assert!(build.status.success(), "{build:?}");
        let out = Command::new(project.0.join("app"))
            .stdin(std::fs::File::open(project.0.join("vectors.txt")).unwrap())
            .output()
            .unwrap();
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        let errors = String::from_utf8(out.stdout).unwrap();
        assert!(
            errors.is_empty(),
            "{profile}: {:?}",
            errors.lines().take(10).collect::<Vec<_>>()
        );
    }
}

#[test]
fn literal_replace_n_preserves_order_limits_unicode_and_owned_output() {
    check_profiles(
        "text-replace-n-equivalence",
        r#"import "phos_libs":text_string as text

def report(value Str, pattern Str, replacement Str, limit Int):
    output := text:replace_n(value, pattern, replacement, limit) || "<unexpected error>"
    print("[" + output + "]")

def main():
    report("", "a", "x", 0)
    report("", "a", "x", 1)
    report("", "a", "x", 9223372036854775807)
    report("plain", "x", "abc", 9223372036854775807)
    report("aaaaa", "aa", "x", 0)
    report("aaaaa", "aa", "x", 1)
    report("aaaaa", "aa", "x", 2)
    report("aaaaa", "aa", "x", 9223372036854775807)
    report("a,,b,,", ",", "-", 1)
    report("a,,b,,", ",", "-", 2)
    report("a,,b,,", ",", "-", 9223372036854775807)
    report("ä😀ä😀", "ä😀", "é", 1)
    report("ä😀ä😀", "ä😀", "é", 2)
    report("éé é", "é", "x", 9223372036854775807)
    report("aaa", "a", "aa", 2)
    report("a--a--", "--", "", 9223372036854775807)
    report("abc", "abc", "", 1)
    report("a", "a", "a", 9223372036854775807)
    report("😀😀", "😀", "", 0)
    report("😀😀", "😀", "", 1)
    report("😀😀", "😀", "", 9223372036854775807)
    print(text:replace_n("", "", "x", -1))
    print(text:replace_n("a", "", "x", 0))
    print(text:replace_n("a", "a", "x", -1))
    print(text:replace("aaaaa", "aa", "x"))
    original := "ä😀ä😀"
    chosen := text:replace_n(original, "ä😀", "é", 1) || "<unexpected error>"
    print(original, chosen)
"#,
        r#"[]
[]
[]
[plain]
[aaaaa]
[xaaa]
[xxa]
[xxa]
[a-,b,,]
[a--b,,]
[a--b--]
[éä😀]
[éé]
[xé x]
[aaaaa]
[aa]
[]
[a]
[😀😀]
[😀]
[]
Err("Negatives Limit")
Err("Leeres Muster")
Err("Negatives Limit")
Ok("xxa")
ä😀ä😀 éä😀
"#,
    );
}

#[test]
fn literal_replace_matches_split_join_at_the_nonoverlap_bound() {
    use std::fmt::Write;

    let mut source = String::from("import \"phos_libs\":text_string as text\n\ndef main():\n");
    let mut expected = String::new();
    for (value, pattern, replacement) in [
        ("aaaa", "a", "Z"),
        ("aäaaa", "a", "Z"),
        ("😀aaaa", "a", "😀"),
        ("aaaaa", "aa", "XYZ"),
        ("äéäää", "ä", "é"),
        ("😀😀😀😀😀", "😀😀", "😀😀a"),
        ("éaéaéa", "éa", ""),
        ("äéä", "ö", "äö"),
        ("a", "aa", "aaa"),
        ("abcabc", "abc", "abc"),
    ] {
        writeln!(
            source,
            "    print(text:replace({value:?}, {pattern:?}, {replacement:?}))"
        )
        .unwrap();
        let all = value.split(pattern).collect::<Vec<_>>().join(replacement);
        writeln!(expected, "Ok({all:?})").unwrap();

        let bound = value.len() / pattern.len();
        for limit in [bound.saturating_sub(1), bound, bound + 1] {
            writeln!(
                source,
                "    print(text:replace_n({value:?}, {pattern:?}, {replacement:?}, {limit}))"
            )
            .unwrap();
            let joined = value
                .splitn(limit + 1, pattern)
                .collect::<Vec<_>>()
                .join(replacement);
            writeln!(expected, "Ok({joined:?})").unwrap();
        }
    }
    check_profiles("text-replace-bound", &source, &expected);
}
