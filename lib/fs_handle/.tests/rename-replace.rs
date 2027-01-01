use super::cli_project::Project;

#[test]
fn explicit_rename_replaces_regular_destination_and_moves_to_absent_path() {
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:rename_replace("source", "destination"))
    print(files:rename_replace("other", "new"))
    print(files:rename_replace("missing", "destination"))
    print(files:rename_replace("", "destination"))
    print(files:rename_replace("new", ""))
    print(files:rename_replace("new", "missing-parent/entry"))
    print(files:rename_replace("folder", "new"))
    print(files:rename_replace("new", "folder"))
"#;
    let expected = concat!(
        "Ok(())\nOk(())\nErr(NotFound)\nErr(InvalidPath)\n",
        "Err(InvalidPath)\nErr(NotFound)\nErr(NotRegular)\nErr(NotRegular)\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("rename-replace-regular");
        project.write("source", "replacement");
        project.write("destination", "old");
        project.write("other", "moved");
        project.write("folder/child", "preserved");
        project.write("unrelated", "untouched");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert!(!project.0.join("source").exists());
        assert!(!project.0.join("other").exists());
        assert_eq!(std::fs::read(project.0.join("destination")).unwrap(), b"replacement");
        assert_eq!(std::fs::read(project.0.join("new")).unwrap(), b"moved");
        assert_eq!(std::fs::read(project.0.join("folder/child")).unwrap(), b"preserved");
        assert_eq!(std::fs::read(project.0.join("unrelated")).unwrap(), b"untouched");
        assert!(!project.0.join("missing-parent").exists());
    }
}

#[cfg(target_os = "linux")]
#[test]
fn rename_rejects_observed_links_and_special_entries_and_preserves_same_file() {
    use std::os::unix::fs::FileTypeExt;
    let source = r#"import "phos_libs":fs_handle as files

def main():
    print(files:rename_replace("link", "source"))
    print(files:rename_replace("dangling", "source"))
    print(files:rename_replace("source", "link"))
    print(files:rename_replace("source", "dangling"))
    print(files:rename_replace("fifo", "source"))
    print(files:rename_replace("source", "fifo"))
    print(files:rename_replace("source", "source"))
    print(files:rename_replace("hardlink", "source"))
"#;
    let expected = concat!(
        "Err(Symlink)\nErr(Symlink)\nErr(Symlink)\nErr(Symlink)\n",
        "Err(NotRegular)\nErr(NotRegular)\nOk(())\nOk(())\n"
    );
    for profile in ["dev", "prod"] {
        let project = Project::new("rename-replace-links");
        project.write("source", "fixture");
        project.write("protected", "untouched");
        std::os::unix::fs::symlink("protected", project.0.join("link")).unwrap();
        std::os::unix::fs::symlink("absent", project.0.join("dangling")).unwrap();
        std::fs::hard_link(project.0.join("source"), project.0.join("hardlink")).unwrap();
        let created = std::process::Command::new("mkfifo")
            .current_dir(&project.0)
            .arg("fifo")
            .output()
            .unwrap();
        assert!(created.status.success(), "{profile}: {created:?}");
        project.write("main.phos", source);
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(result.status.success(), "{profile}: {result:?}");
        assert_eq!(String::from_utf8_lossy(&result.stdout), expected, "{profile}");
        assert_eq!(std::fs::read(project.0.join("source")).unwrap(), b"fixture");
        assert_eq!(std::fs::read(project.0.join("hardlink")).unwrap(), b"fixture");
        assert_eq!(std::fs::read(project.0.join("protected")).unwrap(), b"untouched");
        assert_eq!(std::fs::read_link(project.0.join("link")).unwrap(), std::path::Path::new("protected"));
        assert_eq!(std::fs::read_link(project.0.join("dangling")).unwrap(), std::path::Path::new("absent"));
        assert!(std::fs::symlink_metadata(project.0.join("fifo")).unwrap().file_type().is_fifo());
        assert!(!project.0.join("absent").exists());
    }
}
