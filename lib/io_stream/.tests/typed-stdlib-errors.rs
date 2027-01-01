use super::cli_project::Project;

#[test]
fn stdlib_errors_convert_into_application_error() {
    let project = Project::new("typed-stdlib-errors");
    project.write("main.phos", include_str!("../.dev/references/typed_errors.phos"));

    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(\"ä\")\nErr(IoErr(NotFound))\nErr(DecodeErr(InvalidUtf8(2)))\nErr(DecodeErr(IncompleteUtf8(2)))\n",
            "{profile}"
        );
    }
}

#[test]
fn read_outcome_handbook_in_both_profiles() {
    let p = crate::cli_project::Project::new("io-outcome");
    let example = include_str!("examples-io.md")
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    p.write("main.phos", example);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(Data(1))\n[65]\nOk(Eof)\n"
        );
    }
}
