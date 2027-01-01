use super::cli_project::Project;

#[test]
fn duplex_preserves_logical_cursor_and_drains_before_reading() {
    let source = r#"import "phos_libs":io_file_stream as stream
import "phos_libs":fs_handle as files
from "phos_libs":io_file_stream import StreamErr

def exercise() -> Result[None, StreamErr]:
    port := stream:open_duplex("sample", 3)?
    print(stream:duplex_position(port)?)
    print(stream:read_duplex_line(port!mut, 2)?)
    print(stream:duplex_position(port)?)
    target List[U8] := [99, 99]
    small List[U8] := [99]
    empty List[U8] := []
    print(stream:peek_duplex(port!mut, target!mut)?)
    print(target)
    print(stream:duplex_position(port)?, files:position(port.stream.source.handle)?)
    print(stream:write_duplex(port!mut, empty)?)
    print(stream:read_duplex_into(port!mut, small!mut)?)
    print(small)
    print(stream:duplex_position(port)?, files:position(port.stream.source.handle)?)
    print(stream:write_duplex(port!mut, [88, 89])?)
    print(stream:duplex_position(port)?, files:position(port.stream.source.handle)?)
    print(stream:peek_duplex(port!mut, empty!mut)?)
    print(stream:read_duplex_into(port!mut, empty!mut)?)
    print(stream:read_duplex_line(port!mut, -1))
    print(stream:seek_duplex(port!mut, -1))
    print(stream:duplex_position(port)?, files:position(port.stream.source.handle)?)
    print(stream:read_duplex_into(port!mut, target!mut)?)
    print(target)
    print(stream:duplex_position(port)?)
    print(stream:read_duplex_into(port!mut, target!mut)?)
    print(stream:write_duplex(port!mut, [33])?)
    print(stream:duplex_position(port)?)
    print(stream:read_duplex_into(port!mut, target!mut)?)
    print(stream:seek_duplex(port!mut, 0)?)
    print(stream:read_duplex_line(port!mut, 2)?)
    print(stream:read_duplex_line(port!mut, 6)?)
    stream:sync_duplex(port!mut)?
    stream:close_duplex(port!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "0\nSome([97, 98])\n4\n2\n[99, 100]\n4 6\n0\n1\n[99]\n5 6\n",
        "2\n7 5\n0\n0\nErr(LineErr(InvalidLimit))\nErr(InvalidOffset)\n7 5\n",
        "2\n[102, 103]\n9\n0\n1\n10\n0\n0\nSome([97, 98])\nSome([99, 88, 89, 102, 103, 33])\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("duplex-direction");
        project.write("sample", "ab\r\ncdefg");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
        assert_eq!(
            std::fs::read(project.0.join("sample")).unwrap(),
            b"ab\r\ncXYfg!"
        );
    }
}

#[test]
fn duplex_rejects_bad_capacity_and_recovers_stopped_reader() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_file_stream import StreamErr
from "phos_libs":fs_handle import FileErr

