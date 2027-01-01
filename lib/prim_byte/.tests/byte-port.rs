use super::cli_project::Project;

fn check_profiles(tag: &str, source: &str, expected: &str) {
    let project = Project::new(tag);
    project.write("app.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
        assert!(out.stderr.is_empty(), "{out:?}");
    }
}

#[test]
fn binary_ranges_and_cursors() {
    check_profiles(
        "byte-cursors",
        r#"import "phos_libs":prim_byte as byte

def main():
    data List[U8] := [0, 255, 0, 0]
    empty List[U8] := []
    zero List[U8] := [0]
    print(byte:find(data, empty), byte:rfind(data, empty), byte:count(data, empty))
    print(byte:split(data, zero), byte:replace(data, zero, empty))
    print(byte:compare(zero, data), byte:common_prefix_len(data, zero), byte:common_suffix_len(data, zero))
    print(byte:copy_range(data, -1, 1), byte:copy_range(data, 4, 4))
    print(byte:read_u16_be(data, 0), byte:read_u16_le(data, 0))
    print(byte:write_i16_be(data, 1, -2), data)
    print(byte:read_i32_le(data, 1), byte:write_u64_be(data, 9223372036854775807, 0))
    cursor := byte:reader(data)
    print(byte:reader_read_exact(cursor!mut, 5), byte:reader_read_until(cursor!mut, 3))
    print(byte:reader_position(cursor), byte:reader_peek(cursor))
    print(byte:reader_read_until(cursor!mut, 255), byte:reader_remaining(cursor))
    storage := byte:buffer()
    byte:buffer_extend(storage!mut, data)
    print(byte:buffer_truncate(storage!mut, 5), byte:buffer_freeze(storage!mut))
    print(byte:buffer_size(storage))
    byte:buffer_append(storage!mut, 42)
    print(byte:buffer_reserve(storage!mut, 0), byte:buffer_size(storage))
    byte:buffer_clear(storage!mut)
    print(byte:buffer_size(storage))
    print(byte:starts_with(data, zero), byte:ends_with(data, empty), byte:find(zero, data))
    source := byte:view(data)
    part := byte:view_slice(source, 1, 3) || source
    print(byte:view_get(part, -1), byte:view_copy_bytes(part), byte:view_size(part))
"#,
        r#"Some(0) Some(4) Err("Leeres Muster")
Ok([[], [255], [], []]) Ok([255])
-1 1 1
Err("Ungültiger Bereich") Ok([])
Ok(255) Ok(65280)
Ok([0, 255, 254, 0]) [0, 255, 0, 0]
Err("Ungültiger Byteoffset") Err("Ungültiger Byteoffset")
Err("Ungültige Länge oder zu wenig Daten") Err("Trennbyte fehlt")
0 Some(0)
Ok([0]) 2
Err("Ungültige Länge") [0, 255, 0, 0]
0
Ok(()) 1
0
true true None
None [255, 0] 2
"#,
    );
}

