use super::cli_project::Project;

fn check(tag: &str, source: &str, expected: &str) {
    let project = Project::new(tag);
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
fn reuse() {
    check(
        "handlemap-reuse",
        r#"
import "phos_libs":data_handlemap as handlemap

def main():
    table handlemap:HandleMap[Int, U16] := handlemap:dynamic16()
    zero U16 := 0
    old := handlemap:insert(table!mut, 7) || handlemap:Key(zero)
    value := handlemap:get(table, old) || -1
    removed := handlemap:remove(table!mut, old) || -1
    print(value)
    print(removed)
    # Even a key with the next generation must miss before reuse.
    upcoming := handlemap:Key(old.bits + 256)
    print(handlemap:valid(table, upcoming), len(handlemap:keys(table)))
    missing := handlemap:get(table, upcoming) || -1
    duplicate := handlemap:remove(table!mut, upcoming) || -1
    print(missing, duplicate, handlemap:size(table))
    fresh := handlemap:insert(table!mut, 8) || old
    current := handlemap:get(table, fresh) || -1
    print(handlemap:valid(table, old), current)
"#,
        "7\n7\nfalse 0\n-1 -1 0\nfalse 8\n",
    );
}

#[test]
fn resources() {
    check(
        "handlemap-resources",
        r#"
import "phos_libs":data_handlemap as handlemap

type Resource all:
    id Int

def Resource.__before_free__(self!mut):
    print("drop", self.id)

def display(key handlemap:Key[U32]!read, value Resource!read):
    print("visit", key.bits, value.id)

def main():
    table handlemap:HandleMap[Resource, U32] := handlemap:fixed32(1) || handlemap:dynamic32()
    zero U32 := 0
    key := handlemap:insert(table!mut, Resource(1)) || handlemap:Key(zero)
    rejected := handlemap:insert(table!mut, Resource(2))
    match rejected!take:
        Ok(other):
            print("unexpected", other.bits)
        Err(item):
            print("rejected", item.id)
            item!drop
    handlemap:visit(table, display)
    value := handlemap:remove(table!mut, key)
    match value!take:
        Some(item):
            print("removed", item.id)
            item!drop
        None:
            print("missing")
    handlemap:visit(table, display)
    fresh := handlemap:insert(table!mut, Resource(3)) || key
    stale := handlemap:remove(table!mut, key)
    print(stale == None, handlemap:valid(table, fresh), len(handlemap:keys(table)))
    handlemap:visit(table, display)
    print("before table drop")
    table!drop
    print("done")
"#,
        "rejected 2\ndrop 2\nvisit 65536 1\nremoved 1\ndrop 1\ntrue true 1\nvisit 131072 3\nbefore table drop\ndrop 3\ndone\n",
    );
}

#[test]
fn state_machine() {
    // The oracle stores issued keys forever, marks removals by timestamp and
    // scans the history for the most recently vacated index. No free list.
    use std::collections::BTreeMap;
    use std::fmt::Write;

    let mut source = String::from("import \"phos_libs\":data_handlemap as handlemap\n\ndef main():\n");
    let mut expected = String::new();
    for width in [16, 32, 64] {
        let stride = 1_u64 << (width / 2);
        let mut history = BTreeMap::<u64, (usize, Option<usize>)>::new();
        let mut operations = Vec::new();
        let mut inputs = Vec::new();
        let mut seed = 193_u64;
        for step in 1..=384 {
            seed = (seed * 48271) % 2147483647;
            let mut live = BTreeMap::new();
            let mut vacant = BTreeMap::new();
            for (&key, &(value, removed)) in &history {
                if let Some(time) = removed {
                    vacant.insert(key % stride, (time, key));
                } else {
                    live.insert(key % stride, (key, value));
                }
            }
            vacant.retain(|index, _| !live.contains_key(index));
            let op = if step <= 10 { 0 } else { seed % 5 };
            let pick = |length: usize| (seed as usize / 5) % length.max(1);
            let input = match op {
                2 | 3 if !live.is_empty() => live.values().nth(pick(live.len())).unwrap().0,
                4 if step & 1 == 0 => stride + 7, // outside the fixed table
                _ => *history.keys().nth(pick(history.len())).unwrap_or(&0),
            };
            operations.push(op);
            inputs.push(input);
            match op {
                0 | 1 => {
                    let key = if live.len() == 7 {
                        0
                    } else if let Some(&(_, previous)) = vacant.values().max() {
                        previous + stride
                    } else {
                        stride + live.len() as u64
                    };
                    if key != 0 {
                        assert!(history.insert(key, (step, None)).is_none());
                    }
                    writeln!(expected, "insert {key}").unwrap();
                }
                2 | 4 => {
                    let value = history.get(&input).copied().filter(|v| v.1.is_none());
                    if value.is_some() {
                        history.get_mut(&input).unwrap().1 = Some(step);
                    }
                    writeln!(expected, "remove {}", value.map_or(0, |v| v.0)).unwrap();
                }
                _ => writeln!(
                    expected,
                    "get {}",
                    history
                        .get(&input)
                        .filter(|v| v.1.is_none())
                        .map_or(0, |v| v.0)
                )
                .unwrap(),
            }
            let mut snapshot: Vec<_> = history
                .iter()
                .filter(|(_, (_, time))| time.is_none())
                .collect();
            snapshot.sort_by_key(|(key, _)| **key % stride);
            writeln!(expected, "{} {} 7", snapshot.len(), 7 - snapshot.len()).unwrap();
            for (key, (value, _)) in snapshot {
                writeln!(expected, "{key} {value} true").unwrap();
            }
        }
        let block = r#"
    tableWIDTH handlemap:HandleMap[Int, UWIDTH] := handlemap:fixedWIDTH(7) || handlemap:dynamicWIDTH()
    opsWIDTH List[Int] := OPERATIONS
    inputsWIDTH List[UWIDTH] := INPUTS
    zeroWIDTH UWIDTH := 0
    for pos in 0..len(opsWIDTH):
        if pos in 0..len(opsWIDTH):
            if pos in 0..len(inputsWIDTH):
                op := opsWIDTH[pos]
                query := handlemap:Key(inputsWIDTH[pos])
                if op < 2:
                    added := handlemap:insert(tableWIDTH!mut, pos + 1) || handlemap:Key(zeroWIDTH)
                    print("insert", added.bits)
                elseif op == 3:
                    found := handlemap:get(tableWIDTH, query) || 0
                    print("get", found)
                else:
                    removed := handlemap:remove(tableWIDTH!mut, query) || 0
                    print("remove", removed)
                print(handlemap:size(tableWIDTH), handlemap:remaining(tableWIDTH), handlemap:capacity(tableWIDTH))
                snapshot := handlemap:keys(tableWIDTH)
                for key in snapshot:
                    value := handlemap:get(tableWIDTH, key) || 0
                    print(key.bits, value, handlemap:valid(tableWIDTH, key))
"#;
        source.push_str(
            &block
                .replace("WIDTH", &width.to_string())
                .replace("OPERATIONS", &format!("{operations:?}"))
                .replace("INPUTS", &format!("{inputs:?}")),
        );
    }
    check("handlemap-model", &source, &expected);
}

#[test]
fn bounds_and_retirement() {
    // All nonzero generations of all 256 slots, in order. Catch a repeated
    // word even when the previous occupant disappeared many operations ago.
    let mut source = String::from(
        r#"
import "phos_libs":data_handlemap as handlemap

def!rs advance(table handlemap:HandleMap[Int, U64]!mut):
    rs(table) { table.slots[0].generation = 4294967294; }

def main():
    small handlemap:HandleMap[Int, U16] := handlemap:dynamic16()
    zero U16 := 0
    base U16 := 0
    failures := 0
    for index in 0..256:
        first := handlemap:Key(base + 256)
        expected := base
        for generation in 1..256:
            expected += 256
            current := handlemap:insert(small!mut, generation) || handlemap:Key(zero)
            if current.bits != expected or not handlemap:valid(small, current):
                failures += 1
            if generation > 1 and handlemap:valid(small, first):
                failures += 1
            removed := handlemap:remove(small!mut, current) || -1
            if removed != generation or handlemap:valid(small, current):
                failures += 1
        if handlemap:remaining(small) != 255 - index:
            failures += 1
        base += 1
    denied := handlemap:insert(small!mut, 8) || handlemap:Key(zero)
    print(failures, denied.bits, handlemap:size(small), handlemap:capacity(small), len(handlemap:keys(small)))
    medium handlemap:HandleMap[Int, U32] := handlemap:fixed32(1) || handlemap:dynamic32()
    blank U32 := 0
    for step in 1..65536:
        current := handlemap:insert(medium!mut, step) || handlemap:Key(blank)
        removed := handlemap:remove(medium!mut, current) || -1
        if removed != step:
            failures += 1
    retired := medium!copy
    blocked := handlemap:insert(retired!mut, 9) || handlemap:Key(blank)
    print(blocked.bits, handlemap:remaining(retired), handlemap:capacity(retired))
    exhausted := handlemap:insert(medium!mut, 8) || handlemap:Key(blank)
    print(failures, exhausted.bits, handlemap:remaining(medium), handlemap:capacity(medium))
    large handlemap:HandleMap[Int, U64] := handlemap:dynamic64()
    empty U64 := 0
    first_key := handlemap:insert(large!mut, 1) || handlemap:Key(empty)
    # White-box setup to avoid four billion removals.
    advance(large!mut)
    before U64 := 4294967294
    penultimate := handlemap:Key(before << 32)
    result := handlemap:remove(large!mut, penultimate) || -1
    last := handlemap:insert(large!mut, 2) || first_key
    final_value := handlemap:remove(large!mut, last) || -1
    next_key := handlemap:insert(large!mut, 3) || first_key
    print(result, last.bits, final_value, next_key.bits, handlemap:remaining(large))
    print(handlemap:valid(large, first_key), handlemap:valid(large, last), handlemap:valid(large, next_key))
"#,
    );
    let mut expected = String::from(
        "0 0 0 0 0\n0 0 0\n0 0 0 0\n1 18446744069414584320 2 4294967297 4294967294\nfalse false true\n",
    );
    for width in [16, 32, 64] {
        let limit = 1_u64 << (width / 2);
        let block = r#"
    negativeWIDTH handlemap:HandleMap[Int, UWIDTH]? := handlemap:fixedWIDTH(-1)
    oversizedWIDTH handlemap:HandleMap[Int, UWIDTH]? := handlemap:fixedWIDTH(OVER)
    nullWIDTH handlemap:HandleMap[Int, UWIDTH] := handlemap:fixedWIDTH(0) || handlemap:dynamicWIDTH()
    noneWIDTH UWIDTH := 0
    failedWIDTH := handlemap:insert(nullWIDTH!mut, 1) || handlemap:Key(noneWIDTH)
    print(negativeWIDTH == None, oversizedWIDTH == None, failedWIDTH.bits, handlemap:remaining(nullWIDTH))
    dynamicWIDTH handlemap:HandleMap[Int, UWIDTH] := handlemap:dynamicWIDTH()
    print(handlemap:capacity(dynamicWIDTH), handlemap:remaining(dynamicWIDTH))
    oneWIDTH UWIDTH := 1
    highWIDTH := oneWIDTH << HALF
    outsideWIDTH := handlemap:Key(highWIDTH | (highWIDTH - 1))
    firstWIDTH := handlemap:insert(dynamicWIDTH!mut, 5) || outsideWIDTH
    missingWIDTH := handlemap:get(dynamicWIDTH, outsideWIDTH) || -1
    print(firstWIDTH.bits, missingWIDTH, handlemap:valid(dynamicWIDTH, handlemap:Key(noneWIDTH)))
"#;
        source.push_str(
            &block
                .replace("WIDTH", &width.to_string())
                .replace("OVER", &(limit + 1).to_string())
                .replace("HALF", &(width / 2).to_string()),
        );
        expected.push_str(&format!("true true 0 0\n0 {limit}\n{limit} -1 false\n"));
    }
    check("handlemap-bounds", &source, &expected);
}

#[test]
fn handbook_examples() {
    let mut examples = include_str!("examples-handlemap.md")
        .split("```phos\n")
        .skip(1)
        .map(|part| part.split_once("```").unwrap().0);
    check(
        "handlemap-jobs",
        examples.next().unwrap(),
        "Post false\nfehlt Paket 1\n",
    );
    check(
        "handlemap-full",
        examples.next().unwrap(),
        "voll 20 0\n10\n",
    );
    assert!(examples.next().is_none());
}

#[test]
fn fixed_storage_and_maximum_index() {
    // The full fixed buffer must remain at its original address, including
    // when the final slot is reused. Inspect its actual allocation separately
    // from the logical capacity exposed by the API.
    let mut source = String::from("import \"phos_libs\":data_handlemap as handlemap\n");
    let mut main = String::from("\ndef main():\n");
    for (width, limit) in [(16, 256), (32, 65536), (64, 4096)] {
        let probe = r#"
def!rs key_sizeWIDTH(key handlemap:Key[UWIDTH]) -> Int:
    return rs(key) -> Int { std::mem::size_of_val(key) as i64 }

def!rs bufferWIDTH(table handlemap:HandleMap[Int, UWIDTH]) -> Usize:
    return rs(table) -> Usize { table.slots.as_ptr() as usize }
"#;
        source.push_str(&probe.replace("WIDTH", &width.to_string()));
        let block = r#"
    fixedWIDTH handlemap:HandleMap[Int, UWIDTH] := handlemap:fixedWIDTH(LIMIT) || handlemap:dynamicWIDTH()
    copyWIDTH := fixedWIDTH!copy
    print(handlemap:capacity(copyWIDTH) == LIMIT, bufferWIDTH(copyWIDTH) != bufferWIDTH(fixedWIDTH))
    addressWIDTH := bufferWIDTH(fixedWIDTH)
    bitsWIDTH UWIDTH := 0
    keyWIDTH := handlemap:Key(bitsWIDTH)
    for index in 0..LIMIT:
        keyWIDTH = handlemap:insert(fixedWIDTH!mut, index) || handlemap:Key(bitsWIDTH)
    rejectedWIDTH := handlemap:insert(fixedWIDTH!mut, 20) || handlemap:Key(bitsWIDTH)
    valueWIDTH := handlemap:remove(fixedWIDTH!mut, keyWIDTH) || -1
    freshWIDTH := handlemap:insert(fixedWIDTH!mut, 12) || handlemap:Key(bitsWIDTH)
    print(key_sizeWIDTH(keyWIDTH), keyWIDTH.bits, rejectedWIDTH.bits, valueWIDTH, freshWIDTH.bits)
    print(bufferWIDTH(fixedWIDTH) == addressWIDTH, handlemap:capacity(fixedWIDTH), handlemap:size(fixedWIDTH))
"#;
        main.push_str(
            &block
                .replace("WIDTH", &width.to_string())
                .replace("LIMIT", &limit.to_string()),
        );
    }
    source.push_str(&main);
    check(
        "handlemap-storage",
        &source,
        concat!(
            "true true\n2 511 0 255 767\ntrue 256 256\n",
            "true true\n4 131071 0 65535 196607\ntrue 65536 65536\n",
            "true true\n8 4294971391 0 4095 8589938687\ntrue 4096 4096\n",
        ),
    );
}

#[test]
fn fixed_copies() {
    check(
        "handlemap-fixed-copies",
        r#"
import "phos_libs":data_handlemap as handlemap

def!rs buffer(table handlemap:HandleMap[Int, U16]) -> Usize:
    return rs(table) -> Usize { table.slots.as_ptr() as usize }

def main():
    zero U16 := 0
    invalid := handlemap:Key(zero)
    source handlemap:HandleMap[Int, U16] := handlemap:fixed16(12) || handlemap:dynamic16()
    empty := source!copy
    key := handlemap:insert(source!mut, 10) || invalid
    print(handlemap:capacity(empty), handlemap:remaining(empty), handlemap:valid(empty, key))
    other := source!copy
    address := buffer(other)
    print(handlemap:capacity(other), handlemap:remaining(other), address != buffer(source))
    copied := handlemap:get(other, key) || -1
    print(handlemap:valid(other, key), copied)
    for index in 1..12:
        _new := handlemap:insert(other!mut, index) || invalid
    rejected := handlemap:insert(other!mut, 99) || invalid
    print(handlemap:capacity(other), handlemap:remaining(other), buffer(other) == address, rejected.bits)
    _gone := handlemap:remove(other!mut, key)
    hole := other!copy
    fresh := handlemap:insert(other!mut, 20) || invalid
    print(handlemap:valid(hole, key), handlemap:valid(hole, fresh), handlemap:remaining(hole))
    reused := handlemap:insert(hole!mut, 30) || invalid
    print(reused.bits, handlemap:valid(hole, key), handlemap:remaining(hole))
    kept := handlemap:get(source, key) || -1
    print(fresh.bits, handlemap:valid(other, key), handlemap:size(source), kept)

    outer handlemap:HandleMap[handlemap:HandleMap[Int, U16], U32] := handlemap:dynamic32()
    blank U32 := 0
    inner handlemap:HandleMap[Int, U16] := handlemap:fixed16(12) || handlemap:dynamic16()
    original := buffer(inner)
    outer_key := handlemap:insert(outer!mut, inner!take) || handlemap:Key(blank)
    found handlemap:HandleMap[Int, U16] := handlemap:get(outer, outer_key) || handlemap:dynamic16()
    print(handlemap:capacity(found), buffer(found) != original)
    _added := handlemap:insert(found!mut, 40)
    taken handlemap:HandleMap[Int, U16] := handlemap:remove(outer!mut, outer_key) || handlemap:dynamic16()
    print(handlemap:capacity(taken), handlemap:size(taken), buffer(taken) == original)

    growing handlemap:HandleMap[Int, U16] := handlemap:dynamic16()
    first := handlemap:insert(growing!mut, 1) || invalid
    more := growing!copy
    before := handlemap:capacity(more)
    for index in 1..256:
        _new := handlemap:insert(more!mut, index)
    print(handlemap:capacity(more) > before, handlemap:remaining(more), handlemap:valid(more, first))
    print(handlemap:size(growing), handlemap:remaining(growing))
"#,
        concat!(
            "12 12 false\n12 11 true\ntrue 10\n12 0 true 0\n",
            "false false 1\n512 false 0\n512 false 1 10\n",
            "12 true\n12 0 true\ntrue 0 true\n1 255\n",
        ),
    );
}

#[test]
fn owned_get_requires_clone() {
    let project = Project::new("handlemap-no-clone");
    project.write(
        "app.phos",
        r#"
import "phos_libs":data_handlemap as handlemap

type Resource all:
    id Int

def Resource.__before_free__(self!mut):
    print("drop", self.id)

def main():
    table handlemap:HandleMap[Resource, U16] := handlemap:dynamic16()
    zero U16 := 0
    key := handlemap:insert(table!mut, Resource(1)) || handlemap:Key(zero)
    value := handlemap:get(table, key)
    print(value == None)
"#,
    );
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success()
                && diagnostic.contains("Resource")
                && (diagnostic.contains("Kopierbarkeit") || diagnostic.contains("Clone")),
            "{profile}: {output:?}"
        );
    }
}
