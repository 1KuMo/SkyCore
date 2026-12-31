# NoammAddons adaptations

`src/puzzle_quiz.rs` adapts the passive portions of
[`QuizSolver.kt`](https://github.com/Noamm9/NoammAddons/blob/011e552f2a435b4aad598ec0335088e614f639eb/src/main/kotlin/com/github/noamm9/features/impl/dungeon/solvers/puzzles/QuizSolver.kt)
at revision `011e552f2a435b4aad598ec0335088e614f639eb`, under the source
repository's GPL-3.0 license (see [the bundled license](../../LICENSE)).
The Rust port reads the system chat, validates unique full options, and
translates the room-center offsets for Horizon. The existing
`data/skyblock_core/quiz_solutions.json` is byte-identical to the Noamm
data download's `quizSolutions.json` at version
`c38cfdc366007d47de7b5dded99b7b56964d6705`.

`src/architect_draft.rs` uses the ArchitectDraft failure message formats and
withdrawal command, checked against NoammAddons 1.3.8. The local all-channel
prompt only sends the command after a manual click. The Noamm calculation and alerts in `src/dungeon_score.rs`
follow `utils/dungeons/map/handlers/ScoreTracker.kt` and
`features/impl/dungeon/ScoreCalculator.kt` at NoammAddons 1.3.8,
revision `b87501e977f35c384ff4ec01ed39f5dee377f931` (GPL-3.0).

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
