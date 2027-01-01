use super::cli_project::Project;
use std::fmt::Write;

fn phos_literal(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
    )
}

#[test]
fn template_rendering_matches_composed_reference_and_strict_errors() {
    let mut source = String::from(
        "import \"phos_libs\":markup_template as template\nimport \"phos_libs\":data_map as map\n\ndef main():\n    values Map[Str, Str] := {\"name\": \"ä🙂\", \"_id2\": \"42\", \"empty\": \"\", \"next\": \"{name}\", \"raw\": \"{call()}<b>\"}\n    no_values Map[Str, Str] := {}\n",
    );
    let mut expected = String::new();
    // Reference construction pairs each legal token with its literal result,
    // then composes independent expected outputs without parsing the template.
    let tokens = [
        ("", ""),
        ("Text", "Text"),
        ("ü🙂e\u{301}", "ü🙂e\u{301}"),
        ("\n", "\n"),
        ("{{", "{"),
        ("}}", "}"),
        ("{name}", "ä🙂"),
        ("{_id2}", "42"),
        ("{empty}", ""),
        ("{next}", "{name}"),
        ("{raw}", "{call()}<b>"),
    ];
    for (first, first_out) in tokens {
        for (second, second_out) in tokens {
            for (third, third_out) in [("", ""), ("{name}", "ä🙂"), ("}}", "}")] {
                let pattern = format!("{first}{second}{third}");
                let rendered = format!("{first_out}{second_out}{third_out}");
                writeln!(
                    source,
                    "    print(template:render({}, values))",
                    phos_literal(&pattern)
                )
                .unwrap();
                writeln!(expected, "Ok({rendered:?})").unwrap();
            }
        }
    }
    for (pattern, result) in [
        ("{missing}", "Err(UnknownName(\"missing\", 0))"),
        ("ä🙂{Name}", "Err(UnknownName(\"Name\", 2))"),
        ("{name}{missing}", "Err(UnknownName(\"missing\", 6))"),
        ("{}", "Err(MissingName(0))"),
        ("x{}", "Err(MissingName(1))"),
        ("{1name}", "Err(InvalidName(1))"),
        ("{ name}", "Err(InvalidName(1))"),
        ("{name }", "Err(InvalidName(5))"),
        ("{foo.bar}", "Err(InvalidName(4))"),
        ("{x-y}", "Err(InvalidName(2))"),
        ("{ä}", "Err(InvalidName(1))"),
        ("{name()}", "Err(InvalidName(5))"),
        ("{name\n}", "Err(InvalidName(5))"),
        ("{name{other}}", "Err(InvalidName(5))"),
        ("{", "Err(UnclosedPlaceholder(0))"),
        ("ä🙂{name", "Err(UnclosedPlaceholder(2))"),
        ("}", "Err(UnexpectedClose(0))"),
        ("{name}}", "Err(UnexpectedClose(6))"),
        ("}}}", "Err(UnexpectedClose(2))"),
        ("{{{", "Err(UnclosedPlaceholder(2))"),
    ] {
        writeln!(
            source,
            "    print(template:render({}, values))",
            phos_literal(pattern)
        )
        .unwrap();
        writeln!(expected, "{result}").unwrap();
    }
    let long_pattern = "{name} {{}} {next}".repeat(256);
    let long_result = "ä🙂 {} {name}".repeat(256);
    writeln!(
        source,
        "    print(template:render({}, values))",
        phos_literal(&long_pattern)
    )
    .unwrap();
    writeln!(expected, "Ok({long_result:?})").unwrap();
    source.push_str("    print(template:render(\"literal\", no_values))\n    print(template:render(\"{name}\", no_values))\n    print(map:get(values, \"name\"))\n");
    expected.push_str("Ok(\"literal\")\nErr(UnknownName(\"name\", 0))\nSome(\"ä🙂\")\n");

    let project = Project::new("template-render");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        let actual = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            actual.lines().count(),
            expected.lines().count(),
            "{profile}"
        );
        for (index, (got, want)) in actual.lines().zip(expected.lines()).enumerate() {
            assert_eq!(got, want, "{profile}, case {index}");
        }
    }
}

