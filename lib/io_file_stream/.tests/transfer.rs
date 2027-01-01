use super::cli_project::Project;

#[test]
fn bounded_transfer_backpressure_errors_and_successful_retry() {
    let source = r#"import "phos_libs":io_file_stream as stream
from "phos_libs":io_stream import IoErr, ReadOutcome
from "phos_libs":fs_handle import FileErr

type Source all:
    data List[U8]
    offset Int
    chunk Int
    calls Int

def Source.read(self!mut, buf Slice[U8]!mut) -> Result[ReadOutcome, IoErr]:
    self.calls += 1
    if self.chunk == -2:
        return ReadOutcome.Data(-1)
    if self.chunk < 0:
        return Err(IoErr.PermissionDenied)
    if self.chunk == 99:
        return ReadOutcome.Data(len(buf) + 1)
    if self.offset == len(self.data):
        return ReadOutcome.Eof
    count := 0
    data Slice[U8] := self.data[0..len(self.data)]
    while count < self.chunk and count < len(buf) and self.offset < len(self.data):
        pos := self.offset
        if pos in 0..len(data):
            item := data[pos]
            if count in 0..len(buf):
                buf[count] = item
        self.offset += 1
        count += 1
    return ReadOutcome.Data(count)

type Sink all:
    data List[U8]
    chunk Int
    calls Int

def Sink.write(self!mut, buf Slice[U8]) -> Result[Int, IoErr]:
    self.calls += 1
    if self.chunk == -2:
        return -1
    if self.chunk < 0:
        return Err(IoErr.PermissionDenied)
    if self.chunk == 99:
        return len(buf) + 1
    count := 0
    while count < self.chunk and count < len(buf):
        if count in 0..len(buf):
            self.data.append(buf[count])
        count += 1
    return count

def exercise() -> Result[None, FileErr]:
    src := Source([0, 255, 7, 9, 10, 11], 0, 3, 0)
    dst := Sink([], 1, 0)
    state := stream:transfer_limit(5, 4)?
    print(stream:transfer_step(src!mut, dst!mut, state!mut))
    print(stream:transfer_step(src!mut, dst!mut, state!mut))
    for chunk in [0, -1, -2, 99]:
        dst.chunk = chunk
        print(stream:transfer_step(src!mut, dst!mut, state!mut))
    print(src.calls)
    print(dst.calls)
    print(state.written)
    print(state.offset)
    print(state.end)
    dst.chunk = 1
    for _step in 0..5:
        print(stream:transfer_step(src!mut, dst!mut, state!mut))
    print(dst.data)
    print(src.offset)
    print(state.eof)
    print(stream:transfer_step(src!mut, dst!mut, state!mut))
    print(src.calls)
    tail := stream:transfer_limit(99, 2)?
    for _step in 0..4:
        print(stream:transfer_step(src!mut, dst!mut, tail!mut))
    print(tail.eof)
    print(src.calls)
    print(dst.data)
    empty := stream:transfer_limit(0, 1)?
    print(stream:transfer_step(src!mut, dst!mut, empty!mut))
    print(src.calls)
    bad := Source([8], 0, 0, 0)
    other := stream:transfer_limit(8, 1)?
    for chunk in [0, -1, -2, 99]:
        bad.chunk = chunk
        print(stream:transfer_step(bad!mut, dst!mut, other!mut))
    print(other.written)
    print(other.offset)
    print(other.end)
    other.offset = -1
    print(stream:transfer_step(bad!mut, dst!mut, other!mut))
    print(bad.calls)
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "Ok(false)\nOk(false)\nErr(NoProgress)\nErr(IoErr(PermissionDenied))\nErr(InvalidCount)\nErr(InvalidCount)\n",
        "1\n5\n1\n1\n3\nOk(false)\nOk(false)\nOk(false)\nOk(false)\nOk(true)\n",
        "[0, 255, 7, 9, 10]\n5\nfalse\nOk(true)\n2\n",
        "Ok(false)\nOk(false)\nOk(true)\nOk(true)\ntrue\n4\n[0, 255, 7, 9, 10, 11]\n",
        "Ok(true)\n4\nErr(NoProgress)\nErr(IoErr(PermissionDenied))\nErr(InvalidCount)\nErr(InvalidCount)\n",
        "0\n0\n0\nErr(InvalidCount)\n4\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("bounded-transfer-retry");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn bounded_file_transfer_preserves_suffix_budget_and_cancellation() {
    let source = r#"import "phos_libs":io_file_stream as stream
import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import Mode, FileErr

def exercise() -> Result[None, FileErr]:
    print(stream:transfer_limit(-1, 3))
    print(stream:transfer_limit(1, 0))
    print(stream:transfer_limit(1, 1048577))
    reader := files:open("data", Mode.Read)?
    wrong := files:open("data", Mode.Read)?
    writer := files:open("copy", Mode.CreateNew)?
    state := stream:transfer_limit(5, 3)?
    print(stream:transfer_files(reader!mut, wrong!mut, state!mut))
    print(stream:transfer_files(reader!mut, wrong!mut, state!mut))
    print(state.written)
    print(state.offset)
    print(state.end)
    print(files:position(reader)?)
    print(files:position(wrong)?)
    print(stream:transfer_files(reader!mut, writer!mut, state!mut))
    print(stream:transfer_files(reader!mut, writer!mut, state!mut))
    print(stream:transfer_files(reader!mut, writer!mut, state!mut))
    print(state.written)
    print(state.eof)
    print(files:position(reader)?)
    print(files:position(writer)?)
    tail := stream:transfer_limit(10, 2)?
    print(stream:transfer_files(reader!mut, writer!mut, tail!mut))
    print(stream:cancel_transfer(tail!mut))
    print(stream:transfer_files(reader!mut, writer!mut, tail!mut))
    print(tail.end - tail.offset)
    print(files:position(reader)?)
    print(files:position(writer)?)
    files:close(reader!take)?
    files:close(wrong!take)?
    files:close(writer!take)?
    return None

def main():
    print(exercise())
"#;
    let expected = concat!(
        "Err(InvalidInput)\nErr(InvalidInput)\nErr(InvalidInput)\n",
        "Ok(false)\nErr(FileErr(WrongMode))\n0\n0\n3\n3\n0\n",
        "Ok(false)\nOk(false)\nOk(true)\n5\nfalse\n5\n5\n",
        "Ok(false)\n0\nErr(Cancelled)\n1\n6\n5\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("bounded-file-transfer");
        project.write("data", "abcdef");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
        assert_eq!(std::fs::read(project.0.join("copy")).unwrap(), b"abcde");
        assert_eq!(std::fs::read(project.0.join("data")).unwrap(), b"abcdef");
    }
}

