// SPDX-License-Identifier: MPL-2.0
//! Only the common Windows collector, with no dashboard or status-file I/O.
use coolersync::windows::Counters;
use std::{
    io::{self, BufRead, Write},
    time::Instant,
};

fn main() -> io::Result<()> {
    let mut counters = Counters::new();
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        if line? != "poll" {
            break;
        }
        let start = Instant::now();
        let row = counters.poll();
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        write!(output, "{ms:.6}")?;
        for field in row {
            match field {
                Some(n) => write!(output, " {n}")?,
                None => write!(output, " -")?,
            }
        }
        writeln!(output, " PDH")?;
        output.flush()?;
    }
    Ok(())
}
