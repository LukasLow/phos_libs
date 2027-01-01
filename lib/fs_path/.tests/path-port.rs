use super::cli_project::Project;

#[test]
fn lexical_path_components_match_documented_semantics() {
    // Explicit, platform-independent expectations. The API does not parse native Windows paths.
    let cases = [
        ("", None, None),
        ("/", None, None),
        ("////", None, None),
        (".", None, None),
        ("././", None, None),
        ("..", None, None),
        ("a/..", None, None),
        ("a/.././", None, None),
        ("a/../b", Some("b"), None),
        ("a/./", Some("a"), None),
        ("a//.//.", Some("a"), None),
        ("/.env/", Some(".env"), None),
        (".env.local", Some(".env.local"), Some("local")),
        ("dir/archive.tar.gz///", Some("archive.tar.gz"), Some("gz")),
        ("file.", Some("file."), Some("")),
        ("...", Some("..."), Some("")),
        ("..hidden", Some("..hidden"), Some("hidden")),
        ("dir.with.dots/file", Some("file"), None),
        ("dir/ä😀.é", Some("ä😀.é"), Some("é")),
        ("dir/é.文", Some("é.文"), Some("文")),
        (
            "C:\\folder\\file.txt",
            Some("C:\\folder\\file.txt"),
            Some("txt"),
        ),
        ("C:/folder/file.txt", Some("file.txt"), Some("txt")),
        ("\\\\server\\share", Some("\\\\server\\share"), None),
        ("//server/share/file", Some("file"), None),
        ("a/b\\c", Some("b\\c"), None),
    ];
    let mut source = String::from("import \"phos_libs\":fs_path as path\n\ndef main():\n");
    let mut expected = String::new();
    for (input, name, ext) in cases {
        // Phos literals carry UTF-8 directly (Rust Debug escapes combining marks).
        let literal = format!(r#""{}""#, input.replace('\\', "\\\\"));
        source.push_str(&format!(
            "    print(path:file_name({literal}), path:extension({literal}))\n"
        ));
        expected.push_str(&format!("{name:?} {ext:?}\n"));

        // Independently check the same contract with Rust on Unix.
        #[cfg(unix)]
        {
            use std::path::Path;
            let reference = Path::new(input);
            assert_eq!(
                reference.file_name().and_then(|v| v.to_str()),
                name,
                "{input:?}"
            );
            assert_eq!(
                reference.extension().and_then(|v| v.to_str()),
                ext,
                "{input:?}"
            );
        }
    }

    // Thousands of trailing separators should not overflow the scan or allocate a path copy.
    let long_path = format!("root/文.é{}", "/".repeat(4096));
    source.push_str(&format!(
        "    print(path:file_name({long_path:?}), path:extension({long_path:?}))\n"
    ));
    expected.push_str("Some(\"文.é\") Some(\"é\")\n");

    let project = Project::new("lexical-path-components");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
    }
}

#[test]
fn lexical_path_components_match_go_comparison_fixture() {
    // Shared inputs and separate expected semantics. Go is run independently
    // using tests/references/path_components.go, not invoked by this test.
    let mut source = String::from("import \"phos_libs\":fs_path as path\n\ndef main():\n");
    let mut expected = String::new();
    let mut count = 0;
    for line in include_str!("../.dev/references/path_components.txt").lines() {
        let fields: Vec<&str> = line.split('|').collect();
        assert_eq!(fields.len(), 5);
        let input = fields[0];
        let optional = |value| {
            if value == "<none>" { None } else { Some(value) }
        };
        let name = optional(fields[1]);
        let ext = optional(fields[2]);
        let literal = format!(r#""{}""#, input.replace('\\', "\\\\"));
        source.push_str(&format!(
            "    print(path:file_name({literal}), path:extension({literal}))\n"
        ));
        expected.push_str(&format!("{name:?} {ext:?}\n"));
        count += 1;
    }
    assert_eq!(count, 31);

    let project = Project::new("lexical-path-go-comparison");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
    }
}

