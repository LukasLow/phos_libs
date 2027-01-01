//! Optional executable linked directly against the generated library.
use format_csv as csv;
use std::{hint::black_box, time::Instant};

#[allow(dead_code)]
#[path = "benchmark.rs"]
mod probe;

fn measure(label: &str, count: usize, mut run: impl FnMut()) {
    for _ in 0..3 {
        run();
    }
    print!("{label} ");
    probe::allocation_sample(&mut run, |_| {});
    let mut samples = [0u128; 9];
    for ns in &mut samples {
        let start = Instant::now();
        for _ in 0..count {
            run();
        }
        *ns = start.elapsed().as_nanos() / count as u128;
    }
    samples.sort();
    println!("{label} ns {} {} {}", samples[0], samples[4], samples[8]);
}

fn main() {
    let limits = csv::CsvLimits {
        field_bytes: 200000,
        record_bytes: 300000,
        columns: 4,
        total_bytes: 300000,
        records: 512,
    };
    let options = csv::CsvWriteOptions {
        dialect: csv::csv_dialect(),
        limits: limits.clone(),
        quoting: csv::CsvQuoteMode::Minimal,
        line_ending: csv::CsvLineEnding::Lf,
        spreadsheet: csv::CsvSpreadsheetMode::Preserve,
        expected_columns: 4,
    };
    for (n, repeat, iterations) in [(0, 1, 1000), (256, 1, 10), (1, 8192, 2)] {
        let field = "é🙂,\"a\n".repeat(repeat);
        let row = vec!["alpha".into(), field.clone(), "42".into(), "true".into()];
        let rows = vec![row.clone(); n];
        let wire = format!("alpha,\"{}\",42,true\n", field.replace('"', "\"\"")).repeat(n);
        println!("rows {n} bytes {}", wire.len());
        measure("read_all", iterations, || {
            let out = csv::read_all(black_box(&wire), &options.dialect, &limits, 4).unwrap();
            assert_eq!(out, rows);
        });
        measure("write_all", iterations, || {
            assert_eq!(csv::write_all(black_box(&rows), &options).unwrap(), wire);
        });
        #[cfg(not(baseline))]
        {
            use csv::input::ReadOutcome;
            let opts = csv::CsvReadOptions {
                dialect: csv::csv_dialect(),
                limits: limits.clone(),
                expected_columns: 4,
                comment: 0,
            };
            let mut buffer = csv::csv_buffer();
            measure("next_into", iterations, || {
                let mut state = csv::csv_reader();
                while csv::next_into(black_box(&wire), &mut state, &opts, &mut buffer).unwrap() {
                    assert_eq!(buffer.row.fields, row);
                }
                assert_eq!(state.records, n as i64);
            });
            let run_input = |input: &mut csv::CsvInput, buffer: &mut csv::CsvBuffer| {
                let mut src = black_box(wire.as_bytes());
                while csv::read_stream(&mut src, input, &opts, buffer, |src, buf| {
                    if src.is_empty() {
                        return Ok(ReadOutcome::Eof);
                    }
                    let size = buf.len().min(src.len());
                    buf[..size].copy_from_slice(&src[..size]);
                    *src = &src[size..];
                    Ok(ReadOutcome::Data(size as i64))
                })
                .unwrap()
                {
                    assert_eq!(buffer.row.fields, row);
                }
                assert_eq!(input.cursor.records, n as i64);
            };
            measure("cold_stream", iterations, || {
                run_input(&mut csv::csv_input(), &mut csv::csv_buffer());
            });
            let mut input = csv::csv_input();
            measure("read_stream", iterations, || {
                input.cursor = csv::csv_reader();
                input.offset = 0;
                input.end = 0;
                input.eof = false;
                run_input(&mut input, &mut buffer);
            });
            let mut output = csv::csv_output();
            let mut dest = Vec::with_capacity(wire.len());
            measure("write_stream", iterations, || {
                output.records = 0;
                output.written = 0;
                dest.clear();
                for record in black_box(&rows) {
                    csv::write_stream(&mut dest, &mut output, record, &options, |dest, buf| {
                        dest.extend_from_slice(buf);
                        Ok(buf.len() as i64)
                    })
                    .unwrap();
                }
                assert_eq!(dest, wire.as_bytes());
            });
            if n > 0 {
                let schema = [
                    csv::CsvColumn::Text,
                    csv::CsvColumn::Text,
                    csv::CsvColumn::Integer,
                    csv::CsvColumn::Boolean,
                ];
                let expected = [
                    csv::CsvValue::Text("alpha".into()),
                    csv::CsvValue::Text(field),
                    csv::CsvValue::Integer(42),
                    csv::CsvValue::Boolean(true),
                ];
                measure("convert_row", iterations, || {
                    for _ in 0..n {
                        assert_eq!(
                            csv::convert_row(black_box(&buffer.row), &schema).unwrap(),
                            expected
                        );
                    }
                });
            }
        }
    }
}
