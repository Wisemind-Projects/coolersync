// SPDX-License-Identifier: MPL-2.0
//! Time native sensor polling, packet encoding and an offscreen dashboard paint.
#![windows_subsystem = "windows"]
use coolersync::{dashboard, packet, Monitor};
use std::{
    env,
    fs::OpenOptions,
    hint::black_box,
    io::{self, BufWriter, Write},
    os::windows::fs::OpenOptionsExt,
    thread,
    time::{Duration, Instant},
};

fn field(value: Option<u32>) -> String {
    value.map(|n| n.to_string()).unwrap_or_default()
}

fn main() -> io::Result<()> {
    const WARMUP: usize = 3;
    let mut args = env::args_os().skip(1);
    let samples = args
        .next()
        .and_then(|s| s.to_str()?.parse::<usize>().ok())
        .filter(|n| (5..=120).contains(n) && args.next().is_none())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected a sample count from 5 to 120",
            )
        })?;

    let path = env::current_exe()?.with_file_name("RustBench.csv");
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(1) // FILE_SHARE_READ for the parent.
        .open(path)?;
    let mut csv = BufWriter::new(file);
    let mut monitor = Monitor::native();
    let mut count = 0;
    dashboard::benchmark(|paint| {
        let start = Instant::now();
        let (values, shared) = monitor.poll();
        let encoded = black_box(packet(values));
        paint((values, shared))?;
        let ms = start.elapsed().as_secs_f64() * 1000.0;

        if shared.contains(&true) {
            return Err(io::Error::other("Expected native readings only"));
        }
        count += 1;
        if count < WARMUP {
            return Ok(true);
        }
        if count == WARMUP {
            // The parent starts measuring CPU and memory when the file becomes nonempty.
            writeln!(csv, "ms,cpu,board,rpm,coverage,packet")?;
        } else {
            writeln!(
                csv,
                "{ms:.6},{},{},{},{},{}",
                field(values[0]),
                field(values[4]),
                field(values[6]),
                values.iter().flatten().count(),
                u8::from(encoded.is_some())
            )?;
        }
        csv.flush()?;
        if count == WARMUP + samples {
            // Let the parent observe the final counters before teardown.
            thread::sleep(Duration::from_millis(200));
            return Ok(false);
        }
        Ok(true)
    })
}
