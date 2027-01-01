use super::cli_project::Project;
use std::process::Command;

#[test]
fn environment_lookup_is_read_only_and_distinguishes_values() {
    // All values belong to child processes. Never mutate the Rust test environment.
    const NAME: &str = "PHOS_TEST_ENV_LOOKUP_9812";
    let project = Project::new("os-env-lookup");
    project.write("main.phos", include_str!("../.dev/references/os/fixture.phos"));
    let invalid = "Err(InvalidName)\n".repeat(3);
    for profile in ["dev", "prod"] {
        let binary_name = format!("env-{profile}{}", std::env::consts::EXE_SUFFIX);
        let build = project.invoke("build", &["main.phos", "-p", profile, "-o", &binary_name]);
        assert!(build.status.success(), "{profile}: {build:?}");
        let binary = project.0.join(binary_name);

        let check = |command: &mut Command, expected: &str| {
            let out = command.output().unwrap();
            assert!(out.status.success(), "{profile}: {out:?}");
            assert!(out.stderr.is_empty(), "{profile}: {out:?}");
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                format!("{expected}\n{invalid}Ok(Some(\"prefix trap\"))\n{expected}\n1\n"),
                "{profile}"
            );
        };

        // The child's complete environment consists solely of synthetic
        // values. A valid prefix prevents an invalid name test from passing
        // if a platform lookup were to truncate A=B or A\0B at the separator.
        let child = || {
            let mut command = Command::new(&binary);
            command.env_clear().env("A", "prefix trap");
            command
        };
        // Child starts with the named variable absent, then empty, then set.
        check(&mut child(), "Ok(None)");
        check(child().env(NAME, ""), "Ok(Some(\"\"))");
        check(
            child().env(NAME, "  ä😀=value  "),
            "Ok(Some(\"  ä😀=value  \"))",
        );

        #[cfg(unix)]
        {
            use std::ffi::OsStr;
            use std::os::unix::ffi::OsStrExt;
            // A non-UTF-8 value is distinct from absence, and its content
            // must not be copied into an error diagnostic.
            check(
                child().env(NAME, OsStr::from_bytes(b"dummy\xffvalue")),
                "Err(InvalidUnicode)",
            );
        }

        // The same compiled binary sees the environment of each new child,
        // not a cached value from an earlier invocation.
        check(&mut child(), "Ok(None)");
    }
}

#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
fn executable_identity_matches(reported: &std::path::Path, expected: &std::path::Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    if !reported.is_absolute() || !expected.is_absolute() {
        return false;
    }
    let (Ok(actual), Ok(expected)) = (std::fs::metadata(reported), std::fs::metadata(expected))
    else {
        return false;
    };
    actual.is_file()
        && expected.is_file()
        && actual.dev() == expected.dev()
        && actual.ino() == expected.ino()
}

#[test]
#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
fn executable_identity_accepts_path_aliases_but_not_other_files() {
    use std::os::unix::fs::symlink;
    let p = Project::new("os-executable-identity");
    p.write("real/program", "synthetic executable identity");
    p.write("real/other", "synthetic executable identity");
    let real = p.0.join("real").canonicalize().unwrap();
    let alias = p.0.join("alias");
    symlink(&real, &alias).unwrap();
    let program = real.join("program");
    assert!(executable_identity_matches(&program, &program));
    assert!(executable_identity_matches(
        &alias.join("program"),
        &program
    ));
    assert!(!executable_identity_matches(&alias.join("other"), &program));
    assert!(!executable_identity_matches(
        &alias.join("missing"),
        &program
    ));
}

