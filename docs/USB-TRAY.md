# USB display output and system tray in Rust

This is the historical experiment at `730fd2e`. See the [current Rust edition](RUST-EDITION.md) for its default compatibility provider, saved launch preferences and updated window and tray controls.

For per-update CPU and memory measurements over an hour per application, see the [continuous stability report](TRAY-STABILITY.md). The short-run results below use the original observer.

This experimental Windows x64 build monitors the [same eight native readings](PAWNIO-NATIVE.md) as the PawnIO preview. It supports one verified AA88:8666 HID display, an Intel Core i5-12400F, an MSI PRO H610M-B DDR4 (MS-7D46, NCT6687D) and an NVIDIA RTX 3060 on the test PC. It requires existing drivers including PawnIO. It does not change fan or pump settings, install a driver, register an autostart task or save sending preferences.

## Run the app

Build from a trusted checkout in a regular PowerShell 7.2+ window with `./build/Build-Rust.ps1`. The executable and probe are in `out/rust/release`. Alternatively extract the portable ZIP. Run from the directory containing the executables in a PowerShell window with administrator access for PawnIO.

| Command | What happens |
| --- | --- |
| `./coolersync-probe.exe --native` | Check that all eight readings are native, both PawnIO components are OK and a packet can be encoded. |
| `./coolersync-probe.exe --check-usb` | Inspect HID metadata and check for legacy apps and services. This does not reserve the display or write a report. |
| `./coolersync-rust.exe --native` | Open the dashboard with USB output off. |
| `./coolersync-rust.exe --tray --native` | Monitor in the tray with USB output off. |
| `./coolersync-rust.exe --tray --send` | Start in the tray and request real USB updates from native readings. |

Close other display senders before enabling USB. With CoolerSync C#, use **Exit CoolerSync** in its tray menu. Closing the window alone leaves it running. In Rust, both the close and minimize buttons hide the dashboard. Left-click its icon to restore it. Right-click for **Open dashboard**, **Start sending** or **Stop sending**, and **Exit CoolerSync**. The tooltip shows CPU temperature and output state. The button at the bottom of the dashboard also toggles sending.

USB starts disabled unless explicitly requested. The default monitor can still fill missing fields from a local C# status file. Shared values can appear on screen but can never authorize a write. Using `--send` selects native mode and rejects a custom status file. The sender waits for three consecutive complete native samples. A lost reading, device change, stop event, conflict or failed write stops an active session. Check the status and select **Start sending** after correcting the problem.

## Device checks

The Rust sender uses the same per-session stop event as the C# sender. It refuses an existing reservation. It checks for a single matching HID interface, verifies the selected path on every update, checks legacy processes and the tifSer service, and reads the HID attributes and capabilities on the exclusive write handle. The required input and output report lengths are 11 bytes with zero feature bytes, usage page 1 and usage 0. The sender checks freshness again just before the write and requires exactly 11 bytes accepted by Windows. There are no feature commands or retries on partial writes. A successful write confirms acceptance by the OS. It cannot verify what appears on the physical display.

