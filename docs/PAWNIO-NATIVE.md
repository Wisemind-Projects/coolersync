# Native PawnIO preview at `4cf34cf`

This report describes the earlier monitor-only build. See [USB and tray mode](USB-TRAY.md) for the first sender and the [Rust edition](RUST-EDITION.md) for the current controls and hardware providers.

This Windows x64 preview reads eight fields directly on the tested machine. It can run with the C# application closed. It draws a dashboard. The probe and benchmark also check packet encoding. It never sends a USB report, adjusts fan speed, installs a driver or changes startup settings.

## Run on the tested configuration

The native profile targets an Intel Core i5-12400F, an MSI PRO H610M-B DDR4 (MS-7D46) with Nuvoton NCT6687D, an NVIDIA RTX 3060 and an already installed [PawnIO](https://pawnio.eu/) 2.2.0. It does not attempt LPC detection on other baseboards. Fan labels describe logical sensor channels. The channel used on this PC may be disconnected on another PC with the same board.

1. Build with PowerShell 7.2 or later and a recent stable x64 Rust toolchain. From the repository root, run `./build/Build-Rust.ps1` as a regular user. The script restores the locked dependencies, verifies the [official PawnIO.Modules 0.2.2 archive](https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.2) and runs the tests. The installed driver and DLL stay unchanged.
2. In an administrator PowerShell window, run `./out/rust/release/coolersync-probe.exe --native`. Check for eight entries under `native`, no missing or shared fields, both PawnIO components marked OK and a valid packet.
3. Run `./out/rust/release/coolersync-rust.exe --native` in the same window. Allow two polls for CPU usage and package power. Close the window to exit. For the portable ZIP, extract it and run `./coolersync-probe.exe --native` and `./coolersync-rust.exe --native` from the extracted directory.

The normal double-click mode can fill gaps from a running CoolerSync's local status file. The panel labels those readings **Shared**. Without elevation, PawnIO reported `AccessDenied` on this PC and only five fields were native. The `--native` option disables file sharing entirely and leaves unavailable readings blank.

| Native reading | Source |
| --- | --- |
| CPU package temperature | Intel desktop model 0x97, package thermal status and target temperature via [IntelMSR](https://github.com/namazso/PawnIO.Modules/blob/0.2.2/IntelMSR.p) |
| System temperature | [LpcIO](https://github.com/namazso/PawnIO.Modules/blob/0.2.2/LpcIO.p), NCT6687D System channel 1 |
| Fan speed | NCT6687D System Fan #3, logical channel 4, matching this PC's saved selection |
| CPU usage, RAM usage, CPU package power | Windows system times, memory status and PDH RAPL package 0 |
| GPU temperature and usage | NVIDIA NVML, device 0 |

The [NCT6687D channel map](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/Hardware/Motherboard/Lpc/Nct677X.cs) and the [CPU temperature calculation](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/blob/v0.9.6/LibreHardwareMonitorLib/Hardware/Cpu/IntelCpu.cs) follow the corresponding LibreHardwareMonitor profile. The Rust reader holds the global ISA mutex while selecting the chip, bank and index. Reading the controller requires selector writes. It does not write fan, PWM or temperature settings, enable inactive monitoring, or force access to a busy page. Unrecognized chip IDs and invalid samples fail closed.

## Reproduce the two-panel benchmark

Use the same hardware profile and the prerequisites in [BUILD.md](BUILD.md). Build from a trusted checkout. Run these commands in a normal PowerShell window.

```powershell
./build/Build.ps1
./build/Compare-Apps.ps1 -Elevate -Samples 20 -Rounds 2
```

The second command builds the monitors and requests elevation only for the measurement worker. It first runs the independent Rust probe. Each panel then runs in its own process at a one-second interval. The order reverses after the first round. Three warm-up frames precede each measured block. The script rejects a comparison if any measured frame lacks an eight-value packet. Use `-Smoke -Samples 5 -Rounds 1` without elevation to check both renderers with partial data. Smoke output is always marked non-comparable.

Each process runs its application's sensor collection, frame preparation, dashboard state updates and synchronous rendering off screen. C# uses the optimized PDH path, LibreHardwareMonitor, USB discovery and the WinForms dashboard rendered into an 876 × 480 bitmap. Rust uses direct Windows, NVML and PawnIO calls and the 876 × 450 Win32 dashboard. Rust does not perform USB discovery. No test starts an additional sender, registers a tray icon or changes user preferences. Both applications use their own rendering stacks. The test excludes actual USB transfer, physical display refresh, startup and normal background activity such as status-file logging.

The primary timing is the duration from starting a poll until the application's drawing finishes. It excludes the wait for the timer and display composition. The p95 uses the nearest rank over all individual frames in the two runs. CPU is process time divided by wall time and logical processor count. Resident memory is the mean process working set during the timed window. Each run writes local frame times, CPU and board temperatures and fan speeds to a new folder under `out/app-bench/runs`. The installed CoolerSync remained in the tray throughout this test, with its ongoing workload outside the measured processes.

The cycle count uses `QueryProcessCycleTime` from the end of warm-up to the last frame. It includes all threads, CSV output and any other work in that process over the interval. The Windows CPU timer has too little resolution for some of these samples. A reported zero is inconclusive. Cycles are useful for comparisons on this computer and should not be converted to seconds.

## Local results

On 2026-12-23, two executions of the command above produced four measured blocks per application, each containing 20 frames. The second execution added process cycle counters to the parent script. The dashboard code stayed the same. Across both executions, every measured frame had eight readings and a valid packet. The independent Rust probe reported both PawnIO components as OK and zero shared fields.

| Measurement | Optimized C# | Native Rust | Reduction |
| --- | ---: | ---: | ---: |
| Complete frames | 80/80 | 80/80 | — |
| Median time to paint | 186.3175 ms | 1.7754 ms | 99.05% |
| p95 time to paint | 203.9481 ms | 2.3687 ms | 98.84% |
| Slowest frame | 231.4920 ms | 3.4938 ms | — |
| Mean resident memory | 91.880 MiB | 38.379 MiB | 58.23% |
| CPU cycles per frame, second execution only | 93,979,512 | 4,113,152 | 95.62% |
| Executable and local DLLs | 3,284,744 bytes | 367,104 bytes | 88.82% |

The first execution measured a p95 of 208.7121 ms in C# and 2.2875 ms in Rust. Reversing the order within the second execution again produced 40 valid frames per panel, with a p95 of 193.1493 ms in C# and 2.5662 ms in Rust. The table pools the 80 raw times per panel and takes the 76th sorted time for p95. Each memory value averages the four block means. The process timer reported 0.293% of machine CPU for C# across the two executions. The Rust timer stayed below resolution in all four blocks. The cycle comparison uses the two blocks per panel from the second execution.

The C# executable alone is 227,328 bytes. Its 13 adjacent DLLs add 3,057,416 bytes. The Rust panel is one 367,104-byte executable with both modules embedded. The comparison counts executable code and local DLLs. It excludes the optional probe, startup helper, configuration files, licenses, system runtimes, separately installed drivers and the ZIP container. The Rust executable by itself is larger than the C# executable.

During the first execution, a separate observer compared each of the 40 Rust samples with the current status of the installed C# monitor. Mean absolute differences were 2.225 °C for CPU package temperature, 0.025 °C for system temperature and 9.9 RPM for the fan. The largest differences were 5 °C, 1 °C and 46 RPM. The mean time gap between CSV write and C# capture was 0.812 s. This checks that the readings track the selected channels. It cannot establish calibrated accuracy.

The main design differences are the direct package temperature read, the two targeted NCT6687D channels and the small Win32 renderer. The numbers combine all of those choices with the cost of broader hardware discovery in C#. They do not isolate the effect of the language. Both panels still update once a second. The C# app remains necessary for the physical cooler display.

## Autoresearch record

| Experiment | Commit | Native fields out of 8 | Status | Description |
| --- | --- | ---: | --- | --- |
| 0 | `b3ba9a2` | 5 | baseline | Native readings with no shared status |
| 1 | `aaf56a6` | 8 | keep | 40 of 40 complete frames for each dashboard, Rust p95 2.2875 ms |

One implementation experiment was kept, with no discarded or failed experiments. Coverage increased from 62.5% to 100%, a gain of three fields or 60% relative to the initial count. The starting build lacked three measurements, so its full-panel p95 would not meet the comparison requirements. Commit `4cf34cf` added the cycle counter for verification. The local log files are `results.tsv` and `run.log`. Run `git log --oneline b3ba9a2..HEAD` for the branch history.

The measured commits appear in the following order in the branch log.

```text
4cf34cf bench: measure process cycles for short dashboard frames
aaf56a6 experiment: collect Intel package, NCT6687D system temperature and RPM with PawnIO and benchmark real dashboard frames
```

The build passed 13 Rust tests and 67 C# checks. The next useful comparison would give both panels equivalent device discovery and measure tray-mode CPU and memory over a longer interval with USB output disabled. Before expanding the hardware profile, verify channel labels and controller behavior on each new board.
