# Continuous tray stability test

This comparison covers the direct Rust implementation tested before the [Rust edition](RUST-EDITION.md) added the full dashboard and a separate compatibility provider. The results below do not predict total process memory or CPU usage in the new default mode.

**Result on December 23, 2026.** Both senders completed 3,600 valid USB updates. In the last 900 updates, Rust used 58.23% less resident memory and 83.92% fewer CPU cycles per update than optimized C#. The installed dashboard resumed sending and both temporary system power requests were released.

| Measure | Optimized C# | Native Rust |
| --- | ---: | ---: |
| Time measured | 3,601.990 s | 3,599.975 s |
| Valid writes in the tray | 3,600/3,600 | 3,600/3,600 |
| Mean resident memory | 97.145 MiB | 41.195 MiB |
| Peak sampled resident memory | 100.621 MiB | 41.281 MiB |
| Mean private commit | 69.943 MiB | 34.418 MiB |
| Mean CPU share reported by Windows | 0.27726% | 0.00011% |
| Mean cycles per update | 92,093,799 | 14,565,141 |
| Update time p95 | 218.201 ms | 15.2561 ms |
| Longest interval between updates | 2,864.193 ms | 1,040.345 ms |
| Intervals above 1.5 s | 1 | 0 |
| Intervals above 5 s | 0 | 0 |
| Handles at start / end | 425 / 432 | 195 / 198 |

### First and last 15 minutes

| Metric | C# first | C# last | Rust first | Rust last |
| --- | ---: | ---: | ---: | ---: |
| Mean resident memory (MiB) | 94.985 | 98.819 | 41.089 | 41.276 |
| Mean private commit (MiB) | 67.421 | 73.013 | 34.432 | 34.414 |
| Mean cycles per update | 94,140,076 | 91,178,175 | 14,591,030 | 14,659,553 |
| Reported CPU share | 0.27445% | 0.27778% | 0.00029% | Below resolution |

Rust's mean working set rose by 0.187 MiB between these windows and its private commit declined by 0.018 MiB. The C# increases were 3.834 MiB and 5.592 MiB respectively. The C# process had one slow update at sample 2,122. It took 2.065 s to finish and still sent a complete packet. Neither process crashed or restarted.

The CPU time counter recorded just 46.875 ms across the entire Rust hour, with zero additional time in the final 900 updates. Two independent queries from outside the Rust process at updates 1,830 and 3,469 confirmed a 15.625 ms increase in CPU time and about 23.94 billion additional cycles over that interval. The external and internal queries use the same Windows counters. The timer readings are too coarse here for a reliable percentage reduction. Use cycles per update as the primary measure of CPU work on this host. These are not elapsed times.

