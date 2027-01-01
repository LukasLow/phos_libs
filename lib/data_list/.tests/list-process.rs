use super::cli_project::Project;

#[test]
fn eager_list_processing_matches_go_reference() {
    let project = Project::new("list-process");
    project.write("app.phos", include_str!("../.dev/references/list_process.phos"));
    let expected = include_str!("../.dev/references/list_process.expected");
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
fn callbacks_run_once_in_order_and_short_circuit() {
    let project = Project::new("list-process-callbacks");
    project.write(
        "app.phos",
        r#"
import "phos_libs":data_list as list

def positive(value Int!read) -> Bool:
    print("predicate", value)
    return value > 0

def double(value Int!read) -> Int:
    print("map", value)
    return value * 2

def subtract(accumulator Int!read, item Int!read) -> Int:
    print("fold", accumulator, item)
    return accumulator - item

def main():
    data := [-1, 2, 0, 3]
    empty List[Int] := []
    print("any")
    print(list:any(data, positive), list:any(empty, positive))
    print("all")
    print(list:all(data, positive), list:all(empty, positive))
    print("count")
    print(list:count(data, positive), list:count(empty, positive))
    print("map")
    print(list:map(data, double), list:map(empty, double))
    print("reduce")
    print(list:reduce(data, 10, subtract), list:reduce(empty, 10, subtract))
    print("filter")
    print(list:filter(data!copy, positive))
    print("partition")
    boxes := list:partition(data!take, positive)
    print(boxes.accepted, boxes.rejected)
"#,
    );
    let expected = "any\npredicate -1\npredicate 2\ntrue false\nall\npredicate -1\nfalse true\ncount\npredicate -1\npredicate 2\npredicate 0\npredicate 3\n2 0\nmap\nmap -1\nmap 2\nmap 0\nmap 3\n[-2, 4, 0, 6] []\nreduce\nfold 10 -1\nfold 11 2\nfold 9 0\nfold 9 3\n6 10\nfilter\npredicate -1\npredicate 2\npredicate 0\npredicate 3\n[2, 3]\npartition\npredicate -1\npredicate 2\npredicate 0\npredicate 3\n[2, 3] [-1, 0]\n";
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

// Drop order within an adjacent run is deliberately not a contract.
fn normalize_drops(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut drops = Vec::new();
    for line in text.lines() {
        if line.starts_with("drop ") {
            drops.push(line.to_owned());
        } else {
            drops.sort_unstable();
            result.append(&mut drops);
            result.push(line.to_owned());
        }
    }
    drops.sort_unstable();
    result.append(&mut drops);
    result
}

#[test]
fn owned_processing_transfers_or_releases_nonclone_resources() {
    let project = Project::new("list-process-resource");
    project.write(
        "app.phos",
        r#"
import "phos_libs":data_list as list

type Handle all:
    id Int

def Handle.__before_free__(self!mut):
    print("drop", self.id)

def make(id Int) -> Handle:
    return Handle(id=id)

def id_of(value Handle) -> Int:
    return value.id

def odd(value Handle) -> Bool:
    return value.id % 2 == 1

def add(accumulator Handle, item Int!read) -> Handle:
    return make(accumulator.id + item)

def main():
    print("map")
    data List[Handle] := []
    data.append(make(1))
    data.append(make(2))
    print(list:map(data, id_of))
    print("mapped")
    list:clear(data!mut)
    print("filter")
    data.append(make(3))
    data.append(make(4))
    data.append(make(5))
    filtered := list:filter(data!take, odd)
    print(list:map(filtered, id_of))
    print("filtered")
    list:clear(filtered!mut)
    print("partition")
    part_items List[Handle] := [make(6), make(7), make(8)]
    parts := list:partition(part_items!take, odd)
    print(list:map(parts.accepted, id_of), list:map(parts.rejected, id_of))
    print("partitioned")
    parts!drop
    print("zip-short-right")
    left_items List[Handle] := [make(9), make(10), make(11)]
    right_items List[Handle] := [make(12)]
    pairs := list:zip(left_items!take, right_items!take)
    for pair in pairs:
        print("pair", pair.left.id, pair.right.id)
    print("zipped-right")
    list:clear(pairs!mut)
    print("zip-short-left")
    short_left List[Handle] := [make(13)]
    longer_right List[Handle] := [make(14), make(15)]
    pairs2 := list:zip(short_left!take, longer_right!take)
    for pair in pairs2:
        print("pair", pair.left.id, pair.right.id)
    print("zipped-left")
    list:clear(pairs2!mut)
    print("chunk")
    chunk_items List[Handle] := [make(16), make(17), make(18)]
    nested := list:chunk(chunk_items!take, 2) || []
    print("chunked", len(nested))
    flat := list:flatten(nested!take)
    print(list:map(flat, id_of))
    print("flattened")
    list:clear(flat!mut)
    print("chunk-invalid")
    invalid List[Handle] := [make(19)]
    rejected := list:chunk(invalid!take, 0)
    print(rejected)
    print("rejected")
    print("reduce")
    seed := make(20)
    folded := list:reduce([1, 2], seed!take, add)
    print("folded", folded.id)
    folded!drop
    print("done")
"#,
    );
    let expected = "map\n[1, 2]\nmapped\ndrop 1\ndrop 2\nfilter\ndrop 4\n[3, 5]\nfiltered\ndrop 3\ndrop 5\npartition\n[7] [6, 8]\npartitioned\ndrop 7\ndrop 6\ndrop 8\nzip-short-right\ndrop 10\ndrop 11\npair 9 12\nzipped-right\ndrop 9\ndrop 12\nzip-short-left\ndrop 15\npair 13 14\nzipped-left\ndrop 13\ndrop 14\nchunk\nchunked 2\n[16, 17, 18]\nflattened\ndrop 16\ndrop 17\ndrop 18\nchunk-invalid\ndrop 19\nErr(InvalidSize)\nrejected\nreduce\ndrop 20\ndrop 21\nfolded 23\ndrop 23\ndone\n";
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            normalize_drops(&String::from_utf8_lossy(&output.stdout)),
            normalize_drops(expected),
            "{profile}"
        );
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
    }
}

