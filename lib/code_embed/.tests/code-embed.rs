use super::cli_project::Project;

fn both(project: &Project, source: &str, expected: &str) {
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
    }
}

#[test]
fn handbook() {
    let p = Project::new("code-embed-handbook");
    p.write("hilfe.txt", "Hallo");
    let doc = include_str!("examples-code-embed.md");
    let block = |lang: &str| doc.split_once(lang).unwrap().1.split_once("```").unwrap().0;
    let source = block("```phos\n");
    let expected = block("```text\n");
    both(&p, source, expected);
    let insert = doc
        .split("```phos\n")
        .nth(2)
        .unwrap()
        .split_once("```")
        .unwrap()
        .0;
    let expanded = source.replace("    return None", &format!("{insert}    return None"));
    both(
        &p,
        &expanded,
        &format!("{expected}[72, 97, 108, 108, 111]\n"),
    );
}

const PRELUDE: &str = r#"import "phos_libs":code_embed as embed
from "phos_libs":code_embed import EmbedErr

def main() -> Result[None, EmbedErr]:
    some := embed:resource("x/y", @embed("data"), "application/octet-stream")
    files := embed:filesystem([some!take])?
"#;

#[test]
fn copies() {
    let p = Project::new("code-embed-copies");
    std::fs::write(p.0.join("data"), [255, 0, 65, 66]).unwrap();
    let source = format!(
        r#"{PRELUDE}
    index := embed:open(files, "x/y")?
    full := embed:read(files, "x/y")?
    part := embed:read_range(files, "x/y", 1, 3)?
    first := 0
    if first in 0..len(full):
        full[first] = 3
    if first in 0..len(part):
        part[first] = 4
    print(full, part)
    entries := files.value!read
    if index in 0..len(entries):
        raw Slice[U8] := entries[index].raw()
        print(raw)
    print(embed:read(files, "x/y"))
    return None
"#
    );
    both(
        &p,
        &source,
        "[3, 0, 65, 66] [4, 65]\n[255, 0, 65, 66]\nOk([255, 0, 65, 66])\n",
    );
    p.write(
        "main.phos",
        &format!(
            "{PRELUDE}    files.value.append(embed:resource(\"fake\", [], \"\"))\n    return None\n"
        ),
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success()
                && (error.contains("schreibgeschützt") || error.contains("DerefMut")),
            "{out:?}"
        );
    }
}