#[test]
fn varuint_and_bits() {
    check_profiles(
        "byte-bits",
        r#"import "phos_libs":prim_byte as byte

def main():
    short List[U8] := [128]
    long List[U8] := [128, 0]
    overflow List[U8] := [255, 255, 255, 255, 255, 255, 255, 255, 255, 2]
    print(byte:read_varuint(short, 0), byte:read_varuint(long, 0), byte:read_varuint(overflow, 0))
    encoded := byte:encode_varuint(624485)
    print(encoded, byte:read_varuint(encoded, 0))
    writer := byte:bit_writer(true)
    print(byte:bit_writer_write(writer!mut, 5, 3), byte:bit_writer_write(writer!mut, 4, 2))
    print(byte:bit_writer_position(writer))
    print(byte:bit_writer_write(writer!mut, 255, 8))
    packed := byte:bit_writer_finish(writer!mut)
    print(packed, byte:bit_writer_position(writer))
    stream := byte:bit_reader(packed, true)
    print(byte:bit_reader_limit(stream!mut, 11), byte:bit_reader_read(stream!mut, 3))
    print(byte:bit_reader_read(stream!mut, 9), byte:bit_reader_position(stream))
    print(byte:bit_reader_read(stream!mut, 8), byte:bit_reader_remaining(stream))
    little := byte:bit_reader(packed, false)
    print(byte:bit_reader_read(little!mut, 4))
    maximum List[U8] := [255, 255, 255, 255, 255, 255, 255, 255, 255, 1]
    print(byte:read_varuint(maximum, 0))
    number := byte:read_u64_le(maximum, 0) || 0
    print(byte:encode_varuint(number))
    wide := byte:bit_writer(false)
    print(byte:bit_writer_write(wide!mut, number, 64))
    full := byte:bit_writer_finish(wide!mut)
    input := byte:bit_reader(full, false)
    print(byte:bit_reader_read(input!mut, 0), byte:bit_reader_read(input!mut, 64))
"#,
        r#"Err("Unvollständige Zahl") Err("Nichtkanonische Zahl") Err("Überlauf außerhalb von U64")
[229, 142, 38] Ok(VarUInt { value: 624485, size: 3 })
Ok(()) Err("Wert passt nicht in das Bitfeld")
3
Ok(())
[191, 224] 0
Ok(()) Ok(5)
Err("Ungültige Bitbreite oder zu wenig Daten") 3
Ok(255) 0
Ok(15)
Ok(VarUInt { value: 18446744073709551615, size: 10 })
[255, 255, 255, 255, 255, 255, 255, 255, 255, 1]
Ok(())
Ok(0) Ok(18446744073709551615)
"#,
    );
}

#[test]
fn every_endian_codec() {
    use std::fmt::Write;
    let mut source = String::from(
        "import \"phos_libs\":prim_byte as byte\n\ndef main():\n    data List[U8] := [99, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 99]\n",
    );
    let mut expected = String::new();
    for kind in [
        "u16", "i16", "u32", "i32", "u64", "i64", "u128", "i128", "f32", "f64",
    ] {
        let width = kind[1..].parse::<usize>().unwrap() / 8;
        for (read, write) in [("be", "le"), ("le", "be")] {
            let name = format!("value_{kind}_{read}");
            let fallback = if kind.starts_with('f') { "0.0" } else { "0" };
            writeln!(
                source,
                "    {name} := byte:read_{kind}_{read}(data, 1) || {fallback}"
            )
            .unwrap();
            writeln!(
                source,
                "    print(byte:write_{kind}_{write}(data, 1, {name}))"
            )
            .unwrap();
            let mut bytes = vec![99];
            bytes.extend(1..=16);
            bytes.push(99);
            bytes[1..=width].reverse();
            writeln!(expected, "Ok({bytes:?})").unwrap();
        }
    }
    check_profiles("byte-codecs", &source, &expected);
}

#[test]
fn byte_compare_preserves_unsigned_lexicographic_order() {
    check_profiles(
        "byte-compare-order",
        r#"import "phos_libs":prim_byte as byte

def main():
    empty List[U8] := []
    left List[U8] := [0, 255, 7, 42, 128]
    equal List[U8] := [0, 255, 7, 42, 128]
    short List[U8] := [0, 255, 7]
    early List[U8] := [1, 0, 7, 42, 128]
    middle List[U8] := [0, 255, 6, 42, 128]
    late List[U8] := [0, 255, 7, 42, 255]
    print(byte:compare(empty, empty), byte:compare(left, equal))
    print(byte:compare(empty, left), byte:compare(left, empty))
    print(byte:compare(short, left), byte:compare(left, short))
    print(byte:compare(left, early), byte:compare(early, left))
    print(byte:compare(left, middle), byte:compare(middle, left))
    print(byte:compare(left, late), byte:compare(late, left))
    print(byte:compare([255], [0, 255]), byte:compare([0, 255], [255]))
    print(byte:compare([0], [255]), byte:compare([255], [0]))
    print(left, equal, short, empty)
"#,
        "0 0\n-1 1\n-1 1\n-1 1\n1 -1\n-1 1\n1 -1\n-1 1\n[0, 255, 7, 42, 128] [0, 255, 7, 42, 128] [0, 255, 7] []\n",
    );
}

