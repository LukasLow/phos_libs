// Optional independent audit of the actual Prod rlibs, outside the offline suite.
use std::io::{self, BufRead};

fn main() {
    let mut previous = None::<time_zone::Zone>;
    let mut count = 0;
    let mut zones = 0;
    let mut ambiguous = 0;
    for row in io::stdin().lock().lines() {
        let row = row.unwrap();
        let mut fields = row.split_whitespace();
        let name = fields.next().unwrap();
        let seconds = fields.next().unwrap().parse().unwrap();
        let expected: i64 = fields.next().unwrap().parse().unwrap();
        let alternate: i64 = fields.next().unwrap().parse().unwrap();
        if previous.as_ref().is_none_or(|z| z.name != name) {
            previous = Some(time_zone::load(&name.to_owned()).unwrap());
            zones += 1;
        }
        let z = previous.as_ref().unwrap();
        let stamp = time_datetime::Epoch {
            seconds,
            nanosecond: 123,
        };
        assert_eq!(time_zone::offset_at(z, &stamp).unwrap(), expected, "{row}");
        if (-5364662400..4133980800).contains(&(seconds + expected)) {
            let value = time_zone::convert(z, &stamp).unwrap();
            assert_eq!(time_datetime::to_utc(&value).unwrap(), stamp, "{row}");
            let candidates = time_zone::resolve(z, &value.local).unwrap();
            if alternate == seconds {
                assert_eq!(candidates, [stamp], "{row}");
            } else {
                ambiguous += 1;
                let earlier = time_datetime::Epoch {
                    seconds: seconds.min(alternate),
                    nanosecond: stamp.nanosecond,
                };
                let later = time_datetime::Epoch {
                    seconds: seconds.max(alternate),
                    nanosecond: stamp.nanosecond,
                };
                assert_eq!(candidates, [earlier, later], "{row}");
            }
        } else {
            assert_eq!(time_zone::convert(z, &stamp), Err(time_datetime::DateTimeErr::OutOfRange));
        }
        count += 1;
    }
    assert_eq!(zones, 598);
    assert!(ambiguous > 0);
    println!("{count} offsets checked for {zones} names, {ambiguous} ambiguous samples");
}
