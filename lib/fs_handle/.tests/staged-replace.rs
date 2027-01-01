use super::cli_project::Project;

#[test]
fn staged_replace_preserves_preexisting_stage_and_publishes_new_content() {
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:replace_atomically("data", [1, 2, 3]))
    print(files:replace_atomically("fresh", []))
    print(files:replace_atomically("", [1]))
    print(files:replace_atomically("folder", [1]))
"#;
    let expected = "Ok(())\nOk(())\nErr(FileErr(InvalidPath))\nErr(FileErr(NotRegular))\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("staged-file-replace");
        project.write("data", "original");
        project.write("data.replace-0", "sentinel");
        project.write("folder/child", "preserved");
        project.write("unrelated", "untouched");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("data")).unwrap(), [1, 2, 3]);
        assert_eq!(std::fs::read(project.0.join("fresh")).unwrap(), b"");
        assert_eq!(std::fs::read(project.0.join("data.replace-0")).unwrap(), b"sentinel");
        assert!(!project.0.join("data.replace-1").exists());
        assert!(!project.0.join("fresh.replace-0").exists());
        assert_eq!(std::fs::read(project.0.join("folder/child")).unwrap(), b"preserved");
        assert_eq!(std::fs::read(project.0.join("unrelated")).unwrap(), b"untouched");
    }
}

#[cfg(unix)]
#[test]
fn staged_replace_rejects_link_and_exhausts_bounded_stage_collisions() {
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:replace_atomically("link", [1]))
    print(files:replace_atomically("dangling", [1]))
    print(files:replace_atomically("data", [1]))
"#;
    let expected = "Err(FileErr(Symlink))\nErr(FileErr(Symlink))\nErr(FileErr(AlreadyExists))\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("staged-file-collisions");
        project.write("data", "original");
        project.write("protected", "untouched");
        std::os::unix::fs::symlink("protected", project.0.join("link")).unwrap();
        std::os::unix::fs::symlink("absent", project.0.join("dangling")).unwrap();
        std::os::unix::fs::symlink("protected", project.0.join("data.replace-0")).unwrap();
        for index in 1..16 {
            project.write(&format!("data.replace-{index}"), "sentinel");
        }
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("data")).unwrap(), b"original");
        assert_eq!(std::fs::read(project.0.join("protected")).unwrap(), b"untouched");
        for entry in ["link", "data.replace-0"] {
            assert_eq!(std::fs::read_link(project.0.join(entry)).unwrap(), std::path::Path::new("protected"));
        }
        assert_eq!(std::fs::read_link(project.0.join("dangling")).unwrap(), std::path::Path::new("absent"));
        for index in 1..16 {
            assert_eq!(std::fs::read(project.0.join(format!("data.replace-{index}"))).unwrap(), b"sentinel");
        }
        assert!(!project.0.join("data.replace-16").exists());
        assert!(!project.0.join("link.replace-0").exists());
        assert!(!project.0.join("absent").exists());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn staged_replace_reports_retained_partial_stage_and_preserves_original() {
    let source = r#"import "phos_libs":fs_handle as files

def!rs descriptor_count() -> Int:
    return rs() -> Int { std::fs::read_dir("/proc/self/fd").map(|items| items.count() as i64).unwrap_or(-1) }

def!rs data_bytes() -> List[U8]:
    return rs() -> List[U8] { vec![42; 8192] }

def main():
    before := descriptor_count()
    print(before > 0)
    data := data_bytes()
    print(files:replace_atomically("data", data))
    print(descriptor_count() == before)
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("staged-file-partial");
        project.write("data", "original");
        project.write("data.replace-0", "sentinel");
        project.write("unrelated", "untouched");
        project.write("main.phos", source);
        let built = project.invoke("build", &["main.phos", "-p", profile, "-o", "limited-replace"]);
        assert!(built.status.success(), "{profile}: {built:?}");
        let result = std::process::Command::new("sh")
            .current_dir(&project.0)
            .args(["-c", "trap '' XFSZ; ulimit -f 1 && exec ./limited-replace"])
            .output()
            .unwrap();
        assert!(result.status.success(), "{profile}: {result:?}");
        let stdout = String::from_utf8(result.stdout).unwrap();
        let lines: Vec<_> = stdout.lines().collect();
        assert_eq!(lines.len(), 3, "{profile}: {stdout}");
        assert_eq!(lines[0], "true");
        assert!(lines[1].starts_with("Err(StageFailed("), "{profile}: {stdout}");
        assert!(lines[1].contains("data.replace-1") && lines[1].contains("Io("), "{profile}: {stdout}");
        assert_eq!(lines[2], "true");
        let partial = std::fs::read(project.0.join("data.replace-1")).unwrap();
        assert!((1..8192).contains(&partial.len()), "{profile}: {}", partial.len());
        assert!(partial.iter().all(|&b| b == 42));
        assert_eq!(std::fs::read(project.0.join("data")).unwrap(), b"original");
        assert_eq!(std::fs::read(project.0.join("data.replace-0")).unwrap(), b"sentinel");
        assert_eq!(std::fs::read(project.0.join("unrelated")).unwrap(), b"untouched");
        assert!(!project.0.join("data.replace-2").exists());
    }
}