The notification icon follows the [Windows notification area API](https://learn.microsoft.com/en-us/windows/win32/shell/notification-area). The monitor retains a 60-sample chart history and skips dashboard painting while hidden. The tray icon is re-registered after an Explorer restart.

## Reproduce the measurement

Run these commands in a regular PowerShell window. The smoke check uses real icons with transmission disabled. Partial samples are allowed in smoke mode and the output is marked non-comparable.

```powershell
./build/Build.ps1
./build/Compare-Tray.ps1 -Smoke -Samples 5 -Rounds 1
```

For real USB measurements, exit any existing sender first, then run the following from a trusted checkout.

```powershell
./build/Compare-Tray.ps1 -Send -Elevate -Samples 20 -Rounds 2
```

For this PC's existing installation, the additional switch `-PauseInstalled` authorizes a temporary handoff. It checks for a single healthy installed instance, the exact installed tray task and compatible startup preferences. It uses [Windows Restart Manager](https://learn.microsoft.com/en-us/windows/win32/api/restartmanager/nf-restartmanager-rmregisterresources) for that PID and start time without forced shutdown. The worker restores the original task in a finally block and verifies that at least two status updates show active transmission in the tray. The display may retain the last reading briefly between processes. If the worker is interrupted externally, check that the installed task is running and the counter is advancing.

The script compiles both applications before requesting UAC for the measurement worker. The Rust probe must report eight native readings, a valid packet and a compatible device before the handoff. Each instrumented application runs by itself, polls every second and creates a real notification icon with interactive menu actions disabled for the measurement. The second round reverses the order. Four warm-up ticks precede each block. Both implementations use their normal USB transports, including writes during eligible warm-up ticks. The script checks the measured rows for hidden state, full coverage and successful writes. Results are local to `out/tray-bench/runs/<run-id>`.

The primary metric is the change in process cycles between the warm-up header and the last row divided by measured updates. The parent also samples the working set, private committed bytes and CPU time. CPU percentages are normalized across logical processors. Short intervals can be below the resolution of that time counter. Latency starts before polling and ends after the synchronous USB and tray work. The p95 is the nearest-rank value from the pooled individual times for that application. Neither startup nor the idle wait is timed as update latency.

The C# measurement uses the optimized PDH collector, LibreHardwareMonitor, WinForms, HID discovery, the normal display sender and a temporary local status file removed at exit. Rust uses targeted device access, the same Win32 tray loop as the interactive build and no status file. These differences are part of the measured workloads. The results describe these two implementations on this PC and do not isolate a programming language effect.

## Local results on 2026-12-23

Both applications sent all 40 measured updates with eight valid native readings, a hidden dashboard and an active notification icon. Windows accepted the full 11-byte output report on every measured tick. The separate Rust sensor probe reported zero shared or missing fields. The installed C# instance was closed normally before the trial. Its scheduled task was running again afterward, with the application in the tray and the update count increasing.

| Tray measurement with real USB | Optimized C# | Rust | Reduction |
| --- | ---: | ---: | ---: |
| Successful updates | 40/40 | 40/40 | — |
| Process cycles per update | 93,680,577 | 15,460,306 | 83.50% |
| Mean resident memory | 91.754 MiB | 40.772 MiB | 55.56% |
| Mean private committed memory | 64.329 MiB | 34.207 MiB | 46.82% |
| Process CPU as a share of machine time | 0.3071% | 0.0098% | — |
| Median update time | 194.6339 ms | 12.3666 ms | 93.65% |
| p95 update time | 218.2347 ms | 15.3922 ms | 92.95% |
| Slowest update | 248.8790 ms | 15.5789 ms | — |

The primary result held in both orders. C# used 91.62 million then 95.74 million cycles per update. Rust used 15.39 million then 15.53 million. The CPU timer reported 0 ms for the first Rust block and 46.875 ms for the second. Use the cycle counts for the comparison because the CPU percentages are sensitive to timer granularity. Both apps still send once per second. These are short tests of fresh processes. Memory can change over a longer session.

A separate monitor-only check ran without elevation. Both processes stayed in the tray for 40 measured updates each, with five available readings and zero writes. Its results were excluded from the live comparison. The installed version 1.0.0.1 was also measured passively before changes. That longer-running process used 98,213,216 cycles per update across 14 intervals and its working set averaged 30.59 MiB. Differences in executable version and process lifetime preclude treating its memory as the optimized control.

### Autoresearch

One implementation experiment was kept. None were discarded and none crashed. The initial request for elevation timed out before the measurement worker could start. The retry completed after user approval. The raw drop from the passive baseline was 84.26%. The matched comparison with the optimized C# sender yielded 83.50% fewer cycles per update and is the primary result. The first commit identifies the workspace at baseline, not the build of the installed binary.

| Experiment | Commit | Cycles per update | Status | Description |
| --- | --- | ---: | --- | --- |
| 0 | `e6e1a1f` | 98,213,216 | baseline | Installed C# 1.0.0.1 before changes, 14 real tray updates, cycles per update (context only) |
| 1 | `1ea0973` | 15,460,306 | keep | Rust USB tray, 40/40 valid, optimized C# control 93,680,577 cycles/update, 40/40 valid |

The most important changes are the native HID session with a verified 11-byte write, a hidden-window loop that keeps updating without drawing the dashboard, and a tray benchmark that verifies the sender state at each tick. The measured branch history from `git log --oneline e6e1a1f..00b6c53` follows.

```text
00b6c53 bench: wait for monitor-only samples before the live USB handoff
b767388 bench: preserve sender recovery if Task Scheduler becomes unavailable
d65c428 test: verify tray notifications and window closing without USB access
1ea0973 experiment: send verified native HID reports and measure both apps in the system tray
```

The validation suite passed 24 Rust tests and 67 C# checks. Rust formatting and Clippy with warnings treated as errors also passed. Unit tests cover the recorded packet, metadata and source validation, stale reads, contention, device changes, short writes, the tray callbacks and the window's close and minimize behavior.

For the next comparison, run both senders over longer intervals, then repeat with equivalent status-file logging to separate its cost. Verify the display visually and test suspend and resume before considering replacement of the installed application.
