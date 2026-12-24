# First Rust preview and Windows counter comparison

This report describes the earlier five-sensor build at `b3ba9a2`. See the [native PawnIO experiment](PAWNIO-NATIVE.md) for the first eight-sensor version and the [current Rust edition](RUST-EDITION.md) for the full dashboard.

This branch contains two Windows x64 monitors. The regular C# dashboard uses a persistent Windows Performance Data Helper (PDH) query for CPU package power. The Rust preview is a separate, read-only desktop application. Neither build script installs an application or sends a USB report.

## Run the preview

Build on Windows 10 or 11 x64 with PowerShell 7 and a current stable Rust toolchain. Run from the repository root.

```powershell
./build/Build-Rust.ps1
./out/rust/release/coolersync-rust.exe
```

The Rust build runs the tests and compiles the three release executables with [Cargo.lock](../experimental/rust/Cargo.lock). It uses Cargo on PATH or an existing local toolchain in `.cache/rust`. The first build needs network access for the locked dependencies. The executable does not require the .NET runtime or elevation.

- **Native** means that Rust read the value. Windows supplies CPU usage, memory usage and package 0 power when RAPL is available. NVML can supply temperature and utilization for NVIDIA device 0. Allow two polls for interval counters.
- **Shared** means that the preview filled a gap from a local CoolerSync sample. It looks for `%ProgramFiles%\CoolerSync\status.json`. On the test PC, the installed C# application supplied CPU temperature, motherboard temperature and fan RPM. Its resource use is additional to the preview.
- **Unavailable** means that the preview lacks a valid reading. The monitor ignores synthetic, future and older-than-five-second shared samples. It keeps the CPU package and temperature paired, and never fills in a partial native GPU pair from another provider.

For a standalone run use `--native`. For a nonstandard installation use `--status PATH` with the full path to a trusted local status file. Closing the window exits the preview. It has no tray service, autostart, preference changes, driver installation or USB transport. It cannot replace the C# display sender.

```powershell
./out/rust/release/coolersync-rust.exe --native
./out/rust/release/coolersync-probe.exe --native
./out/rust/release/coolersync-probe.exe
```

The probes report field names and whether all eight values can form an 11-byte packet. They do not print hardware identifiers or send packets. A test in each language checks the same recorded packet.

![Rust dashboard with simulated values and sensor sources](images/rust-preview.png)

## Reproduce the comparison

The C# build uses .NET Framework 4.8. Run the following commands sequentially, with an available Windows RAPL package 0 counter. The benchmark runs without a cooler, LibreHardwareMonitor polling or direct driver access. The optional shared coverage check only reads an existing status file.

```powershell
./build/Build.ps1
./build/Compare.ps1 -Samples 30 -Rounds 2
./build/Check-Power.ps1
```

[Compare.ps1](../build/Compare.ps1) starts a separate process for each variant. It reverses the order every other round. Each child receives two warm-up polls followed by timed polls at 1.05-second intervals. The parent rejects a run if a required value is missing, out of range, or reported by the wrong power provider. A timestamped directory in `out/compare` contains the individual durations, working sets, power provider, coverage and summary. The primary metric is the nearest-rank 95th percentile of elapsed milliseconds, lower is better.

| Variant | CPU and memory | Package power |
| --- | --- | --- |
| Original | GetSystemTimes and GlobalMemoryStatusEx | Original WMI Energy Meter query |
| Optimized | Same Windows calls in C# | Persistent PDH query with WMI fallback in the application |
| Rust | Same Windows calls from Rust | Persistent PDH query, no WMI in native mode |

The timed section ends before formatting, IPC, sensor discovery, status-file parsing, rendering and USB operations. A faster timed section reduces how long these three readings take. It does not change the configured refresh rate. The original and optimized C# probes use the same executable logic with a provider switch. Their file size excludes the already installed .NET Framework.

CPU measurements cover the probe process including the console protocol. They exclude work in other processes such as the WMI provider. Short runs can register zero processor time because of timer granularity. Cycle counts offer another comparison on the same machine. Working set is resident process memory. The helper executables exclude the dashboard and their memory and sizes do not represent full installations.

