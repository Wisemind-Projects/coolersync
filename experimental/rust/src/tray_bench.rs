// SPDX-License-Identifier: MPL-2.0
//! Instrument the real native tray loop. Only an explicit --send allows writes.
#![windows_subsystem = "windows"]
use coolersync::dashboard::measure_tray;
use std::{
    env,
    fs::OpenOptions,
    io::{self, Write},
    mem::size_of,
    os::windows::{fs::OpenOptionsExt, io::RawHandle},
    thread,
    time::{Duration, Instant},
};

const HEADER: &[u8] =
    b"ms,coverage,packet,sent,tray,seq,elapsedUs,cpu100ns,cycles,rssBytes,privateBytes,handles\n";

// Win64 PROCESS_MEMORY_COUNTERS_EX. All sizes are byte counts.
#[repr(C)]
#[derive(Default)]
struct Memory {
    size: u32,
    page_faults: u32,
    peak_working_set: usize,
    working_set: usize,
    quota: [usize; 4],
    pagefile: [usize; 2],
    private_usage: usize,
}
const _: () = assert!(size_of::<Memory>() == 80);

type FileTime = [u32; 2];

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> RawHandle;
    fn GetProcessTimes(
        process: RawHandle,
        created: *mut FileTime,
        exited: *mut FileTime,
        kernel: *mut FileTime,
        user: *mut FileTime,
    ) -> i32;
    fn QueryProcessCycleTime(process: RawHandle, cycles: *mut u64) -> i32;
    fn K32GetProcessMemoryInfo(process: RawHandle, info: *mut Memory, size: u32) -> i32;
    fn GetProcessHandleCount(process: RawHandle, count: *mut u32) -> i32;
}

struct Snapshot {
    time: Instant,
    cpu: u64,
    cycles: u64,
    rss: usize,
    private: usize,
    handles: u32,
}

impl Snapshot {
    fn capture() -> io::Result<Self> {
        let time = Instant::now();
        let mut created = [0; 2];
        let mut exited = [0; 2];
        let mut kernel = [0; 2];
        let mut user = [0; 2];
        let mut cycles = 0;
        let mut handles = 0;
        let size = size_of::<Memory>() as u32;
        let mut memory = Memory {
            size,
            ..Default::default()
        };
        // SAFETY: GetCurrentProcess returns a borrowed pseudo-handle. Each
        // synchronous call gets distinct writable buffers matching the Win64 ABI.
        unsafe {
            let process = GetCurrentProcess();
            if GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user) == 0
                || QueryProcessCycleTime(process, &mut cycles) == 0
                || K32GetProcessMemoryInfo(process, &mut memory, size) == 0
                || GetProcessHandleCount(process, &mut handles) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        let ticks = |[low, high]: FileTime| u64::from(low) | (u64::from(high) << 32);
        Ok(Self {
            time,
            cpu: ticks(kernel) + ticks(user),
            cycles,
            rss: memory.working_set,
            private: memory.private_usage,
            handles,
        })
    }
}

fn main() -> io::Result<()> {
    let mut args = env::args().skip(1);
    let count = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|n| (5..=21600).contains(n))
        .ok_or_else(|| io::Error::other("Expected 5 to 21600 samples"))?;
    let send = match (args.next().as_deref(), args.next()) {
        (Some("--smoke"), None) => false,
        (Some("--send"), None) => true,
        _ => return Err(io::Error::other("Expected exactly one mode")),
    };
    let path = env::current_exe()?.with_file_name("TrayBench.csv");
    let stop = path.with_file_name("stop.request");
    let mut csv = OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(1)
        .open(path)?;
    let mut i = 0;
    let mut baseline = None;
    measure_tray(send, |frame| {
        i += 1;
        if !frame.hidden || (i >= 4 && frame.sent != send) {
            return Err(io::Error::other("Unexpected tray or USB state"));
        }
        if i == 3 {
            Snapshot::capture()?;
        } else if i == 4 {
            csv.write_all(HEADER)?;
            csv.flush()?;
            baseline = Some(Snapshot::capture()?);
        } else if i > 4 {
            let current = Snapshot::capture()?;
            let start = baseline
                .as_ref()
                .ok_or_else(|| io::Error::other("Missing baseline"))?;
            let invalid = || io::Error::other("Non-monotonic process counters");
            let elapsed = current
                .time
                .checked_duration_since(start.time)
                .ok_or_else(invalid)?;
            let cpu = current.cpu.checked_sub(start.cpu).ok_or_else(invalid)?;
            let cycles = current
                .cycles
                .checked_sub(start.cycles)
                .ok_or_else(invalid)?;
            let line = format!(
                "{:.6},{},{},{},1,{},{},{},{},{},{},{}\n",
                frame.elapsed.as_secs_f64() * 1000.0,
                frame.coverage,
                u8::from(frame.packet),
                u8::from(frame.sent),
                i - 4,
                elapsed.as_micros(),
                cpu,
                cycles,
                current.rss,
                current.private,
                current.handles,
            );
            csv.write_all(line.as_bytes())?;
            csv.flush()?;
        }
        if count > 120 && stop.try_exists()? {
            return Ok(false);
        }
        if i == count + 4 {
            thread::sleep(Duration::from_millis(300));
            return Ok(false);
        }
        Ok(true)
    })
}
