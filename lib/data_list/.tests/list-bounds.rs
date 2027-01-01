use super::cli_project::Project;
use std::fmt::{Debug, Write};

fn assert_bounds<T: Ord + Debug>(
    source: &mut String,
    name: &str,
    items: &[T],
    targets: &[T],
    item_type: &str,
) -> usize {
    writeln!(source, "    {name} List[{item_type}] := {items:?}").unwrap();
    for (number, target) in targets.iter().enumerate() {
        // Independent linear reference, not binary search or partition_point.
        let lower = items.iter().filter(|item| *item < target).count();
        let upper = items.iter().filter(|item| *item <= target).count();
        writeln!(
            source,
            "    target_{name}_{number} {item_type} := {target:?}"
        )
        .unwrap();
        writeln!(
            source,
            "    print(list:lower_bound({name}!read, target_{name}_{number}!read) == {lower})\n    print(list:upper_bound({name}!read, target_{name}_{number}!read) == {upper})\n    print(target_{name}_{number} == {target:?})"
        )
        .unwrap();
    }
    if items.is_empty() {
        writeln!(source, "    print(len({name}) == 0)").unwrap();
    } else {
        writeln!(source, "    print({name} == {items:?})").unwrap();
    }
    targets.len() * 3 + 1
}

#[test]
fn sorted_bounds_match_linear_reference() {
    let mut source = String::from("import \"phos_libs\":data_list as list\n\ndef main():\n");
    let mut checks = 0;
    let mut state = 0x7ad4_19ba_5830_2371_u64;
    let mut next = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        state >> 32
    };
    let ints = [-100, -16, -1, 0, 1, 16, 100];
    let alphabet = ["", "A", "a", "aa", "b", "ä", "é", "世界", "🙂"];
    let words = ["", "A", "Z", "a", "ab", "ä", "世界", "🙂", "🚀"];
    for index in 0..20 {
        let size = if index < 3 {
            index
        } else {
            (next() % 65) as usize
        };
        let mut values: Vec<i64> = (0..size).map(|_| (next() % 33) as i64 - 16).collect();
        values.sort();
        checks += assert_bounds(&mut source, &format!("ints_{index}"), &values, &ints, "Int");
        let size = if index < 3 {
            index
        } else {
            (next() % 45) as usize
        };
        let mut values: Vec<&str> = (0..size).map(|_| alphabet[(next() % 9) as usize]).collect();
        values.sort();
        checks += assert_bounds(
            &mut source,
            &format!("words_{index}"),
            &values,
            &words,
            "Str",
        );
    }
    checks += assert_bounds(&mut source, "equal_ints", &[5_i64; 129], &[4, 5, 6], "Int");
    checks += assert_bounds(
        &mut source,
        "equal_words",
        &["a"; 129],
        &["", "a", "aa"],
        "Str",
    );
    source.push_str(
        "    borrowed := [99, -2, 1, 1, 3, -99]\n    print(list:lower_bound(borrowed[1..5], 1) == 1)\n    print(list:upper_bound(borrowed[1..5], 1) == 3)\n    print(list:lower_bound(borrowed[1..1], 1) == 0)\n    print(list:upper_bound(borrowed[5..5], 1) == 0)\n    print(borrowed == [99, -2, 1, 1, 3, -99])\n    text := [\"z\", \"a\", \"a\", \"b\", \"\"]\n    needle := \"a\"\n    print(list:lower_bound(text[1..4], needle!read) == 0)\n    print(list:upper_bound(text[1..4], needle!read) == 2)\n    print(text == [\"z\", \"a\", \"a\", \"b\", \"\"])\n    print(needle == \"a\")\n",
    );
    checks += 9;
    source.push_str(
        "    window Slice[Int] := borrowed[1..5]\n    print(list:lower_bound(window, 1) == 1)\n    print(list:upper_bound(window[1..3], 1) == 2)\n    print(len(window) == 4)\n",
    );
    checks += 3;
    let expected = "true\n".repeat(checks);
    let project = Project::new("list-bounds");
    project.write("app.phos", &source);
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
fn long_duplicate_runs_match_known_bounds() {
    // Generate long inputs at runtime, avoiding megabytes of source literals.
    let project = Project::new("list-long-duplicates");
    let source = r#"import "phos_libs":data_list as list

def check_bounds(items Slice[Int], zero_end Int, one_end Int, size Int):
    print(list:lower_bound(items, -1) == 0)
    print(list:upper_bound(items, -1) == 0)
    print(list:lower_bound(items, 0) == 0)
    print(list:upper_bound(items, 0) == zero_end)
    print(list:lower_bound(items, 1) == zero_end)
    print(list:upper_bound(items, 1) == one_end)
    print(list:lower_bound(items, 2) == one_end)
    print(list:upper_bound(items, 2) == size)
    print(list:lower_bound(items, 3) == size)
    print(list:upper_bound(items, 3) == size)

def check_layout(size Int, zero_end Int, one_end Int):
    data List[Int] := [99]
    for index in 0..size:
        if index < zero_end:
            data.append(0)
        elseif index < one_end:
            data.append(1)
        else:
            data.append(2)
    data.append(-99)
    finish := size + 1
    check_bounds(data[1..finish], zero_end, one_end, size)
    print(len(data) == size + 2)
    first := 0
    if first in 0..len(data):
        if finish in 0..len(data):
            print(data[first] == 99 and data[finish] == -99)
        else:
            print(false)
    else:
        print(false)

def main():
    for size in [131071, 131072, 131073]:
        check_layout(size, 0, size)
        check_layout(size, size - 2, size - 1)
        check_layout(size, 1, 2)
        check_layout(size, 1, size - 1)
"#;
    project.write("app.phos", source);
    let expected = "true\n".repeat(3 * 4 * 12);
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
