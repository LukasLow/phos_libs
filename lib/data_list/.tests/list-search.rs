use super::cli_project::Project;

#[test]
fn search_and_order_agree_with_go_reference() {
    let project = Project::new("list-search");
    project.write("app.phos", include_str!("../.dev/references/list_search.phos"));
    let expected = include_str!("../.dev/references/list_search.expected");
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
fn unicode_strings_and_empty_slices_preserve_borrowed_data() {
    let project = Project::new("list-search-strings");
    project.write(
        "app.phos",
        r#"
import "phos_libs":data_list as list
def main():
    data := ["z", "ä", "A", "A", "🙂", ""]
    print(list:contains(data, "ä"), list:index_of(data, "A"), list:last_index_of(data, "A"))
    print(list:min(data), list:max(data), list:is_sorted(data))
    print(list:min(data[2..2]), list:max(data[2..2]), list:is_sorted(data[2..2]))
    print(data)
    list:sort(data!mut)
    print(data)
    bounds list:Bounds := list:equal_range(data, "A")
    print(list:binary_search(data, "A"), bounds.lower, bounds.upper)
    list:dedup(data!mut)
    list:reverse(data!mut)
    print(data)
"#,
    );
    let expected = "true Some(2) Some(3)\nSome(\"\") Some(\"🙂\") false\nNone None true\n[\"z\", \"ä\", \"A\", \"A\", \"🙂\", \"\"]\n[\"\", \"A\", \"A\", \"z\", \"ä\", \"🙂\"]\nSome(1) 1 3\n[\"🙂\", \"ä\", \"z\", \"A\", \"\"]\n";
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
fn reverse_transfers_nonclone_resources_without_dropping() {
    let project = Project::new("list-reverse-resource");
    project.write(
        "app.phos",
        r#"
import "phos_libs":data_list as list
type Handle all:
    id Int
def Handle.__before_free__(self!mut):
    print("drop", self.id)
def main():
    data List[Handle] := []
    list:reverse(data!mut)
    data.append(Handle(id=1))
    data.append(Handle(id=2))
    data.append(Handle(id=3))
    list:reverse(data!mut)
    print("after reverse")
    popped := list:pop(data!mut)
    match popped!take:
        Some(value):
            print("popped", value.id)
            value!drop
        None:
            print("unexpected")
    list:reverse(data!mut)
    print("after second reverse")
    for item in data:
        print("retained", item.id)
    list:clear(data!mut)
    print("after clear", len(data))
"#,
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let lines: Vec<_> = stdout.lines().collect();
        assert_eq!(
            &lines[..6],
            &[
                "after reverse",
                "popped 1",
                "drop 1",
                "after second reverse",
                "retained 2",
                "retained 3"
            ]
        );
        let mut drops = lines[6..8].to_vec();
        drops.sort_unstable();
        assert_eq!(drops, ["drop 2", "drop 3"]);
        assert_eq!(lines[8..], ["after clear 0"]);
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
    }
}
