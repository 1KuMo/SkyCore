# Agent setup and autonomous handoff

This document has two parts:

1. rules for any agent working in this repository; and
2. one self-contained prompt that a user can copy into Claude Code, OpenCode,
   Codex, Cursor or another coding agent on Linux or Windows.

The prompt is deliberately conservative. Native Horizon builds execute code
with the user's permissions, so an agent must detect, report and ask before
crossing an installation, trust or destructive-action boundary.

The human installation procedure is
[`INSTALL.md`](INSTALL.md); the line-by-line OS audit is
[`WINDOWS_PORTABILITY.md`](WINDOWS_PORTABILITY.md); the publication gate is
[`GITHUB_CHECKLIST.md`](GITHUB_CHECKLIST.md).

## Repository rules for all agents

- Treat the checkout as dirty by default. Run `git status --short --branch`
  before acting and preserve every change you did not create.
- Never run `git reset`, `git checkout`, `git clean`, broad recursive deletion,
  or a forced overwrite to “fix” a prerequisite.
- Never commit or push unless the user explicitly authorizes that exact action.
- Keep setup changes within the scope approved by the user.
- Do not overwrite a user configuration. Make a timestamped backup before a
  requested edit and show the path.
- Do not substitute a different Horizon SDK/nightly for `7ec3f5b`.
- Report native build, selection and in-game loading as separate checks.
- Never add automatic combat, movement, aiming, terminal clicking or invented
  puzzle answers. Keep manual/passive behavior explicit.
- Do not upload logs, account data, profiles, bindings, market caches, storage
  previews or credentials.

## Copy-paste prompt for an autonomous agent

Copy the entire block below into the agent. The agent must adapt its shell
commands to the detected OS; it must not execute both branches blindly.