#[test]
fn redirected_child_output_survives_file_writer_failure_and_retry() {
    use std::{
        fs,
        process::{Command, Stdio},
        thread,
        time::{Duration, Instant},
    };
    let source = r#"import "phos_libs":io_file_stream as stream
import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import Mode
from "phos_libs":io_file_stream import TransferErr

def exercise() -> Result[None, TransferErr]:
    reader := files:open("stdout", Mode.Read)?
    blocked := files:open("stdout", Mode.Read)?
    writer := files:open("copy", Mode.CreateNew)?
    state := stream:transfer_limit(9223372036854775807, 37)?
    print(stream:transfer_files(reader!mut, blocked!mut, state!mut))
    print(stream:transfer_files(reader!mut, blocked!mut, state!mut))
    print(state.written)
    print(state.offset)
    print(state.end)
    print(files:position(reader)?)
    print(files:position(blocked)?)
    done := false
    for _step in 0..4096:
        if done:
            break
        done = stream:transfer_files(reader!mut, writer!mut, state!mut)?
    if not done:
        return Err(TransferErr.NoProgress)
    print(state.eof)
    print(state.written)
    print(files:position(reader)?)
    print(files:position(writer)?)
    files:close(reader!take)?
    files:close(blocked!take)?
    files:close(writer!take)?
    return None

def main():
    print(exercise())
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("redirected-transfer-retry");
        let captured = project.0.join("stdout");
        // A trusted local compiler CLI produces ordinary process stdout,
        // redirected to a test-owned regular file. No process API is added.
        let mut child = Command::new(std::env::var_os("PHOS").unwrap())
            .current_dir(&project.0)
            .arg("--help")
            .stdin(Stdio::null())
            .stdout(fs::File::create_new(&captured).unwrap())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        let status = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                panic!("redirected compiler help did not exit");
            }
            thread::sleep(Duration::from_millis(10));
        };
        assert!(status.success(), "{profile}: {status:?}");
        let bytes = fs::read(&captured).unwrap();
        let size = bytes.len();
        // 64 KiB / 37, twice per chunk plus EOF, fits 4096 transfer steps.
        assert!((38..=65536).contains(&size), "{size}");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert!(result.stderr.is_empty(), "{profile}: {result:?}");
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            format!(
                "Ok(false)\nErr(FileErr(WrongMode))\n0\n0\n37\n37\n0\ntrue\n{size}\n{size}\n{size}\nOk(())\n"
            ),
            "{profile}"
        );
        assert_eq!(fs::read(&captured).unwrap(), bytes);
        assert_eq!(fs::read(project.0.join("copy")).unwrap(), bytes);
    }
}
