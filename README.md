<p align="center">
  <img src="Source/app/assets/CoolerSync-Icon.svg" width="78" alt="">
</p>

<h1 align="center">CoolerSync</h1>
<p align="center">Monitor your PC's sensors on Windows and send live readings to a compatible water cooler display.</p>

[**Download CoolerSync for Windows from GitHub Releases**](https://github.com/Wisemind-Projects/coolersync/releases)

Choose one edition for Windows 10 or 11 x64. The current previews are unsigned and need administrator access. [Verify your download](#verify-the-download) before opening it.

| Edition | When to use it | Requirements |
| --- | --- | --- |
| [Rust with LibreHardwareMonitor](docs/RUST-EDITION.md) | Choose this Rust build for broader hardware coverage, including AMD and Intel graphics. | .NET Framework 4.8 for the helper process |
| [Rust Native](docs/RUST-NATIVE.md) | Tested on a Core i5-12400F, MSI PRO H610M-B DDR4 and RTX 3060. Other boards and CPUs may lack readings. | PawnIO for low-level readings. No .NET runtime |
| [Original C# beta](https://github.com/Wisemind-Projects/coolersync/releases/tag/v1.0.0-beta.1) | Previous Windows dashboard and installer | .NET Framework 4.8 |

Both Rust editions support English and Brazilian Portuguese, the system tray, sensor selection, diagnostics and USB display output. Each has an installer and a portable ZIP. They share Rust preferences. Keep just one sender active. [Sensor comparison](docs/NO-SENSOR-PROCESS.md) · [Build instructions](docs/BUILD.md#rust-edition)

## Download and install

1. Choose a version in [Releases](https://github.com/Wisemind-Projects/coolersync/releases) and use the installer link for your edition. For portable use, extract the matching ZIP and follow the enclosed README. Betas carry a **Pre-release** label.
2. Quit any other app that sends readings to the cooler. Check the system tray near the Windows clock. If you just uninstalled one of these apps, restart Windows first.
3. Open the downloaded file, approve the Windows administrator prompt and click **Next**.
4. To have the display update whenever you sign in, select both **Start CoolerSync in the tray** and **Send readings automatically**. For manual use, leave both unchecked. The desktop shortcut is optional.
5. If the **Hardware sensors** page appears, choose **Download and install PawnIO 2.2.0**. This optional driver helps CoolerSync read temperatures and fan speeds. The download requires internet access. If PawnIO is already installed, you won't see this page.
6. Click **Install**, then **Finish**. If the dashboard doesn't open, launch **CoolerSync** from the Start menu.

## Check the display

When you see **8/8 readings** and a compatible USB display, click **Start sending**. If the button already says **Stop sending**, wait for the update count to increase.

Compare the temperatures on the cooler with the dashboard. The values should match within a few seconds.

![CoolerSync dashboard with eight simulated readings and the Start sending button](docs/images/dashboard.png)

## If the display isn't updating

- **A dash appears instead of a reading.** Open **Settings** to check the selected source. If you skipped PawnIO during setup, you can run the installer again to add it.
- **The motherboard sensors only have numbers.** Click **Choose source** and compare the values with the *System* or *Motherboard* temperature in your board's utility or BIOS. Channel numbers vary by board. If you can't identify the sensor, leave it unset. You can still use the dashboard.
- **The USB display is busy.** Quit other apps that use the display. Check which ones start with Windows if the problem comes back after a restart.

<details>
<summary>See the sensor menus and find the diagnostic report</summary>

In **Settings**, you can pick a graphics card and change the sensors for CPU temperature, motherboard temperature and fan or pump speed. If a saved sensor disappears, select another source or switch back to **Automatic**.

![Sensor settings with simulated readings](docs/images/settings.png)

![Motherboard temperature menu with numbered sensors](docs/images/choose-source.png)

Open **Technical details** to see the detected hardware and the latest packet CoolerSync prepared for the display. **Settings > Export report** saves a JSON file on your PC. Check it for personal details before sharing any part of it. [What the report contains](docs/PRIVACY.md)

</details>

## Compatibility

The dashboard works without a cooler. CoolerSync reads fan and pump speeds but can't change them.

| Hardware | What CoolerSync can read |
| --- | --- |
| Intel or AMD processor | Temperature, CPU usage and package power |
| NVIDIA, AMD or Intel graphics | Temperature and GPU usage, when the driver provides both |
| Motherboard | Board temperature and fan or pump speed. Available sensors depend on the board and firmware. |
| System memory | Memory usage |

CoolerSync can send readings to one display at a time. It checks for a single USB HID interface with ID `AA88:8666` and the expected 11-byte report format.

The display needs all eight readings. If any value is missing or the sample is more than five seconds old, CoolerSync pauses sending. The cooler may keep showing the last values it received.

<details>
<summary>Where the readings come from</summary>

Windows provides CPU usage, memory usage and CPU package power when available. CoolerSync uses LibreHardwareMonitor to find sensors. On NVIDIA cards, it also checks NVML if automatic detection can't read both GPU temperature and usage.

</details>

## Startup and removal

Closing the window leaves CoolerSync running. To quit, right-click the blue drop near the Windows clock and choose **Exit CoolerSync**.

In Windows, open **Settings > Apps > Startup** to choose whether CoolerSync runs when you sign in. Leave only one cooler app enabled. If CoolerSync isn't listed, run setup again and select **Start CoolerSync in the tray**.

The launcher waits 15 seconds after sign-in, then starts the dashboard through a Windows task with administrator rights. If automatic sending is on, CoolerSync waits for three consecutive sets of valid readings.

To remove CoolerSync, quit it and uninstall it from the Windows app list. Your sensor preferences and the shared PawnIO driver stay on your PC.

## Verify the download

1. In [Releases](https://github.com/Wisemind-Projects/coolersync/releases), open **Assets** for the version you downloaded. Download `SHA256SUMS.txt` from that same release and open it in Notepad.
2. In File Explorer, open the folder where you saved the installer. Type `powershell` in the address bar and press Enter.
3. Run the command below. If the folder contains several installers, find yours by its file name under `Path`. Compare its `Hash` with the value beside that same file name in `SHA256SUMS.txt`. Letter case doesn't matter. If the values differ, don't run the installer.

```powershell
Get-ChildItem -File .\CoolerSync*.exe,.\CoolerSync*.zip | Get-FileHash -Algorithm SHA256 | Format-List Path, Hash
```

## Project

[Build from source](docs/BUILD.md) · [Windows builds](https://github.com/Wisemind-Projects/coolersync/actions/workflows/build.yml) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Code signing](docs/SIGNING.md) · [Privacy](docs/PRIVACY.md)

CoolerSync's original code is available under the [Mozilla Public License 2.0](LICENSE). If you distribute a modified version, make the source of the covered files available under the MPL. [Third-party components](THIRD_PARTY.md) keep their own licenses.

CoolerSync is an independent community project. Husky and KaBuM! have no affiliation with the project and do not sponsor or endorse it. All trademarks belong to their respective owners.
