# Third-party components

The [CoolerSync license](LICENSE) covers the project's original code. The components below keep their own licenses.

## Libraries and tools

The [dependency manifest](build/dependencies.json) lists the exact package versions, SHA-256 checksums and files the build extracts. The [library list](Source/notices/Libraries.txt) links each library to its source revision.

| Component | License and notices |
| --- | --- |
| LibreHardwareMonitorLib, DiskInfoToolkit, BlackSharp.Core and RAMSPDToolkit-NDD | CoolerSync ships these libraries unchanged under the [Mozilla Public License 2.0](Source/notices/MPL-2.0.txt). |
| HidSharp | [Apache License 2.0 and copyright notice](Source/notices/HidSharp.2.6.4-LICENSE.txt) |
| Microsoft .NET runtime libraries | [MIT license](Source/notices/System.Security.AccessControl.6.0.0-LICENSE.TXT) and [additional notices](Source/notices) |
| PawnIO modules in LibreHardwareMonitor | [GNU Lesser General Public License 2.1 and upstream notices](Source/notices/LibreHardwareMonitor-Notices.txt) |
| Sora typeface | [SIL Open Font License 1.1](Source/app/assets/sora-OFL.txt) |

We use [Inno Setup](https://jrsoftware.org/isinfo.php) by Jordan Russell and Martijn Laan to build the Windows installer. Read the [Inno Setup license](https://jrsoftware.org/files/is/license.txt) before building or distributing the installer.

## Experimental Rust dashboard

The [Rust edition](docs/RUST-EDITION.md) uses [locked Rust packages](experimental/rust/Cargo.lock) for JSON and timestamp handling. Its separate installer and portable ZIP include the [Rust dependency notices](experimental/rust/THIRD-PARTY.txt) and the LibreHardwareMonitor runtime and notices listed above. The original C# installer continues to package only the C# edition.

The native preview embeds the unchanged IntelMSR and LpcIO modules from [PawnIO.Modules 0.2.2](https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.2). See the [module sources and license](https://github.com/namazso/PawnIO.Modules/tree/0.2.2). The restore script verifies the release archive before extracting the modules, and the build includes its COPYING file as `PawnIO-COPYING.txt`. The preview uses the separately installed PawnIOLib in Program Files. It does not bundle the driver or its DLL.

## Optional PawnIO driver

The PawnIO modules listed above are part of LibreHardwareMonitor. Windows installs the driver separately, so other programs can use it too.

If you choose **Download and install PawnIO** during setup, CoolerSync downloads the [official PawnIO 2.2.0 installer](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0) from GitHub. Setup checks the file against the SHA-256 checksum in [PawnIO.iss](Source/PawnIO.iss) before it runs. The file keeps its original signature.

Uninstalling CoolerSync leaves the driver in place.
