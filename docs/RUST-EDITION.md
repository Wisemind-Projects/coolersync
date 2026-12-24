# CoolerSync Rust 0.1.0 for Windows x64

This experimental edition has a Rust dashboard, sensor selection, history, tray controls and USB output. The default hardware provider runs LibreHardwareMonitor 0.9.6 in a separate .NET Framework 4.8 process. Windows 10 or 11 x64 and administrator approval are required for the packaged dashboard. The builds are unsigned.

## Getting started

1. Choose the installer or extract the entire portable ZIP into a trusted folder. Keep `compat` next to `coolersync-rust.exe`. The installer uses its own CoolerSync Rust folder, shortcuts, startup entry and on-demand task. The portable archive registers nothing.
2. For a first look, run `.\coolersync-rust.exe --monitor` or choose **Monitor only** from the installed shortcuts. Approve the Windows prompt. This starts a new session with sending off, even if a previous session saved **Enabled**. Opening the app a second time restores the existing Rust window without changing its state.
3. Check the count, the detected display and **Technical details**. Open **Settings** for graphics, CPU, motherboard, fan or pump, polling interval and send-at-launch preferences. Use the globe to switch to Brazilian Portuguese. Press Escape to return.
4. Before enabling USB, exit any other sender from its tray menu. Leave just one cooler application enabled at login. Click **Start sending** after verifying all eight readings. The sender waits for three consecutive fresh samples. Closing the dashboard hides it in the tray. The minimize button minimizes to the taskbar. Right-click the tray icon to exit.

Only an unambiguous AA88:8666 HID interface with the expected 11-byte report can receive updates. Device changes, conflicts and I/O errors stop the session. Missing or expired samples pause output and trigger a new validity check. A USB write confirms acceptance by Windows. Check the physical display separately. The app never adjusts fan or pump speed.

## Sensor coverage

| Source | How it is selected |
| --- | --- |
| CPU temperature and power | Intel and AMD sensor labels, with the Windows package-zero PDH power counter and WMI fallback for the matching socket. Other sockets use their own package sensors. |
| Graphics | NVIDIA, AMD and Intel via the driver and LibreHardwareMonitor. NVML offers another source if no complete automatic pair is available. Both values must come from the same GPU. |
| Motherboard | Motherboard, Super I/O and embedded-controller sensors. Automatic selection needs a unique best label. Compare numbered channels with System in the board utility or BIOS before choosing one. |
| Fan and pump | Select the primary sensor in Settings. The second card is another available RPM source. Selecting a card changes the reading sent to the display. |
| CPU and memory usage | Windows system counters. |

A saved source stays unavailable if it disappears. Use **Choose source** to replace it or return to **Automatic**. Sensor coverage depends on the hardware, firmware, installed drivers and permissions. Some low-level sensors need PawnIO. The installer can offer the optional driver if missing.

## Modes and diagnostics

| Command or switch | Behavior |
| --- | --- |
| `.\coolersync-rust.exe` or `--compat` | Full catalog via the bundled provider. The saved launch choice defaults to the installer or command-line choice. |
| `--native` | Direct Windows, PawnIO, NVAPI, D3D and fallback NVML path. The tested combination is an i5-12400F, MSI PRO H610M-B DDR4 (MS-7D46, NCT6687D) and RTX 3060. This mode enumerates all seven board temperatures and eight fan headers. Other hardware can need the default provider. |
| `--tray` | Start hidden with a tray icon. |
| `--system` | Start on the secondary fan channel. |
| `--send` | Request automatic output at launch. A saved Disabled overrides the switch. |
| `--monitor` | Override automatic output at launch. Cannot be combined with `--send`. |
| `--status PATH` | Read-only preview from a current local CoolerSync status file with a sensor inventory. Preferences changed during a preview apply to that session only. This mode cannot transmit. |
| `.\coolersync-probe.exe --compat` | Test the bundled provider, selection and HID metadata. Run from an elevated terminal to include low-level readings. |
| `.\coolersync-probe.exe --compat-tray` | Exercise three polls in the tray with the bundled provider and USB transmission disabled. |
| `.\coolersync-probe.exe --native` or `--check-usb` | Inspect the direct sensor profile or HID compatibility separately. |

The optional standalone installer and ZIP start in native mode, omit the managed provider and reject `--compat`. Use `coolersync-probe.exe --measure-native` for the dashboard sensor catalog. The older probe switch `--native` checks only the original direct profile. Both checks leave USB output disabled.

For the compatibility edition, keep the app and provider together. If the provider exits or stops responding, the dashboard discards the failed reply and disables sending. Check the packaged files and restart the dashboard. Manual identifiers can differ between modes. Use Automatic before switching if you want the other provider to select its own sources.

The Rust edition saves options under `HKCU\Software\CoolerSync\Rust` and replaces `status.json` beside its executable. It leaves the original C# preferences alone. **Export report** saves a local JSON file with device models, channel identifiers, readings, warnings and HID protocol fields. Review it before sharing. HID paths are omitted.

## Validation limits

The full provider was checked on an Intel Core i5-12400F, MSI PRO H610M-B DDR4 and NVIDIA RTX 3060. The elevated read-only probe found 50 sensor entries, a compatible display and all eight readings. Without elevation it found 35 entries and five readings. Replaying one fresh C# inventory matched all eight values, selected sources, both fan names and the encoded frame. Other hardware families were covered with simulated inventories.

The historical one-hour measurements refer to the earlier direct Rust implementation. The full provider starts an additional process, so neither those resource numbers nor the native tray benchmark describe the combined footprint. Include both `coolersync-rust.exe` and `CoolerSync.Sensors.exe` when measuring this edition.

The Windows build checks the installer payload and task definition in isolation. Test startup and physical output separately on the intended machine. See the project license and third-party notices included with the package.
