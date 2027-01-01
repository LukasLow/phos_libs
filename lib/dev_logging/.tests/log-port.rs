use super::cli_project::Project;
use std::process::Command;

fn verify_json(line: &str, values: &[&str]) {
    // Decode independently, including escapes and duplicate field names.
    let script = r#"
import json, sys
event = json.loads(sys.argv[1])
expected = [json.loads(value) for value in sys.argv[2:]]
if expected:
    actual = [event["level"], event["message"]]
    for field in event["fields"]:
        actual.extend((field["name"], field["value"]))
    if actual != expected:
        raise ValueError((actual, expected))
if "SYNTHETIC-SECRET-NOT-FOR-LOG" in str(event):
    raise ValueError("unredacted payload")
"#;
    assert!(
        Command::new("python3")
            .args(["-c", script, line])
            .args(values.iter().map(|value| quote(value)))
            .status()
            .unwrap()
            .success()
    );
}
use std::fmt::Write;

// Rust's Unicode control classification and literal bidi/line separator set
// provide an independent oracle for the Phos numeric ranges.
fn quote(value: &str) -> String {
    let mut result = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => result.push_str("\\\""),
            '\\' => result.push_str("\\\\"),
            _ if ch.is_control() || "\u{061c}\u{200e}\u{200f}\u{2028}\u{2029}\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}".contains(ch) => {
                write!(result, "\\u{:04x}", u32::from(ch)).unwrap();
            }
            _ => result.push(ch),
        }
    }
    result.push('"');
    result
}

fn assert_event(line: &str, level: &str, message: &str, fields: &[(&str, &str)]) {
    let formatted_fields = fields
        .iter()
        .map(|(name, value)| format!("{{\"name\":{},\"value\":{}}}", quote(name), quote(value)))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(
        line,
        format!(
            "{{\"level\":{},\"message\":{},\"fields\":[{}]}}",
            quote(level),
            quote(message),
            formatted_fields
        )
    );
    assert!(
        !line
            .chars()
            .any(|ch| ch.is_control() || ch == '\u{2028}' || ch == '\u{2029}')
    );
    assert!(!line.contains("SYNTHETIC-SECRET-NOT-FOR-LOG"));
    let mut values = vec![level, message];
    for (name, value) in fields {
        values.extend([*name, *value]);
    }
    verify_json(line, &values);
}

#[test]
fn structured_log_escapes_all_controls_preserves_unicode_and_redacts() {
    let mut values = (0_u32..=160)
        .map(|p| char::from_u32(p).unwrap().to_string())
        .collect::<Vec<_>>();
    for point in [
        0x061b, 0x061c, 0x061d, 0x200d, 0x200e, 0x200f, 0x2027, 0x2028, 0x2029, 0x202a, 0x202b,
        0x202c, 0x202d, 0x202e, 0x202f, 0x2065, 0x2066, 0x2067, 0x2068, 0x2069, 0x206a, 0x1f642,
        0x10ffff,
    ] {
        values.push(char::from_u32(point).unwrap().to_string());
    }
    values.extend([
        "".into(),
        "Grüße 世界 🙂 e\u{301}".into(),
        "\"}\\\n{\"fake\":\"line\"}".into(),
    ]);
    let mut source = String::from(
        r#"import "phos_libs":dev_logging as log
from "phos_libs":dev_logging import LogLevel, LogField, LogValue
import "phos_libs":text_string as text

def as_text(data List[U8]) -> Str:
    return text:from_utf8(data) || ""

def main():
"#,
    );
    for (index, value) in values.iter().enumerate() {
        // Construct actual UTF-8 bytes rather than depend on source-literal escape syntax.
        writeln!(
            source,
            "    sample_{index} := as_text({:?})",
            value.as_bytes()
        )
        .unwrap();
        writeln!(source, "    print(log:format_event(LogLevel.Info, sample_{index}!read, [LogField(name=sample_{index}!copy, value=LogValue.Public(sample_{index}!copy)), LogField(name=\"token\", value=LogValue.Redacted)]))").unwrap();
    }
    let project = Project::new("log-controls");
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {:?}", out.stderr);
        let stdout = String::from_utf8(out.stdout).unwrap();
        let lines = stdout.lines().collect::<Vec<_>>();
        assert_eq!(lines.len(), values.len(), "one line per event in {profile}");
        for (line, value) in lines.into_iter().zip(&values) {
            assert_event(
                line,
                "INFO",
                value,
                &[(value.as_str(), value.as_str()), ("token", "[REDACTED]")],
            );
        }
    }
}

