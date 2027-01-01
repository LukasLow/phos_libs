use super::cli_project::Project;

fn check(name: &str, source: &str, expected: &str) {
    let project = Project::new(name);
    project.write("app.phos", source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
    }
}

#[test]
fn deque_owns_each_resource_once() {
    check(
        "deque-resource",
        r#"import "phos_libs":data_deque as deque

type Handle all:
    id Int

def Handle.__before_free__(self!mut):
    print("drop", self.id)

def main():
    queue deque:Deque[Handle] := deque:bounded(2)
    closed deque:Deque[Handle] := deque:bounded(0)
    front := closed.push_front(Handle(id=1))
    back := closed.push_back(Handle(id=2))
    match back!take:
        Some(value):
            queue.push_back(value!take)
        None:
            print("unexpected")
    match front!take:
        Some(value):
            queue.push_front(value!take)
        None:
            print("unexpected")
    initial := queue.make_contiguous()
    for index in 0..len(initial):
        if index in 0..len(initial):
            print("initial", initial[index].id)
    rejected := queue.push_front(Handle(id=3))
    match rejected!take:
        Some(value):
            print("rejected", value.id)
            value!drop
        None:
            print("unexpected")
    deque:rotate(queue!mut, 1)
    view := queue.make_contiguous()
    for index in 0..len(view):
        if index in 0..len(view):
            print("view", view[index].id)
    last := queue.pop_back()
    match last!take:
        Some(value):
            print("last", value.id)
            value!drop
        None:
            print("unexpected")
    print("remaining", queue.size())
"#,
        concat!(
            "initial 1\ninitial 2\nrejected 3\ndrop 3\n",
            "view 2\nview 1\nlast 1\ndrop 1\nremaining 1\ndrop 2\n",
        ),
    );
}

#[test]
fn deque_matches_go_across_wraparound_and_rotation() {
    check(
        "deque-trace",
        include_str!("../.dev/references/deque.phos"),
        include_str!("../.dev/references/deque.expected"),
    );
}

#[test]
fn deque_handbook_example() {
    let source = include_str!("examples-deque.md")
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    check(
        "deque-handbook",
        source,
        "Archiv\nBericht\nAlarm\nAlarm\nBericht\nleer\n",
    );
}

#[test]
fn deque_slice_prevents_mutation_while_in_use() {
    let project = Project::new("deque-borrow");
    project.write(
        "app.phos",
        r#"import "phos_libs":data_deque as deque

def main():
    queue deque:Deque[Int] := deque:new()
    queue.push_front(1)
    view := queue.make_contiguous()
    queue.pop_front()
    print(len(view))
"#,
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(!output.status.success(), "{profile}: {output:?}");
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(diagnostic.contains("E0499"), "{profile}: {output:?}");
    }
}

#[test]
fn deque_front_growth_relocates_linearly_many_elements() {
    let project = Project::new("deque-movement");
    project.write(
        "app.phos",
        include_str!("../.dev/references/deque_bench/movement.phos"),
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
        let stdout = String::from_utf8(output.stdout).unwrap();
        let mut lines = stdout.lines();
        for width in [512, 1024, 2048] {
            let row = lines.next().unwrap();
            let counts: Vec<usize> = row
                .split_whitespace()
                .map(|field| field.parse().unwrap())
                .collect();
            assert_eq!(counts.len(), 3);
            assert_eq!(counts[0], width);
            // At most two relocations per doubling, each bounded by capacity.
            // Compare movement, never timings or exact allocation addresses.
            assert!(counts[2] < 4 * width, "{profile}: {row}");
        }
        assert!(lines.next().is_none());
    }
}

#[test]
fn deque_growing_views_keep_nonclone_order_and_drop_once() {
    let source = r#"import "phos_libs":data_deque as deque

type Ticket all:
    id Int

def Ticket.__before_free__(self!mut):
    print(self.id)

def main():
    queue deque:Deque[Ticket] := deque:bounded(65)
    for step in 0..65:
        queue.push_front(Ticket(id=step))
        view := queue.make_contiguous()
        if len(view) != step + 1:
            print("bad length")
        for index in 0..len(view):
            if index in 0..len(view):
                if view[index].id != step - index:
                    print("out of order")
    rejected := queue.push_back(Ticket(id=65))
    match rejected!take:
        Some(value):
            value!drop
        None:
            print("unexpected")
    deque:rotate(queue!mut, -9223372036854775808)
    deque:rotate(queue!mut, 9223372036854775807)
    deque:rotate(queue!mut, 1)
    while queue.size() > 0:
        item := queue.pop_front()
        match item!take:
            Some(value):
                value!drop
            None:
                print("unexpected")
                break
"#;
    let expected = (0..=65)
        .rev()
        .map(|id| format!("{id}\n"))
        .collect::<String>();
    check("deque-growing-tickets", source, &expected);
}

#[test]
fn deque_conditional_copies_preserve_order_limit_and_independence() {
    check(
        "deque-conditional-copy",
        r#"import "phos_libs":data_deque as deque

def duplicate[Item Clone](value deque:Deque[Item]) -> deque:Deque[Item]:
    return value!copy

def main():
    queue deque:Deque[Int] := deque:bounded(3)
    queue.push_back(1)
    queue.push_back(2)
    queue.push_back(3)
    discarded := queue.pop_front() || -1
    queue.push_back(4)
    print(discarded)
    cloned := duplicate(queue)
    rejected := cloned.push_front(5) || -1
    print(rejected)
    first := queue.pop_front() || -1
    last := cloned.pop_back() || -1
    queue.push_back(6)
    cloned.push_front(7)
    print(first, last)
    for _index in 0..3:
        left := queue.pop_front() || -1
        right := cloned.pop_front() || -1
        print(left, right)
    words deque:Deque[List[Str]] := deque:new()
    words.push_back(["original"])
    other := words!copy
    modified := other.pop_back() || ["bad"]
    modified.append("extra")
    original := words.pop_front() || ["bad"]
    print(original, modified)
"#,
        "1\n5\n2 4\n3 7\n4 2\n6 3\n[\"original\"] [\"original\", \"extra\"]\n",
    );
}

#[test]
fn deque_conditional_copy_rejects_resources_and_unproven_elements() {
    let project = Project::new("deque-copy-proof");
    for (source, reason) in [
        (
            r#"import "phos_libs":data_deque as deque

type Handle all:
    id Int

def Handle.__before_free__(self!mut):
    print(self.id)

def main():
    original deque:Deque[Handle] := deque:new()
    _copied := original!copy
"#,
            "__before_free__",
        ),
        (
            r#"import "phos_libs":data_deque as deque

def duplicate[Item](value deque:Deque[Item]) -> deque:Deque[Item]:
    return value!copy

def main():
    print(1)
"#,
            "Clone",
        ),
    ] {
        project.write("app.phos", source);
        for profile in ["dev", "prod"] {
            let output = project.invoke("check", &["app.phos", "-p", profile]);
            let diagnostic = String::from_utf8_lossy(&output.stderr);
            assert!(!output.status.success(), "{profile}: {output:?}");
            assert!(diagnostic.contains(reason), "{profile}: {diagnostic}");
            assert!(!diagnostic.contains("error[E"), "{profile}: {diagnostic}");
        }
    }
}
