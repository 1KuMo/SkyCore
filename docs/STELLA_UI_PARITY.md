# Stella-style F8 UI

The F8 category/settings view adapts Stella 1.0.7's ConfigUI, panels,
subcategories, toggles, sliders, HUD editor and Lumina rendering.
It is a native Rust implementation, not a loaded Java library.

- Native input hooks drive search, toggles, numeric fields and dragging.
- Configuration writes rebase edited fields on the latest file, preserve unknown
  fields and refuse to overwrite malformed/unreadable settings.
- The HUD editor shares the map's drag offset, resizing, screen bounds and
  snapping. Individual SkySoft category actions isolate the selected element.
- The Montserrat atlas is licensed under SIL OFL-1.1; icons and derived UI code
  retain Stella's LGPL-3.0-or-later notices.

Headless native graphical fixtures cover UI interactions and persistence.
This is not a claim of full pixel parity with the Java client.
See `SKYSOFT_PARITY.md` for current validation and remaining limitations.
