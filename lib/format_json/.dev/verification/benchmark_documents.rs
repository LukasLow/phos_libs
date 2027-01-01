// Optional harness linked to the actual profile-specific Phos rlib.
// The timing executable contains no custom allocator or counter operations.
use format_json::*;
use std::hint::black_box;

#[cfg(count_allocations)]
#[path = "../../../text_diff/.dev/references/text_diff/allocations.rs"]
mod allocations;

fn read(data: &[u8], width: usize, mut emit: impl FnMut(JsonTokenValue)) {
    let n = data.len() as i64;
    let mut reader = open_json_token_reader(JsonTokenLimits {
        max_input_bytes: n,
        max_tokens: n,
        max_token_bytes: n,
        max_string_bytes: n,
    })
    .unwrap();
    for mut chunk in data.chunks(width) {
        while !chunk.is_empty() {
            let step = read_json_token_chunk(&mut reader, chunk).unwrap();
            chunk = &chunk[usize::try_from(step.consumed).unwrap()..];
            match step.event {
                JsonTokenReadEvent::Token(token) => emit(token.value),
                JsonTokenReadEvent::NeedInput => assert!(chunk.is_empty()),
                JsonTokenReadEvent::End => panic!("early EOF"),
            }
        }
    }
    match finish_json_token_reader(reader).unwrap() {
        JsonTokenReadEvent::Token(token) => emit(token.value),
        JsonTokenReadEvent::End => (),
        JsonTokenReadEvent::NeedInput => panic!("EOF requested more input"),
    }
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let mode = &args[1];
    let op = args[2].as_str();
    let data = std::fs::read_to_string(&args[3]).unwrap();
    let rounds: usize = args[4].parse().unwrap();
    let width: usize = args[5].parse().unwrap();
    let n = data.len() as i64;
    let parse_limits = JsonLimits {
        max_input_bytes: n,
        max_depth: 128,
        max_tokens: n,
        max_token_bytes: n,
        max_string_bytes: n,
        max_members: n,
    };
    let write_limits = JsonWriteLimits {
        max_output_bytes: n,
        max_depth: 128,
        max_nodes: n,
        max_members: n,
        max_string_bytes: n,
        max_number_bytes: n,
        max_name_bytes: n,
    };
    let options = JsonWriteOptions {
        indent: 0,
        sort_keys: true,
    };
    let decode = || parse(black_box(&data), &parse_limits).unwrap();
    let encode = |root: &JsonValue| stringify(black_box(root), &write_limits, &options).unwrap();
    let tree = (op == "write").then(decode);
    let mut tokens = Vec::new();
    if op == "fragments" {
        read(data.as_bytes(), width, |value| tokens.push(value));
    }

    // Only the untimed witness serializes parse results or reader events.
    let execute = |verify: bool| -> usize {
        match op {
            "number" => {
                validate_number(black_box(&data), n).unwrap();
                if verify {
                    println!("true");
                }
                1
            }
            "parse" => {
                let root = black_box(decode());
                if verify {
                    println!("{}", encode(&root));
                }
                1
            }
            "write" | "roundtrip" => {
                let out = if let Some(root) = &tree {
                    encode(root)
                } else {
                    encode(&decode())
                };
                if verify {
                    println!("{out}");
                }
                black_box(out).len()
            }
            "read" => {
                let mut count = 0;
                read(black_box(data.as_bytes()), width, |value| {
                    if verify {
                        println!("{}", stringify_json_token_value(&value, n, n, n).unwrap());
                    }
                    black_box(value);
                    count += 1;
                });
                count
            }
            "fragments" => {
                let mut writer = open_json_token_writer(n, n, n, n).unwrap();
                let mut size = 0;
                for token in &tokens {
                    let part = write_json_token_fragment(&mut writer, token).unwrap();
                    if verify {
                        print!("{part}");
                    }
                    size += black_box(part).len();
                }
                finish_json_token_writer(writer).unwrap();
                if verify {
                    println!();
                }
                size
            }
            _ => panic!("unknown operation"),
        }
    };
    if mode == "verify" {
        assert_eq!(execute(true), execute(false));
        return;
    }
    assert!(rounds > 0);
    for _ in 0..3 {
        black_box(execute(false));
    }
    #[cfg(count_allocations)]
    {
        assert_eq!(mode, "count");
        allocations::probe(false);
    }
    #[cfg(not(count_allocations))]
    assert_eq!(mode, "time");
    #[cfg(not(count_allocations))]
    let begin = std::time::Instant::now();
    let mut total = 0;
    for _ in 0..rounds {
        total += execute(false);
    }
    #[cfg(count_allocations)]
    {
        allocations::probe(true);
        println!("{total}");
    }
    #[cfg(not(count_allocations))]
    println!("{total} {}", begin.elapsed().as_nanos());
}
