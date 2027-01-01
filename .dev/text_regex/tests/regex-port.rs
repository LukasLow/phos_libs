use super::cli_project::Project;

#[test]
fn regex_fixed_subset_utf8_and_limits() {
    let project = Project::new("regex-fixed-subset");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    pattern := regex:compile("ä.",3)?
    print(regex:find(pattern,"xä😀",0,7,10))
    print(regex:find(pattern,"xä😀",1,7,10))
    print(regex:find(pattern,"xä😀",2,7,10))
    print(regex:find(pattern,"xä😀",7,7,10))
    print(regex:is_match(pattern,"ä\n",0,3,10))
    print(regex:is_match(pattern,"ä\r",0,3,10))
    literal := regex:compile("\\.",2)?
    print(regex:find(literal,"a.b",0,3,10))
    empty := regex:compile("",0)?
    print(regex:find(empty,"",0,0,1))
    print(regex:find(empty,"ä",2,2,1))
    print(regex:find(empty,"ä",2,2,0))
    print(regex:find(empty,"ä",3,2,1))
    print(regex:find(literal,"",0,0,10))
    print(regex:compile("ä\\",3))
    print(regex:compile("^*",2))
    print(regex:compile("ä\\q",4))
    print(regex:compile("^+",2))
    print(regex:compile("ä",1))
    print(regex:compile("",-1))
    print(regex:compile("",4097))
    print(regex:find(pattern,"xä😀",0,6,10))
    print(regex:find(pattern,"xä😀",0,7,-1))
    print(regex:find(pattern,"xä😀",0,1048577,10))
    print(regex:find(literal,".",0,1,3))
    print(regex:find(literal,".",0,1,2))
    forged := regex:RegexPattern([55296])
    print(regex:find(forged,"x",0,1,10))
    return None
"#,
    );
    let expected = [
        "Ok(Some(RegexMatch { begin: 1, end: 7 }))",
        "Ok(Some(RegexMatch { begin: 1, end: 7 }))",
        "Err(Utf8Err(InvalidOffset(2)))",
        "Ok(None)",
        "Ok(false)",
        "Ok(true)",
        "Ok(Some(RegexMatch { begin: 1, end: 2 }))",
        "Ok(Some(RegexMatch { begin: 0, end: 0 }))",
        "Ok(Some(RegexMatch { begin: 2, end: 2 }))",
        "Err(WorkLimit(0))",
        "Err(Utf8Err(InvalidOffset(3)))",
        "Ok(None)",
        "Err(DanglingEscape(Position { byte_offset: 2, line: 1, column: 2 }))",
        "Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 42))",
        "Err(InvalidEscape(Position { byte_offset: 2, line: 1, column: 2 }, 113))",
        "Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 43))",
        "Err(PatternLimit(1))",
        "Err(InvalidPatternLimit(-1))",
        "Err(InvalidPatternLimit(4097))",
        "Err(TextLimit(6))",
        "Err(InvalidWorkLimit(-1))",
        "Err(InvalidTextLimit(1048577))",
        "Ok(Some(RegexMatch { begin: 0, end: 1 }))",
        "Err(WorkLimit(2))",
        "Err(InvalidPattern(0))",
    ]
    .join("\n")
        + "\n";
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_fixed_subset_independent_scalar_oracle() {
    // Independent Rust char_indices scalar matcher; input/expected spans are
    // computed without the Phos cursor or parser.
    let patterns = [
        ("", vec![]),
        ("a", vec![Some('a')]),
        (".", vec![None]),
        ("..", vec![None, None]),
        ("ä.", vec![Some('ä'), None]),
        ("\\\\.", vec![Some('\\'), None]),
        ("\\.", vec![Some('.')]),
        ("\\n", vec![Some('\n')]),
        ("\\r\\t", vec![Some('\r'), Some('\t')]),
        ("😀é", vec![Some('😀'), Some('e'), Some('́')]),
    ];
    let inputs = [
        "",
        "a",
        "ba",
        "ä😀",
        "\r\n\t.",
        "\\x\n",
        "é😀é",
        "aaa\n",
        "\0ä\0",
        "zzz",
    ];
    let mut source = String::from(
        "import \"phos_libs\":text_regex as regex\n\ndef main() -> Result[None, regex:RegexErr]:\n",
    );
    let mut expected = String::new();
    use std::fmt::Write;
    fn literal(value: &str) -> String {
        let escaped = value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t");
        format!("\"{escaped}\"")
    }
    for (pi, (pat, atoms)) in patterns.into_iter().enumerate() {
        writeln!(source, "    p{pi} := regex:compile({},4096)?", literal(pat)).unwrap();
        for input in inputs {
            // Escaping Rust NUL as Phos source is not necessary; encode
            // only non-NUL fixtures here. NUL can be covered via text:encode.
            if input.contains('\0') {
                continue;
            }
            let scalars: Vec<_> = input.char_indices().collect();
            for start in 0..=scalars.len() {
                let byte = scalars.get(start).map_or(input.len(), |&(n, _)| n);
                let found = (start..=scalars.len()).find_map(|i| {
                    let end = i.checked_add(atoms.len())?;
                    if end > scalars.len() {
                        return None;
                    }
                    if !atoms
                        .iter()
                        .zip(&scalars[i..end])
                        .all(|(a, (_, c))| a.map_or(*c != '\n', |literal| literal == *c))
                    {
                        return None;
                    }
                    let b = scalars.get(i).map_or(input.len(), |&(n, _)| n);
                    let e = scalars.get(end).map_or(input.len(), |&(n, _)| n);
                    Some((b, e))
                });
                writeln!(
                    source,
                    "    print(regex:find(p{pi},{},{byte},1048576,10000))",
                    literal(input)
                )
                .unwrap();
                match found {
                    Some((b, e)) => {
                        writeln!(expected, "Ok(Some(RegexMatch {{ begin: {b}, end: {e} }}))")
                            .unwrap()
                    }
                    None => writeln!(expected, "Ok(None)").unwrap(),
                }
            }
        }
    }
    source.push_str("    return None\n");
    let project = Project::new("regex-scalar-oracle");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_positive_classes_preserve_scalar_spans_and_work_accounting() {
    let project = Project::new("regex-positive-classes");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    colors := regex:compile("[a-cä]x",8)?
    print(regex:find(colors,"😀äx",0,7,30))
    print(regex:find(colors,"😀äx",6,7,30))
    print(regex:is_match(colors,"dx",0,2,30))
    wide := regex:compile("[😀-😂].",12)?
    print(regex:find(wide,"a😁é",0,7,30))
    print(regex:is_match(wide,"😁\n",0,5,30))
    punctuation := regex:compile("[.\\-\\]\\^]",11)?
    print(regex:find(punctuation,"🙂-",0,5,30))
    newline := regex:compile("[\\n]",4)?
    print(regex:find(newline,"x\ny",0,3,20))
    one := regex:compile("[a]",3)?
    print(regex:find(one,"a",0,1,7))
    print(regex:find(one,"a",0,1,6))
    interval := regex:compile("[a-c]",5)?
    print(regex:find(interval,"b",0,1,11))
    print(regex:find(interval,"b",0,1,10))
    print(regex:compile("[a]",2))
    print(regex:compile("[]",2))
    print(regex:compile("[a-]",4))
    print(regex:compile("[z-a]",5))
    print(regex:compile("ä[a",4))
    print(regex:compile("[a^]",4))
    print(regex:compile("[[a]",4))
    print(regex:compile("[a\\q]",5))
    unfinished := regex:RegexPattern([1114113,97])
    print(regex:find(unfinished,"a",0,1,10))
    empty_class := regex:RegexPattern([1114113,1114114])
    print(regex:find(empty_class,"a",0,1,10))
    return None
"#,
    );
    let expected = [
        "Ok(Some(RegexMatch { begin: 4, end: 7 }))",
        "Ok(None)",
        "Ok(false)",
        "Ok(Some(RegexMatch { begin: 1, end: 7 }))",
        "Ok(false)",
        "Ok(Some(RegexMatch { begin: 4, end: 5 }))",
        "Ok(Some(RegexMatch { begin: 1, end: 2 }))",
        "Ok(Some(RegexMatch { begin: 0, end: 1 }))",
        "Err(WorkLimit(6))",
        "Ok(Some(RegexMatch { begin: 0, end: 1 }))",
        "Err(WorkLimit(10))",
        "Err(PatternLimit(2))",
        "Err(InvalidClass(Position { byte_offset: 1, line: 1, column: 2 }))",
        "Err(InvalidClass(Position { byte_offset: 2, line: 1, column: 3 }))",
        "Err(InvalidClass(Position { byte_offset: 2, line: 1, column: 3 }))",
        "Err(UnclosedClass(Position { byte_offset: 2, line: 1, column: 2 }))",
        "Err(UnsupportedSyntax(Position { byte_offset: 2, line: 1, column: 3 }, 94))",
        "Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 91))",
        "Err(InvalidEscape(Position { byte_offset: 2, line: 1, column: 3 }, 113))",
        "Err(InvalidPattern(2))",
        "Err(InvalidPattern(1))",
    ]
    .join("\n")
        + "\n";
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_absolute_anchors_are_zero_width_and_keep_original_coordinates() {
    let project = Project::new("regex-absolute-anchors");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    exact := regex:compile("^[ä😀]x$",12)?
    print(regex:find(exact,"😀x",0,5,50))
    print(regex:find(exact,"😀x",4,5,50))
    print(regex:find(exact,"äx\n",0,4,50))
    print(regex:is_match(exact,"äx",0,3,50))
    front := regex:compile("^",1)?
    print(regex:find(front,"ä",0,2,3))
    print(regex:find(front,"ä",0,2,2))
    print(regex:find(front,"ä",2,2,10))
    end := regex:compile("$",1)?
    print(regex:find(end,"ä\n",0,3,7))
    print(regex:find(end,"ä\n",3,3,3))
    print(regex:find(end,"ä\n",3,3,2))
    print(regex:find(end,"ä",1,2,10))
    empty := regex:compile("^$",2)?
    print(regex:find(empty,"",0,0,5))
    print(regex:find(empty,"",0,0,4))
    print(regex:find(empty,"\n",0,1,10))
    middle := regex:compile("a^",2)?
    print(regex:find(middle,"a",0,1,10))
    repeated := regex:compile("^^$$",4)?
    print(regex:find(repeated,"",0,0,9))
    escaped := regex:compile("\\^\\$",4)?
    print(regex:find(escaped,"x^$",0,3,15))
    cls := regex:compile("[$\\^]",5)?
    print(regex:find(cls,"x$",0,2,20))
    return None
"#,
    );
    let expected = [
        "Ok(Some(RegexMatch { begin: 0, end: 5 }))",
        "Ok(None)",
        "Ok(None)",
        "Ok(true)",
        "Ok(Some(RegexMatch { begin: 0, end: 0 }))",
        "Err(WorkLimit(2))",
        "Ok(None)",
        "Ok(Some(RegexMatch { begin: 3, end: 3 }))",
        "Ok(Some(RegexMatch { begin: 3, end: 3 }))",
        "Err(WorkLimit(2))",
        "Err(Utf8Err(InvalidOffset(1)))",
        "Ok(Some(RegexMatch { begin: 0, end: 0 }))",
        "Err(WorkLimit(4))",
        "Ok(None)",
        "Ok(None)",
        "Ok(Some(RegexMatch { begin: 0, end: 0 }))",
        "Ok(Some(RegexMatch { begin: 1, end: 3 }))",
        "Ok(Some(RegexMatch { begin: 1, end: 2 }))",
    ]
    .join("\n")
        + "\n";
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_find_all_nonoverlap_scalar_progress_and_shared_limits() {
    let project = Project::new("regex-find-all");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    pair := regex:compile("aa",2)?
    print(regex:find_all(pair,"aaa",0,3,30,4))
    letters := regex:compile("[ä😀]",8)?
    print(regex:find_all(letters,"xä😀x",0,8,50,4))
    print(regex:find_all(letters,"xä😀x",3,8,50,4))
    print(regex:find_all(letters,"xä😀x",2,8,50,4))
    empty := regex:compile("",0)?
    print(regex:find_all(empty,"ä😀",0,6,5,3))
    print(regex:find_all(empty,"ä😀",0,6,4,3))
    print(regex:find_all(empty,"ä😀",0,6,5,2))
    print(regex:find_all(empty,"",0,0,1,1))
    print(regex:find_all(empty,"",0,0,1,0))
    single := regex:compile("a",1)?
    print(regex:find_all(single,"aa",0,2,7,2))
    print(regex:find_all(single,"aa",0,2,6,2))
    print(regex:find_all(single,"aa",0,2,5,1))
    print(regex:find_all(single,"aa",0,2,4,1))
    print(regex:find_all(single,"x",0,1,5,0))
    print(regex:find_all(single,"a",0,1,3,0))
    print(regex:find_all(single,"a",0,1,10,-1))
    print(regex:find_all(single,"a",0,1,10,4097))
    print(regex:find_all(single,"a",0,0,10,1))
    front := regex:compile("^",1)?
    print(regex:find_all(front,"ä",0,2,6,1))
    print(regex:find_all(front,"ä",2,2,10,1))
    tail := regex:compile("$",1)?
    print(regex:find_all(tail,"ä\n",0,3,7,1))
    return None
"#,
    );
    let expected = [
        "Ok([RegexMatch { begin: 0, end: 2 }])",
        "Ok([RegexMatch { begin: 1, end: 3 }, RegexMatch { begin: 3, end: 7 }])",
        "Ok([RegexMatch { begin: 3, end: 7 }])",
        "Err(Utf8Err(InvalidOffset(2)))",
        "Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 2, end: 2 }, RegexMatch { begin: 6, end: 6 }])",
        "Err(WorkLimit(4))",
        "Err(MatchLimit(2))",
        "Ok([RegexMatch { begin: 0, end: 0 }])",
        "Err(MatchLimit(0))",
        "Ok([RegexMatch { begin: 0, end: 1 }, RegexMatch { begin: 1, end: 2 }])",
        "Err(WorkLimit(6))",
        "Err(MatchLimit(1))",
        "Err(WorkLimit(4))",
        "Ok([])",
        "Err(MatchLimit(0))",
        "Err(InvalidMatchLimit(-1))",
        "Err(InvalidMatchLimit(4097))",
        "Err(TextLimit(0))",
        "Ok([RegexMatch { begin: 0, end: 0 }])",
        "Ok([])",
        "Ok([RegexMatch { begin: 3, end: 3 }])",
    ]
    .join("\n")
        + "\n";
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_flat_ordered_alternatives_and_shared_work() {
    let project = Project::new("regex-flat-alternatives");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    pets := regex:compile("cat|dog",7)?
    print(regex:find(pets,"dog",0,3,15))
    print(regex:find(pets,"dog",0,3,14))
    print(regex:find(pets,"cat",0,3,12))
    print(regex:find(pets,"cat",0,3,11))
    print(regex:find(pets,"dog cat",0,7,30))
    print(regex:is_match(pets,"bird",0,4,100))
    print(regex:find_all(pets,"catdog",0,6,28,2))
    print(regex:find_all(pets,"catdog",0,6,27,2))
    first := regex:compile("a|ab",4)?
    second := regex:compile("ab|a",4)?
    print(regex:find(first,"ab",0,2,20))
    print(regex:find(second,"ab",0,2,20))
    colors := regex:compile("[|ä]x|dog",10)?
    print(regex:find(colors,"🙂|x",0,6,100))
    print(regex:find(colors,"🙂äx",0,7,100))
    literal := regex:compile("\\|",2)?
    print(regex:find(literal,"a|b",0,3,20))
    ends := regex:compile("^|$",3)?
    print(regex:find_all(ends,"ä",0,2,11,2))
    print(regex:find_all(ends,"ä",0,2,10,2))
    print(regex:find_all(ends,"ä",0,2,11,1))
    print(regex:find_all(ends,"",0,0,6,1))
    print(regex:compile("|cat",4))
    print(regex:compile("cat|",4))
    print(regex:compile("cat||dog",8))
    return None
"#,
    );
    let expected = [
        "Ok(Some(RegexMatch { begin: 0, end: 3 }))",
        "Err(WorkLimit(14))",
        "Ok(Some(RegexMatch { begin: 0, end: 3 }))",
        "Err(WorkLimit(11))",
        "Ok(Some(RegexMatch { begin: 0, end: 3 }))",
        "Ok(false)",
        "Ok([RegexMatch { begin: 0, end: 3 }, RegexMatch { begin: 3, end: 6 }])",
        "Err(WorkLimit(27))",
        "Ok(Some(RegexMatch { begin: 0, end: 1 }))",
        "Ok(Some(RegexMatch { begin: 0, end: 2 }))",
        "Ok(Some(RegexMatch { begin: 4, end: 6 }))",
        "Ok(Some(RegexMatch { begin: 4, end: 7 }))",
        "Ok(Some(RegexMatch { begin: 1, end: 2 }))",
        "Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 2, end: 2 }])",
        "Err(WorkLimit(10))",
        "Err(MatchLimit(1))",
        "Ok([RegexMatch { begin: 0, end: 0 }])",
        "Err(UnsupportedSyntax(Position { byte_offset: 0, line: 1, column: 1 }, 124))",
        "Err(UnsupportedSyntax(Position { byte_offset: 3, line: 1, column: 4 }, 124))",
        "Err(UnsupportedSyntax(Position { byte_offset: 4, line: 1, column: 5 }, 124))",
    ]
    .join("\n")
        + "\n";
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_escape_literal_roundtrip_and_output_budget() {
    use std::fmt::Write;
    fn literal(value: &str) -> String {
        format!(
            "\"{}\"",
            value
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
                .replace('\t', "\\t")
        )
    }
    let project = Project::new("regex-literal-escape");
    let cases = [
        ("", ""),
        ("plain ä😀 é", "plain ä😀 é"),
        ("Unit [A] (large) +", r"Unit \[A\] \(large\) \+"),
        ("\\.^$|*+?[](){}", r"\\\.\^\$\|\*\+\?\[\]\(\)\{\}"),
        ("Line\nTab\tCarriage\r", r"Line\nTab\tCarriage\r"),
        ("Café-Name / 2", "Café-Name / 2"),
        ("\\n", r"\\n"),
        ("ä[中😀]", r"ä\[中😀\]"),
    ];
    let mut source = String::from(
        "import \"phos_libs\":text_regex as regex\n\ndef main() -> Result[None, regex:RegexErr]:\n",
    );
    let mut expected = String::new();
    for (index, (input, escaped)) in cases.into_iter().enumerate() {
        let cap = escaped.len();
        writeln!(
            source,
            "    e{index} := regex:escape_literal({},{cap})?",
            literal(input)
        )
        .unwrap();
        writeln!(source, "    print(e{index} == {})", literal(escaped)).unwrap();
        writeln!(source, "    p{index} := regex:compile(e{index},{cap})?").unwrap();
        let wrapped = format!("x{input}z");
        writeln!(
            source,
            "    print(regex:find(p{index},{},1,{},20000))",
            literal(&wrapped),
            wrapped.len()
        )
        .unwrap();
        writeln!(
            expected,
            "true\nOk(Some(RegexMatch {{ begin: 1, end: {} }}))",
            input.len() + 1
        )
        .unwrap();
        if cap > 0 {
            writeln!(
                source,
                "    print(regex:escape_literal({},{}))",
                literal(input),
                cap - 1
            )
            .unwrap();
            writeln!(expected, "Err(PatternLimit({}))", cap - 1).unwrap();
        }
    }
    source.push_str(
        "    print(regex:escape_literal(\"\",-1))\n    print(regex:escape_literal(\"\",4097))\n",
    );
    expected.push_str("Err(InvalidPatternLimit(-1))\nErr(InvalidPatternLimit(4097))\n");
    let max = "a".repeat(4096);
    let expanded = format!("{}.", "a".repeat(4094));
    let expanded_expected = format!("{}\\.", "a".repeat(4094));
    writeln!(
        source,
        "    print(regex:escape_literal({},4096)? == {})",
        literal(&max),
        literal(&max)
    )
    .unwrap();
    writeln!(
        source,
        "    print(regex:escape_literal({},4096)? == {})",
        literal(&expanded),
        literal(&expanded_expected)
    )
    .unwrap();
    writeln!(
        source,
        "    print(regex:escape_literal({},4095))",
        literal(&expanded)
    )
    .unwrap();
    writeln!(
        source,
        "    print(regex:escape_literal({},4096))",
        literal(&(max + "a"))
    )
    .unwrap();
    expected.push_str("true\ntrue\nErr(PatternLimit(4095))\nErr(PatternLimit(4096))\n");
    // Existing raw operator and class grammar retain their diagnostics.
    source.push_str(
        "    print(regex:compile(\"^*\",2))\n    print(regex:compile(\"[\\\\+]\",4))\n    return None\n",
    );
    expected.push_str("Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 42))\nErr(InvalidEscape(Position { byte_offset: 1, line: 1, column: 2 }, 43))\n");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_split_literal_parts_and_shared_budgets() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    p0 := regex:compile(",",1)?
    print(regex:split(p0,",ä,,b,",7,1024,4,3))
    print(regex:split(p0,",ä,,b,",7,1024,4,2))
    print(regex:split(p0,",ä,,b,",7,1024,3,3))
    p1 := regex:compile(",",1)?
    print(regex:split(p1,"Haus",4,1024,0,4))
    print(regex:split(p1,"Haus",4,1024,0,3))
    p2 := regex:compile(",",1)?
    print(regex:split(p2,"",0,1024,0,0))
    p3 := regex:compile("",0)?
    print(regex:split(p3,"ä😀",6,1024,3,6))
    print(regex:split(p3,"ä😀",6,1024,3,5))
    print(regex:split(p3,"ä😀",6,1024,2,6))
    p4 := regex:compile("",0)?
    print(regex:split(p4,"",0,1024,1,0))
    print(regex:split(p4,"",0,1024,0,0))
    p5 := regex:compile("[,:]",4)?
    print(regex:split(p5,"A:B,C",5,1024,2,3))
    print(regex:split(p5,"A:B,C",5,1024,2,2))
    print(regex:split(p5,"A:B,C",5,1024,1,3))
    p6 := regex:compile("cat|dog",7)?
    print(regex:split(p6,"cat/fox/dog",11,1024,2,5))
    print(regex:split(p6,"cat/fox/dog",11,1024,2,4))
    print(regex:split(p6,"cat/fox/dog",11,1024,1,5))
    p7 := regex:compile("\\.",2)?
    print(regex:split(p7,"a.b.c",5,1024,2,3))
    print(regex:split(p7,"a.b.c",5,1024,2,2))
    print(regex:split(p7,"a.b.c",5,1024,1,3))
    p8 := regex:compile(".",1)?
    print(regex:split(p8,"a\nb",3,1024,2,1))
    print(regex:split(p8,"a\nb",3,1024,2,0))
    print(regex:split(p8,"a\nb",3,1024,1,1))
    p9 := regex:compile("^",1)?
    print(regex:split(p9,"März",5,1024,1,5))
    print(regex:split(p9,"März",5,1024,1,4))
    print(regex:split(p9,"März",5,1024,0,5))
    p10 := regex:compile("$",1)?
    print(regex:split(p10,"März\n",6,1024,1,6))
    print(regex:split(p10,"März\n",6,1024,1,5))
    print(regex:split(p10,"März\n",6,1024,0,6))
    p11 := regex:compile("^|$",3)?
    print(regex:split(p11,"ä",2,1024,2,2))
    print(regex:split(p11,"ä",2,1024,2,1))
    print(regex:split(p11,"ä",2,1024,1,2))
    single := regex:compile("a",1)?
    print(regex:split(single,"aa",2,7,2,0))
    print(regex:split(single,"aa",2,6,2,0))
    print(regex:split(single,"a",0,10,1,1))
    print(regex:split(single,"a",1,10,1,-1))
    print(regex:split(single,"a",1,10,1,1048577))
    print(regex:split(single,"a",1,10,-1,1))
    return None
"#;
    let expected = r#"Ok(["", "ä", "", "b", ""])
Err(OutputLimit(2))
Err(MatchLimit(3))
Ok(["Haus"])
Err(OutputLimit(3))
Ok([""])
Ok(["", "ä", "😀", ""])
Err(OutputLimit(5))
Err(MatchLimit(2))
Ok(["", ""])
Err(MatchLimit(0))
Ok(["A", "B", "C"])
Err(OutputLimit(2))
Err(MatchLimit(1))
Ok(["", "/fox/", ""])
Err(OutputLimit(4))
Err(MatchLimit(1))
Ok(["a", "b", "c"])
Err(OutputLimit(2))
Err(MatchLimit(1))
Ok(["", "\n", ""])
Err(OutputLimit(0))
Err(MatchLimit(1))
Ok(["", "März"])
Err(OutputLimit(4))
Err(MatchLimit(0))
Ok(["März\n", ""])
Err(OutputLimit(5))
Err(MatchLimit(0))
Ok(["", "ä", ""])
Err(OutputLimit(1))
Err(MatchLimit(1))
Ok(["", "", ""])
Err(WorkLimit(6))
Err(TextLimit(0))
Err(InvalidOutputLimit(-1))
Err(InvalidOutputLimit(1048577))
Err(InvalidMatchLimit(-1))
"#;
    let project = Project::new("regex-split");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_split_handbook_example() {
    let (_, section) = include_str!("examples-regex.md")
        .split_once("## Begrenztes Split ohne Captures")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("regex-split-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok([\"\", \"ä\", \"\", \"b\", \"\"])\nErr(OutputLimit(2))\n",
            "{profile}"
        );
    }
}

#[test]
fn regex_replace_all_literal_reference_and_shared_budgets() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    p0 := regex:compile(",",1)?
    print(regex:replace_all_literal(p0,",ä,,b,"," / ",7,1024,4,15))
    print(regex:replace_all_literal(p0,",ä,,b,"," / ",7,1024,4,14))
    print(regex:replace_all_literal(p0,",ä,,b,"," / ",7,1024,3,15))
    p1 := regex:compile(",",1)?
    print(regex:replace_all_literal(p1,"Haus","unused",4,1024,0,4))
    print(regex:replace_all_literal(p1,"Haus","unused",4,1024,0,3))
    p2 := regex:compile(",",1)?
    print(regex:replace_all_literal(p2,"","x",0,1024,0,0))
    p3 := regex:compile("",0)?
    print(regex:replace_all_literal(p3,"ä😀","|",6,1024,3,9))
    print(regex:replace_all_literal(p3,"ä😀","|",6,1024,3,8))
    print(regex:replace_all_literal(p3,"ä😀","|",6,1024,2,9))
    p4 := regex:compile("",0)?
    print(regex:replace_all_literal(p4,"","é",0,1024,1,2))
    print(regex:replace_all_literal(p4,"","é",0,1024,1,1))
    print(regex:replace_all_literal(p4,"","é",0,1024,0,2))
    p5 := regex:compile("aa",2)?
    print(regex:replace_all_literal(p5,"aaa","X",3,1024,1,2))
    print(regex:replace_all_literal(p5,"aaa","X",3,1024,1,1))
    print(regex:replace_all_literal(p5,"aaa","X",3,1024,0,2))
    p6 := regex:compile("[,:]",4)?
    print(regex:replace_all_literal(p6,"A:B,C","🙂",5,1024,2,11))
    print(regex:replace_all_literal(p6,"A:B,C","🙂",5,1024,2,10))
    print(regex:replace_all_literal(p6,"A:B,C","🙂",5,1024,1,11))
    p7 := regex:compile("cat|dog",7)?
    print(regex:replace_all_literal(p7,"cat/fox/dog","pet",11,1024,2,11))
    print(regex:replace_all_literal(p7,"cat/fox/dog","pet",11,1024,2,10))
    print(regex:replace_all_literal(p7,"cat/fox/dog","pet",11,1024,1,11))
    p8 := regex:compile("\\.",2)?
    print(regex:replace_all_literal(p8,"a.b.c","$1\\tag",5,1024,2,15))
    print(regex:replace_all_literal(p8,"a.b.c","$1\\tag",5,1024,2,14))
    print(regex:replace_all_literal(p8,"a.b.c","$1\\tag",5,1024,1,15))
    p9 := regex:compile(".",1)?
    print(regex:replace_all_literal(p9,"a\nb","x",3,1024,2,3))
    print(regex:replace_all_literal(p9,"a\nb","x",3,1024,2,2))
    print(regex:replace_all_literal(p9,"a\nb","x",3,1024,1,3))
    p10 := regex:compile("^",1)?
    print(regex:replace_all_literal(p10,"März",">",5,1024,1,6))
    print(regex:replace_all_literal(p10,"März",">",5,1024,1,5))
    print(regex:replace_all_literal(p10,"März",">",5,1024,0,6))
    p11 := regex:compile("$",1)?
    print(regex:replace_all_literal(p11,"März\n","<",6,1024,1,7))
    print(regex:replace_all_literal(p11,"März\n","<",6,1024,1,6))
    print(regex:replace_all_literal(p11,"März\n","<",6,1024,0,7))
    p12 := regex:compile("^|$",3)?
    print(regex:replace_all_literal(p12,"ä","*",2,1024,2,4))
    print(regex:replace_all_literal(p12,"ä","*",2,1024,2,3))
    print(regex:replace_all_literal(p12,"ä","*",2,1024,1,4))
    p13 := regex:compile("aa",2)?
    print(regex:replace_all_literal(p13,"aaaa","",4,1024,2,0))
    print(regex:replace_all_literal(p13,"aaaa","",4,1024,1,0))
    single := regex:compile("a",1)?
    print(regex:replace_all_literal(single,"aa","",2,7,2,0))
    print(regex:replace_all_literal(single,"aa","",2,6,2,0))
    print(regex:replace_all_literal(single,"a","b",0,10,1,1))
    print(regex:replace_all_literal(single,"a","b",1,10,1,-1))
    print(regex:replace_all_literal(single,"a","b",1,10,1,1048577))
    print(regex:replace_all_literal(single,"a","b",1,10,-1,1))
    return None
"#;
    let expected = r#"Ok(" / ä /  / b / ")
Err(OutputLimit(14))
Err(MatchLimit(3))
Ok("Haus")
Err(OutputLimit(3))
Ok("")
Ok("|ä|😀|")
Err(OutputLimit(8))
Err(MatchLimit(2))
Ok("é")
Err(OutputLimit(1))
Err(MatchLimit(0))
Ok("Xa")
Err(OutputLimit(1))
Err(MatchLimit(0))
Ok("A🙂B🙂C")
Err(OutputLimit(10))
Err(MatchLimit(1))
Ok("pet/fox/pet")
Err(OutputLimit(10))
Err(MatchLimit(1))
Ok("a$1\\tagb$1\\tagc")
Err(OutputLimit(14))
Err(MatchLimit(1))
Ok("x\nx")
Err(OutputLimit(2))
Err(MatchLimit(1))
Ok(">März")
Err(OutputLimit(5))
Err(MatchLimit(0))
Ok("März\n<")
Err(OutputLimit(6))
Err(MatchLimit(0))
Ok("*ä*")
Err(OutputLimit(3))
Err(MatchLimit(1))
Ok("")
Err(MatchLimit(1))
Ok("")
Err(WorkLimit(6))
Err(TextLimit(0))
Err(InvalidOutputLimit(-1))
Err(InvalidOutputLimit(1048577))
Err(InvalidMatchLimit(-1))
"#;
    let project = Project::new("regex-literal-replacement");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_replace_literal_handbook_example() {
    let (_, section) = include_str!("examples-regex.md")
        .split_once("## Begrenztes literales Ersetzen")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("regex-literal-replacement-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(\"$1,$1\")\nErr(OutputLimit(4))\n",
            "{profile}"
        );
    }
}

