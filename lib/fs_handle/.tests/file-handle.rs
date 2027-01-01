use super::cli_project::Project;

#[test]
fn owned_file_handle_io() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File, FileErr, Mode

def valid_label(value Str) -> Bool:
    return len(value) > 0

def exercise() -> Result[None, FileErr]:
    handle := files:open("sample", Mode.CreateNew)?
    label := f"{handle.value}"
    if valid_label(label):
        imitation := File(label)
        print(files:write(imitation!mut, [99]))
        print(files:close(imitation!take))
    owner := handle!take
    files:write_all(owner!mut, [7, 8, 9])?
    print(files:position(owner)?)
    print(files:seek(owner!mut, 0)?)
    buffer List[U8] := [99, 99]
    print(files:read(owner!mut, buffer!mut)?)
    print(buffer)
    print(files:read(owner!mut, buffer!mut)?)
    print(buffer)
    print(files:read(owner!mut, buffer!mut)?)
    print(files:seek(owner!mut, -1))
    print(files:position(owner)?)
    files:sync(owner, true)?
    files:close(owner!take)?
    reader := files:open("sample", Mode.Read)?
    print(files:write(reader!mut, [1]))
    files:close(reader!take)?
    tail := files:open("sample", Mode.Append)?
    print(files:seek(tail!mut, 0))
    print(files:read(tail!mut, buffer!mut))
    files:write_all(tail!mut, [10])?
    files:close(tail!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "Err(Closed)\nErr(Closed)\n3\n0\n2\n[7, 8]\n1\n[9, 8]\n0\n",
        "Err(InvalidOffset)\n3\nErr(WrongMode)\nErr(WrongMode)\nErr(WrongMode)\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-io");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), [7, 8, 9, 10]);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn close_and_scope_exit_release_descriptors() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import FileErr, Mode

def!rs descriptor_count() -> Int:
    return rs() -> Int { std::fs::read_dir("/proc/self/fd").map(|items| items.count() as i64).unwrap_or(-1) }

def implicit_close() -> Result[None, FileErr]:
    local := files:open("sample", Mode.Read)?
    print(files:position(local)?)
    return None

def error_close() -> Result[None, FileErr]:
    local := files:open("sample", Mode.Read)?
    _ := files:seek(local!mut, -1)?
    return None

def exercise() -> Result[None, FileErr]:
    before := descriptor_count()
    print(before > 0)
    owner := files:open("sample", Mode.Read)?
    print(descriptor_count() == before + 1)
    files:close(owner!take)?
    print(descriptor_count() == before)
    implicit_close()?
    print(descriptor_count() == before)
    print(error_close())
    print(descriptor_count() == before)
    return None

def main():
    print(exercise())
"#;
    let expected = "true\ntrue\ntrue\n0\ntrue\nErr(InvalidOffset)\ntrue\nOk(())\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-drop");
        project.write("sample", "fixture");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[test]
fn file_handle_cannot_be_copied_or_closed_twice() {
    let cases = [
        r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File

def reject_copy(handle File!take):
    other := handle!copy
    print(files:position(other))

def main():
    reject_copy(File("label"))
"#,
        r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File

def reject_reuse(handle File!take):
    print(files:close(handle!take))
    print(files:close(handle!take))

def main():
    reject_reuse(File("label"))
"#,
    ];
    for (index, source) in cases.into_iter().enumerate() {
        let project = Project::new("file-handle-ownership");
        project.write("main.phos", source);
        for profile in ["dev", "prod"] {
            let result = project.invoke("check", &["main.phos", "-p", profile]);
            assert!(!result.status.success(), "{profile}, case {index}: unexpected ownership violation accepted");
            let text = String::from_utf8_lossy(&result.stderr);
            if index == 0 {
                assert!(text.contains("__before_free__") || text.contains("!copy"), "{profile}: {result:?}");
            } else {
                assert!(text.contains("!take") || text.contains("verbraucht") || text.contains("verschoben"), "{profile}: {result:?}");
            }
        }
    }
}

#[cfg(unix)]
#[test]
fn absolute_io_preserves_cursor_and_reports_errors() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File, FileErr, Mode