[Check-Power.ps1](../build/Check-Power.ps1) compares the C# PDH and WMI readings over 20 pairs. One PDH snapshot immediately precedes the blocking WMI query and a second follows it. This approximates the WMI observation interval for a separate check of power units. Ordinary one-second PDH readings average a different interval and can differ under bursty loads.

## Initial autoresearch runs

The target was to reduce p95 latency in milliseconds while preserving all three common readings. Each successful run used 30 measured polls. The following table records the initial decisions from the local experiment log. The Rust dashboard stays separate from the C# application so the preview can be inspected regardless of its score.

| Run | Commit | p95 (ms) | Decision |
| --- | --- | ---: | --- |
| 0 | `507420d` | 272.1900 | Baseline with the original Windows code and a stub after the three counters |
| 1 | `8299249` | 0.5863 | Keep the persistent counter in C# |
| 2 | `2edeaa9` | — | Failed to link the DWM import with the local GNU toolchain. Removed from branch history. |
| 3 | `fde80b7` | 1.1922 | No replacement of the C# collector. Keep Rust as an independent, read-only preview. |

The third experiment loads the optional dark title bar API from the Windows system directory. It links successfully with the self-contained Rust GNU toolchain. The experiment budget was three attempts, with one optimization accepted, one build failure and one alternative retained for comparison only.

## Validation on 23 December 2026

Tested on one Windows x64 PC with 12 logical processors, .NET Framework 4.8 and Rust 1.100.1 (Windows GNU). The installed C# application remained active in the tray. The benchmark used commit `46a9769`, two rounds of 30 measured polls per variant, and the opposite execution order in round two. Percentiles below use all 60 durations per variant, grouped before sorting.

| Probe | p50 (ms) | p95 (ms) | Mean resident MiB | Mean cycles per poll | Probe bytes |
| --- | ---: | ---: | ---: | ---: | ---: |
| C# WMI | 269.1933 | 272.1894 | 20.01 | 5,203,670 | 9,728 |
| C# PDH | 0.1971 | 0.4442 | 27.07 | 386,843 | 9,728 |
| Rust PDH | 0.1648 | 0.3542 | 12.62 | 263,819 | 277,504 |

| Round | Variant | p95 (ms) | Process CPU (ms) | Mean resident MiB |
| ---: | --- | ---: | ---: | ---: |
| 1 | C# WMI | 272.7364 | 125.000 | 20.03 |
| 1 | C# PDH | 0.4442 | 15.625 | 27.07 |
| 1 | Rust PDH | 0.2950 | Below timer resolution | 12.62 |
| 2 | Rust PDH | 0.5038 | Below timer resolution | 12.62 |
| 2 | C# PDH | 0.4631 | 15.625 | 27.08 |
| 2 | C# WMI | 270.7492 | 31.250 | 20.00 |

**Decision.** Keep the PDH change in the experimental C# build. It cut p95 for the Windows stage by 99.84%, with a 7.06 MiB increase in the probe's working set. The Rust probe used 53.4% less resident memory than the optimized C# probe. Its pooled p95 was 0.09 ms lower, but each implementation won one round. These runs do not establish a consistent latency advantage for Rust.

The separate 20-pair check at `33a2cc4` measured a mean absolute difference of 0.3122 W and a maximum of 0.9444 W between PDH and WMI. This is a consistency check on one PC. Neither API was treated as a calibrated reference.

The standalone Rust dashboard executable was 336,896 bytes. The optimized C# dashboard executable was 227,328 bytes before its DLLs and shared runtime. The dashboards have different capabilities. Both the native Rust probe and the shared-mode probe obtained five native readings. Only the shared-mode probe had enough readings to prepare a complete packet. No USB writes were performed by any test. The C# suite reported 67 checks and the Rust suite reported 7 passing tests.

The retained changes are `507420d` for the benchmark, `8299249` for PDH in C#, `fde80b7` for the preview, `46a9769` for validation and `33a2cc4` for the separate power check and notices.

A future migration would need independent CPU temperature, motherboard and fan providers, support for more GPUs, and validation on different motherboards. Compare complete applications with identical sensor coverage and display behavior before deciding whether to migrate.