#[test]
fn template_bounded_reference_limits_and_precedence() {
    let mut source = String::from(
        "import \"phos_libs\":markup_template as template\n\ndef main():\n    values Map[Str, Str] := {\"name\": \"ä🙂\", \"empty\": \"\", \"next\": \"{name}\"}\n",
    );
    let mut expected = String::new();
    let tokens = [
        ("a", "a"),
        ("ä🙂", "ä🙂"),
        ("{{", "{"),
        ("}}", "}"),
        ("{name}", "ä🙂"),
        ("{empty}", ""),
        ("{next}", "{name}"),
    ];
    for (a, x) in tokens {
        for (b, y) in tokens {
            let pattern = format!("{a}{b}");
            let result = format!("{x}{y}");
            for cap in [result.len(), result.len() + 1] {
                writeln!(
                    source,
                    "    print(template:render_limited({}, values, {cap}))",
                    phos_literal(&pattern)
                )
                .unwrap();
                writeln!(expected, "Ok({result:?})").unwrap();
            }
        }
    }
    for (pattern, cap, result) in [
        ("", 0, "Ok(\"\")"),
        ("{empty}", 0, "Ok(\"\")"),
        ("{name}", 5, "Err(OutputLimitExceeded(5, 0))"),
        ("ä🙂{name}", 11, "Err(OutputLimitExceeded(11, 2))"),
        ("{{", 0, "Err(OutputLimitExceeded(0, 0))"),
        ("}}", 0, "Err(OutputLimitExceeded(0, 0))"),
        ("a}", 0, "Err(OutputLimitExceeded(0, 0))"),
        ("a}", 1, "Err(Template(UnexpectedClose(1)))"),
        ("ä🙂{bad}", 30, "Err(Template(UnknownName(\"bad\", 2)))"),
        ("{1name}", 0, "Err(Template(InvalidName(1)))"),
        ("{name ", 0, "Err(Template(InvalidName(5)))"),
        ("{", 0, "Err(Template(UnclosedPlaceholder(0)))"),
        ("{}", 0, "Err(Template(MissingName(0)))"),
        ("{", -1, "Err(InvalidLimit(-1))"),
    ] {
        writeln!(
            source,
            "    print(template:render_limited({}, values, {cap}))",
            phos_literal(pattern)
        )
        .unwrap();
        writeln!(expected, "{result}").unwrap();
    }
    let project = Project::new("template-boundary");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn template_capacity_checks_simulated_32_bit_limit_without_reserving() {
    // Import the internal check locally without exporting it from template.
    let project = Project::new("template-capacity");
    project.write(
        "render_limited.phos",
        include_str!("../../../lib/markup_template/render_limited.phos"),
    );
    project.write("scanner.phos", include_str!("../../../lib/markup_template/scanner.phos"));
    project.write("template_err.phos", include_str!("../../../lib/markup_template/template_err.phos"));
    project.write(
        "bounded_template_err.phos",
        include_str!("../../../lib/markup_template/bounded_template_err.phos"),
    );
    project.write(
        "main.phos",
        r#"from .render_limited import template_capacity

def main():
    print(template_capacity(2147483647, 2147483647))
    print(template_capacity(2147483648, 2147483647))
"#,
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            "Ok(2147483647)\nErr(OutputTooLarge(2147483648))\n",
            "{profile}"
        );
    }
}

