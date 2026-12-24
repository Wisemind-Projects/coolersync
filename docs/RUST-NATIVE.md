# CoolerSync Rust Native for Windows x64

This experimental portable edition contains a dashboard and an optional diagnostic tool. The dashboard collects live readings itself. It ships without a .NET runtime, a sensor service, an installer or a login task.

## First run

1. Extract the ZIP to a trusted folder. Open a terminal there and run `.\coolersync-rust.exe --monitor`. Windows requests administrator approval for PawnIO. The dashboard is unsigned.
2. Verify all eight readings and the sources under Settings. The app uses the same preferences as CoolerSync Rust. The monitor switch keeps automatic sending off for this session. Launching again restores an existing dashboard without changing its state.
3. Keep a single USB sender. Exit any other sender from its tray menu before enabling output. The dashboard supports the AA88:8666 display with an 11-byte report. Closing the window hides it. To quit, use the tray menu.

## Hardware scope

The reference system has an Intel Core i5-12400F, MSI PRO H610M-B DDR4 (MS-7D46) with Nuvoton NCT6687D, and NVIDIA GeForce RTX 3060. The installed PawnIO driver and administrator rights are required for direct CPU, motherboard and fan readings. This package installs nothing.

Windows counters supply CPU load, RAM and package energy with a local WMI backup. PawnIO provides Intel temperature and energy counters and all seven board temperatures and eight fan headers on the supported board. NVIDIA driver capabilities determine which GPU sensors and D3D engines appear. NVML is available as a fallback. Empty channels can be disconnected headers or unsupported readings. Allow two updates for counters to warm up.

Other CPUs, Super I/O chips, embedded controllers and graphics vendors can require the separate compatibility edition. The native build rejects `--compat`. A status file can be opened explicitly with `--status PATH` for read-only preview and can never supply USB data.

## Diagnostics

Run `.\coolersync-probe.exe --measure-native` from an elevated terminal for nine local snapshots after warm-up. This lists sensor identifiers and readings and sends nothing. Use `.\coolersync-probe.exe --check-tray` to check three hidden read-only updates. These tools are optional and the dashboard never starts them.

See LICENSE, THIRD-PARTY.txt and PawnIO-COPYING.txt for notices.
