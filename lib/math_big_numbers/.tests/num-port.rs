use crate::cli_project::Project;

#[test]
fn exact_numbers_and_reexported_methods() {
    let project = Project::new("numbers");
    project.write("main.phos", include_str!("../.dev/references/numbers.phos"));
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            String::from_utf8(out.stdout).unwrap(),
            r#"199999999999999999998
10000000000000000000200000000000000000001
-1.01 -2.0706
1000
-4/4
13
Ok("2/2")
Err("Nenner darf nicht null sein")
Err("Negative Zahl nicht erlaubt")
"#
        );
    }
}