#[test]
fn template_bounded_actual_rlib_allocation() {
    use std::process::Command;
    for profile in ["dev", "prod"] {
        let project = Project::new(&format!("template-alloc-{profile}"));
        project.write("main.phos", "import probe:markup_template as template\n\ndef main():\n    values Map[Str, Str] := {}\n    print(template:render_limited(\"\", values, 0))\n");
        let output = project.invoke_probe(&["main.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        let cache = project.0.join("cache/std");
        let lib = std::fs::read_dir(cache.join("pkgs/probe__markup_template"))
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.extension().is_some_and(|ext| ext == "rlib"))
            .unwrap();
        project.write("consumer.rs", r#"
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
struct Counter;
static CALLS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static FIVE_BYTE_NAMES: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Counter {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed); BYTES.fetch_add(layout.size(), Relaxed);
        if layout.size() == 5 { FIVE_BYTE_NAMES.fetch_add(1, Relaxed); }
        unsafe { System.alloc(layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        CALLS.fetch_add(1, Relaxed); BYTES.fetch_add(size, Relaxed);
        unsafe { System.realloc(ptr, layout, size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) { unsafe { System.dealloc(ptr, layout) } }
}
#[global_allocator] static ALLOC: Counter = Counter;
fn reset() { CALLS.store(0,Relaxed); BYTES.store(0,Relaxed); }
fn main() {
    let pattern = String::from("{big}{big}");
    let values = std::collections::BTreeMap::from([(String::from("big"), "ä".repeat(1 << 20))]);
    reset();
    let result = lib::render_limited(&pattern, &values, 1);
    let fail = (CALLS.load(Relaxed), BYTES.load(Relaxed));
    assert!(matches!(result, Err(lib::BoundedTemplateErr::OutputLimitExceeded(1,0))));
    assert_eq!(fail,(0,0));
    reset();
    let result = lib::render_limited(&pattern, &values, 4 << 20);
    let success = (CALLS.load(Relaxed), BYTES.load(Relaxed));
    let out = result.unwrap();
    assert_eq!(out.len(),4 << 20);
    assert_eq!(success,(1,4 << 20));
    let owned_pattern = pattern.clone();
    let pointer = owned_pattern.as_ptr();
    let compiled = lib::compile_template(owned_pattern, 10, 2).unwrap();
    assert_eq!(compiled.pattern.as_ptr(), pointer);
    reset();
    let result = lib::render_compiled(&compiled, &values, 1);
    let fail = (CALLS.load(Relaxed), BYTES.load(Relaxed));
    assert!(matches!(result, Err(lib::CompiledRenderErr::BoundedTemplateErr(lib::BoundedTemplateErr::OutputLimitExceeded(1,0)))));
    assert_eq!(fail,(0,0));
    reset();
    let result = lib::render_compiled(&compiled, &values, 4 << 20);
    let success = (CALLS.load(Relaxed), BYTES.load(Relaxed));
    let out = result.unwrap();
    assert_eq!(out.len(),4 << 20);
    assert_eq!(success,(1,4 << 20));
    let mut sent = 0usize;
    reset();
    let result = lib::write_compiled(&compiled, &values, 1, &mut sent, |_, _| unreachable!());
    assert!(result.is_err());
    assert_eq!((CALLS.load(Relaxed), BYTES.load(Relaxed)), (0,0));
    reset();
    let result = lib::write_compiled(&compiled, &values, 4 << 20, &mut sent, |at, buf| {
        assert!(!buf.is_empty() && buf.len() <= 8192);
        let count = buf.len().min(123);
        assert_eq!(&buf[..count], &out.as_bytes()[*at..*at+count]);
        *at += count;
        Ok(count as i64)
    });
    let requests = (CALLS.load(Relaxed), BYTES.load(Relaxed));
    assert_eq!(result.unwrap(), 4 << 20);
    assert_eq!(sent, 4 << 20);
    assert_eq!(requests, (1,8192));
    let uneven = std::collections::BTreeMap::from([(String::from("big"), "x".repeat(4097))]);
    let mut calls = 0;
    let result = lib::write_compiled(&compiled, &uneven, 8194, &mut calls, |calls, buf| {
        *calls += 1;
        match *calls {
            1 => { assert_eq!(buf.len(), 8192); Ok(8192) }
            2 => { assert_eq!(buf.len(), 2); Ok(1) }
            3 => { assert_eq!(buf.len(), 1); Ok(2) }
            _ => unreachable!(),
        }
    });
    assert!(matches!(result, Err(lib::TemplateWriteErr::InvalidCount(8193, 2))));
    // The span index borrows from the plan. Only the result should allocate
    // five-byte names, once per distinct spelling, across the small-set boundary.
    for distinct in [1, 8, 9, 256, 4096] {
        let expected: Vec<_> = (0..distinct).rev().map(|n| format!("k{n:04}")).collect();
        let source: String = expected.iter().cycle().take(4096).map(|name| format!("{{{name}}}")).collect();
        let mut plan = lib::compile_template(source, 4096 * 7, 4096).unwrap();
        FIVE_BYTE_NAMES.store(0, Relaxed);
        let keys = lib::required_keys(&plan).unwrap();
        assert_eq!(FIVE_BYTE_NAMES.load(Relaxed), distinct);
        plan.tokens[4095].offset += 1;
        assert!(matches!(lib::required_keys(&plan), Err(lib::CompiledRenderErr::InvalidCompiledToken(4095))));
        plan.tokens[4095].offset -= 1;
        plan.pattern.replace_range(4095 * 7 + 1..4095 * 7 + 2, "0");
        assert!(matches!(lib::required_keys(&plan), Err(lib::CompiledRenderErr::InvalidCompiledToken(4095))));
        drop(plan);
        assert_eq!(keys, expected);
    }
    // Check widths on both sides of the packed-key boundary. The last
    // decimal digit can be the only difference after a long common prefix.
    for distinct in [8, 9, 256, 4096] {
        for width in [8, 9, 68] {
            let names: Vec<_> = (0..distinct).rev().map(|n| {
                format!("{}{n:04}", "p".repeat(width - 4))
            }).collect();
            // The common value must not determine key identity. Include
            // Unicode and escaped braces that are not substitution tokens.
            let mut source = String::from("ä{{}}");
            let mut values = std::collections::BTreeMap::new();
            for name in &names {
                values.insert(name.clone(), "{v}".to_owned());
                source.push_str(&format!("{{{name}}}{{{name}}}"));
            }
            source.push_str(&format!("{{{}}}", names[0]).repeat(1024));
            let count = 2 * distinct + 1024;
            let plan = lib::compile_template(source, 1 << 20, count + 3).unwrap();
            assert_eq!(lib::required_keys(&plan).unwrap(), names);
            let want = format!("ä{{}}{}", "{v}".repeat(count as usize));
            assert_eq!(lib::render_compiled(&plan, &values, want.len() as i64).unwrap(), want);
        }
    }
    // Public plans can contain arbitrary UTF-8. Compare byte validation at
    // both ends and inside a long name to an independent scalar predicate.
    for pos in [0, 1, 7, 8, 15, 16, 31, 32, 63, 64, 67] {
        for ch in (0u8..=127).map(char::from).chain(['é', '🙂']) {
            let mut name = "p".repeat(68);
            name.replace_range(pos..pos+1, &ch.to_string());
            let pattern = format!("{{{name}}}");
            let end = pattern.len() as i64;
            let plan = lib::CompiledTemplate { pattern, tokens: vec![lib::TemplateToken {
                kind: lib::TemplateTokenKind::Placeholder, begin: 0, end, offset: 0,
            }] };
            let valid = matches!(ch, 'A'..='Z' | 'a'..='z' | '_') ||
                (pos != 0 && ch.is_ascii_digit());
            let keys = lib::required_keys(&plan);
            if valid {
                assert_eq!(keys.unwrap(), [name]);
            } else {
                assert!(matches!(keys, Err(lib::CompiledRenderErr::InvalidCompiledToken(0))));
            }
        }
    }
    for (source, expected) in [
        ("", vec![]), ("{{x}}", vec![]), ("{x}", vec!["x"]),
        ("{a}{a0}{a}{A}{a0}", vec!["a","a0","A"]),
    ] {
        let plan = lib::compile_template(source.to_owned(), 64, 32).unwrap();
        assert_eq!(lib::required_keys(&plan).unwrap(), expected);
    }
    let nested = format!("{}{}", "{?big}".repeat(10_000), "{/}".repeat(10_000));
    let blocks = lib::compile_blocks(&nested, 90_000, 20_000, 10_000).unwrap();
    let lists = std::collections::BTreeMap::new();
    assert_eq!(lib::render_blocks(&blocks, &values, &lists, 0, 0).unwrap(), "");
    assert!(matches!(lib::compile_blocks(&nested, 90_000, 20_000, 9_999),
        Err(lib::BlockErr::DepthLimitExceeded(9999, 59994))));
    let escaped = lib::compile_blocks(&"{html:big}".into(), 10, 1, 0).unwrap();
    reset();
    let result = lib::render_blocks(&escaped, &values, &lists, 1, 0);
    assert!(matches!(result, Err(lib::BlockErr::OutputLimitExceeded(1,0))));
    assert_eq!((CALLS.load(Relaxed), BYTES.load(Relaxed)), (0,0));
}
"#);
        let output = Command::new("rustc")
            .current_dir(&project.0)
            .args(["--edition=2024", "consumer.rs", "--extern"])
            .arg(format!("lib={}", lib.display()))
            .arg("-L")
            .arg(format!("dependency={}", cache.join("runtime").display()))
            .arg("-L")
            .arg(format!(
                "dependency={}",
                cache.join("pkgs/probe__io_stream").display()
            ))
            .output()
            .unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
        let output = Command::new(project.0.join("consumer")).output().unwrap();
        assert!(output.status.success(), "{profile}: {output:?}");
    }
}

#[test]
fn template_compiled_reuse_matches_independent_composed_reference() {
    let mut source = String::from(
        r#"import "phos_libs":markup_template as template

def check(pattern Str!take, cap Int):
    compiled := template:compile_template(pattern!take, 1000, 1000) || template:CompiledTemplate("", [])
    first Map[Str, Str] := {"name": "ä🙂", "empty": "", "next": "{name}"}
    second Map[Str, Str] := {"name": "A", "empty": "x", "next": "{empty}"}
    print(template:render_compiled(compiled, first, cap))
    print(template:render_compiled(compiled, second, 1000))

def main():
"#,
    );
    let mut expected = String::new();
    let pieces = [
        ("a", "a", "a"),
        ("ä🙂", "ä🙂", "ä🙂"),
        ("{{", "{", "{"),
        ("}}", "}", "}"),
        ("{name}", "ä🙂", "A"),
        ("{empty}", "", "x"),
        ("{next}", "{name}", "{empty}"),
    ];
    for (a, x, xx) in pieces {
        for (b, y, yy) in pieces {
            let pattern = format!("{a}{b}");
            let first = format!("{x}{y}");
            let second = format!("{xx}{yy}");
            for cap in [first.len(), first.len() + 1] {
                writeln!(source, "    check({}, {cap})", phos_literal(&pattern)).unwrap();
                writeln!(expected, "Ok({first:?})\nOk({second:?})").unwrap();
            }
        }
    }
    source.push_str(r#"    compiled := template:compile_template("ä{{{name}}}:{name}{empty}", 100, 100) || template:CompiledTemplate("", [])
    values Map[Str, Str] := {"name": "🙂{raw}", "empty": ""}
    print(template:render_compiled(compiled, values, 5))
    print(template:render_compiled(compiled, values, 23))
    print(template:render_compiled(compiled, values, 22))
    print(template:render_compiled(compiled, values, -1))
    missing Map[Str, Str] := {}
    print(template:render_compiled(compiled, missing, 100))
    print(template:render_compiled(compiled, missing, 0))
    print(template:compile_template("ä", 1, 1))
    print(template:compile_template("a", 1, 0))
    print(template:compile_template("{{}}", 4, 1))
    print(template:compile_template("{name}{name}", 12, 1))
    print(template:compile_template("a}", 2, 1))
    print(template:compile_template("a}", 2, 2))
    print(template:compile_template("ä{1x}", 6, 6))
    print(template:compile_template("{}", 2, 1))
    print(template:compile_template("{name", 5, 1))
    print(template:compile_template("", -1, 0))
    empty := template:compile_template("", 0, 0) || template:CompiledTemplate("wrong", [])
    print(template:render_compiled(empty, missing, 0))
"#);
    expected.push_str(concat!(
        "Err(BoundedTemplateErr(OutputLimitExceeded(5, 3)))\n",
        "Ok(\"ä{🙂{raw}}:🙂{raw}\")\n",
        "Err(BoundedTemplateErr(OutputLimitExceeded(22, 12)))\n",
        "Err(BoundedTemplateErr(InvalidLimit(-1)))\n",
        "Err(BoundedTemplateErr(Template(UnknownName(\"name\", 3))))\n",
        "Err(BoundedTemplateErr(OutputLimitExceeded(0, 0)))\n",
        "Err(PatternLimitExceeded(1))\n",
        "Err(TokenLimitExceeded(0, 0))\n",
        "Err(TokenLimitExceeded(1, 2))\n",
        "Err(TokenLimitExceeded(1, 6))\n",
        "Err(TokenLimitExceeded(1, 1))\n",
        "Err(Template(UnexpectedClose(1)))\n",
        "Err(Template(InvalidName(2)))\n",
        "Err(Template(MissingName(0)))\n",
        "Err(Template(UnclosedPlaceholder(0)))\n",
        "Err(InvalidLimits)\nOk(\"\")\n",
    ));
    let project = Project::new("template-compiled-reference");
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn template_compiled_invalid_public_plan_refuses_without_panics() {
    let project = Project::new("template-compiled-forged");
    project.write("main.phos",r#"import "phos_libs":markup_template as template

def main():
    values Map[Str, Str] := {"x": "safe"}
    print(template:render_compiled(template:CompiledTemplate("ä", [template:TemplateToken(template:TemplateTokenKind.Literal, 0, 1, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("a", [template:TemplateToken(template:TemplateTokenKind.Literal, -1, 1, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("a", [template:TemplateToken(template:TemplateTokenKind.Literal, 0, 2, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("a", [template:TemplateToken(template:TemplateTokenKind.Literal, 0, 0, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("ab", [template:TemplateToken(template:TemplateTokenKind.Literal, 0, 2, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("a", [template:TemplateToken(template:TemplateTokenKind.Literal, 0, 1, 1)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("{", [template:TemplateToken(template:TemplateTokenKind.Literal, 0, 1, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("{}", [template:TemplateToken(template:TemplateTokenKind.Placeholder, 0, 2, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("{1}", [template:TemplateToken(template:TemplateTokenKind.Placeholder, 0, 3, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("{é}", [template:TemplateToken(template:TemplateTokenKind.Placeholder, 0, 4, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("ab", [template:TemplateToken(template:TemplateTokenKind.EscapedBrace, 0, 2, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("ab", [template:TemplateToken(template:TemplateTokenKind.Literal, 0, 1, 0), template:TemplateToken(template:TemplateTokenKind.Literal, 0, 1, 1)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("ab", [template:TemplateToken(template:TemplateTokenKind.Literal, 0, 1, 0)]), values, 100))
    print(template:render_compiled(template:CompiledTemplate("a", []), values, 100))
    print(template:render_compiled(template:CompiledTemplate("{x}", [template:TemplateToken(template:TemplateTokenKind.Placeholder, 0, 3, 0)]), values, 4))
"#);
    let mut expected = String::new();
    for _ in 0..11 {
        expected.push_str("Err(InvalidCompiledToken(0))\n");
    }
    expected.push_str("Err(InvalidCompiledToken(1))\nErr(InvalidCompiledToken(1))\nErr(InvalidCompiledToken(0))\nOk(\"safe\")\n");
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn template_writer_checks_before_output_and_tracks_short_writes() {
    let project = Project::new("template-write");
    project.write(
        "main.phos",
        r#"import "phos_libs":io_stream as io
import "phos_libs":markup_template as template

type Sink all:
    data List[U8]
    calls Int
    stop Int
    reply Int

def Sink.write(self!mut, buf Slice[U8]) -> Result[Int, io:IoErr]:
    self.calls += 1
    if len(self.data) == self.stop:
        if self.reply == -2:
            return Err(io:IoErr.PermissionDenied)
        return self.reply
    pos := 0
    if pos in 0..len(buf):
        self.data.append(buf[pos])
        return 1
    return Err(io:IoErr.UnexpectedEof)

def check(stop Int, reply Int):
    plan := template:compile_template("{{{z}{a}{z}}}", 20, 5) || template:CompiledTemplate("", [])
    values Map[Str, Str] := {"z": "ä", "a": ""}
    sink := Sink([], 0, stop, reply)
    print(template:write_compiled(plan, values, 6, sink!mut))
    print(sink.data)
    print(sink.calls)

def main():
    check(99, 0)
    check(2, 0)
    check(2, -2)
    check(0, -1)
    check(0, 100)
    plan := template:compile_template("{{{z}{a}{z}}}", 20, 5) || template:CompiledTemplate("", [])
    print(template:required_keys(plan))
    many := template:compile_template("{a}{A}{z}{x}{b}{D}{c}{e}{a}{f}{z}{f}{g}", 64, 13) || template:CompiledTemplate("", [])
    print(template:required_keys(many))
    mixed := template:compile_template("🙂{{{abcdefgh}{abcdefghi}{a}{ab}{abc}{abcd}{abcde}{abcdef}{abcdefg}{abcdefgh}{abcdefghi}{abcdefghj}{a0}{a}{abcdefghj}}}", 256, 32) || template:CompiledTemplate("", [])
    print(template:required_keys(mixed))
    sink := Sink([], 0, 0, 0)
    missing Map[Str, Str] := {"z": "ä"}
    values Map[Str, Str] := {"z": "ä", "a": ""}
    print(template:write_compiled(plan, missing, 6, sink!mut))
    print(template:write_compiled(plan, values, 5, sink!mut))
    print(template:write_compiled(plan, values, -1, sink!mut))
    bad := template:CompiledTemplate("!", [])
    print(template:required_keys(bad))
    print(template:write_compiled(bad, values, 6, sink!mut))
    empty := template:compile_template("{a}", 3, 1) || template:CompiledTemplate("", [])
    print(template:write_compiled(empty, values, 0, sink!mut))
    print(sink.calls)
"#,
    );
    let expected = concat!(
        "Ok(6)\n[123, 195, 164, 195, 164, 125]\n6\n",
        "Err(NoProgress(2))\n[123, 195]\n3\n",
        "Err(WriteFailed(2, PermissionDenied))\n[123, 195]\n3\n",
        "Err(InvalidCount(0, -1))\n[]\n1\n",
        "Err(InvalidCount(0, 100))\n[]\n1\n",
        "Ok([\"z\", \"a\"])\n",
        "Ok([\"a\", \"A\", \"z\", \"x\", \"b\", \"D\", \"c\", \"e\", \"f\", \"g\"])\n",
        "Ok([\"abcdefgh\", \"abcdefghi\", \"a\", \"ab\", \"abc\", \"abcd\", \"abcde\", \"abcdef\", \"abcdefg\", \"abcdefghj\", \"a0\"])\n",
        "Err(CompiledRenderErr(BoundedTemplateErr(Template(UnknownName(\"a\", 5)))))\n",
        "Err(CompiledRenderErr(BoundedTemplateErr(OutputLimitExceeded(5, 11))))\n",
        "Err(CompiledRenderErr(BoundedTemplateErr(InvalidLimit(-1))))\n",
        "Err(InvalidCompiledToken(0))\nErr(CompiledRenderErr(InvalidCompiledToken(0)))\nOk(0)\n0\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn template_blocks_scopes_limits_and_explicit_escape() {
    let project = Project::new("template-blocks");
    project.write(
        "main.phos",
        r#"import "phos_libs":markup_template as template

def check(source Str, bytes Int, loops Int):
    values Map[Str, Str] := {"u.name": "<&", "empty": "", "raw": "{u.name}", "yes": "0"}
    lists Map[Str, List[Str]] := {"xs": ["ä", "<"], "ys": ["A", "B"], "none": []}
    match template:compile_blocks(source, 4096, 1000, 3):
        Ok(plan):
            print(template:render_blocks(plan, values, lists, bytes, loops))
        Err(error):
            print(error)

def main():
    check("{{{?yes}{html:u.name}{/}}}{raw}", 19, 0)
    check("ä{html:u.name}", 10, 0)
    check("{?empty}{missing}{/}{#none}{missing}{/}", 0, 0)
    check("{#xs}{.}{#ys}{.}{/}{html:.}{/}", 13, 6)
    check("{#xs}{.}{#ys}{.}{/}{html:.}{/}", 13, 5)
    check("{#xs}{/}", 0, 1)
    check("{#xs}{/}", 0, 2)
    check("🙂{?missing}{/}", 99, 0)
    check("{#missing}{/}", 0, 0)
    check("{?empty}{x..y}{/}", 0, 0)
    check("{.}", 99, 0)
    check("{html:.}", 99, 0)
    check("{/}", 0, 0)
    check("ä{#xs}", 0, 0)
    check("{?yes}{?yes}{?yes}{?yes}{/}{/}{/}{/}", 0, 0)
    check("{u.name()}", 10, 0)
    check("{url:u.name}", 10, 0)
    check("{raw}", -1, 0)
    check("", 0, -1)
    check("}", 0, 0)
    check("{x", 0, 0)
    print(template:compile_blocks("ä", 1, 1, 1))
    print(template:compile_blocks("ä{u.name}", 10, 1, 1))
"#,
    );
    let expected = concat!(
        "Ok(\"{&lt;&amp;}{u.name}\")\nErr(OutputLimitExceeded(10, 1))\nOk(\"\")\n",
        "Ok(\"äABä<AB&lt;\")\nErr(IterationLimitExceeded(5, 8))\n",
        "Err(IterationLimitExceeded(1, 0))\nOk(\"\")\n",
        "Err(UnknownName(\"missing\", 1))\nErr(UnknownList(\"missing\", 0))\n",
        "InvalidExpression(8)\nInvalidExpression(0)\nInvalidExpression(0)\n",
        "UnexpectedEnd(0)\nUnclosedBlock(1)\nDepthLimitExceeded(3, 18)\n",
        "InvalidExpression(0)\nInvalidExpression(0)\nErr(InvalidLimits)\nErr(InvalidLimits)\n",
        "UnexpectedClose(0)\nUnclosedExpression(0)\nErr(PatternLimitExceeded(1))\nErr(TokenLimitExceeded(1, 1))\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn template_blocks_composed_reference_and_forged_plans() {
    let project = Project::new("template-blocks-composed");
    let mut source = String::from(
        r#"import "phos_libs":markup_template as template

def check(pattern Str, cap Int):
    values Map[Str, Str] := {"v": "<>&\"'🙂", "a.b": "{v}", "blank": ""}
    lists Map[Str, List[Str]] := {"items": ["ä", "<", ""]}
    match template:compile_blocks(pattern, 4096, 4096, 4):
        Ok(plan):
            print(template:render_blocks(plan, values, lists, cap, 9))
            if cap > 0:
                match template:render_blocks(plan, values, lists, cap - 1, 9):
                    Ok(_value):
                        print(false)
                    Err(error):
                        match error:
                            template:BlockErr.OutputLimitExceeded(_limit, _offset):
                                print(true)
                            _:
                                print(false)
        Err(error):
            print(error)

def main():
    values Map[Str, Str] := {}
    lists Map[Str, List[Str]] := {}
    print(template:render_blocks(template:BlockTemplate([template:BlockToken(template:BlockKind.End, "", 7)], 1), values, lists, 0, 0))
    print(template:render_blocks(template:BlockTemplate([template:BlockToken(template:BlockKind.Value, ".", 1)], 1), values, lists, 0, 0))
    print(template:render_blocks(template:BlockTemplate([template:BlockToken(template:BlockKind.Each, "x", 2)], 1), values, lists, 0, 0))
"#,
    );
    let mut expected =
        String::from("Err(UnexpectedEnd(7))\nErr(InvalidExpression(1))\nErr(UnclosedBlock(2))\n");
    let parts = [
        ("{{abc}}", "{abc}"),
        ("🙂é", "🙂é"),
        ("{html:v}", "&lt;&gt;&amp;&#34;&#39;🙂"),
        ("{a.b}", "{v}"),
        ("{?blank}{#absent}{.}{/}{/}", ""),
        ("{#items}{?v}{html:.}{/}!{/}", "ä!&lt;!!"),
        ("{?v}{#items}{.}{/}{/}", "ä<"),
    ];
    for (a, x) in parts {
        for (b, y) in parts {
            let result = format!("{x}{y}");
            writeln!(
                source,
                "    check({}, {})",
                phos_literal(&format!("{a}{b}")),
                result.len()
            )
            .unwrap();
            writeln!(expected, "Ok({result:?})").unwrap();
            if !result.is_empty() {
                expected.push_str("true\n");
            }
        }
    }
    project.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn template_handbook_examples_match_documented_output() {
    let handbook = include_str!("examples-template.md");
    let mut blocks = handbook.split("```").skip(1).step_by(2);
    let mut count = 0;
    while let Some(example) = blocks.next() {
        let (language, source) = example.split_once('\n').unwrap();
        assert_eq!(language, "phos");
        let expected = blocks.next().unwrap().strip_prefix("text\n").unwrap();
        let project = Project::new(&format!("template-doc-{count}"));
        project.write("main.phos", source);
        for profile in ["dev", "prod"] {
            let out = project.invoke("run", &["main.phos", "-p", profile]);
            assert!(out.status.success(), "{profile}, example {count}: {out:?}");
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                expected,
                "{profile}, example {count}"
            );
        }
        count += 1;
    }
    assert_eq!(count, 5);
}
