use crate::cli_project::Project;

fn check(tag: &str, source: &str, expected: &str) {
    let project = Project::new(tag);
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let result = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(
            result.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&result.stdout),
            expected,
            "{profile}"
        );
    }
}

#[test]
fn handbook() {
    let manual = include_str!("examples-map.md");
    let example = manual
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    check("map-example", example, "2 3 -1\nsrc/main.phos 0\n");
}

#[test]
fn callback_equality() {
    let source = include_str!("../.bench/equality.phos");
    check("map-data-equality", source, "true\ntrue\ntrue\nOk(0)\n");

    let project = Project::new("map-callback-equality");
    for (left, right, field, path) in [
        ("aa", "bb", "rows", "TreeMap.compare"),
        ("cc", "dd", "rows", "ArrayHashMap.index -> HashMap.hash_key"),
        ("ee", "ff", "groups", "StaticStringMap.equal"),
    ] {
        let data = format!("{left}.{field} == {right}.{field}");
        for operator in ["==", "!="] {
            let comparison = format!("{left} {operator} {right}");
            project.write("main.phos", &source.replace(&data, &comparison));
            for profile in ["dev", "prod"] {
                let output = project.invoke("run", &["main.phos", "-p", profile]);
                assert!(!output.status.success(), "{profile}: {comparison}");
                let error = String::from_utf8_lossy(&output.stderr);
                for expected in [
                    comparison.as_str(),
                    "Kein Vergleich",
                    path,
                    "Funktionswert",
                    "Datenfelder",
                ] {
                    assert!(
                        error.contains(expected),
                        "{profile}: {expected:?} fehlt in {error}"
                    );
                }
            }
        }
    }
}

#[test]
fn collision_chains() {
    check(
        "map-collision_chains",
        r#"import "phos_libs":data_map as map

def collide(key Str, seed Int) -> Int:
    return -1

def descending(left Str, right Str) -> Int:
    if left < right:
        return 1
    if left == right:
        return 0
    return -1

def demo() -> Result[Int, Str]:
    table := map:hash_map(collide, map:string_equal, 7, 75)?
    print(map:capacity(table), map:is_randomized(table))
    print(map:insert_bounded(table!mut, "z", 8))
    print(map:reserve(table!mut, -1, false))
    map:reserve(table!mut, 3, false)?
    print(map:insert_bounded(table!mut, "z", 1))
    print(map:insert_bounded(table!mut, "a", 2))
    print(map:insert_bounded(table!mut, "b", 3))
    print(map:insert_bounded(table!mut, "a", 4))
    print(map:insert_bounded(table!mut, "x", 5))
    stats := map:statistics(table)
    print(stats.occupied, stats.collisions, stats.histogram)
    print(map:replace_key(table!mut, 0, "a"), map:replace_key(table!mut, 0, "c"))
    print(map:index_of(table, "c"), map:index_of(table, "z"))
    print(map:at(table, -1), map:at(table, 3))
    map:sort(table!mut, descending, true)
    print(map:index_of(table, "a"), map:index_of(table, "b"))
    removed := map:swap_remove(table!mut, 0) || map:Pair("?", -1)
    print(removed.key, map:index_of(table, "a"), map:index_of(table, "b"))
    map:reserve(table!mut, 8, true)?
    map:rehash(table!mut, true)
    print(map:is_randomized(table), map:capacity(table) >= 10)
    map:rehash(table!mut, false)
    print(map:hash_insert(table!mut, "d", 9))
    map:sort(table!mut, descending, false)
    first := map:ordered_remove(table!mut, 0) || map:Pair("?", -1)
    print(first.key, map:index_of(table, "b"))
    map:shrink(table!mut)
    print(map:capacity(table), map:index_of(table, "a"))
    last := map:pop(table!mut) || map:Pair("?", -1)
    print(last.key, last.value)
    other := map:remove_key(table!mut, "b") || map:Pair("?", -1)
    print(other.value, map:pop(table!mut))
    map:reset(table!mut, false)
    print(map:capacity(table))
    map:reset(table!mut, true)
    return map:capacity(table)

def main():
    print(demo())
"#,
        r#"0 false
Err("capacity exhausted")
Err("invalid capacity")
Ok(true)
Ok(true)
Ok(true)
Ok(false)
Err("capacity exhausted")
1 2 [3, 0, 0, 1]
false true
Some(0) None
None None
Some(2) Some(1)
c Some(0) Some(1)
true true
Ok(true)
d Some(0)
2 Some(1)
a 4
3 None
2
Ok(0)
"#,
    );
}

