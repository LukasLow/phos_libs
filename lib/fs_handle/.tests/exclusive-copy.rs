use super::cli_project::Project;

#[test]
fn exclusive_copy_preserves_existing_destination_and_source() {
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:copy_new("source", "copy"))
    print(files:copy_new("source", "copy"))
    print(files:copy_new("source", "existing"))
    print(files:copy_new("source", "source"))
    print(files:copy_new("missing", "not-created"))
    print(files:copy_new("folder", "not-created"))
    print(files:copy_new("", "not-created"))
    print(files:copy_new("source", ""))
    print(files:copy_new("empty", "empty-copy"))
    print(files:same_contents("source", "copy"))
"#;
    let expected = concat!(
        "Ok(())\nErr(AlreadyExists)\nErr(AlreadyExists)\nErr(AlreadyExists)\n",
        "Err(NotFound)\nErr(NotRegular)\nErr(InvalidPath)\nErr(InvalidPath)\nOk(())\nOk(true)\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("exclusive-file-copy");
        let data: Vec<u8> = (0..32_769).map(|i| (i % 251) as u8).collect();
        std::fs::write(project.0.join("source"), &data).unwrap();
        project.write("existing", "untouched");
        project.write("empty", "");
        std::fs::create_dir(project.0.join("folder")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("copy")).unwrap(), data);
        assert_eq!(std::fs::read(project.0.join("source")).unwrap(), data);
        assert_eq!(std::fs::read(project.0.join("existing")).unwrap(), b"untouched");
        assert_eq!(std::fs::read(project.0.join("empty-copy")).unwrap(), b"");
        assert!(!project.0.join("not-created").exists());
    }
}

#[cfg(unix)]
#[test]
fn exclusive_copy_rejects_source_links_and_existing_link_destinations() {
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:copy_new("source", "hard"))
    print(files:copy_new("source", "link"))
    print(files:copy_new("source", "dangling"))
    print(files:copy_new("link", "not-created"))
    print(files:copy_new("dangling", "not-created"))
"#;
    let expected = "Err(AlreadyExists)\nErr(AlreadyExists)\nErr(AlreadyExists)\nErr(Symlink)\nErr(Symlink)\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("exclusive-file-copy-links");
        project.write("source", "fixture");
        std::fs::hard_link(project.0.join("source"), project.0.join("hard")).unwrap();
        std::os::unix::fs::symlink("source", project.0.join("link")).unwrap();
        std::os::unix::fs::symlink("absent", project.0.join("dangling")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("source")).unwrap(), b"fixture");
        assert_eq!(std::fs::read(project.0.join("hard")).unwrap(), b"fixture");
        assert_eq!(std::fs::read_link(project.0.join("link")).unwrap(), std::path::Path::new("source"));
        assert_eq!(std::fs::read_link(project.0.join("dangling")).unwrap(), std::path::Path::new("absent"));
        assert!(!project.0.join("absent").exists());
        assert!(!project.0.join("not-created").exists());
    }
}

#[cfg(unix)]
#[test]
fn exclusive_copy_preserves_source_timestamps_when_requested() {
    use std::time::{Duration, UNIX_EPOCH};

    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:copy_with_times_new("source", "copy"))
    print(files:copy_with_times_new("source", "copy"))
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("exclusive-file-copy-times");
        project.write("source", "fixture");
        let file = std::fs::File::open(project.0.join("source")).unwrap();
        file.set_times(std::fs::FileTimes::new()
            .set_accessed(UNIX_EPOCH - Duration::from_millis(1500))
            .set_modified(UNIX_EPOCH + Duration::new(1_600_000_000, 123_456_789))).unwrap();
        let original = file.metadata().unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), "Ok(())\nErr(AlreadyExists)\n", "{profile}");
        let copy = std::fs::metadata(project.0.join("copy")).unwrap();
        assert_eq!(copy.accessed().unwrap(), original.accessed().unwrap(), "{profile}");
        assert_eq!(copy.modified().unwrap(), original.modified().unwrap(), "{profile}");
        assert_eq!(std::fs::read(project.0.join("copy")).unwrap(), b"fixture");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn exclusive_copy_retains_partial_destination_on_post_create_error() {
    let source = r#"import "phos_libs":fs_handle as files

def!rs descriptor_count() -> Int:
    return rs() -> Int { std::fs::read_dir("/proc/self/fd").map(|items| items.count() as i64).unwrap_or(-1) }

def main():
    before := descriptor_count()
    print(before > 0)
    print(files:copy_new("source", "copy"))
    print(descriptor_count() == before)
    print(files:copy_new("source", "copy"))
    print(descriptor_count() == before)
    print(files:copy_new("source", "existing"))
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("exclusive-file-copy-partial");
        project.write("source", &"x".repeat(8192));
        project.write("existing", "untouched");
        project.write("main.phos", source);
        let built = project.invoke("build", &["main.phos", "-p", profile, "-o", "limited-copy"]);
        assert!(built.status.success(), "{profile}: {built:?}");
        let result = std::process::Command::new("sh")
            .current_dir(&project.0)
            .args(["-c", "trap '' XFSZ; ulimit -f 1 && exec ./limited-copy"])
            .output()
            .unwrap();
        assert!(result.status.success(), "{profile}: {result:?}");
        let stdout = String::from_utf8(result.stdout).unwrap();
        let lines: Vec<_> = stdout.lines().collect();
        assert_eq!(lines.len(), 6, "{profile}: {stdout}");
        assert_eq!(lines[0], "true");
        assert!(lines[1].starts_with("Err(Io("), "{profile}: {stdout}");
        assert_eq!(lines[2..], ["true", "Err(AlreadyExists)", "true", "Err(AlreadyExists)"]);
        let partial = std::fs::read(project.0.join("copy")).unwrap();
        assert!((1..8192).contains(&partial.len()), "{profile}: {}", partial.len());
        assert!(partial.iter().all(|&b| b == b'x'));
        assert_eq!(std::fs::read(project.0.join("source")).unwrap(), vec![b'x'; 8192]);
        assert_eq!(std::fs::read(project.0.join("existing")).unwrap(), b"untouched");
    }
}