#[test]
fn primitive_callbacks_need_explicit_read_and_clone_is_enforced() {
    for profile in ["dev", "prod"] {
        let project = Project::new("list-process-callback-bound");
        project.write(
            "app.phos",
            r#"
import "phos_libs":data_list as list
def double(value Int) -> Int:
    return value * 2
def main():
    print(list:map([1, 2], double))
"#,
        );
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(!output.status.success(), "{profile}: {output:?}");
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(
            diagnostic.contains("E0308") && diagnostic.contains("fn pointer"),
            "{profile}: {output:?}"
        );

        project.write(
            "app.phos",
            r#"
import "phos_libs":data_list as list
type Handle all:
    id Int
def Handle.__before_free__(self!mut):
    print("drop", self.id)
def main():
    data List[Handle] := [Handle(id=1)]
    print(list:windows(data, 1, 1))
"#,
        );
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(!output.status.success(), "{profile}: {output:?}");
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(
            diagnostic.contains("Kopierbarkeit") && diagnostic.contains("Handle"),
            "{profile}: {output:?}"
        );
    }
}

#[test]
fn list_callbacks_accept_borrowed_list_items_and_accumulators() {
    // #68 types the borrowed callback adapter without cloning the input.
    let preamble = r#"
import "phos_libs":data_list as list

def size(value List[Int]!read) -> Int:
    return len(value)

def size_slice(value Slice[Int]) -> Int:
    return len(value)

def generic_size[Element](value List[Element]!read) -> Int:
    return len(value)

def large(value List[Int]!read) -> Bool:
    return len(value) > 1

def sum_lengths(accumulator Int!read, item List[Int]!read) -> Int:
    return accumulator + len(item)

def accumulate(accumulator List[Int]!read, item Int!read) -> List[Int]:
    result List[Int] := []
    for value in accumulator:
        result.append(value)
    result.append(item)
    return result

def main():
    _nested List[List[Int]] := [[1, 2], [3]]
    _seed List[Int] := []
"#;
    let cases = [
        ("map", "    print(list:map(_nested, size))\n", "[2, 1]\n"),
        (
            "map_slice",
            "    print(list:map(_nested, size_slice))\n",
            "[2, 1]\n",
        ),
        (
            "map_generic",
            "    print(list:map(_nested, generic_size))\n",
            "[2, 1]\n",
        ),
        (
            "filter",
            "    print(list:filter(_nested!take, large))\n",
            "[[1, 2]]\n",
        ),
        (
            "reduce_item",
            "    print(list:reduce(_nested, 0, sum_lengths))\n",
            "3\n",
        ),
        ("any", "    print(list:any(_nested, large))\n", "true\n"),
        ("all", "    print(list:all(_nested, large))\n", "false\n"),
        ("count", "    print(list:count(_nested, large))\n", "1\n"),
        (
            "partition",
            "    result := list:partition(_nested!take, large)\n    print(result.accepted, result.rejected)\n",
            "[[1, 2]] [[3]]\n",
        ),
        (
            "reduce_accumulator",
            "    print(list:reduce([1, 2], _seed!take, accumulate))\n",
            "[1, 2]\n",
        ),
        (
            "map_chunk",
            "    chunks := list:chunk([1, 2, 3], 2) || []\n    print(list:map(chunks, size))\n",
            "[2, 1]\n",
        ),
    ];
    // Standalone generic callback covers the same compiler boundary.
    let standalone = r#"
def apply[Item, Output](value Item, callback def(Item) -> Output) -> Output:
    return callback(value)

def size(value List[Int]!read) -> Int:
    return len(value)

def main():
    print(apply([1, 2], size))
"#;
    let project = Project::new("list-callback-abi");
    for profile in ["dev", "prod"] {
        for (case, source, expected) in cases
            .iter()
            .map(|(name, body, expected)| (*name, format!("{preamble}{body}"), *expected))
            .chain(std::iter::once((
                "standalone",
                standalone.to_owned(),
                "2\n",
            )))
        {
            project.write("app.phos", &source);
            let output = project.invoke("run", &["app.phos", "-p", profile]);
            assert!(output.status.success(), "{profile}/{case}: {output:?}");
            assert_eq!(
                String::from_utf8_lossy(&output.stdout),
                expected,
                "{profile}/{case}"
            );
            assert!(output.stderr.is_empty(), "{profile}/{case}: {output:?}");
        }
    }
}

