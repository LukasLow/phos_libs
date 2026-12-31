use std::time::Instant;

#[cfg(memory)]
mod heap {
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

    struct Count;
    static CALLS: AtomicU64 = AtomicU64::new(0);
    static BYTES: AtomicU64 = AtomicU64::new(0);

    fn record(size: usize) {
        CALLS.fetch_add(1, Relaxed);
        BYTES.fetch_add(size as u64, Relaxed);
    }

    unsafe impl GlobalAlloc for Count {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            record(layout.size());
            unsafe { System.alloc(layout) }
        }
        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            record(layout.size());
            unsafe { System.alloc_zeroed(layout) }
        }
        unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            record(size);
            unsafe { System.realloc(ptr, layout, size) }
        }
        unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
            unsafe { System.dealloc(ptr, layout) }
        }
    }

    #[global_allocator]
    static ALLOCATOR: Count = Count;
    pub fn snapshot() -> (u64, u64) {
        (CALLS.load(Relaxed), BYTES.load(Relaxed))
    }
}
#[cfg(not(memory))]
mod heap {
    pub fn snapshot() -> (u64, u64) {
        (0, 0)
    }
}

fn run(name: &str, values: &[i64], op: impl Fn(i64) -> i64) {
    for size in [0, 256, values.len()] {
        let repetitions = if size == 256 { 1024 } else { 1 };
        let mut sum = 0;
        let (calls, bytes) = heap::snapshot();
        let start = Instant::now();
        for _ in 0..repetitions {
            for &sec in &values[..size] {
                sum += op(sec);
            }
        }
        let ns = start.elapsed().as_nanos();
        let (after, total) = heap::snapshot();
        println!(
            "{name},{size},{ns},{},{},{sum}",
            after - calls,
            total - bytes
        );
    }
}

fn main() {
    let values: Vec<_> = (0_i64..262144)
        .map(|i| (i * 123457) % 3155760000 - 1577880000)
        .collect();
    time_clock::monotonic().unwrap();
    run("mono", &values, |_| {
        i64::from(time_clock::monotonic().unwrap().nanoseconds >= 0)
    });
    run("civil", &values, |sec| {
        let x = time_datetime::from_epoch(sec, 0).unwrap();
        x.date.year + x.date.month + x.date.day + x.time.hour + x.time.minute + x.time.second
    });
    #[cfg(current)]
    {
        let berlin = time_zone::load(&"Europe/Berlin".to_string()).unwrap();
        run("offset", &values, |seconds| {
            time_zone::offset_at(
                &berlin,
                &time_datetime::Epoch {
                    seconds,
                    nanosecond: 0,
                },
            )
            .unwrap()
        });
        let texts = [
            "1969-12-31T23:59:59.999999999Z",
            "2024-10-27T02:30:00+02:00",
            "2024-10-27T06:15:00.123+05:45",
            "2000-02-29T00:00:00Z",
        ]
        .map(String::from);
        run("text", &values, |sec| {
            let input = &texts[sec as usize & 3];
            let out = time_datetime::format(&time_datetime::parse(input).unwrap()).unwrap();
            assert_eq!(&out, input);
            out.len() as i64
        });
    }
}
