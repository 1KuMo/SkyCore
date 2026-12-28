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