def exercise() -> Result[None, FileErr]:
    file := files:open("sample", Mode.Update)?
    print(files:seek(file!mut, 2)?)
    buffer List[U8] := [99, 99, 99]
    print(files:read_at(file, buffer!mut, 3)?)
    print(buffer)
    print(files:read_at(file, buffer!mut, 4)?)
    print(files:read_at(file, buffer!mut, -1))
    print(files:write_at(file, [8, 9], -1))
    print(files:write_at(file, [8, 9], 0)?)
    print(files:position(file)?)
    print(files:read(file!mut, buffer!mut)?)
    print(buffer)
    files:close(file!take)?
    reader := files:open("sample", Mode.Read)?
    print(files:write_at(reader, [1], 0))
    print(files:read_at(reader, buffer!mut, 0)?)
    print(buffer)
    files:close(reader!take)?
    tail := files:open("sample", Mode.Append)?
    print(files:write_at(tail, [1], 0))
    print(files:read_at(tail, buffer!mut, 0))
    files:close(tail!take)?
    fake := File("fake")
    print(files:read_at(fake, buffer!mut, 0))
    print(files:write_at(fake, [1], 0))
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "2\n1\n[4, 99, 99]\n0\nErr(InvalidOffset)\nErr(InvalidOffset)\n2\n",
        "2\n2\n[3, 4, 99]\nErr(WrongMode)\n3\n[8, 9, 3]\n",
        "Err(WrongMode)\nErr(WrongMode)\nErr(Closed)\nErr(Closed)\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-positional");
        std::fs::write(project.0.join("sample"), [1, 2, 3, 4]).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), [8, 9, 3, 4]);
    }
}

#[test]
fn change_length_preserves_cursor_and_reports_errors() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File, FileErr, Mode

def exercise() -> Result[None, FileErr]:
    file := files:open("sample", Mode.Update)?
    print(files:seek(file!mut, 4)?)
    print(files:truncate(file!mut, -1))
    files:truncate(file!mut, 2)?
    print(files:position(file)?)
    buffer List[U8] := [99, 99]
    print(files:read(file!mut, buffer!mut)?)
    files:truncate(file!mut, 6)?
    print(files:position(file)?)
    print(files:read(file!mut, buffer!mut)?)
    print(buffer)
    files:close(file!take)?
    reader := files:open("sample", Mode.Read)?
    print(files:truncate(reader!mut, 0))
    files:close(reader!take)?
    tail := files:open("sample", Mode.Append)?
    print(files:truncate(tail!mut, 0))
    files:close(tail!take)?
    fake := File("fake")
    print(files:truncate(fake!mut, 0))
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "4\nErr(InvalidOffset)\n4\n0\n4\n2\n[0, 0]\n",
        "Err(WrongMode)\nErr(WrongMode)\nErr(Closed)\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-length");
        std::fs::write(project.0.join("sample"), [1, 2, 3, 4]).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), [1, 2, 0, 0, 0, 0]);
    }
}

#[test]
fn metadata_reports_open_file_and_entry_size_and_errors() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File, FileErr, Mode

