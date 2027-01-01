use super::cli_project::Project;
use std::process::Command;

#[test]
fn arguments_and_error_channel() {
    let project = Project::new("text-cli");
    project.write(
        "app.phos",
        "import \"phos_libs\":cli_args as cli\n\ndef main():\n    print(cli:args())\n    cli:stderr(\"Hinweis\")\n",
    );
    for profile in ["dev", "prod"] {
        let build = project.invoke("build", &["app.phos", "-p", profile, "-o", "app"]);
        assert!(build.status.success(), "{build:?}");
        let binary = project.0.join("app");
        let empty = Command::new(&binary).output().unwrap();
        assert!(empty.status.success(), "{empty:?}");
        assert_eq!(empty.stdout, b"Ok([])\n");
        let out = Command::new(&binary)
            .args(["", "--", "ä😀"])
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok([\"\", \"--\", \"ä😀\"])\n"
        );
        assert_eq!(out.stderr, b"Hinweis\n");
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            let bad = Command::new(&binary)
                .arg(std::ffi::OsStr::from_bytes(&[255]))
                .output()
                .unwrap();
            assert!(bad.status.success(), "{bad:?}");
            assert_eq!(
                String::from_utf8_lossy(&bad.stdout),
                "Err(\"Ungültiges UTF-8 im Argument\")\n"
            );
        }
    }
}