#[test]
fn structured_log_is_explicit_deterministic_and_ordered() {
    let project = Project::new("log-order");
    project.write("app.phos", r#"import "phos_libs":dev_logging as log
from "phos_libs":dev_logging import LogLevel, LogField, LogValue

def main():
    fields := [LogField(name="duplicate", value=LogValue.Public("one")), LogField(name="duplicate", value=LogValue.Redacted), LogField(name="empty", value=LogValue.Public(""))]
    _unused := log:format_event(LogLevel.Error, "not emitted", fields)
    print(log:format_event(LogLevel.Trace, "", []))
    print(log:format_event(LogLevel.Debug, "", []))
    print(log:format_event(LogLevel.Info, "event", fields))
    print(log:format_event(LogLevel.Info, "event", fields))
    print(log:format_event(LogLevel.Warn, "slice", fields[1..3]))
    print(log:format_event(LogLevel.Error, "", []))
"#);
    let fields = [
        ("duplicate", "one"),
        ("duplicate", "[REDACTED]"),
        ("empty", ""),
    ];
    let events = [
        ("TRACE", "", &[][..]),
        ("DEBUG", "", &[][..]),
        ("INFO", "event", &fields[..]),
        ("INFO", "event", &fields[..]),
        ("WARN", "slice", &fields[1..3]),
        ("ERROR", "", &[][..]),
    ];
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let lines = stdout.lines().collect::<Vec<_>>();
        assert_eq!(lines.len(), events.len(), "no implicit output");
        for (line, (level, message, fields)) in lines.iter().zip(events) {
            assert_event(line, level, message, fields);
        }
        assert_eq!(lines[2], lines[3], "identical event bytes");
    }
}

#[test]
fn structured_log_mixed_event_decodes_once_in_order() {
    // The same Phos input is also checked with an independent, optional
    // Go encoding/json reader under tests/references/log.
    let project = Project::new("log-mixed");
    project.write("app.phos", include_str!("../.dev/references/log/fixture.phos"));
    let control = "ctrl:\0\r\n\t\"\\\u{7f}\u{85}\u{2028}\u{202e}🙂";
    let message = format!("PUBLIC-MESSAGE-MARKER {control}");
    let fields = [
        ("duplicate", "before"),
        ("duplicate", "[REDACTED]"),
        ("duplicate", "after"),
        (control, control),
        ("PUBLIC-NAME-MARKER", "[REDACTED]"),
        ("empty", ""),
    ];
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        let stdout = String::from_utf8(out.stdout).unwrap();
        assert_eq!(stdout.bytes().filter(|&b| b == b'\n').count(), 1);
        let line = stdout.strip_suffix('\n').expect("print terminator");
        assert_event(line, "WARN", &message, &fields);
    }
}

