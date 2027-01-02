# Odin HUD and party-stat adaptations

`src/mask_hud.rs` and associated snapshot/clock/render integration adapt
Odin 0.3.6 `InvincibilityTimer`, `InvincibilityType` and its HUD callback:
exact proc messages, 60/60/80 active ticks, lore-derived Bonzo cooldown,
server-tick countdown, the three public head texture identifiers, equipped
mask stripe and ready/active/cooldown colors.

User-requested deviation: Phoenix's orange invulnerability display is shortened
from the reference's 80 ticks to 60 ticks (4 → 3 seconds). Its total reuse
cooldown stays 60 seconds from activation; Spirit and Bonzo are unchanged.

`src/party_finder.rs` adapts `BetterPartyFinder`, `RequestUtils`,
`CataCommandKt`, `HypixelData` public-profile item/stat calculations and
`ItemRarity`. `public_item_data.rs` implements bounded public API item-NBT
decoding. No Java bytecode, Minecraft code/assets, profile-storage files,
account credentials, downloaded skin images or personal player data is bundled.

Reference: the locally installed Odin 0.3.6 JAR. Upstream project:
https://github.com/odtheking/OdinFabric, BSD-3-Clause, odtheking and contributors.
The upstream license is retained here.

`src/dragons.rs` adapts `WitherDragons`, `WitherDragonsEnum` and `DragonCheck`
from tag `0.3.6`, commit `833e0533ef9c47529b790612627a65618ebd5a58`.
It uses the original statue geometry, particle signature, health metadata,
title timing and nonzero Ping clock, with Horizon rendering and local-only
alerts. The original `PersonalBest` behavior is adapted for the instance-local
records file.

`src/terracotta_timer.rs` adapts `TerracottaTimer` from the same commit, with
server block updates and fixed-size 3D text in Horizon.

`src/odin_tick_timers.rs` adapts Odin's
[`TickTimers`](https://github.com/odtheking/Odin/blob/d23a3d6e232535a5ebd0b7e1398d40520bc5966c/src/main/kotlin/com/odtheking/odin/features/impl/boss/TickTimers.kt):
the Goldor cycle and optional start delay, Storm PY, Pad, Lightning and
elapsed ticks, Professor Fire Freeze, and server lag. SkyCore uses Horizon's
existing nonzero server-ping observer and independent draggable HUDs; no
packets are added by the timers. The shared boss timers follow
[`Odin Fabric 0.3.6`](https://github.com/odtheking/OdinFabric/blob/833e0533ef9c47529b790612627a65618ebd5a58/src/main/kotlin/com/odtheking/odin/features/impl/boss/TickTimers.kt),
including Storm PY (55 ticks upstream, plus 15 in SkyCore) and Goldor Start
(64 ticks). SkyCore also resynchronizes Goldor's cycle to the server's
barrier-hit message when observed.
Goldor's initial 60-tick cycle was cross-checked against
[NoammAddons TickTimers](https://github.com/Noamm9/NoammAddons/blob/b87501e977f35c384ff4ec01ed39f5dee377f931/src/main/kotlin/com/github/noamm9/features/impl/floor7/TickTimers.kt),
[Odin Legacy GoldorTimer](https://github.com/odtheking/OdinLegacy/blob/830880c91c87e7add61f7d692288806a017f457c/odinmain/src/main/kotlin/me/odinmain/features/impl/floor7/p3/GoldorTimer.kt),
and [NoFrills GoldorTickTimer](https://github.com/WhatYouThing/NoFrills/blob/2a9b1ba86d89f28240557ca632414c507f122768/src/main/java/nofrills/hud/elements/GoldorTickTimer.java).
The prior configurable phase advance was removed.

`src/teleport_maze.rs` adapts
[`TPMazeSolver`](https://github.com/odtheking/Odin/blob/833e0533ef9c47529b790612627a65618ebd5a58/src/main/kotlin/com/odtheking/odin/features/impl/dungeon/puzzlesolvers/TPMazeSolver.kt)
from Odin Fabric 0.3.6: pad layout, received teleport position and look,
candidate intersections and the local tracer.
`src/livid_helper.rs` adapts the wool-to-clone mapping, outline and optional
invulnerability timer from
[`LividSolver` in the same version](https://github.com/odtheking/OdinFabric/blob/833e0533ef9c47529b790612627a65618ebd5a58/src/main/kotlin/com/odtheking/odin/features/impl/boss/LividSolver.kt).

The room notifications in `src/map_style.rs` reference Odin 0.3.6 `RoomClear`
and `PlayerUtils.alert`: white `Room Cleared!`, green `Room Complete!`,
a pling, and a 20-tick hold followed by five fade-out ticks. SkyCore uses
received map pixels and room-local secret counts, with its own HUD layer.

`src/ability_overlays.rs` adapts `features/impl/render/GyroWand.kt` and
the voxel targeting behavior of `Etherwarp.kt` from the same commit, using
Horizon world geometry for the 64-segment cylinder and the observed Witch
particle burst to color the cooldown.

Modifications: native Rust Horizon API rendering, owned component trees,
bounded network worker/memory cache and strict handling of missing observations.
Auto-kick remains disabled as in the selected preset. The mask HUD sends no
automatic party announcements; its alerts are local only.

This code has not been compiled or validated graphically in this pass because
the user requested deferring builds while playing. It is not a parity claim.