#[test]
fn regex_negated_classes_ordinary_scalar_reference_and_limits() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    p0 := regex:compile("[^a]",4)?
    print(regex:find(p0,"aäb",0,4,1024))
    print(regex:find_all(p0,"aäb",0,4,1024,64))
    p1 := regex:compile("[^a-c]",6)?
    print(regex:find(p1,"cabö",0,5,1024))
    print(regex:find_all(p1,"cabö",0,5,1024,64))
    p2 := regex:compile("[^ä😀]",9)?
    print(regex:find(p2,"ä😀éZ",0,9,1024))
    print(regex:find_all(p2,"ä😀éZ",0,9,1024,64))
    p3 := regex:compile("[^\\^]",5)?
    print(regex:find(p3,"^x",0,2,1024))
    print(regex:find_all(p3,"^x",0,2,1024,64))
    p4 := regex:compile("[^\\n]",5)?
    print(regex:find(p4,"\nxy",0,3,1024))
    print(regex:find_all(p4,"\nxy",0,3,1024,64))
    p5 := regex:compile("[^x]",4)?
    print(regex:find(p5,"\nx",0,2,1024))
    print(regex:find_all(p5,"\nx",0,2,1024,64))
    p6 := regex:compile("[^a][b-c]",9)?
    print(regex:find(p6,"aabcZc",0,6,1024))
    print(regex:find_all(p6,"aabcZc",0,6,1024,64))
    p7 := regex:compile("[^a]|a",6)?
    print(regex:find(p7,"aβ",0,3,1024))
    print(regex:find_all(p7,"aβ",0,3,1024,64))
    p8 := regex:compile("[^.]",4)?
    print(regex:find(p8,".😀",0,5,1024))
    print(regex:find_all(p8,".😀",0,5,1024,64))
    p9 := regex:compile("^[^a]",5)?
    print(regex:find(p9,"äx",0,3,1024))
    print(regex:find_all(p9,"äx",0,3,1024,64))
    p10 := regex:compile("[^ä]",5)?
    print(regex:find(p10,"äx😀ä",2,9,1024))
    print(regex:find_all(p10,"äx😀ä",2,9,1024,64))
    p11 := regex:compile("[^a]",4)?
    print(regex:find(p11,"",0,0,1024))
    print(regex:find_all(p11,"",0,0,1024,64))
    p12 := regex:compile("[^a]",4)?
    print(regex:find(p12,"a",0,1,1024))
    print(regex:find_all(p12,"a",0,1,1024,64))
    p13 := regex:compile("[a][^b]",7)?
    print(regex:find(p13,"abac",0,4,1024))
    print(regex:find_all(p13,"abac",0,4,1024,64))
    single := regex:compile("[^a]",4)?
    print(regex:find(single,"b",0,1,7))
    print(regex:find(single,"b",0,1,6))
    interval := regex:compile("[^a-c]",6)?
    print(regex:find(interval,"d",0,1,11))
    print(regex:find(interval,"d",0,1,10))
    print(regex:compile("[^a]",3))
    print(regex:compile("[^]",3))
    print(regex:compile("[^",2))
    print(regex:compile("[^^a]",5))
    print(regex:compile("[^a-]",5))
    parts := regex:compile("[^ä]",5)?
    print(regex:split(parts,"AäZ",4,50,2,2))
    print(regex:replace_all_literal(parts,"AäZ",".",4,50,2,4))
    manual := regex:RegexPattern([1114119,97,1114114])
    print(regex:find(manual,"b",0,1,7))
    misplaced := regex:RegexPattern([1114113,1114119,1114114])
    print(regex:find(misplaced,"b",0,1,20))
    return None
