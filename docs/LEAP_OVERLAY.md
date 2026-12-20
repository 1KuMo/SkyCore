# Spirit Leap overlay

Reference: the installed Skyblocker 6.12.0-beta.2 LeapOverlay. Its relevant
enabled settings were overlay=true, map=true, scale=1.2, keybinds=true,
announcements=false. The installed Odin and Noamm Leap overlays were disabled.

## Source changes

- Requested departures from the reference: duplicate classes now occupy unused
  class positions, and Leap-map heads are enlarged. These are intentional
  usability changes, not claims of pixel parity with the Java overlay.
- Replace generic vanilla widgets and 3D skull items with the reference's
  normal/highlighted nine-slice sprites and 2D face/hat layers.
- Match integer widget sizing, 130×50 base buttons, unscaled 8-pixel spacing,
  text/head offsets and scaled text. Preserve the previously requested fixed
  class order, excluding the local class, rather than dynamically shifting
  shortcut positions when someone is missing or dead.
- Center the map/grid together: 128×128 map above the grid, with 32 pixels of
  unscaled spacing. Like Skyblocker, show the map during clear, not in boss.
- Draw received map pixels, room labels, rotated class-bordered heads, the
  direction tick, and reciprocal button/head hover highlighting.
- Clicking a head resolves that player's actual current Spirit Leap menu slot,
  including when multiple players share a class. A click is not a class-based
  guess. Dead, offline, duplicate-name or changed-slot targets are not clicked.
- Send one Pickup click only for a manual mouse/key gesture. Revalidate menu,
  world, target, status and a 250-ms expiry before dispatch. Escape/Inventory
  close the server menu. No `/pc` announcements.
- F8 → HUD & Layout → Spirit Leap: Show Map, Keys 1–4, Scale.

## Duplicate classes and larger map heads

The four positions keep the existing class order, excluding the local class.
Assignments come from the remembered dungeon roster, not the current menu's
head list. Within a class, names are sorted case-insensitively: the first name
gets the class's normal position; extras fill the unused class positions in
fixed order. A teammate playing the local class can also use an unused position.
Other played classes reserve their own positions before duplicates are placed.

Death, disconnection or a missing menu head does not remove a known roster
member from these assignments. Its name stays reserved and the button becomes
non-clickable; other names do not slide into it. Genuine roster/class changes
can change assignments. An ambiguous roster (duplicate names or over four
known teammates) fails closed.

Buttons show the target's actual class when available, even in a different
class's position. Mouse buttons and keys 1–4 use intents from the same rendered
view, with the same menu/250-ms freshness check. Dispatch still validates the
named target's current exact server slot and alive/online status. Boss mode
uses the same four assignments without requiring the map.

On the Leap map only, base faces grow from 8 to 16 map pixels and highlighted
faces from 16 to 24. Click/hover circles grow from radius 4 to 8, scaled by the
overlay; hover enlargement does not itself enlarge the click circle. Overlapping
click areas remain ambiguous and do not send a guessed click.

## Known validation limits

Three isolated, dependency-free assignment tests pass with `rustc --test`.
Integrated death/disconnection, input-view and geometry tests require the SDK
and were not executed. No native build or game launch was run for this change.
Static wiring review of `leap_ui.rs`, `map_style.rs`, `leap.rs` and the
screen/tick hooks found no blocking signature or lock-order mismatch; this is
not native validation.
The button sprites are byte-for-byte copies of the reference; this is **not**
yet a claim that the complete native screen is pixel-identical. Background
blur, font rasterization, skin loading and texture slicing need a graphical
comparison against the Java overlay.

A missing loaded skin is not replaced with a guessed player's face.
The map uses Skyblocker's tab-order/marker-order association only with a
complete roster, or a verified entity position and map calibration. Missing
or ambiguous positions produce no clickable head. No synthetic room map is
substituted when received map pixels are unavailable.

Licensing and exact sprite hashes: `licenses/skyblocker/NOTICE.md`.
