# Build CoolerSync

Use a clean checkout on Windows 10 or 11 x64, PowerShell 7 and .NET Framework 4.8. The framework compiler is included with Windows. You do not need a connected cooler, a driver or administrator access to compile and run isolated tests.

```powershell
./build/Build.ps1 -Previews
./build/Package.ps1
./build/Test-Setup.ps1
./Source/app/Verify.exe --tray
```

The first command downloads the archives listed in [dependencies.json](../build/dependencies.json), verifies each SHA-256 digest and extracts selected runtime assets and the Inno Setup compiler. It builds the launcher, verifier and dashboard, runs the isolated tests and optionally generates example images using synthetic data. Run without `-Previews` on a non-interactive runner. Cache files and generated binaries stay outside version control.

- `out/bin` contains the two first-party executables for signing. To run locally, use `Source/app/CoolerSync.exe` with the adjacent DLLs and configuration file.
- `out/setup/CoolerSync-Setup-1.0.0-beta.1.exe` is the unsigned installer.
- The smoke build extracts to a fresh directory under `out/smoke`, checks the task definition and installed files and uninstalls. It checks driver consent and rejection of invalid files, skipping real task registration, shortcuts, driver execution and dashboard launch. Use `-Language ptBR` for the Portuguese setup test. Add `-TestDownload` to `Test-Setup.ps1` to fetch and verify the official PawnIO installer inside the temporary test directory. The smoke build excludes the driver execution code.
- `Verify.exe --test` uses in-memory samples and fake USB transport. `--tray` checks the custom header during focus and icon changes and exercises the tray, guided selection and 130 window sizes on an interactive Windows desktop without starting the hardware monitor. `--scan` reads the current PC and prints a local diagnostic report. Do not post it unredacted.

## Before a release

1. Review the dependency manifest, third-party notices, device permissions and USB protocol tests. Keep the app, launcher, installer and signing XML versions in sync.
2. Confirm the Windows build passed on the selected commit. For a beta without an approved signing provider, label every download unsigned.
3. Follow the [Code signing policy](SIGNING.md) for signed builds. Publish the installer with a SHA-256 file and a source tag. Link the policy on the release page.
4. Test install, uninstall, startup, sensor selection and physical display updates on a compatible PC. Distinguish simulated tests from hardware checks.

## Source map

| Location | Responsibility |
| --- | --- |
| `Source/app/src/Sensors.cs`, `Direct.cs`, `Hardware.cs`, `Windows.cs` | Sensor discovery, mapping, Windows counters and GPU detection |
| `Protocol.cs`, `Hid.cs`, `DisplayOutput.cs` | HID capabilities, packet encoding, validation and USB output |
| `Panel.cs`, `Layout.cs`, `WindowFrame.cs`, `Skin.cs`, `Options.cs` | Dashboard, tray, charts and sensor preferences |
| `Source/app/Startup.cs`, `Source/CoolerSync.iss`, `Source/PawnIO.iss`, `Source/Legacy.iss` | Startup launcher, setup, optional driver download and removal |
| `Source/app/src/CompatibilityTests.cs`, `Probe.cs` | Regression tests and read-only diagnostics |