#[test]
fn indexed_tables() {
    check(
        "map-indexed_tables",
        r#"import "phos_libs":data_map as map

def fallback() -> Int:
    print("lazy")
    return -1

def folded(left Str, right Str) -> Bool:
    return left == right or (left == "Ab" and right == "ab") or (left == "ab" and right == "Ab")

def size(value Str) -> Int:
    if value == "one":
        return 1
    return 2

def demo() -> Result[Int, Str]:
    allowed Map[Str, Bool] := {"aa": true, "bb": true}
    left := map:keywords([map:Pair("aa", 1), map:Pair("bb", 2), map:Pair("aa", 3)], allowed)?
    right := map:keywords([map:Pair("aa", 4), map:Pair("aa", 5)], allowed)?
    print(map:keywords([map:Pair("cc", 6)], allowed))
    print(map:keyword_get(left, "aa", fallback))
    print(map:keyword_get(left, "xx", fallback))
    joined := map:keyword_merge(left!take, right!take)
    names Map[Str, Bool] := {"aa": true}
    chosen := map:select(joined, names)
    for row in joined.pairs:
        print(row.key, row.value)
    print(len(chosen.pairs))
    fixed := map:static_string_map([map:Pair("Ab", 7), map:Pair("a", 9), map:Pair("木", 12)], folded)?
    print(map:static_get(fixed, "ab"), map:static_get(fixed, "abc"))
    prefix := map:longest_prefix(fixed, "abc") || map:Pair("?", -1)
    print(prefix.key, prefix.value, map:longest_prefix(fixed, "é"))
    wide := map:longest_prefix(fixed, "木材") || map:Pair("?", -1)
    print(wide.value)
    print(map:static_string_map([map:Pair("Ab", 7), map:Pair("ab", 9)], folded))
    private := map:secure_map()?
    print(map:secure_put(private!mut, "木", "one"))
    saved := map:secure_copy(private, "木") || "?"
    print(map:secure_visit(private, "木", size))
    print(map:secure_put(private!mut, "木", "two"))
    current := map:secure_copy(private, "木") || "?"
    print(saved, current, map:secure_visit(private, "?", size))
    data := map:pack([map:Pair("", -9), map:Pair("木", 44)])?
    mapped := map:mapped_table(data!take)?
    print(map:mapped_at(mapped, 0), map:mapped_get(mapped, "木"))
    print(map:mapped_at(mapped, 2), map:mapped_get(mapped, "a"))
    print(map:mapped_table([]))
    bad := map:pack([map:Pair("", 0), map:Pair("", 9)])?
    print(map:mapped_table(bad!take))
    print(map:mapped_table([72, 76, 77, 49, 1, 0, 0, 0]))
    print(map:mapped_table([72, 76, 77, 49, 0, 0, 0, 0, 9]))
    print(map:mapped_table([72, 76, 77, 49, 1, 0, 0, 0, 1, 0, 0, 0, 255, 0, 0, 0, 0, 0, 0, 0, 0]))
    print(map:mapped_table([72, 76, 77, 49, 1, 0, 0, 0, 255, 255, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0]))
    return 1

def main():
    print(demo())
"#,
        r#"Err("cc")
1
lazy
-1
bb 2
aa 4
aa 5
2
Some(7) None
Ab 7 None
12
Err("duplicate key")
Ok(true)
Some(1)
Ok(false)
one two None
Some(-9) Some(44)
None None
Err("invalid header")
Err("duplicate key")
Err("truncated row")
Err("trailing bytes")
Err("invalid UTF-8")
Err("invalid key size")
Ok(1)
"#,
    );
}

#[test]
fn move_only() {
    check(
        "map-move_only",
        r#"import "phos_libs":data_map as map

type Handle all:
    number Int

def Handle.__before_free__(self!mut):
    print("drop", self.number)

def inspect(key Str, value Handle) -> Int:
    print(key)
    return value.number

def demo():
    table Map[Str, Handle] := {}
    name := "file"
    map:insert(table!mut, name!copy, Handle(10))
    print(map:entry(table, name, inspect))
    bytes List[U8] := [0, 102, 105, 108, 101, 255]
    print(map:entry_utf8(table, bytes[1..5], inspect))
    print(map:entry_utf8(table, bytes[1..6], inspect))
    print(map:insert_new(table!mut, name!copy, Handle(11)))
    old := map:put(table!mut, name!copy, Handle(12)) || Handle(0)
    print("owned", old.number)
    removed := map:remove(table!mut, name) || Handle(0)
    print(name, removed.number, map:contains(table, name))
    again := map:remove(table!mut, name)
    match again!take:
        Some(unexpected):
            print(unexpected.number)
        None:
            print("missing")
    map:insert(table!mut, name!copy, Handle(13))
    layer Map[Str, Handle] := {"file": Handle(14)}
    map:merge(table!mut, layer!take, map:Conflict.Keep)
    map:clear(table!mut)
    print("end")

def main():
    demo()
"#,
        r#"file
Some(10)
file
Some(10)
None
drop 11
false
owned 10
file 12 false
missing
drop 14
drop 13
end
drop 12
drop 10
"#,
    );
}