#[test]
fn structured_record_filters_and_preserves_safe_types_context_and_bounds() {
    let project = Project::new("log-record");
    project.write("app.phos", r#"import "phos_libs":dev_logging as log
from "phos_libs":dev_logging import LogLevel, EventValue, EventField, Event, EventErr, LogOutcome
import "phos_libs":text_string as text

def report(result Result[LogOutcome, EventErr]!take):
    match result!take:
        Ok(outcome):
            match outcome!take:
                LogOutcome.Filtered:
                    print("filtered")
                LogOutcome.Line(text):
                    print(text)
        Err(error):
            match error:
                EventErr.TooManyFields: print("fields")
                EventErr.FieldTooLong: print("field")
                EventErr.TextTooLong: print("text")
                EventErr.RecordTooLong: print("record")

def main():
    context := [EventField(name="duplicate", value=EventValue.Text("context")), EventField(name="secret", value=EventValue.Redacted)]
    event := Event(level=LogLevel.Info, target="worker", message="line\nnext", fields=[EventField(name="duplicate", value=EventValue.Integer(-42)), EventField(name="ready", value=EventValue.Flag(true)), EventField(name="text", value=EventValue.Text("é🙂"))])
    print(log:enabled(LogLevel.Info, LogLevel.Debug))
    print(log:enabled(LogLevel.Info, LogLevel.Info))
    print(log:enabled(LogLevel.Info, LogLevel.Error))
    report(log:format_record(LogLevel.Debug, event, context))
    report(log:format_record(LogLevel.Error, event, context))
    too_long := match text:repeat("x", 4097):
        Ok(value): value
        Err(_): ""
    oversized := Event(level=LogLevel.Trace, target="", message=too_long!take, fields=[])
    report(log:format_record(LogLevel.Warn, oversized, []))
    report(log:format_record(LogLevel.Trace, oversized, []))
    print(EventValue.Redacted)
"#);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        let stdout = String::from_utf8(out.stdout).unwrap();
        let lines = stdout.lines().collect::<Vec<_>>();
        assert_eq!(&lines[..3], &["false", "true", "true"]);
        assert_eq!(
            lines[3],
            r#"{"level":"INFO","target":"worker","message":"line\u000anext","fields":[{"name":"duplicate","value":"context"},{"name":"secret","value":"[REDACTED]"},{"name":"duplicate","value":-42},{"name":"ready","value":true},{"name":"text","value":"é🙂"}]}"#
        );
        verify_json(lines[3], &[]);
        assert_eq!(&lines[4..7], &["filtered", "filtered", "text"]);
        assert!(lines[7].contains("Redacted"));
        assert_eq!(lines.len(), 8);
    }
}