#[test]
fn rejects_aliases_devices_conflicts_and_out_of_bounds() {
    use std::fmt::Write;
    let p = Project::new("code-embed-errors");
    std::fs::write(p.0.join("data"), [1, 2, 3]).unwrap();
    let mut source = format!("import \"phos_libs\":text_string as text\n{PRELUDE}");
    let mut expected = String::new();
    for bad in [
        "",
        "..",
        "./x",
        "x/.",
        "x/..",
        "x/../y",
        "x/./y",
        "x//y",
        "/",
        "/x",
        "x/",
        "x\\y",
        "\\\\srv\\z",
        "//srv/z",
        "C:x",
        "D:/x",
        "file:stream",
        "x\0y",
        "dir/\n",
        "aux",
        "coN.txt",
        "a/LPT1",
        "x. ",
        "x.",
        "a?",
    ] {
        let points: Vec<_> = bad.chars().map(u32::from).collect();
        let name = format!("text:encode({points:?})");
        writeln!(source, "    print(embed:open(files, {name}), embed:filesystem([embed:resource({name}, [], \"\")]))").unwrap();
        expected.push_str("Err(InvalidName) Err(InvalidName)\n");
    }
    source.push_str(r#"
    print(embed:filesystem([embed:resource(".", [], "")]))
    print(embed:filesystem([embed:resource("a", [], ""), embed:resource("a", [], "")]))
    print(embed:filesystem([embed:resource("a/b", [], ""), embed:resource("a!", [], ""), embed:resource("a", [], "")]))
    print(embed:read(files, "x"), embed:read(files, "."), embed:read_dir(files, "x/y"))
    print(embed:metadata(files, "z"), embed:read_dir(files, "X"), embed:read(files, "x/Y"))
    print(embed:read_dir(files, "./x"), embed:metadata(files, "./x"))
"#);
    expected.push_str("Err(InvalidName)\nErr(Conflict)\nErr(Conflict)\nErr(IsDirectory) Err(IsDirectory) Err(NotDirectory)\nErr(Missing) Err(Missing) Err(Missing)\nErr(InvalidName) Err(InvalidName)\n");
    for (begin, end) in [
        (-1, 0),
        (1, -1),
        (2, 1),
        (0, 4),
        (4, 4),
        (0, i64::MAX),
        (i64::MAX, i64::MAX),
        (3, 3),
        (0, 3),
        (0, 0),
        (2, 3),
    ] {
        writeln!(
            source,
            "    print(embed:read_range(files, \"x/y\", {begin}, {end}))"
        )
        .unwrap();
        if let Some(bytes) = [1u8, 2, 3].get(begin as usize..end as usize) {
            writeln!(expected, "Ok({bytes:?})").unwrap();
        } else {
            expected.push_str("Err(InvalidRange)\n");
        }
    }
    source.push_str("    return None\n");
    both(&p, &source, &expected);
}

#[test]
fn tree_metadata_and_binary_format() {
    let p = Project::new("code-embed-tree");
    std::fs::write(p.0.join("data"), [255, 0, 7]).unwrap();
    let fixture: [(&str, &str, &[u8]); 4] = [
        ("a!", "", b""),
        ("a/b/c", "text/plain", "Grüße".as_bytes()),
        ("a/b/d", "bin", &[255, 0, 7]),
        ("文", "α", b"Z"),
    ];
    let mut wire = b"HEM1".to_vec();
    wire.extend(4_u64.to_le_bytes());
    for (name, media, data) in fixture {
        for field in [name.as_bytes(), media.as_bytes(), data] {
            wire.extend((field.len() as u64).to_le_bytes());
            wire.extend(field);
        }
    }
    let source = format!(
        r#"import "phos_libs":code_embed as embed
from "phos_libs":code_embed import EmbedErr

def main() -> Result[None, EmbedErr]:
    empty := embed:filesystem([])?
    print(embed:read_dir(empty, "."), embed:assets(empty), embed:write_resources(empty, 12))
    item := embed:string_resource("文", "Z", "α")
    binary := embed:resource("a/b/d", @embed("data"), "bin")
    help := embed:string_resource("a/b/c", "Grüße", "text/plain")
    files := embed:filesystem([item!take, binary!take, embed:resource("a!", [], ""), help!take])?
    print(embed:assets(files))
    print(embed:read_dir(files, "."), embed:read_dir(files, "a"), embed:read_dir(files, "a/b"))
    entry := embed:metadata(files, "a/b/c")?
    folder := embed:metadata(files, "a")?
    root := embed:metadata(files, ".")?
    print(entry.name, entry.directory, entry.size, entry.media)
    print(folder.name, folder.directory, folder.size, root.directory)
    print(embed:read(files, "a!"), embed:read_range(files, "a!", 0, 0))
    print(embed:write_resources(files, -1), embed:write_resources(files, {}))
    print(embed:write_resources(files, {}))
    return None
"#,
        wire.len() - 1,
        wire.len()
    );
    both(
        &p,
        &source,
        &format!(
            r#"Ok([]) [] Ok([72, 69, 77, 49, 0, 0, 0, 0, 0, 0, 0, 0])
["a!", "a/b/c", "a/b/d", "文"]
Ok(["a", "a!", "文"]) Ok(["b"]) Ok(["c", "d"])
a/b/c false 7 text/plain
a true 0 true
Ok([]) Ok([])
Err(TooLarge) Err(TooLarge)
Ok({wire:?})
"#
        ),
    );
}

#[test]
fn standalone_after_removing_inputs() {
    let p = Project::new("code-embed-standalone");
    let source = format!(
        r#"{PRELUDE}
    info := embed:metadata(files, "x/y")?
    print(info.size, embed:read_range(files, "x/y", info.size - 4, info.size))
    print(embed:assets(files), embed:read(files, "unlisted"))
    return None
"#
    );
    p.write("main.phos", &source);
    p.write("unlisted", "not selected");
    for profile in ["dev", "prod"] {
        let data = p.0.join("data");
        let binary =
            p.0.join(format!("program-{profile}{}", std::env::consts::EXE_SUFFIX));
        let bytes: Vec<_> = (0..=u8::MAX).cycle().take(1 << 20).collect();
        std::fs::write(&data, bytes).unwrap();
        let out = p.invoke(
            "build",
            &["./main.phos", "-p", profile, "-o", binary.to_str().unwrap()],
        );
        assert!(out.status.success(), "{out:?}");
        std::fs::remove_file(data).unwrap();
        let out = std::process::Command::new(binary)
            .current_dir(&p.0)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            out.stdout,
            b"1048576 Ok([252, 253, 254, 255])\n[\"x/y\"] Err(Missing)\n"
        );
    }
}

#[test]
fn many_entries_and_deep_names() {
    let p = Project::new("code-embed-many");
    let deep = format!("{}End", "文/".repeat(512));
    let source = format!(
        r#"import "phos_libs":code_embed as embed
from "phos_libs":code_embed import EmbedErr, Resource

def main() -> Result[None, EmbedErr]:
    items List[Resource] := []
    for index in 0..1024:
        items.append(embed:string_resource(f"lib/{{index}}/main.phos", f"{{index}}", "text/plain"))
    items.append(embed:string_resource("{deep}", "ok", ""))
    items.append(embed:string_resource("é", "a", ""))
    items.append(embed:string_resource("é", "b", ""))
    files := embed:filesystem(items!take)?
    names := embed:assets(files)
    direct := embed:read_dir(files, "lib")?
    print(len(names), direct)
    print(embed:read(files, "lib/1023/main.phos"), embed:read(files, "{deep}"))
    print(embed:read(files, "é"), embed:read(files, "é"))
    return None
"#
    );
    let mut names: Vec<_> = (0..1024).map(|i| i.to_string()).collect();
    names.sort();
    both(
        &p,
        &source,
        &format!("1027 {names:?}\nOk([49, 48, 50, 51]) Ok([111, 107])\nOk([97]) Ok([98])\n"),
    );
}
