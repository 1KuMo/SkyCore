# Stella UI adaptation

The following modified Rust modules adapt Stella **1.0.7** by **Eclipse / NEXD_**:

- `src/settings_ui.rs`: `ConfigUI`, `Panel`, `Subcategory`, `ConfigBase`,
  `ToggleUI`, `SliderUI`, `HUDEditor`.
- `src/settings_paint.rs`: `LuminaShapeRenderer`, `LuminaFont`,
  `LuminaTextureRenderer`, `Palette`.
- `tools/StellaFontAtlas.java`: development-time adaptation of `LuminaFont`
  and `LuminaSvg` resource baking.

Source project: <https://github.com/Eclipse-5214/stella>.
The optional Stella score calculation, map checkmarks and alert sound in
`src/dungeon_score.rs` and `src/map_style.rs` follow Stella 1.0.8
(`bfa205aba18dcc7aa69c2dc285e79920cd3c0e19`), specifically `DungeonScore`,
`MapScanner`, `MapUtils` and `ScoreAlerts`, under the same license.
Reference inspected: user's installed `stella-1.0.7+26.2.jar`, decompiled
with CFR 0.152. Its `fabric.mod.json` declares **LGPL-3.0-or-later**.
The licence is retained here; the GPL-3.0 text it incorporates is in
`../skysoft/LICENSE-GPL-3.0`. These adaptations are LGPL-3.0-or-later.

Changes, December 2026: native Rust Horizon input/render bridge; existing
SkyblockCore feature schema instead of Stella's gameplay features; checked
JSON persistence and live configuration updates; HUD interaction adaptation.
This is not the unmodified Stella mod and is not affiliated with its authors.

`assets/skyblock_core/textures/gui/stella_{caret_down,caret_right,edit_locations}.png`
are rasterized from Stella's `logos/dropdown.svg` and `logos/edit_locations.svg`
with its bundled JSVG 2.1.0 renderer and the original scale (4).

`assets/skyblock_core/textures/gui/stella_font.png` and
`data/skyblock_core/stella_font.json` are generated from the **Montserrat**
font bundled by Stella:

Copyright 2011 The Montserrat Project Authors
(https://github.com/JulietaUla/Montserrat).

The font is under **SIL Open Font License 1.1**, retained as
`OFL-Montserrat.txt`. The atlas uses its original, unmodified glyphs.
No Minecraft/Mojang resources or Java classes are included in this repository.