"#;
    let expected = r#"Ok(Some(RegexMatch { begin: 1, end: 3 }))
Ok([RegexMatch { begin: 1, end: 3 }, RegexMatch { begin: 3, end: 4 }])
Ok(Some(RegexMatch { begin: 3, end: 5 }))
Ok([RegexMatch { begin: 3, end: 5 }])
Ok(Some(RegexMatch { begin: 6, end: 8 }))
Ok([RegexMatch { begin: 6, end: 8 }, RegexMatch { begin: 8, end: 9 }])
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok([RegexMatch { begin: 1, end: 2 }])
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok([RegexMatch { begin: 1, end: 2 }, RegexMatch { begin: 2, end: 3 }])
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok([RegexMatch { begin: 0, end: 1 }])
Ok(Some(RegexMatch { begin: 2, end: 4 }))
Ok([RegexMatch { begin: 2, end: 4 }, RegexMatch { begin: 4, end: 6 }])
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok([RegexMatch { begin: 0, end: 1 }, RegexMatch { begin: 1, end: 3 }])
Ok(Some(RegexMatch { begin: 1, end: 5 }))
Ok([RegexMatch { begin: 1, end: 5 }])
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok([RegexMatch { begin: 0, end: 2 }])
Ok(Some(RegexMatch { begin: 2, end: 3 }))
Ok([RegexMatch { begin: 2, end: 3 }, RegexMatch { begin: 3, end: 7 }])
Ok(None)
Ok([])
Ok(None)
Ok([])
Ok(Some(RegexMatch { begin: 2, end: 4 }))
Ok([RegexMatch { begin: 2, end: 4 }])
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(6))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(10))
Err(PatternLimit(3))
Err(InvalidClass(Position { byte_offset: 2, line: 1, column: 3 }))
Err(UnclosedClass(Position { byte_offset: 0, line: 1, column: 1 }))
Err(UnsupportedSyntax(Position { byte_offset: 2, line: 1, column: 3 }, 94))
Err(InvalidClass(Position { byte_offset: 3, line: 1, column: 4 }))
Ok(["", "ä", ""])
Ok(".ä.")
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(InvalidPattern(1))
"#;
    let project = Project::new("regex-negated-classes");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_negated_class_handbook_example() {
    let (_, section) = include_str!("examples-regex.md")
        .split_once("## Negierte Skalar-Zeichenklassen")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("regex-negated-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(Some(RegexMatch { begin: 2, end: 4 }))\nOk(None)\n",
            "{profile}"
        );
    }
}

