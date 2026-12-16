<p align="center">
  <img src="Source/app/assets/CoolerSync-Icon.svg" width="78" alt="">
</p>

<h1 align="center">CoolerSync</h1>
<p align="center">Monitor PC sensors and send live readings to a compatible USB water cooler display.</p>

[**Download CoolerSync for Windows x64 (.exe)**](https://github.com/Wisemind-Projects/coolersync/releases/download/v1.0.0-beta.1/CoolerSync-Setup-1.0.0-beta.1.exe) · [SHA-256 checksum](https://github.com/Wisemind-Projects/coolersync/releases/download/v1.0.0-beta.1/SHA256SUMS.txt)

**Windows 10 or 11 (64-bit)** · .NET Framework 4.8 or later · Administrator access

This beta is unsigned. Windows may show an unknown publisher warning. You can [verify the download](https://github.com/Wisemind-Projects/coolersync/blob/v1.0.0-beta.1/README.md#verify-the-download) before opening it.

## Download and install

1. **Download the installer** using the link above. On the [release page](https://github.com/Wisemind-Projects/coolersync/releases/tag/v1.0.0-beta.1), you can also expand **Assets** and select **`CoolerSync-Setup-1.0.0-beta.1.exe`**. The source code archives are for developers.
2. **Close other cooler apps** from the system tray, including AIO Sync. If you just uninstalled one, restart Windows first.
3. **Open the downloaded file** and approve the Windows administrator prompt. Click **Next**.
4. **Choose how to start.** To update the display automatically when you sign in, check both **Start CoolerSync in the tray** and **Send readings automatically**. Leave both unchecked for manual use. The desktop shortcut is optional.
5. **If you see Hardware sensors**, select **Download and install PawnIO 2.2.0** to read more sensors. This needs an internet connection. Setup skips this page if PawnIO is already installed.
6. Click **Install**, then **Finish**. Open **CoolerSync** from the Start menu if it didn't open automatically.

## Check the display

Look for **8/8 readings** and a compatible USB display. Click **Start sending** if needed. If you see **Stop sending**, CoolerSync is already checking or sending readings. Compare the temperatures on the cooler with the dashboard.

If **Choose source** appears, open it and select the matching sensor. If the display is busy, close other apps that use it and restart Windows if needed.

**Tip** — Closing the window keeps CoolerSync running. To quit, right-click the blue drop near the Windows clock and choose **Exit CoolerSync**.

![CoolerSync dashboard with simulated readings](docs/images/dashboard.png)

## Verify the download

<details>
<summary>Compare the installer with the published SHA-256 checksum</summary>

Download [SHA256SUMS.txt](https://github.com/Wisemind-Projects/coolersync/releases/download/v1.0.0-beta.1/SHA256SUMS.txt). Open the folder containing the installer, type `powershell` in the File Explorer address bar and press Enter. Run this command.

```powershell
(Get-FileHash -Algorithm SHA256 .\CoolerSync-Setup-1.0.0-beta.1.exe).Hash
```

Compare the result with the first string in `SHA256SUMS.txt`. Uppercase and lowercase letters are equivalent. If the values differ, do not run the file.

</details>

## Compatibility

| Component | Current scope |
| --- | --- |
| Processors | Intel and AMD through LibreHardwareMonitor, subject to sensor availability |
| Graphics | NVIDIA, AMD and Intel when the driver exposes the needed readings |
| Motherboards | Automatic sensor discovery and manual selection through LibreHardwareMonitor. Sensor names and availability vary by board and firmware |
| Display | One HID interface with USB ID `AA88:8666`, matching capabilities and the 11-byte protocol |

CoolerSync monitors temperatures and speeds without controlling fans or pumps. Windows provides CPU load, memory usage and package power when available. LibreHardwareMonitor discovers processor, motherboard, fan and graphics sensors. The app also checks NVIDIA NVML when automatic detection lacks a complete GPU temperature and load pair. No processor or motherboard model is required.

The USB report requires CPU, GPU and motherboard temperatures, CPU and GPU utilization, memory usage, RPM and CPU package power. A dash means a reading is missing. The monitor keeps showing available readings. Transmission pauses if a sample is incomplete or older than five seconds. The screen may retain previous values. Other cooler models and USB protocols need separate verification.

<details>
<summary>Sensor settings and diagnostics</summary>

![Settings and manual sensor selection with simulated data](docs/images/settings.png)

If the board exposes only numbered channels, use **Choose source** to open the highlighted list. Compare the readings with the System or Motherboard temperature in the board utility or BIOS. Channel numbers vary. If unsure, keep monitoring without sending. A saved source that disappears needs a new selection.

![Board temperature selection with simulated data](docs/images/choose-source.png)

**Technical details** shows hardware names and the latest calculated packet. **Export report** saves a local JSON file including USB capabilities and conflict status. Review its contents before sharing. See [Privacy](docs/PRIVACY.md).

</details>

## Startup and removal

Startup and sending are optional. Setup can add **CoolerSync** to Windows Startup Apps and create an on-demand task with administrator rights. The launcher waits 15 seconds after sign-in. Automatic sending requires three valid samples. Enable only one dashboard at login. Use **Settings → Apps → Startup** in Windows to disable it.

Closing the dashboard minimizes it to the tray. Right-click the blue droplet and select **Exit CoolerSync** to quit. Uninstall from Windows **Installed apps**. The shared PawnIO driver and per-user preferences remain.

## Project

CoolerSync builds on [AIO Sync Beta 3](https://github.com/Wisemind-Projects/aio-sync/tree/v1.0.0-beta.3). The two apps have separate settings. Only one should send readings to a display at a time.

[Build from source](docs/BUILD.md) · [Windows builds](https://github.com/Wisemind-Projects/coolersync/actions/workflows/build.yml)

Original CoolerSync source files are released under the [Mozilla Public License 2.0](LICENSE). If you distribute changed versions, keep the covered files available under the MPL.

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Code signing policy](docs/SIGNING.md) · [Privacy](docs/PRIVACY.md) · [Third-party components](THIRD_PARTY.md) · [License](LICENSE)

CoolerSync is an independent community project. Husky and KaBuM! have no affiliation with the project and do not sponsor or endorse it. All trademarks belong to their respective owners.