def exercise() -> Result[None, FileErr]:
    reader := files:open("sample", Mode.Read)?
    info := files:metadata(reader)?
    print(info.size)
    entry := files:entry_metadata("sample")?
    print(entry.kind)
    print(entry.info.size)
    folder := files:entry_metadata("folder")?
    print(folder.kind)
    print(files:entry_metadata(""))
    print(files:entry_metadata("missing"))
    fake := File("fake")
    print(files:metadata(fake))
    print(files:same_file(reader, fake))
    files:close(reader!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = "4\nRegular\n4\nDirectory\nErr(InvalidPath)\nErr(NotFound)\nErr(Closed)\nErr(Closed)\nOk(())\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-metadata");
        project.write("sample", "data");
        std::fs::create_dir(project.0.join("folder")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[cfg(unix)]
#[test]
fn metadata_identity_and_symlink_entry() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import FileErr, Mode

def!rs replace_path() -> Bool:
    return rs() -> Bool {
        std::fs::rename("sample", "moved").is_ok() && std::fs::write("sample", b"new file").is_ok()
    }

def exercise() -> Result[None, FileErr]:
    original := files:open("sample", Mode.Read)?
    hardlink := files:open("hardlink", Mode.Read)?
    other := files:open("other", Mode.Read)?
    print(files:same_file(original, hardlink)?)
    print(files:same_file(original, other)?)
    info := files:metadata(original)?
    print(info.links)
    link := files:entry_metadata("link")?
    print(link.kind)
    print(link.info.size)
    dangling := files:entry_metadata("dangling")?
    print(dangling.kind)
    print(replace_path())
    after := files:metadata(original)?
    print(after.size)
    current := files:open("sample", Mode.Read)?
    current_info := files:metadata(current)?
    print(current_info.size)
    print(files:same_file(original, current)?)
    print(files:same_file(original, hardlink)?)
    print(files:position(original)?)
    files:close(current!take)?
    files:close(original!take)?
    files:close(hardlink!take)?
    files:close(other!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = "true\nfalse\nSome(2)\nSymlink\n6\nSymlink\ntrue\n4\n8\nfalse\ntrue\n0\nOk(())\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-identity");
        project.write("sample", "data");
        project.write("other", "data");
        std::fs::hard_link(project.0.join("sample"), project.0.join("hardlink")).unwrap();
        std::os::unix::fs::symlink("sample", project.0.join("link")).unwrap();
        std::os::unix::fs::symlink("missing", project.0.join("dangling")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[test]
fn directory_cursor_batches_eof_and_invalid_inputs() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import DirectoryCursor, FileErr

def exercise() -> Result[None, FileErr]:
    print(files:open_directory(""))
    print(files:open_directory("missing"))
    print(files:open_directory("sample"))
    cursor := files:open_directory("folder")?
    fake := DirectoryCursor("directory")
    print(files:next_entry(fake!mut))
    print(files:close_directory(fake!take))
    print(files:read_directory(cursor!mut, 0))
    print(files:read_directory(cursor!mut, 1025))
    owner := cursor!take
    first := files:read_directory(owner!mut, 1)?
    print(len(first))
    second := files:open_directory("folder")?
    independent := files:read_directory(second!mut, 1)?
    print(len(independent))
    files:close_directory(second!take)?
    rest := files:read_directory(owner!mut, 2)?
    print(len(rest))
    print(files:next_entry(owner!mut))
    print(files:next_entry(owner!mut))
    remaining := files:read_directory(owner!mut, 1024)?
    print(len(remaining))
    files:close_directory(owner!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "Err(InvalidPath)\nErr(NotFound)\nErr(InvalidInput)\n",
        "Err(Closed)\nErr(Closed)\nErr(InvalidInput)\nErr(InvalidInput)\n",
        "1\n1\n2\nOk(None)\nOk(None)\n0\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("directory-cursor-batches");
        project.write("sample", "data");
        project.write("folder/one", "1");
        project.write("folder/two", "2");
        project.write("folder/three", "3");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[cfg(unix)]
#[test]
fn directory_cursor_native_name_and_symlink_metadata() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import FileErr

def exercise() -> Result[None, FileErr]:
    print(files:open_directory("link"))
    cursor := files:open_directory("folder")?
    next := files:next_entry(cursor!mut)?
    match next!take:
        Some(entry):
            print(entry.name_bytes)
            info := entry.metadata?
            print(info.kind)
            print(info.info.size)
        None:
            print("unexpected end")
    print(files:next_entry(cursor!mut))
    files:close_directory(cursor!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = "Err(Symlink)\n[255]\nSymlink\n7\nOk(None)\nOk(())\n";
    for profile in ["dev", "prod"] {
        use std::os::unix::ffi::OsStrExt;
        let project = Project::new("directory-cursor-native");
        std::fs::create_dir(project.0.join("folder")).unwrap();
        std::os::unix::fs::symlink("folder", project.0.join("link")).unwrap();
        std::os::unix::fs::symlink(
            "missing",
            project.0.join("folder").join(std::ffi::OsStr::from_bytes(&[255])),
        ).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn directory_cursor_releases_descriptors() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import FileErr

def!rs descriptor_count() -> Int:
    return rs() -> Int { std::fs::read_dir("/proc/self/fd").map(|items| items.count() as i64).unwrap_or(-1) }

def implicit_close() -> Result[None, FileErr]:
    cursor := files:open_directory("folder")?
    _item := files:next_entry(cursor!mut)?
    return None

def error_close() -> Result[None, FileErr]:
    cursor := files:open_directory("folder")?
    _items := files:read_directory(cursor!mut, 0)?
    return None

def exercise() -> Result[None, FileErr]:
    before := descriptor_count()
    print(before > 0)
    owner := files:open_directory("folder")?
    print(descriptor_count() == before + 1)
    files:close_directory(owner!take)?
    print(descriptor_count() == before)
    implicit_close()?
    print(descriptor_count() == before)
    print(error_close())
    print(descriptor_count() == before)
    owner2 := files:open_directory("folder")?
    _items := files:read_directory(owner2!mut, 1024)?
    print(descriptor_count() == before)
    files:close_directory(owner2!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = "true\ntrue\ntrue\ntrue\nErr(InvalidInput)\ntrue\ntrue\nOk(())\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("directory-cursor-drop");
        project.write("folder/sample", "data");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[test]
fn directory_cursor_cannot_be_copied_or_closed_twice() {
    let cases = [
        r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import DirectoryCursor

def reject_copy(cursor DirectoryCursor!take):
    other := cursor!copy
    print(files:close_directory(other!take))

def main():
    reject_copy(DirectoryCursor("directory"))
"#,
        r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import DirectoryCursor

def reject_reuse(cursor DirectoryCursor!take):
    print(files:close_directory(cursor!take))
    print(files:close_directory(cursor!take))

def main():
    reject_reuse(DirectoryCursor("directory"))
"#,
    ];
    for (index, source) in cases.into_iter().enumerate() {
        let project = Project::new("directory-cursor-ownership");
        project.write("main.phos", source);
        for profile in ["dev", "prod"] {
            let result = project.invoke("check", &["main.phos", "-p", profile]);
            assert!(!result.status.success(), "{profile}, case {index}: unexpected ownership violation accepted");
            let text = String::from_utf8_lossy(&result.stderr);
            if index == 0 {
                assert!(text.contains("__before_free__") || text.contains("!copy"), "{profile}: {result:?}");
            } else {
                assert!(text.contains("!take") || text.contains("verbraucht") || text.contains("verschoben"), "{profile}: {result:?}");
            }
        }
    }
}

#[test]
fn directory_cursor_batch_preserves_prefix_before_iteration_error() {
    // Exercise the real batching source with a deterministic failing cursor.
    // Triggering a late OS iterator failure itself is filesystem-dependent.
    for profile in ["dev", "prod"] {
        let project = Project::new("directory-cursor-prefix");
        project.write("batch.phos", include_str!("../read_directory.phos"));
        project.write(
            "handle.phos",
            "type FileErr one:\n    InvalidInput\n    PermissionDenied\n",
        );
        project.write("directory.phos", r#"from .handle import FileErr

type DirectoryCursor all:
    count Int

type DirectoryEntry all:
    index Int

def next_entry(cursor DirectoryCursor!mut) -> Result[DirectoryEntry?, FileErr]:
    if cursor.count == 2:
        return Err(FileErr.PermissionDenied)
    cursor.count += 1
    return Some(DirectoryEntry(cursor.count))
"#);
        project.write("main.phos", r#"from .batch import read_directory
from .directory import DirectoryCursor
from .handle import FileErr

def exercise() -> Result[None, FileErr]:
    cursor := DirectoryCursor(0)
    prefix := read_directory(cursor!mut, 3)?
    for entry in prefix:
        print(entry.index)
    print(read_directory(cursor!mut, 1))
    print(read_directory(cursor!mut, 3))
    return None

def main():
    print(exercise())
"#);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout),
            "1\n2\nErr(PermissionDenied)\nErr(PermissionDenied)\nOk(())\n", "{profile}");
    }
}

#[cfg(unix)]
#[test]
fn handle_permissions_only_change_ordinary_mode_bits() {
    use std::os::unix::fs::PermissionsExt;

    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File, FileErr, Mode

def exercise() -> Result[None, FileErr]:
    owner := files:open("sample", Mode.Update)?
    files:set_permissions(owner!mut, 256)?
    readonly := files:metadata(owner)?
    print(readonly.readonly)
    print(files:set_permissions(owner!mut, -1))
    print(files:set_permissions(owner!mut, 512))
    after := files:metadata(owner)?
    print(after.mode == readonly.mode)
    print(after.readonly)
    files:set_permissions(owner!mut, 384)?
    writable := files:metadata(owner)?
    print(writable.readonly)
    files:close(owner!take)?
    reader := files:open("sample", Mode.Read)?
    print(files:set_permissions(reader!mut, 0))
    files:close(reader!take)?
    fake := File("fake")
    print(files:set_permissions(fake!mut, 384))
    return None

def main():
    print(exercise())
"#;
    let expected = "true\nErr(InvalidInput)\nErr(InvalidInput)\ntrue\ntrue\nfalse\nErr(WrongMode)\nErr(Closed)\nOk(())\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-permissions");
        project.write("sample", "fixture");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        let mode = std::fs::metadata(project.0.join("sample")).unwrap().permissions().mode();
        assert_eq!(mode & 0o7777, 0o600);
    }
}

#[cfg(unix)]
#[test]
fn handle_times_preserve_omitted_fields_and_reject_invalid_values() {
    use std::time::{Duration, UNIX_EPOCH};

    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File, FileErr, Mode

def exercise() -> Result[None, FileErr]:
    owner := files:open("sample", Mode.Update)?
    epoch I128 := 0
    before I128 := -1500000000
    precise I128 := 1600000000123456789
    files:set_times(owner!mut, Some(before), Some(epoch))?
    first := files:metadata(owner)?
    print(first.accessed_ns)
    print(first.modified_ns)
    files:set_times(owner!mut, None, Some(precise))?
    second := files:metadata(owner)?
    print(second.accessed_ns)
    print(second.modified_ns)
    files:set_times(owner!mut, Some(epoch), None)?
    print(files:set_times(owner!mut, None, None))
    large I128 := 9223372036854775807
    huge := large * large
    print(files:set_times(owner!mut, Some(before), Some(huge)))
    print(files:set_times(owner!mut, Some(-huge), Some(epoch)))
    after := files:metadata(owner)?
    print(after.accessed_ns)
    print(after.modified_ns)
    files:close(owner!take)?
    reader := files:open("sample", Mode.Read)?
    print(files:set_times(reader!mut, None, Some(epoch)))
    files:close(reader!take)?
    fake := File("fake")
    print(files:set_times(fake!mut, None, Some(epoch)))
    return None

def main():
    print(exercise())
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-times");
        project.write("sample", "fixture");
        project.write("main.phos", source);
        // Compare precision against a direct request on the same filesystem.
        let reference = std::fs::File::create_new(project.0.join("reference")).unwrap();
        reference.set_times(std::fs::FileTimes::new()
            .set_accessed(UNIX_EPOCH - Duration::from_millis(1500))
            .set_modified(UNIX_EPOCH + Duration::new(1_600_000_000, 123_456_789))).unwrap();
        let info = reference.metadata().unwrap();
        let before = UNIX_EPOCH.duration_since(info.accessed().unwrap()).unwrap().as_nanos();
        let precise = info.modified().unwrap().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let expected = format!(
            "Some(-{before})\nSome(0)\nSome(-{before})\nSome({precise})\nErr(InvalidInput)\nErr(InvalidInput)\nErr(InvalidInput)\nSome(0)\nSome({precise})\nErr(WrongMode)\nErr(Closed)\nOk(())\n"
        );
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        let actual = std::fs::metadata(project.0.join("sample")).unwrap();
        assert_eq!(actual.accessed().unwrap(), UNIX_EPOCH);
        assert_eq!(actual.modified().unwrap(), info.modified().unwrap());
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"fixture");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn handle_try_lock_contention_and_release() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File, FileErr, Mode

def implicit_release() -> Result[None, FileErr]:
    owner := files:open("sample", Mode.Update)?
    files:try_lock(owner!mut, true)?
    return None

def error_release() -> Result[None, FileErr]:
    owner := files:open("sample", Mode.Update)?
    files:try_lock(owner!mut, true)?
    files:try_lock(owner!mut, true)?
    return None

def exercise() -> Result[None, FileErr]:
    first := files:open("sample", Mode.Read)?
    second := files:open("sample", Mode.Read)?
    third := files:open("sample", Mode.Update)?
    print(files:unlock(first!mut))
    files:try_lock(first!mut, false)?
    files:try_lock(second!mut, false)?
    print(files:try_lock(first!mut, false))
    print(files:try_lock(first!mut, true))
    print(files:try_lock(third!mut, true))
    print(files:unlock(third!mut))
    files:unlock(first!mut)?
    print(files:try_lock(third!mut, true))
    files:close(second!take)?
    files:try_lock(third!mut, true)?
    print(files:try_lock(first!mut, false))
    files:unlock(third!mut)?
    print(files:unlock(third!mut))
    implicit_release()?
    files:try_lock(third!mut, true)?
    files:unlock(third!mut)?
    print(error_release())
    files:try_lock(third!mut, true)?
    files:close(third!take)?
    files:try_lock(first!mut, false)?
    files:close(first!take)?
    fake := File("fake")
    print(files:try_lock(fake!mut, true))
    print(files:unlock(fake!mut))
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "Err(NotLocked)\nErr(Busy)\nErr(Busy)\nErr(Busy)\nErr(NotLocked)\n",
        "Err(Busy)\nErr(Busy)\nErr(NotLocked)\nErr(Busy)\nErr(Closed)\nErr(Closed)\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-lock");
        project.write("sample", "fixture");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"fixture");
    }
}

#[test]
fn same_contents_handles_block_boundaries_and_errors() {
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:same_contents("empty", "empty"))
    print(files:same_contents("empty", "large"))
    print(files:same_contents("large", "empty"))
    print(files:same_contents("large", "equal"))
    print(files:same_contents("large", "changed"))
    print(files:same_contents("large", "shorter"))
    print(files:same_contents("shorter", "large"))
    print(files:same_contents("large", "missing"))
    print(files:same_contents("", "large"))
    print(files:same_contents("folder", "large"))
"#;
    let expected = concat!(
        "Ok(true)\nOk(false)\nOk(false)\nOk(true)\nOk(false)\nOk(false)\n",
        "Ok(false)\nErr(NotFound)\nErr(InvalidPath)\nErr(NotRegular)\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-compare");
        project.write("empty", "");
        std::fs::create_dir(project.0.join("folder")).unwrap();
        let data: Vec<u8> = (0..32_769).map(|i| (i % 251) as u8).collect();
        std::fs::write(project.0.join("large"), &data).unwrap();
        std::fs::write(project.0.join("equal"), &data).unwrap();
        std::fs::write(project.0.join("shorter"), &data[..32_768]).unwrap();
        let mut changed = data.clone();
        changed[16_384] ^= 0xff;
        std::fs::write(project.0.join("changed"), &changed).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("large")).unwrap(), data);
    }
}

