// SPDX-License-Identifier: MPL-2.0
//! Instrument the real native tray loop. Only an explicit --send allows writes.
#![windows_subsystem = "windows"]
use coolersync::dashboard::measure_tray;
use std::{
    env,
    fs::OpenOptions,
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    thread,
    time::Duration,
};

fn main() -> io::Result<()> {
    let mut args = env::args().skip(1);
    let count = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|n| (5..=120).contains(n))
        .ok_or_else(|| io::Error::other("Expected 5 to 120 samples"))?;
    let send = match (args.next().as_deref(), args.next()) {
        (Some("--smoke"), None) => false,
        (Some("--send"), None) => true,
        _ => return Err(io::Error::other("Expected exactly one mode")),
    };
    let path = env::current_exe()?.with_file_name("TrayBench.csv");
    let mut csv = OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(1)
        .open(path)?;
    let mut i = 0;
    measure_tray(send, |frame| {
        i += 1;
        if !frame.hidden || (i >= 4 && frame.sent != send) {
            return Err(io::Error::other("Unexpected tray or USB state"));
        }
        let line = if i == 4 {
            "ms,coverage,packet,sent,tray\n".to_owned()
        } else if i > 4 {
            format!(
                "{:.6},{},{},{},1\n",
                frame.elapsed.as_secs_f64() * 1000.0,
                frame.coverage,
                u8::from(frame.packet),
                u8::from(frame.sent)
            )
        } else {
            return Ok(true);
        };
        csv.write_all(line.as_bytes())?;
        csv.flush()?;
        if i == count + 4 {
            thread::sleep(Duration::from_millis(300));
            return Ok(false);
        }
        Ok(true)
    })
}