def exercise() -> Result[None, StreamErr]:
    print(stream:open_duplex("missing", 0))
    print(stream:open_duplex("sample", 1048577))
    print(stream:open_duplex("missing", 1))
    print(stream:open_duplex("folder", 3))
    port := stream:open_duplex("sample", 2)?
    print(stream:read_duplex_line(port!mut, 1))
    print(stream:read_duplex_line(port!mut, 5))
    print(stream:seek_duplex(port!mut, 0)?)
    print(stream:read_duplex_line(port!mut, 3)?)
    stream:close_duplex(port!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "Err(InvalidInput)\nErr(InvalidInput)\nErr(NotFound)\nErr(NotRegular)\n",
        "Err(LineErr(LineTooLong))\nErr(LineErr(Stopped))\n0\nSome([97, 98, 99])\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("duplex-stopped");
        project.write("sample", "abc\n");
        std::fs::create_dir(project.0.join("folder")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"abc\n");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn duplex_failed_read_transition_retains_exact_unwritten_suffix() {
    use std::{
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":fs_handle import FileErr

def!rs descriptor_count() -> Int:
    return rs() -> Int { std::fs::read_dir("/proc/self/fd").map(|items| items.count() as i64).unwrap_or(-1) }

def!rs data_bytes() -> List[U8]:
    return rs() -> List[U8] { vec![42; 8192] }

def exercise() -> Result[None, FileErr]:
    before := descriptor_count()
    port := stream:open_duplex("limited", 8192)?
    data := data_bytes()
    target List[U8] := [99, 99]
    print(stream:write_duplex(port!mut, data)?)
    print(stream:duplex_position(port)?)
    print(stream:peek_duplex(port!mut, target!mut))
    print(port.writing and port.stream.buffer.offset > 0 and port.stream.buffer.offset < port.stream.buffer.end)
    remaining := port.stream.buffer.end - port.stream.buffer.offset
    print(target)
    print(stream:duplex_position(port)?)
    print(stream:read_duplex_into(port!mut, target!mut))
    print(port.writing and port.stream.buffer.end - port.stream.buffer.offset == remaining)
    print(stream:write_duplex(port!mut, [99]))
    print(port.stream.buffer.end - port.stream.buffer.offset == remaining)
    print(stream:close_duplex(port!take))
    print(descriptor_count() == before)
    return None

def main():
    print(exercise())
"#;
    for profile in ["dev", "prod"] {
        for (mode, existing) in [
            ("Update", Some("")),
            ("CreateNew", None),
            ("Truncate", Some("previous")),
        ] {
            let project = Project::new("duplex-partial");
            if let Some(content) = existing {
                project.write("limited", content);
            }
            let source = if mode == "Update" {
                source.to_owned()
            } else {
                source
                    .replace(
                        "stream:open_duplex(\"limited\", 8192)",
                        &format!("stream:open_duplex_mode(\"limited\", Mode.{mode}, 8192)"),
                    )
                    .replace("import FileErr\n", "import FileErr, Mode\n")
            };
            project.write("main.phos", &source);
            let built = project.invoke(
                "build",
                &["main.phos", "-p", profile, "-o", "limited-duplex"],
            );
            assert!(built.status.success(), "{profile}: {built:?}");
            let mut child = Command::new("sh")
                .current_dir(&project.0)
                .args(["-c", "trap '' XFSZ; ulimit -f 1 && exec ./limited-duplex"])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let start = Instant::now();
            loop {
                if child.try_wait().unwrap().is_some() {
                    break;
                }
                if start.elapsed() >= Duration::from_secs(5) {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("bounded duplex child timed out: {profile}");
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let result = child.wait_with_output().unwrap();
            assert!(result.status.success(), "{profile}: {result:?}");
            let bytes = std::fs::read(project.0.join("limited")).unwrap();
            assert!(
                (1..8192).contains(&bytes.len()),
                "{profile}: {}",
                bytes.len()
            );
            assert!(bytes.iter().all(|&b| b == 42));
            let stdout = String::from_utf8(result.stdout).unwrap();
            let lines: Vec<_> = stdout.lines().collect();
            assert_eq!(lines.len(), 13, "{profile}: {stdout}");
            assert_eq!(lines[0], "8192");
            assert_eq!(lines[1], "8192");
            for index in [2, 6, 8, 10] {
                assert!(lines[index].starts_with("Err(Io("), "{profile}: {stdout}");
            }
            assert_eq!(lines[4], "[99, 99]");
            assert_eq!(lines[5], "8192");
            for index in [3, 7, 9, 11] {
                assert_eq!(lines[index], "true", "{profile}: {stdout}");
            }
            assert_eq!(lines[12], "Ok(())");
        }
    }
}

#[test]
fn duplex_owner_is_not_copyable_and_drop_discards_unflushed_bytes() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":fs_handle import FileErr

def exercise() -> Result[None, FileErr]:
    port := stream:open_duplex("sample", 2)?
    print(stream:write_duplex(port!mut, [88, 89])?)
    return None

def main():
    print(exercise())
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("duplex-drop");
        project.write("sample", "abc");
        project.write("main.phos", source);
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "2\nOk(())\n");
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"abc");
        for body in [
            "    copy_port := port!copy\n    print(stream:close_duplex(copy_port!take))",
            "    print(stream:close_duplex(port!take))\n    print(stream:close_duplex(port!take))",
        ] {
            let code = format!(
                "import \"phos_libs\":io_file_stream as stream\nfrom \"phos_libs\":io_file_stream import FileDuplex\n\ndef reject(port FileDuplex!take):\n{body}\n\ndef main():\n    print(0)\n"
            );
            project.write("main.phos", &code);
            let rejected = project.invoke("check", &["main.phos", "-p", profile]);
            assert!(!rejected.status.success(), "{profile}: {rejected:?}");
            let diagnostic = String::from_utf8_lossy(&rejected.stderr);
            assert!(
                diagnostic.contains("!copy")
                    || diagnostic.contains("!take")
                    || diagnostic.contains("__before_free__")
                    || diagnostic.contains("verbraucht")
                    || diagnostic.contains("verschoben"),
                "{profile}: {rejected:?}"
            );
        }
    }
}

#[test]
fn duplex_create_new_and_truncate_are_explicit_and_keep_logical_cursor() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":fs_handle import Mode
from "phos_libs":io_file_stream import StreamErr

