# Rust sensor provider experiment

Keep LibreHardwareMonitor and its .NET Framework helper in the default edition for broader hardware support. The [standalone package](RUST-NATIVE.md) provides the same measured catalog on the reference i5-12400F, MSI PRO H610M-B DDR4 (MS-7D46, NCT6687D) and GeForce RTX 3060. This result covers one PC.

## Results

Two experiments ran after the baseline. Both were kept and neither crashed. The primary metric fell from one application helper to zero, a 100% reduction. The working set fell by 64.378 MiB (68.1%). The main changes were direct Intel and board monitoring, GPU discovery through NVAPI and Windows graphics statistics, and compile-time exclusion of the managed bridge.

| Experiment | Commit | AuxProcesses | Decision | Description |
| --- | --- | ---: | --- | --- |
| 0 | `43f20d5` | 1 | baseline | Compatible with CLR, 94.482 MiB resident, 50 entries, 39 live, 8/8 |
| 1 | `1c1d799` | 0 | keep | Standalone, 32.666 MiB resident, 50 entries, 39 live, 8/8, same sources, no CLR |
| 2 | `88e152c` | 0 | keep | Deferred WMI, 30.104 MiB resident, 50 entries, 39 live, 8/8, same sources, no CLR |

| Elevated, 8 measured intervals | Compatible | Standalone | Standalone with deferred WMI |
| --- | ---: | ---: | ---: |
| Application helpers | 1 | 0 | 0 |
| Processes with CLR loaded | 1 | 0 | 0 |
| Mean resident memory (MiB) | 94.482 | 32.666 | 30.104 |
| Mean private bytes (MiB) | 58.162 | 19.118 | 18.607 |
| CPU, whole computer (%) | 0.2811 | 0.2454 | 0.2639 |
| CPU cycles per poll | 94,561,679 | 77,420,712 | 64,340,640 |
| Poll p95 (ms) | 249.612 | 41.642 | 38.628 |
| Catalog entries / with values | 50 / 39 | 50 / 39 | 50 / 39 |
| Fresh, complete samples | 8 / 8 | 8 / 8 | 8 / 8 |

No entries were lost or added. All channels with values in every reference sample also had a value in every standalone sample. Experiment 2 defers the fallback WMI query during the first poll when the Windows energy counter is configured. That poll already lacks a CPU usage interval. WMI remains available if the counter cannot be opened or subsequent readings fail.

The first UAC prompt for experiment 2 expired. After the user requested a retry, the same candidate was restored and verified with the same probe SHA-256 as the unelevated run. Both native runs achieved zero helpers. Experiment 2 used 2.562 MiB less resident memory than experiment 1. It was retained on that criterion despite a slightly higher CPU percentage. The default mode in the regular build still uses the managed provider.

## Reproduction

