# Live score and completed-arrow protection

These are notes from the initial implementation. The
[tracker](OPTIMIZATION_TRACKER.md) records later tests and the current build.

## Replaced HUD

The old **Dungeon HUD** panel (background, secrets/devices/phase/timers and
latched S/S+ notification) is no longer rendered. It is replaced by:

```text
Score : 287 (S)
Crypts : 4
```

F8 → **HUD & Layout → Dungeon Score** has separate Score and
Crypts toggles, scale and the existing Move / Resize editor. Crypts is the
actual count, not the score bonus capped at five. Placement no longer moves
with the height of Dungeon Splits. Existing `dungeon_hud` coordinates are
retained for compatibility; its old secrets/devices/phase options are ignored.

The score uses the NoammAddons 1.3.8 formula by default, with a Stella 1.0.8
mode. Both modes show optional on-screen alerts with local sounds at 270 and
300. Stella mode reads puzzle and Blood checkmarks from the received map when
available.
It is recalculated from received tab/sidebar snapshots throughout the run,
not inferred from a one-off chat score or a remembered maximum rank. A death
can lower both score and rank. Missing required inputs display `—`.
An observed final `Team Score` overrides the estimate and freezes that result.

The sidebar is captured on `Game<'_>::tick` (not only while the scoreboard is
drawn), so the score refreshes during the clear. `Inputs::read` flattens the
tab and sidebar, strips `§` formatting codes and matches colored/spaced labels
(`Completed Rooms`, `Secrets Found`, `Crypts`, `Deaths`, `Cleared`,
`Time Elapsed`) by regex. `Run::recover_clock` starts the timer from
`Time Elapsed` only when completed rooms, clear percentage and secrets are all
present and the duration is valid; otherwise the exact Mort message remains the
start source. `live_dungeon_score:` is written to `room_debug.log`.

The player-facing timer uses the received duration when available, with a
local clock starting at Mort's “You should find it useful if you get lost.”
as a fallback. The public mayor query is bounded and asynchronous; a failed
lookup may leave the Paul bonus out. Mimic death uses received entity deaths
and party notices, with Prince/Bat bonuses based on chat. The score remains an
estimate until Hypixel sends `Team Score`.

## Arrow Align protection

F8 → **Dungeons → Devices → Block Completed Arrows** controls the guard.
It is limited to the known 5×5 Arrow Align board in F7/M7. It does not guard
the bow-shooting/I4 device or unrelated item frames.

- Works before Goldor, including Storm, without a boss-phase requirement.
- Matches one unique known board layout using the currently received frames.
- At zero remaining turns, consumes a non-sneaking manual use before sending an
  interaction packet, predicting anything, or falling back to the offhand.
- Holding Sneak lets a manual right-click through even after the whole board
  is solved. Seven turns from the solved rotation leave one turn remaining
  once the server updates the frame. The guard still accounts for these
  clicks if Sneak is released before their acknowledgments arrive.
- When another player turns a solved arrow, its received rotation immediately
  makes it clickable again; no permanent "finished" bit is stored.
- All manually accepted clicks are counted immediately per arrow, even if the
  server has not yet updated the visible rotation. Once those pending turns
  cover the remaining distance, extra clicks are blocked without waiting for
  a displayed zero. This also handles bursts starting at two or seven turns.
- Received rotation changes consume the corresponding pending count, including
  batched acknowledgments. A teammate's overclick past the solved rotation
  immediately restores the new turn budget. This is not a permanent done bit.
- Pending interactions expire after 750 ms without a new accepted click or
  changed rotation, so a dropped/rejected click can be retried. Blocked spam
  does not extend that wait.
- Partial, ambiguous, duplicate or invalid frame observations do not block
  use. A world switch or disabling the guard clears pending waits.

This only cancels an unwanted manual interaction. It never rotates a frame,
sends an automatic click, aims or moves the player.

## Validation boundary

Rust regression tests cover score progression, floor/time/entrance rules,
clock recovery, incomplete arrow layouts, delayed turns, and a solved board
returning to one turn remaining after seven sneaking clicks. See the
[validation tracker](OPTIMIZATION_TRACKER.md#validation-de-la-branche-horizon-263)
for build and test status. The Sneak override still needs an in-game Hypixel check.
