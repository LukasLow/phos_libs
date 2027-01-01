use crate::cli_project::Project;

fn both(source: &str, expected: &str) {
    let p = Project::new("collections");
    p.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
    }
}

#[test]
fn collections_and_text() {
    both(
        r#"import "phos_libs":text_helpers as str
import "phos_libs":data_list as list
import "phos_libs":data_map as map

def main():
    text := """Grüße
世界"""
    print(text)
    print(str:trim("  Tee  "), str:contains(text, "ü"), str:len("ü"))
    names List[Str] := []
    list:append(names!mut, "Mira")
    list:append(names!mut, "Lukas")
    print(str:join(names, ","))
    scores Map[Str, Int] := {"Mira": 95, "Lukas": 70}
    map:insert(scores!mut, "Zoe", 41)
    for key, val in scores:
        print(f"{key}: {val}")
    score := map:get(scores, "Lukas") || 0
    print(map:len(scores), score)
    items := [5, 12, 20]
    print(items[1], items[1..3], items[0..=2])
    slice := items[0..2]
    last := list:get(slice, -1) || 42
    print(list:len(slice), last)
    index Int := 1
    if index in 0..len(items):
        print(items[index])
    if index in 0..list:len(items):
        value := list:get(items, index) || -1
        print(value)
    total Int := 0
    for item in items:
        total += item
        print(item)
    print(list:len(items), total)
    for name in names!take:
        print(name)
"#,
        "Grüße\n世界\nTee true 2\nMira,Lukas\nLukas: 70\nMira: 95\nZoe: 41\n3 70\n12 [12, 20] [5, 12, 20]\n2 42\n12\n12\n5\n12\n20\n3 37\nMira\nLukas\n",
    );
}

#[test]
fn borrowed_slice_and_external_mutation() {
    both(
        r#"import "phos_libs":data_list as list
def show(items List[Int], idx U16):
    if idx in 0..len(items):
        print(items[idx])

def main():
    items List[Int] := [1, 2, 3]
    view := items[1..3]
    show(view, 1)
    missing := list:get(items, 5) || 99
    print(view[0], missing)
    list:append(items!mut, 4)
    print(list:len(items))
"#,
        "3\n2 99\n4\n",
    );
    let p = Project::new("external-borrow");
    for (body, reason) in [
        (
            "view := items[0..2]\n    list:append(items!mut, 4)\n    print(len(view))",
            "borrow",
        ),
        (
            "if pos in 0..len(items):\n        list:append(items!mut, 4)\n        print(items[pos])",
            "Indexgrenze",
        ),
    ] {
        p.write("main.phos",&format!("import \"phos_libs\":data_list as list\ndef main():\n    items := [1, 2, 3]\n    pos := 1\n    {body}\n"));
        for profile in ["dev", "prod"] {
            let out = p.invoke("check", &["main.phos", "-p", profile]);
            assert!(
                !out.status.success() && String::from_utf8_lossy(&out.stderr).contains(reason),
                "{out:?}"
            );
        }
    }
}