#[test]
#[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
fn environment_snapshot_and_paths_are_owned_read_only_and_typed() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let project = Project::new("os-foundation");
    project.write(
        "main.phos",
        include_str!("../.dev/references/os/foundation.phos"),
    );
    // Paths contain both spaces and Unicode. They need not actually exist.
    let synthetic_home = "/synthetic/home space ä";
    let synthetic_cache = "/synthetic/cache space";
    let synthetic_temp = "/synthetic/temp space";
    let expected_path = |path: &str| format!("Ok({path:?})");

    for profile in ["dev", "prod"] {
        let binary_name = format!("os-{profile}");
        let build = project.invoke("build", &["main.phos", "-p", profile, "-o", &binary_name]);
        assert!(build.status.success(), "{profile}: {build:?}");
        let binary = project.0.join(&binary_name);
        let fixture_at = |program: &std::path::Path| {
            let mut command = Command::new(program);
            command
                .current_dir(&project.0)
                .env_clear()
                .env("Z", "ä😀=value")
                .env("A", "")
                .env("HOME", synthetic_home)
                .env("XDG_CACHE_HOME", synthetic_cache)
                .env("TMPDIR", synthetic_temp)
                .args(["arg with spaces", "ä😀", "$literal"]);
            command
        };
        let fixture_child = || fixture_at(&binary);
        let collect = |command: &mut Command| {
            let out = command.output().unwrap();
            assert!(out.status.success(), "{profile}: {out:?}");
            assert!(out.stderr.is_empty(), "{profile}: {out:?}");
            // The final field is the raw successful executable path. Keep
            // embedded newlines/quotes rather than parsing Rust Debug syntax.
            let output = String::from_utf8(out.stdout).unwrap();
            output
                .strip_suffix('\n')
                .unwrap()
                .splitn(9, '\n')
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };
        let lines = collect(&mut fixture_child());
        assert_eq!(lines.len(), 9, "{profile}");
        assert_eq!(
            lines[0],
            format!(
                "Ok([EnvEntry {{ name: \"A\", value: \"\" }}, EnvEntry {{ name: \"HOME\", value: {synthetic_home:?} }}, EnvEntry {{ name: \"TMPDIR\", value: {synthetic_temp:?} }}, EnvEntry {{ name: \"XDG_CACHE_HOME\", value: {synthetic_cache:?} }}, EnvEntry {{ name: \"Z\", value: \"ä😀=value\" }}])"
            )
        );
        // current_dir/current_exe may normalize a platform-specific path
        // alias (e.g. /var vs /private/var on macOS).
        assert_eq!(
            lines[1],
            expected_path(project.0.canonicalize().unwrap().to_str().unwrap())
        );
        let check_exe = |lines: &[String], expected: &std::path::Path| {
            assert_eq!(lines.len(), 9, "{profile}");
            assert_eq!(lines[2], expected_path(&lines[8]), "{profile}");
            assert!(
                executable_identity_matches(std::path::Path::new(&lines[8]), expected),
                "{profile}: reported executable must be the launched file"
            );
        };
        check_exe(&lines, &binary);
        // Both actual launches exercise the platform's native current_exe
        // spelling; Linux may canonicalize both while macOS may not.
        let canonical_binary = binary.canonicalize().unwrap();
        let alias_dir = project.0.join(format!("alias-{profile}"));
        std::os::unix::fs::symlink(canonical_binary.parent().unwrap(), &alias_dir).unwrap();
        let alias_binary = alias_dir.join(&binary_name);
        check_exe(&collect(&mut fixture_at(&canonical_binary)), &binary);
        check_exe(&collect(&mut fixture_at(&alias_binary)), &binary);
        // Launch a distinct file containing the same executable bytes: a
        // successful program with a plausible name is not enough.
        let other_binary = project.0.join(format!("other-{profile}"));
        std::fs::copy(&binary, &other_binary).unwrap();
        let other = collect(&mut fixture_at(&other_binary));
        check_exe(&other, &other_binary);
        assert!(
            !executable_identity_matches(std::path::Path::new(&other[8]), &binary),
            "{profile}: wrong executable accepted"
        );
        assert_eq!(lines[3], expected_path(synthetic_home));
        #[cfg(target_os = "macos")]
        assert_eq!(
            lines[4],
            expected_path(&format!("{synthetic_home}/Library/Caches"))
        );
        #[cfg(not(any(target_os = "macos", target_os = "android", target_os = "ios")))]
        assert_eq!(lines[4], expected_path(synthetic_cache));
        assert_eq!(lines[5], expected_path(synthetic_temp));
        assert_eq!(
            lines[6],
            format!(
                "Platform {{ os: {:?}, arch: {:?}, family: {:?} }}",
                std::env::consts::OS,
                std::env::consts::ARCH,
                std::env::consts::FAMILY
            )
        );
        assert_eq!(lines[7], "Ok([\"arg with spaces\", \"ä😀\", \"$literal\"])");
        // Each read occurs in a new child; no process-global env mutation.
        let missing = collect(
            fixture_child()
                .env_remove("HOME")
                .env_remove("XDG_CACHE_HOME"),
        );
        assert_eq!(missing[3], "Err(Missing)");
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        assert_eq!(missing[4], "Err(Missing)");
        let empty = collect(fixture_child().env("HOME", "").env("XDG_CACHE_HOME", ""));
        assert_eq!(empty[3], "Err(Missing)");
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        assert_eq!(empty[4], "Err(Missing)");
        let fallback = collect(fixture_child().env_remove("XDG_CACHE_HOME"));
        #[cfg(not(any(target_os = "macos", target_os = "android", target_os = "ios")))]
        assert_eq!(
            fallback[4],
            expected_path(&format!("{synthetic_home}/.cache"))
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            fallback[4],
            expected_path(&format!("{synthetic_home}/Library/Caches"))
        );
        let relative = collect(
            fixture_child()
                .env("HOME", "relative")
                .env("XDG_CACHE_HOME", "relative")
                .env("TMPDIR", "relative"),
        );
        assert_eq!(relative[3], "Err(NotAbsolute)");
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        assert_eq!(relative[4], "Err(NotAbsolute)");
        assert_eq!(relative[5], "Err(NotAbsolute)");
        // Both malformed names and values are typed instead of panicking,
        // truncating or printing their raw bytes. These are synthetic bytes.
        let invalid = collect(fixture_child().env(OsStr::from_bytes(b"INVALID\xff"), "fixture"));
        assert_eq!(invalid[0], "Err(InvalidUnicode)");
        let invalid = collect(fixture_child().env("HOME", OsStr::from_bytes(b"/synthetic/\xff")));
        assert_eq!(invalid[0], "Err(InvalidUnicode)");
        assert_eq!(invalid[3], "Err(InvalidUnicode)");
        let invalid = collect(fixture_child().env("TMPDIR", OsStr::from_bytes(b"/synthetic/\xff")));
        assert_eq!(invalid[0], "Err(InvalidUnicode)");
        assert_eq!(invalid[5], "Err(InvalidUnicode)");
        let invalid = collect(fixture_child().arg(OsStr::from_bytes(b"arg\xff")));
        assert_eq!(invalid[7], "Err(\"Ungültiges UTF-8 im Argument\")");
        #[cfg(target_os = "linux")]
        {
            // Real non-Unicode filesystem paths. Both are created solely
            // inside this test's disposable project, never a user path.
            let bad_cwd = project.0.join(OsStr::from_bytes(b"cwd-\xff")).join(profile);
            std::fs::create_dir_all(&bad_cwd).unwrap();
            let invalid = collect(fixture_child().current_dir(&bad_cwd));
            assert_eq!(invalid[1], "Err(InvalidUnicode)");
            let bad_exe = bad_cwd.join("program");
            std::fs::copy(&binary, &bad_exe).unwrap();
            let invalid = collect(&mut fixture_at(&bad_exe));
            assert_eq!(invalid[2], "Err(InvalidUnicode)");
            assert!(invalid[8].is_empty());
        }
    }
}

