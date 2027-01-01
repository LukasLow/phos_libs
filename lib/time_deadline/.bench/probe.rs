use time_deadline::{Deadline, Event, Limit, Wait};
use std::time::Instant;
use time_duration::{Duration, Unit};

#[cfg(memory)]
mod heap;

fn point(nanoseconds: i64) -> time_clock::Instant {
    time_clock::Instant {
        nanoseconds,
        clock_id: 7,
    }
}

fn bound(x: i64) -> Deadline {
    Deadline {
        expires_at: point(x),
    }
}

fn operation(name: &str) -> fn(i64) -> i64 {
    match name {
        "after" => |x| {
            time_deadline::after_at(&point(x), &Duration { nanoseconds: 17 })
                .unwrap()
                .expires_at
                .nanoseconds
        },
        "expired" => |x| i64::from(time_deadline::expired_at(&bound(x), &point(0)).unwrap()),
        "remaining" => |x| {
            time_deadline::remaining_at(&bound(x), &point(0))
                .unwrap()
                .nanoseconds
        },
        "min" => {
            |x| match time_deadline::min(&Limit::Finite(bound(x)), &Limit::Finite(bound(0))).unwrap() {
                Limit::Finite(d) => d.expires_at.nanoseconds,
                Limit::Unlimited => panic!("lost finite bound"),
            }
        }
        "wait_ms" => |x| match time_deadline::wait_at(
            &Limit::Finite(bound(x)),
            &point(0),
            &Unit::Millisecond,
            &Event::Pending,
        )
        .unwrap()
        {
            Wait::Timeout => 0,
            Wait::ForUnits(n) if n > 0 => n,
            other => panic!("invalid wait: {other:?}"),
        },
        _ => unreachable!(),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap();
    let size: usize = args.next().unwrap().parse().unwrap();
    let reps: usize = args.next().unwrap().parse().unwrap();
    let input: Vec<_> = (0..size as i64)
        .map(|i| i * 123457 % 4000001 - 2000000)
        .collect();
    let op = std::hint::black_box(operation(&name));
    let mut sum = 0;
    let start = Instant::now();
    #[cfg(memory)]
    let before = heap::snapshot();
    for _ in 0..reps {
        for &x in &input {
            sum += op(x);
        }
    }
    #[cfg(memory)]
    let after = heap::snapshot();
    let nanos = start.elapsed().as_nanos();
    #[cfg(memory)]
    let (calls, bytes) = (after.0 - before.0, after.1 - before.1);
    #[cfg(not(memory))]
    let (calls, bytes) = (0, 0);
    println!("{sum} {nanos} {calls} {bytes}");
}
