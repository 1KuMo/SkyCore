# SkyCore installation — Linux and Windows

This is a beginner-oriented guide for the current source checkout. SkyCore is
a **native Rust mod for Horizon**, not a Fabric/Forge mod and not a Java
`.jar`. Native code is not sandboxed: it runs with the permissions of the
launcher user. Read the source and dependencies before granting trust.

Target of the **`horizon-26.3`** branch:

- Minecraft **26.3**;
- Horizon revision **`7ec3f5b`**;
- Native protocol **777**, with no protocol override or lava workaround;
- instance name **`skyblock`**;
- Linux x86-64 is the reference environment;
- Windows is not yet validated; follow the Windows steps only as an
  experimental build procedure.

There is no precompiled SkyCore release in this repository.

For the implementation-level portability inventory, see
[`WINDOWS_PORTABILITY.md`](WINDOWS_PORTABILITY.md). For an agent-assisted
setup, use [`AGENT_SETUP.md`](AGENT_SETUP.md). Before publication, review
[`GITHUB_CHECKLIST.md`](GITHUB_CHECKLIST.md).

## Before you start

### What you need

| Item | Linux | Windows |
| --- | --- | --- |
| Horizon launcher | Installed at the pinned revision | Official Windows launcher installed at the pinned revision |
| Git | Git package | Git for Windows |
| Native compiler | Linux compiler/linker and launcher-managed toolchain | Visual Studio Build Tools 2022, Desktop C++ workload and Windows SDK; the launcher may also use its managed GNU tools |
| Rust/Cargo | Launcher-managed Rust for the official build; Rustup optional for local checks | Launcher-managed Rust for the official build; Rustup/MSVC optional for local checks |
| Python | Python 3 for helper tests/importers | Python 3, available as `py -3` or `python` |
| Account | Legitimate Minecraft Java Edition account | Legitimate Minecraft Java Edition account |

Do not install a random Rust nightly to solve a Horizon SDK mismatch. The
official native build selects the instance's pinned SDK and launcher-managed
toolchain.

## Part 1 — Linux, copy-paste path

### Step 1: check the operating system

```bash
uname -srm
```

Expected: a line containing `Linux` and your architecture, normally `x86_64`.
If this is not Linux, use the Windows section or another supported environment.

### Step 2: install basic tools

On Debian/Ubuntu:

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libssl-dev python3 git
```

Verify:

```bash
git --version
python3 --version
cc --version
```

Expected: each command prints a version and exits with status 0. If your
distribution uses another package manager, install the equivalent compiler,
pkg-config, TLS development files, Python 3 and Git.

### Step 3: locate Horizon

Set `HORIZON_LAUNCHER` to the path of your launcher. If it is on `PATH`, use:

```bash
HORIZON_LAUNCHER="$(command -v horizon-launcher)"
"$HORIZON_LAUNCHER" --version
```

The output identifies the launcher, not the game revision. Use
`"$HORIZON_LAUNCHER" versions --installed` to check for
`nightly-2026-12-13-7ec3f5b`. A moving `nightly` alias is not a substitute.

### Step 4: verify the instance

```bash
"$HORIZON_LAUNCHER" instance list
```

Expected: an instance named exactly `skyblock` is listed. If it is missing,
stop and create/select that instance in the Horizon launcher UI, install its
Minecraft 26.3 base, and run `instance list` again. Do not create a new
instance automatically if the user may already have worlds or settings.

### Step 5: prepare the checkout

For a fresh clone:

```bash
git clone --branch horizon-26.3 https://github.com/1KuMo/SkyCore.git skyblock-core-mod
cd skyblock-core-mod
```

For an existing checkout:

```bash
cd /path/to/skyblock-core-mod
git status --short --branch
git remote -v
```

Expected: the repository contains `Cargo.toml`, `horizon-mod.toml`, `src/`,
`data/` and `assets/`. If `git status` shows work you did not create, back it
up and do not reset, clean or overwrite it. If this checkout is on another
branch, use a separate clone of `horizon-26.3`.

### Step 6: check line endings and files

```bash
git config core.autocrlf false
git config core.eol lf
git ls-files --eol | sed -n '1,20p'
test -f Cargo.toml
test -f horizon-mod.toml
```

Expected: tracked text is normally shown with `i/lf`. `.gitattributes`
defines repository line endings; installation does not require rewriting
tracked files.

### Step 7: build the native mod

From the repository root, use:

```bash
"$HORIZON_LAUNCHER" prepare --version nightly-2026-12-13-7ec3f5b
"$HORIZON_LAUNCHER" instance version skyblock nightly-2026-12-13-7ec3f5b
python3 tools/build_native.py --launcher "$HORIZON_LAUNCHER" --instance skyblock --trust-native-code
```

Expected: the command ends with exit status 0, reports a native build tag
based on `native-7ec3f5b-...`, and selects/installs that build for `skyblock`.
The first build may download a managed toolchain and take substantial disk
space and time. `--trust-native-code` is a deliberate security decision.
If the launcher says the release list does not pin `horizon@7ec3f5b…`, use
the [local 26.3 build procedure](#when-the-launcher-no-longer-lists-the-263-sdk)
instead.

### Step 8: verify the produced build

First record the exact tag printed by the launcher. Then inspect the launcher
data without guessing a filename:

```bash
find "${HORIZON_LAUNCHER_HOME:-$HOME/.local/share/horizon-launcher}/versions" \
  -maxdepth 3 -type f \( -name native-mods.json -o -name 'libskyblock_core.so' \) \
  -print
