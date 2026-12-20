# Hold-to-zoom

- Hold **Left Ctrl** to zoom; releasing it restores the normal view.
- Default factor: **4×**. F8 → HUD & Layout → Zoom enables/disables it and
  changes the factor between 1.5× and 10×.
- JSON: `zoom.enabled` and `zoom.factor`. Missing fields default to true/4,
  including existing instance overrides written before this feature.
- The rebindable Horizon mod key is `key.skyblock_core.zoom`, default physical
  key `key.keyboard.left.control`. Existing key overrides remain authoritative;
  no other binding, including sprint, is changed. If another action shares
  Left Ctrl, it may also run; review that conflict in Controls.
- Uses Horizon's established `zoom` hook, smooth FOV transitions and turning
  scale `1 / factor`. The engine applies it while playing, with spyglass
  priority. Hand/HUD rendering and menu scales are not rewritten.
- This is a manual visual effect, not movement or interaction automation.

Two dependency-free policy tests pass (hold/release gating and factor
validation). Native hook/key registration and Windows behavior still require
an official native build and in-game validation. No game rebuild was launched
while the user was playing.
