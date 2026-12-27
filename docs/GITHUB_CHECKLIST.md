# GitHub publication checklist

This checklist prepares a public repository without publishing anything
automatically. It does not authorize a commit, tag or `git push`.

Use [`README.md`](../README.md) as the public entry point,
[`INSTALL.md`](INSTALL.md) for user setup,
[`AGENT_SETUP.md`](AGENT_SETUP.md) for agents and
[`WINDOWS_PORTABILITY.md`](WINDOWS_PORTABILITY.md) for the OS audit.
[`ARCHITECTURE.md`](ARCHITECTURE.md) maps the modules;
[`OPTIMIZATION_TRACKER.md`](OPTIMIZATION_TRACKER.md) records current validation.

## Repository integrity

- [ ] Inspect `git status --short --branch`; identify every pre-existing
  change before staging anything.
- [ ] Confirm no credentials, account identifiers, private profiles,
  `storage_previews.json`, logs, screenshots or native build outputs are
  tracked.
- [ ] Confirm `.gitignore` covers build products, logs, local data and editor
  files without hiding required source/data files.
- [ ] Scan the exact tree to be published for personal paths, including
  paths copied into historical logs and commands. Use repo-relative paths,
  launcher variables or generic examples.
- [ ] Check tracked files and staged additions as well as `.gitignore`:
  ignore rules do not exclude an artifact that is already tracked.
- [ ] Check `git diff --check`.
- [ ] Review the staged diff file by file; do not stage the entire dirty tree
  blindly.

## Compatibility and build evidence

- [ ] State the supported target as Minecraft 26.4.1 and Horizon revision
  `050b304`.
- [ ] Record the exact native build command and whether it was actually run.
- [ ] Separate unit-test, native-build, isolated-client and live-Hypixel
  evidence. A historical result must not be presented as current proof.
- [ ] Keep Windows marked unvalidated until a Windows native build and client
  launch have succeeded.
- [ ] Verify `cargo fmt --check`, `cargo test` and any available helper tests
  on the exact source revision intended for publication.
- [ ] Do not publish a binary that was built from a different Horizon SDK or
  silently edited manifest.

## Safety and behavior

- [ ] Describe the mod as visual/manual assistance, not as an automation,
  cheat, bot or ban-evasion tool.
- [ ] Confirm that no feature automatically clicks terminals, moves, aims,
  attacks or fabricates puzzle answers.
- [ ] Clearly mark manual actions and experimental party/queue actions.
- [ ] Explain that optional action-oriented settings must be disabled by users
  who want a strictly visual profile.
- [ ] Review current Hypixel rules before public release; do not promise
  approval or immunity from punishment.

## Documentation

- [ ] README links resolve to `docs/INSTALL.md`, `docs/AGENT_SETUP.md`,
  `docs/WINDOWS_PORTABILITY.md`, `docs/GITHUB_CHECKLIST.md` and
  `docs/PORT_MAP.md`, `docs/ARCHITECTURE.md` and `docs/OPTIMIZATION_TRACKER.md`.
- [ ] README lists prerequisites, the native build command, target versions,
  status boundaries and safety limitations.
- [ ] `PORT_MAP.md` and feature documents agree on what is validated,
  experimental and incomplete.
- [ ] Remove or label stale test counts, old line numbers and historical
  instance paths.
- [ ] Add a concise issue template or reproduction guidance if the project
  accepts public bug reports.

## Licensing and attribution

- [ ] Decide and add the project's own top-level license before calling a
  snapshot a release.
- [ ] Preserve every applicable notice under `licenses/`.
- [ ] Review whether bundled datasets permit redistribution and document their
  provenance.
- [ ] Do not imply endorsement by Horizon, Mojang, Microsoft, Hypixel or any
  referenced Java mod.
- [ ] Verify that copied textures, fonts, data and generated resources have
  compatible redistribution terms.

## Release decision

- [ ] A maintainer has reviewed the complete diff.
- [ ] The exact commit, Horizon revision and validation results are recorded.
- [ ] A clean checkout can reproduce the documented build.
- [ ] The release notes list known gaps and rollback/uninstall instructions.
- [ ] Only after all applicable boxes are complete: create the commit/tag and
  publish through the project's approved GitHub process.