```

Expected: a directory for the new `native-7ec3f5b-...` build and a manifest
showing `skyblock_core`. If the launcher data folder was moved, use that
folder instead of `$HOME/.local/share/horizon-launcher`.

### Step 9: launch and check the mod

Use the Horizon UI to launch the selected `skyblock` instance. If using the
CLI and you recorded a tag:

```bash
"$HORIZON_LAUNCHER" play --instance skyblock --version <EXACT_NATIVE_TAG>
```

Replace `<EXACT_NATIVE_TAG>` with the tag actually printed by Step 7; do not
type the placeholder. If you previously used `HORIZON_SERVER_PROTOCOL` or
`HORIZON_LEGACY_LAVA_EXIT`, remove them from the shell and instance launch
environment. In-game, open the Horizon mod list/options and verify
`skyblock_core`, then press F8. A successful Cargo test is not proof that the
mod loaded into the running client.

## When the launcher no longer lists the 26.3 SDK

The public Nightly list can drop the pinned source even when the game and
an SDK cache are installed. The Linux x86-64 build for this branch was
verified using the launcher's local developer workflow with the **unchanged
26.3 engine**. Use an installed copy of the exact official 26.3 base, including
its companion programs, WASM standard library and `exporters` directory.
The commands use the launcher's Rust 1.99.1 toolchain on `PATH`.

From the SkyCore checkout, set the paths and build in a separate instance:

```bash
SKYCORE="$PWD"
HORIZON_SRC="$HOME/horizon-26.3-source"
SDK="$HOME/horizon-26.3-native-sdk"
BASE="${HORIZON_LAUNCHER_HOME:-$HOME/.local/share/horizon-launcher}/versions/nightly-2026-12-13-7ec3f5b"

git clone https://github.com/horizon-rust/horizon.git "$HORIZON_SRC"
git -C "$HORIZON_SRC" checkout --detach 7ec3f5b46c2cd06bff377e8080bffef3e7edff19
cp -a "$BASE/exporters" "$HORIZON_SRC/"
(cd "$HORIZON_SRC" && python3 tools/prebuilt_game.py build "$SDK")

"$HORIZON_LAUNCHER" developer-install "$HORIZON_SRC" \
  --program "$BASE/horizon-client" --trust-unsigned
