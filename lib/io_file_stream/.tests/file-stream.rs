use super::cli_project::Project;

#[test]
fn buffered_reader_logical_cursor_and_eof() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_file_stream import StreamErr

def exercise() -> Result[None, StreamErr]:
    port := stream:open_file("sample", 3)?
    print(stream:file_position(port)?)
    target List[U8] := [99, 99]
    empty List[U8] := []
    print(stream:read_into(port!mut, empty!mut)?)
    print(stream:file_position(port)?)
    print(stream:peek(port!mut, target!mut)?)
    print(target)
    print(stream:file_position(port)?)
    print(stream:read_into(port!mut, target!mut)?)
    print(stream:file_position(port)?)
    print(stream:seek_file(port!mut, -1))
    print(stream:file_position(port)?)
    print(stream:read_line(port!mut, 0)?)
    print(stream:file_position(port)?)
    print(stream:read_line(port!mut, 3)?)
    print(stream:file_position(port)?)
    print(stream:read_line(port!mut, 3)?)
    print(stream:file_position(port)?)
    print(stream:read_line(port!mut, 3)?)
    print(stream:read_into(port!mut, target!mut)?)
    print(stream:seek_file(port!mut, 0)?)
    print(stream:read_line(port!mut, 2)?)
    print(stream:file_position(port)?)
    stream:close_file(port!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "0\n0\n0\n2\n[97, 98]\n0\n2\n2\nErr(InvalidOffset)\n2\nSome([])\n4\n",
        "Some([120, 121, 122])\n8\nSome([113])\n9\nNone\n0\n0\nSome([97, 98])\n4\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("buffered-reader-position");
        project.write("sample", "ab\r\nxyz\nq");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"ab\r\nxyz\nq");
    }
}

#[test]
fn buffered_reader_limits_errors_and_reset() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_file_stream import StreamErr