#[cfg(unix)]
#[test]
fn read_link_returns_raw_target_without_following_it() {
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:read_link("raw"))
    print(files:read_link("dangling"))
    print(files:read_link("link"))
    print(files:read_link("missing"))
    print(files:read_link(""))
    print(files:read_link("sample"))
    print(files:same_contents("link", "sample"))
"#;
    let expected = concat!(
        "Ok([255, 47, 120])\nOk([109, 105, 115, 115, 105, 110, 103])\n",
        "Ok([115, 97, 109, 112, 108, 101])\nErr(NotFound)\n",
        "Err(InvalidPath)\nErr(InvalidInput)\nErr(Symlink)\n"
    );
    for profile in ["dev", "prod"] {
        use std::os::unix::ffi::OsStrExt;
        let project = Project::new("file-handle-read-link");
        project.write("sample", "fixture");
        std::os::unix::fs::symlink(std::ffi::OsStr::from_bytes(&[255, 47, 120]), project.0.join("raw")).unwrap();
        std::os::unix::fs::symlink("missing", project.0.join("dangling")).unwrap();
        std::os::unix::fs::symlink("sample", project.0.join("link")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn same_contents_releases_handles_on_result_and_error() {
    let source = r#"import "phos_libs":fs_handle as files

def!rs descriptor_count() -> Int:
    return rs() -> Int { std::fs::read_dir("/proc/self/fd").map(|items| items.count() as i64).unwrap_or(-1) }

def main():
    before := descriptor_count()
    print(before > 0)
    print(files:same_contents("sample", "sample"))
    print(descriptor_count() == before)
    print(files:same_contents("sample", "other"))
    print(descriptor_count() == before)
    print(files:same_contents("sample", "missing"))
    print(descriptor_count() == before)
"#;
    let expected = "true\nOk(true)\ntrue\nOk(false)\ntrue\nErr(NotFound)\ntrue\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("file-handle-compare-drop");
        project.write("sample", "fixture");
        project.write("other", "different");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}