#[test]
fn regex_ascii_digit_shorthand_outside_classes_and_limits() {
    // Ordinary cases independently generated with Python re.ASCII.
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    p0 := regex:compile("\\d",2)?
    print(regex:find(p0,"A5ä7١😀9",0,12,1024))
    print(regex:find_all(p0,"A5ä7١😀9",0,12,1024,64))
    p1 := regex:compile("\\d\\d",4)?
    print(regex:find(p1,"A12 ٣4 56",0,10,1024))
    print(regex:find_all(p1,"A12 ٣4 56",0,10,1024,64))
    p2 := regex:compile("ä\\d",4)?
    print(regex:find(p2,"xä7",0,4,1024))
    print(regex:find_all(p2,"xä7",0,4,1024,64))
    p3 := regex:compile("\\d|a",4)?
    print(regex:find(p3,"a5",0,2,1024))
    print(regex:find_all(p3,"a5",0,2,1024,64))
    p4 := regex:compile("^\\d$",4)?
    print(regex:find(p4,"5",0,1,1024))
    print(regex:find_all(p4,"5",0,1,1024,64))
    p5 := regex:compile("\\d[^a]",6)?
    print(regex:find(p5,"1ä2a",0,5,1024))
    print(regex:find_all(p5,"1ä2a",0,5,1024,64))
    p6 := regex:compile("[a-c]\\d",7)?
    print(regex:find(p6,"b7Zc9",0,5,1024))
    print(regex:find_all(p6,"b7Zc9",0,5,1024,64))
    p7 := regex:compile("\\d",2)?
    print(regex:find(p7,"١７",0,5,1024))
    print(regex:find_all(p7,"١７",0,5,1024,64))
    p8 := regex:compile("\\d",2)?
    print(regex:find(p8,"",0,0,1024))
    print(regex:find_all(p8,"",0,0,1024,64))
    p9 := regex:compile("\\d",2)?
    print(regex:find(p9,"ä7😀9",2,8,1024))
    print(regex:find_all(p9,"ä7😀9",2,8,1024,64))
    digit := regex:compile("\\d",2)?
    print(len(digit.atoms))
    print(regex:find(digit,"5",0,1,3))
    print(regex:find(digit,"5",0,1,2))
    print(regex:find(digit,"١7",0,3,5))
    print(regex:find(digit,"١7",0,3,4))
    print(regex:find(digit,"",0,0,3))
    print(regex:compile("\\d",1))
    print(regex:compile("ä[\\d]",6))
    print(regex:compile("ä\\b",4))
    escaped := regex:escape_literal("\\d",3)?
    literal := regex:compile(escaped,3)?
    print(regex:find(literal,"x\\d5",0,4,50))
    print(regex:find(literal,"5",0,1,50))
    print(regex:split(digit,"A2ä7Z",6,50,2,4))
    print(regex:replace_all_literal(digit,"A2ä7Z",".",6,50,2,6))
    manual := regex:RegexPattern([1114120])
    print(regex:find(manual,"5",0,1,3))
    inside := regex:RegexPattern([1114113,1114120,1114114])
    print(regex:find(inside,"5",0,1,20))
    return None
"#;
    let expected = r#"Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok([RegexMatch { begin: 1, end: 2 }, RegexMatch { begin: 4, end: 5 }, RegexMatch { begin: 11, end: 12 }])
Ok(Some(RegexMatch { begin: 1, end: 3 }))
Ok([RegexMatch { begin: 1, end: 3 }, RegexMatch { begin: 8, end: 10 }])
Ok(Some(RegexMatch { begin: 1, end: 4 }))
Ok([RegexMatch { begin: 1, end: 4 }])
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok([RegexMatch { begin: 0, end: 1 }, RegexMatch { begin: 1, end: 2 }])
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok([RegexMatch { begin: 0, end: 1 }])
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok([RegexMatch { begin: 0, end: 3 }])
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok([RegexMatch { begin: 0, end: 2 }, RegexMatch { begin: 3, end: 5 }])
Ok(None)
Ok([])
Ok(None)
Ok([])
Ok(Some(RegexMatch { begin: 2, end: 3 }))
Ok([RegexMatch { begin: 2, end: 3 }, RegexMatch { begin: 7, end: 8 }])
1
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(2))
Ok(Some(RegexMatch { begin: 2, end: 3 }))
Err(WorkLimit(4))
Ok(None)
Err(PatternLimit(1))
Ok(RegexPattern { atoms: [228, 1114113, 1114120, 1114114] })
Err(InvalidEscape(Position { byte_offset: 2, line: 1, column: 2 }, 98))
Ok(Some(RegexMatch { begin: 1, end: 3 }))
Ok(None)
Ok(["A", "ä", "Z"])
Ok("A.ä.Z")
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
"#;
    let project = Project::new("regex-ascii-digit-shorthand");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_ascii_digit_shorthand_handbook_example() {
    let (_, section) = include_str!("examples-regex.md")
        .split_once("## ASCII-Ziffern-Kurzform außerhalb von Klassen")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("regex-ascii-digit-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(Some(RegexMatch { begin: 5, end: 6 }))\nOk(None)\n",
            "{profile}"
        );
    }
}

#[test]
fn regex_ascii_word_space_shorthands_outside_classes_and_limits() {
    // Ordinary ASCII membership, UTF-8 byte coordinates, and unchanged limits.
    let source = r#"import "phos_libs":text_string as text
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    word := regex:compile("\\w",2)?
    space := regex:compile("\\s",2)?
    print(len(word.atoms),len(space.atoms))
    print(regex:find_all(word,"äA_7字!",0,9,100,8))
    print(regex:find(word,"A",0,1,3))
    print(regex:find(word,"A",0,1,2))
    print(regex:find(word,"é_",0,3,5))
    print(regex:find(word,"é_",0,3,4))
    print(regex:find(word,"",0,0,3))
    print(regex:find(word,"é",0,2,20))
    bytes List[U8] := [9,10,11,12,13,32]
    controls := text:from_utf8(bytes) || ""
    print(regex:find_all(space,controls,0,6,80,8))
    print(regex:find(space," ",0,1,3))
    print(regex:find(space," ",0,1,2))
    print(regex:find(space,"ä ",0,3,5))
    print(regex:find(space,"ä ",0,3,4))
    print(regex:find(space,"",0,0,3))
    print(regex:find(space," ",0,2,20))
    pair := regex:compile("\\w\\s",4)?
    print(regex:find_all(pair,"ÄA \tB\n",0,7,100,8))
    anchored := regex:compile("^\\w\\s$",6)?
    print(regex:find(anchored,"A ",0,2,50))
    print(regex:find(anchored,"é ",0,3,50))
    alternate := regex:compile("\\s|\\w",5)?
    print(regex:find_all(alternate,"äA :_",0,6,100,8))
    print(regex:compile("\\w",1))
    print(regex:compile("\\s",1))
    print(regex:compile("ä[\\w]",6))
    print(regex:compile("ä[\\s]",6))
    print(regex:compile("ä\\B",4))
    print(regex:compile("ä\\p",4))
    quotedword := regex:escape_literal("\\w",3)?
    literalword := regex:compile(quotedword,3)?
    print(regex:find(literalword,"x\\wA",0,4,50))
    print(regex:find(literalword,"A",0,1,50))
    quotedspace := regex:escape_literal("\\s",3)?
    literalspace := regex:compile(quotedspace,3)?
    print(regex:find(literalspace,"x\\s ",0,4,50))
    print(regex:find(literalspace," ",0,1,50))
    manualword := regex:RegexPattern([1114121])
    print(regex:find(manualword,"_",0,1,3))
    manualspace := regex:RegexPattern([1114122])
    print(regex:find(manualspace,"\t",0,1,3))
    insideword := regex:RegexPattern([1114113,1114121,1114114])
    print(regex:find(insideword,"A",0,1,20))
    insidespace := regex:RegexPattern([1114113,1114122,1114114])
    print(regex:find(insidespace," ",0,1,20))
    print(regex:split(space,"A B\tC",5,100,2,3))
    print(regex:replace_all_literal(word,"äA_7",".",5,100,3,5))
    return None
"#;
    let expected = r#"1 1
Ok([RegexMatch { begin: 2, end: 3 }, RegexMatch { begin: 3, end: 4 }, RegexMatch { begin: 4, end: 5 }])
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(2))
Ok(Some(RegexMatch { begin: 2, end: 3 }))
Err(WorkLimit(4))
Ok(None)
Ok(None)
Ok([RegexMatch { begin: 0, end: 1 }, RegexMatch { begin: 1, end: 2 }, RegexMatch { begin: 3, end: 4 }, RegexMatch { begin: 4, end: 5 }, RegexMatch { begin: 5, end: 6 }])
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(2))
Ok(Some(RegexMatch { begin: 2, end: 3 }))
Err(WorkLimit(4))
Ok(None)
Ok(None)
Ok([RegexMatch { begin: 2, end: 4 }, RegexMatch { begin: 5, end: 7 }])
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(None)
Ok([RegexMatch { begin: 2, end: 3 }, RegexMatch { begin: 3, end: 4 }, RegexMatch { begin: 5, end: 6 }])
Err(PatternLimit(1))
Err(PatternLimit(1))
Ok(RegexPattern { atoms: [228, 1114113, 1114121, 1114114] })
Ok(RegexPattern { atoms: [228, 1114113, 1114122, 1114114] })
Err(InvalidEscape(Position { byte_offset: 2, line: 1, column: 2 }, 66))
Err(InvalidEscape(Position { byte_offset: 2, line: 1, column: 2 }, 112))
Ok(Some(RegexMatch { begin: 1, end: 3 }))
Ok(None)
Ok(Some(RegexMatch { begin: 1, end: 3 }))
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(["A", "B", "C"])
Ok("ä...")
"#;
    let project = Project::new("regex-ascii-word-space-shorthands");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_ascii_word_space_shorthands_handbook_example() {
    let (_, section) = include_str!("examples-regex.md")
        .split_once("## ASCII-Wort- und Leerraum-Kurzformen außerhalb von Klassen")
        .unwrap();
    let (_, source) = section.split_once("```phos\n").unwrap();
    let (source, _) = source.split_once("```").unwrap();
    let project = Project::new("regex-ascii-word-space-handbook");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "Ok(Some(RegexMatch { begin: 2, end: 3 }))\nOk(None)\nOk(Some(RegexMatch { begin: 2, end: 3 }))\n",
            "{profile}"
        );
    }
}

