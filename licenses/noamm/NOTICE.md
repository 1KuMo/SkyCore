# Noamm party adaptations

`src/party_helper.rs` adapts the installed NoammAddons 1.3.7-legit
`AutoRequeue`, selected `PartyHelper` actions, `PartyUtils` observations,
and `DungeonListener`'s run-completion header.

The compact roster uses `features/impl/visual/PartyHUD.kt` and
`utils/PartyUtils.kt`, as checked against 1.3.7-legit and source revision
`011e552f2a435b4aad598ec0335088e614f639eb`. `src/ability_overlays.rs` uses
the same revision's `features/impl/general/teleport/Etherwarp.kt` and
`utils/items/EtherwarpHelper.kt` for the passive aim preview and clearance
checks. Horizon draws collision boxes when the full-block setting is off.

The installed JAR's `fabric.mod.json` declares CC0-1.0.
Upstream: https://github.com/Noamm9/NoammAddons
License: https://creativecommons.org/publicdomain/zero/1.0/legalcode

`src/party_helper/commands.rs` adapts `features/impl/general/PartyHelper.kt`
from revision `011e552f2a435b4aad598ec0335088e614f639eb`. The native port
requires a confirmed party roster, resolves partial names only when
unambiguous, and makes management requests from other members opt-in.

Native modifications include bounded parsing, completion deduplication,
fresh-roster checks, cancellation on world/party changes, and local feedback.
Only explicitly requested queue commands, roster queries and reinvitations
are automated. New party-management actions require a chat shortcut; there
is no automatic combat or movement.
No JARs, decompiled sources, credentials or profile-storage files are bundled.

This is a partial port, not a parity claim: the other Party Helper commands,
party-list reformatting and its full downtime UI are not implemented here.
