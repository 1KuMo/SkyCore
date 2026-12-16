# Contributing

Please open an issue before a substantial feature or compatibility change.
Explain the use case, affected Horizon pin, safety implications, and tests.

Pull requests should be focused, preserve the repository invariants in
[`AGENTS.md`](AGENTS.md), and include provenance for adapted code or data.
Do not include personal instance files, downloaded JARs, credentials, or
native build artifacts.

Run the required checks from [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md)
before requesting review. Native runtime changes need a separately reported
official Horizon build; Cargo tests alone are not sufficient.