#[test]
fn regex_noncapturing_groups_ordered_suffix_nested_and_global() {
    let project = Project::new("regex-noncapturing-groups");
    project.write(
        "main.phos",
        r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    prefix := regex:compile("pre(?:cat|dog)post",4096)?
    print(regex:find(prefix,"😀predogpost",0,14,1000))
    suffix := regex:compile("(?:a|ab)c",4096)?
    print(regex:find(suffix,"zabc",0,4,1000))
    longer := regex:compile("(?:ab|a)",4096)?
    shorter := regex:compile("(?:a|ab)",4096)?
    print(regex:find(longer,"ab",0,2,1000))
    print(regex:find(shorter,"ab",0,2,1000))
    sequential := regex:compile("(?:red|blue)-(?:A|B)",4096)?
    print(regex:find(sequential,"xblue-B",0,7,1000))
    nested := regex:compile("(?:tea|(?:hot|cold) water)",4096)?
    print(regex:find(nested,"cold water",0,10,2000))
    top := regex:compile("cat|(?:do|dog)g",4096)?
    print(regex:find(top,"dog",0,3,1000))
    anchored := regex:compile("^(?:cat|dog)$",4096)?
    print(regex:find(anchored,"dog",0,3,1000))
    print(regex:find(anchored,"dog",1,3,1000))
    scalar := regex:compile("(?:ä.)",4096)?
    print(regex:find(scalar,"Xä😀",0,7,1000))
    classes := regex:compile("(?:[a-c]|\\d)ä",4096)?
    print(regex:find(classes,"x😀7ä",0,8,1000))
    negated := regex:compile("(?:[^x]|x)z",4096)?
    print(regex:find(negated,"äz",0,3,1000))
    literal := regex:compile("\\(cat\\)",4096)?
    print(regex:find(literal,"x(cat)",0,6,1000))
    ends := regex:compile("(?:^|$)",4096)?
    print(regex:find_all(ends,"ä",0,2,1000,2))
    pets := regex:compile("(?:cat|dog)",4096)?
    print(regex:is_match(pets,"bird",0,4,1000))
    print(regex:find_all(pets,"cat, dog, cat",0,13,3000,3))
    print(regex:find_all(pets,"cat, dog, cat",0,13,3000,2))
    print(regex:split(pets,"cat, dog, cat",13,3000,3,4))
    print(regex:replace_all_literal(pets,"cat, dog, cat","X",13,3000,3,7))
    print(regex:replace_all_literal(pets,"cat, dog, cat","X",13,3000,3,6))
    print(regex:find(pets,"cat",0,3,1))
    return None
"#,
    );
    let expected = [
        "Ok(Some(RegexMatch { begin: 4, end: 14 }))",
        "Ok(Some(RegexMatch { begin: 1, end: 4 }))",
        "Ok(Some(RegexMatch { begin: 0, end: 2 }))",
        "Ok(Some(RegexMatch { begin: 0, end: 1 }))",
        "Ok(Some(RegexMatch { begin: 1, end: 7 }))",
        "Ok(Some(RegexMatch { begin: 0, end: 10 }))",
        "Ok(Some(RegexMatch { begin: 0, end: 3 }))",
        "Ok(Some(RegexMatch { begin: 0, end: 3 }))",
        "Ok(None)",
        "Ok(Some(RegexMatch { begin: 1, end: 7 }))",
        "Ok(Some(RegexMatch { begin: 5, end: 8 }))",
        "Ok(Some(RegexMatch { begin: 0, end: 3 }))",
        "Ok(Some(RegexMatch { begin: 1, end: 6 }))",
        "Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 2, end: 2 }])",
        "Ok(false)",
        "Ok([RegexMatch { begin: 0, end: 3 }, RegexMatch { begin: 5, end: 8 }, RegexMatch { begin: 10, end: 13 }])",
        "Err(MatchLimit(2))",
        "Ok([\"\", \", \", \", \", \"\"])",
        "Ok(\"X, X, X\")",
        "Err(OutputLimit(6))",
        "Err(WorkLimit(1))",
    ]
    .join("\n") + "\n";
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_ascii_complement_shorthands_in_flat_and_grouped_search() {
    let source = r#"import "phos_libs":text_string as text
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    nondigit := regex:compile("\\D",2)?
    nonword := regex:compile("\\W",2)?
    nonspace := regex:compile("\\S",2)?
    print(len(nondigit.atoms),len(nonword.atoms),len(nonspace.atoms))
    print(regex:find(nondigit,"a",0,1,3))
    print(regex:find(nondigit,"a",0,1,2))
    print(regex:find(nonword,"é",0,2,3))
    print(regex:find(nonword,"é",0,2,2))
    print(regex:find(nonspace,"x",0,1,3))
    print(regex:find(nonspace,"x",0,1,2))
    print(regex:find(nondigit,"7ä",0,3,5))
    print(regex:find(nondigit,"7ä",0,3,4))
    print(regex:find(nondigit,"٣",0,2,20))
    print(regex:find(nondigit,"79",0,2,20))
    print(regex:find(nonword,"A_9😀",0,7,30))
    print(regex:find(nonword,"A_9",0,3,30))
    bytes List[U8] := [9,10,11,12,13,32]
    controls := text:from_utf8(bytes) || ""
    print(regex:find_all(nonspace,controls,0,6,80,2))
    print(regex:find(nonspace," ",0,2,20))
    print(regex:find(nondigit,"",0,0,3))
    print(regex:find(nonword,"",0,0,3))
    print(regex:find(nonspace,"",0,0,3))
    pair_digit := regex:compile("\\D\\d",4)?
    pair_word := regex:compile("\\W\\w",4)?
    pair_space := regex:compile("\\S\\s",4)?
    print(regex:find(pair_digit,"A1",0,2,40))
    print(regex:find(pair_word,"éA",0,3,40))
    print(regex:find(pair_space,"a ",0,2,40))
    grouped := regex:compile("(?:\\D|\\d)\\W\\S",16)?
    print(regex:find(grouped,"7🙂ä",0,7,1000))
    sequential := regex:compile("(?:\\W|_)(?:\\S|\\s)",24)?
    print(regex:find(sequential,"é\t",0,3,1000))
    grouped_digit := regex:compile("(?:\\D)",6)?
    print(regex:split(nondigit,"1ä2B3",6,100,2,3))
    print(regex:split(grouped_digit,"1ä2B3",6,1000,2,3))
    print(regex:replace_all_literal(grouped_digit,"1ä2B3","X",6,1000,2,5))
    print(regex:replace_all_literal(grouped_digit,"1ä2B3","X",6,1000,2,4))
    quoted := regex:escape_literal("\\D\\W\\S",9)?
    literal := regex:compile(quoted,9)?
    print(regex:find(literal,"x\\D\\W\\Sy",0,8,50))
    print(regex:find(literal,"DWS",0,3,50))
    return None
"#;
    let expected = r#"1 1 1
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(2))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Err(WorkLimit(2))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(2))
Ok(Some(RegexMatch { begin: 1, end: 3 }))
Err(WorkLimit(4))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(None)
Ok(Some(RegexMatch { begin: 3, end: 7 }))
Ok(None)
Ok([RegexMatch { begin: 2, end: 3 }])
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(None)
Ok(None)
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 7 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(["1", "2", "3"])
Ok(["1", "2", "3"])
Ok("1X2X3")
Err(OutputLimit(4))
Ok(Some(RegexMatch { begin: 1, end: 7 }))
Ok(None)
"#;
    let project = Project::new("regex-complement-shorthands");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_greedy_optional_atom_class_and_noncapturing_group() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    color := regex:compile("colou?r",4096)?
    print(regex:find_all(color,"color colour",0,12,1000,2))
    suffix := regex:compile("a?ab",4096)?
    print(regex:find(suffix,"ab",0,2,1000))
    greedy := regex:compile("a?a",4096)?
    print(regex:find(greedy,"aa",0,2,1000))
    group := regex:compile("(?:cat|dog)? nap",4096)?
    print(regex:find_all(group,"😀 nap dog nap",0,16,2000,2))
    branch := regex:compile("(?:a|ab)?c",4096)?
    print(regex:find(branch,"zabc",0,4,1000))
    sequential := regex:compile("(?:red|blue)?-(?:A|B)?",4096)?
    print(regex:find(sequential,"-B blue-A",0,9,2000))
    nested := regex:compile("(?:tea|(?:hot|cold) water)? break",4096)?
    print(regex:find(nested,"cold water break",0,16,2000))
    print(regex:find(nested," break",0,6,2000))
    cls := regex:compile("[ä😀]?x",4096)?
    print(regex:find_all(cls,"😀x x",0,7,1000,2))
    neg := regex:compile("[^x]?x",4096)?
    print(regex:find(neg,"äx",0,3,1000))
    print(regex:find(neg,"x",0,1,1000))
    dot := regex:compile(".?x",4096)?
    print(regex:find(dot,"x",0,1,1000))
    print(regex:find(dot,"äx",0,3,1000))
    digits := regex:compile("\\D?\\d",4096)?
    print(regex:find(digits,"7 ä7",0,5,1000))
    word := regex:compile("\\w?\\W",4096)?
    print(regex:find(word,"! A!",0,4,1000))
    anchor := regex:compile("(?:^)?a",4096)?
    print(regex:find(anchor,"ba",0,2,1000))
    empty := regex:compile("a?",4096)?
    print(regex:find_all(empty,"ä",0,2,1000,2))
    end := regex:compile("^a?$",4096)?
    print(regex:find(end,"",0,0,1000))
    quoted := regex:escape_literal("?",2)?
    literal := regex:compile(quoted,2)?
    print(regex:find(literal,"x?y",0,3,20))
    print(regex:split(color,"color colour",12,1000,2,1))
    print(regex:replace_all_literal(color,"color colour","X",12,1000,2,3))
    print(regex:replace_all_literal(color,"color colour","X",12,1000,2,2))
    print(regex:find_all(color,"color colour",0,12,1000,1))
    print(regex:find(color,"color",0,5,1))
    return None
"#;
    let expected = r#"Ok([RegexMatch { begin: 0, end: 5 }, RegexMatch { begin: 6, end: 12 }])
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok([RegexMatch { begin: 4, end: 8 }, RegexMatch { begin: 9, end: 16 }])
Ok(Some(RegexMatch { begin: 1, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 16 }))
Ok(Some(RegexMatch { begin: 0, end: 6 }))
Ok([RegexMatch { begin: 0, end: 5 }, RegexMatch { begin: 6, end: 7 }])
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 2, end: 2 }])
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok(["", " ", ""])
Ok("X X")
Err(OutputLimit(2))
Err(MatchLimit(1))
Err(WorkLimit(1))
"#;
    let project = Project::new("regex-greedy-optional");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_lazy_optional_atom_class_and_noncapturing_group() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    run := regex:compile("a??",3)?
    print(run)
    print(regex:find(run,"",0,0,20))
    print(regex:find(run,"",0,0,19))
    print(regex:find(run,"a",0,1,1000))
    print(regex:find(run,"ä",2,2,1000))
    suffix := regex:compile("a??a",4)?
    print(regex:find(suffix,"aa",0,2,1000))
    color := regex:compile("colou??r",4096)?
    print(regex:find_all(color,"color colour",0,12,1000,2))
    cls := regex:compile("[ä😀]??x",4096)?
    print(regex:find(cls,"😀x",0,5,1000))
    print(regex:find(cls,"x",0,1,1000))
    digits := regex:compile("\\d??Z",4096)?
    print(regex:find(digits,"Ä 7Z",0,5,1000))
    dot := regex:compile(".??x",4096)?
    print(regex:find(dot,"äx",0,3,1000))
    group := regex:compile("(?:a|ab)??c",4096)?
    print(regex:find(group,"abc",0,3,1000))
    print(regex:find(group,"c",0,1,1000))
    nested := regex:compile("(?:(?:a??)b)??c",4096)?
    print(regex:find(nested,"bc",0,2,1000))
    print(regex:find(nested,"abc",0,3,1000))
    anchors := regex:compile("(?:^|$)??a",4096)?
    print(regex:find(anchors,"ba",0,2,1000))
    mixed := regex:compile("a??b+?",4096)?
    print(regex:find(mixed,"abb",0,3,1000))
    print(regex:find_all(run,"aä",0,3,1000,3))
    print(regex:split(run,"aä",3,1000,3,3))
    print(regex:replace_all_literal(run,"aä","X",3,1000,3,6))
    print(regex:replace_all_literal(run,"aä","X",3,1000,3,5))
    manual := regex:RegexPattern([97,1114133])
    print(regex:find(manual,"aa",0,2,1000))
    invalid := regex:RegexPattern([1114133])
    print(regex:find(invalid,"a",0,1,1000))
    print(regex:compile("^??",3))
    print(regex:compile("a???",4))
    print(regex:compile("a??",2))
    return None
