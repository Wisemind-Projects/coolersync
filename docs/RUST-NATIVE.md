# CoolerSync Rust Native for Windows x64

The native dashboard collects readings in process. Neither the dashboard nor the login launcher requires .NET. Use the compatibility edition for a wider range of hardware.

## First run

1. Run the native installer and choose **Monitor only** from the Start menu. For portable use, extract the ZIP to a trusted folder and run `.\coolersync-rust.exe --monitor`. Windows requests administrator approval for PawnIO. The dashboard is unsigned.
2. Verify all eight readings and the sources under Settings. The app uses the same preferences as CoolerSync Rust. The monitor switch keeps automatic sending off for this session. Launching again restores an existing dashboard without changing its state.
3. Keep a single USB sender. Exit any other sender from its tray menu before enabling output. The dashboard supports the AA88:8666 display with an 11-byte report. Closing the window hides it. To quit, use the tray menu.

## Windows startup

The installer registers **CoolerSync Rust Native** separately. To start in the tray at login, select the startup task during setup. To enable output after validation at login, also select automatic sending. Disable other senders first. A small Rust launcher waits 15 seconds and requests the fixed on-demand task from Windows. It exits after the request. Use Windows Startup Apps to disable login or run the uninstaller to remove the task. Both Rust editions share preferences and a single running dashboard.

The portable ZIP registers nothing. It includes the optional diagnostic tool described below.

## Hardware scope

The reference system has an Intel Core i5-12400F, MSI PRO H610M-B DDR4 (MS-7D46) with Nuvoton NCT6687D, and NVIDIA GeForce RTX 3060. The installed PawnIO driver and administrator rights are required for direct CPU, motherboard and fan readings. Interactive setup offers an optional PawnIO download if needed. The ZIP contains no drivers.

Windows counters supply CPU load, RAM and package energy with a local WMI backup. PawnIO provides Intel temperature and energy counters and all seven board temperatures and eight fan headers on the supported board. NVIDIA driver capabilities determine which GPU sensors and D3D engines appear. NVML is available as a fallback. Empty channels can be disconnected headers or unsupported readings. Allow two updates for counters to warm up.

Other CPUs, Super I/O chips, embedded controllers and graphics vendors can require the separate compatibility edition. The native build rejects `--compat`. A status file can be opened explicitly with `--status PATH` for read-only preview and can never supply USB data.

## Diagnostics

In the portable folder run `.\coolersync-probe.exe --measure-native` from an elevated terminal for nine local snapshots after warm-up. This lists sensor identifiers and readings and sends nothing. Use `.\coolersync-probe.exe --check-tray` to check three hidden read-only updates. These tools are optional and the dashboard never starts them.

See LICENSE, THIRD-PARTY.txt and PawnIO-COPYING.txt for notices.
