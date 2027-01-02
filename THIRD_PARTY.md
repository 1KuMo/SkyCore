# Third-party components and data

SkyCore's original Rust code is GPL-3.0-only. The items below are independent
upstream components, adaptations, or data sources and retain their own terms.
This document records attribution boundaries; it does not relicense upstream
work or grant rights to Minecraft, Hypixel, or downloaded game assets.

## Code and runtime

| Component | Use | License / attribution |
| --- | --- | --- |
| [Horizon](https://github.com/horizon-rust/horizon) | Native engine, mod API, pinned SDK | Follow Horizon's repository license and notices. SkyCore targets commit [`7ec3f5b46c2cd06bff377e8080bffef3e7edff19`](https://github.com/horizon-rust/horizon/commit/7ec3f5b46c2cd06bff377e8080bffef3e7edff19). Horizon is not bundled here. |
| Horizon dragons | `src/mixins/remote_dragon_geometry.rs` and `src/mixins/remote_dragons.rs` adapt the pinned SDK’s dragon renderer, part layout and remote animation for simultaneous dragons | LGPL-3.0-or-later; see [Horizon’s license](https://github.com/horizon-rust/horizon/blob/7ec3f5b46c2cd06bff377e8080bffef3e7edff19/LICENSE) and the bundled [LGPL text](licenses/skyblocker/LICENSE). |
| [Odin](https://github.com/odtheking/Odin) | Dungeon room, terminal, device and inventory behavior references, Tick Timers, Blood Camp and Teleport Maze | BSD-3-Clause; see [licenses/odin/NOTICE.md](licenses/odin/NOTICE.md) and the upstream [license](https://github.com/odtheking/Odin/blob/main/LICENSE). |
| [Skyblocker](https://github.com/SkyblockerMod/Skyblocker) | Room, puzzle and waypoint behavior references, live dungeon score, Leap and Croesus adaptations, Minimal Tab HUD reference, and selected data | LGPL-3.0-or-later; see [licenses/skyblocker/NOTICE.md](licenses/skyblocker/NOTICE.md) and the upstream repository. |
| [Custom Scoreboard](https://github.com/meowdding/CustomScoreboard/tree/c14e40ad5bca73ca8c845f161fba0451d604bc5e) / [EntityCrosshair](https://github.com/TomekoYT/EntityCrosshair) | Custom Scoreboard 1.14.2 sidebar layout (including Olympus TextWidget sizing), field formatting and event rules (`elements/`, `events/`), and crosshair rendering reference from the active Prism preset | Independent Rust implementations. The 15×15 pixel design is the user's drawing; no third-party textures, shaders, configuration files or JARs are bundled. |
| [Dungeon Run Tracker](https://github.com/Vyriv/drt/tree/a2720b44871ce3fb880f39683936d557c11479b0) | 1.2.2 completion and reward chat rules, chest menu conventions, `DrtScreen`/`MainWindowLayout` GUI geometry and default palette, `OverlayLayouts`, and Fancy Reward Menu (`src/drt*.rs`) | MIT upstream; [Vyriv's license](licenses/drt/LICENSE). Native Rust adaptation using SkyCore's market and Horizon UI. |
| [SkyBlockAPI 4.3.9](https://github.com/SkyblockAPI/SkyblockAPI/tree/4.3.9) | SkyBlock calendar epoch and units, and a reference for which received fields supply Custom Scoreboard | Behavioral reference; the dependency and its JAR are not bundled. |
| [Skysoft](https://github.com/1KuMo/Skysoft) | Item List, protection, valuation, chat, HUD, pet and GUI head scaling adaptations | The 0.1.33 adaptations retain LGPL-3.0-only and the separately applicable LGPL-2.1-only notices. See [licenses/skysoft/NOTICE.md](licenses/skysoft/NOTICE.md). No JAR is bundled. |
| [NoammAddons](https://github.com/Noamm9/NoammAddons) | Puzzle layouts and class-ability references; passive Quiz, Draft failure messages, score formula and alerts | GPL-3.0 for the Quiz, Draft and score adaptations; see [licenses/noamm/NOTICE.md](licenses/noamm/NOTICE.md). NoammAddons is not a runtime dependency. |
| [Detexturify](https://modrinth.com/mod/detexturify) | Item model/head restoration behavior and item metadata snapshot | BSD-3-Clause; Detexturify 0.1.6+26.2 by Starred. The data snapshot comes from <https://data.starred.foo/items.json>; see `docs/DETEXTURIFY.md`. |
| [Stella](https://github.com/Eclipse-5214/stella) | Route/waypoint references, 1.0.7 F8 UI and optional 1.0.8 score calculation | LGPL-3.0-or-later; see [licenses/stella/NOTICE.md](licenses/stella/NOTICE.md). |
| [SkyHanni](https://github.com/SkyHanniStudios/SkyHanni) | 9.8.0 enchantment tiers/chroma curve and class-based Party Finder highlights; 9.10.0 Croesus tracker, used-Kismet marker and equipped loadout background | MPL-2.0 for identified Rust adaptations; the separate public enchant-threshold dataset is MIT. See [licenses/skyhanni/NOTICE.md](licenses/skyhanni/NOTICE.md). |
| [networth-calculator](https://github.com/AzureAaron/networth-calculator) | Item valuation concepts and application-value data | Apache-2.0; see the upstream [license](https://github.com/AzureAaron/networth-calculator/blob/master/LICENSE). |
| [Enhanced Storage](https://github.com/kdgaming0/Enhanced-Storage) | Unmodified 2.0.0 GUI sprites and reference for the combined overlay's live slots (`LiveSlotPlacer`, `StorageContainerScreen`) | GPL-3.0-only; see [licenses/enhanced_storage/README.md](licenses/enhanced_storage/README.md) and the bundled license text. |
| [SkyBlockPv](https://github.com/meowdding/skyblock-pv) | Unmodified NEU GUI sprites from 1.10.1 and a layout reference for `/pv` | The imported sprites retain CC BY 4.0; see [licenses/skyblockpv/NOTICE.md](licenses/skyblockpv/NOTICE.md). |

These are references and adaptations, not copied JARs. Any substantially
derived or separately distributed component must continue to carry the
applicable upstream notice and license.

The item crash-detail cache wraps Horizon's pinned
`game/interface/item_draw.rs::item_crash_details` contract: its three report
keys and full component Debug text are preserved, with a bounded cache for
unchanged component Arcs. The cache implementation is original SkyCore code;
no Horizon source workspace or binary is bundled. See
[the performance notes](docs/INVENTORY_PERFORMANCE.md).

## Bundled data

The JSON files under `data/skyblock_core/` are not all original code:

- dungeon room, waypoint, puzzle, and route data retain the provenance
  documented in `docs/PORT_MAP.md`;
- item and recipe metadata comes from public SkyBlock data projects, including
  [SkyblockAPI/Repo](https://github.com/SkyblockAPI/Repo), and remains subject
  to its upstream terms and attribution requirements;
- `item_variants.json` is generated only from permitted non-Mojang metadata by
  `tools/import_skysoft_catalog.py`; it does not include textures, classes,
  JARs, or Minecraft assets;
- `detexturify-items.json` is a 2026-12-18 snapshot of
  <https://data.starred.foo/items.json> (5,012 entries): SkyBlock item IDs,
  restored model IDs and optional head profile properties. It contains no
  Mojang assets and is not account data;
- `skysoft_protection.json` and `slot_bindings.json` in this repository are
  neutral defaults, not a user's profile or protected-item list.
- `enchant_palette.tsv` extracts only public names, IDs and good/max thresholds
  from SkyHanni Repo's `Enchants.json` (155 records), with its MIT notice and
  source digest. No player/profile cache is imported.
- `skysoft_pet_constants.json` and `skysoft_pet_visuals.json` contain public
  pet level tables and model descriptions extracted from Skysoft 0.1.33.
  Model head properties are public resource metadata, not player account data.
  No downloaded skin images or profile-storage files are bundled.
- `pv_pet_reference.json` contains MIT SkyBlockPv pet level data from
  meowdding-repo and public item/lore data from SkyblockAPI/Repo (NEU).
  See [the pet data attribution](licenses/skyblockpv/NOTICE.md#pet-reference-data).
- `pv_neu_reference.json`, `pv_skill_trees.json`, and `pv_bestiary.json`
  transform public reference tables from the same repositories. See
  [the UI data attribution](licenses/skyblockpv/NOTICE.md#other-reference-data).
- The four `stella_*.png` UI resources are a Montserrat font atlas and three
  rasterized Stella SVG icons, not screenshots or Minecraft assets. Montserrat
  is SIL OFL-1.1; Stella's icons retain the upstream LGPL notice. Exact source,
  copyright and license texts are in `licenses/stella/`.

Before redistributing a changed dataset, check the current upstream license and
update this file. Do not assume that the repository's GPL applies to a
third-party dataset merely because the JSON is committed here.

## External services and game materials

Lava to Water selects water sprites already loaded by Horizon from the user's
active resource packs (including Defrosted, if installed). No Defrosted or
Minecraft images, pack archives, or private migration manifests are copied or
redistributed. The native mixins target the pinned Horizon renderer contracts.

The masks, Party Finder, Wither Dragons and Terracotta Timer adaptations
additionally reference Odin Fabric 0.3.6;
see [the BSD license and notice](licenses/odin/NOTICE.md). The selected Noamm
1.3.7-legit Party Helper/Auto Requeue adaptations retain their CC0 provenance
in [licenses/noamm/NOTICE.md](licenses/noamm/NOTICE.md). SkySoft inventory
buttons and public icon models are covered by its existing LGPL notices.
No personal account head name is published in the example button preset.

The inventory-interactive Party Display references SkySoft 0.1.33
`PartyDisplayHud.kt`; the roster parser and Etherwarp preview also reference
NoammAddons' `PartyUtils`, `Etherwarp` and `EtherwarpHelper`. The Gyrokinetic Wand
overlay references Odin Fabric 0.3.6 `GyroWand` and its targeting traversal;
see the same Noamm and Odin notices for the respective provenance.

Party Finder uses public name lookup at `api.minecraftservices.com` and public
Hypixel profile responses at `api.odtheking.com`, without a personal API key.
Fetched profiles are not written to disk or bundled in the repository.

The Profile Viewer uses official Mojang name and skin resolution and Hypixel's public
skill and collection definitions; it requests the profile by UUID through the documented
[SkyProgression API](https://github.com/tianiste/SkyProgression-API). It sends
no account credentials and keeps only a short in-memory cache. No Java code
or authentication flow from SkyBlockPv is bundled. The viewer also links to
SkyCrypt.

SkyCore can query public market/catalogue endpoints described in
[`docs/INSTALLATION.md`](docs/INSTALLATION.md) and `src/economy.rs`. Their
responses are external, mutable data and are not vendored or guaranteed by
this project. Service names and logos belong to their respective owners.

Minecraft, Mojang, Microsoft, Hypixel, and all game assets are external
properties. SkyCore does not include a Minecraft client, resource pack,
account data, server data, or proprietary JAR.

Ender Chest/backpack snapshots are instance-local private data, not bundled
assets. The viewer adapts Skyblocker's `BackpackPreview`; native tooltip panning
adapts Skysoft's `TooltipPanSession` / `TooltipPanFrame`. Their existing notices
and licenses remain applicable. See [inventory scope and limits](docs/INVENTORY_VISUALS.md).

## Notice handling

When adding an upstream port or generated data:

1. identify the exact upstream project, commit/release, and source path;
2. record its license and required notice here;
3. keep modifications separable and avoid copying unnecessary assets;
4. run `python3 tools/check_repo.py` and review the complete diff.
