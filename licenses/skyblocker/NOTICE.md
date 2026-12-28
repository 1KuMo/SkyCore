# Skyblocker live dungeon score

## Minimal Tab HUD reference

The Tab view in `src/prism_hud.rs` refers to **6.12.0-beta.3+26.2**
`TabHud`, `PlayerListManager`, `CenteredWidgetPositioner`, and the
`Dungeon*Widget` classes. It builds cards from the received player list and
footer through Horizon, including the dungeon-specific row positions. The
91% scale, centered Minimal styling, item icons and vanilla-Tab default
follow the active preset. It does not import profile caches, Java assets,
custom widget configuration screens or other Skyblocker HUD layers.

## Dungeon reward chests

`src/chest_profit.rs` adapts `de.hysky.skyblocker.skyblock.ChestValue` and
`de.hysky.skyblocker.skyblock.dungeon.CroesusProfit` from
**6.12.0-beta.3+26.2** under LGPL-3.0-or-later. This covers the Catacombs
chest header, Croesus tooltip and profitable-slot colors, with the original
essence and Kismet switches. SkyCore uses its own public price cache, marks
stale prices incomplete and requires a known cost to recommend a chest.
`src/croesus_runs.rs` also references `CroesusHelper` for the gray and red
run states. SkyCore paints these below the head models.

`src/command_completion.rs` references 6.12.0-beta.3 `AuctionBazaarAutocomplete`
and `SearchOverManager` for the item command aliases and Bazaar/auction
separation. It uses SkyCore’s existing market sources and Horizon chat completion.

## Ender Chest/backpack previews and Croesus lore

`src/storage_pages.rs` and `src/storage_viewer.rs` adapt
`de.hysky.skyblocker.skyblock.item.tooltip.BackpackPreview` from
**6.12.0-beta.2+26.2**, under LGPL-3.0-or-later. Native differences: instance-data
SNBT cache, verified account/profile scope (world-only memory when unknown),
bounded page decoding, a labelled native grid, and no combined Storage Overlay
or automatic page navigation. No storage contents are bundled.
`CroesusHelper` corroborates the received claim-state strings; SkyCore's
green/yellow/red palette is explicitly requested, not its gray/red defaults.
See [inventory notes](../../docs/INVENTORY_VISUALS.md).

## Spirit Leap overlay and map

`src/leap_ui.rs` and the Leap-specific additions to `map_style.rs` adapt
`LeapOverlay`, `MapWidget`, `PlayerButton` and `DungeonMap.extractPlayerHeads`
from the same Skyblocker version. `assets/skyblock_core/textures/gui/` contains
two verbatim Skyblocker GUI sprites, not Minecraft textures:

- `leap_button.png`, source `textures/gui/sprites/button/button.png`,
  SHA-256 `153bae925e6b6181020b340778b523bd75334fcb67887bf65e79dd6843e63272`;
- `leap_button_highlighted.png`, source
  `textures/gui/sprites/button/button_highlighted.png`,
  SHA-256 `1af8d79ddc853499808ae41b5290de5465c00beecc11f28887b689a6719f093d`.

The original metadata specifies a 130×20 nine-slice with two-pixel borders.
The native renderer uses those slices, 130×50 scaled buttons, an unscaled
8-pixel grid gap, a 128×128 scaled map, and an unscaled 32-pixel map/grid gap.
Faces use loaded skin textures only; no skin images are bundled.

Native changes preserve the requested fixed class positions and reject
dead/offline/ambiguous targets. At the user's request, map hit tests use an
eight-pixel radius instead of the reference's four-pixel radius; a click is
bound to the displayed name, server slot, menu and world,
then revalidated before sending one manual menu click. No party announcement.
An incomplete roster without a calibrated entity position is not guessed.
Pixel-level native graphical comparison remains pending.

## Dungeon score provenance

`src/dungeon_score.rs` adapts `DungeonScore` and `DungeonScoreHUD` from
Skyblocker **6.12.0-beta.2+26.2**, under **LGPL-3.0-or-later**, as declared by
the installed reference's `fabric.mod.json`. Its license is retained here.

Upstream: https://github.com/SkyblockerMod/Skyblocker

Initial adaptation (the live formula has since been replaced by the two modes
documented in [`docs/SCORE_AND_ARROW_GUARD.md`](../../docs/SCORE_AND_ARROW_GUARD.md)):

- floor-specific secret percentages and time allowances;
- completed-room projection from received clear percentage;
- skill, exploration, time, crypt, Mimic, Paul, Prince and Bat components;
- puzzle/death penalties, legendary Spirit first-death adjustment;
- Watcher completion delay of 110 ticks / 5.5 seconds;
- entrance rounding of each component separately;
- three-digit score, D/C/B/A/S/S+ thresholds, exact number colors,
  gray rank and bold score at S+.

Native modifications: label-based tab parsing instead of fixed tab indices,
sidebar snapshots captured on the client tick and flattened regex parsing of
colored/spaced labels (including `Time Elapsed` clock recovery only with
progress fields present), bounded public HTTPS requests on a background worker, epoch-scoped responses,
missing-input placeholders, compact background-free rendering, optional
second crypt-count line, and suppression of the old combined dungeon panel.
No automatic party score/crypt/Mimic announcements are sent. The Java SecretSync
integration is not ported. First-death and mayor lookups default to no bonus
while unavailable, as in the reference, so API failure can underestimate score.
No raw fetched profiles or account data are persisted.

The arrow guard is a separate native feature using the existing Odin layout
reference in `devices.rs`, not a Skyblocker interaction implementation.

No reference JAR, decompiled source, Minecraft source or textures are bundled.
Compilation and native graphical validation for these changes remain deferred.

## Additional usability changes

The fixed-role Spirit Leap adaptation now assigns extra same-class teammates
to unused role positions using the remembered roster. It enlarges Leap-map
faces/hit areas and binds keyboard selection to the rendered target intent.
These requested departures do not claim pixel parity with Skyblocker.