From the repository root on Windows x64, use PowerShell 7.2+ and the [build prerequisites](BUILD.md#rust-edition). Keep the same privileges for both runs. The first command prepares the compatibility probe. The second builds and packages the standalone probe in an isolated target directory.

```powershell
./build/Build-Rust.ps1
./build/Package-Standalone.ps1
./build/Compare-Providers.ps1 -Mode Compatible -Elevate *> run.log
$reference = (Get-Content run.log -First 1).Split(' ')[-1]
./build/Compare-Providers.ps1 -Mode Native -Reference $reference -Elevate *> run.log
Get-Content run.log
```

Raw frames, SHA-256, sampled process trees, revision and summary are local under `out/providers/<run>`. The elevated reference run was `2541735b420046e1a40466209386177b` and the standalone runs were `c0937a0e7204475b8957173cf6105a34` and `e67de00268b346a8b4bfe61dd9c44af1`. Source code history from `ab82cb6` through the selected experiment follows.

```text
88e152c experiment: defer WMI while the native power counter warms up
ebcfef0 fix: pass the regular Cargo binary selector as one argument
1c1d799 experiment: read the reference sensor catalog in a standalone Rust process
43f20d5 bench: compare sensor catalogs and full process trees without USB writes
```

## How the measurements work

The dashboard and read-only probe use the same poller and source selection. The test starts one probe at a time and uses the default preferences. Native runs use a fresh directory with just the standalone probe. The Windows measurement script itself is outside the measured tree. Neither a preference file nor the installed application's telemetry supplies any reading to the benchmark. The two warm-up polls are followed by a reference snapshot and eight one-second intervals. The process tree must remain stable throughout.

- Auxiliaries exclude Windows console hosts. The RAM and CPU totals include every sampled descendant, including two console hosts for compatibility and one for standalone. Summed working sets can count shared pages twice. Private memory is the process private byte count.
- The CLR count comes from loaded modules in the entire sampled tree. The standalone feature also excludes the bridge at compile time. The package script checks PE headers and looks for managed entry points and the provider executable name in both binaries.
- CPU is processor time divided by elapsed time and logical processor count. Cycles come from QueryProcessCycleTime. The nearest-rank p95 of eight polls is the largest of the eight. This short run measures sensor collection and HID discovery. It cannot establish long-term tray performance, battery life or physical display output.
- The installed C# app stayed open throughout. Its status showed active sending during the reference run and inactive sending before the native runs. Its resource use is excluded. The tests were sequential and system load can vary. Treat CPU and latency as indicative.
- Keys include kind, device, identifier, name and model. The two load entries for GPU Bus and GPU Memory have the same ID. A preflight exposed three D3D IDs ordered differently by case. The corrected alphabetical order preserves physical node order and matches all three identifiers.

## Scope and limitations

On the reference system, the catalog has 13 Intel, 15 Nuvoton and 22 NVIDIA rows. Eleven channels remained unavailable in both modes. These were three motherboard temperatures, six fan headers and the memory and platform energy readings. Unavailable entries carry no value. The eight main fields also rely on Windows load, RAM and power counters. The selected CPU package, board, GPU and both fan sources matched. The comparison checks identity and availability, not numerical equality across different points in time.

The CPU and board readers reuse signed PawnIO modules. CPU core reads restore the original thread affinity. The chip reader still checks the board, chip, monitor enable bit and address range, arbitrates access, and reads the documented channels without adjusting fan settings. NVAPI and the GPU driver determine extended sensor visibility. D3D node queries use the adapter LUID and WDK layouts. Extended NVIDIA telemetry and Windows statistics interfaces can vary by driver or OS. Validate on other machines before broadening support.

With no elevation both providers reported 35 entries, 22 with values, and five of eight main fields. To validate low-level readings use administrator approval. Neither edition installs PawnIO during measurement.

## Build verification

The regular and standalone builds passed 62 and 60 library tests respectively, including the opt-in local WMI and live C# selection checks. Both passed formatting and Clippy with warnings denied. The final standalone probe matched the elevated binary except for the PE timestamp and checksum. All eight measured native frames preserved the reference ordering, labels, availability, board choice and fan selections.

Both tray probes completed three hidden updates without USB writes under a standard user token. The standalone probe rejected the compatibility switch. The native ZIP contained six files (837,372 bytes) with no managed provider or DLLs. The regular ZIP contained 32 files (2,477,109 bytes) including the provider and 13 DLLs. These unsigned local builds were packaged without installation. No physical display output or startup registration was tested.

## Library review

The [Chromatic Hardware Library](https://crates.io/crates/chromatic-hardware/1.0.1) documents experimental PawnIO for CPU telemetry. Its Windows coverage does not document all required Super I/O fan channels. [IronMonitor](https://docs.rs/iron-monitor/latest/src/ironmonlib/hwmon/mod.rs.html) describes limited motherboard support. On Windows [rigtop](https://github.com/akivajp/rigtop) can still require a running LibreHardwareMonitor for low-level sensors. This was a source and documentation review. No new packages were installed.

The channel mapping follows [LibreHardwareMonitor 0.9.6](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/v0.9.6/LibreHardwareMonitorLib/Hardware). Additional references include the [NVIDIA API](https://github.com/NVIDIA/nvapi/blob/main/nvapi.h), [Windows graphics headers](https://github.com/microsoft/win32metadata/blob/main/generation/WinSDK/RecompiledIdlHeaders/shared/d3dkmthk.h) and the [PawnIO modules](https://github.com/namazso/PawnIO.Modules/tree/0.2.2).

The next useful hardware test is an AMD system with a different motherboard controller. Compare the per-channel catalog against the compatibility edition before considering any change to the default.