#[test]
fn structured_record_boundaries_and_filter_before_work() {
    let project = Project::new("log-record-bounds");
    project.write("app.phos", r#"import "phos_libs":dev_logging as log
from "phos_libs":dev_logging import LogLevel, EventValue, EventField, Event, EventErr, LogOutcome
import "phos_libs":text_string as text
import "phos_libs":data_list as list

def make_text(value Str, count Int) -> Str:
    return match text:repeat(value, count):
        Ok(result): result
        Err(_): ""

def fields(count Int, name Str, value Str) -> List[EventField]:
    result List[EventField] := []
    for _index in 0..count:
        list:append(result!mut, EventField(name=name!copy, value=EventValue.Text(value!copy)))
    return result

def report(result Result[LogOutcome, EventErr]!take):
    match result!take:
        Ok(outcome):
            match outcome!take:
                LogOutcome.Filtered: print("filtered")
                LogOutcome.Line(line): print(text:byte_len(line))
        Err(error):
            match error:
                EventErr.TooManyFields: print("fields")
                EventErr.FieldTooLong: print("field")
                EventErr.TextTooLong: print("text")
                EventErr.RecordTooLong: print("record")

def main():
    empty := Event(level=LogLevel.Info, target="", message="", fields=[])
    report(log:format_record(LogLevel.Info, empty, []))
    exact := Event(level=LogLevel.Info, target=make_text("é", 128), message=make_text("é", 2048), fields=fields(1, make_text("é", 128), make_text("é", 2048)))
    report(log:format_record(LogLevel.Info, exact, []))
    invalid_target := Event(level=LogLevel.Info, target=make_text("x", 257), message="", fields=[])
    report(log:format_record(LogLevel.Info, invalid_target, []))
    invalid_name := Event(level=LogLevel.Info, target="", message="", fields=fields(1, make_text("x", 257), ""))
    report(log:format_record(LogLevel.Info, invalid_name, []))
    invalid_value := Event(level=LogLevel.Info, target="", message="", fields=fields(1, "", make_text("é", 2049)))
    report(log:format_record(LogLevel.Info, invalid_value, []))
    event_fields := Event(level=LogLevel.Info, target="", message="", fields=fields(32, "", ""))
    context := fields(32, "", "")
    report(log:format_record(LogLevel.Info, event_fields, context))
    report(log:format_record(LogLevel.Info, event_fields, fields(33, "", "")))
    report(log:format_record(LogLevel.Error, event_fields, fields(65, "", "")))
    big := Event(level=LogLevel.Info, target="", message="", fields=fields(3, "", make_text("\n", 4096)))
    report(log:format_record(LogLevel.Info, big, []))
    escaped := make_text("\n", 4096)
    exact_last := make_text("\n", 2710) + "xxx"
    exact_total := Event(level=LogLevel.Info, target="", message="", fields=[EventField(name="", value=EventValue.Text(escaped!copy)), EventField(name="", value=EventValue.Text(escaped!copy)), EventField(name="", value=EventValue.Text(exact_last!copy))])
    report(log:format_record(LogLevel.Info, exact_total, []))
    over_total := Event(level=LogLevel.Info, target="", message="", fields=[EventField(name="", value=EventValue.Text(escaped!copy)), EventField(name="", value=EventValue.Text(escaped!take)), EventField(name="", value=EventValue.Text(exact_last + "x"))])
    report(log:format_record(LogLevel.Info, over_total, []))
    if log:enabled(LogLevel.Error, LogLevel.Debug):
        print("expensive branch should not be evaluated")
"#);
    let empty_len = r#"{"level":"INFO","target":"","message":"","fields":[]}"#.len();
    let boundary_len = empty_len + 256 + 4096 + r#"{"name":"","value":""}"#.len() + 256 + 4096;
    let fields_len = empty_len + 64 * r#"{"name":"","value":""}"#.len() + 63;
    let expected = format!(
        "{empty_len}\n{boundary_len}\ntext\nfield\nfield\n{fields_len}\nfields\nfiltered\nrecord\n65536\nrecord\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
    }
}

#[test]
fn both_redacted_markers_are_payload_free_and_keep_public_field_name() {
    let project = Project::new("log-payload-free-markers");
    project.write("app.phos", include_str!("../.dev/references/log/redacted.phos"));
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(
            output.status.success() && output.stderr.is_empty(),
            "{profile}: {output:?}"
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(
            !stdout.contains("SYNTHETIC-SECRET-NOT-FOR-LOG"),
            "{profile}"
        );
        let lines = stdout.lines().collect::<Vec<_>>();
        assert_eq!(lines.len(), 5, "{profile}: {stdout}");
        assert_eq!(
            lines[0],
            r#"LogField { name: "access_token", value: Redacted }"#
        );
        assert_eq!(
            lines[1],
            r#"{"level":"INFO","message":"public message","fields":[{"name":"access_token","value":"[REDACTED]"}]}"#
        );
        assert_eq!(
            lines[2],
            r#"EventField { name: "access_token", value: Redacted }"#
        );
        assert_eq!(
            lines[3],
            r#"{"level":"INFO","target":"worker","message":"public message","fields":[{"name":"access_token","value":"[REDACTED]"}]}"#
        );
        assert!(lines[4].contains(r#"name: "access_token", value: Redacted"#));
        for line in [lines[1], lines[3]] {
            verify_json(
                line,
                &["INFO", "public message", "access_token", "[REDACTED]"],
            );
        }
    }
}

#[test]
fn legacy_sensitive_and_payload_bearing_redacted_constructions_are_rejected() {
    let project = Project::new("log-retired-payload");
    for (name, variant) in [
        ("legacy", "LogValue.Sensitive"),
        ("simple", "LogValue.Redacted"),
        ("typed", "EventValue.Redacted"),
    ] {
        project.write("app.phos", &format!("from \"phos_libs\":dev_logging import LogValue, EventValue\n\ndef main():\n    print({variant}(\"SYNTHETIC-SECRET-NOT-FOR-LOG\"))\n"));
        for profile in ["dev", "prod"] {
            let result = project.invoke("build", &["app.phos", "-p", profile]);
            assert!(
                !result.status.success(),
                "{name} {profile}: payload-bearing variant unexpectedly compiled"
            );
            let diagnostic = String::from_utf8_lossy(&result.stderr);
            let variant_name = variant.split('.').next_back().unwrap();
            assert!(
                diagnostic.contains(variant_name),
                "{name} {profile}: {diagnostic}"
            );
        }
    }
}

#[test]
fn log_context_and_writers_handle_short_writes_and_failures() {
    let project = Project::new("log-writers");
    project.write("app.phos", include_str!("../.dev/references/log/writers.phos"));
    let prefix = r#"{"level":"INFO","target":"worker","message":"é\u000a","fields":["#;
    let time = r#"{"name":"time","value":123},"#;
    let extra = r#"{"name":"source","value":"main.phos"},{"name":"key","value":"[REDACTED]"},"#;
    let tail = r#"{"name":"key","value":true}]}"#;
    let child = format!("{prefix}{time}{extra}{tail}\n");
    let mut expected = format!(
        "Ok(true)\nOk(())\nOk(true)\nOk(true)\n{child}{prefix}{time}{tail}\n{prefix}{tail}\n\n"
    );
    for (status, data) in [
        ("Ok(true)", child.as_str()),
        ("Err(NoProgress)", ""),
        ("Err(InvalidCount)", ""),
        ("Err(WriteFailed)", "{"),
        ("Err(InvalidCount)", ""),
    ] {
        writeln!(expected, "Ok(false)\n0\n{status}\nErr(FlushFailed)\n{data}").unwrap();
    }
    expected.push_str("Err(FieldTooLong)\nErr(InvalidEvent(TextTooLong))\n0\n");
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
    }
}

#[test]
fn log_stderr_keeps_concurrent_frames_larger_than_a_pipe_buffer_intact() {
    let project = Project::new("log-parallel");
    project.write("app.phos", include_str!("../.dev/references/log/parallel.phos"));
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(out.stdout, b"8 8\n");
        let stderr = String::from_utf8(out.stderr).unwrap();
        let mut lines: Vec<_> = stderr.strip_suffix('\n').unwrap().split('\n').collect();
        lines.sort_unstable();
        assert_eq!(lines.len(), 16);
        for (index, line) in lines.iter().enumerate() {
            let target = if index < 8 { "left" } else { "right" };
            let message = "\\u000a".repeat(4096);
            let expected = format!(
                r#"{{"level":"INFO","target":"{target}","message":"{message}","fields":[]}}"#
            );
            assert_eq!(*line, expected);
        }
    }
}

#[test]
fn log_json_lines_preserve_controls_and_checked_source_and_time() {
    let project = Project::new("log-metadata");
    project.write("app.phos", include_str!("../.dev/references/log/metadata.phos"));
    let expected = concat!(
        "Ok(true)\n",
        r#"{"level":"INFO","target":"worker","message":"\\n\u000a\u0009\u0008\u000c\u000d\"\u007f\u0085\u2028\u202e","fields":["#,
        r#"{"name":"source_file","value":"main.phos"},{"name":"source_line","value":42},"#,
        r#"{"name":"time_unix_ns","value":-1},{"name":"time_unix_ns","value":"[REDACTED]"}]}"#,
        "\n\n0 2 3\nErr(InvalidTime)\nErr(InvalidTime)\n",
        "Err(InvalidSource)\nErr(InvalidSource)\nErr(Context(TooManyFields))\n1\n"
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success() && out.stderr.is_empty(), "{out:?}");
        assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
    }
}
