# Third-party components

Original CoolerSync code is covered by the [project license](LICENSE). Each dependency retains its own terms.

| Component | License and source |
| --- | --- |
| LibreHardwareMonitorLib, DiskInfoToolkit, BlackSharp.Core, RAMSPDToolkit-NDD | [MPL 2.0](Source/notices/MPL-2.0.txt). Unmodified libraries, [source commits and package hashes](Source/notices/Libraries.txt) |
| HidSharp | [Apache 2.0 and upstream notice](Source/notices/HidSharp.2.6.4-LICENSE.txt) |
| Microsoft runtime libraries | [MIT](Source/notices/System.Security.AccessControl.6.0.0-LICENSE.TXT) and [additional notices](Source/notices) |
| PawnIO modules embedded in LibreHardwareMonitor | [Upstream notices and LGPL](Source/notices/LibreHardwareMonitor-Notices.txt) |
| Sora design asset | SIL Open Font License 1.1. [Sora](Source/app/assets/sora-OFL.txt) |
| Setup toolchain | [Inno Setup](https://jrsoftware.org/isinfo.php) by Jordan Russell and Martijn Laan. Review its [license](https://jrsoftware.org/files/is/license.txt) before building or distributing setup |

When requested, setup fetches the unmodified [official PawnIO 2.2.0 installer](https://github.com/namazso/PawnIO.Setup/releases/tag/2.2.0) directly from upstream. [PawnIO.iss](Source/PawnIO.iss) pins the URL and SHA-256 digest. The driver is a separate Windows installation and retains its upstream signature. Exact package versions, extraction paths and SHA-256 checksums are in [the dependency manifest](build/dependencies.json).
