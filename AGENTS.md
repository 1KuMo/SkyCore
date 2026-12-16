# Instructions for future agents

## Scope and invariants

SkyCore is a native Rust Horizon mod. Preserve the internal ID
`skyblock_core`, public name SkyCore, the GPL-3.0-only license for original
code, and the pinned Horizon/Rust versions unless a maintainer explicitly
approves a compatibility update.

Before editing, read `README.md`, `docs/DEVELOPMENT.md`,
`docs/PORT_MAP.md`, and `THIRD_PARTY.md`. Preserve the exact first README line
and final ASCII signature. Keep the courteous AI-assisted-development note.

Never commit:

- UUIDs, personal profiles, slot bindings, account tokens, API keys, caches,
  screenshots, logs, game files, JARs, native binaries, or machine-specific
  absolute paths;
- `.horizon/`, `target/`, instance data, downloaded Minecraft resources, or
  generated native build output.

The neutral public defaults must remain empty for protected UUIDs and personal
slot bindings. Keep real values only in an instance-local override.

## Safety and behavior

Do not add automatic terminal clicks, movement, attacks, item drops, auction
purchases, or other gameplay automation. Preserve passive observation and
fail-closed behavior: missing or ambiguous evidence must not produce an
invented answer. Explicit manual actions should remain visible and documented.
Do not claim Hypixel approval or ban protection.

## Change workflow

1. Inspect the current tree and Git status; do not reset or discard someone
   else's work.
2. Make the smallest coherent change.
3. Update provenance and documentation for every port, dataset, API, or license
   change. Do not silently relicense third-party material.
4. Run the checks below. For native/runtime changes, also run the official
   Horizon `native-build` and record only sanitized results.
5. Review `git diff --check`, tracked files, generated files, and secrets.
6. Summarize changed behavior, validation, compatibility assumptions, and
   remaining unknowns.

## Required validation

```bash
python3 tools/bootstrap_sdk.py
cargo fmt --check
cargo test --locked
bash tools/test_geometry.sh
python3 tools/check_repo.py
git diff --check
```

Use `python3 tools/bootstrap_sdk.py --source ...` only with an explicitly
verified pinned Horizon checkout. Do not run `cargo update` casually. Native
builds must use `tools/build_native.py` and explicit `--trust-native-code`,
never a plain Cargo build as a substitute.

## Privacy and bug reports

Use isolated temporary homes/instances for tests. Redact usernames, UUIDs,
absolute paths, tokens, server addresses, screenshots, and launcher IDs before
sharing logs. Do not upload instance data or reference JARs. Keep external
market responses and user profiles out of commits.

## Documentation expectations

Keep installation instructions honest about native trust and moving Horizon
releases. Keep `THIRD_PARTY.md` and `docs/PORT_MAP.md` current when importing
behavior or data. Mention whether a change was tested only with fixtures,
with Cargo, or in a real native client. A passing unit test is not a Hypixel
compatibility claim.
