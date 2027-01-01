use super::cli_project::Project;

fn run(p: &Project, program: &str, expected: &str) {
    p.write("main.phos", program);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(
            out.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn compression_reader() {
    run(
        &Project::new("compression-reader"),
        include_str!("../.dev/references/compression_reader.phos"),
        concat!(
            "true\nOk(true)\nOk(true)\nErr(DeflateErr(CompressionErr(OutputLimitExceeded)))\n",
            "Ok(true)\nErr(DeflateErr(InvalidDistance))\nOk(true)\nOk(true)\n",
            "Err(DeflateErr(WorkLimitExceeded))\nErr(DeflateErr(WorkLimitExceeded))\ntrue\n",
            "Err(DeflateErr(InputLimitExceeded))\n",
            "Err(DeflateErr(CompressionErr(Truncated)))\nErr(DeflateErr(CompressionErr(UnsupportedBlockType)))\n",
            "Err(DeflateErr(CompressionErr(OutputLimitExceeded)))\ntrue\n",
            "Err(DeflateErr(CompressionErr(OutputLimitExceeded)))\ntrue\n",
            "Ok(true)\nErr(DeflateErr(WorkLimitExceeded))\n"
        ),
    );
}

#[test]
fn compression_encoder() {
    let checks = "true\nErr(OutputLimitExceeded)\ntrue\ntrue\ntrue\n".repeat(4);
    let edges = concat!(
        "Ok([1, 0, 0, 255, 255])\nOk([3, 0])\nErr(WorkLimitExceeded)\n",
        "Err(InvalidLevel)\nErr(InvalidLimit)\nErr(InputLimitExceeded)\n",
        "Err(InvalidState)\nErr(OutputLimitExceeded)\n[165, 165]\n",
        "true\ntrue\nErr(InvalidState)\ntrue\nErr(InvalidState)\ntrue\n",
        "Err(OutputLimitExceeded)\ntrue\n"
    );
    run(
        &Project::new("compression-encoder"),
        include_str!("../.dev/references/compression_encoder.phos"),
        &(checks + edges),
    );
}

#[test]
#[ignore = "compiles eight handbook examples in Dev and Prod"]
fn compression_handbook() {
    let docs = include_str!("examples-compression.md");
    let examples: Vec<_> = docs
        .split("```phos\n")
        .skip(1)
        .map(|body| body.split_once("\n```").unwrap().0)
        .collect();
    let expected = [
        "Ok([65, 66, 67])\nErr(OutputLimitExceeded)\n",
        "Ok([104, 101, 108, 108, 111, 32, 104, 101, 108, 108, 111, 32, 104, 101, 108, 108, 111, 33])\nErr(CompressionErr(OutputLimitExceeded))\n",
        "Ok([])\nErr(DeflateErr(WorkLimitExceeded))\n",
        "[]\n2\n[222, 173]\n",
        "Progress(3, 8)\n[0, 3, 0, 252, 255, 65, 66, 67]\nFinished(5)\n[1, 0, 0, 255, 255]\n",
        "Ok([65, 66, 67, 65, 66, 67])\nErr(OutputLimitExceeded)\n",
        "[65, 66]\n[67]\n[222]\n",
        "3\nOk([65, 66, 67])\n",
    ];
    assert_eq!(examples.len(), expected.len());
    let project = Project::new("compression-doc");
    for (program, output) in examples.into_iter().zip(expected) {
        run(&project, program, output);
    }
}
