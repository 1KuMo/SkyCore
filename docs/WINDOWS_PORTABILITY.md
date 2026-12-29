# Windows portability

These notes apply to `horizon-26.3` (Minecraft 26.3, Horizon `7ec3f5b`, Rust
1.99.1). The [Windows installation steps](INSTALL.md#part-2--windows-copy-paste-path)
are experimental. The local developer SDK procedure was verified only on
Linux x86-64; a Linux SDK or game binary cannot be reused on Windows.

## SkyBlock stutter with high average FPS

### SkyCore costs found by source review

- The boss overlay used to search the entire loaded dungeon on every client
  tick. Candidate discovery is now spaced 200 ms apart and refreshes immediately
  on world changes. Position and health are still read for the current frame.
- Tic-Tac-Toe and Arrow Align used to scan item frames from scoreboard painting.
  Their shared observer now runs on ticks and skips the scan outside the relevant
  dungeon scope. Waypoint drawing selects the current room from an index instead
  of inspecting the full waypoint table per frame. Leap reuses the tick's tab
  snapshot.
- Etherwarp and Gyro read only the held item's relevant native NBT fields and
  borrow block IDs. Targeting still runs in the current frame with the current
  world and aim. The focused-menu FPS hook also skips its extra window-state
  query on gameplay frames, leaving the engine's frame limit intact.

These are reductions in synchronous work, not measurements of Windows FPS
or input latency. Horizon's own GPU and display path is a separate variable.

### Measuring on the affected PC

Compare **the same SkyBlock scene** on the same PC and settings with two builds:
the installed SkyCore build, then its exact Horizon base with no SkyCore
loaded. Turning off individual F8 switches is not this comparison: the native
library and its observers are still loaded. Allow chunks and assets to settle
before measuring; test the first seconds after a teleport as a separate sample.

In each run, enable **Video Settings → Advanced → Performance Overlay** and
record about 30 seconds in the same location between `/profiler start` and
`/profiler stop`.
Horizon prints the local `.hzperf` report path. Record the GPU, renderer
(Vulkan or DirectX 12), screen refresh, VSync and frame generation settings.
Compare p99 frame time and the CPU, GPU and present waits; a high FPS average
doesn't rule out long individual frames or input-to-display delay. Check
network latency separately if camera movement is smooth but server actions
respond late.

For a graphics A/B on Windows, keep the same build and change one variable at a
time: turn **Frame Generation** off if enabled, compare **Frame Pacing:
Efficient / Precise** at the same FPS cap, and test the available graphics
backends separately (confirm the backend and GPU in the startup log). Check
whether present waits or GPU time dominate before changing VSync or lowering
settings. If the stutter is limited to inventories/chat, also compare with
SkyCore's **F8 → HUD & Layout → Uncapped Menus** off. A real Windows capture is
needed to attribute the symptom to Horizon, display pacing, network or SkyCore.

## Audit boundary and conclusion

This is a read-only audit of the current checkout. It covers all current
`src/`, `tools/`, `docs/`, shell scripts, manifests and configuration files.
The inventory below describes the pre-portability baseline. The current
implementation status and runnable commands take precedence over that audit.

## Implementation status

- Chat timestamps use `localtime_r` on Unix and `localtime_s` on Windows.
- Geometry tests use one Python runner, with Bash and PowerShell entry points,
  platform-specific SDK links, and `cargo test --locked`. The runner refuses
  to replace an existing link or change `Cargo.lock`.
- SDK bootstrap and native staging share the same directory-link helper:
  Windows uses junctions without requiring Developer Mode; Linux uses symlinks.
  The public-tree check detects Windows-reserved names and case collisions and
  reads text with explicit UTF-8. Initial Windows SDK checkouts enable Git
  long paths in that SDK's repository. GitHub CI runs the pinned source tests,
  importer checks and a directory-link test with spaces, brackets and accented
  characters on Windows and Linux. It does not validate the Windows native client.
- `cargo check --locked --target x86_64-pc-windows-msvc --tests` passed
  from Linux with Rust 1.99.1 and the official MSVC target standard library.
  This checks the Windows Rust source and dependency selection, without
  linking or running a Windows binary.
- The resource-pack smoke test and the SkySoft HUD import test use the
  platform temp directory. The survival harness skips non-Linux platforms
  before creating a fixture.
- `.gitattributes` pins line endings for source text and marks common assets
  binary. Existing files were not renormalized.
- The inventory overlay adds reviewed Enhanced Storage PNG sprites under
  `assets/skyblock_core/textures/gui/sprites/storage_overlay/`; their
  provenance and GPL-3.0-only notice are in `licenses/enhanced_storage/`.
- A Windows native SDK or local prebuild, native linking and in-game behavior
  still require separate validation. The Windows CI job tests the source SDK.

The beginner procedure is [`INSTALL.md`](INSTALL.md), the agent prompt is
[`AGENT_SETUP.md`](AGENT_SETUP.md), and the publication gate is
[`GITHUB_CHECKLIST.md`](GITHUB_CHECKLIST.md). The public overview is in
[`README.md`](../README.md).

**Windows is not a supported or validated target yet.** The reference target
is Minecraft 26.3, Horizon revision `7ec3f5b`, on Linux x86-64. The runtime
mostly uses Horizon's `ConfigPath` and compile-time bundled resources, but
there are platform-specific clock APIs and a Linux-only graphical harness.

The Horizon launcher itself documents these Windows roots:

| Purpose | Windows default | Linux default used for comparison |
| --- | --- | --- |
| Launcher data | `%APPDATA%\horizon-launcher` | `~/.local/share/horizon-launcher` |
| Game home | `%APPDATA%\horizon` | `~/.local/share/horizon` |
| Temporary files | `%TEMP%` / `[System.IO.Path]::GetTempPath()` | `/tmp` |
| Platform configuration | `%APPDATA%` | `$XDG_CONFIG_HOME`, otherwise the platform default |

`%LOCALAPPDATA%` is **not** the documented default for Horizon launcher data
in this revision. It may be used by Windows or third-party tools, but this
project must not silently substitute it for `%APPDATA%`. A user-selected
Horizon data folder or `HORIZON_LAUNCHER_HOME` / `HORIZON_HOME` overrides the
defaults.

### Environment variables

These are the relevant variables found in the repository or documented by the
pinned Horizon launcher. Values containing paths must be absolute on Windows
unless the specific test creates an intentionally isolated relative fixture:

| Variable | Linux reference | Windows equivalent / meaning |
| --- | --- | --- |
| `HORIZON_LAUNCHER_HOME` | Overrides `~/.local/share/horizon-launcher` | Overrides `%APPDATA%\horizon-launcher`; use `C:\Horizon\launcher-data` on a local ASCII drive if needed |
| `HORIZON_HOME` | Overrides `~/.local/share/horizon` | Overrides `%APPDATA%\horizon`; use the selected game-home path |
| `HORIZON_LAUNCHER_LOCATION_FILE` | Optional absolute location pointer | Optional absolute pointer, e.g. `%APPDATA%\horizon-launcher-location\location.json` |
| `XDG_DATA_HOME`, `XDG_CONFIG_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME` | Native Linux directory roots | Not Windows defaults; the current survival fixture sets them to scratch subdirectories and needs a Windows adapter |
| `XDG_RUNTIME_DIR` | Unix runtime/socket directory | No direct Windows equivalent; use a Windows named-pipe/event or display-runtime adapter |
| `WLR_BACKENDS`, `WLR_RENDERER`, `WLR_LIBINPUT_NO_DEVICES` | wlroots/sway headless settings | No equivalent; remove them from a Windows process environment |
| `HORIZON_LAUNCHER_TRASH`, `HORIZON_LAUNCHER_CLIPBOARD`, `HORIZON_LAUNCHER_DESKTOP` | Scratch directories in `test_terminal_survival.py:40-44` | Keep as absolute scratch directories under the test root; do not assume Unix desktop integration |
| `HORIZON_LAUNCHER_NO_SELF_UPDATE`, `HORIZON_NO_AUDIO` | Process isolation flags in `test_terminal_survival.py:38-39` | Keep only if the Windows launcher accepts them; verify with the actual launcher |
| `STELLA_SHAPE_ORACLE` | Absolute/relative JSON path read by the ignored Rust oracle test | `$env:STELLA_SHAPE_ORACLE = 'C:\path\shape-oracle.json'` |
| `SKYCORE_TMPDIR` | Proposed future portable test scratch override | `$env:SKYCORE_TMPDIR = 'C:\Temp\SkyCore'`; not currently consumed by tests |

## Exact portability inventory

The table lists every OS-sensitive path, command, API or environment assumption
found in the source, tools and manifests. Relative paths using `/` in Rust,
TOML and `ConfigPath` are logical repository/data keys; they must remain
forward-slash keys. Filesystem paths handled by Rust/Python should use
`PathBuf`/`pathlib.Path`, not string concatenation.

| File | Line | Current Linux code/path | Exact Windows equivalent | Priority | Risk |
| --- | ---: | --- | --- | --- | --- |
| `Cargo.toml` | 8 | `path = "src/lib.rs"` | `path = "src/lib.rs"` is already portable; Cargo accepts `/` on Windows | P2 | Low |
| `Cargo.toml` | 11 | `horizon-mod-api = { path = ".horizon/sdk/api/crates/horizon-mod-api" }` | Same logical path; filesystem spelling is `.\.horizon\sdk\api\crates\horizon-mod-api` | P0 | The SDK directory must be provisioned by Horizon at the exact pinned revision; a missing junction/symlink fails before compilation |
| `Cargo.toml` | 14 | `libc = "0.2"` | Same dependency | P1 | The Rust source calls a POSIX-specific function; dependency availability alone does not make the API portable |
| `Cargo.toml` | 17 | `ureq` with `native-tls` and `gzip` | Same Cargo feature; TLS should use the Windows certificate/Schannel backend supplied by the dependency graph | P1 | Native TLS/linker behavior has not been built or tested on Windows |
| `horizon-mod.toml` | 16, 30, 41, 49, 61, 75, 90, 102, 113, 125, 134, 141, 149, 165, 177, 189, 199, 210, 226, 234, 241, 248, 258, 272, 286, 296, 309, 323, 330, 339, 351, 364, 371, 380, 395, 407, 415, 425, 437 | `helper = "src/mixins/<name>.rs"` | Keep the manifest spelling with `/`; the equivalent filesystem paths use `src\mixins\<name>.rs` | P0 | Native mixin discovery/build has not been run on Windows; changing these to backslashes could break TOML/tool parsing |
| `tools/test_geometry.sh` | 4 | `exec python3 ... test_geometry.py "$@"` | Use `py -3 .\tools\test_geometry.py` or `.\tools\test_geometry.ps1` | P1 | The Bash wrapper is not executable from ordinary PowerShell; the shared Python runner is the cross-platform entry point |
| `tools/test_geometry.py` | 19-30 | `HORIZON_LAUNCHER_HOME` / `APPDATA` / XDG launcher-home lookup | Same lookup; Windows uses `%APPDATA%\horizon-launcher` | P0 | Verify the pinned SDK path on Windows before running tests |
| `tools/test_geometry.py` | 33-55 | Symlink `.horizon/sdk/api` on Unix; PowerShell junction on Windows | Already creates a Windows junction and refuses to replace a different SDK link | P0 | Junction execution and privileges still need a real Windows run |
| `tools/test_geometry.py` | 57-66 | `cargo test --locked --manifest-path ... --lib` | Same command; works once `.horizon\sdk\api` is provisioned | P1 | The runner never rewrites `Cargo.lock` |
| `tools/test_skysoft_hud_import.py` | 9-12 | `Path(__file__)` and `importlib` | Same Python code; invoke with `py -3` or `python`, and keep `Path` objects | P2 | This portion is portable; Python import errors are often mistaken for OS errors |
| `tools/test_skysoft_hud_import.py` | 23 | `TemporaryDirectory(prefix="skysoft-import.")` | Same portable platform temp directory | P2 | Fixed: no hard-coded scratch root remains |
| `tools/test_skysoft_hud_import.py` | 46-49 | `write_text`, `subprocess.run([sys.executable, ...])`, `read_text` | Same argument-list call; add `encoding="utf-8", newline="\n"` where writing; `sys.executable` is portable | P1 | Windows locale defaults can corrupt non-ASCII JSON without an explicit encoding |
| `tools/test_resourcepack_import.py` | 14 | `TemporaryDirectory()` | Same portable platform temp directory | P2 | Fixed: no hard-coded scratch root remains |
| `tools/test_resourcepack_import.py` | 17-53 | `pathlib.Path` joins and ZIP names with `/` | Keep `Path` for host paths; keep ZIP member names with `/` | P2 | Replacing ZIP member `/` with `\` would create invalid archive members |
| `tools/test_terminal_survival.py` | 1-5, 35-36 | Requires `sway` and a Linux headless compositor; exits with code 77 on non-Linux before creating a fixture | No Windows equivalent yet; keep the skip and use a Windows compositor/fixture harness only after implementation | P0 | This is an integration harness, not a portable Python unit test |
| `tools/test_terminal_survival.py` | 11-35 | CLI arguments use `pathlib.Path` | Same invocation with PowerShell paths, e.g. `--build (Resolve-Path $build).Path` | P2 | The argument parser is portable; its dependencies are not |
| `tools/test_terminal_survival.py` | 37 | `tempfile.mkdtemp(prefix="terminal-survival.")` | Same portable platform temp directory | P2 | Fixed: no hard-coded scratch root remains |
| `tools/test_terminal_survival.py` | 38-44 | `WLR_*`, `XDG_*`, `HORIZON_*` scratch environment and `mode=0o700` | Use `TEMP`/`Path.GetTempPath`; keep `HORIZON_*`; omit `WLR_*` and use a Windows display backend; use ACLs/normal directory creation instead of Unix mode bits | P0 | Wayland/XDG variables and Unix permission bits do not create an equivalent Windows display fixture |
| `tools/test_terminal_survival.py` | 52-53 | `.local/horizon-client/26.3` and `Path.symlink_to(..., target_is_directory=True)` | `serverdir / 'horizon-client' / '26.3'`; `New-Item -ItemType Junction` or copy the prepared resources | P0 | Directory symlink privileges and the `.local` convention are Linux-specific |
| `tools/test_terminal_survival.py` | 94 | Writes `sway.conf` with `HEADLESS-1` | No equivalent file; configure the chosen Windows headless/virtual display explicitly | P0 | `sway.conf` is not understood by Windows |
| `tools/test_terminal_survival.py` | 98-99 | `Popen(..., start_new_session=True)` | `subprocess.Popen` is available; use Windows process-group/job-object handling instead of POSIX sessions | P1 | Cleanup can leak child processes without a Windows job/process-group implementation |
| `tools/test_terminal_survival.py` | 261-264 | `horizon-ctl --socket <POSIX path>` | `horizon-ctl.exe --socket (Join-Path $root 'client.sock')`; only after a Windows build supplies that executable | P1 | The command shape is portable, but the produced executable and socket transport are unvalidated |
| `tools/test_terminal_survival.py` | 272-279 | `ctypes.CDLL(None)`, `os.O_CLOEXEC`, `inotify_init1`, `inotify_add_watch`, `sway`, Wayland socket scan | Windows named events/`ReadDirectoryChangesW` plus the selected display API; no drop-in command exists | P0 | The test cannot start on Windows as written |
| `tools/test_terminal_survival.py` | 682-695 | `wl-copy` / `wl-paste` clipboard commands | `Set-Clipboard` / `Get-Clipboard` in PowerShell, or a Python Windows clipboard library | P1 | The clipboard assertions require Wayland utilities |
| `tools/test_terminal_survival.py` | 929-933 | `os.killpg(..., SIGTERM/SIGKILL)` | `subprocess.Popen.send_signal`, then `TerminateProcess`/job close as a last resort | P1 | POSIX process-group cleanup does not work on Windows |
| `tools/import_*.py`, `tools/check_odin_shapes.py` | various `pathlib.Path` and `write_text` lines | Relative repository outputs such as `ROOT / "data/skyblock_core/..."` | Keep `Path`; invoke with `py -3`; add explicit UTF-8 output encoding | P1 | Host paths are portable, but default text encoding and CRLF can change generated data |
| `tools/import_inventory_buttons.py` | 27-29 | `--config`, `--jar`, `--output` are `pathlib.Path` arguments | `py -3 tools\import_inventory_buttons.py --config C:\... --jar C:\... --output C:\...` | P2 | Portable if paths are quoted and `Path` is retained |
| `tools/import_resourcepacks.py` | 149-152 | `--source`, `--destination`, `--vanilla` are `Path` arguments | `py -3 tools\import_resourcepacks.py --source 'C:\Java\minecraft' --destination 'C:\...\horizon' --vanilla 'C:\...\resources'` | P1 | Do not build these paths by joining strings or change ZIP member separators |
| `tools/import_skysoft_catalog.py` | 12-13 | `sys.argv[1]`, output `... / "data/skyblock_core/item_variants.json"` | `py -3 tools\import_skysoft_catalog.py 'C:\...\Skysoft.jar'`; same `Path` output | P2 | Add argument validation and UTF-8 write in a future patch |
| `tools/*.java` | `tools/TicTacToeOracle.java:2`; Java NIO imports elsewhere | Classpath example uses `:`: `"<skyblocker.jar>:<fastutil.jar>"` | Use `;`: `"<skyblocker.jar>;<fastutil.jar>"`; prefer `java.io.File.pathSeparator` in scripts | P2 | Java classpath separators differ; these are optional reference oracles, not runtime code |
| `src/chat_timestamp.rs` | 48-60 | `libc::time`, `libc::tm`, `libc::localtime_r` | Unix: retain `localtime_r`; Windows: use the Windows `localtime_s` signature behind `#[cfg(windows)]`, or a portable time crate | P0 | `localtime_r` is a POSIX API and is the clearest likely Windows compile blocker |
| `src/lib.rs` | 1292-1325, 1344-1355, 8025-8030 | `ConfigPath::new("skyblock_core/...")` plus `host.data_files()` | Keep the logical forward-slash keys exactly; Horizon maps them to its Windows data root | P0 | Replacing keys with `\` can break the Horizon API; actual Windows data-root mapping is unvalidated |
| `src/economy.rs` | 497-530 | `skyblock_core/market_*.json` through `ConfigPath` | Same logical names; do not construct `%APPDATA%` in mod code | P1 | Direct OS paths would bypass Horizon's instance isolation |
| `src/item_browser.rs` | 204-240 | `skyblock_core/item_list.json` through `ConfigPath` | Same logical name | P1 | Same instance-isolation risk |
| `src/inventory.rs` | 10-28 | `skyblock_core/skysoft_protection.json`, `slot_bindings.json` | Same logical names | P1 | Same instance-isolation risk |
| `src/inventory_buttons.rs` | 160-195 | `ConfigPath` read/write and `include_str!("../data/...")` | Same logical data key; compile-time relative resource paths remain `/` in source | P1 | Loader behavior must be checked on Windows native build |
| `src/dungeon_splits.rs` | 374-406 | `BEST_PATH` through `ConfigPath` | Same logical key | P1 | Verify parent directory creation semantics in Horizon API |
| `src/storage_viewer.rs` | 372-378, 962-967 | ConfigPath plus `include_bytes!("../assets/...")` | Same logical key; compile-time asset paths stay forward-slash source paths | P1 | Missing or case-sensitive asset names can surface differently on Windows |
| `src/skysoft_hud.rs` | 110-125 | `skyblock_core/skysoft_hud.json` plus bundled JSON | Same logical key | P1 | Instance override lookup is unvalidated |
| `src/settings_ui.rs` | 207-209, 294-295, 1149, 1192 | Bundled config and `ConfigPath` read/write | Same logical keys; use Horizon data API | P1 | A manual `%APPDATA%` path would risk writing the wrong instance |
| `src/settings_paint.rs` | 377-379 | `STELLA_SHAPE_ORACLE` passed to `std::fs::read` | `$env:STELLA_SHAPE_ORACLE = 'C:\...\shape-oracle.json'`; `PathBuf`/`fs::read` handles it | P2 | Ignored oracle test is portable only if the path and encoding are valid |
| `src` compile-time resources | many `include_str!` / `include_bytes!` calls | `../data/...`, `../assets/...`, `../tools/...` | Keep source-relative `/`; Cargo resolves them from the manifest on Windows | P1 | A missing tracked asset breaks compilation; not a runtime `%APPDATA%` issue |
| `docs/PORT_MAP.md` | Historical results | Linux launcher paths, tools and `.so` examples | Use the current installation guide for a new reproduction | P2 | Historical validation does not establish Windows support |
| `docs/AUDIT_PREP.md` | Historical audit | Bash geometry runner and scratch build directory | Use `tools/test_geometry.ps1` and `$env:CARGO_TARGET_DIR` for a Windows reproduction | P2 | The audit notes are historical |
| `docs/SKYSOFT_PARITY.md` | Import and test commands | `python3` and Bash continuations | Use `py -3`, quoted `C:\...` paths and PowerShell syntax | P2 | Temporary captures are not install prerequisites |
| `docs/STELLA_UI_PARITY.md` | Oracle command | `cargo test`, `java`, `STELLA_SHAPE_ORACLE` and shell redirection | Use `$env:STELLA_SHAPE_ORACLE`, Java classpath `;` and PowerShell `>` | P2 | The oracle requires external JARs |
| `docs/CLEAR_SCORE_SLIME_FPS.md` | 80-86 | Historical `rustfmt`, `python3 -m json.tool`, `PYTHONPATH=tools` | `py -3 -m json.tool`; `$env:PYTHONPATH = 'tools'`; run only after the source-only status is understood | P2 | These checks did not establish native or Windows support |
| `docs/INVENTORY_VISUALS.md` | 42-44 | Example `python3 tools/import_enchant_palette.py --repo /path/to/...` | `py -3 tools\import_enchant_palette.py --repo 'C:\path\to\...' --skyhanni-jar 'C:\path\to\...\file.jar'` | P2 | The example is a user-supplied path, not a repository dependency |
| `.gitignore` | 1-33 | `/target/`, `/.horizon/`, `*.so`, `*.dll`, `*.log` and local data ignores | Git ignore patterns are portable; `/` means repository root, not a Windows drive root | P2 | Do not add a blanket `*.json` rule: bundled public data is required |

### What was not found

- No direct `%APPDATA%`, home-directory or temporary-directory path is opened
  by the SkyCore `src/` runtime; platform selection is limited to the
  `chat_timestamp.rs` clock API listed above.
- No application runtime code directly opens personal home paths, `/tmp`, `/run`,
  `XDG_*` or `WLR_*`.
- The scanned `data/**/*.json`, `assets/**/*`, `Cargo.lock` and
  `horizon-mod.toml` contain no user-home or absolute Linux filesystem path;
  their slash-separated paths are repository/resource identifiers.
- The 40 `helper` entries in `horizon-mod.toml` are repository-relative and
  should remain slash-separated in TOML.
- Most Python import scripts already use `pathlib.Path`; the audit-era
  hard-coded temporary-directory references have been removed, leaving
  explicit UTF-8 output encoding as the main remaining portability polish.

## Current PowerShell equivalents

### Geometry tests

From the repository root in PowerShell, with Python and Cargo installed:

```powershell
py -3 .\tools\bootstrap_sdk.py
py -3 .\tools\test_geometry.py
# Or, if your PowerShell policy permits running local scripts:
.\tools\test_geometry.ps1
```

The runner reuses the repository SDK prepared by `bootstrap_sdk.py`. If it
is absent, the runner looks for the pinned SDK under `%APPDATA%\horizon-launcher`
(or `HORIZON_LAUNCHER_HOME`). You can also pass the actual
`crates\horizon-mod-api` directory as the first argument. Verify that the
explicit path points to revision `7ec3f5b` before using it. Linux callers can
continue using `bash tools/test_geometry.sh` with the same optional argument.
The geometry runner itself does not fetch the SDK or substitute for `native-build`.

### Python and Java command equivalents

| Linux | PowerShell | Notes |
| --- | --- | --- |
| `python3 script.py ...` | `py -3 script.py ...` or `python script.py ...` | Verify with `py -3 --version`; use the same interpreter for every test |
| `python3 -m unittest discover -s tools` | `py -3 -m unittest discover -s tools` | Helper tests use the platform temp directory; the terminal survival harness still skips non-Linux |
| `bash tools/test_geometry.sh` | `py -3 .\tools\test_geometry.py` | Shared runner; Windows execution still to be verified |
| `cargo test --manifest-path "$repo/Cargo.toml"` | `cargo test --manifest-path (Join-Path $repo 'Cargo.toml')` | Works only after `.horizon\sdk\api` is provisioned |
| `java -cp "a.jar:b.jar" ...` | `java -cp "a.jar;b.jar" ...` | Windows classpath separator is `;` |
| `export NAME=value` | `$env:NAME = 'value'` | PowerShell changes the current process environment |
| `rm -f file` | `Remove-Item -LiteralPath $file -Force` | Never use this for user data without confirmation and backup |
| `mkdir -p dir` | `New-Item -ItemType Directory -Force -Path $dir` | Returns an object; pipe to `Out-Null` for quiet scripts |
| `realpath file` | `(Resolve-Path -LiteralPath $file).Path` | Fails if the target does not exist |
| `cp source destination` | `Copy-Item -LiteralPath $source -Destination $destination -Force` | Preserve the destination check before `-Force` |

## Windows compiler and toolchain requirements

### Required layers

1. **Horizon launcher** at the exact build revision. The native build uses the
   launcher's managed Rust/toolchain and the instance's pinned SDK; it is not
   equivalent to a generic Cargo build.
2. **Git for Windows** with long-path support enabled if the checkout is deep.
3. **Visual Studio Build Tools 2022** with *Desktop development with C++*,
   the MSVC C++ build tools and a Windows 10/11 SDK. This supplies a reliable
   linker and SDK for Cargo-only checks and dependencies that need native
   linking. The Horizon-managed toolchain may also carry its own GNU runtime;
   do not mix toolchains unless the launcher asks for it.
4. **Rustup/Cargo for repository-side checks**, not as a replacement for the
   launcher-managed native build:

   ```powershell
   rustup toolchain install stable-x86_64-pc-windows-msvc
   rustup default stable-x86_64-pc-windows-msvc
   rustup target add x86_64-pc-windows-msvc
   rustc -Vv
   cargo --version
   ```

`rustup target add` proves that the local Cargo toolchain can target MSVC; the
official Horizon command still decides which pinned toolchain and SDK compile
the native mod.

### Common Windows traps

- **Long paths:** keep the checkout near `C:\src\SkyCore`, enable Git long
  paths with `git config --global core.longpaths true`, and avoid nested
  `OneDrive` paths. Horizon may create a compatible ASCII build directory when
  its launcher data path contains spaces or non-ASCII characters, but do not
  rely on that for arbitrary tools.
- **CRLF:** `.gitattributes` pins LF for source files. To inspect your checkout:

  ```powershell
  git ls-files --eol
  ```

  Do not convert Rust, TOML, JSON, shell or Markdown files wholesale during a
  feature change.
- **UTF-8:** Python `read_text()`/`write_text()` currently rely on the platform
  default in several importers. Future patches must pass `encoding="utf-8"`
  and use `newline="\n"` for generated text. PowerShell 5 defaults are not
  safe for UTF-8 JSON; use PowerShell 7 or .NET UTF-8 APIs.
- **Permissions:** POSIX `chmod`, `0o700`, `ln -s` and `killpg` have no direct
  Windows equivalent. Use ACLs, junctions and process jobs only in a dedicated
  implementation.
- **Symlinks:** enabling Developer Mode may allow symlinks, but the geometry
  test should use a directory junction and verify its resolved target.
- **Spaces/non-ASCII:** quote every path. Keep Horizon build data on a local
  drive; if the launcher reports an incompatible path, use its Data folder
  setting or `HORIZON_LAUNCHER_HOME` on an ASCII local path.
- **Executable names:** Linux artifacts commonly end in `.so`; Windows uses
  `.dll` and executables end in `.exe`. Never hard-code the Linux name when
  checking a native build.
- **Firewall:** a Windows headless/client integration test may require an
  explicit Firewall prompt. Do not silently weaken firewall or network profile
  settings.

## Remaining work

1. Provision the pinned SDK on Windows 10/11 x86-64. Run the geometry
   runner and official launcher build there, then verify the native library,
   mixin loading, the F8 panel, settings persistence and native TLS.
2. Exercise Windows native builds with long checkout paths, a moved launcher
   data folder and a Windows account without Developer Mode. The CI path test
   already covers staging with special characters and checks that cleanup
   preserves the SDK.
3. Keep explicit UTF-8 I/O in importers. Leave resource
   identifiers, ZIP member names, Cargo manifest keys and Horizon `ConfigPath`
   entries slash-separated. For new Rust OS file arguments, compose `PathBuf`
   with `join`; use `var_os` for an externally supplied path rather than
   forcing UTF-8.
4. Keep survival graphics coverage Linux-only until a Windows display,
   clipboard and process adapter can be tested. Record Windows evidence
   separately in `PORT_MAP.md` before claiming support.

## Validation boundary

The refreshed branch passed 306 tests (2 ignored), geometry, and the Linux
x86-64 native build. See [`OPTIMIZATION_TRACKER.md`](OPTIMIZATION_TRACKER.md)
for the validation record. For Windows source checks, use the result of the
Windows job on the commit being installed. Windows native and macOS runtime
validation have not been performed.