#[test]
fn explicit_flavor_roots_raw_components_and_names() {
    // Explicit raw decomposition rather than calling our parser as the oracle.
    // Python PurePath normalizes dot/repeated separators; the fixture review records
    // these intentional differences and cross-platform Windows interpretation.
    type Case = (
        &'static str,
        &'static str,
        &'static str,
        &'static [&'static str],
        bool,
        bool,
        Option<&'static str>,
        Option<&'static str>,
    );
    let cases: &[Case] = &[
        ("Posix", "", "Relative", &[], false, false, None, None),
        ("Posix", "/", "PosixRoot", &[], true, true, None, None),
        ("Posix", "//", "PosixRoot", &[], true, true, None, None),
        (
            "Posix",
            "///a//b/",
            "PosixRoot",
            &["a", "b"],
            true,
            true,
            Some("b"),
            None,
        ),
        (
            "Posix",
            "a/./..",
            "Relative",
            &["a", ".", ".."],
            false,
            false,
            None,
            None,
        ),
        ("Posix", ".", "Relative", &["."], false, false, None, None),
        (
            "Posix",
            "../..",
            "Relative",
            &["..", ".."],
            false,
            false,
            None,
            None,
        ),
        (
            "Posix",
            "/../root/.",
            "PosixRoot",
            &["..", "root", "."],
            false,
            true,
            None,
            None,
        ),
        (
            "Posix",
            "a/.env",
            "Relative",
            &["a", ".env"],
            false,
            false,
            Some(".env"),
            None,
        ),
        (
            "Posix",
            "archive.tar.gz",
            "Relative",
            &["archive.tar.gz"],
            false,
            false,
            Some("archive.tar"),
            Some("gz"),
        ),
        (
            "Posix",
            "file.",
            "Relative",
            &["file."],
            false,
            false,
            Some("file"),
            Some(""),
        ),
        (
            "Posix",
            "..hidden",
            "Relative",
            &["..hidden"],
            false,
            false,
            Some("."),
            Some("hidden"),
        ),
        (
            "Posix",
            "dir/ä😀.é",
            "Relative",
            &["dir", "ä😀.é"],
            false,
            false,
            Some("ä😀"),
            Some("é"),
        ),
        (
            "Posix",
            "C:\\rel\\file.txt",
            "Relative",
            &["C:\\rel\\file.txt"],
            false,
            false,
            Some("C:\\rel\\file"),
            Some("txt"),
        ),
        ("Windows", "", "Relative", &[], false, false, None, None),
        (
            "Windows",
            "a/./b\\",
            "Relative",
            &["a", ".", "b"],
            true,
            false,
            Some("b"),
            None,
        ),
        (
            "Windows",
            "C:",
            "DriveRelative(\"C\")",
            &[],
            false,
            false,
            None,
            None,
        ),
        (
            "Windows",
            "C:rel\\file.",
            "DriveRelative(\"C\")",
            &["rel", "file."],
            false,
            false,
            Some("file"),
            Some(""),
        ),
        (
            "Windows",
            "c:/",
            "DriveAbsolute(\"c\")",
            &[],
            true,
            true,
            None,
            None,
        ),
        (
            "Windows",
            "C:/rel\\file.",
            "DriveAbsolute(\"C\")",
            &["rel", "file."],
            false,
            true,
            Some("file"),
            Some(""),
        ),
        (
            "Windows",
            "\\root",
            "WindowsRooted",
            &["root"],
            false,
            false,
            Some("root"),
            None,
        ),
        (
            "Windows",
            "/root/",
            "WindowsRooted",
            &["root"],
            true,
            false,
            Some("root"),
            None,
        ),
        (
            "Windows",
            "\\",
            "WindowsRooted",
            &[],
            true,
            false,
            None,
            None,
        ),
        (
            "Windows",
            "//host/share",
            "Unc(\"host\", \"share\")",
            &[],
            false,
            true,
            None,
            None,
        ),
        (
            "Windows",
            "\\\\host/share\\dir/",
            "Unc(\"host\", \"share\")",
            &["dir"],
            true,
            true,
            Some("dir"),
            None,
        ),
        (
            "Windows",
            "//主机/共享/ä😀.é",
            "Unc(\"主机\", \"共享\")",
            &["ä😀.é"],
            false,
            true,
            Some("ä😀"),
            Some("é"),
        ),
        (
            "Windows",
            "C:/../a/..",
            "DriveAbsolute(\"C\")",
            &["..", "a", ".."],
            false,
            true,
            None,
            None,
        ),
        (
            "Windows",
            ".env.local",
            "Relative",
            &[".env.local"],
            false,
            false,
            Some(".env"),
            Some("local"),
        ),
    ];
    let mut source = String::from(
        r#"import "phos_libs":fs_path as path
import "phos_libs":text_string as text
def check(value Str, flavor path:PathFlavor) -> Result[Bool, path:PathErr]:
    parts := path:lexical_parse(value, flavor)?
    print(parts.root, parts.components, parts.trailing_separator)
    print(path:lexical_is_absolute(parts), path:lexical_basename(parts), path:lexical_stem(parts), path:lexical_extension(parts))
    print(path:lexical_parent(parts))
    return true
def main():
"#,
    );
    let mut expected = String::new();
    use std::fmt::Write;
    for &(flavor, input, root, components, trailing, absolute, stem, ext) in cases {
        let points: Vec<_> = input.chars().map(u32::from).collect();
        writeln!(
            source,
            "    print(check(text:encode({points:?}), path:PathFlavor.{flavor}))"
        )
        .unwrap();
        writeln!(expected, "{root} {components:?} {trailing}").unwrap();
        let base = components.last();
        writeln!(expected, "{absolute} {base:?} {stem:?} {ext:?}").unwrap();
        if components.is_empty() {
            writeln!(expected, "None").unwrap();
        } else {
            writeln!(expected, "Some(PathParts {{ flavor: {flavor}, root: {root}, components: {:?}, trailing_separator: false }})", &components[..components.len()-1]).unwrap();
        }
        writeln!(expected, "Ok(true)").unwrap();
        #[cfg(unix)]
        if flavor == "Posix" {
            assert_eq!(std::path::Path::new(input).is_absolute(), absolute);
            if let Some(base) = base.filter(|b| **b != "." && **b != "..") {
                assert_eq!(
                    std::path::Path::new(input)
                        .file_name()
                        .and_then(|n| n.to_str()),
                    Some(*base)
                );
                assert_eq!(
                    std::path::Path::new(input)
                        .file_stem()
                        .and_then(|n| n.to_str()),
                    stem
                );
                assert_eq!(
                    std::path::Path::new(input)
                        .extension()
                        .and_then(|n| n.to_str()),
                    ext
                );
            }
        }
    }
    let project = Project::new("path-explicit-flavors");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn explicit_flavors_reject_ambiguous_names_and_nul() {
    let cases = [
        ("Posix", "é\0x", "Nul(2)"),
        ("Windows", "C:/x\0", "Nul(4)"),
        ("Windows", "1:rel", "InvalidDrive(1)"),
        ("Windows", "ä:rel", "InvalidColon(2)"),
        ("Windows", "C:/name:stream", "InvalidColon(7)"),
        ("Windows", "//host", "InvalidUnc(2)"),
        ("Windows", "//host/", "InvalidUnc(7)"),
        ("Windows", "//host//share", "InvalidUnc(7)"),
        ("Windows", "///host/share", "InvalidUnc(2)"),
        ("Windows", "//host/../name", "InvalidUnc(2)"),
        ("Windows", "\\\\?\\C:\\a", "UnsupportedNamespace"),
        ("Windows", "\\\\.\\com1", "UnsupportedNamespace"),
        ("Windows", "\\??\\a", "UnsupportedNamespace"),
    ];
    let mut source =
        String::from("import \"phos_libs\":fs_path as path\nimport \"phos_libs\":text_string as text\ndef main():\n");
    let mut expected = String::new();
    use std::fmt::Write;
    for (flavor, input, error) in cases {
        let points: Vec<_> = input.chars().map(u32::from).collect();
        writeln!(
            source,
            "    print(path:lexical_parse(text:encode({points:?}), path:PathFlavor.{flavor}))"
        )
        .unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    let project = Project::new("path-invalid-flavors");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn explicit_flavor_handbook_example() {
    let source = include_str!("examples-path.md")
        .split("```phos\n")
        .nth(2)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("path-explicit-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            concat!(
                "DriveRelative(\"C\") [\"dir\", \"archive.tar.gz\"] false\n",
                "false Some(\"archive.tar.gz\")\nSome(\"archive.tar\") Some(\"gz\")\n",
                "Some(PathParts { flavor: Windows, root: DriveRelative(\"C\"), components: [\"dir\"], trailing_separator: false })\n",
                "Unc(\"host\", \"share\") [\"dir\"] true\ntrue\nOk(true)\n"
            ),
            "{profile}"
        );
    }
}

