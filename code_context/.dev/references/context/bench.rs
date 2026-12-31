// Standalone probe, linked against the compiler's generated standard libraries.
use code_context as ctx;
use time_deadline as deadline;
use time_clock::Instant;
#[cfg(not(count_allocs))]
use std::hint::black_box;
use std::sync::LazyLock;

#[cfg(count_allocs)]
mod memory;
static KEY: LazyLock<String> = LazyLock::new(|| "job".into());
static VALUE: LazyLock<String> = LazyLock::new(|| "worker".into());

fn point(nanoseconds: i64) -> Instant {
    Instant {
        nanoseconds,
        clock_id: 7,
    }
}

fn observe(selected: &ctx::Context) -> (i64, Option<String>) {
    let active = ctx::current().unwrap();
    assert_eq!(active.limit, selected.limit);
    assert!(ctx::check_at(&active, &point(0)).is_ok());
    (
        active.limit.expires_at.nanoseconds,
        ctx::value(&active, &KEY),
    )
}

fn chain(depth: usize, polls: i64) {
    let root = ctx::root(&deadline::at(&point(1000)));
    let mut leaf = ctx::with_value(&root, &KEY, &VALUE);
    for level in 0..depth {
        leaf = ctx::derive(&leaf, &deadline::at(&point(1100 - level as i64))).unwrap();
    }
    for tick in 0..polls {
        assert!(ctx::check_at(&leaf, &point(tick)).is_ok());
    }
    let (ticks, value) = ctx::bind_callback(&leaf, observe);
    assert_eq!(ticks, 1000.min(1101 - depth as i64));
    assert_eq!(value.as_deref(), Some("worker"));
    assert!(ctx::current().is_none());
    ctx::cancel(&root);
    assert!(ctx::cancelled(&leaf));
}

#[cfg(count_allocs)]
fn verify_cleanup() {
    fn fail(active: &ctx::Context) -> Result<(), ()> {
        let _owned = ctx::current().unwrap();
        let _child = ctx::with_value(active, &KEY, &VALUE);
        Err(())
    }
    let root = ctx::root(&deadline::at(&point(1000)));
    assert!(ctx::bind_callback(&root, fail).is_err());
    let before = memory::live();
    for _ in 0..10000 {
        assert!(
            ctx::derive(
                &root,
                &deadline::at(&Instant {
                    nanoseconds: 0,
                    clock_id: 2
                })
            )
            .is_err()
        );
        assert!(ctx::bind_callback(&root, fail).is_err());
        assert!(ctx::current().is_none());
    }
    assert_eq!(memory::live(), before);
}

fn main() {
    #[cfg(count_allocs)]
    {
        LazyLock::force(&KEY);
        LazyLock::force(&VALUE);
        let before = memory::live();
        chain(0, 0);
        println!("initial retained bytes {}", memory::live() - before);
        verify_cleanup();
        println!("cleanup ok");
    }
    for (depth, polls, count) in [(0, 0, 100000), (8, 0, 20000), (256, 0, 500), (8, 32, 20000)] {
        for _ in 0..50 {
            chain(depth, polls);
        }
        #[cfg(count_allocs)]
        memory::measure(depth, polls, count, || chain(depth, polls));
        #[cfg(not(count_allocs))]
        for _ in 0..9 {
            let start = std::time::Instant::now();
            for _ in 0..count {
                chain(black_box(depth), black_box(polls));
            }
            println!(
                "time {depth} {polls} {}",
                start.elapsed().as_nanos() as f64 / count as f64
            );
        }
    }
}
