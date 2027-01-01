use format_toml::parse_strings;
use std::{env, fs, hint::black_box, time::Instant};

#[cfg(count_alloc)]
mod alloc;

fn main() {
    let args: Vec<_> = env::args().collect();
    let data = fs::read_to_string(&args[1]).unwrap();
    let bytes = args[2].parse().unwrap();
    let entries = args[3].parse().unwrap();
    let reps: usize = args[4].parse().unwrap();
    let mut result = parse_strings(&data, bytes, entries);
    if reps == 0 {
        match result {
            Ok(rows) => {
                println!("{}", rows.len());
                for r in rows {
                    println!(
                        "{} {} {} {} {}",
                        r.key_offset, r.value_offset, r.line, r.key, r.raw_value
                    );
                }
            }
            Err(err) => println!("{err:?}"),
        }
        return;
    }
    #[cfg(count_alloc)]
    let before = alloc::counts();
    let start = Instant::now();
    for _ in 0..reps {
        result = black_box(parse_strings(black_box(&data), bytes, entries));
    }
    let ns = start.elapsed().as_nanos();
    #[cfg(count_alloc)]
    let (calls, size) = {
        let after = alloc::counts();
        (after.0 - before.0, after.1 - before.1)
    };
    #[cfg(not(count_alloc))]
    let (calls, size) = (0, 0);
    black_box(&result);
    println!("{ns} {calls} {size}");
}
