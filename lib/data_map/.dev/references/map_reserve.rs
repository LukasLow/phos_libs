// Standalone wasm32 regression. Link against the generated map rlib.
#![cfg(target_pointer_width = "32")]

#[unsafe(no_mangle)]
pub extern "C" fn check(case: u32) -> i32 {
    let (load, amount, additional) = match case {
        0 => (100, 4_294_967_296, false),
        1 => (100, 4_294_967_295, true),
        // The row count fits in usize, the bucket count (4_294_967_300) does not.
        2 => (1, 42_949_673, false),
        _ => return -1,
    };
    let mut table = data_map::hash_map(data_map::string_hash, data_map::string_equal, 7, load).unwrap();
    let key = String::from("src/main.hl");
    data_map::reserve(&mut table, 1, false).unwrap();
    data_map::hash_insert(&mut table, key.clone(), 7).unwrap();
    let before = table.clone();
    let capacity = data_map::capacity(&table);
    let result = data_map::reserve(&mut table, amount, additional);
    if table.index.heads != before.index.heads || table.index.links != before.index.links {
        return 1;
    }
    if table.rows != before.rows || data_map::hash_get(&table, &key) != Some(7) {
        return 2;
    }
    if data_map::capacity(&table) != capacity {
        return 3;
    }
    if result.err().as_deref() != Some("invalid capacity") {
        return 4;
    }
    data_map::reserve(&mut table, 8, false).unwrap();
    if data_map::hash_get(&table, &key) != Some(7) {
        return 5;
    }
    0
}