```

`developer-install` prints a `developer-…` tag. Use it below in place of
`DEVELOPER_TAG`; prepare it with Minecraft 26.3 resources you own:

```bash
"$HORIZON_LAUNCHER" prepare --version DEVELOPER_TAG
"$HORIZON_LAUNCHER" instance create SkyCore-26.3
"$HORIZON_LAUNCHER" instance version SkyCore-26.3 DEVELOPER_TAG
HORIZON_LAUNCHER_DEVELOPER_SDK="$SDK" \
  python3 "$SKYCORE/tools/build_native.py" --launcher "$HORIZON_LAUNCHER" \
  --instance SkyCore-26.3 --trust-native-code
```

You can then use the exact resulting `native-…` tag with
`play --instance skyblock --version …` to keep the existing profile and its
selected version. This still uses the normal launcher account flow.
`--trust-unsigned` authorizes local packaging and `--trust-native-code`
authorizes the mod build. Do not download binaries from an unverified source.

If a **legacy native tag** is rejected as containing a missing or disabled
mod, build from the explicit SkyCore source folder with the wrapper above
and play the newly printed tag. An HTTP `429` during login is a temporary
Minecraft session-service rate limit; wait before retrying instead of
rebuilding or repeatedly signing in.

## Instance data and privacy

The launcher defaults to `~/.local/share/horizon-launcher` for launcher data
and `~/.local/share/horizon` for game data. This checkout's observed mod-data
layout is under the selected game folder:

```text
<game-folder>/horizon-mod-data/skyblock_core/skyblock_core/
```

Do not commit logs, market caches, storage previews, account data, bindings or
screenshots. Back up the directory before editing settings.

## Part 2 — Windows, copy-paste path

Windows is not validated for this checkout. These steps are a controlled
attempt, not a support guarantee.

### Step 1: open PowerShell and check the OS

```powershell
$PSVersionTable.PSVersion
[Environment]::Is64BitOperatingSystem
$env:PROCESSOR_ARCHITECTURE
```

Expected: PowerShell runs, the result is `True`, and the architecture is
normally `AMD64`. Use PowerShell 7 if available for predictable UTF-8
behavior.

### Step 2: install Git, Visual Studio Build Tools and Rustup

If `winget` is available:

```powershell
winget install --id Git.Git -e
winget install --id Microsoft.VisualStudio.2022.BuildTools -e
winget install --id Rustlang.Rustup -e
```

After Visual Studio Build Tools opens its workload selector, select **Desktop
development with C++**, the MSVC build tools and a Windows 10/11 SDK. This
manual selection is required; the package installation alone is not a
compiler test.

Close and reopen PowerShell, then install the local MSVC Rust target:

```powershell
rustup toolchain install stable-x86_64-pc-windows-msvc
rustup default stable-x86_64-pc-windows-msvc
rustup target add x86_64-pc-windows-msvc
git --version
rustc -Vv
cargo --version
python --version
```

Expected: all commands print versions and `rustc -Vv` reports
`x86_64-pc-windows-msvc`. The official Horizon native build may use its own
managed Rust toolchain; this local target is for repository-side checks.

### Step 3: locate and verify Horizon

```powershell
$Launcher = (Get-Command horizon-launcher -ErrorAction SilentlyContinue).Source
if (-not $Launcher) {
    Write-Error "horizon-launcher is not on PATH. Set `$Launcher manually to the official .exe."
} else {
    & $Launcher --version
}
```

If it is not on `PATH`, set the actual executable manually:

```powershell
$Launcher = 'C:\Path\To\horizon-launcher.exe'
& $Launcher --version
```

Check the installed game revision with `& $Launcher versions --installed`.
The launcher version alone does not establish SDK compatibility.

### Step 4: verify the instance

```powershell
& $Launcher instance list
```

Expected: an instance named exactly `skyblock`. If absent, create/select it
through the Horizon UI, install its Minecraft 26.3 base, then rerun the
command. Do not overwrite an existing instance directory.

### Step 5: set a short, ASCII checkout path

```powershell
New-Item -ItemType Directory -Force C:\src | Out-Null
Set-Location C:\src
git clone --branch horizon-26.3 https://github.com/1KuMo/SkyCore.git skyblock-core-mod
Set-Location C:\src\skyblock-core-mod
git status --short --branch
```

Expected: the checkout contains `Cargo.toml`, `horizon-mod.toml`, `src`,
`data` and `assets`. If the directory already exists with user changes, stop
and back it up; do not use `git clean`, `git reset` or `Remove-Item` on it.

### Step 6: prevent CRLF and encoding damage

```powershell
git config core.autocrlf false
git config core.eol lf
git ls-files --eol | Select-Object -First 20
Test-Path .\Cargo.toml
Test-Path .\horizon-mod.toml
```

Expected: the files exist and tracked text is normally shown with `i/lf`.
`.gitattributes` defines repository line endings. Do not convert all files or
save JSON through a legacy PowerShell 5 default encoding.

### Step 7: run the official native build

```powershell
$Repo = (Resolve-Path .).Path
& $Launcher prepare --version nightly-2026-12-13-7ec3f5b
if ($LASTEXITCODE -ne 0) { throw "Horizon preparation failed with exit code $LASTEXITCODE" }
& $Launcher instance version skyblock nightly-2026-12-13-7ec3f5b
if ($LASTEXITCODE -ne 0) { throw "Horizon version selection failed with exit code $LASTEXITCODE" }
py -3 "$Repo\tools\build_native.py" --launcher $Launcher --instance skyblock --trust-native-code
if ($LASTEXITCODE -ne 0) { throw "native-build failed with exit code $LASTEXITCODE" }
```

Expected: exit code 0, a `native-7ec3f5b-...` tag in the output, and a selected
build for `skyblock`. This step may be blocked because Windows support for the
exact Horizon revision has not been established. If it fails, save the full
terminal output and do not alter the manifest to chase a different SDK.

### Step 8: verify the produced files

Horizon's default launcher data folder is `%APPDATA%\horizon-launcher`;
`HORIZON_LAUNCHER_HOME` or the launcher Data-folder setting can override it.

```powershell
$LauncherHome = if ($env:HORIZON_LAUNCHER_HOME) {
    $env:HORIZON_LAUNCHER_HOME
} else {
    Join-Path $env:APPDATA 'horizon-launcher'
}
Get-ChildItem (Join-Path $LauncherHome 'versions') -Recurse -Filter native-mods.json -ErrorAction SilentlyContinue
Get-ChildItem (Join-Path $LauncherHome 'versions') -Recurse -Include '*skyblock_core*.dll' -ErrorAction SilentlyContinue
```

Expected: a native build manifest containing `skyblock_core` and, if the
launcher uses a DLL for this build, a matching `.dll`. The manifest and the
launcher output are authoritative; do not require a Linux `.so` name.

### Step 9: launch and check the mod

Prefer the Horizon UI and select the newly created native build. If the CLI
supports the selected tag:

```powershell
& $Launcher play --instance skyblock --version '<EXACT_NATIVE_TAG>'
```

Replace the placeholder with the tag printed by the build. In-game, verify
`skyblock_core` in the Horizon mod list and open F8. If the base Nightly is
launched instead of the native build, the mod will not appear.

### Step 10: protect instance data

Horizon documents `%APPDATA%\horizon-launcher` for launcher data and
`%APPDATA%\horizon` for the default game home. A moved data folder or
`HORIZON_HOME` override wins. The current checkout's observed mod-data layout
is the selected game folder followed by:

```text
horizon-mod-data\skyblock_core\skyblock_core\
```

Back up this directory before editing and never upload it. Keep logs, account
profiles, bindings, market caches and storage previews private.

## Verification checklist

Do not say “installed” until every applicable check is true:

1. `git --version`, `cargo --version` and Python version commands succeed.
2. The launcher reports the pinned Horizon-compatible revision.
3. `instance list` shows `skyblock`.
4. The checkout has the expected manifest and source/data directories.
5. Native build exits 0 and prints the exact native tag.
6. The native manifest names `skyblock_core`.
7. The launcher starts that exact native tag, not a plain Nightly.
8. The in-game mod list shows `skyblock_core` and F8 opens.
9. The user knows Windows is experimental and which features still need live
   validation (see [`PORT_MAP.md`](PORT_MAP.md)).

## Ten common errors and exact repairs

| Error | How to recognize it | Repair |
| --- | --- | --- |
| 1. Git is missing | `git: command not found` or `Get-Command` fails | Linux: `sudo apt-get install -y git`; Windows: `winget install --id Git.Git -e`, reopen the terminal |
| 2. Compiler/MSVC is missing | `link.exe not found`, `cl.exe` errors or Windows linker failure | Install `Microsoft.VisualStudio.2022.BuildTools`, select Desktop C++, MSVC and Windows SDK, reopen PowerShell; verify with `rustc -Vv` |
| 3. Rust target is missing | `can't find crate`, wrong host/target from local Cargo | `rustup toolchain install stable-x86_64-pc-windows-msvc; rustup default stable-x86_64-pc-windows-msvc; rustup target add x86_64-pc-windows-msvc` |
| 4. Wrong Horizon hash | build says SDK/base mismatch or output is not `native-7ec3f5b-...` | Install/select the official `7ec3f5b` base in Horizon; rerun `instance list`; do not edit the manifest |
| 5. `skyblock` is missing | `instance list` has no exact `skyblock` entry | Create/select an instance named `skyblock` in the Horizon UI with Minecraft 26.3; rerun `instance list`; preserve existing worlds |
| 6. SDK path is missing | Cargo cannot open `.horizon/sdk/api/.../Cargo.toml` | Rerun `native-build` for the exact instance; `tools/test_geometry.ps1` is the Windows geometry runner |
| 7. Native build fails | nonzero exit from `native-build` | Save complete output, check hash/toolchain/path length, run `cargo metadata --format-version 1` only if the SDK exists, and stop before editing dependencies |
| 8. CRLF/encoding breaks a file | TOML/JSON parse errors or noisy full-file diff | `git config core.autocrlf false; git config core.eol lf`; restore only the affected user-owned file from its backup, then edit as UTF-8 LF |
| 9. Permission/symlink failure | `ln`, junction, access denied or `CreateSymbolicLink` errors | Use a short local path and let the launcher provision the SDK; check Windows Developer Mode if symlink creation fails |
| 10. Mod is not visible | build succeeded but F8/mod list is absent | Launch the exact printed native tag, not Nightly; inspect `native-mods.json`; confirm `mod.skyblock_core:true`/native mod selection in the selected instance |
| 11. Long/non-ASCII path | compiler reports path or tool cannot open a file | Move checkout to `C:\src\skyblock-core-mod` and keep Horizon build data on a local ASCII path; do not delete the old data until verified |
| 12. Horizon data is elsewhere | expected `%APPDATA%`/`~/.local/share` is empty | Check `HORIZON_LAUNCHER_HOME`, `HORIZON_HOME` and the launcher Settings → About → Data folder; use the displayed folder |