#[test]
fn byte_common_suffix_preserves_end_alignment() {
    check_profiles(
        "byte-common-suffix-end-alignment",
        r#"import "phos_libs":prim_byte as byte

def main():
    empty List[U8] := []
    left List[U8] := [42, 0, 7, 255]
    equal List[U8] := [42, 0, 7, 255]
    short List[U8] := [0, 7, 255]
    partial List[U8] := [1, 7, 255]
    prefix List[U8] := [42, 0, 7]
    at_end List[U8] := [42, 0, 7, 0]
    middle List[U8] := [42, 1, 7, 255]
    at_start List[U8] := [8, 0, 7, 255]
    print(byte:common_suffix_len(empty, empty), byte:common_suffix_len(left, equal))
    print(byte:common_suffix_len(empty, left), byte:common_suffix_len(left, empty))
    print(byte:common_suffix_len(short, left), byte:common_suffix_len(left, short))
    print(byte:common_suffix_len(partial, left), byte:common_suffix_len(left, partial))
    print(byte:common_suffix_len(left, left))
    print(byte:common_suffix_len(prefix, left), byte:common_suffix_len(left, prefix))
    print(byte:common_suffix_len(left, at_end), byte:common_suffix_len(at_end, left))
    print(byte:common_suffix_len(left, middle), byte:common_suffix_len(middle, left))
    print(byte:common_suffix_len(left, at_start), byte:common_suffix_len(at_start, left))
    print(byte:common_suffix_len([255], [0, 255]), byte:common_suffix_len([0, 255], [255]))
    print(byte:common_suffix_len([0], [255]), byte:common_suffix_len([255], [0]))
    print(left, equal, short, empty)
"#,
        "0 4\n0 0\n3 3\n2 2\n4\n0 0\n0 0\n2 2\n3 3\n1 1\n0 0\n[42, 0, 7, 255] [42, 0, 7, 255] [0, 7, 255] []\n",
    );
}

#[test]
fn binary_count_single_byte_and_nonoverlapping_patterns() {
    check_profiles(
        "byte-count",
        r#"import "phos_libs":prim_byte as byte

def main():
    empty List[U8] := []
    zero List[U8] := [0]
    high List[U8] := [255]
    letter List[U8] := [97]
    data List[U8] := [0, 255, 0, 0, 97, 255]
    dense List[U8] := [97, 97, 97, 97, 97]
    pair List[U8] := [97, 97]
    longer List[U8] := [97, 97, 97, 97, 97, 97]
    print(byte:count(data, empty), byte:count(empty, letter))
    print(byte:count(data, zero), byte:count(data, high))
    print(byte:count(dense, letter), byte:count(dense, high))
    print(byte:count(dense, pair), byte:count(dense, longer))
    print(byte:count(data, zero), data, zero, dense, pair)
"#,
        r#"Err("Leeres Muster") Ok(0)
Ok(3) Ok(2)
Ok(5) Ok(0)
Ok(2) Ok(0)
Ok(3) [0, 255, 0, 0, 97, 255] [0] [97, 97, 97, 97, 97] [97, 97]
"#,
    );
}

