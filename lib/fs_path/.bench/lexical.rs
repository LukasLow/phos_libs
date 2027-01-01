mod allocation;
use allocation::{counts, delta};
use fs_path::{PathErr, PathFlavor, PathRoot, lexical_is_absolute, lexical_parse};
use std::hint::black_box;
use std::{env, fs, time::Instant};
fn main() {
    let args: Vec<_> = env::args().collect();
    let data = fs::read_to_string(&args[1]).unwrap();
    let windows = &args[2] == "windows";
    let flavor = if windows {
        PathFlavor::Windows
    } else {
        PathFlavor::Posix
    };
    let tail = if windows { &data[2..] } else { data.as_str() };
    let reference: Vec<_> = tail
        .split(|c| c == '/' || (windows && c == '\\'))
        .filter(|s| !s.is_empty())
        .collect();
    let sample = &args[3];
    let begin = counts();
    let start = Instant::now();
    let result = lexical_parse(black_box(&data), black_box(&flavor)).unwrap();
    let ns = start.elapsed().as_nanos();
    let d = delta(begin);
    assert!(lexical_is_absolute(&result));
    if windows {
        assert!(matches!(result.root, PathRoot::DriveAbsolute(ref letter) if letter == "C"));
    } else {
        assert!(matches!(result.root, PathRoot::PosixRoot));
    }
    assert!(result.trailing_separator);
    assert_eq!(result.components, reference);
    assert_eq!(
        data.as_ptr(),
        tail.as_ptr().wrapping_sub(if windows { 2 } else { 0 })
    );
    let payload: usize = result.components.iter().map(|s| s.len()).sum();
    println!(
        "{sample},{ns},{},{},{},{},{payload}",
        d[0],
        d[1],
        d[2],
        result.components.len()
    );
    let mut invalid = data.clone();
    invalid.push('\0');
    let begin = counts();
    assert!(matches!(
        lexical_parse(&invalid, &flavor),
        Err(PathErr::Nul(_))
    ));
    assert_eq!(delta(begin), [0, 0, 0]);
}
