# SkyHanni references and adaptations

Upstream: https://github.com/SkyHanniStudios/SkyHanni, version 9.8.0.
SkyHanni contributors retain their rights under **MPL-2.0**; the full license
is in [MPL-2.0.txt](MPL-2.0.txt).

Native adaptations and references:

- `features/misc/items/enchants/Enchant`: good/max thresholds, ultimate styling
  and Efficiency exceptions, adapted in `src/enchant_palette.rs`.
- `shaders/{standard,textured}_chroma.fsh`: smooth HSB curve, sampled per native
  glyph rather than fragment in `src/item_tooltips.rs`.
- `features/dungeon/CroesusChestTracker` in **9.10.0**: run status backgrounds
  and the green checkmark for a struck-through Kismet Feather cost, adapted in
  `src/croesus_runs.rs` and `src/croesus_overlay.rs`.
- `features/dungeon/DungeonFinderFeatures`, commit
  `00b611ad2c998881efd95a9ded8de203e29ef209`: selected-class detection,
  listing highlights and missing-class tooltips in `src/party_finder_classes.rs`.
- `features/dungeon/DungeonFinderFeatures::toolTipHandler` and
  `DungeonApi::getLevelComponent` at tag `9.8.0`: Party Finder member-line
  styling, class-level colors and bold threshold in `src/party_finder_classes.rs`.
- `features/inventory/loadout/{LoadoutSlotHighlight,LoadoutApi}` in **9.10.0**:
  active loadout detection, page geometry and the green slot fill in
  `src/loadout_highlight.rs`. The Rust adaptation only uses visible,
  server-supplied menu entries and never changes the selected loadout.
- `features/commands/tabcomplete/PlayerTabComplete` and `data/FriendApi` in
  **9.10.0** are behavioral references for party suggestions and passive
  friend-list observation in the independently implemented native completion.

These files retain explicit MPL identifiers. They are source adaptations, not
bundled class files, shaders, game assets or a Java runtime dependency.

The separate public SkyHanni Repo dataset
https://github.com/SkyHanniStudios/SkyHanni-REPO (`constants/Enchants.json`)
is **MIT**, copyright (c) 2022 hannibal2. Its notice is in
[REPO-MIT.txt](REPO-MIT.txt). Only 155 public enchant names/IDs/good/max thresholds
are extracted into `data/skyblock_core/enchant_palette.tsv`. The source digest
is recorded there. No player/profile cache or local configuration is included.

Modifications: Rust/Horizon implementation, layered Croesus decorations,
glyph-based chroma, native tooltip layer/scroll integration, metadata validation,
and isolated regression tests. No complete shader/pixel parity is claimed.
