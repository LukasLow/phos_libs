use super::cli_project::Project;

#[test]
fn buffered_reader_logical_cursor_and_eof() {
    let source = r#"import "io_file_stream" as stream
from "io_file_stream" import StreamErr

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
    let source = r#"import "io_file_stream" as stream
from "io_file_stream" import StreamErr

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
    target List[U8] := [99, 99]
    print(stream:peek(port!mut, target!mut))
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
        "Err(LineErr(InvalidLimit))\n0\nErr(LineErr(LineTooLong))\nErr(LineErr(Stopped))\nErr(InvalidInput)\n",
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
    let source = r#"import "io_file_stream" as stream
from "io_file_stream" import StreamErr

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
        r#"import "io_file_stream" as stream
from "io_file_stream" import FileStream

def reject_copy(port FileStream!take):
    other := port!copy
    print(stream:close_file(other!take))

from "fs_handle" import FileErr

def exercise() -> Result[None, FileErr]:
    port := stream:open_file("sample", 1)?
    reject_copy(port!take)
    return None

def main():
    print(exercise())
"#,
        r#"import "io_file_stream" as stream
from "io_file_stream" import FileStream

def reject_reuse(port FileStream!take):
    print(stream:close_file(port!take))
    print(stream:close_file(port!take))

from "fs_handle" import FileErr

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
    let source = r#"import "io_file_stream" as stream
from "io_file_stream" import StreamErr
from "fs_handle" import File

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
