use super::cli_project::Project;

#[cfg(target_os = "linux")]
use std::io::Read;
#[cfg(target_os = "linux")]
use std::process::{Child, Command, Stdio};
#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

// The watchdog kills/reaps the isolated program even when assertions fail.
#[cfg(target_os = "linux")]
struct Waiter(Child);

#[cfg(target_os = "linux")]
impl Drop for Waiter {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[cfg(target_os = "linux")]
#[test]
fn wait_lock_explicit_modes_and_owned_state() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import File, FileErr, Mode

def exercise() -> Result[None, FileErr]:
    owner := files:open("sample", Mode.Update)?
    files:lock(owner!mut, false, true)?
    print(files:lock(owner!mut, true, true))
    files:unlock(owner!mut)?
    files:lock(owner!mut, true, true)?
    print(files:try_lock(owner!mut, false))
    files:unlock(owner!mut)?
    files:lock(owner!mut, true, false)?
    files:close(owner!take)?
    fake := File("fake")
    print(files:lock(fake!mut, true, true))
    return None

def main():
    print(exercise())
"#;
    let expected = "Err(Busy)\nErr(Busy)\nErr(Closed)\nOk(())\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("wait-lock-modes");
        project.write("sample", "fixture");
        project.write("main.phos", source);
        let built = project.invoke("build", &["main.phos", "-p", profile, "-o", "waiter"]);
        assert!(built.status.success(), "{profile}: {built:?}");
        let mut child = Waiter(Command::new(project.0.join("waiter"))
            .current_dir(&project.0).stdout(Stdio::piped()).spawn().unwrap());
        let deadline = Instant::now() + Duration::from_secs(5);
        let status = loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                break status;
            }
            assert!(Instant::now() < deadline, "{profile}: explicit lock fixture timed out");
            std::thread::sleep(Duration::from_millis(5));
        };
        let mut stdout = String::new();
        child.0.stdout.take().unwrap().read_to_string(&mut stdout).unwrap();
        assert!(status.success(), "{profile}: {status}, {stdout}");
        assert_eq!(stdout, expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"fixture");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn wait_lock_child_unblocks_only_after_release() {
    let source = r#"import "phos_libs":fs_handle as files
from "phos_libs":fs_handle import FileErr, Mode

def!rs exclusive_mode() -> Bool:
    return rs() -> Bool { std::env::args().nth(1).as_deref() == Some("exclusive") }

def!rs mark_waiting() -> Bool:
    return rs() -> Bool { std::fs::write("waiting", b"ready").is_ok() }

def exercise() -> Result[None, FileErr]:
    owner := files:open("sample", Mode.Update)?
    exclusive := exclusive_mode()
    print(files:lock(owner!mut, exclusive, false))
    if not mark_waiting():
        return Err(FileErr.InvalidInput)
    files:lock(owner!mut, exclusive, true)?
    print(files:lock(owner!mut, exclusive, true))
    files:unlock(owner!mut)?
    files:close(owner!take)?
    return None

def main():
    print(exercise())
"#;

    for profile in ["dev", "prod"] {
        let project = Project::new("wait-lock-child");
        project.write("main.phos", source);
        let built = project.invoke("build", &["main.phos", "-p", profile, "-o", "waiter"]);
        assert!(built.status.success(), "{profile}: {built:?}");
        let locked = std::fs::OpenOptions::new()
            .read(true).write(true).create_new(true)
            .open(project.0.join("sample")).unwrap();
        let marker = project.0.join("waiting");
        for exclusive in [true, false] {
            let mut command = Command::new(project.0.join("waiter"));
            command.current_dir(&project.0).stdout(Stdio::piped());
            if exclusive {
                locked.try_lock_shared().unwrap();
                command.arg("exclusive");
            } else {
                locked.try_lock().unwrap();
                command.arg("shared");
            }
            let mut child = Waiter(command.spawn().unwrap());
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut ready = None;
            let mut released = false;
            let status = loop {
                if let Some(status) = child.0.try_wait().unwrap() {
                    break status;
                }
                let now = Instant::now();
                assert!(now < deadline, "{profile}: {exclusive}, released={released}");
                if !released && marker.exists() {
                    let since = ready.get_or_insert(now);
                    if now.duration_since(*since) >= Duration::from_millis(100) {
                        locked.unlock().unwrap();
                        released = true;
                    }
                }
                std::thread::sleep(Duration::from_millis(5));
            };
            let mut stdout = String::new();
            child.0.stdout.take().unwrap().read_to_string(&mut stdout).unwrap();
            assert!(status.success() && released, "{profile}: {exclusive} {status} {stdout}");
            assert_eq!(stdout, "Err(Busy)\nErr(Busy)\nOk(())\n", "{profile}: {exclusive}");
            std::fs::remove_file(&marker).unwrap();
            locked.try_lock().unwrap();
            locked.unlock().unwrap();
        }
    }
}
