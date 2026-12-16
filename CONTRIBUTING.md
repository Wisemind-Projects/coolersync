# Contributing

Please use English for issues, pull requests and documentation. Start with [the build guide](docs/BUILD.md). Keep changes focused and explain the user-visible behavior you tested.

## Hardware reports

Include the app version, Windows version, cooler model, USB vendor and product IDs, the affected sensor and what you expected. Omit serial numbers, usernames, machine names and paths. Review any exported report before posting. Use [private reporting](SECURITY.md) for security concerns.

## Development

- Keep the dashboard usable when sensors are missing. Never replace unavailable values with invented readings.
- Do not enable a new device based on its brand or USB ID alone. Include the expected HID capabilities, a validated packet example and a test using an in-memory transport.
- Run the isolated test suite and package checks. Mark simulated and physically verified results separately. Never run hardware probes on hosted CI.
- Keep dependencies pinned, preserve upstream notices and document changes to data handling. Do not commit build products, private keys or user logs.
- Maintainers review outside contributions before merging. All maintainers must use multi-factor authentication on GitHub and SignPath. Only maintainers can request release signing.

Contributions are provided under the [project license](LICENSE), except for separately licensed third-party files.