"#;
    let expected = r#"RegexPattern { atoms: [97, 1114133] }
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Err(WorkLimit(19))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 2, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok([RegexMatch { begin: 0, end: 5 }, RegexMatch { begin: 6, end: 12 }])
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 3, end: 5 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 1, end: 1 }, RegexMatch { begin: 3, end: 3 }])
Ok(["", "a", "ä", ""])
Ok("XaXäX")
Err(OutputLimit(5))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Err(InvalidPattern(0))
Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 63))
Err(UnsupportedSyntax(Position { byte_offset: 3, line: 1, column: 4 }, 63))
Err(PatternLimit(2))
"#;
    let project = Project::new("regex-lazy-optional");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_counted_consuming_atoms() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    exact := regex:compile("ä{2}",4096)?
    print(exact)
    print(regex:find(exact,"zäää",0,7,1000))
    print(regex:find(exact,"ä",0,2,1000))
    ranged := regex:compile("a{1,3}",4096)?
    print(regex:find(ranged,"aaaa",0,4,1000))
    lazy := regex:compile("a{1,3}?",4096)?
    print(regex:find(lazy,"aaaa",0,4,1000))
    print(regex:find(lazy,"",0,0,1000))
    suffix := regex:compile("a{1,3}?b",4096)?
    print(regex:find(suffix,"aab",0,3,1000))
    greedy_suffix := regex:compile("a{1,3}ab",4096)?
    print(regex:find(greedy_suffix,"aaab",0,4,1000))
    open_count := regex:compile("[ä😀]{2,}",4096)?
    print(regex:find(open_count,"zä😀ä",0,9,1000))
    open_lazy := regex:compile("[ä😀]{1,}?",4096)?
    print(regex:find(open_lazy,"ä😀",0,6,1000))
    digits := regex:compile("\\d{2}",4096)?
    print(regex:find(digits,"Ä 12",0,5,1000))
    dot := regex:compile(".{1,2}",4096)?
    print(regex:find(dot,"😀x!",0,6,1000))
    neg := regex:compile("[^x]{2}",4096)?
    print(regex:find(neg,"äbx",0,4,1000))
    branch := regex:compile("(?:a?|b){0}",4096)
    print(branch)
    alt := regex:compile("(?:a{2}|b{2})c",4096)?
    print(regex:find(alt,"bbc",0,3,1000))
    seq := regex:compile("a{1,2}a{2}",4096)?
    print(regex:find(seq,"aaaa",0,4,1000))
    zero := regex:compile("a{0}",4096)?
    print(regex:find(zero,"a",0,1,1000))
    zero_range := regex:compile("a{0,0}?",4096)?
    print(regex:find(zero_range,"a",0,1,1000))
    zero_open := regex:compile("a{0,}?",4096)?
    print(regex:find(zero_open,"a",0,1,1000))
    print(regex:find_all(zero,"aä",0,3,1000,3))
    print(regex:split(zero,"aä",3,1000,3,3))
    print(regex:replace_all_literal(zero,"aä","X",3,1000,3,6))
    print(regex:replace_all_literal(zero,"aä","X",3,1000,3,5))
    manual := regex:RegexPattern([97,1114134,1115002,1115002])
    print(regex:find(manual,"aa",0,2,1000))
    malformed := regex:RegexPattern([97,1114134,1115002,1115001])
    print(regex:find(malformed,"aa",0,2,1000))
    missing := regex:RegexPattern([97,1114134,1115002])
    print(regex:find(missing,"aa",0,2,1000))
    metadata_only := regex:RegexPattern([1115002])
    print(regex:find(metadata_only,"a",0,1,1000))
    print(regex:compile("a{2,1}",4096))
    print(regex:compile("a{,2}",4096))
    print(regex:compile("a{2",4096))
    print(regex:compile("a{1001}",4096))
    print(regex:compile("a{2}?",3))
    print(regex:compile("a{2}+",4096))
    print(regex:compile("^{2}",4096))
    quoted := regex:compile("\\{",4096)?
    print(regex:find(quoted,"a{b",0,3,1000))
    print(regex:find(exact,"ää",0,4,1))
    return None
"#;
    let expected = r#"RegexPattern { atoms: [228, 1114134, 1115002, 1115002] }
Ok(Some(RegexMatch { begin: 1, end: 5 }))
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 1, end: 9 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 3, end: 5 }))
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Err(UnsupportedSyntax(Position { byte_offset: 8, line: 1, column: 9 }, 123))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 1, end: 1 }, RegexMatch { begin: 3, end: 3 }])
Ok(["", "a", "ä", ""])
Ok("XaXäX")
Err(OutputLimit(5))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Err(InvalidPattern(3))
Err(InvalidPattern(3))
Err(InvalidPattern(0))
Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 123))
Err(UnsupportedSyntax(Position { byte_offset: 2, line: 1, column: 3 }, 44))
Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 123))
Err(UnsupportedSyntax(Position { byte_offset: 5, line: 1, column: 6 }, 49))
Err(PatternLimit(3))
Err(UnsupportedSyntax(Position { byte_offset: 4, line: 1, column: 5 }, 43))
Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 123))
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Err(WorkLimit(1))
"#;
    let project = Project::new("regex-counted");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_scoped_dot_all() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    ordinary := regex:compile(".",4096)?
    print(regex:find(ordinary,"\nä",0,3,1000))
    flag := regex:compile("(?s:.)",4096)?
    print(flag)
    print(regex:find(flag,"\nä",0,3,1000))
    print(regex:find(flag,"😀",0,4,1000))
    both := regex:compile("(?s:..)",4096)?
    print(regex:find(both,"\n😀",0,5,1000))
    nested := regex:compile("(?s:.(?-s:.).)",4096)?
    print(regex:find(nested,"\nA\n",0,3,1000))
    print(regex:find(nested,"\n\nA",0,3,1000))
    outer := regex:compile("(?s:.(?-s:.)).",4096)?
    print(regex:find(outer,"\nAB",0,3,1000))
    print(regex:find(outer,"\nA\n",0,3,1000))
    sibling := regex:compile("(?s:.)(?:.)",4096)?
    print(regex:find(sibling,"\n\n",0,2,1000))
    print(regex:find(sibling,"\nA",0,2,1000))
    restored := regex:compile("(?s:(?-s:.)(?:.))",4096)?
    print(regex:find(restored,"A\n",0,2,1000))
    inherited := regex:compile("(?s:(?:.))",4096)?
    print(regex:find(inherited,"\n",0,1,1000))
    reenable := regex:compile("(?s:(?-s:(?s:.)))",4096)?
    print(regex:find(reenable,"\n",0,1,1000))
    disabled := regex:compile("(?-s:.)",4096)?
    print(regex:find(disabled,"\n",0,1,1000))
    cls := regex:compile("(?s:[.])",4096)?
    print(regex:find(cls,"\n.",0,2,1000))
    quoted := regex:compile("(?s:\\.)",4096)?
    print(regex:find(quoted,"\n.",0,2,1000))
    anchor := regex:compile("(?s:^.$)",4096)?
    print(regex:find(anchor,"\n",0,1,1000))
    absolute := regex:compile("(?s:^a$)",4096)?
    print(regex:find(absolute,"a\n",0,2,1000))
    greedy := regex:compile("(?s:.+)",4096)?
    print(regex:find(greedy,"\n😀x",0,6,1000))
    lazy := regex:compile("(?s:.+?)",4096)?
    print(regex:find(lazy,"\n😀x",0,6,1000))
    suffix := regex:compile("(?s:.*?x)",4096)?
    print(regex:find(suffix,"\n😀x",0,6,1000))
    optional := regex:compile("(?s:.??x)",4096)?
    print(regex:find(optional,"\nx",0,2,1000))
    counted := regex:compile("(?s:.{2})",4096)?
    print(regex:find(counted,"\n😀x",0,6,1000))
    counted_lazy := regex:compile("(?s:.{1,2}?)",4096)?
    print(regex:find(counted_lazy,"\n😀x",0,6,1000))
    repeated := regex:compile("(?s:.)+",4096)?
    print(regex:find(repeated,"\n😀",0,5,1000))
    manual := regex:RegexPattern([1114140])
    print(regex:find(manual,"\n",0,1,3))
    print(regex:find(manual,"\n",0,1,2))
    print(regex:find(manual,"",0,0,3))
    invalid := regex:RegexPattern([1114113,1114140,1114114])
    print(regex:find(invalid,"\n",0,1,1000))
    print(regex:compile("(?s)",4096))
    print(regex:compile("(?i:.)",4096))
    print(regex:compile("(?-m:.)",4096))
    print(regex:compile("(?s:.)",5))
    return None
"#;
    let expected = r#"Ok(Some(RegexMatch { begin: 1, end: 3 }))
RegexPattern { atoms: [1114123, 1114140, 1114124] }
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(None)
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(None)
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 6 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 6 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(2))
Ok(None)
Err(InvalidPattern(1))
Err(UnsupportedSyntax(Position { byte_offset: 0, line: 1, column: 1 }, 40))
Err(UnsupportedSyntax(Position { byte_offset: 0, line: 1, column: 1 }, 40))
Err(UnsupportedSyntax(Position { byte_offset: 0, line: 1, column: 1 }, 40))
Err(PatternLimit(5))
"#;
    let project = Project::new("regex-scoped-dot-all");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_counted_positive_groups() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    exact := regex:compile("(?:ab){2}",4096)?
    print(exact)
    print(regex:find(exact,"zabab",0,5,2000))
    print(regex:find(exact,"ab",0,2,2000))
    ranged := regex:compile("(?:ab|cd){1,2}",4096)?
    print(regex:find(ranged,"abcdab",0,6,2000))
    lazy := regex:compile("(?:ab|cd){1,2}?",4096)?
    print(regex:find(lazy,"abcdab",0,6,2000))
    suffix := regex:compile("(?:ab|cd){1,2}?x",4096)?
    print(regex:find(suffix,"abcdx",0,5,2000))
    open_count := regex:compile("(?:äb){1,}",4096)?
    print(regex:find(open_count,"zäbäb",0,7,2000))
    open_lazy := regex:compile("(?:äb){1,}?",4096)?
    print(regex:find(open_lazy,"äbäb",0,6,2000))
    zero := regex:compile("(?:ab){0}",4096)?
    print(regex:find(zero,"ab",0,2,2000))
    zero_open := regex:compile("(?:ab){0,}?",4096)?
    print(regex:find(zero_open,"ab",0,2,2000))
    nested := regex:compile("(?:(?:ab){1,2}c){2}",4096)?
    print(regex:find(nested,"abcababc",0,8,4000))
    mixed := regex:compile("(?:a{1,2}b){2}",4096)?
    print(regex:find(mixed,"aabab",0,5,4000))
    alternative := regex:compile("(?:a|aa){2}b",4096)?
    print(regex:find(alternative,"aaab",0,4,4000))
    nested_repeat := regex:compile("(?:(?:ab)+c){2}",4096)?
    print(regex:find(nested_repeat,"ababcabc",0,8,4000))
    nested_lazy := regex:compile("(?:(?:ab){1,2}?c){2}",4096)?
    print(regex:find(nested_lazy,"abcababc",0,8,4000))
    scoped := regex:compile("(?s:.){2}",4096)?
    print(regex:find(scoped,"\n😀x",0,6,2000))
    print(regex:find_all(zero,"aä",0,3,2000,3))
    print(regex:split(zero,"aä",3,2000,3,3))
    print(regex:replace_all_literal(zero,"aä","X",3,2000,3,6))
    print(regex:replace_all_literal(zero,"aä","X",3,2000,3,5))
    manual := regex:RegexPattern([1114123,97,1114124,1114141,1115002,1115002])
    print(regex:find(manual,"aa",0,2,2000))
    nullable := regex:RegexPattern([1114123,97,1114128,1114124,1114141,1115001,1115001])
    print(regex:find(nullable,"a",0,1,2000))
    wrong := regex:RegexPattern([97,1114141,1115001,1115001])
    print(regex:find(wrong,"a",0,1,2000))
    print(regex:compile("(?:a?){2}",4096))
    print(regex:find(exact,"ab",0,2,1))
    return None
"#;
    let expected = r#"RegexPattern { atoms: [1114123, 97, 98, 1114124, 1114141, 1115002, 1115002] }
Ok(Some(RegexMatch { begin: 1, end: 5 }))
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok(Some(RegexMatch { begin: 1, end: 7 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 0, end: 8 }))
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 8 }))
Ok(Some(RegexMatch { begin: 0, end: 8 }))
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 1, end: 1 }, RegexMatch { begin: 3, end: 3 }])
Ok(["", "a", "ä", ""])
Ok("XaXäX")
Err(OutputLimit(5))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Err(InvalidPattern(4))
Err(InvalidPattern(1))
Err(UnsupportedSyntax(Position { byte_offset: 6, line: 1, column: 7 }, 123))
Err(WorkLimit(1))
"#;
    let project = Project::new("regex-counted-positive-groups");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_group_repeats_positive_progress() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    plus := regex:compile("(?:ab|cd)+",4096)?
    print(plus)
    print(regex:find(plus,"zabcdab",0,7,1000))
    print(regex:find(plus,"z",0,1,1000))
    star := regex:compile("(?:ab|cd)*",4096)?
    print(regex:find(star,"abcdx",0,5,1000))
    print(regex:find(star,"x",0,1,1000))
    lazy_plus := regex:compile("(?:ab|cd)+?",4096)?
    print(regex:find(lazy_plus,"abcdab",0,6,1000))
    lazy_star := regex:compile("(?:ab|cd)*?",4096)?
    print(regex:find(lazy_star,"abcdab",0,6,1000))
    suffix := regex:compile("(?:ab|cd)*?x",4096)?
    print(regex:find(suffix,"abcdx",0,5,1000))
    nested := regex:compile("(?:(?:ä|😀)b)+",4096)?
    print(regex:find(nested,"zäb😀b",0,9,1000))
    optional := regex:compile("(?:a?b)+",4096)?
    print(regex:find(optional,"abb",0,3,1000))
    counted := regex:compile("(?:a{0,2}b)+",4096)?
    print(regex:find(counted,"aabb",0,4,1000))
    counted_positive := regex:compile("(?:a{1,2})+",4096)?
    print(regex:find(counted_positive,"aaa",0,3,1000))
    nested_repeat := regex:compile("(?:(?:ab)+c)+",4096)?
    print(regex:find(nested_repeat,"ababcabc",0,8,1000))
    anchors := regex:compile("(?:^a|b)+",4096)?
    print(regex:find(anchors,"ab",0,2,1000))
    print(regex:find_all(lazy_star,"aä",0,3,1000,3))
    print(regex:split(lazy_star,"aä",3,1000,3,3))
    print(regex:replace_all_literal(lazy_star,"aä","X",3,1000,3,6))
    print(regex:replace_all_literal(lazy_star,"aä","X",3,1000,3,5))
    manual := regex:RegexPattern([1114123,97,1114124,1114136])
    print(regex:find(manual,"aa",0,2,1000))
    nullable := regex:RegexPattern([1114123,97,1114128,1114124,1114136])
    print(regex:find(nullable,"a",0,1,1000))
    wrong := regex:RegexPattern([97,1114136])
    print(regex:find(wrong,"a",0,1,1000))
    print(regex:compile("(?:a?)+",4096))
    print(regex:compile("(?:a|b?)*",4096))
    print(regex:compile("(?:^|$)+?",4096))
    print(regex:compile("(?:a{0})*",4096))
    print(regex:compile("(?:a?){2}",4096))
    print(regex:find(plus,"ab",0,2,1))
    return None