def exercise() -> Result[None, StreamErr]:
    print(stream:open_file("missing", 0))
    print(stream:open_file("sample", 1048577))
    print(stream:open_file("missing", 1))
    print(stream:open_file("folder", 3))
    port := stream:open_file("sample", 2)?
    print(stream:read_line(port!mut, -1))
    print(stream:file_position(port)?)
    print(stream:read_line(port!mut, 1))
    print(stream:read_line(port!mut, 5))
    before := stream:file_position(port)?
    empty List[U8] := []
    print(stream:peek(port!mut, empty!mut))
    print(stream:read_into(port!mut, empty!mut))
    print(stream:file_position(port)? == before)
    target List[U8] := [99, 99]
    print(stream:peek(port!mut, target!mut))
    print(stream:read_into(port!mut, target!mut))
    print(stream:seek_file(port!mut, 0)?)
    print(stream:read_line(port!mut, 3)?)
    port.buffer.offset = -1
    print(stream:peek(port!mut, target!mut))
    print(stream:read_line(port!mut, 3))
    stream:close_file(port!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "Err(InvalidInput)\nErr(InvalidInput)\nErr(NotFound)\nErr(NotRegular)\n",
        "Err(LineErr(InvalidLimit))\n0\nErr(LineErr(LineTooLong))\nErr(LineErr(Stopped))\nOk(0)\nOk(0)\ntrue\nErr(InvalidInput)\nErr(InvalidInput)\n",
        "0\nSome([97, 98, 99])\nErr(InvalidInput)\nErr(FileErr(InvalidInput))\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("buffered-reader-limits");
        project.write("sample", "abc\n");
        std::fs::create_dir(project.0.join("folder")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn buffered_reader_releases_owner_on_close_and_scope_exit() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_file_stream import StreamErr

def!rs descriptor_count() -> Int:
    return rs() -> Int { std::fs::read_dir("/proc/self/fd").map(|items| items.count() as i64).unwrap_or(-1) }

def implicit_close() -> Result[None, StreamErr]:
    port := stream:open_file("sample", 2)?
    _line := stream:read_line(port!mut, 5)?
    return None

def error_close() -> Result[None, StreamErr]:
    port := stream:open_file("sample", 2)?
    _line := stream:read_line(port!mut, 0)?
    return None

def exercise() -> Result[None, StreamErr]:
    before := descriptor_count()
    print(before > 0)
    port := stream:open_file("sample", 3)?
    print(descriptor_count() == before + 1)
    stream:close_file(port!take)?
    print(descriptor_count() == before)
    implicit_close()?
    print(descriptor_count() == before)
    print(error_close())
    print(descriptor_count() == before)
    return None

def main():
    print(exercise())
"#;
    let expected = "true\ntrue\ntrue\ntrue\nErr(LineErr(LineTooLong))\ntrue\nOk(())\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("buffered-reader-drop");
        project.write("sample", "abc\n");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[test]
fn buffered_reader_cannot_be_copied_or_closed_twice() {
    let cases = [
        r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_file_stream import FileStream

def reject_copy(port FileStream!take):
    other := port!copy
    print(stream:close_file(other!take))

from "phos_libs":fs_handle import FileErr

def exercise() -> Result[None, FileErr]:
    port := stream:open_file("sample", 1)?
    reject_copy(port!take)
    return None

def main():
    print(exercise())
"#,
        r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_file_stream import FileStream

def reject_reuse(port FileStream!take):
    print(stream:close_file(port!take))
    print(stream:close_file(port!take))

from "phos_libs":fs_handle import FileErr

def exercise() -> Result[None, FileErr]:
    port := stream:open_file("sample", 1)?
    reject_reuse(port!take)
    return None

def main():
    print(exercise())
"#,
    ];
    for (index, source) in cases.into_iter().enumerate() {
        let project = Project::new("buffered-reader-ownership");
        project.write("sample", "fixture");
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
fn buffered_reader_retains_native_error_through_line_protocol() {
    // Replace the internal owner with a safely forged label in a synthetic
    // invalid state. The file layer rejects it without an OS file access.
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_file_stream import StreamErr
from "phos_libs":fs_handle import File

def exercise() -> Result[None, StreamErr]:
    port := stream:open_file("sample", 2)?
    port.source.handle = File("fake")
    print(stream:read_line(port!mut, 5))
    print(stream:read_line(port!mut, 5))
    print(stream:close_file(port!take))
    return None

def main():
    print(exercise())
"#;
    let expected = "Err(FileErr(Closed))\nErr(LineErr(Stopped))\nErr(Closed)\nOk(())\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("buffered-reader-native-error");
        project.write("sample", "fixture");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
    }
}

#[test]
fn buffered_writer_accepts_bounded_bytes_and_flushes_at_logical_cursor() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":fs_handle import FileErr, Mode

def exercise() -> Result[None, FileErr]:
    print(stream:open_writer("sample", Mode.Read, 1))
    print(stream:open_writer("sample", Mode.Update, 0))
    writer := stream:open_writer("sample", Mode.Update, 3)?
    print(stream:writer_position(writer)?)
    print(stream:write(writer!mut, [88, 89, 90, 91])?)
    print(stream:writer_position(writer)?)
    empty List[U8] := []
    print(stream:write(writer!mut, empty)?)
    print(stream:writer_position(writer)?)
    print(stream:write(writer!mut, [81])?)
    print(stream:writer_position(writer)?)
    stream:flush(writer!mut)?
    print(stream:writer_position(writer)?)
    print(stream:seek_writer(writer!mut, -1))
    print(stream:seek_writer(writer!mut, 1)?)
    print(stream:write(writer!mut, [42])?)
    stream:sync_writer(writer!mut)?
    print(stream:writer_position(writer)?)
    stream:close_writer(writer!take)?
    tail := stream:open_writer("sample", Mode.Append, 2)?
    print(stream:writer_position(tail))
    print(stream:seek_writer(tail!mut, 0))
    print(stream:write(tail!mut, [33])?)
    stream:close_writer(tail!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "Err(WrongMode)\nErr(InvalidInput)\n0\n3\n3\n0\n3\n1\n4\n4\n",
        "Err(InvalidOffset)\n1\n1\n2\nErr(WrongMode)\nErr(WrongMode)\n1\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("buffered-writer-position");
        project.write("sample", "abcdef");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"X*ZQef!");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn buffered_writer_drop_does_not_flush_and_releases_owner() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":fs_handle import FileErr, Mode

def!rs descriptor_count() -> Int:
    return rs() -> Int { std::fs::read_dir("/proc/self/fd").map(|items| items.count() as i64).unwrap_or(-1) }

def implicit_drop() -> Result[None, FileErr]:
    writer := stream:open_writer("sample", Mode.Update, 3)?
    _count := stream:write(writer!mut, [99])?
    return None

def error_drop() -> Result[None, FileErr]:
    writer := stream:open_writer("sample", Mode.Update, 3)?
    _count := stream:write(writer!mut, [100])?
    _bad := stream:seek_writer(writer!mut, -1)?
    return None

def exercise() -> Result[None, FileErr]:
    before := descriptor_count()
    print(before > 0)
    implicit_drop()?
    print(descriptor_count() == before)
    print(error_drop())
    print(descriptor_count() == before)
    writer := stream:open_writer("sample", Mode.Update, 3)?
    print(descriptor_count() == before + 1)
    _count := stream:write(writer!mut, [65])?
    stream:close_writer(writer!take)?
    print(descriptor_count() == before)
    return None

def main():
    print(exercise())
"#;
    let expected = "true\ntrue\nErr(InvalidOffset)\ntrue\ntrue\ntrue\nOk(())\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("buffered-writer-drop");
        project.write("sample", "fixture");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"Aixture");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn buffered_writer_retains_partial_os_write_suffix() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":fs_handle import FileErr, Mode

def!rs descriptor_count() -> Int:
    return rs() -> Int { std::fs::read_dir("/proc/self/fd").map(|items| items.count() as i64).unwrap_or(-1) }

def!rs data_bytes() -> List[U8]:
    return rs() -> List[U8] { vec![42; 8192] }

def exercise() -> Result[None, FileErr]:
    before := descriptor_count()
    writer := stream:open_writer("limited", Mode.CreateNew, 8192)?
    data := data_bytes()
    print(stream:write(writer!mut, data)?)
    print(stream:writer_position(writer)?)
    print(stream:flush(writer!mut))
    print(writer.buffer.offset > 0 and writer.buffer.offset < writer.buffer.end)
    remaining := writer.buffer.end - writer.buffer.offset
    print(stream:writer_position(writer)?)
    print(stream:flush(writer!mut))
    print(writer.buffer.end - writer.buffer.offset == remaining)
    print(stream:write(writer!mut, [99]))
    print(writer.buffer.end - writer.buffer.offset == remaining)
    print(stream:close_writer(writer!take))
    print(descriptor_count() == before)
    return None

def main():
    print(exercise())
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("buffered-writer-partial");
        project.write("main.phos", source);
        let built = project.invoke("build", &["main.phos", "-p", profile, "-o", "limited-writer"]);
        assert!(built.status.success(), "{profile}: {built:?}");
        let result = std::process::Command::new("sh")
            .current_dir(&project.0)
            .args(["-c", "trap '' XFSZ; ulimit -f 1 && exec ./limited-writer"])
            .output()
            .unwrap();
        assert!(result.status.success(), "{profile}: {result:?}");
        let bytes = std::fs::read(project.0.join("limited")).unwrap();
        assert!((1..8192).contains(&bytes.len()), "{profile}: {}", bytes.len());
        assert!(bytes.iter().all(|&b| b == 42));
        let stdout = String::from_utf8(result.stdout).unwrap();
        let lines: Vec<_> = stdout.lines().collect();
        assert_eq!(lines.len(), 12, "{profile}: {stdout}");
        assert_eq!(lines[0], "8192");
        assert_eq!(lines[1], "8192");
        for index in [2, 5, 7, 9] {
            assert!(lines[index].starts_with("Err(Io("), "{profile}: {stdout}");
        }
        assert_eq!(lines[4], "8192");
        for index in [3, 6, 8, 10] {
            assert_eq!(lines[index], "true", "{profile}: {stdout}");
        }
        assert_eq!(lines[11], "Ok(())", "{profile}: {stdout}");
    }
}

#[test]
fn buffered_writer_cannot_be_copied_or_closed_twice() {
    let cases = [
        r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_file_stream import FileWriter
from "phos_libs":fs_handle import FileErr, Mode

def reject_copy(writer FileWriter!take):
    other := writer!copy
    print(stream:close_writer(other!take))

def exercise() -> Result[None, FileErr]:
    writer := stream:open_writer("sample", Mode.Update, 1)?
    reject_copy(writer!take)
    return None

def main():
    print(exercise())
"#,
        r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_file_stream import FileWriter
from "phos_libs":fs_handle import FileErr, Mode

def reject_reuse(writer FileWriter!take):
    print(stream:close_writer(writer!take))
    print(stream:close_writer(writer!take))

def exercise() -> Result[None, FileErr]:
    writer := stream:open_writer("sample", Mode.Update, 1)?
    reject_reuse(writer!take)
    return None

def main():
    print(exercise())
"#,
    ];
    for (index, source) in cases.into_iter().enumerate() {
        let project = Project::new("buffered-writer-ownership");
        project.write("sample", "fixture");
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
