# Spirit Leap overlay

Reference: the installed Skyblocker 6.12.0-beta.2 LeapOverlay. Its relevant
enabled settings were overlay=true, map=true, scale=1.2, keybinds=true,
announcements=false. The installed Odin and Noamm Leap overlays were disabled.

## Source changes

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
  guess. Dead, offline and duplicate-name targets are not clicked. If a
  unique, available target moves, the click follows that player's current slot.
- Use the server menu's named heads even if the Tab roster or local class is
  still missing. Keep fixed class positions when known; otherwise use open
  positions and leave unknown roles marked `?`.
- Keep the server's original menu usable when the custom view cannot safely
  represent or resolve all targets. In that case, place known role labels
  under the native head slots using the live slot rectangles.
- Send one Pickup click only for a manual mouse/key gesture. Revalidate menu,
  world, target, status and a 250-ms expiry before dispatch. Escape/Inventory
  close the server menu. No `/pc` announcements.
- F8 → HUD & Layout → Spirit Leap: Show Map, Keys 1–4, Scale.

## Known validation limits

The branch's Rust suite covers geometry, name resolution, fixed assignments
and menus opened before the Tab roster arrives. The Linux native build
compiles; the role labels and intermittent menu recovery still need a live
Hypixel comparison.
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
