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

F8 → **HUD & Layout → Dungeon Score (Skyblocker)** has separate Score and
Crypts toggles, scale and the existing Move / Resize editor. Crypts is the
actual count, not the score bonus capped at five. Placement no longer moves
with the height of Dungeon Splits. Existing `dungeon_hud` coordinates are
retained for compatibility; its old secrets/devices/phase options are ignored.

The score follows Skyblocker 6.12's formulas, grade colors and thresholds.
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

The score timer starts on Mort's exact “You should find it useful if you get
lost.” message, matching Skyblocker's `DUNGEON_STARTED` (not its earlier map
message, which the split tracker uses). Public mayor/legendary Spirit queries are bounded, asynchronous,
do not require an API key, and do not persist profiles. If those lookups fail,
their bonus remains zero, which can underestimate score. Mimic death observes
the received entity-death event for a baby zombie without armor, or reference
chat messages; Prince/Bat messages and 100% Mimic-floor secrets are also used.
The Java cross-mod SecretSync transport is not included.

## Arrow Align protection

F8 → **Dungeons → Devices → Block Completed Arrows** controls the guard.
It is limited to the known 5×5 Arrow Align board in F7/M7. It does not guard
the bow-shooting/I4 device or unrelated item frames.

- Works before Goldor, including Storm, without a boss-phase requirement.
- Matches one unique known board layout using the currently received frames.
- At zero remaining turns, consumes the manual use before sending an
  interaction packet, predicting anything, or falling back to the offhand.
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

Rust regression tests were added for score progression, downward grade changes,
floor/time/entrance rules, tab values, colored/live clear updates, clock
recovery, arrow overclick recovery, final-turn packet delay and incomplete
layouts. They have **not been compiled or run**. No native build or game launch
was performed while the user is playing. Static review of the new mixin
bindings and types was performed, but native packet cancellation, score refresh
and graphical appearance remain to be verified.
