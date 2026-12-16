# Contributing to CoolerSync

Use English for issues, pull requests and documentation. If you've found a security problem, follow the [private reporting instructions](SECURITY.md).

## Report a hardware problem

Open a [hardware compatibility issue](https://github.com/Wisemind-Projects/coolersync/issues/new?template=hardware.yml). Tell us what you expected to see and what happened instead. For example, does a temperature appear on the dashboard but stay frozen on the cooler?

Include your CoolerSync and Windows versions, the cooler model and the affected sensor. Under **Technical details**, look for the USB vendor and product IDs. Include them if available.

If you used **Export report**, share only the parts that explain the problem. Remove serial numbers, usernames, computer names and local file paths.

## Submit a change

Follow the [build guide](docs/BUILD.md) to compile CoolerSync and run the isolated tests and installer checks. Keep each pull request focused on one change. Describe what you tested and what a user will see. Say which results came from simulated readings and which you confirmed on a physical display.

### Sensors and USB displays

Keep the dashboard running if a sensor goes missing. Show a dash for that reading. Zero is a valid measurement.

To add support for a display, document its HID capabilities, include a verified example packet and test it with an in-memory transport. A brand name or USB ID alone can't tell us which packets a device accepts. Never run hardware probes on hosted CI runners.

### Dependencies and data

Pin dependency versions and keep the upstream license notices. Document any changes to the data CoolerSync reads, stores or shares. Leave build outputs, private keys and user logs out of commits.

## Releases and tags

Use [GitHub Releases](https://github.com/Wisemind-Projects/coolersync/releases) for Windows downloads. Each release has its own installer, `SHA256SUMS.txt` and notes with a direct download link. Mark betas as pre-releases. Keep the README linked to the release list so readers can find new and older versions.

The Git tag identifies the exact commit used for the build. For example, `v1.0.0-beta.1` identifies the source for `CoolerSync-Setup-1.0.0-beta.1.exe`. If a published build needs a fix, use a new version and tag so the original download and checksum still match. See the [release checklist](docs/BUILD.md#before-a-release).

## Review and licensing

Maintainers review outside contributions before merging them. All maintainers must use multi-factor authentication on GitHub and SignPath. Only maintainers can request [release signing](docs/SIGNING.md).

Contributions follow the [project license](LICENSE). Third-party files keep their own licenses.
