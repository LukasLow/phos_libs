use super::cli_project::Project;

fn profiles(project: &Project, expected: &str) {
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn context_handbook() {
    let project = Project::new("context-handbook");
    let text = include_str!("examples-code-context.md");
    let code = text
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    project.write("main.phos", code);
    profiles(&project, "worker\nparent\nOk(false)\nOk(true)\ntrue\n");
}

#[test]
fn nested_callbacks_restore_values_and_signals_on_error() {
    let project = Project::new("context-binding");
    project.write(
        "main.phos",
        r#"import "phos_libs":code_context as context
import "phos_libs":time_clock as time
import "phos_libs":time_deadline as deadline

type Guard all:
    name Str

def Guard.__before_free__(self!mut):
    print("drop", self.name)

def observe() -> Str:
    active := context:current()
    match active!take:
        Some(selected): return context:value(selected, "name") || "missing"
        None: return "outside"

def reject() -> Result[Int, Str]:
    return Err("denied")

def inner(selected context:Context) -> Result[Int, Str]:
    _guard := Guard("inner")
    print("inner", observe(), context:cancelled(selected))
    match context:current()!take:
        Some(copy):
            context:cancel(copy)
        None:
            return Err("unbound")
    print(context:cancelled(selected))
    return reject()?

def outer(selected context:Context) -> Result[Int, Str]:
    _guard := Guard("outer")
    print("outer", observe())
    base := context:root(selected.limit)
    other := context:with_value(base, "name", "nested")
    result := context:bind_callback(other, inner)
    print("restored", observe(), context:cancelled(selected), context:cancelled(other))
    return result?

def main():
    base := context:root(deadline:at(time:Instant(42, 3)))
    owner := context:with_value(base, "name", "caller")
    print(observe())
    print(context:bind_callback(owner, outer))
    print(observe(), context:cancelled(owner))
"#,
    );
    profiles(
        &project,
        "outside\nouter caller\ninner nested false\ntrue\ndrop inner\nrestored caller false true\ndrop outer\nErr(\"denied\")\noutside false\n",
    );
}

#[test]
fn deadline_and_signal_are_distinct() {
    let project = Project::new("context-check");
    project.write(
        "main.phos",
        r#"import "phos_libs":code_context as context
import "phos_libs":time_clock as time
import "phos_libs":time_deadline as deadline

def main() -> Result[None, deadline:DeadlineErr]:
    early := time:Instant(-9223372036854775807 - 1, 3)
    late := time:Instant(9223372036854775807, 3)
    parent := context:root(deadline:at(late))
    print(deadline:remaining_at(parent.limit, early))
    print(context:check_at(parent, early))
    other := context:derive(parent, deadline:at(time:Instant(12, 4)))
    match other!take:
        Err(cause): print(cause)
        Ok(_child): print("wrong")
    child := context:derive(parent, deadline:at(time:Instant(12, 3)))?
    print(context:check_at(child, time:Instant(11, 3)))
    print(context:check_at(child, time:Instant(12, 3)))
    context:cancel(parent)
    print(context:check_at(child, early))
    print(context:check_at(child, late))
    print(context:check_at(child, time:Instant(1, 4)))
    return Ok(None)
"#,
    );
    profiles(
        &project,
        "Err(Overflow)\nOk(())\nDifferentClock\nOk(())\nErr(Deadline(Expired))\nErr(Cancelled)\nErr(Deadline(Expired))\nErr(Deadline(DifferentClock))\n",
    );
}

#[test]
fn matches_go_context_under_virtual_time() {
    let project = Project::new("context-go");
    project.write(
        "main.phos",
        include_str!("../.dev/references/context/oracle.phos"),
    );
    profiles(&project, include_str!("../.dev/references/context/oracle.txt"));
}

#[test]
fn owned_children_outlive_parents_and_bindings_are_thread_local() {
    let project = Project::new("context-tasks");
    project.write(
        "main.phos",
        r#"import "phos_libs":code_context as context
import "phos_libs":time_clock as time
import "phos_libs":time_deadline as deadline

def detached() -> context:Context:
    root := context:root(deadline:at(time:Instant(10, 4)))
    parent := context:with_value(root, "key", "retained")
    return context:with_value(parent, "other", "value")

def bound() -> Bool:
    selected := context:current()
    match selected!take:
        Some(_active): return true
        None: return false

def worker(active context:Context) -> Bool:
    context:cancel(active)
    return bound()

def inside(active context:Context) -> Bool:
    wait:
        remote := worker(active)
    print(remote, bound(), context:cancelled(active))
    return bound()

def main():
    child := detached()
    inherited := context:value(child, "key") || "?"
    print(inherited, context:cancelled(child))
    print(context:bind_callback(child, inside))
    print(bound(), context:cancelled(child))
"#,
    );
    profiles(
        &project,
        "retained false\nfalse true true\ntrue\nfalse true\n",
    );
}

#[test]
fn context_ownership_forbids_implicit_signal_duplication() {
    let project = Project::new("context-owner");
    project.write(
        "main.phos",
        r#"import "phos_libs":code_context as context
import "phos_libs":time_clock as time
import "phos_libs":time_deadline as deadline

def main():
    owner := context:root(deadline:at(time:Instant(12, 4)))
    copied := owner!copy
    print(context:cancelled(copied))
"#,
    );
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(!out.status.success(), "{out:?}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains("Context") && err.contains("!copy"), "{err}");
    }
}

#[test]
fn bound_snapshot_escapes_and_sees_pending_ancestor_cancellation() {
    let project = Project::new("context-snapshot");
    project.write(
        "main.phos",
        r#"import "phos_libs":code_context as context
import "phos_libs":time_clock as time
import "phos_libs":time_deadline as deadline

def capture(selected context:Context) -> context:Context:
    saved := context:current()
    match saved!take:
        Some(active): return active!take
        None: return context:root(selected.limit)

def outer(selected context:Context) -> Result[context:Context, deadline:DeadlineErr]:
    branch := context:derive(selected, deadline:at(time:Instant(70, 5)))?
    leaf := context:with_value(branch, "label", "inner")
    saved := context:bind_callback(leaf, capture)
    match context:current()!take:
        Some(restored): print(restored.limit.expires_at.nanoseconds)
        None: print("lost")
    return saved!take

def main() -> Result[None, deadline:DeadlineErr]:
    root := context:root(deadline:at(time:Instant(90, 5)))
    owner := context:with_value(root, "first", "outer")
    saved := context:bind_callback(owner, outer)?
    first := context:value(saved, "first") || "?"
    inner := context:value(saved, "label") || "?"
    print(first, inner, saved.limit.expires_at.nanoseconds, context:cancelled(saved))
    sibling := context:derive(owner, owner.limit)?
    context:cancel(sibling)
    print(context:cancelled(saved))
    context:cancel(root)
    late := context:derive(saved, owner.limit)?
    print(context:cancelled(late), context:cancelled(saved))
    return Ok(None)
"#,
    );
    profiles(&project, "90\nouter inner 70 false\nfalse\ntrue true\n");
}

#[test]
fn borrowed_signal_cannot_create_a_second_owner() {
    // The original program printed false false true. Dropping "other"
    // released the reference still held by "base".
    let project = Project::new("context-signal");
    let source = r#"import "phos_libs":code_context as context
import "phos_libs":time_deadline as deadline
import "phos_libs":time_clock as time

def roundtrip(active context:Context) -> Bool:
    other := context:Context(deadline:at(time:Instant(110, 7)), active.signal)
    return context:cancelled(other)

def main():
    base := context:root(deadline:at(time:Instant(110, 7)))
    print(context:cancelled(base), roundtrip(base), context:cancelled(base))
"#;
    for (argument, reason) in [
        ("active.signal", "Besitz"),
        ("active.signal!copy", "nicht kopierbar"),
        ("active.signal!take", "Ausgeliehene Variable"),
        ("active.signal.value", "Signal"),
    ] {
        project.write("main.phos", &source.replace("active.signal", argument));
        for profile in ["dev", "prod"] {
            let out = project.invoke("run", &["main.phos", "-p", profile]);
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && out.stdout.is_empty(),
                "{profile}/{argument}: {out:?}"
            );
            assert!(
                err.contains(argument) && err.contains(reason),
                "{profile}/{argument}: {err}"
            );
        }
    }
}