#[test]
fn symbols_and_overlays() {
    check(
        "map-symbols_and_overlays",
        r#"import "phos_libs":data_map as map

def step(acc Int!read, key Str, value Int!read) -> Int:
    return acc * 10 + value

def change(key Str, value Int!read) -> Int?:
    if key == "bb":
        return None
    return value * 2

def reverse(left Str, right Str) -> Int:
    if left == right:
        return 0
    if left < right:
        return 1
    return -1

def main():
    table := map:new_string_table()
    print(map:contains(table, "aa"), map:len(table))
    aa := map:get_or_insert(table!mut, "aa", 1)
    bb := map:get_or_insert(table!mut, "aa", 9)
    print(aa.value, aa.added, bb.value, bb.added)
    pairs := [map:Pair("bb", 2), map:Pair("bb", 3), map:Pair("aa", 9)]
    map:extend(table!mut, pairs!take, map:Conflict.Keep)
    incoming Map[Str, Int] := {"aa": 4, "cc": 3}
    map:merge(table!mut, incoming!take, map:Conflict.Keep)
    print(map:keys(table), map:values(table), map:fold(table, 0, step))
    copy := map:clone(table)
    map:extend(copy!mut, [map:Pair("bb", 5), map:Pair("bb", 6)], map:Conflict.Replace)
    overlay Map[Str, Int] := {"cc": 8, "dd": 0}
    map:merge(copy!mut, overlay!take, map:Conflict.Replace)
    print(map:values(copy), map:values(table))
    sorted := map:ordered(copy, reverse)
    print(map:tree_get(sorted, "cc"), map:tree_get(sorted, "zz"), map:count(copy))
    print(len(map:tree_range(sorted, "cc", "aa", true, false)))
    for row in sorted.rows:
        print(row.key, row.value)
    for row in map:range(copy, "aa", "cc", false, true):
        print(row.key)
    print(len(map:range(copy, "aa", "aa", true, true)), len(map:range(copy, "cc", "aa", true, true)))
    print(len(map:range(copy, "bb", "bb", false, false)), len(map:range(copy, "aa", "dd", true, false)))
    map:filter_map(copy!mut, change)
    print(map:values(copy), map:contains(copy, "bb"))
    pool := map:symbols()
    print(map:intern(pool!mut, "alpha"), map:intern(pool!mut, ""), map:intern(pool!mut, "alpha"))
    layers := map:chain_map(table!take)
    map:child(layers!mut, copy!take)
    print(map:resolve(layers, "aa", 0), map:resolve(layers, "aa", 1), map:resolve(layers, "bb", 0))
    print(map:resolve(layers, "", -1), map:resolve(layers, "dd", 1))
    _ := map:parent(layers!mut)
    print(map:resolve(layers, "aa", 0), map:parent(layers!mut))
    multi := map:multi_map()
    map:add(multi!mut, "aa", 11)
    map:add(multi!mut, "aa", 12)
    print(map:get_all(multi, "aa"), map:latest(multi, "aa"))
    print(map:remove_latest(multi!mut, "aa"), map:latest(multi, "aa"))
    print(map:remove_latest(multi!mut, "aa"), map:remove_latest(multi!mut, "aa"))
    counts := map:counter()
    print(map:frequency(counts, "dd"))
    print(map:adjust(counts!mut, "bb", 3), map:adjust(counts!mut, "aa", 3), map:subtract(counts!mut, "zz", 1))
    for pair in map:most_common(counts):
        print(pair.key, pair.value)
    print(map:total(counts))
    print(map:adjust(counts!mut, "aa", 9223372036854775807), map:frequency(counts, "aa"))
    print(map:adjust(counts!mut, "dd", 9223372036854775807), map:total(counts))
"#,
        r#"false 0
1 true 1 false
["aa", "bb", "cc"] [1, 2, 3] 123
[1, 6, 8, 0] [1, 2, 3]
Some(8) None 4
2
dd 0
cc 8
bb 6
aa 1
bb
cc
1 0
0 3
[2, 16, 0] false
0 1 0
Some(2) Some(1) Some(2)
None None
Some(1) None
[12, 11] Some(12)
Some(12) Some(11)
Some(11) None
0
Ok(3) Ok(3) Ok(-1)
aa 3
bb 3
zz -1
Ok(5)
Err("count overflow") 3
Ok(9223372036854775807) Err("count overflow")
"#,
    );
}

