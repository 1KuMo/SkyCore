# SkySoft and Stella native port status

## Status

Experimental, incomplete adaptation of SkySoft 0.1.33 and Stella 1.0.7.
This is not a complete replacement for either Java mod and has not been
validated pixel-for-pixel against the Java client or comprehensively on Hypixel.
The experimental HUD and pet preset is enabled at the owner's request.

## Included

- Stella-style F8 category UI, Montserrat atlas, checked JSON transactions and
  live settings. Existing dungeon/map controls share the HUD placement editor.
- Chat compaction preserves styles, events and native message identity. Counters
  reset after more than five intervening messages or sixty seconds. Dividers,
  local timestamps, mouse/keyboard copy, history capacity and vertical animation
  are integrated with the native chat.
- All/DM/Party tabs preserve hidden messages in history. Incoming social
  responses track channel and command origin; only manually submitted text is
  routed to the selected channel. Selecting a tab sends no packet.
- Hotbar, armor, health/mana/XP/speed, item name and experimental pet rendering.
  Pet observations use received public Tab/menu data; missing or ambiguous
  evidence never supplies fabricated XP, a level curve or a skin.
- **SkySoft Inventory** and **SkySoft Resources** F8 categories expose individual
  **Move / Resize** controls. Drag to move, wheel to resize, S for snapping.
  Shift+wheel scrolls categories horizontally. The pencil edits all HUDs.
- HP text has a separate placement entry. Steady Hearts stops regeneration and
  low-health vertical offsets while retaining the real heart sprites and blink.
  Absorption-heart merging is not enabled.
- Original server resource-stat text is removed only while the replacement HUD
  is ready. Passive observers parse the original first; surviving useful
  action-bar components retain their styles.

## Configuration and privacy

Main live placements and steady-heart switch are saved under `skysoft_layout`
and `skysoft_hearts` in `skyblock_core/config.json`. SkySoft display and chat
options are in `skyblock_core/skysoft_hud.json`, loaded at startup.
Instance overrides take precedence. No personal item protections, slot bindings,
account credentials, profile storage or personal feature-audit lists are included.
The optional importer is read-only toward the explicitly supplied reference
configuration; never commit its personal export without review.

Unedited elements retain imported anchoring. Edited locations are absolute GUI
coordinates and do not yet adapt to a later resolution change. Live bounds are
used where available; absent pet/resource/name elements have fallback editor
bounds. Extraction poses are complete per draw call, not assumed persistent.

## Validation

On Linux with the pinned Horizon revision:

- 186 Rust tests passed; one existing test remained ignored.
- Five HUD/pet importer tests passed, with Python syntax and Git diff checks.
- Official native build `native-7ec3f5b-5a96c1db8a1d` passed in isolated homes.
- The sanitized publication tree was bootstrapped against the pinned SDK and
  passed locked Cargo tests, the geometry script and repository hygiene checks;
  its official native build is `native-7ec3f5b-2de98358d2c9`.
- Combined headless graphical fixture exercised F8 settings, nine independent
  placements, drag/resize persistence, preservation of unknown JSON fields,
  original map controls and chat tabs/copy/compaction.
- Tests checked the real selected-slot border at the new hotbar location,
  absence of original stat text, continued useful action-bar text and HP/mana
  values. Captures were inspected.
- Real regeneration fixture: ten aligned hearts with Steady Hearts enabled;
  vertical movement observed after disabling it in F8; alignment restored
  after re-enabling, without restart.
- Above, Under and Right chat-tab positions passed graphical checks in prior
  isolated fixture runs. Reference Java oracles cover tab layout and motion.

Test homes, screenshots, logs and reference JARs are intentionally not published.
The original graphical fixture world was no longer present for an additional
publication-tree replay; the graphical results above describe the prior
development build, not a new Hypixel or publication-tree graphical run.
Source verification does not imply server approval or ban protection.

## Remaining gaps

- No full Java-client pixel comparison or comprehensive Hypixel validation.
- Pet fractional scaling, circle feathering and some transitions/cache cases
  remain incompletely validated.
- Social-channel fixtures are synthetic; physical controller navigation and
  SkySoft navigation sounds are not fully validated/ported.
- Chat-history persistence is not implemented; it is disabled in this preset.
- Other SkySoft inventory, world, storage, loot and GUI features are not
  implicitly implemented just because their reference settings exist.

## Provenance

See `licenses/skysoft/NOTICE.md`, `licenses/stella/NOTICE.md` and `THIRD_PARTY.md`.
The original repository license is unchanged; adapted components and public
datasets retain their own upstream terms. No Minecraft assets/classes are
included. Java and Python tools are development-only, not runtime dependencies.
