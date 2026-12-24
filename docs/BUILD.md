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

## Rust edition

On Windows x64, add a stable Rust toolchain to the prerequisites above. This branch was tested with Rust 1.100.1 targeting `x86_64-pc-windows-gnu`. The scripts can also use an existing toolchain in `.cache/rust` and Cargo home in `.cache/cargo`. PowerShell 7.2 or later is recommended.

```powershell
./build/Build-Rust.ps1
./build/Package-Rust.ps1
./out/rust/release/coolersync-probe.exe --compat
./out/rust/release/coolersync-probe.exe --compat-tray
```

The first command restores verified runtime libraries and PawnIO modules, compiles the private provider, checks its pipe protocol, runs isolated tests, compiles the Rust binaries with locked dependencies and stamps only the dashboard with icon, version and elevation resources. The second compiles the login launcher and Inno Setup installer and creates an allowlisted portable ZIP. Both packages are unsigned and go to `out/rust/setup`. Building runs no installer, registers no startup task and sends nothing to USB.

The optional probe commands read local sensors without saving preferences. Administrator access is needed to validate low-level sensors on the reference PC. To compare the selected sources, values and packet against the same fresh inventory from a running C# dashboard on automatic with its primary RPM channel, run this separately with Cargo on PATH.

```powershell
$env:COOLERSYNC_CSHARP_STATUS = Join-Path $env:ProgramFiles 'CoolerSync/status.json'
cargo test --locked --manifest-path experimental/rust/Cargo.toml --lib compare_live_csharp_selection -- --ignored
```

See [Rust edition](RUST-EDITION.md) for launch modes and scope of hardware testing. The older [tray benchmarks](TRAY-STABILITY.md) describe a previous native build. Any measurement of the default edition must include the provider process.

### Standalone Rust package

Run `./build/Package-Standalone.ps1` in PowerShell 7.2+ to build and test the separate native variant. It uses the same Rust dependencies, signed PawnIO modules and Win32 resource stamping step. Only the build uses PowerShell and the .NET Framework resource compiler. The standalone binaries exclude the managed bridge. The installer and ZIP go to `out/rust-standalone/`. Only the installer includes the native login launcher. The ZIP is named `CoolerSync-Rust-Native-x64.zip`. Its contents are restricted to the dashboard, optional read-only probe, README and license files.

After packaging both variants, run `./build/Test-RustPackages.ps1` to check the archives, installer payloads, startup XML and removal in temporary directories. Windows build runs these checks on pull requests, main and version tags. It uploads the two installer and ZIP pairs as `unsigned-rust-compatible` and `unsigned-rust-native`. For a Rust preview, download those artifacts from the successful tag run, generate `SHA256SUMS.txt` for the four files and publish a separate unsigned pre-release. Leave older tag assets intact.

For the two-provider benchmark see [sensor comparison](NO-SENSOR-PROCESS.md). Use the regular Rust package when hardware coverage outside the verified native profile matters.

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