fn lexical_source() -> String {
    String::from(
        r#"import "phos_libs":fs_path as path
import "phos_libs":text_string as text
def rendered(outcome Result[path:PathParts,path:PathErr]!take) -> Result[Str,path:PathErr]:
    parts := outcome?
    return path:lexical_render(parts)

def main():
"#,
    )
}

fn path_literal(value: &str) -> String {
    let points: Vec<_> = value.chars().map(u32::from).collect();
    format!("text:encode({points:?})")
}

fn assert_lexical_profiles(project_name: &str, source: &str, expected: &str) {
    let project = Project::new(project_name);
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn lexical_normalize_keeps_root_and_checks_above_root() {
    // Shared semantics compared with posixpath/ntpath and Go Clean in the
    // portable reference fixture. Above-root is deliberately stricter.
    let cases = [
        ("Posix", "", "Ok(\".\")"),
        ("Windows", "/a/../??/x", "Err(UnsupportedNamespace)"),
        ("Windows", "/a/../??", r#"Ok("\\??")"#),
        ("Windows", "/a/??/x", r#"Ok("\\a\\??\\x")"#),
        ("Posix", "/a/../??/x", r#"Ok("/??/x")"#),
        ("Posix", "/", "Ok(\"/\")"),
        ("Posix", "///a//b/./../c/", "Ok(\"/a/c\")"),
        ("Posix", "a/./..", "Ok(\".\")"),
        ("Posix", "a/../../b", "Ok(\"../b\")"),
        ("Posix", "../../a/../..", "Ok(\"../../..\")"),
        ("Posix", "/a/../..", "Err(AboveRoot(2))"),
        ("Posix", "/../root", "Err(AboveRoot(0))"),
        ("Posix", "./.env/../ä😀", "Ok(\"ä😀\")"),
        ("Posix", "N\0", "Err(Nul(1))"),
        ("Windows", "", "Ok(\".\")"),
        ("Windows", "a/./b\\..\\c/", "Ok(\"a\\\\c\")"),
        ("Windows", "C:", "Ok(\"C:\")"),
        ("Windows", "C:../a/b/..", "Ok(\"C:..\\\\a\")"),
        ("Windows", "C:a/..", "Ok(\"C:\")"),
        ("Windows", "c:/a/..", "Ok(\"c:\\\\\")"),
        ("Windows", "\\root/..", "Ok(\"\\\\\")"),
        ("Windows", "\\root/../..", "Err(AboveRoot(2))"),
        ("Windows", "C:/../a", "Err(AboveRoot(0))"),
        (
            "Windows",
            "//host/share/a/../b",
            "Ok(\"\\\\\\\\host\\\\share\\\\b\")",
        ),
        ("Windows", "//host/share/a/../..", "Err(AboveRoot(2))"),
        ("Windows", "\\\\?\\C:\\a", "Err(UnsupportedNamespace)"),
    ];
    let mut source = lexical_source();
    use std::fmt::Write;
    let mut expected = String::new();
    for (flavor, input, rendered) in cases {
        writeln!(
            source,
            "    print(rendered(path:lexical_normalize({}, path:PathFlavor.{flavor})))",
            path_literal(input)
        )
        .unwrap();
        writeln!(expected, "{rendered}").unwrap();
    }
    assert_lexical_profiles("path-normalization", &source, &expected);
}

#[test]
fn lexical_join_extension_split_and_relative_are_explicit() {
    use std::fmt::Write;
    let mut source = lexical_source();
    let mut expected = String::new();
    let joins = [
        ("Windows", "/", "??/x", "Err(UnsupportedNamespace)"),
        ("Windows", "/??", "x", "Err(UnsupportedNamespace)"),
        ("Windows", "/a", "??/x", r#"Ok("\\a\\??\\x")"#),
        ("Posix", "/", "??/x", r#"Ok("/??/x")"#),
        ("Posix", "/base", "a/../b/", "Ok(\"/base/a/../b/\")"),
        ("Posix", "/base/", "", "Ok(\"/base/\")"),
        ("Posix", "", "", "Ok(\".\")"),
        ("Posix", "a", "/b", "Err(RootedRight)"),
        ("Posix", "a", "bad\0", "Err(Nul(3))"),
        (
            "Windows",
            "C:/base",
            "./foo/../x/",
            "Ok(\"C:\\\\base\\\\.\\\\foo\\\\..\\\\x\\\\\")",
        ),
        ("Windows", "C:", "foo", "Ok(\"C:foo\")"),
        (
            "Windows",
            "//h/s/base",
            "foo",
            "Ok(\"\\\\\\\\h\\\\s\\\\base\\\\foo\")",
        ),
        ("Windows", "C:/base", "D:relative", "Err(RootedRight)"),
        ("Windows", "C:/base", "C:/other", "Err(RootedRight)"),
        ("Windows", "C:/base", "\\other", "Err(RootedRight)"),
        ("Windows", "C:/base", "//h/s", "Err(RootedRight)"),
        (
            "Windows",
            "C:/base",
            "\\\\?\\C:\\x",
            "Err(UnsupportedNamespace)",
        ),
    ];
    for (flavor, left, right, rendered) in joins {
        writeln!(
            source,
            "    print(rendered(path:lexical_join({}, {}, path:PathFlavor.{flavor})))",
            path_literal(left),
            path_literal(right)
        )
        .unwrap();
        writeln!(expected, "{rendered}").unwrap();
    }
    let extensions = [
        ("Windows", "/??.txt/", None, "Err(UnsupportedNamespace)"),
        ("Windows", "/??.txt", None, r#"Ok("\\??")"#),
        ("Windows", "/a/??.txt/", None, r#"Ok("\\a\\??\\")"#),
        ("Posix", "/??.txt/", None, r#"Ok("/??/")"#),
        ("Posix", "/a/archive.tar.gz", None, "Ok(\"/a/archive.tar\")"),
        ("Posix", ".env", Some("local"), "Ok(\".env.local\")"),
        ("Posix", "file.", None, "Ok(\"file\")"),
        ("Posix", "file", Some(""), "Ok(\"file.\")"),
        ("Posix", "a/..", Some("txt"), "Err(MissingName)"),
        ("Posix", "/", None, "Err(MissingName)"),
        ("Posix", "a", Some("x/y"), "Err(InvalidExtension(1))"),
        ("Posix", "a", Some("x\\y"), "Ok(\"a.x\\\\y\")"),
        ("Posix", "a", Some("é\0"), "Err(InvalidExtension(2))"),
        (
            "Windows",
            "C:/a/.env",
            Some("local"),
            "Ok(\"C:\\\\a\\\\.env.local\")",
        ),
        ("Windows", "C:/a/", Some("txt"), "Ok(\"C:\\\\a.txt\\\\\")"),
        (
            "Windows",
            "C:/a",
            Some("file:stream"),
            "Err(InvalidExtension(4))",
        ),
        ("Windows", "C:/a", Some("x\\y"), "Err(InvalidExtension(1))"),
        ("Windows", "C:", Some("txt"), "Err(MissingName)"),
        ("Windows", "//h/s", Some("txt"), "Err(MissingName)"),
    ];
    for (flavor, value, extension, rendered) in extensions {
        let optional = match extension {
            Some(part) => format!("Some({})", path_literal(part)),
            None => "None".to_owned(),
        };
        writeln!(source, "    print(rendered(path:lexical_with_extension({}, path:PathFlavor.{flavor}, {optional})))",
            path_literal(value)).unwrap();
        writeln!(expected, "{rendered}").unwrap();
    }
    let relatives = [
        ("Posix", "/a/./b", "/a/b", r#"Ok(".")"#),
        ("Posix", "/a/../b", "/a/c", r#"Ok("../../b")"#),
        ("Posix", "a///b/file.txt", "a/b/dir", r#"Ok("../file.txt")"#),
        ("Posix", "/a/../../leaf", "/a/b", "Err(AboveRoot(2))"),
        ("Windows", "C:/a/b", "c:/a/bo", r#"Ok("..\\b")"#),
        ("Posix", "/a/b/c", "/a/b", "Ok(\"c\")"),
        ("Posix", "/a/x", "/a/b/c", "Ok(\"../../x\")"),
        ("Posix", "/a/b/..", "/a", "Ok(\".\")"),
        ("Posix", "a/b", "a", "Ok(\"b\")"),
        ("Posix", "../a", "b", "Err(UnresolvedParent)"),
        ("Posix", "/a", "a", "Err(IncompatibleRoots)"),
        ("Posix", "/../a", "/", "Err(AboveRoot(0))"),
        (
            "Windows",
            "C:/base/target",
            "c:/base/other",
            "Ok(\"..\\\\target\")",
        ),
        (
            "Windows",
            "C:/base/Target",
            "C:/base/target",
            "Ok(\"..\\\\Target\")",
        ),
        ("Windows", "C:/base", "D:/base", "Err(IncompatibleRoots)"),
        ("Windows", "C:base/target", "c:base", "Ok(\"target\")"),
        ("Windows", "C:/base", "C:base", "Err(IncompatibleRoots)"),
        ("Windows", "\\base/target", "\\base", "Ok(\"target\")"),
        (
            "Windows",
            "//host/share/base/target",
            "\\\\host\\share\\base",
            "Ok(\"target\")",
        ),
        (
            "Windows",
            "//HOST/share/base",
            "//host/share/base",
            "Err(IncompatibleRoots)",
        ),
        (
            "Windows",
            "//host/share1/base",
            "//host/share2/base",
            "Err(IncompatibleRoots)",
        ),
    ];
    for (flavor, target, base, rendered) in relatives {
        writeln!(
            source,
            "    print(rendered(path:lexical_relative_to({}, {}, path:PathFlavor.{flavor})))",
            path_literal(target),
            path_literal(base)
        )
        .unwrap();
        writeln!(expected, "{rendered}").unwrap();
    }
    assert_lexical_profiles("path-transformations", &source, &expected);
}

#[test]
fn lexical_split_and_render_canonical_shapes() {
    let project = Project::new("path-split-render");
    project.write(
        "main.phos",
        r#"import "phos_libs":fs_path as path
def check(value Str, flavor path:PathFlavor) -> Result[Bool, path:PathErr]:
    parts := path:lexical_parse(value, flavor)?
    split := path:lexical_split(parts)
    print(path:lexical_render(parts), path:lexical_render(split.head), split.tail)
    return true
def main():
    print(check("", path:PathFlavor.Posix))
    print(check("/", path:PathFlavor.Posix))
    print(check("a//b/./", path:PathFlavor.Posix))
    print(check("C:", path:PathFlavor.Windows))
    print(check("C:foo", path:PathFlavor.Windows))
    print(check("C:/foo", path:PathFlavor.Windows))
    print(check("//host/share", path:PathFlavor.Windows))
    print(check("//host/share/foo/", path:PathFlavor.Windows))
"#,
    );
    let expected = concat!(
        ". . None\nOk(true)\n",
        "/ / None\nOk(true)\n",
        "a/b/./ a/b Some(\".\")\nOk(true)\n",
        "C: C: None\nOk(true)\n",
        "C:foo C: Some(\"foo\")\nOk(true)\n",
        "C:\\foo C:\\ Some(\"foo\")\nOk(true)\n",
        "\\\\host\\share\\ \\\\host\\share\\ None\nOk(true)\n",
        "\\\\host\\share\\foo\\ \\\\host\\share\\ Some(\"foo\")\nOk(true)\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn lexical_transform_handbook_and_long_stack() {
    let source = include_str!("examples-path.md")
        .split("```phos\n")
        .nth(3)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    let project = Project::new("path-transform-handbook");
    project.write("main.phos", source);
    let expected =
        "C:\\a\\c\n..\\target\narchive.tar\nErr(AboveRoot(0))\nErr(RootedRight)\nOk(true)\n";
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }

    // Exhaust both high-water capacity and repeated logical pop/refill.
    let mut source = lexical_source();
    use std::fmt::Write;
    let long = format!("{}{}tail", "segment/".repeat(4096), "../".repeat(4096));
    let repeated = format!("{}last", "part/../".repeat(4096));
    writeln!(
        source,
        "    print(rendered(path:lexical_normalize({long:?}, path:PathFlavor.Posix)))"
    )
    .unwrap();
    writeln!(
        source,
        "    print(rendered(path:lexical_normalize({repeated:?}, path:PathFlavor.Posix)))"
    )
    .unwrap();
    assert_lexical_profiles(
        "path-long-normalization",
        &source,
        "Ok(\"tail\")\nOk(\"last\")\n",
    );
}

#[test]
fn lexical_prefix_raw_components_and_flavors() {
    // All values are independently chosen. Raw . / .. are significant, trailing
    // separators are not prefix components, and only drive letters case-fold.
    let cases = [
        ("Posix", "/a/b/", "/a", true, Some("b/")),
        ("Posix", "/ab", "/a", false, None),
        ("Posix", "/a", "/ab", false, None),
        ("Posix", "/a/b", "/a///b/c", false, None),
        ("Windows", "C:/a//b/c", "c:/a/b/", true, Some("c")),
        ("Posix", "/a", "a", false, None),
        ("Posix", "a/b", "a/b/", true, Some(".")),
        ("Posix", "a/./b", "a/b", false, None),
        ("Posix", "a/./b", "a", true, Some("./b")),
        ("Posix", "a/../b", "a", true, Some("../b")),
        ("Posix", "/a/../b", "/", true, Some("a/../b")),
        ("Posix", "a//b", "a/", true, Some("b")),
        ("Posix", "a", "", true, Some("a")),
        ("Posix", "", "", true, Some(".")),
        ("Posix", "a", ".", false, None),
        ("Posix", "/a", "", false, None),
        ("Posix", "/", "/", true, Some(".")),
        ("Posix", "ä/😀/", "ä", true, Some("😀/")),
        ("Posix", "a\\b/c", "a\\b", true, Some("c")),
        ("Windows", "C:/a/b", "c:/a", true, Some("b")),
        ("Windows", "C:/A/b", "c:/a", false, None),
        ("Windows", "C:/a", "C:a", false, None),
        ("Windows", "C:a/b", "c:a", true, Some("b")),
        ("Windows", "C:/a", "D:/a", false, None),
        ("Windows", "\\a/b/", "\\a", true, Some("b\\")),
        ("Windows", "//host/share/a", "//host/share", true, Some("a")),
        ("Windows", "//HOST/share/a", "//host/share", false, None),
        ("Windows", "//host/share/a", "//host/other", false, None),
        ("Windows", "a/b\\c", "a\\b", true, Some("c")),
        ("Windows", "C:/a", "C:/a", true, Some(".")),
    ];
    let mut source = lexical_source();
    let mut expected = String::new();
    use std::fmt::Write;
    for (flavor, value, prefix, yes, suffix) in cases {
        writeln!(
            source,
            "    print(path:lexical_starts_with({}, {}, path:PathFlavor.{flavor}))",
            path_literal(value),
            path_literal(prefix)
        )
        .unwrap();
        writeln!(
            source,
            "    print(rendered(path:lexical_strip_prefix({}, {}, path:PathFlavor.{flavor})))",
            path_literal(value),
            path_literal(prefix)
        )
        .unwrap();
        writeln!(expected, "Ok({yes})").unwrap();
        if let Some(suffix) = suffix {
            writeln!(expected, "Ok({suffix:?})").unwrap();
        } else {
            writeln!(expected, "Err(PrefixMismatch)").unwrap();
        }
    }
    for (flavor, value, prefix, error) in [
        ("Posix", "a\0", "", "Nul(1)"),
        ("Posix", "a", "x\0", "Nul(1)"),
        ("Windows", "a:b:c", "a", "InvalidColon(3)"),
        ("Windows", "C:/é/a:b\0", "C:/é", "InvalidColon(7)"),
        ("Windows", "C:/é/a\0:b", "C:/é", "Nul(7)"),
        ("Windows", "C:/é", "c:/é/文:", "InvalidColon(9)"),
        ("Windows", "C:/foo", "C:/foo\0", "Nul(6)"),
        ("Windows", "1:bad\0", "", "InvalidDrive(1)"),
        ("Windows", "\0:bad", "", "Nul(0)"),
        ("Windows", "C:文:a", "C:文", "InvalidColon(5)"),
        ("Windows", ":x\0", "", "InvalidColon(0)"),
        ("Windows", "a/", "//?/C:/\0", "UnsupportedNamespace"),
        ("Posix", "a/b/文\0", "a/b", "Nul(7)"),
        ("Windows", "a", "//host", "InvalidUnc(2)"),
        ("Windows", "\\\\?\\C:\\a", "a", "UnsupportedNamespace"),
    ] {
        writeln!(
            source,
            "    print(path:lexical_starts_with({}, {}, path:PathFlavor.{flavor}))",
            path_literal(value),
            path_literal(prefix)
        )
        .unwrap();
        writeln!(
            source,
            "    print(rendered(path:lexical_strip_prefix({}, {}, path:PathFlavor.{flavor})))",
            path_literal(value),
            path_literal(prefix)
        )
        .unwrap();
        writeln!(expected, "Err({error})\nErr({error})").unwrap();
    }
    assert_lexical_profiles("path-component-prefix", &source, &expected);
}

#[test]
fn lexical_safe_relative_is_strict_and_flavor_specific() {
    use std::fmt::Write;
    let mut source = lexical_source();
    let mut expected = String::new();
    let accepted = [
        ("Posix", "a/b", "a/b"),
        ("Posix", "a//b/", "a/b/"),
        ("Posix", "ä/😀", "ä/😀"),
        ("Posix", ".hidden", ".hidden"),
        ("Posix", "C:foo", "C:foo"),
        ("Posix", "a\\b", "a\\b"),
        ("Posix", "NUL.txt", "NUL.txt"),
        ("Windows", "a/b\\c/", "a\\b\\c\\"),
        ("Windows", ".hidden", ".hidden"),
        ("Windows", "COM0.txt", "COM0.txt"),
        ("Windows", "COM10.txt", "COM10.txt"),
        ("Windows", "ä/😀", "ä\\😀"),
    ];
    for (flavor, input, output) in accepted {
        writeln!(
            source,
            "    print(rendered(path:lexical_safe_relative({}, path:PathFlavor.{flavor})))",
            path_literal(input)
        )
        .unwrap();
        writeln!(expected, "Ok({output:?})").unwrap();
    }
    let rejected = [
        ("Posix", "", "EmptyRelative"),
        ("Posix", "/a", "NotRelative"),
        ("Posix", ".", "UnsafeComponent(0)"),
        ("Posix", "..", "UnsafeComponent(0)"),
        ("Posix", "a/../b", "UnsafeComponent(1)"),
        ("Posix", "a/./b", "UnsafeComponent(1)"),
        ("Posix", "a\0", "Nul(1)"),
        ("Windows", "", "EmptyRelative"),
        ("Windows", "C:foo", "NotRelative"),
        ("Windows", "C:/foo", "NotRelative"),
        ("Windows", "\\foo", "NotRelative"),
        ("Windows", "//host/share/file", "NotRelative"),
        ("Windows", "//host", "InvalidUnc(2)"),
        ("Windows", "\\\\?\\C:\\foo", "UnsupportedNamespace"),
        ("Windows", "a/../b", "UnsafeComponent(1)"),
        ("Windows", "a/./b", "UnsafeComponent(1)"),
        ("Windows", "dir/NUL.txt", "UnsafeComponent(1)"),
        ("Windows", "coN", "UnsafeComponent(0)"),
        ("Windows", "a/CoM¹.txt", "UnsafeComponent(1)"),
        ("Windows", "LPT9", "UnsafeComponent(0)"),
        ("Windows", "CONIN$", "UnsafeComponent(0)"),
        ("Windows", "conout$.txt", "UnsafeComponent(0)"),
        ("Windows", "CON .txt", "UnsafeComponent(0)"),
        ("Windows", "AUX", "UnsafeComponent(0)"),
        ("Windows", "a/b.", "UnsafeComponent(1)"),
        ("Windows", "a/b ", "UnsafeComponent(1)"),
        ("Windows", "a?b", "UnsafeComponent(0)"),
        ("Windows", "a|b", "UnsafeComponent(0)"),
        ("Windows", "a\u{1f}b", "UnsafeComponent(0)"),
        ("Windows", "a<b", "UnsafeComponent(0)"),
        ("Windows", "a\"b", "UnsafeComponent(0)"),
        ("Windows", "a*b", "UnsafeComponent(0)"),
        ("Windows", "abc:stream", "InvalidColon(3)"),
    ];
    for (flavor, input, error) in rejected {
        writeln!(
            source,
            "    print(rendered(path:lexical_safe_relative({}, path:PathFlavor.{flavor})))",
            path_literal(input)
        )
        .unwrap();
        writeln!(expected, "Err({error})").unwrap();
    }
    assert_lexical_profiles("path-safe-relative", &source, &expected);
}

#[test]
fn lexical_prefix_suffix_join_roundtrip() {
    let source = r#"import "phos_libs":fs_path as path
def check(value Str, prefix Str, flavor path:PathFlavor) -> Result[Bool, path:PathErr]:
    tail := path:lexical_strip_prefix(value, prefix, flavor)?
    joined := path:lexical_join(prefix, path:lexical_render(tail), flavor)?
    original := path:lexical_parse(value, flavor)?
    return path:lexical_render(joined) == path:lexical_render(original)
def main():
    print(check("/base/./x/../y/", "/base", path:PathFlavor.Posix))
    print(check("C:/base/ä/😀", "C:/base", path:PathFlavor.Windows))
    print(check("C:base/a", "C:base", path:PathFlavor.Windows))
    print(check("//host/share/a", "//host/share", path:PathFlavor.Windows))
"#;
    assert_lexical_profiles(
        "path-prefix-roundtrip",
        source,
        "Ok(true)\nOk(true)\nOk(true)\nOk(true)\n",
    );
}

#[test]
fn lexical_prefix_handbook_example() {
    let source = include_str!("examples-path.md")
        .split("```phos\n")
        .nth(4)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    assert_lexical_profiles(
        "path-prefix-handbook",
        source,
        "Ok(true)\nOk(false)\nchild\\\nErr(UnsafeComponent(1))\nErr(UnsafeComponent(0))\nphotos/2026\nOk(true)\n",
    );
}

#[test]
fn lexical_long_chains_preserve_component_and_error_contracts() {
    use std::fmt::Write;
    let mut source = lexical_source();
    let mut expected = String::new();
    let retained = (0..256)
        .map(|i| format!("文{i}"))
        .collect::<Vec<_>>()
        .join("/");
    let cancels = "gone/.././".repeat(256);
    let unresolved = "../".repeat(256);
    let cases = [
        (
            "Posix",
            format!("{retained}/{cancels}end/"),
            format!("{retained}/end"),
        ),
        (
            "Posix",
            format!("{unresolved}{cancels}end"),
            format!("{unresolved}end"),
        ),
        (
            "Windows",
            format!("c:/{retained}/{cancels}end/"),
            format!("c:\\{retained}\\end").replace('/', "\\"),
        ),
        (
            "Windows",
            format!("//srv/share/{cancels}end"),
            "\\\\srv\\share\\end".to_owned(),
        ),
        ("Posix", cancels.clone(), ".".to_owned()),
    ];
    for (flavor, input, rendered_path) in cases {
        writeln!(
            source,
            "    print(rendered(path:lexical_normalize({}, path:PathFlavor.{flavor})))",
            path_literal(&input)
        )
        .unwrap();
        writeln!(expected, "Ok({rendered_path:?})").unwrap();
    }
    for (flavor, input) in [
        ("Posix", format!("/{cancels}../end")),
        ("Windows", format!("C:/{cancels}../end")),
        ("Windows", format!("//srv/share/{cancels}../end")),
    ] {
        writeln!(
            source,
            "    print(rendered(path:lexical_normalize({}, path:PathFlavor.{flavor})))",
            path_literal(&input)
        )
        .unwrap();
        writeln!(expected, "Err(AboveRoot(768))").unwrap();
    }
    let base = format!("/{retained}/base");
    let target = format!("/{retained}/{cancels}target");
    writeln!(
        source,
        "    print(rendered(path:lexical_relative_to({}, {}, path:PathFlavor.Posix)))",
        path_literal(&target),
        path_literal(&base)
    )
    .unwrap();
    writeln!(expected, "Ok(\"../target\")").unwrap();
    let prefix = format!("/{retained}");
    writeln!(
        source,
        "    print(path:lexical_starts_with({}, {}, path:PathFlavor.Posix))",
        path_literal(&target),
        path_literal(&prefix)
    )
    .unwrap();
    writeln!(
        source,
        "    print(rendered(path:lexical_strip_prefix({}, {}, path:PathFlavor.Posix)))",
        path_literal(&target),
        path_literal(&prefix)
    )
    .unwrap();
    writeln!(
        source,
        "    print(rendered(path:lexical_safe_relative({}, path:PathFlavor.Posix)))",
        path_literal(&format!("{retained}/../end"))
    )
    .unwrap();
    writeln!(
        expected,
        "Ok(true)\nOk({:?})\nErr(UnsafeComponent(256))",
        format!("{cancels}target")
    )
    .unwrap();
    assert_lexical_profiles("path-long-chains", &source, &expected);
}

#[test]
fn lexical_context_roots_names_and_common_components() {
    use std::fmt::Write;
    let mut source = lexical_source();
    let mut expected = String::new();
    for (op, flavor, left, right, result) in [
        ("absolute", "Posix", "", "/a//b/.", r#"Ok("/a/b")"#),
        ("absolute", "Posix", "../文", "/src/lib", r#"Ok("/src/文")"#),
        ("absolute", "Posix", "../..", "/a", "Err(AboveRoot(2))"),
        ("absolute", "Posix", "/a/../b", "/x", r#"Ok("/b")"#),
        ("absolute", "Posix", "a", ".", "Err(ExpectedAbsolute)"),
        ("absolute", "Windows", "c:../x", "C:/dir", r#"Ok("C:\\x")"#),
        (
            "absolute",
            "Windows",
            "D:a",
            "C:/dir",
            "Err(IncompatibleRoots)",
        ),
        ("absolute", "Windows", "/x", "D:/dir", r#"Ok("D:\\x")"#),
        (
            "absolute",
            "Windows",
            "/x",
            "//h/s/a",
            r#"Ok("\\\\h\\s\\x")"#,
        ),
        ("absolute", "Windows", "a", "c:dir", "Err(ExpectedAbsolute)"),
        ("absolute", "Windows", "D:/a", "C:/dir", r#"Ok("D:\\a")"#),
        ("absolute", "Windows", "a\0", "C:/dir", "Err(Nul(1))"),
        ("common", "Posix", "/a/beta", "/a/b", r#"Ok("/a")"#),
        ("common", "Posix", "/a/../b", "/a/../c", r#"Ok("/a/..")"#),
        ("common", "Posix", "/a/b", "/a/beta", r#"Ok("/a")"#),
        ("common", "Posix", "a/./b", "a/b", r#"Ok("a")"#),
        ("common", "Posix", "/é", "/e", r#"Ok("/")"#),
        ("common", "Posix", "x", "y", r#"Ok(".")"#),
        ("common", "Windows", "c:/a/b", "C:\\a/B", r#"Ok("c:\\a")"#),
        (
            "common",
            "Windows",
            "//h/s/a",
            "//h/t/a",
            "Err(IncompatibleRoots)",
        ),
        ("common", "Windows", "C:x", "C:/x", "Err(IncompatibleRoots)"),
        (
            "expand_home",
            "Posix",
            "~/a/../",
            "/home/l",
            r#"Ok("/home/l/a/../")"#,
        ),
        ("expand_home", "Posix", "~other", "/x", r#"Ok("~other")"#),
        ("expand_home", "Posix", "~", "dir", "Err(ExpectedAbsolute)"),
        (
            "expand_home",
            "Windows",
            "~\\文",
            "C:/Users/me",
            r#"Ok("C:\\Users\\me\\文")"#,
        ),
        ("expand_home", "Windows", "a/~", "C:/x", r#"Ok("a\\~")"#),
    ] {
        writeln!(
            source,
            "    print(rendered(path:lexical_{op}({}, {}, path:PathFlavor.{flavor})))",
            path_literal(left),
            path_literal(right)
        )
        .unwrap();
        writeln!(expected, "{result}").unwrap();
    }
    for (value, posix, windows) in [
        ("", false, false),
        (".", false, false),
        ("..", false, false),
        ("/", false, false),
        ("a/b", false, false),
        ("a\0b", false, false),
        ("\\", true, false),
        ("a:b", true, false),
        ("LPT².txt", true, false),
        ("aux .txt", true, false),
        ("NUL", true, false),
        ("x.", true, false),
        ("COM10", true, true),
        ("文.env", true, true),
        (".git", true, true),
    ] {
        for (flavor, valid) in [("Posix", posix), ("Windows", windows)] {
            writeln!(
                source,
                "    print(path:lexical_valid_name({}, path:PathFlavor.{flavor}))",
                path_literal(value)
            )
            .unwrap();
            writeln!(expected, "{valid}").unwrap();
        }
    }
    for (flavor, name, kind) in [
        ("Windows", "aUX .log", "ReservedDevice"),
        ("Windows", "COM¹", "ReservedDevice"),
        ("Windows", "a/b", "Invalid"),
        ("Windows", "x.", "Invalid"),
        ("Windows", "..", "Parent"),
        ("Posix", ".", "Current"),
        ("Posix", "aUX .log", "Ordinary"),
        ("Posix", "", "Invalid"),
    ] {
        writeln!(
            source,
            "    print(path:lexical_classify_name({}, path:PathFlavor.{flavor}))",
            path_literal(name)
        )
        .unwrap();
        writeln!(expected, "{kind}").unwrap();
    }
    assert_lexical_profiles("path-context", &source, &expected);
}

#[test]
fn lexical_native_roundtrip_and_explicit_variables() {
    let source = r#"import "phos_libs":fs_path as path
import "phos_libs":text_string as text
def lookup(key Str) -> Str?:
    if key == "ROOT":
        return "/文"
    if key == "EMPTY":
        return ""
    if key == "INVALID":
        return text:encode([0])
    if key == "A_2":
        return "$ROOT"
    return None

def roundtrip(units path:NativeUnits!take) -> Result[path:NativeUnits, path:PathErr]:
    native := path:from_native(units!take)?
    return path:to_native(native!take)

def main():
    raw List[U8] := [47, 255, 47, 128]
    wide List[U16] := [67, 58, 92, 55296, 46, 56320]
    bad List[U8] := [255, 0]
    bad_wide List[U16] := [55296, 0, 56320]
    empty List[U8] := []
    print(roundtrip(path:NativeUnits.Unix(raw!take)))
    print(roundtrip(path:NativeUnits.Windows(wide!take)))
    print(roundtrip(path:NativeUnits.Unix(bad!take)))
    print(roundtrip(path:NativeUnits.Windows(bad_wide!take)))
    print(roundtrip(path:NativeUnits.Unix(empty!take)))
    print(path:expand_variables("$ROOT/$EMPTY/x", lookup, path:MissingVariable.Reject))
    print(path:expand_variables("文/$NO", lookup, path:MissingVariable.Reject))
    print(path:expand_variables("$NO/$A_2/$$", lookup, path:MissingVariable.Keep))
    print(path:expand_variables("x/$NO", lookup, path:MissingVariable.Empty))
    print(path:expand_variables("$INVALID", lookup, path:MissingVariable.Reject))
    print(path:expand_variables("x/$9/文/$", lookup, path:MissingVariable.Reject))
    print(path:expand_variables("${ROOT}", lookup, path:MissingVariable.Reject))
    print(path:expand_variables(text:encode([233, 0]), lookup, path:MissingVariable.Keep))
    print(path:expand_variables("", lookup, path:MissingVariable.Reject))
"#;
    assert_lexical_profiles(
        "path-raw-context",
        source,
        r#"Ok(Unix([47, 255, 47, 128]))
Ok(Windows([67, 58, 92, 55296, 46, 56320]))
Err(Nul(1))
Err(Nul(1))
Ok(Unix([]))
Ok("/文//x")
Err(UnknownVariable(4))
Ok("$NO/$ROOT/$")
Ok("x/")
Err(Nul(0))
Ok("x/$9/文/$")
Ok("${ROOT}")
Err(Nul(2))
Ok("")
"#,
    );
}

#[test]
fn lexical_context_handbook_examples() {
    let manual = include_str!("examples-path.md");
    for (heading, tag, expected) in [
        (
            "## Kurzformen",
            "path-short-doc",
            "Some(\"archive.tar.gz\")\nSome(\"gz\")\nNone\nSome(\"\")\nNone\n",
        ),
        (
            "## Arbeitsverzeichnis",
            "path-absolute-doc",
            "C:\\work\\src\n/a\nfalse\nErr(IncompatibleRoots)\nOk(true)\n",
        ),
        (
            "## Home und Variablen",
            "path-home-doc",
            "/home/Mira/docs\nErr(UnknownVariable(0))\nOk(true)\n",
        ),
        (
            "## Native Pfaddaten",
            "path-native-doc",
            "Ok(Unix([47, 255]))\nErr(Nul(1))\n",
        ),
    ] {
        let (_, section) = manual.split_once(heading).unwrap();
        let (_, example) = section.split_once("```phos\n").unwrap();
        let (source, _) = example.split_once("```").unwrap();
        assert_lexical_profiles(tag, source, expected);
    }
}

#[test]
fn lexical_prefix_exact_boundaries_match_portable_oracle() {
    use std::fmt::Write;
    let mut source =
        String::from("import \"phos_libs\":fs_path as path\nimport \"phos_libs\":text_string as text\n\ndef main():\n");
    let mut expected = String::new();
    let cases = include_str!("../.dev/references/path_prefix_exact.txt");
    for line in cases.lines() {
        let [flavor, value, prefix, suffix]: [&str; 4] =
            line.split('|').collect::<Vec<_>>().try_into().unwrap();
        let args = format!(
            "{}, {}, path:PathFlavor.{flavor}",
            path_literal(value),
            path_literal(prefix)
        );
        writeln!(source, "    print(path:lexical_starts_with({args}))").unwrap();
        writeln!(source, "    print(path:lexical_strip_prefix({args}))").unwrap();
        let matched = suffix != "<mismatch>";
        writeln!(expected, "Ok({matched})").unwrap();
        let components = match suffix {
            "<mismatch>" | "<empty>" => vec![],
            _ => suffix.trim_end_matches('/').split('/').collect::<Vec<_>>(),
        };
        if matched {
            writeln!(
                expected,
                "Ok(PathParts {{ flavor: {flavor}, root: Relative, components: {components:?}, trailing_separator: {} }})",
                suffix.ends_with('/')
            ).unwrap();
        } else {
            expected.push_str("Err(PrefixMismatch)\n");
        }
        #[cfg(unix)]
        if flavor == "Posix" {
            let reference = std::path::Path::new(value).strip_prefix(prefix);
            assert_eq!(matched, reference.is_ok(), "{line}");
            if let Ok(rest) = reference {
                assert!(
                    rest.iter().eq(components.iter().map(std::ffi::OsStr::new)),
                    "{line}"
                );
            }
        }
    }
    assert_eq!(cases.lines().count(), 91);
    assert_lexical_profiles("path-exact-boundaries", &source, &expected);
}
