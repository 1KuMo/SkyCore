# Installation, updates and troubleshooting

## Supported installation route

SkyCore is native Rust source for Horizon, not a Fabric/Forge JAR.
Clone the `horizon-26.3` branch and follow the
[installation guide](INSTALL.md) using a **separate Horizon instance**.
The launcher must use the exact engine and native SDK pinned in
`horizon-mod.toml`. If the release list no longer provides that SDK, see the
[local 26.3 build procedure](INSTALL.md#when-the-launcher-no-longer-lists-the-263-sdk).
Source-level compatibility alone is insufficient:
native trait/type identities and internal mixin declarations are tied to that build.

### Prerequisites

- A legitimate Minecraft: Java Edition account, signed in through Horizon.
- Horizon launcher and prepared Minecraft 26.3 resources.
- Matching Horizon base and official native prebuild for the pinned commit.
- Linux x86-64 is the only SkyCore runtime platform currently tested.
- Native compiler/linker and OpenSSL headers; on Arch Linux install
  `base-devel`, `pkgconf`, `openssl`, `python`, and `git`. Debian/Ubuntu equivalents
  are shown in the README.
- Python 3.11+ for the scripts. Rust for native builds is installed and managed
  by `horizon-launcher rust install`; development tests use the pinned toolchain.
- Internet for initial dependencies and market/catalogue refreshes.

The launcher may need additional libraries for its own game runtime.
Use upstream's installation instructions rather than assuming this mod supplies them.
No antivirus exception, disabling TLS verification, API key, account export,
or administrator-run game is part of the installation.

## Build, then play

```bash
python3 tools/build_native.py --instance SkyCore --trust-native-code
```

Equivalent direct command:

```bash
horizon-launcher native-build . --instance SkyCore --trust-native-code
```

Read the native ID printed by that invocation:

```bash
horizon-launcher play --instance SkyCore --version native-7ec3f5b-YOUR_BUILD_ID
```

Do not copy the hash from someone else's machine. Build IDs are launcher-generated,
and are not promised to be bit-identical across systems. Reproducibility here
means pinned source, engine/catalog, compiler and registry dependencies, with
documented external requirements — not an assertion that all upstream downloads
or live prices will remain unchanged forever.

## Instance data

`skyblock_core` is the permanent mod identifier; the user-facing name is SkyCore.

```text
<instance-game-directory>/
  horizon-mod-data/skyblock_core/skyblock_core/
    config.json                # optional complete personal config override
    skysoft_protection.json    # personal locks / protected item UUIDs
    slot_bindings.json         # personal bindings
    item_list.json             # favorites and price-line preferences
    market_*.json              # disposable public market caches
```

Other state, such as split records and diagnostics, is also instance-local.
Back up this directory before updates. Do not upload it unredacted in bug reports.
Bundled files in `data/` are shared defaults, not a place to save your profile.
Overrides take priority where supported; old overrides can hide new defaults.

## Updating

1. Close the game and back up your instance data.
2. Read the changes and compatibility table.
3. Use a clean checkout: `git pull --ff-only`. Do not reset local edits.
4. If the engine pin changed, install the matching official Horizon base/SDK.
5. Rebuild with `tools/build_native.py`.
6. Launch the **new** native ID printed by that build.
7. Check your personal config for newly added options; do not overwrite it blindly.

The project intentionally does not auto-update the engine, disable server rules,
or overwrite your Prism/Java-mod configuration.

## Common failures

| Symptom | What to check |
| --- | --- |
| Missing `.horizon/sdk/api` during Cargo tests | Run `python3 tools/bootstrap_sdk.py`; it downloads the exact pinned source, not a current SDK |
| Missing base version / prebuilt game | Use the matching 26.3 base and the [pinned SDK procedure](INSTALL.md#when-the-launcher-no-longer-lists-the-263-sdk); `nightly` moves |
| Native build contains a missing or disabled mod | Rebuild from the explicit SkyCore source using the wrapper and use the new tag |
| Login fails with HTTP 429 | Wait for the Minecraft session-service rate limit before trying again |
| Launcher does not recognize native commands | Use an upstream launcher that supports this native SDK; check `native-build --help` |
| Cargo.lock pinned-package / graph conflict | Do not blindly run `cargo update`; native dependencies must remain compatible with the exact prebuilt SDK |
| Missing OpenSSL / pkg-config / linker | Install development packages for your platform, not just the OpenSSL command-line program |
| Build succeeds but mod is absent | Verify the actual launched executable/native version, selected instance and enabled mod ID; do not launch the base Nightly |
| No dungeon overlay in the Hub | Expected: dungeon features require Catacombs observations, not just a mention in another player's text |
| No device sequence after reconnect | A partial sequence is not reconstructed without evidence; begin a fresh observed phase |
| Empty/partial market information | Check network access and cached-data age; public services can fail or change |
| Settings do not match the repository | Check the instance's override files and restart after changing them |

Do not solve a mismatch by modifying Horizon's installed engine or local SDK:
that does not fix compatibility with its official prebuild.

## Uninstalling

Select a non-SkyCore Horizon version for the instance, or disable `skyblock_core`
and rebuild the instance's remaining native mods through the launcher.
Keep your instance data if you may return. Remove it only after backing it up
and understanding that favorites, records, locks and bindings will be lost.

## Network services

Market refreshes use `api.findthesoft.com`, Hypixel's public resource API,
`hysky.de`, and public catalogue/recipe files from SkyblockAPI on GitHub.
They run off the render thread with bounded requests and cached fallbacks.
SkyCore does not send an API key or Microsoft credentials to these services.
Normal HTTPS requests still expose your IP and ordinary request metadata to the
service provider. Check `src/economy.rs` for current URLs and refresh behavior.