"#;
    let expected = r#"RegexPattern { atoms: [1114123, 97, 98, 1114118, 99, 100, 1114124, 1114136] }
Ok(Some(RegexMatch { begin: 1, end: 7 }))
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok(Some(RegexMatch { begin: 1, end: 9 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 8 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 1, end: 1 }, RegexMatch { begin: 3, end: 3 }])
Ok(["", "a", "ä", ""])
Ok("XaXäX")
Err(OutputLimit(5))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Err(InvalidPattern(4))
Err(InvalidPattern(1))
Err(UnsupportedSyntax(Position { byte_offset: 6, line: 1, column: 7 }, 43))
Err(UnsupportedSyntax(Position { byte_offset: 8, line: 1, column: 9 }, 42))
Err(UnsupportedSyntax(Position { byte_offset: 7, line: 1, column: 8 }, 43))
Err(UnsupportedSyntax(Position { byte_offset: 8, line: 1, column: 9 }, 42))
Err(UnsupportedSyntax(Position { byte_offset: 6, line: 1, column: 7 }, 123))
Err(WorkLimit(1))
"#;
    let project = Project::new("regex-positive-group-repeat");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_greedy_plus_consuming_atoms() {
    let source = r#"import "phos_libs":text_string as text
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    run := regex:compile("a+",2)?
    print(run)
    print(regex:find(run,"baaa!",0,5,1000))
    print(regex:find(run,"",0,0,1000))
    print(regex:find(run,"a",1,1,1000))
    print(regex:find(run,"a",0,1,23))
    print(regex:find(run,"a",0,1,22))
    long := text:repeat("a",96) || ""
    print(regex:find(run,long,0,96,10000))
    suffix := regex:compile("a+ab",4)?
    print(regex:find(suffix,"aaab",0,4,1000))
    cls := regex:compile("[ä😀]+x",10)?
    print(regex:find(cls,"zä😀äx",0,10,1000))
    neg := regex:compile("[^x]+x",6)?
    print(regex:find(neg,"äbx",0,4,1000))
    dot := regex:compile(".+x",3)?
    print(regex:find(dot,"ä😀x",0,7,1000))
    word := regex:compile("\\w+",3)?
    print(regex:find(word,"Ä Room7",0,8,1000))
    branch := regex:compile("(?:red+|blue)-A",15)?
    print(regex:find(branch,"redd-A",0,6,1000))
    anchored := regex:compile("^a+$",4)?
    print(regex:find(anchored,"aa",0,2,1000))
    print(regex:find(anchored,"",0,0,1000))
    digits := regex:compile("\\d+",3)?
    print(regex:find_all(digits,"Room 12, 3",0,10,1000,2))
    print(regex:find_all(digits,"Room 12, 3",0,10,1000,1))
    print(regex:split(digits,"Room 12, 3",10,1000,2,7))
    print(regex:replace_all_literal(digits,"Room 12, 3","X",10,1000,2,9))
    print(regex:compile("^+",2))
    print(regex:compile("(?:a?)+",7))
    print(regex:compile("a+??",4))
    print(regex:compile("a++",3))
    quoted := regex:compile("\\+",2)?
    print(regex:find(quoted,"a+b",0,3,20))
    literal_class := regex:compile("[+]",3)?
    print(regex:find(literal_class,"a+b",0,3,30))
    manual := regex:RegexPattern([97,1114129])
    print(regex:find(manual,"aa",0,2,1000))
    invalid := regex:RegexPattern([1114129])
    print(regex:find(invalid,"a",0,1,1000))
    return None
"#;
    let expected = r#"RegexPattern { atoms: [97, 1114129] }
Ok(Some(RegexMatch { begin: 1, end: 4 }))
Ok(None)
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(22))
Ok(Some(RegexMatch { begin: 0, end: 96 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 1, end: 10 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 7 }))
Ok(Some(RegexMatch { begin: 3, end: 8 }))
Ok(Some(RegexMatch { begin: 0, end: 6 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(None)
Ok([RegexMatch { begin: 5, end: 7 }, RegexMatch { begin: 9, end: 10 }])
Err(MatchLimit(1))
Ok(["Room ", ", ", ""])
Ok("Room X, X")
Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 43))
Err(UnsupportedSyntax(Position { byte_offset: 6, line: 1, column: 7 }, 43))
Err(UnsupportedSyntax(Position { byte_offset: 3, line: 1, column: 4 }, 63))
Err(UnsupportedSyntax(Position { byte_offset: 2, line: 1, column: 3 }, 43))
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Err(InvalidPattern(0))
"#;
    let project = Project::new("regex-greedy-plus");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_lazy_plus_consuming_atoms() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    run := regex:compile("ä+?",4)?
    print(run)
    print(regex:find(run,"zää",0,5,1000))
    print(regex:find(run,"zää",3,5,1000))
    print(regex:find(run,"",0,0,1000))
    print(regex:find_all(run,"ää",0,4,1000,2))
    suffix := regex:compile("[ab]+?b",7)?
    print(regex:find(suffix,"aabb",0,4,1000))
    dot := regex:compile(".+?",3)?
    print(regex:find(dot,"😀x",0,5,1000))
    digits := regex:compile("\\d+?",4)?
    print(regex:find(digits,"Room 12",0,7,1000))
    print(regex:split(digits,"12",2,1000,2,0))
    print(regex:replace_all_literal(digits,"12","X",2,1000,2,2))
    branch := regex:compile("(?:a+?|ab)",10)?
    print(regex:find(branch,"ab",0,2,1000))
    anchored := regex:compile("^a+?$",5)?
    print(regex:find(anchored,"aa",0,2,1000))
    manual := regex:RegexPattern([97,1114131])
    print(regex:find(manual,"aa",0,2,1000))
    invalid := regex:RegexPattern([1114131])
    print(regex:find(invalid,"a",0,1,1000))
    print(regex:compile("^+?",3))
    print(regex:compile("(?:a?)+?",8))
    print(regex:compile("a???",4))
    print(regex:compile("a*??",4))
    print(regex:compile("a+?",2))
    return None
"#;
    let expected = r#"RegexPattern { atoms: [228, 1114131] }
Ok(Some(RegexMatch { begin: 1, end: 3 }))
Ok(Some(RegexMatch { begin: 3, end: 5 }))
Ok(None)
Ok([RegexMatch { begin: 0, end: 2 }, RegexMatch { begin: 2, end: 4 }])
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 5, end: 6 }))
Ok(["", "", ""])
Ok("XX")
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(InvalidPattern(0))
Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 43))
Err(UnsupportedSyntax(Position { byte_offset: 6, line: 1, column: 7 }, 43))
Err(UnsupportedSyntax(Position { byte_offset: 3, line: 1, column: 4 }, 63))
Err(UnsupportedSyntax(Position { byte_offset: 3, line: 1, column: 4 }, 63))
Err(PatternLimit(2))
"#;
    let project = Project::new("regex-lazy-plus");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_lazy_star_consuming_atoms() {
    let source = r#"import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    run := regex:compile("a*?",3)?
    print(run)
    print(regex:find(run,"",0,0,23))
    print(regex:find(run,"",0,0,22))
    print(regex:find(run,"a",0,1,1000))
    print(regex:find(run,"ä",2,2,1000))
    suffix := regex:compile("[ab]*?b",7)?
    print(regex:find(suffix,"aabb",0,4,1000))
    print(regex:find(suffix,"b",0,1,1000))
    dot := regex:compile(".*?x",4)?
    print(regex:find(dot,"😀x",0,5,1000))
    digits := regex:compile("\\d*?Z",5)?
    print(regex:find(digits,"Ä 12Z",0,6,1000))
    branch := regex:compile("(?:a*?|ab)",10)?
    print(regex:find(branch,"ab",0,2,1000))
    anchored := regex:compile("^a*?$",5)?
    print(regex:find(anchored,"aa",0,2,1000))
    print(regex:find_all(run,"aä",0,3,1000,3))
    print(regex:split(run,"aä",3,1000,3,3))
    print(regex:replace_all_literal(run,"aä","X",3,1000,3,6))
    print(regex:replace_all_literal(run,"aä","X",3,1000,3,5))
    manual := regex:RegexPattern([97,1114132])
    print(regex:find(manual,"aa",0,2,1000))
    invalid := regex:RegexPattern([1114132])
    print(regex:find(invalid,"a",0,1,1000))
    print(regex:compile("^*?",3))
    print(regex:compile("(?:a?)*?",8))
    print(regex:compile("a*??",4))
    print(regex:compile("a???",4))
    return None
"#;
    let expected = r#"RegexPattern { atoms: [97, 1114132] }
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Err(WorkLimit(22))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 2, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 3 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 5 }))
Ok(Some(RegexMatch { begin: 3, end: 6 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 1, end: 1 }, RegexMatch { begin: 3, end: 3 }])
Ok(["", "a", "ä", ""])
Ok("XaXäX")
Err(OutputLimit(5))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Err(InvalidPattern(0))
Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 42))
Err(UnsupportedSyntax(Position { byte_offset: 6, line: 1, column: 7 }, 42))
Err(UnsupportedSyntax(Position { byte_offset: 3, line: 1, column: 4 }, 63))
Err(UnsupportedSyntax(Position { byte_offset: 3, line: 1, column: 4 }, 63))
"#;
    let project = Project::new("regex-lazy-star");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_greedy_star_consuming_atoms() {
    let source = r#"import "phos_libs":text_string as text
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    run := regex:compile("a*",2)?
    print(run)
    print(regex:find(run,"",0,0,22))
    print(regex:find(run,"",0,0,21))
    print(regex:find(run,"a",0,1,27))
    print(regex:find(run,"a",0,1,26))
    print(regex:find(run,"a",1,1,1000))
    print(regex:find(run,"baaa",0,4,1000))
    long := text:repeat("a",96) || ""
    print(regex:find(run,long,0,96,10000))
    suffix := regex:compile("a*ab",4)?
    print(regex:find(suffix,"aaab",0,4,1000))
    print(regex:find(suffix,"ab",0,2,1000))
    cls := regex:compile("[ä😀]*x",10)?
    print(regex:find(cls,"zä😀x",0,8,1000))
    print(regex:find(cls,"x",0,1,1000))
    neg := regex:compile("[^x]*x",6)?
    print(regex:find(neg,"äbx",0,4,1000))
    dot := regex:compile(".*x",3)?
    print(regex:find(dot,"ä😀x",0,7,1000))
    word := regex:compile("\\w*Z",4)?
    print(regex:find(word,"Ä RoomZ",0,8,1000))
    branch := regex:compile("(?:red*|blue)-A",15)?
    print(regex:find(branch,"redd-A",0,6,1000))
    print(regex:find(branch,"re-A",0,4,1000))
    anchored := regex:compile("^a*$",4)?
    print(regex:find(anchored,"",0,0,1000))
    print(regex:find(anchored,"aa",0,2,1000))
    print(regex:find_all(run,"aa",0,2,1000,2))
    print(regex:find_all(run,"ä",0,2,1000,2))
    print(regex:find_all(run,"aä",0,3,1000,3))
    print(regex:find_all(run,"aä",0,3,1000,2))
    print(regex:split(run,"aa",2,1000,2,0))
    print(regex:replace_all_literal(run,"aa","X",2,1000,2,2))
    print(regex:replace_all_literal(run,"aa","X",2,1000,2,1))
    print(regex:compile("^*",2))
    print(regex:compile("(?:a?)*",7))
    print(regex:compile("a*??",4))
    print(regex:compile("a**",3))
    quoted := regex:compile("\\*",2)?
    print(regex:find(quoted,"a*b",0,3,20))
    literal_class := regex:compile("[*]",3)?
    print(regex:find(literal_class,"a*b",0,3,30))
    manual := regex:RegexPattern([97,1114130])
    print(regex:find(manual,"aa",0,2,1000))
    invalid := regex:RegexPattern([1114130])
    print(regex:find(invalid,"a",0,1,1000))
    return None
"#;
    let expected = r#"RegexPattern { atoms: [97, 1114130] }
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Err(WorkLimit(21))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(26))
Ok(Some(RegexMatch { begin: 1, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 0, end: 96 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 1, end: 8 }))
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 7 }))
Ok(Some(RegexMatch { begin: 3, end: 8 }))
Ok(Some(RegexMatch { begin: 0, end: 6 }))
Ok(Some(RegexMatch { begin: 0, end: 4 }))
Ok(Some(RegexMatch { begin: 0, end: 0 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok([RegexMatch { begin: 0, end: 2 }, RegexMatch { begin: 2, end: 2 }])
Ok([RegexMatch { begin: 0, end: 0 }, RegexMatch { begin: 2, end: 2 }])
Ok([RegexMatch { begin: 0, end: 1 }, RegexMatch { begin: 1, end: 1 }, RegexMatch { begin: 3, end: 3 }])
Err(MatchLimit(2))
Ok(["", "", ""])
Ok("XX")
Err(OutputLimit(1))
Err(UnsupportedSyntax(Position { byte_offset: 1, line: 1, column: 2 }, 42))
Err(UnsupportedSyntax(Position { byte_offset: 6, line: 1, column: 7 }, 42))
Err(UnsupportedSyntax(Position { byte_offset: 3, line: 1, column: 4 }, 63))
Err(UnsupportedSyntax(Position { byte_offset: 2, line: 1, column: 3 }, 42))
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok(Some(RegexMatch { begin: 1, end: 2 }))
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Err(InvalidPattern(0))
"#;
    let project = Project::new("regex-greedy-star");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_ascii_shorthand_class_members() {
    let source = r#"import "phos_libs":text_string as text
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    digit := regex:compile("[\\d]",4)?
    print(digit)
    print(regex:find(digit,"5",0,1,7))
    print(regex:find(digit,"5",0,1,6))
    print(regex:find(digit,"ä7",0,3,11))
    print(regex:find(digit,"ä7",0,3,10))
    print(regex:find(digit,"١",0,2,30))
    print(regex:find(digit,"",0,0,20))
    double_neg := regex:compile("[^\\D]",5)?
    print(regex:find(double_neg,"٣7",0,3,30))
    union := regex:compile("[a-c\\w]",7)?
    print(union)
    print(regex:find_all(union,"ä_7",0,4,50,2))
    complement := regex:compile("[x\\D]",5)?
    print(regex:find(complement,"7ä",0,3,30))
    word := regex:compile("[^\\W]",5)?
    print(regex:find(word,"äA",0,3,30))
    nonword := regex:compile("[\\W]",4)?
    print(regex:find(nonword,"A😀",0,5,30))
    space := regex:compile("[\\s]",4)?
    nonspace := regex:compile("[\\S]",4)?
    controls List[U8] := [9,10,11,12,13,32]
    input := text:from_utf8(controls) || ""
    print(regex:find_all(space,input,0,6,100,5))
    print(regex:find_all(nonspace,input,0,6,100,1))
    print(regex:find(space," ",0,2,30))
    print(regex:find(nonspace," ",0,2,30))
    grouped := regex:compile("(?:[\\d]+)",4096)?
    print(regex:find(grouped,"Room12",0,6,1000))
    repeated := regex:compile("[\\w]*Z",4096)?
    print(regex:find(repeated,"ä-AZ",0,5,1000))
    optional := regex:compile("[\\s]?x",4096)?
    print(regex:find(optional,"ä x",0,4,1000))
    grouped_neg := regex:compile("(?:[^\\D]+)",4096)?
    print(regex:find(grouped_neg,"ä12",0,4,1000))
    print(regex:split(digit,"A2ä7Z",6,100,2,4))
    print(regex:replace_all_literal(digit,"A2ä7Z",".",6,100,2,6))
    print(regex:compile("[\\d-a]",6))
    print(regex:compile("[a-\\d]",6))
    invalid_low := regex:RegexPattern([1114113,1114115,1114120,97,1114114])
    print(regex:find(invalid_low,"a",0,1,100))
    invalid_high := regex:RegexPattern([1114113,1114115,97,1114120,1114114])
    print(regex:find(invalid_high,"a",0,1,100))
    invalid_grouped := regex:RegexPattern([1114123,1114113,1114115,97,1114120,1114114,1114124])
    print(regex:find(invalid_grouped,"a",0,1,100))
    return None
"#;
    let expected = r#"RegexPattern { atoms: [1114113, 1114120, 1114114] }
Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(6))
Ok(Some(RegexMatch { begin: 2, end: 3 }))
Err(WorkLimit(10))
Ok(None)
Ok(None)
Ok(Some(RegexMatch { begin: 2, end: 3 }))
RegexPattern { atoms: [1114113, 1114115, 97, 99, 1114121, 1114114] }
Ok([RegexMatch { begin: 2, end: 3 }, RegexMatch { begin: 3, end: 4 }])
Ok(Some(RegexMatch { begin: 1, end: 3 }))
Ok(Some(RegexMatch { begin: 2, end: 3 }))
Ok(Some(RegexMatch { begin: 1, end: 5 }))
Ok([RegexMatch { begin: 0, end: 1 }, RegexMatch { begin: 1, end: 2 }, RegexMatch { begin: 3, end: 4 }, RegexMatch { begin: 4, end: 5 }, RegexMatch { begin: 5, end: 6 }])
Ok([RegexMatch { begin: 2, end: 3 }])
Ok(None)
Ok(Some(RegexMatch { begin: 0, end: 2 }))
Ok(Some(RegexMatch { begin: 4, end: 6 }))
Ok(Some(RegexMatch { begin: 3, end: 5 }))
Ok(Some(RegexMatch { begin: 2, end: 4 }))
Ok(Some(RegexMatch { begin: 2, end: 4 }))
Ok(["A", "ä", "Z"])
Ok("A.ä.Z")
Err(InvalidClass(Position { byte_offset: 3, line: 1, column: 4 }))
Err(InvalidClass(Position { byte_offset: 2, line: 1, column: 3 }))
Err(InvalidPattern(2))
Err(InvalidPattern(3))
Err(InvalidPattern(4))
"#;
    let project = Project::new("regex-class-shorthands");
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_ordered_frontier_exact_budgets_and_retention() {
    use std::fmt::Write;
    let mut source = String::from(
        r#"import "phos_libs":text_string as text
import "phos_libs":text_regex as regex

def main() -> Result[None, regex:RegexErr]:
    star := regex:compile("a*b",3)?
    plus := regex:compile("a+b",3)?
    run := regex:compile("a+",2)?
"#,
    );
    let mut expected = String::new();
    // A row adds nine units in either miss, five in the greedy run.
    // 2364 used to exhaust all work. 21851 exhausted the old state history.
    for n in [1, 8, 16, 32, 64, 2364, 21850, 21851, 65553] {
        writeln!(source, "    row{n} := text:repeat(\"a\",{n}) || \"\"").unwrap();
        for (name, budget) in [
            ("star", 28 + 9 * n),
            ("plus", 22 + 9 * n),
            ("run", 18 + 5 * n),
        ] {
            for available in [budget, budget - 1] {
                writeln!(
                    source,
                    "    print(regex:find({name},row{n},0,{n},{available}))"
                )
                .unwrap();
            }
            if name == "run" {
                writeln!(expected, "Ok(Some(RegexMatch {{ begin: 0, end: {n} }}))").unwrap();
            } else {
                expected.push_str("Ok(None)\n");
            }
            writeln!(expected, "Err(WorkLimit({}))", budget - 1).unwrap();
        }
    }
    source.push_str(
        r#"    once := regex:compile("(?:a){1}",8)?
    print(regex:find(once,"a",0,1,77))
    print(regex:find(once,"a",0,1,76))
    print(regex:find_all(once,"a",0,1,95,1))
    print(regex:find_all(once,"a",0,1,94,1))
    print(regex:split(once,"a",1,94,1,0))
    print(regex:replace_all_literal(once,"a","",1,94,1,0))
    hard := regex:compile("^(?:(?:(?:(?:a){1,20}){1,20}){1,20}){1,20}b",64)?
    print(regex:find(hard,"aaaaaaaaaaaaaaaaaaa",0,19,3000000))
    print(regex:find(hard,"aaaaaaaaaaaaaaaaaaaa",0,20,16777216))
    earlier := regex:compile("(?:ä+z|😀|ä)",32)?
    print(regex:find(earlier,"xääz😀",1,10,4096))
    print(regex:find(earlier,"xää😀",1,9,4096))
    print(regex:find(earlier,"xää😀",2,9,0))
    print(regex:find(earlier,"xää😀",2,8,0))
    nested := regex:compile("(?:(?:ä|ää){1,2}?x){2}?",64)?
    print(regex:find(nested,"😀ääxäx",0,12,4096))
    print(regex:find(nested,"😀äx",0,7,4096))
    lazy := regex:compile("(?:ä+?|ä*)",32)?
    print(regex:find_all(lazy,"ää😀",0,8,4096,4))
    bad := regex:RegexPattern([1114123,97,1114124,1114141,1115002,1115001])
    print(regex:find(bad,"",0,0,4096))
    return None
"#,
    );
    expected.push_str(r#"Ok(Some(RegexMatch { begin: 0, end: 1 }))
Err(WorkLimit(76))
Ok([RegexMatch { begin: 0, end: 1 }])
Err(WorkLimit(94))
Err(WorkLimit(94))
Err(WorkLimit(94))
Ok(None)
Err(WorkLimit(16777216))
Ok(Some(RegexMatch { begin: 1, end: 6 }))
Ok(Some(RegexMatch { begin: 1, end: 3 }))
Err(Utf8Err(InvalidOffset(2)))
Err(TextLimit(8))
Ok(Some(RegexMatch { begin: 4, end: 12 }))
Ok(None)
Ok([RegexMatch { begin: 0, end: 2 }, RegexMatch { begin: 2, end: 4 }, RegexMatch { begin: 4, end: 4 }, RegexMatch { begin: 8, end: 8 }])
Err(InvalidPattern(5))
"#);
    let project = Project::new("regex-frontier");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn regex_handbook_escape_levels_and_original_example() {
    let docs = include_str!("examples-regex.md");
    let project = Project::new("regex-handbook-escapes");
    for (heading, expected) in [
        (
            "## Mustersyntax und Phos-Strings",
            concat!(
                "RegexPattern { atoms: [92, 46, 10, 13, 9] }\n",
                "Ok(Some(RegexMatch { begin: 0, end: 5 }))\n",
                "RegexPattern { atoms: [92, 1114112] }\n",
                "Ok(Some(RegexMatch { begin: 0, end: 2 }))\n",
            ),
        ),
        (
            "## Einfache Alternativen",
            concat!(
                "Ok(Some(RegexMatch { begin: 1, end: 7 }))\n",
                "Ok(false)\n",
                "Err(DanglingEscape(Position { byte_offset: 2, line: 1, column: 2 }))\n",
            ),
        ),
    ] {
        let (_, section) = docs.split_once(heading).unwrap();
        let (_, block) = section.split_once("```phos\n").unwrap();
        let (source, _) = block.split_once("```").unwrap();
        project.write("main.phos", source);
        for profile in ["dev", "prod"] {
            let out = project.invoke("run", &["main.phos", "-p", profile]);
            assert!(out.status.success(), "{heading} {profile}: {out:?}");
            assert!(out.stderr.is_empty(), "{heading} {profile}: {out:?}");
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                expected,
                "{heading} {profile}"
            );
        }
    }
}
