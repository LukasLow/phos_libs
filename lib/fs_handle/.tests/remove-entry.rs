use super::cli_project::Project;

#[test]
fn remove_explicit_regular_entry_and_reject_directory() {
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:remove(""))
    print(files:remove("missing"))
    print(files:remove("folder"))
    print(files:remove("sample"))
    print(files:remove("sample"))
"#;
    let expected = "Err(InvalidPath)\nErr(NotFound)\nErr(NotRegular)\nOk(())\nErr(NotFound)\n";
    for profile in ["dev", "prod"] {
        let project = Project::new("remove-entry");
        project.write("sample", "fixture");
        project.write("unrelated", "untouched");
        project.write("folder/child", "preserved");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert!(!project.0.join("sample").exists());
        assert_eq!(std::fs::read(project.0.join("unrelated")).unwrap(), b"untouched");
        assert_eq!(std::fs::read(project.0.join("folder/child")).unwrap(), b"preserved");
    }
}

#[cfg(unix)]
#[test]
fn remove_unlinks_symlink_and_preserves_target_and_hardlink() {
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:remove("link"))
    print(files:remove("dangling"))
    print(files:remove("directory-link"))
    print(files:remove("hardlink"))
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("remove-entry-links");
        project.write("sample", "fixture");
        project.write("folder/child", "preserved");
        std::os::unix::fs::symlink("sample", project.0.join("link")).unwrap();
        std::os::unix::fs::symlink("absent", project.0.join("dangling")).unwrap();
        std::os::unix::fs::symlink("folder", project.0.join("directory-link")).unwrap();
        std::fs::hard_link(project.0.join("sample"), project.0.join("hardlink")).unwrap();
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), "Ok(())\nOk(())\nOk(())\nOk(())\n", "{profile}");
        for entry in ["link", "dangling", "directory-link", "hardlink"] {
            let error = std::fs::symlink_metadata(project.0.join(entry)).unwrap_err();
            assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{profile}: {entry}");
        }
        assert_eq!(std::fs::read(project.0.join("sample")).unwrap(), b"fixture");
        assert_eq!(std::fs::read(project.0.join("folder/child")).unwrap(), b"preserved");
        assert!(!project.0.join("absent").exists());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn remove_rejects_fifo_without_opening_it() {
    use std::os::unix::fs::FileTypeExt;
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:remove("fifo"))
"#;
    for profile in ["dev", "prod"] {
        let project = Project::new("remove-entry-special");
        let created = std::process::Command::new("mkfifo")
            .current_dir(&project.0)
            .arg("fifo")
            .output()
            .unwrap();
        assert!(created.status.success(), "{profile}: {created:?}");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), "Err(NotRegular)\n", "{profile}");
        let metadata = std::fs::symlink_metadata(project.0.join("fifo")).unwrap();
        assert!(metadata.file_type().is_fifo());
    }
}