#[test]
fn binary_count_block_and_batch_boundaries() {
    use std::fmt::Write;

    let sizes = [15, 16, 17, 4079, 4080, 4081, 4096, 8160, 65537];
    let source = format!(
        r#"import "phos_libs":prim_byte as byte

def main():
    sizes List[Int] := {sizes:?}
    high List[U8] := [255]
    zero List[U8] := [0]
    dense List[U8] := []
    mixed List[U8] := []
    for size in sizes:
        for index in len(dense)..size:
            dense.append(255)
            if index % 17 == 0:
                mixed.append(255)
            else:
                mixed.append(0)
        print(byte:count(dense, high), byte:count(dense, zero), byte:count(mixed, high))
"#
    );
    let mut expected = String::new();
    for size in sizes {
        let hits = (0..size).step_by(17).count();
        writeln!(expected, "Ok({size}) Ok(0) Ok({hits})").unwrap();
    }
    check_profiles("byte-count-blocks", &source, &expected);
}

#[test]
fn byte_find_preserves_first_match_and_borrowed_inputs() {
    check_profiles(
        "byte-find-first-match",
        r#"import "phos_libs":prim_byte as byte

def main():
    empty List[U8] := []
    data List[U8] := [0,255,1,2,1,2,0,255]
    print(byte:find(empty,empty), byte:find(data,empty), byte:find(empty,[1]))
    print(byte:find([0,255],data), byte:find(data,data))
    print(byte:find(data,[0,255]), byte:find(data,[1,2]), byte:find(data,[2,0,255]))
    print(byte:find(data,[255,2]), byte:find(data,[7]), byte:find(data,[255]))
    print(byte:find([1,1,1,2],[1,1,2]), byte:find([1,1,1,1],[1,1]))
    print(byte:find([1,2,3,4,5,6,7,8],[4,5,6,7,8]))
    print(data, empty)
"#,
        "Some(0) Some(0) None\nNone Some(0)\nSome(0) Some(2) Some(5)\nNone None Some(1)\nSome(1) Some(0)\nSome(3)\n[0, 255, 1, 2, 1, 2, 0, 255] []\n",
    );
}

#[test]
fn byte_find_matches_window_oracle_across_blocks_and_overlaps() {
    check_profiles(
        "byte-find-windows",
        r#"import "phos_libs":prim_byte as byte

def!rs reference(data List[U8], pattern List[U8]) -> Int?:
    return rs(data, pattern) -> Int? {
        if pattern.is_empty() {
            Some(0)
        } else {
            data.windows(pattern.len()).position(|w| w == pattern).map(|i| i as i64)
        }
    }

def check(data List[U8], pattern List[U8]):
    actual := byte:find(data, pattern)
    expected := reference(data, pattern)
    if actual != expected:
        print(data, pattern, actual, expected)

def binary(value Int) -> List[U8]:
    result List[U8] := []
    bits := value
    while bits > 1:
        if bits & 1 == 0:
            result.append(0)
        else:
            result.append(255)
        bits = bits >> 1
    return result

def main():
    # The leading one marks the length, so all shorter binary strings occur too.
    for input in 1..512:
        data := binary(input)
        for mask in 1..64:
            check(data, binary(mask))

    prefix List[U8] := []
    for _pos in 0..130:
        check(prefix, [255])
        check(prefix, [0, 0, 255])
        prefix.append(255)
        check(prefix, [255])
        check(prefix, [0, 0, 255])
        prefix.pop()
        prefix.append(0)

    # A run of zeros creates repeated false candidates for patterns with
    # zero at both ends. Include periodic, overlapping and absent matches.
    for mask in 2..256:
        pattern := binary(mask)
        padded := byte:copy_bytes(prefix)
        for item in pattern:
            padded.append(item)
        check(prefix, pattern)
        check(padded, pattern)
        for item in pattern:
            padded.append(item)
        check(padded, pattern)

    data List[U8] := []
    pattern List[U8] := []
    for _index in 0..4096:
        data.append(0)
    for _index in 0..1024:
        pattern.append(0)
    pattern.append(255)
    pattern.append(0)
    check(data, pattern)
    data.append(255)
    data.append(0)
    check(data, pattern)
    check(data, [0, 0, 255, 0, 0])
    data.append(0)
    check(data, [0, 0, 255, 0, 0])
    print("ok")
"#,
        "ok\n",
    );
}