## Rollback and uninstall

### Safe rollback

1. Close the game and wait for the build to finish.
2. In Horizon, select the previous known-good version/native build for
   `skyblock`, or disable the SkyCore native mod in the instance's Mods page.
3. Launch once and verify the old build works.
4. Back up the selected game folder's `horizon-mod-data\skyblock_core\`
   (Windows) or `horizon-mod-data/skyblock_core/` (Linux) if you need the
   settings/logs.
5. Only after verification, remove an unused native build through Horizon's
   UI. Do not manually delete the active version directory.

### Uninstall

Use Horizon's normal instance/mod management to remove or disable SkyCore.
If you also want to remove personal data, back it up and remove only the
SkyCore mod-data directory inside the selected game folder. Do not remove the
whole `%APPDATA%\horizon`, `%APPDATA%\horizon-launcher` or Linux Horizon
directory: those contain other instances, worlds and accounts.

The source checkout can remain for later updates. If you delete it, verify
that `git status` contains no user work first and use the operating system's
normal file manager or a precisely targeted command; never use a broad
recursive delete as a troubleshooting shortcut.

## What this guide does not claim

This guide does not claim a successful Windows compile, native load or
graphical test for the current checkout. It documents the exact target,
commands, expected checks and stopping points so a failure is diagnosable
without silently changing the SDK or destroying user data.
