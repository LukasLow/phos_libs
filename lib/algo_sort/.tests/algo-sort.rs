use crate::cli_project::Project;

fn run(project: &Project, profile: &str) -> String {
    let output = project.invoke("run", &["app.phos", "-p", profile]);
    assert!(output.status.success(), "{profile}: {output:?}");
    assert!(output.stderr.is_empty(), "{profile}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn matches_go_in_both_profiles() {
    let project = Project::new("algo-sort");
    project.write("app.phos", include_str!("../.dev/references/algo_sort.phos"));
    for profile in ["dev", "prod"] {
        assert_eq!(
            run(&project, profile),
            include_str!("../.dev/references/algo_sort.expected"),
            "{profile}"
        );
    }
}

#[test]
fn long_runs_and_duplicate_keys() {
    let project = Project::new("algo-sort-runs");
    project.write(
        "app.phos",
        r#"
import "phos_libs":algo_sort as sort
import "phos_libs":data_list as list

def bucket(value Int!read) -> Int:
    return value % 23

def main():
    data List[Int] := []
    for index in 0..4097:
        data.append((index * 7919) % 4097)
    keys := data!copy
    sort:sort_by_key(keys!mut, bucket)
    print(keys)
    natural := data!copy
    sort:sort(natural!mut)
    print(natural)
    duplicates := list:map(data, bucket)
    sort:sort(duplicates!mut)
    print(duplicates)
    sort:quick_sort(data!mut)
    print(data)
    data.reverse()
    sort:heap_sort(data!mut)
    print(data)
    sort:shuffle(data!mut, 1) || 0
    sort:merge_sort(data!mut)
    print(data)
"#,
    );
    let mut keys: Vec<_> = (0..4097).map(|i| (i * 7919) % 4097).collect();
    keys.sort_by_key(|i| i % 23);
    let sorted: Vec<_> = (0..4097).collect();
    let duplicates: Vec<_> = keys.iter().map(|value| value % 23).collect();
    let expected =
        format!("{keys:?}\n{sorted:?}\n{duplicates:?}\n{sorted:?}\n{sorted:?}\n{sorted:?}\n");
    for profile in ["dev", "prod"] {
        let actual = run(&project, profile);
        assert!(
            actual == expected,
            "{profile}: first mismatch at byte {:?}",
            actual
                .bytes()
                .zip(expected.bytes())
                .position(|(a, b)| a != b)
        );
    }
}

#[test]
fn cached_ties_preserve_every_id() {
    let project = Project::new("algo-sort-ties");
    project.write(
        "app.phos",
        r#"
import "phos_libs":algo_sort as sort

def rare(id Int!read) -> Bool:
    return id == 16384

def alternating(id Int!read) -> Int:
    return id % 2

def single_tail(id Int!read) -> Int:
    if id == 32767:
        return 2
    if id == 16384:
        return 1
    return 0

def alternating_tail(id Int!read) -> Int:
    if id == 32767:
        return 2
    return id % 2

def main():
    ids List[Int] := []
    for index in 0..32768:
        ids.append(index)
    single := ids!copy
    sort:sort_by_key(single!mut, rare)
    print(single)
    tail := ids!copy
    sort:sort_by_key(tail!mut, single_tail)
    print(tail)
    both := ids!copy
    sort:sort_by_key(both!mut, alternating_tail)
    print(both)
    sort:sort_by_key(ids!mut, alternating)
    print(ids)
"#,
    );
    let single: Vec<_> = (0..16384).chain(16385..32768).chain([16384]).collect();
    let alternating: Vec<_> = (0..32768).step_by(2).chain((1..32768).step_by(2)).collect();
    let tail: Vec<_> = (0..16384)
        .chain(16385..32767)
        .chain([16384, 32767])
        .collect();
    // ID 32767 was already the final odd ID in the alternating case.
    let expected = format!("{single:?}\n{tail:?}\n{alternating:?}\n{alternating:?}\n");
    for profile in ["dev", "prod"] {
        assert!(
            run(&project, profile) == expected,
            "{profile}: unstable IDs"
        );
    }
}

#[test]
fn nonclone_values_and_projection_order() {
    let project = Project::new("algo-sort-owners");
    project.write(
        "app.phos",
        r#"
import "phos_libs":algo_sort as sort
import "phos_libs":data_list as list

type Handle all:
    id Int

def Handle.__before_free__(self!mut):
    print("drop", self.id)

def identity(value Handle) -> Int:
    return value.id

def group(value Handle) -> Int:
    print("key", value.id)
    return value.id % 2

def less(left Handle, right Handle) -> Bool:
    return left.id % 2 < right.id % 2

def main():
    values List[Handle] := []
    for index in [3, 4, 1, 2, 5]:
        values.append(Handle(id=index))
    sort:sort_by_key(values!mut, group)
    print(list:map(values, identity))
    values.reverse()
    sort:stable_sort_by(values!mut, less)
    print(list:map(values, identity))
    sort:shuffle(values!mut, 42) || 0
    sort:sort_by(values!mut, less)
    print(sort:is_sorted_by(values, less))
    sort:sort_unstable_by_key(values!mut, identity)
    print(list:map(values, identity))
    print("release")
    list:clear(values!mut)
"#,
    );
    for profile in ["dev", "prod"] {
        let result = run(&project, profile);
        let (before, after) = result.split_once("release\n").unwrap();
        assert_eq!(
            before,
            "key 3\nkey 4\nkey 1\nkey 2\nkey 5\n[4, 2, 3, 1, 5]\n[2, 4, 5, 1, 3]\ntrue\n[1, 2, 3, 4, 5]\n"
        );
        let mut drops: Vec<_> = after.lines().collect();
        drops.sort_unstable();
        assert_eq!(drops, ["drop 1", "drop 2", "drop 3", "drop 4", "drop 5"]);
    }
}

#[test]
fn grouped_nonclone_values_and_late_fallback() {
    use std::fmt::Write;
    let project = Project::new("algo-sort-groups");
    project.write(
        "app.phos",
        r#"
import "phos_libs":algo_sort as sort
import "phos_libs":data_list as list

type Handle all:
    id Int

def Handle.__before_free__(self!mut):
    print("drop", self.id)

def identity(value Handle) -> Int:
    return value.id

def group(value Handle) -> Int:
    print("key", value.id)
    return value.id % 8

def extra(value Handle) -> Int:
    print("key", value.id)
    if value.id == 0:
        return 8
    return value.id % 8

def main():
    rows List[Handle] := []
    for id in 0..64:
        rows.append(Handle(id=id))
    sort:sort_by_key(rows!mut, group)
    print(list:map(rows, identity))
    sort:sort_by_key(rows!mut, extra)
    print(list:map(rows, identity))
    print("release")
    list:clear(rows!mut)
"#,
    );
    // Eight groups fit. The ninth is discovered only at the first ID,
    // after the backwards scan has linked all 63 other entries.
    let mut ids: Vec<_> = (0..64).collect();
    let mut expected = String::new();
    for extra in [false, true] {
        for id in &ids {
            writeln!(expected, "key {id}").unwrap();
        }
        ids.sort_by_key(|&id| if extra && id == 0 { 8 } else { id % 8 });
        writeln!(expected, "{ids:?}").unwrap();
    }
    for profile in ["dev", "prod"] {
        let result = run(&project, profile);
        let (before, after) = result.split_once("release\n").unwrap();
        assert_eq!(before, expected, "{profile}");
        let mut drops: Vec<i32> = after
            .lines()
            .map(|s| s.strip_prefix("drop ").unwrap().parse().unwrap())
            .collect();
        drops.sort_unstable();
        assert_eq!(drops, (0..64).collect::<Vec<_>>(), "{profile}");
    }
}

#[test]
fn prefix_merges_stably_across_group_limits() {
    use std::fmt::Write;
    let project = Project::new("algo-sort-prefix");
    let mut source = String::from(
        r#"
import "phos_libs":algo_sort as sort
import "phos_libs":data_list as list

type Row all:
    id Int
    rank Int

def rank(row Row) -> Int:
    return row.rank

def identity(row Row) -> Int:
    return row.id

def check(size Int, limit Int, special Int, extra Int):
    rows List[Row] := []
    for id in 0..size:
        value := (id % limit) * 2
        if id == special:
            value = extra
        rows.append(Row(id=id, rank=value))
    sort:sort_by_key(rows!mut, rank)
    print(list:map(rows, identity))

def descending(size Int):
    rows List[Row] := []
    for id in 0..size:
        rows.append(Row(id=id, rank=(size - id) // 2))
    sort:sort_by_key(rows!mut, rank)
    print(list:map(rows, identity))

def main():
"#,
    );
    let mut expected = String::new();
    for size in [15, 16, 17, 63, 64, 65, 255, 256, 257, 1023, 1024, 1025] {
        let limit = 1 << (i32::ilog2(size) / 2);
        // Ties span the cut. The extra key sorts before, between or
        // after the groups and can first appear anywhere in the scan.
        for (case, position) in [0, size / 2, size - 1].into_iter().enumerate() {
            let extra = [-1, 3, 2 * limit + 1][case];
            writeln!(source, "    check({size}, {limit}, {position}, {extra})").unwrap();
            let mut ids: Vec<_> = (0..size).collect();
            ids.sort_by_key(|&id| {
                if id == position {
                    extra
                } else {
                    id % limit * 2
                }
            });
            writeln!(expected, "{ids:?}").unwrap();
        }
    }
    // A nonincreasing sequence with ties must not take the reversal shortcut.
    writeln!(source, "    descending(257)").unwrap();
    let mut ids: Vec<_> = (0..257).collect();
    ids.sort_by_key(|&id| (257 - id) / 2);
    writeln!(expected, "{ids:?}").unwrap();
    project.write("app.phos", &source);
    for profile in ["dev", "prod"] {
        assert!(
            run(&project, profile) == expected,
            "{profile}: prefix merge"
        );
    }
}

#[test]
fn rejects_non_boolean_ordering() {
    let project = Project::new("algo-sort-bad-order");
    project.write(
        "app.phos",
        r#"
import "phos_libs":algo_sort as sort

def wrong(left Int!read, right Int!read) -> Int:
    return left - right

def main():
    data := [1, 2]
    sort:sort_by(data!mut, wrong)
"#,
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("sort:sort_by"),
            "{profile}: {output:?}"
        );
    }
}

#[test]
fn handbook_example() {
    let project = Project::new("algo-sort-docs");
    let page = include_str!("examples-algo-sort.md");
    let block = |marker| {
        page.split_once(marker)
            .unwrap()
            .1
            .split_once("```")
            .unwrap()
            .0
    };
    project.write("app.phos", block("```phos\n"));
    for profile in ["dev", "prod"] {
        assert_eq!(run(&project, profile), block("```text\n"), "{profile}");
    }
}
