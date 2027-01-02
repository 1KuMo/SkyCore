# SkyCore ૮₍ ´˶• ᴥ •˶` ₎ა

**A personal Hypixel SkyBlock toolkit, written in Rust for [Horizon](https://github.com/horizon-rust/horizon).**

Dungeon overlays, puzzle and terminal helpers, inventory tools, and market information — without rebuilding a Java modpack.

> **Experimental, source-first project.** SkyCore is a **native Horizon mod**, not a Fabric/Forge mod or a `.jar`. Some features have only been tested against local fixtures, not exhaustively on Hypixel. Read the [feature status](docs/PORT_MAP.md), the [installation guide](docs/INSTALL.md), the [validation tracker](docs/OPTIMIZATION_TRACKER.md) and [limitations](#limitations--safety) before using it.

## Why this exists

My PC is not particularly powerful, and a large SkyBlock Java modpack can feel heavy. Horizon's Rust implementation of Minecraft felt dramatically more responsive on my setup: a substantial performance improvement, smoother interactions, and much less friction while playing. SkyCore brings the SkyBlock helpers I use into that environment.

That is a personal experience, **not a benchmark or a guaranteed FPS multiplier**. Your hardware, settings, resource packs, and scene will affect the result. The Minecraft engine and its performance work belong to [Horizon and its contributors](https://github.com/horizon-rust/horizon); SkyCore is the companion mod, not the engine.

## Features

| Area | Included |
| --- | --- |
| Dungeon navigation | Received-map HUD, room detection, secret waypoints, door and starred-mob highlights |
| Dungeon puzzles | Blaze, Three Weirdos, Quiz, Boulder, Creeper Beams, Ice Fill, Water Board, Tic-Tac-Toe and Odin's packet-based Teleport Maze helper |
| Dungeon assistance | Blood Camp markers and timer, Mage Beam particle restoration, manual class-ability trigger, M4 Thorn Mob Counter (25-ring F4 with Include F4) and F6/M6 Terracotta Timer |
| F7/M7 terminals | Starts With, Select All Colors, Numbers, Panes, Rubix and Melody, with an optional Odin-style GUI; Custom Terminal Interface supports Maximum custom terminals and a 1–3× zoom factor, with hitboxes derived from the same grid as the drawing |
| F7/M7 devices | Simon Says, Arrow Align and Arrows Device / I4 |
| Run information | Dungeon splits, live score and alerts, Odin tick timers (Goldor and Storm PY on by default), Thorn counter, F6/M6 Terracotta timers and simultaneous M7 dragon overlays |
| Inventory | Local Item List with search, Info / Recipes / Uses, favorites, slot protection and bindings |
| Inventory usability | Scrollable text tooltips, enchantment tier/chroma colors, cached Ender Chest/backpack hover previews and manual BIN-price clipboard suggestions |
| Spirit Leap | Skyblocker-style map and class menu with manual head/keyboard selection, plus class labels on the native menu when needed |
| Dungeon map and doors | Room names and secret counts anchored to the room on the map; Blood Rush door outlines for the current room |
| Custom Scoreboard | Custom Scoreboard 1.14.2 Prism sidebar layout, with island events, dungeon progress, currency, quiver, in-game time and mayor information |
| Economy | Dungeon-chest and Croesus profit, Lowest BIN / estimated item value, selectable Bazaar price lines |
| Croesus runs | Green/yellow/red opening states and a green used-Kismet checkmark |
| Dungeon Run Tracker | F8 category and `/drt` for local Catacombs and Kuudra history, loot, profit and a movable session HUD |
| Visual filtering | Configurable particles, lightning bolts and sky flashes, fire overlay, falling-block models and Detexturify item models |
| F8 interface | Movable Stella-style category panels, live settings, HUD dragging, resizing and snapping |
| Party Finder | Top-right join and listing summary, class highlights, and missing classes in tooltips |
| Party Display | SkySoft-style centered faces and member names; open an inventory for **Leave**, **Disband**, **Promote to Leader** and **Kick** |
| Party chat | Noamm shortcuts for Catacombs, Master Mode, Kuudra, warp, party management and server metrics |
| Ability previews | Filled blue/red Etherwarp target block and Odin-style Gyrokinetic Wand range cylinder, configurable in F8 → Visuals |
| Profile Viewer | `/pv [username]` opens the NEU-themed viewer with clickable profiles and tabs, without a personal API key |
| SkySoft HUD | Hotbar, armor, resource bars, movable HP text, server metrics and local clock, steady hearts and experimental pet rendering |
| Chat | Ctrl+F search, 10,000-message session history by default, duplicate compaction, timestamps, copy, animations and channel tabs |
| Experimental, pending live validation | Absorption HUD mirror, live Skyblocker score, Leap overlay, uncapped menus, Slime pivot fix, completed-arrow guard, Odin mask HUD, inventory-button editor, Party Finder stats, selected Noamm party/requeue actions |

These are ports/adaptations of selected behaviors, **not complete replacements for every feature of the original mods**. Terminal hints work on the real server slots; an optional Odin-style GUI and scale override are visual only, and a click is sent only for an explicit manual gesture. Sources and credits: [THIRD_PARTY.md](THIRD_PARTY.md).

## Compatibility

SkyCore targets native Horizon **26.3** on `main`. It does not need a lava patch
or a forced server protocol. The previous Horizon 26.4.1 version is available
on [`archive/horizon-26.4.1`](https://github.com/1KuMo/SkyCore/tree/archive/horizon-26.4.1).

| Component | Pinned / tested |
| --- | --- |
| Minecraft | **26.3** |
| Horizon engine / SDK | [`7ec3f5b46c2cd06bff377e8080bffef3e7edff19`](https://github.com/horizon-rust/horizon/commit/7ec3f5b46c2cd06bff377e8080bffef3e7edff19) |
| Native internals catalog | `e59da9094f0c2fdda6c627fe9eff22dec6a906f0` |
| Development Rust | **1.99.1**, matching the tested native toolchain |
| Runtime platform tested | Linux x86-64 |
| Windows | Not validated; see [Windows portability](docs/WINDOWS_PORTABILITY.md) |

The exact pins live in [`horizon-mod.toml`](horizon-mod.toml) and [`rust-toolchain.toml`](rust-toolchain.toml). **Do not assume that another Nightly, SDK, platform, or Java mod loader is compatible.** Windows and macOS have not been validated for SkyCore; Windows steps in [`INSTALL.md`](docs/INSTALL.md) are experimental.

## Installation

You need a legitimate Minecraft: Java Edition account, the **Horizon launcher**, and a compatible native build environment. SkyCore does not include Minecraft, account credentials, an engine binary, or a precompiled mod.

### 1. Prepare Horizon

Install the launcher from [Horizon](https://github.com/horizon-rust/horizon), sign in, and prepare its Minecraft resources using its normal setup.

Check that **Nightly 2026-12-13 · 7ec3f5b** is installed:

```bash
horizon-launcher versions --installed
```

Use your existing Horizon instance, or create one if needed. If the launcher
no longer lists the pinned SDK for native builds, see the
[local 26.3 build procedure](docs/INSTALL.md#when-the-launcher-no-longer-lists-the-263-sdk).
`nightly` is a moving alias and does not reliably install this old revision.

### 2. Get the project

```bash
git clone --branch horizon-26.3 https://github.com/1KuMo/SkyCore.git
cd SkyCore
```

For a reproducible update or bug report, record `git rev-parse HEAD`. All mod source and required bundled datasets are in the repository; the old Java mods are not runtime dependencies.

### 3. Build the native mod

On Debian/Ubuntu, the mod's HTTPS dependency needs OpenSSL development files and a compiler/linker:

```bash
sudo apt-get install build-essential pkg-config libssl-dev python3 git
```

Python **3.11+** is required for the helper scripts. Install Horizon's own native Rust toolchain, then explicitly grant native-code trust:

```bash
horizon-launcher rust install
horizon-launcher prepare --version nightly-2026-12-13-7ec3f5b
horizon-launcher instance version skyblock nightly-2026-12-13-7ec3f5b
python3 tools/build_native.py --instance skyblock --trust-native-code
```

If the launcher is not on your `PATH`, add `--launcher /path/to/horizon-launcher`. The build wrapper uses the official `native-build` pipeline. It does **not** substitute a plain `cargo build`.

> Native code runs with your user permissions. Review the project before granting trust. Building selects a native version for the named instance.

### 4. Launch the built version

Use the **exact native version printed by your build**, for example:

```bash
horizon-launcher play --instance skyblock --version native-7ec3f5b-YOUR_BUILD_ID
```

`YOUR_BUILD_ID` is a placeholder, not a downloadable release. Starting the base Nightly instead will not load the compiled mod.

See the [installation and troubleshooting guide](docs/INSTALL.md) for Linux and Windows prerequisites, SDK problems, configuration, updates and uninstalling. For agent-assisted verification use [`docs/AGENT_SETUP.md`](docs/AGENT_SETUP.md); [`docs/INSTALLATION.md`](docs/INSTALLATION.md) is the quick reference.

## Configuration & controls

Defaults are in [`data/skyblock_core/config.json`](data/skyblock_core/config.json). The internal mod ID remains **`skyblock_core`** so existing instance data remains compatible.

For personal settings, use the instance override:

```text
<instance-game-directory>/horizon-mod-data/skyblock_core/skyblock_core/config.json
```

Copy the bundled configuration there and change the switches you need. Restart the game after editing it. Keep personal profiles, item UUIDs and bindings **out of the source tree**.

Common default controls:

| Context | Control |
| --- | --- |
| Waypoints | `U` toggles visibility |
| Settings | `F8` opens categories; drag category headers to move and save panels; `Shift` + mouse wheel scrolls unplaced categories horizontally |
| Chat | `Ctrl+F` in open chat filters retained messages; `Ctrl+F` or `Enter` restores the draft |
| Zoom | Hold Left Ctrl; factor and enable switch in F8 → HUD & Layout → Zoom |
| HUD placement | Open an element's **Move / Resize**, drag to move, wheel to resize, `S` to toggle snapping |
| Item List | `Tab` focuses search; right-click clears it |
| Item details | Click an item or press `I` while hovering |
| Favorites | `A` over an Item List entry |
| Item List visibility | Numpad decimal |
| Local detail viewer | `Esc` returns without clicking the server menu |
| Inventory | `L` slot lock / `O` slot-binding interaction |
| Class ability | `V` sends one manual class-ability request during an active dungeon run |
| Terminal click | Drop or hotbar key while hovering a suggested slot; one manual click per press |
| Arrow Align (F7/M7) | Hold your Sneak key and right-click to turn a protected arrow manually, even on a solved board |

Key behavior is context-sensitive. Item List editing consumes typing before inventory shortcuts. Public defaults contain **no protected item UUIDs or preconfigured personal slot bindings**.

`/pv` opens your profile, and `/pv [username]` looks up another player. The
viewer uses SkyProgression for public profile data and does not require a key.
Choose profiles in the lower-left dropdown or with the arrow keys. Click the
item icons to change tabs, or use the lower-right search box to look up another
player. A SkyCrypt link is also posted in local chat.

The **F8 → Chat & Profiles** panel controls `/pv`, chat search, session history
(100–16,384 messages), and the chat enhancements. `/pv` shows public Magical
Power, Catacombs completions by floor, and the same upright enchantment colors
as your own SkyBlock tooltips. The roster is under **F8 → Party & Masks →
SkySoft Party Display**. While an inventory is open, click a member for
**Promote to Leader** or **Kick**. Party actions have explicit **Cancel** and
**Confirm** buttons.

**F8 → Party & Masks → Party Chat Shortcuts** has individual switches for
`!f7`, `!m7`, `!t5`, `!w`, `!inv`, `!k`, `!pt`, `!ai` and metrics.
**Allow Member Management Commands** is on by default and accepts requests
from the confirmed party roster when your local party role permits the action.
Existing saved preferences are preserved. The **Odin Party Finder** section
controls the top-right Helper HUD.
To reposition either panel, use **Move Party HUD** under **SkySoft Party
Display** or **Move Finder HUD** under **Odin Party Finder**, then drag its
preview. The positions are saved separately.

The Odin terminal's **Normal Scale** is temporary and independent of Minecraft's
GUI scale. **Custom Terminal Interface** hides inventory shortcut buttons until
the terminal closes.

Toggle or move the FPS, ping, TPS and local clock blocks under **F8 →
HUD & Layout → SkySoft Server Info / SkySoft Local Clock**.

Under **F8 → Boss Overlays**, every Odin tick timer has its own switch and
**Move / Resize** button. Goldor Tick (60-tick cycle) and Storm PY (70 ticks)
are on by default. Goldor starts at “Who dares trespass into my domain?”.
**Goldor Tick → Advance Cue (ticks)** moves the cue earlier, including the
first cycle. The default of 3 gives the first cue after 57 server tick
signals; `0` keeps the nominal 60-tick timing. A barrier hit can resync later
cycles. Mask procs do not resync the timer.

**F8 → Dungeons → Devices → Block Completed Arrows** prevents extra turns
on the Arrow Align board. Sneaking lets each manual right-click through.
To leave a solved arrow one turn short, make seven manual turns; the
Arrow Align solver shows one turn remaining when the server rotation arrives.

**F8 → Dungeons → Puzzle Solvers → Draft Reminder** shows a clickable
Architect’s First Draft reminder in every chat tab after a supported puzzle
failure. Clicking it sends `/gfs ARCHITECT_FIRST_DRAFT 1` to withdraw a Draft
from the Dungeon Sack.

SkySoft settings also use `skyblock_core/skysoft_hud.json`. The experimental
HUD and pet are enabled in the bundled preset. Existing instance overrides
remain authoritative. HP text can be moved separately under **F8 → SkySoft
Resources → HP Text**. Duplicate server HP/defense/mana/vitality text is hidden
only while its SkySoft replacement is ready; useful action-bar messages remain.
See [the port status](docs/SKYSOFT_PARITY.md) for known limits.

## Limitations & safety

- The absorption/inventory batch passes Rust tests and is included in the final
  Linux native build `native-7ec3f5b-09d775d9229e`, but live graphical validation
  is still pending. Storage previews are **last seen** copies of manually
  opened pages; BIN clipboard amounts are suggestions only. See
  [scope and remaining limits](docs/INVENTORY_VISUALS.md).

- The masks/buttons/party, score/Leap/Slime/FPS and boss/terminal HUD additions
  are compiled in the native build but have **not passed live graphical or
  Hypixel validation**. Windows remains unvalidated. See
  [current scope and remaining gaps](docs/PARTY_MASKS_BUTTONS.md),
  [score/Slime/FPS details](docs/CLEAR_SCORE_SLIME_FPS.md) and
  [Windows portability](docs/WINDOWS_PORTABILITY.md).
- Party actions can send `/p list`, reinvitations and automatic requeue commands when enabled. Kick, warp and other management actions can be requested with explicit chat shortcuts; the Party Finder does not kick on its own.

- **Use at your own risk on Hypixel.** Visual assistance is not a promise of server approval or protection against bans. Check the current server rules.
- Solvers do not automatically click terminals, move your character, aim or shoot. Protection features can block unsafe actions; explicit manual Leap selection can send the requested menu click.
- A missing or ambiguous observation should result in no suggestion, not an invented answer. Device sequence hints may remain unavailable if you join halfway through a phase.
- Market prices need public HTTPS services. No API key is required. Failed refreshes preserve cached data; estimates can be stale or explicitly partial. They are not financial guarantees.
- Legacy attributes/prestige and some upgrade valuation cases are not fully covered. A unit-test pass is not equivalent to a successful Hypixel run.
- No historical graphs, auction purchasing, automatic terminal clicking, or Java-mod compatibility layer is included. The optional Odin-style terminal GUI and class-ability trigger remain manual and visual-first.

## Development

```bash
# Fetch the exact source SDK into the ignored .horizon/ directory.
python3 tools/bootstrap_sdk.py

cargo fmt --check
cargo test --locked
bash tools/test_geometry.sh
python3 tools/check_repo.py
git diff --check
```

These tests do not start Minecraft or need an account. A native build is a **separate required validation** for runtime changes.

- [Installation guide](docs/INSTALL.md)
- [Agent setup and verification prompt](docs/AGENT_SETUP.md)
- [Windows portability audit](docs/WINDOWS_PORTABILITY.md)
- [Publication checklist](docs/GITHUB_CHECKLIST.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Optimization and validation tracker](docs/OPTIMIZATION_TRACKER.md)
- [Developer guide](docs/DEVELOPMENT.md)
- [Contributor guide](CONTRIBUTING.md)
- [Instructions for future agents](AGENTS.md)
- [Feature status and known limits](docs/PORT_MAP.md)
- [Licenses and upstream acknowledgements](THIRD_PARTY.md)
- [Report a bug](https://github.com/1KuMo/SkyCore/issues/new/choose)

## License & credits

SkyCore's code is distributed under **[GPL-3.0-only](LICENSE)**. Third-party components and datasets retain their own licenses; **not every bundled dataset is GPL or suitable for commercial redistribution**. See [THIRD_PARTY.md](THIRD_PARTY.md), especially the item metadata attribution.

Thank you to Horizon, Odin, Skyblocker, Skysoft, NoammAddons, Stella, SkyHanni, AzureAaron's networth-calculator, and the community-maintained data projects that make these helpers possible. SkyCore is an independent personal project, not an official release of any of them, Mojang, Microsoft or Hypixel.

> **Note:** I used AI to help develop SkyCore and organize this documentation. Much of the code was built through an iterative, AI-assisted workflow, so it should be treated as experimental rather than production-grade. This is a personal convenience project, shaped around my own setup and the goal of enjoying SkyBlock on a modest PC, and shared in the hope that it may be useful to others. Contributions, careful testing, and constructive feedback are warmly welcomed!

```text
 /\_/\  
( o.o ) 
 > ^ <  
           ____  __    __   ____
          (_  _)/  \  / _\ (    \
            )( (  O )/    \ ) D (
           (__) \__/ \_/\_/(____/
```