#[test]
fn process_spec_validation_is_lexical_and_preserves_owned_inputs() {
    let p = Project::new("os-process-spec");
    p.write(
        "main.phos",
        include_str!("../.dev/references/os/process_spec.phos"),
    );
    let expected = [
        "Ok(true)",
        "5 2 2 0 9223372036854775807",
        "Err(InvalidProgram)",
        "Err(InvalidProgram)",
        "Err(InvalidProgram)",
        "Err(InvalidWorkingDirectory)",
        "Err(InvalidWorkingDirectory)",
        "Err(InvalidWorkingDirectory)",
        "Err(InvalidArgument)",
        "Err(InvalidEnvironmentName)",
        "Err(InvalidEnvironmentName)",
        "Err(InvalidEnvironmentName)",
        "Err(InvalidEnvironmentValue)",
        "Err(DuplicateEnvironmentName)",
        "Err(InvalidOutputLimit)",
        "Err(InvalidOutputLimit)",
        "Ok(true)",
        "Ok(true)",
        "Ok(true)",
        "Err(UnsupportedPlatform)",
        "Ok(true)",
        "Err(DuplicateEnvironmentName)",
        "Ok(true)",
        "Err(UnsupportedEnvironmentName)",
        "Ok(true)",
        "Err(InvalidEnvironmentName)",
        "Err(InvalidEnvironmentValue)",
        "Ok(Some(\"synthetic parent A\"))",
    ]
    .join("\n")
        + "\n";
    for profile in ["dev", "prod"] {
        let binary_name = format!("process-spec-{profile}{}", std::env::consts::EXE_SUFFIX);
        let built = p.invoke("build", &["main.phos", "-p", profile, "-o", &binary_name]);
        assert!(built.status.success(), "{profile}: {built:?}");
        let output = Command::new(p.0.join(binary_name))
            .current_dir(&p.0)
            .env_clear()
            .env("A", "synthetic parent A")
            .output()
            .unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{profile}: {output:?}"
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn detached_edits_expansion_and_runtime_information() {
    let project = Project::new("os-edits");
    project.write("main.phos", include_str!("../.dev/references/os/edits.phos"));
    for profile in ["dev", "prod"] {
        let binary = format!("edits-{profile}{}", std::env::consts::EXE_SUFFIX);
        let built = project.invoke("build", &["main.phos", "-p", profile, "-o", &binary]);
        assert!(built.status.success(), "{profile}: {built:?}");
        let mut child = Command::new(project.0.join(binary));
        child
            .env_clear()
            .env("PATH", "parent")
            .env("A1", "$NO")
            .env("ä", "🐋")
            .env("EMPTY", "");
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            child.env("BAD", std::ffi::OsStr::from_bytes(b"fixture\xff"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStringExt;
            child.env("BAD", std::ffi::OsString::from_wide(&[0xd800]));
        }
        let output = child.output().unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{profile}"
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        let lines: Vec<_> = stdout.lines().collect();
        assert_eq!(lines.len(), 24, "{profile}");
        assert_eq!(
            &lines[..21],
            &[
                "Ok(true)",
                "Ok(false)",
                "Err(InvalidName)",
                "Err(InvalidValue)",
                "Err(UnsupportedName)",
                "Err(InvalidName)",
                "Err(UnsupportedFamily)",
                "Err(DuplicateName)",
                r#"[EnvEntry { name: "PATH", value: "after" }, EnvEntry { name: "Z", value: "last" }, EnvEntry { name: "Path", value: "" }]"#,
                "Ok(true)",
                "Ok(false)",
                "Ok(true)",
                r#"[EnvEntry { name: "Path", value: "" }]"#,
                r#"0 Ok(Some("parent"))"#,
                r#"Ok("Ä$NO-🐋--$-$NO")"#,
                r#"Ok("$NO/${NO}/$1/$")"#,
                r#"Ok("/")"#,
                "Err(Missing)",
                "Err(InvalidReference)",
                "Err(InvalidReference)",
                "Err(InvalidReference)",
            ],
            "{profile}"
        );
        #[cfg(any(unix, windows))]
        assert_eq!(lines[21], "Err(InvalidUnicode)");
        let count = lines[22]
            .strip_prefix("Ok(SystemInfo { parallelism: ")
            .and_then(|line| {
                line.strip_suffix(&format!(
                    ", pointer_bits: {}, little_endian: {} }})",
                    usize::BITS,
                    cfg!(target_endian = "little")
                ))
            })
            .and_then(|text| text.parse::<usize>().ok())
            .unwrap();
        assert!(count > 0);
        assert_eq!(lines[23], "ids ok");
    }
}

#[test]
fn concurrent_ids_are_distinct_and_snapshot_edits_are_private() {
    use std::collections::HashSet;
    let project = Project::new("os-concurrent");
    project.write(
        "main.phos",
        include_str!("../.dev/references/os/concurrent.phos"),
    );
    for profile in ["dev", "prod"] {
        let binary = format!("os-parallel-{profile}{}", std::env::consts::EXE_SUFFIX);
        let built = project.invoke("build", &["main.phos", "-p", profile, "-o", &binary]);
        assert!(built.status.success(), "{profile}: {built:?}");
        let output = Command::new(project.0.join(binary))
            .env_clear()
            .env("OS_FIXTURE", "original")
            .output()
            .unwrap();
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{profile}"
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        let mut lines = stdout.lines();
        let mut ids = HashSet::new();
        for _ in 0..512 {
            let id = lines.next().unwrap().parse::<i64>().unwrap();
            assert!(id > 0 && ids.insert(id), "{profile}");
        }
        assert_eq!(
            lines.collect::<Vec<_>>(),
            ["Ok(true)", "Ok(true)", r#"Ok(Some("original"))"#]
        );
    }
}

#[test]
fn snapshot_lookup_example_borrows_sorted_names_and_finds_first_match() {
    let project = Project::new("os-sorted-lookup");
    project.write("lookup.phos", include_str!("../.dev/references/os/lookup.phos"));
    project.write(
        "main.phos",
        include_str!("../.dev/references/os/lookup_cases.phos"),
    );
    for profile in ["dev", "prod"] {
        let binary = format!("lookup-{profile}{}", std::env::consts::EXE_SUFFIX);
        let built = project.invoke("build", &["main.phos", "-p", profile, "-o", &binary]);
        assert!(built.status.success(), "{profile}: {built:?}");
        for size in [0, 1, 4, 15, 16, 17, 18, 32, 1024] {
            let mut names: Vec<_> = (0..size).map(|pos| format!("K{pos:04}")).collect();
            if size >= 4 {
                names[1] = names[0].clone();
                names[size - 2] = "ä".to_owned();
                names[size - 1] = "🦀".to_owned();
            }
            if size >= 16 {
                names[size / 2] = names[size / 2 - 1].clone();
            }
            let output = Command::new(project.0.join(&binary))
                .env_clear()
                .args(&names)
                .output()
                .unwrap();
            assert!(
                output.status.success() && output.stderr.is_empty(),
                "{profile}, {size}"
            );
            let stdout = String::from_utf8(output.stdout).unwrap();
            let mut lines = stdout.lines();
            let probes = [
                "", "A", "K0000", "K0000a", "K0001", "K0500", "ZZZ", "ä", "Ä", "🦀",
            ];
            for key in names.iter().map(String::as_str).chain(probes) {
                let expected = names.iter().position(|name| name == key);
                assert_eq!(
                    lines.next().unwrap(),
                    format!("{expected:?} {expected:?}"),
                    "{profile}, {size}, {key}"
                );
            }
            for key in &names {
                let expected = names.iter().rev().position(|name| name == key);
                assert_eq!(
                    lines.next().unwrap(),
                    format!("{expected:?}"),
                    "{profile}, reversed {size}"
                );
            }
            assert!(lines.next().is_none());
        }
    }
}