#[test]
fn go_reference() {
    check(
        "map-go_reference",
        r#"import "phos_libs":data_map as map

def demo() -> Result[Int, Str]:
    tree := map:new_string_table()
    dense := map:hash_map(map:string_hash, map:string_equal, -5, 65)?
    for index in 0..4096:
        number := (index * 137 + index // 11) % 521
        key := f"src/{number}.hl"
        if index % 5 == 0:
            _ := map:remove(tree!mut, key)
            position := map:index_of(dense, key) || -1
            _ := map:swap_remove(dense!mut, position)
        else:
            map:insert(tree!mut, key!copy, index!copy)
            _ := map:hash_insert(dense!mut, key!take, index)?
        if index % 251 == 0:
            map:rehash(dense!mut, true)
            print(index, len(dense.rows))
    for index in 0..521:
        key := f"src/{index}.hl"
        found := map:get(tree, key) || -1
        position := map:index_of(dense, key) || -1
        row := map:at(dense, position) || map:Pair("", -1)
        direct := map:hash_get(dense, key) || -1
        if direct != row.value:
            return Err("wrong position")
        print(index, found, direct)
    copy := map:clone(tree)
    overlay Map[Str, Int] := {"src/9.hl": -2, "new": 64}
    map:merge(copy!mut, overlay!take, map:Conflict.Replace)
    for row in map:entries(copy):
        print(row.key, row.value)
    return map:len(tree)

def main():
    print(demo())
"#,
        include_str!("../.dev/references/map.txt"),
    );
}

#[test]
fn rejects_resource_clone() {
    let project = Project::new("map-invalid-copy");
    project.write(
        "main.phos",
        r#"import "phos_libs":data_map as map

type Handle all:
    number Int

def Handle.__before_free__(self!mut):
    print(self.number)

def main():
    table Map[Str, Handle] := {"file": Handle(1)}
    copy := map:clone(table)
    print(map:len(copy))
"#,
    );
    for profile in ["dev", "prod"] {
        let result = project.invoke("build", &["main.phos", "-p", profile]);
        assert!(!result.status.success());
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(
            error.contains("map:clone") && error.contains("nicht kopierbar"),
            "{error}"
        );
    }
}

#[test]
fn policies_and_limits() {
    check(
        "map-policies_and_limits",
        r#"import "phos_libs":data_map as map

def constant(key Str, seed Int) -> Int:
    return seed

def equal(left Str, right Str) -> Bool:
    if left == "a" or left == "A":
        return right == "a" or right == "A"
    return left == right

def tie(left Str, right Str) -> Int:
    return 0

def demo() -> Result[Int, Str]:
    print(map:hash_map(constant, equal, 0, 0))
    print(map:hash_map(constant, equal, 0, 101))
    dense := map:hash_map(constant, equal, 17, 100)?
    print(map:reserve(dense!mut, 9223372036854775807, true))
    print(map:hash_insert(dense!mut, "a", 1), map:hash_insert(dense!mut, "A", 2))
    print(map:hash_get(dense, "A"), len(dense.rows))
    _ := map:hash_insert(dense!mut, "b", 3)?
    _ := map:hash_insert(dense!mut, "c", 4)?
    map:sort(dense!mut, tie, true)
    print(map:index_of(dense, "a"), map:index_of(dense, "c"))
    dense.rows.reverse()
    map:reindex(dense!mut)
    print(map:index_of(dense, "a"), map:index_of(dense, "c"))
    print(map:replace_key(dense!mut, -1, "x"), map:ordered_remove(dense!mut, 3))
    print(map:swap_remove(dense!mut, -1), map:remove_key(dense!mut, "?"))
    map:reset(dense!mut, false)
    print(map:insert_bounded(dense!mut, "reuse", 5))
    print(map:index_of(dense, "a"), map:index_of(dense, "reuse"))
    map:reset(dense!mut, true)
    print(map:capacity(dense), map:contains(map:new_string_table(), ""))
    tree Map[Str, Int] := {"b": 4, "a": 2}
    single := map:ordered(tree, tie)
    print(len(single.rows), map:tree_get(single, "b"))
    counts := map:counter()
    print(map:adjust(counts!mut, "lo", -9223372036854775807 - 1))
    print(map:subtract(counts!mut, "lo", 1), map:frequency(counts, "lo"))
    return 0

def main():
    print(demo())
"#,
        r#"Err("load must be 1..100")
Err("load must be 1..100")
Err("invalid capacity")
Ok(true) Ok(false)
Some(2) 1
Some(0) Some(2)
Some(2) Some(0)
false None
None None
Ok(true)
None Some(0)
0 false
1 Some(2)
Ok(-9223372036854775808)
Err("count overflow") -9223372036854775808
Ok(0)
"#,
    );
}

#[test]
fn overlay_and_full_drain() {
    check(
        "map-overlay-drain",
        r#"import "phos_libs":data_map as map

def constant(key Str, seed Int) -> Int:
    return seed

def demo() -> Result[Int, Str]:
    base Map[Str, Str] := {"a": "original", "d": "same", "z": "old"}
    changes Map[Str, Str] := {"": "first", "a": "new", "g": "middle", "z": "last", "zz": "end"}
    expected := map:clone(base)
    map:merge(expected!mut, changes!copy, map:Conflict.Replace)
    merged Map[Str, Str] := map:overlay(base, changes!take)
    print(merged == expected, map:len(merged))
    map:clear(base!mut)
    print(map:overlay(base, merged!copy) == merged)
    print(map:overlay(merged, base!take) == merged)
    for row in map:entries(expected):
        value := map:remove(merged!mut, row.key) || "?"
        print(row.key, value)
    print(map:len(merged))
    dense := map:hash_map(constant, map:string_equal, 9, 75)?
    for index in 0..129:
        key := f"λ/{index}.phos"
        _ := map:hash_insert(dense!mut, key!copy, index)?
        _ := map:hash_insert(dense!mut, key!take, index + 10)?
    for index in 0..129:
        at := index * 17 % 129
        key := f"λ/{at}.phos"
        position := map:index_of(dense, key) || -1
        row := map:swap_remove(dense!mut, position) || map:Pair("?", -1)
        if row.key != key or row.value != at + 10 or map:hash_get(dense, key) != None:
            return Err("wrong row")
    return len(dense.rows)

def main():
    print(demo())
"#,
        "true 6\ntrue\ntrue\n first\na new\nd same\ng middle\nz last\nzz end\n0\nOk(0)\n",
    );
}

#[test]
fn symbol_word_boundaries() {
    check(
        "map-symbol-words",
        r#"import "phos_libs":data_map as map

def demo() -> Result[Int, Str]:
    table := map:hash_map(map:string_hash, map:string_equal, -17, 75)?
    keys := ["", "a", "1234567", "12345678", "123456789", "123456789abcdef", "123456789abcdefg", "123456789abcdefgh", "1234567λ", "1234567λ1234567λ", "000000000000000000000000000000000"]
    for index in 0..len(keys):
        if index in 0..len(keys):
            name := keys[index]!copy
            _ := map:hash_insert(table!mut, name!copy, index)?
            name = "overwritten"
            if map:hash_get(table, name) != None:
                return Err("aliased key")
    map:rehash(table!mut, true)
    for index in 0..len(keys):
        if index in 0..len(keys):
            value := map:hash_get(table, keys[index]) || -1
            if value != index:
                return Err("lost key")
    return len(table.rows)

def main():
    print(demo())
"#,
        "Ok(11)\n",
    );
}

#[test]
fn failed_reservations_preserve_entries() {
    check(
        "map-reserve-errors",
        r#"import "phos_libs":data_map as map

def demo() -> Result[Int, Str]:
    table := map:hash_map(map:string_hash, map:string_equal, 7, 100)?
    map:reserve(table!mut, 1, false)?
    _ := map:insert_bounded(table!mut, "src/main.phos", 7)?
    print(map:reserve(table!mut, 92233720368547758, false))
    print(map:hash_get(table, "src/main.phos"))
    print(map:reserve(table!mut, 92233720368547757, true))
    print(map:hash_get(table, "src/main.phos"))
    map:reserve(table!mut, 2, true)?
    _ := map:insert_bounded(table!mut, "new", 0)?
    return map:hash_get(table, "src/main.phos") || -1

def main():
    print(demo())
"#,
        "Err(\"invalid capacity\")\nSome(7)\nErr(\"invalid capacity\")\nSome(7)\nOk(7)\n",
    );
}
