# CoolerSync 1.0.0 Beta 1

CoolerSync shows PC sensor readings on your desktop and sends them to a compatible USB water cooler display. The app is available in English and Brazilian Portuguese.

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

## Compatibility

The dashboard works without a cooler. Sending requires one compatible `AA88:8666` USB HID display with the 11-byte protocol. Sensor availability depends on your PC. CoolerSync does not control fans or pumps.

[Sensor help and screenshots](https://github.com/Wisemind-Projects/coolersync/blob/v1.0.0-beta.1/README.md#compatibility) · [Code signing policy](https://github.com/Wisemind-Projects/coolersync/blob/v1.0.0-beta.1/docs/SIGNING.md) · [Source and license](https://github.com/Wisemind-Projects/coolersync/tree/v1.0.0-beta.1)

CoolerSync is an independent open-source project. It is not affiliated with Husky or KaBuM!