This test compares the [optimized C# and native Rust USB senders](USB-TRAY.md) after an hour of uninterrupted tray use. It runs a single process per implementation and keeps that process alive across measurement windows. Only the measurement code changes. The installed dashboard, startup task, driver and fan settings are left intact.

## Reproduce

Use a trusted checkout on the supported test PC with the prerequisites in [USB-TRAY.md](USB-TRAY.md). The first commands exercise the summary math and run both collectors without USB writes.

```powershell
./build/Test-TrayStatistics.ps1
./build/Build.ps1
./build/Compare-Tray.ps1 -Smoke -Samples 5 -Rounds 1 -KeepAwake
```

The next command sends real USB updates for about one hour per process. It requests UAC once for the worker. It expects the original installed CoolerSync to be running from its normal tray task and actively updating the cooler. Omit `-PauseInstalled` only if that application is already closed.

```powershell
./build/Compare-Tray.ps1 -Elevate -Send -PauseInstalled -KeepAwake -Samples 3600 -Rounds 1
```

The worker checks the eight native readings and HID profile before the handoff. It closes the installed instance normally, runs C# first and Rust second, and restores the installed sender in a finally block. A separate check verifies that the installed application is active in the tray and its write count is increasing again. The optional [Windows execution state request](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-setthreadexecutionstate) keeps the system awake during idle time. It leaves the screen timeout and power plan unchanged. Manual sleep, power loss and logging out can interrupt a run.

Each invocation prints its directory under `out/tray-bench/runs`. To cancel cleanly, create an empty file named `stop.request` directly inside that run directory. The worker asks the active helper to stop and restores the installed application. A failed run retains partial CSV data and writes `failure.txt`. Verify the original task manually if the worker itself is terminated externally.

## Measurement

Four warm-up updates precede 3,600 measured updates at a one-second interval per process. The interval can vary slightly. Each helper records a sequence number, completion time on a monotonic clock, total user and kernel time, process cycles, working set, private commit and open handle count. Each row is flushed as it is produced. The parent checks for stalled output and validates all rows at the end. The child records the counters directly so a delayed parent cannot merge successive updates.

- **CPU share** divides the change in [process CPU time](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getprocesstimes) by elapsed time and the number of logical processors. Process cycles per update offer a second comparison independent of CPU timer quantization.
- **Resident memory** is the mean working set. **Private commit** is the mean of [PrivateUsage](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex) and can include pages outside physical RAM. Sampled peaks reflect observations once per update.
- **Stability** checks that both processes stay hidden with tray icons, every sample has all eight readings and a valid packet, and Windows accepts each full 11-byte write. Completion gaps over 1.5 seconds and 5 seconds are counted separately. A valid write alone cannot verify what the display shows.
- **Time windows** use the first and last 900 updates, about 15 minutes each. `trend.csv` groups consecutive blocks of 300 updates. `TrayBench.csv` contains individual measurements. `metrics.json` reports the overall, initial and final windows. All counter deltas use the snapshot immediately before the window.

C# includes LibreHardwareMonitor, broad device discovery and a temporary status file. Rust targets this Intel/MSI/NVIDIA configuration and does not create a status file. The apps run sequentially to avoid competing for the display. Background activity and operating system memory management can differ between the two periods. A single one-hour run cannot establish long-term leak freedom or isolate the impact of language choice.

## Run history

The December 23, 2026 test started with a two-hour target for each app. The user shortened the target while the C# process was running. That process stopped on request immediately after update 3,600. The original controller reported fewer records than its initial 7,200 target, restored the installed sender and released its power request. This was a planned stop. The continuation verified the Rust helper hash, reused the C# CSV without changing any rows, validated the shorter interval, and ran only Rust. The C# CSV in the combined run is byte-identical to the original. A fresh one-hour test needs just the single command above.

For a similar mid-run change, the optional `-ResumeFrom` parameter takes the previous 32-character run ID. The source must be a longer C# USB measurement on this PC. End that child by creating `CSharp-1/stop.request` in the source run directory after the desired number of samples. The continuation waits for the original application to resume before validating and copying the requested prefix. It will not accept a short or invalid series, or a source that has already begun measuring Rust.

### Autoresearch

One matched comparison was kept, with no discarded experiments or crashes. The initial continuation UAC request expired before its worker ran. The successful continuation used the same measurement binaries. The original short test had shown lower resource use for Rust in the first 40 updates. Here the baseline is the final 900 updates of an uninterrupted C# hour, with the same interval used for Rust.

| Experiment | Commit | Cycles per update | Status | Description |
| --- | --- | ---: | --- | --- |
| 0 | `a7506ce` | 91,178,175 | baseline | Optimized C#, 3,600 valid writes, final resident mean 98.819 MiB, final CPU 0.27778% |
| 1 | `362e7cc` | 14,659,553 | keep | Rust, 3,600 valid writes, final resident mean 41.276 MiB, final CPU timer below resolution |

The measurement changes preserve process lifetime, record per-update Windows counters and validate each frame independently of the observer's polling schedule. All 67 C# checks and 24 Rust tests passed, along with the synthetic counter and continuity tests. The measured branch history from `git log --oneline 730fd2e..362e7cc` follows.

```text
362e7cc bench: reuse measured C# samples when shortening a continuous tray test
a7506ce experiment: measure continuous tray stability and per-update resources for both senders
```

A follow-up could reverse the order and collect allocation traces for C# to investigate the change in private commit. The observed growth alone does not establish a leak.