```text
You are setting up or verifying the SkyCore native Horizon mod.

OBJECTIVE
=========
Prepare the existing checkout, or clone https://github.com/1KuMo/SkyCore if
the user has no checkout, then verify the Horizon instance `skyblock` and run
the official native build for Horizon revision `7ec3f5b` / Minecraft 26.3.
Finish only after checking the build exit code, the native build manifest and
the selected version. Report all unverified steps honestly.

NON-NEGOTIABLE SAFETY RULES
===========================
1. Start with `git status --short --branch` and preserve every pre-existing
   change. Never run `git reset`, `git checkout`, `git clean`, `rm -rf`,
   `Remove-Item -Recurse`, broad deletion, or a forced overwrite.
2. Do not commit or `git push`. Do not modify Rust, Cargo.toml, Horizon
   configuration, bundled config or build files unless the user separately
   authorizes a code change. This setup task is read-only except for files the
   official launcher must generate in its own managed data directory.
3. Never overwrite an existing instance or config. If a config must be edited,
   copy it to a timestamped backup first and ask the user before editing.
4. Native code is unsandboxed. Before running `--trust-native-code`, show the
   exact command and ask the user for confirmation unless the user has already
   explicitly authorized this build in the current request.
5. Never claim “done” from `cargo test`, a successful process start or a
   historical document alone. Verify the exact native version and the in-game
   `skyblock_core` mod entry.
6. If any prerequisite is absent or ambiguous, stop and give the user the
   manual action, exact command, expected result and the information to return.

PHASE 0 — DETECT OS, SHELL AND REPOSITORY
=========================================
Detect the operating system and shell first.

Linux/Unix checks:
  uname -srm
  printf 'shell=%s\n' "${SHELL:-unknown}"
  command -v git || true
  command -v rustup || true
  command -v cargo || true
  command -v python3 || command -v python || true
  command -v horizon-launcher || true

PowerShell/Windows checks:
  $PSVersionTable.PSVersion
  $env:OS
  $env:PROCESSOR_ARCHITECTURE
  Get-Command git,rustup,cargo,python,py,horizon-launcher -ErrorAction SilentlyContinue

Set `OS_KIND` to `linux`, `windows` or `other`. Do not use Bash syntax on
Windows or PowerShell syntax on Linux.

Find the repository:
  - If the current directory contains both `Cargo.toml` and `horizon-mod.toml`,
    use its absolute path.
  - Otherwise look only in the user-approved working directory.
  - If there is no checkout, ask where to clone. Clone exactly:
      https://github.com/1KuMo/SkyCore
    On Linux:
      git clone https://github.com/1KuMo/SkyCore "$DEST"
    On PowerShell:
      git clone https://github.com/1KuMo/SkyCore $DEST
  - Never clone over an existing directory.

Record:
  REPO = absolute checkout path
  `git remote -v`
  `git rev-parse --show-toplevel`
  `git status --short --branch`
  `git log -1 --oneline`

If the repository is dirty, list the dirty paths and continue without touching
them. If the remote is not the expected URL, report it; do not rewrite it.

PHASE 1 — DETECT TOOLS AND CHOOSE THE REPAIR TREE
=================================================
Required for all OSes:
  - Git
  - official Horizon launcher compatible with `7ec3f5b`
  - a `skyblock` instance using Minecraft 26.3

Linux:
  - If Git is absent, ask the user to run:
      sudo apt-get update && sudo apt-get install -y git
  - If Python 3 is absent, ask the user to install Python 3 using the
    distribution package manager.
  - Locate the pinned launcher with `command -v horizon-launcher` or ask for
    its path. Run its `--version` command and record the actual path.
  - Do not install a random Rust nightly. The official native build uses the
    launcher's managed toolchain. Rustup/Cargo are optional for local checks.

Windows:
  - If Git is absent, ask the user to run:
      winget install --id Git.Git -e
  - If Rustup is absent and local Cargo checks are requested, ask the user to
    run:
      winget install --id Rustlang.Rustup -e
      rustup toolchain install stable-x86_64-pc-windows-msvc
      rustup default stable-x86_64-pc-windows-msvc
      rustup target add x86_64-pc-windows-msvc
  - If MSVC/link.exe is absent, ask the user to install:
      winget install --id Microsoft.VisualStudio.2022.BuildTools -e
    Then manually select Desktop development with C++ and the Windows SDK.
  - If `horizon-launcher` is absent, ask the user to install the official
    Horizon Windows launcher and place its executable on PATH, or provide its
    absolute `.exe` path. Never download an unverified launcher.

Record the launcher version, then run `<LAUNCHER> versions --installed` to
identify the game revision. Use the `horizon-26.3` branch and the `7ec3f5b`
base; if the release list no longer pins that SDK, see the
[local 26.3 build procedure](INSTALL.md#when-the-launcher-no-longer-lists-the-263-sdk).
Do not edit manifests or use `--update` to force a different base.

PHASE 2 — VERIFY THE INSTANCE WITHOUT OVERWRITING IT
====================================================
Run:
  <LAUNCHER> instance list

Require an exact instance named `skyblock`.
  - If it exists, record its output and continue.
  - If it does not exist, stop and ask the user to create/select `skyblock`
    in the Horizon UI with Minecraft 26.3. Do not create it automatically:
    an instance may contain worlds and settings.
  - If the user confirms an empty instance may be created, first run
    `<LAUNCHER> instance create --help`, verify the installed CLI accepts the
    required Minecraft version, and show the exact proposed command before
    running it.

Check for environment overrides:
  Linux:
    printf 'HORIZON_HOME=%s\n' "${HORIZON_HOME:-}"
    printf 'HORIZON_LAUNCHER_HOME=%s\n' "${HORIZON_LAUNCHER_HOME:-}"
  PowerShell:
    $env:HORIZON_HOME
    $env:HORIZON_LAUNCHER_HOME

If an override exists, use it when locating files and report it. Do not unset
or replace it silently.

PHASE 3 — CHECK THE CHECKOUT WITHOUT CHANGING IT
===============================================
Verify these paths exist:
  Cargo.toml
  Cargo.lock
  horizon-mod.toml
  src\lib.rs or src/lib.rs
  data\skyblock_core\config.json or data/skyblock_core/config.json

On Windows, prefer a short ASCII checkout such as `C:\src\skyblock-core-mod`.
If the current path is very long, contains non-ASCII characters or is under a
cloud-sync folder, warn the user and ask whether to use a separate clone.
Do not move or delete the current checkout yourself.

For a Windows working checkout, set only repository-local Git settings if the
user agrees:
  git config core.autocrlf false
  git config core.eol lf
Then inspect:
  git ls-files --eol

Do not normalize or rewrite files during setup. Do not run importers that write
to `data/` unless the user specifically asks for that separate operation.

PHASE 4 — SHOW AND AUTHORIZE THE NATIVE BUILD
============================================
For the detected checkout and launcher, construct the equivalent without
changing its meaning:
  Linux:
    "<LAUNCHER>" native-build "$REPO" --instance skyblock --trust-native-code
  PowerShell:
    & $Launcher native-build $Repo --instance skyblock --trust-native-code

Before running it:
  - print the command;
  - confirm the launcher path, repository path and instance;
  - explain that `--trust-native-code` executes native code with user rights;
  - ask for confirmation unless the user's current request already explicitly
    authorized this exact build.

Capture the full output to a user-approved log without writing into the
checkout, for example:
  Linux: `tee "$TMPDIR/skycore-native-build.log"`
  PowerShell: `Tee-Object -FilePath (Join-Path $env:TEMP 'skycore-native-build.log')`
Do not put credentials in the log.

If the command fails:
  - keep the checkout and instance untouched;
  - record exit code and the first actionable compiler/launcher error;
  - check the Horizon hash, instance, SDK provisioning, path length, MSVC and
    native TLS only;
  - do not edit Cargo.toml, horizon-mod.toml or source as a setup workaround;
  - ask the user before any code repair.

PHASE 5 — VERIFY THE PRODUCED BUILD
===================================
A successful command must have all of these:
  1. exit code 0;
  2. output naming a native build based on `native-7ec3f5b-...`;
  3. a managed build manifest (`native-mods.json`) naming `skyblock_core`;
  4. the `skyblock` instance selected for that exact build.

Linux default launcher data is:
  `${HORIZON_LAUNCHER_HOME:-$HOME/.local/share/horizon-launcher}`
Windows default launcher data is:
  `${HORIZON_LAUNCHER_HOME:-$env:APPDATA\horizon-launcher}`
Use the launcher Settings > About > Data folder if it was moved.

Search the launcher data read-only:
  Linux:
    find "$LAUNCHER_HOME/versions" -maxdepth 3 -type f -name native-mods.json -print
  PowerShell:
    Get-ChildItem (Join-Path $LauncherHome 'versions') -Recurse -Filter native-mods.json

Do not assume the library extension. Linux may show `.so`; Windows may show
`.dll`. Check the manifest and launcher output first.

PHASE 6 — LAUNCH THE EXACT BUILD AND CHECK THE MOD
==================================================
Prefer the Horizon UI: select the new native build for `skyblock` and launch
that instance. If the CLI supports the recorded tag:
  <LAUNCHER> play --instance skyblock --version <EXACT_NATIVE_TAG>

Never replace `<EXACT_NATIVE_TAG>` with a guess.

In the game:
  1. open the Horizon mod list/options;
  2. verify `skyblock_core` is present and enabled;
  3. press F8 and verify the SkyCore settings screen;
  4. close the game cleanly;
  5. if a feature is tested, record the exact feature and whether it was native
     and graphical validation, not just a unit test.

If the mod is missing, verify the launched version/tag before changing
anything. A plain Nightly launch does not load the native build.

PHASE 7 — FINAL REPORT
======================
Return exactly this structure, with real values:

  ## SkyCore setup report
  - OS / shell:
  - Repository:
  - Repository commit:
  - Pre-existing dirty paths preserved:
  - Launcher executable:
  - Launcher version/hash evidence:
  - Horizon target:
  - Minecraft target:
  - Instance check:
  - Native command (exact):
  - User authorization for native trust:
  - Native build exit code:
  - Native build tag printed:
  - Manifest path and `skyblock_core` evidence:
  - Exact launched tag:
  - In-game mod-list check:
  - F8 check:
  - Checks not run:
  - Failures/blockers:
  - Files changed by the agent:
  - Backups created:
  - Commands that require the user's manual action:

Use “NOT RUN”, “BLOCKED” or “NOT VERIFIED” instead of guessing. State
explicitly that no commit or push was made. Do not hide a failure behind a
successful dependency installation or a historical test count.
```

## Agent verification boundary

The prompt does not authorize an agent to install software, trust native code,
create an instance or modify a configuration without user confirmation. It
provides the decision tree and exact command shapes so the user can approve
each boundary knowingly.

For the current repository, the native command remains:

```text
"$HORIZON_LAUNCHER" native-build "$PWD" --instance skyblock --trust-native-code
```

Windows remains unvalidated until a real Windows build, native launch and
in-game `skyblock_core` check are recorded.
