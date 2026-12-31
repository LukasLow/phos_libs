use code_embed as embed;
use std::{hint::black_box, time::Instant};

#[cfg(measure)]
mod memory;

fn sample<T: PartialEq>(
    case: &str,
    count: u64,
    execute: impl Fn() -> T,
    bytes: impl Fn(&T) -> Vec<u8>,
) {
    let expected = execute();
    let prefix = if cfg!(measure) { "mem" } else { "rs" };
    std::fs::write(format!("{prefix}-{case}"), bytes(&expected)).unwrap();
    let mut samples = [0; 9];
    for ns in &mut samples {
        #[cfg(measure)]
        memory::reset();
        let start = Instant::now();
        for _ in 1..count {
            drop(black_box(execute()));
        }
        let result = black_box(execute());
        *ns = start.elapsed().as_nanos() / u128::from(count);
        #[cfg(measure)]
        let memory = memory::totals();
        assert!(result == expected);
        #[cfg(measure)]
        {
            println!(
                "{case} calls={} requested={}",
                memory.0 / count,
                memory.1 / count
            );
            return;
        }
    }
    samples.sort_unstable();
    println!(
        "{case} {count} {} [{}..{}]",
        samples[4], samples[0], samples[8]
    );
}

fn main() {
    let data: [(&str, &[u8]); 3] = [
        ("data/empty", include_bytes!("data/empty")),
        ("data/help", include_bytes!("data/help")),
        ("data/large", include_bytes!("data/large")),
    ];
    let entries = data
        .iter()
        .rev()
        .map(|(name, bytes)| embed::resource(&name.to_string(), bytes.to_vec(), &"bin".to_string()))
        .collect();
    let files = embed::filesystem(entries).unwrap();
    for (name, data) in data {
        let path = name.to_string();
        let label = name.strip_prefix("data/").unwrap();
        let n = if data.len() > 4096 { 256 } else { 100_000 };
        let end = data.len() as i64;
        let begin = (end - 64).max(0);
        sample(
            &format!("read-{label}"),
            n,
            || embed::read(black_box(&files), black_box(&path)).unwrap(),
            Clone::clone,
        );
        sample(
            &format!("range-{label}"),
            100_000,
            || embed::read_range(black_box(&files), black_box(&path), begin, end).unwrap(),
            Clone::clone,
        );
        // Existing @embed code generation: include_bytes!(...).to_vec().
        sample(
            &format!("direct-{label}"),
            n,
            || black_box(data).to_vec(),
            Clone::clone,
        );
    }
    let dir = "data".to_string();
    sample(
        "list",
        50_000,
        || embed::read_dir(black_box(&files), black_box(&dir)).unwrap(),
        |names| names.join("\n").into_bytes(),
    );
    let path = "data/large".to_string();
    sample(
        "stat",
        100_000,
        || embed::metadata(black_box(&files), black_box(&path)).unwrap(),
        |m| format!("{} {} {} {}", m.name, m.size, m.directory, m.media).into_bytes(),
    );
    sample(
        "write",
        256,
        || embed::write_resources(black_box(&files), i64::MAX).unwrap(),
        Clone::clone,
    );
}