#[test]
fn signal_identity_cannot_be_replaced_or_adopted_via_state() {
    let project = Project::new("context-signal-identity");
    // Import the state submodule explicitly to test the generated Rust API.
    // Probe its generated Rust API directly so name resolution cannot mask
    // a public tuple constructor or a raw release function.
    for (kind, statement, reason) in [
        ("def", "base.signal.value = 42", "E0594"),
        (
            "def!rs",
            "rs(base) { let _other = state::Signal(base.signal.value); }",
            "E0423",
        ),
        ("def!rs", "rs() { state::release(1); }", "E0425"),
        ("def", "base.signal.__before_free__()", "nicht manuell"),
    ] {
        project.write(
            "main.phos",
            &format!(
                r#"import "phos_libs":code_context as context
import "phos_libs":time_deadline as deadline
import "phos_libs":time_clock as time
import "phos_libs":code_context:state

{kind} probe():
    base := context:root(deadline:at(time:Instant(110, 7)))
    {statement}
    print(context:cancelled(base))

def main():
    probe()
"#
            ),
        );
        for profile in ["dev", "prod"] {
            let out = project.invoke("run", &["main.phos", "-p", profile]);
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && out.stdout.is_empty(),
                "{profile}/{statement}: {out:?}"
            );
            assert!(
                err.contains(statement) && err.contains(reason),
                "{profile}/{statement}: {err}"
            );
        }
    }
}

#[test]
fn dropping_current_and_children_preserves_live_signal_owners() {
    let project = Project::new("context-signal-drop");
    project.write(
        "main.phos",
        r#"import "phos_libs":code_context as context
import "phos_libs":time_deadline as deadline
import "phos_libs":time_clock as time

def roundtrip(active context:Context) -> Bool:
    match context:current()!take:
        Some(other):
            print(context:cancelled(other))
            other!drop
        None: return true
    match context:current()!take:
        Some(again):
            print(context:cancelled(again))
            again!drop
        None: return true
    return context:cancelled(active)

def main() -> Result[None, deadline:DeadlineErr]:
    base := context:root(deadline:at(time:Instant(110, 7)))
    print(context:bind_callback(base, roundtrip), context:cancelled(base))
    child := context:derive(base, base.limit)?
    print(context:bind_callback(child, roundtrip), context:cancelled(child))
    leaf := context:with_value(child, "job", "value")
    child!drop
    print(context:cancelled(base), context:cancelled(leaf))
    context:cancel(base)
    print(context:cancelled(leaf))
    leaf!drop
    print(context:cancelled(base))
    return Ok(None)
"#,
    );
    profiles(
        &project,
        "false\nfalse\nfalse false\nfalse\nfalse\nfalse false\nfalse false\ntrue\ntrue\n",
    );
}