#[test]
fn nested_lists_work_outside_generic_borrowed_callback_boundary() {
    // Positive controls: direct borrowed calls, processing chunk results
    // without cloning, list-valued callback results, and ordinary calls
    // with an owned list result can already compile.
    let project = Project::new("list-nested-direct");
    project.write(
        "app.phos",
        r#"
import "phos_libs":data_list as list

def size(value List[Int]!read) -> Int:
    return len(value)

def size_slice(value Slice[Int]) -> Int:
    return len(value)

def generic_size[Element](value List[Element]!read) -> Int:
    return len(value)

def wrap(value Int!read) -> List[Int]:
    return [value]

def accumulate(accumulator List[Int]!read, item Int!read) -> List[Int]:
    result List[Int] := []
    for value in accumulator:
        result.append(value)
    result.append(item)
    return result

def main():
    nested List[List[Int]] := [[1, 2], [3]]
    for group in nested:
        print(size(group), size_slice(group), generic_size(group))
    chunks := list:chunk([1, 2, 3], 2) || []
    lengths List[Int] := []
    for group in chunks:
        lengths.append(size(group))
    print(lengths)
    print(chunks)
    print(list:map([1, 2], wrap))
    print(list:flatten(list:map([1, 2], wrap)))
    seed List[Int] := [4]
    print(accumulate(seed, 5), seed)
"#,
    );
    let expected = "2 2 2\n1 1 1\n[2, 1]\n[[1, 2], [3]]\n[[1], [2]]\n[1, 2]\n[4, 5] [4]\n";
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
