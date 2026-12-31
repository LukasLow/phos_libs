//! Standalone probe of the actual Phos rlib. No benchmark crates.
use std::{collections::BTreeMap, hint::black_box};

#[cfg(count)]
mod counter {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    struct Counter;
    #[global_allocator]
    static ALLOC: Counter = Counter;
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    static BYTES: AtomicUsize = AtomicUsize::new(0);

    unsafe impl GlobalAlloc for Counter {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(layout.size(), Relaxed);
            unsafe { System.alloc(layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            CALLS.fetch_add(1, Relaxed);
            BYTES.fetch_add(size, Relaxed);
            unsafe { System.realloc(ptr, layout, size) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    pub fn read() -> (usize, usize) {
        (CALLS.load(Relaxed), BYTES.load(Relaxed))
    }
}

fn measure(n: usize, op: &str, mut run: impl FnMut()) {
    run();
    #[cfg(count)]
    {
        let before = counter::read();
        run();
        let after = counter::read();
        println!("{n} {op} {} {}", after.0 - before.0, after.1 - before.1);
    }
    #[cfg(not(count))]
    {
        let repeats = if op.starts_with("keys-") {
            32
        } else if n == 4096 && (op.starts_with("shape-") || op.starts_with("probe-")) {
            4
        } else if n == 4096 {
            8
        } else {
            1000
        };
        let mut times = [0; 7];
        for t in &mut times {
            let start = std::time::Instant::now();
            for _ in 0..repeats {
                run();
            }
            *t = start.elapsed().as_nanos() / repeats;
        }
        times.sort();
        println!("{n} {op} {} {} {}", times[3], times[0], times[6]);
    }
}

// The same ASCII source and descending first-use order as the Go span probe.
// Build plans and reference strings outside the measurement.
#[cfg(not(baseline))]
fn key_sets() {
    for distinct in [1, 8, 9, 256, 4096] {
        let expected: Vec<_> = (0..distinct).rev().map(|n| format!("k{n:04}")).collect();
        let source: String = expected
            .iter()
            .cycle()
            .take(4096)
            .map(|name| format!("{{{name}}}"))
            .collect();
        let mut plan = markup_template::compile_template(source, 4096 * 7, 4096).unwrap();
        measure(4096, &format!("keys-{distinct}"), || {
            let keys = markup_template::required_keys(black_box(&plan)).unwrap();
            assert_eq!(keys, expected);
        });
        // Invalid final span and invalid identifier after 4095 valid fields.
        plan.tokens[4095].offset += 1;
        assert!(matches!(
            markup_template::required_keys(&plan),
            Err(markup_template::CompiledRenderErr::InvalidCompiledToken(4095))
        ));
        plan.tokens[4095].offset -= 1;
        plan.pattern.replace_range(4095 * 7 + 1..4095 * 7 + 2, "0");
        assert!(matches!(
            markup_template::required_keys(&plan),
            Err(markup_template::CompiledRenderErr::InvalidCompiledToken(4095))
        ));
    }
}

#[cfg(not(baseline))]
fn key_shapes(path: &str) {
    for line in std::fs::read_to_string(path).unwrap().lines() {
        let mut fields = line.split('\t');
        let label = fields.next().unwrap();
        let source = fields.next().unwrap().to_owned();
        let expected: Vec<_> = fields
            .next()
            .unwrap()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let plan = markup_template::compile_template(source, 1 << 20, 4096).unwrap();
        let n = plan.tokens.len();
        measure(n, label, || {
            let keys = markup_template::required_keys(black_box(&plan)).unwrap();
            assert_eq!(keys, expected);
        });
        if label == "shape-short-256" || label == "shape-long-256" {
            // Isolate validation from indexing. This probe uses only the
            // validated ASCII placeholder subset of the general token type.
            measure(n, &label.replace("shape", "probe-validate"), || {
                let plan = black_box(&plan);
                let mut at = 0;
                for token in &plan.tokens {
                    assert!(markup_template::compiled_template::valid_compiled_token(
                        &plan.pattern,
                        token,
                        at,
                        at
                    ));
                    at = token.end;
                }
                assert_eq!(at as usize, plan.pattern.len());
            });
            measure(n, &label.replace("shape", "probe-index"), || {
                let plan = black_box(&plan);
                let mut seen = std::collections::HashSet::new();
                let mut keys = Vec::new();
                for token in &plan.tokens {
                    let name = &plan.pattern[token.begin as usize + 1..token.end as usize - 1];
                    if seen.insert(name) {
                        keys.push(name.to_owned());
                    }
                }
                assert_eq!(keys, expected);
            });
        }
    }
}

fn main() {
    #[cfg(not(baseline))]
    if std::env::args().nth(1).as_deref() == Some("shapes") {
        return key_shapes(&std::env::args().nth(2).unwrap());
    }
    #[cfg(not(baseline))]
    if std::env::args().nth(1).as_deref() == Some("keys") {
        return key_sets();
    }
    for n in [0, 16, 4096] {
        let value = "ä<&🙂";
        let pattern = "{x}".repeat(n);
        let values = BTreeMap::from([("x".into(), value.into())]);
        let expected = value.repeat(n);
        let cap = expected.len() as i64;
        let compile = || markup_template::compile_template(black_box(pattern.clone()), 16384, 4096).unwrap();
        let plan = compile();
        measure(n, "compile", || {
            let result = black_box(compile());
            assert_eq!(result.tokens.len(), n);
        });
        measure(n, "render", || {
            assert_eq!(
                markup_template::render_compiled(black_box(&plan), &values, cap).unwrap(),
                expected
            );
        });
        #[cfg(not(baseline))]
        {
            measure(n, "keys", || {
                let keys = markup_template::required_keys(black_box(&plan)).unwrap();
                assert_eq!(keys.len(), usize::from(n > 0));
                if n > 0 {
                    assert_eq!(keys[0], "x");
                }
            });
            let mut sink = Vec::with_capacity(expected.len());
            measure(n, "write", || {
                sink.clear();
                let size =
                    markup_template::write_compiled(black_box(&plan), &values, cap, &mut sink, |dst, buf| {
                        dst.extend_from_slice(buf);
                        Ok(buf.len() as i64)
                    })
                    .unwrap();
                assert_eq!(size, cap);
                assert_eq!(sink, expected.as_bytes());
            });
            if n > 0 {
                measure(n, "reject", || {
                    let result = markup_template::write_compiled(
                        black_box(&plan),
                        &values,
                        cap - 1,
                        &mut (),
                        |_, _| unreachable!(),
                    );
                    assert!(
                        matches!(result, Err(markup_template::TemplateWriteErr::CompiledRenderErr(
                        markup_template::CompiledRenderErr::BoundedTemplateErr(markup_template::BoundedTemplateErr::OutputLimitExceeded(_,offset))
                    )) if offset == (n as i64-1)*3)
                    );
                });
            }
            let items = BTreeMap::from([("items".into(), vec![value.to_string(); n])]);
            let source = "{?x}{#items}{html:.}{/}{/}".to_owned();
            let block = markup_template::compile_blocks(&source, 64, 5, 2).unwrap();
            let escaped = "ä&lt;&amp;🙂".repeat(n);
            measure(n, "blocks", || {
                let result = markup_template::render_blocks(
                    black_box(&block),
                    &values,
                    &items,
                    escaped.len() as i64,
                    n as i64,
                )
                .unwrap();
                assert_eq!(result, escaped);
            });
        }
    }
}