def exercise() -> Result[None, StreamErr]:
    print(stream:open_duplex_mode("uncreated", Mode.CreateNew, 0))
    print(stream:open_duplex_mode("existing", Mode.Truncate, 1048577))
    print(stream:open_duplex_mode("missing", Mode.Truncate, 2))
    print(stream:open_duplex_mode("existing", Mode.CreateNew, 2))
    print(stream:open_duplex_mode("existing", Mode.Read, 2))
    print(stream:open_duplex_mode("existing", Mode.Append, 2))
    print(stream:open_duplex_mode("directory", Mode.Truncate, 2))
    new_file := stream:open_duplex_mode("new", Mode.CreateNew, 2)?
    target List[U8] := [99, 99]
    print(stream:duplex_position(new_file)?)
    print(stream:read_duplex_into(new_file!mut, target!mut)?)
    print(stream:write_duplex(new_file!mut, [65, 66])?)
    print(stream:duplex_position(new_file)?)
    print(stream:seek_duplex(new_file!mut, 0)?)
    print(stream:peek_duplex(new_file!mut, target!mut)?)
    print(target)
    print(stream:duplex_position(new_file)?)
    print(stream:read_duplex_into(new_file!mut, target[0..1]!mut)?)
    print(stream:write_duplex(new_file!mut, [67])?)
    print(stream:read_duplex_into(new_file!mut, target!mut)?)
    stream:close_duplex(new_file!take)?
    truncated := stream:open_duplex_mode("truncate", Mode.Truncate, 2)?
    print(stream:duplex_position(truncated)?)
    print(stream:read_duplex_into(truncated!mut, target!mut)?)
    print(stream:write_duplex(truncated!mut, [88, 89])?)
    print(stream:seek_duplex(truncated!mut, 0)?)
    print(stream:read_duplex_into(truncated!mut, target!mut)?)
    print(target)
    stream:close_duplex(truncated!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "Err(InvalidInput)\nErr(InvalidInput)\nErr(NotFound)\nErr(AlreadyExists)\n",
        "Err(WrongMode)\nErr(WrongMode)\nErr(NotRegular)\n0\n0\n2\n2\n0\n",
        "2\n[65, 66]\n0\n1\n1\n0\n0\n0\n2\n0\n2\n[88, 89]\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("duplex-explicit-modes");
        project.write("existing", "untouched");
        project.write("truncate", "previous");
        std::fs::create_dir(project.0.join("directory")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
        assert!(!project.0.join("uncreated").exists());
        assert!(!project.0.join("missing").exists());
        assert_eq!(
            std::fs::read(project.0.join("existing")).unwrap(),
            b"untouched"
        );
        assert_eq!(std::fs::read(project.0.join("new")).unwrap(), b"AC");
        assert_eq!(std::fs::read(project.0.join("truncate")).unwrap(), b"XY");
    }
}

#[test]
fn duplex_explicit_modes_drop_discards_pending_output_without_deleting_or_restoring() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":fs_handle import FileErr, Mode

def exercise() -> Result[None, FileErr]:
    created := stream:open_duplex_mode("new", Mode.CreateNew, 2)?
    print(stream:write_duplex(created!mut, [65, 66])?)
    truncated := stream:open_duplex_mode("truncate", Mode.Truncate, 2)?
    print(stream:write_duplex(truncated!mut, [88, 89])?)
    return None

def main():
    print(exercise())
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("duplex-explicit-drop");
        project.write("truncate", "previous");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), "2\n2\nOk(())\n");
        assert_eq!(std::fs::read(project.0.join("new")).unwrap(), b"");
        assert_eq!(std::fs::read(project.0.join("truncate")).unwrap(), b"");
    }
}

#[cfg(unix)]
#[test]
fn duplex_explicit_modes_reject_final_symlink_and_exclusive_existing_entries() {
    use std::os::unix::fs::symlink;
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":fs_handle import Mode

def main():
    print(stream:open_duplex_mode("link", Mode.Truncate, 2))
    print(stream:open_duplex_mode("dangling", Mode.Truncate, 2))
    print(stream:open_duplex_mode("link", Mode.CreateNew, 2))
    print(stream:open_duplex_mode("dangling", Mode.CreateNew, 2))
    print(stream:open_duplex_mode("hardlink", Mode.CreateNew, 2))
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("duplex-explicit-links");
        project.write("sample", "keep");
        symlink("sample", project.0.join("link")).unwrap();
        symlink("missing", project.0.join("dangling")).unwrap();
        std::fs::hard_link(project.0.join("sample"), project.0.join("hardlink")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            "Err(Symlink)\nErr(Symlink)\nErr(AlreadyExists)\nErr(AlreadyExists)\nErr(AlreadyExists)\n"
        );
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"keep");
        assert_eq!(std::fs::read(project.0.join("hardlink")).unwrap(), b"keep");
        assert_eq!(
            std::fs::read_link(project.0.join("link")).unwrap(),
            std::path::Path::new("sample")
        );
        assert_eq!(
            std::fs::read_link(project.0.join("dangling")).unwrap(),
            std::path::Path::new("missing")
        );
        assert!(!project.0.join("missing").exists());
    }
}
