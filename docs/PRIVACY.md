# Privacy

The experimental [Rust edition](RUST-EDITION.md) keeps separate preferences at `HKCU\Software\CoolerSync\Rust`, its own local status file and optional CoolerSync Rust login entries. Its default sensor provider sends local readings to the Rust process through private standard streams. The provider accepts only polling and health requests. It does not receive USB commands. File preview mode does not write settings or status.

CoolerSync processes sensor data locally. The application has no analytics, advertising, account login, automatic report submission or update service. It sends readings to the connected USB display only when sending is enabled. It does not transmit information to networked systems unless explicitly requested by the user or operator.

- The dashboard keeps chart samples in memory. It replaces `status.json` in the application folder with the current state. Hardware models and readings may be visible to other local users with read access.
- Preferences are stored in `HKEY_CURRENT_USER\Software\CoolerSync`. The optional startup setting uses a per-user Run entry and a Windows scheduled task tied to that account.
- **Export report** writes sensor names, models, identifiers, readings, timestamps and diagnostic messages to a file you choose. Reports include the selected board source, display protocol fields, legacy conflict status and USB errors. They omit HID device paths. Review and redact any identifying information before sharing. Avoid uploading raw logs to public issues.
- Uninstalling removes the application's installed files, status file, startup entry and task. The settings key, user exports and shared PawnIO driver remain. Delete your own reports when no longer needed.
- Setup checks local uninstall entries, known cooler processes and the `tifSer` service. The dashboard checks for active conflicts before sending. Both leave other programs and their services unchanged.
- Choosing PawnIO in interactive setup downloads a fixed release from GitHub. Skipping it or running silently avoids the download. CoolerSync sends no sensor readings to the download service.
- Opening external links and downloading software involves the selected provider. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement) and [PawnIO](https://pawnio.eu/). Build scripts download verified dependencies from NuGet and GitHub. The optional signing workflow sends selected build outputs and build metadata to SignPath, never sensor reports from users.
