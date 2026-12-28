# Development and reproducibility

## Reproducibility boundary

Commit `Cargo.lock`, `rust-toolchain.toml`, `horizon-mod.toml`, bundled JSON data,
test fixtures, scripts and license notices together. Never vendor `.horizon/`,
engine binaries, game assets, JARs, accounts or machine-specific caches.

The source SDK, official native prebuild, and game resources are **different
inputs**. `bootstrap_sdk.py` fetches only the pinned public source workspace
for Cargo tests. It cannot manufacture an official native prebuild or licensed
Minecraft resources. The launcher handles those separately.

Live market/catalogue responses are intentionally not pinned. Bundled data is
versioned in Git. Original reference mods are optional tools for maintainers,
not needed by someone cloning the project to build or test it.

## Local checks

Install Rust 1.99.1 with rustfmt through your preferred Rust toolchain manager,
and Python 3.11+:

```bash
python3 tools/bootstrap_sdk.py
cargo fmt --check
cargo test --locked
bash tools/test_geometry.sh
python3 tools/check_repo.py
git diff --check
```

`test_geometry.sh` runs the library test suite, including solver/geometry tests.
It no longer creates machine-specific SDK links or restores a modified lockfile.
Tests must work with `--locked`; resolve dependency changes deliberately.

For an existing trusted source checkout only:

```bash
python3 tools/bootstrap_sdk.py --source /path/to/pinned/horizon-workspace
```

This explicit escape hatch trusts the caller to verify the revision. CI uses
the default network-fetch path, verifies Git HEAD, and rejects a dirty SDK.
The script refuses to silently replace an existing SDK or symlink.

## Native validation

```bash
python3 tools/build_native.py --instance SkyCore-Test --trust-native-code
```

The instance must exist and have the compatible base. Do not infer native
compatibility from Cargo tests. Trait identity, mixins, exports and dependency
provider conflicts can fail only in the official native build.

For agent runs, use isolated launcher/game homes and an offscreen client;
see [AGENTS.md](../AGENTS.md). CI does not log in, run Hypixel, or claim visual
validation. Manual checks should record the source commit, native build ID,
platform, observed behavior and remaining unknowns, with private paths removed.

## Optional Horizon 26.4.1 lava-exit patch

[The source patch](../patches/horizon-26.4.1-legacy-lava-exit.patch) targets the
Horizon revision pinned by SkyCore. It is an opt-in engine patch, separate from
the normal SkyCore build. For remote sessions using the Java 26.1–26.3
adapter, it can resample lava depth after an upward move. The resolved
collision and server-sent impulse are preserved.

In a separate checkout of Horizon, check out
`050b30414bdb49c022cc73e0bcdee6af25f6ea6a`, then apply and commit the patch:

```bash
git apply --check /path/to/SkyCore/patches/horizon-26.4.1-legacy-lava-exit.patch
git apply --index /path/to/SkyCore/patches/horizon-26.4.1-legacy-lava-exit.patch
git commit -m "Restore pre-26.4 lava exit depth for opted-in sessions"
HORIZON_TEST_RESOURCES=/path/to/prepared/26.4.1 \
  cargo test --locked --profile fast -p horizon-client-lib --lib \
  legacy_lava_exit_uses_the_depth_after_the_resolved_move -- --ignored
```

In that checkout, build with the launcher's Rust 1.99.1 toolchain. Follow
`horizon-launcher developer-install --help` for the executable, companion
programs, WASM standard library and exporters needed to install the developer
build. Also run `python3 tools/prebuilt_game.py build /path/to/local-sdk`
from the Horizon checkout. Prepare the installed developer build with
`horizon-launcher prepare --version <developer-build>`.

In a **separate copy** of SkyCore, set `native.horizon` in `horizon-mod.toml`
to the patched Horizon commit. Select the developer build as the base for an
existing test instance, then run SkyCore's usual native build:

```bash
HORIZON_LAUNCHER_DEVELOPER_SDK=/path/to/local-sdk \
  python3 tools/build_native.py --instance SkyCore-Test --trust-native-code
```

For Hypixel SkyBlock, launch with `HORIZON_SERVER_PROTOCOL=776` (Java 26.2),
which meets SkyBlock's minimum supported version. `HORIZON_LEGACY_LAVA_EXIT=1`
enables the patch with this adapter. `--version` can launch the resulting
native build with an existing instance's settings without changing its
selected version:

```bash
HORIZON_LEGACY_LAVA_EXIT=1 HORIZON_SERVER_PROTOCOL=776 \
  horizon-launcher play --instance skyblock --version <native-build>
```

Linux validation: the regression test measures about 2.351 instead of 1.465
blocks/tick after the same lava exit and verifies that a ceiling still
interrupts upward motion. The patched native build loaded a local world with
SkyCore and opened F8. The patched rebound has not been confirmed on Hypixel.

## Updating references and datasets

- Record upstream project, version, resource/class, license and modifications
  in `THIRD_PARTY.md` / `docs/PORT_MAP.md`.
- `tools/check_odin_shapes.py --odin-jar /path/to/Odin.jar` is an optional,
  read-only comparison against your legally obtained reference JAR.
- `tools/import_skysoft_catalog.py /path/to/Skysoft.jar` regenerates the bundled
  pet/enchantment metadata. Review the diff, licensing and generated JSON.
- `tools/TicTacToeOracle.java` documents how the deterministic oracle fixture
  was generated using a reference Skyblocker JAR and fastutil. Running it is
  optional; tests use the committed text fixture.
- Imported data is **not automatically relicensed under the code's GPL**.
  Do not remove provenance or publish downloaded textures/game files.

## CI

The [GitHub workflow](../.github/workflows/checks.yml) checks hygiene and formatting,
bootstraps the exact source SDK and runs the locked tests on Linux and Windows.
It does not build or launch a Horizon client on either platform.
Dependency upgrades, engine pins and live-service schema changes require
targeted review and regression tests.

## Source archives

From a clean committed checkout:

```bash
python3 tools/package_source.py
sha256sum dist/SkyCore-*.tar.gz
```

The archive uses committed files only, sorted paths, fixed ownership/modes,
the commit timestamp and a zero gzip timestamp. Repeating the command for the
same commit produces the same bytes. It includes notices and bundled data, not
personal overrides or SDK caches. It is a **source archive**, not an installable
binary or `.hmod`.
