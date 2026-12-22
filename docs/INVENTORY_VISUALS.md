# Inventory visuals and server-owned absorption

## Croesus run status

The observed server lore determines the overlay, without click tracking:

- `No chests opened yet!`: green.
- `Opened Chest:` / `Opened chest:`: yellow.
- `No more chests to open!`: red, taking priority over the single-chest line.
- Unknown/incomplete lore: no invented status.

The green **✔** is shown only when the Kismet Feather cost is struck through,
including structured component styles. A mention of a feather is not evidence
of a reroll. This follows SkyHanni 9.8.0's `CroesusChestTracker` marker contract.
Skyblocker 6.12.0-beta.2's `CroesusHelper` corroborates the claim-state strings.
The green/yellow/red palette is the requested adaptation, not a claim that the
upstream defaults use these colors.

## Protection and slot bindings

Protection icons, binding outlines and swap lines now render in
`screen_render_foreground`: after the slots, before the stock tooltip/dragged
stack. The final item-tooltip pass remains above these decorations.
The obsolete green outside-dungeon debug/load indicator is removed; the
outside-dungeon guard remains in place.

## Enchantment colors

The enabled old-pack feature was **SkyHanni enchant parsing**, not Skysoft's
disabled Max Enchant Chroma or Noamm's disabled Enchant Colors.

The imported preset uses maximum → chroma, above good → gold, good → blue,
below good → gray. Ultimate enchantments remain bold light-purple, as in the
enabled SkyHanni configuration. Efficiency's Stonk/non-mining-tool exceptions
are retained. Only complete recognized enchant lines whose levels agree with
the item's enchantment metadata are changed; names/descriptions are not guessed.

155 public normal/ultimate/stacking thresholds come from SkyHanni Repo's
`constants/Enchants.json`, under MIT. The importer records the input SHA-256.
No personal configuration or profile data is copied. Reproduce with:

```sh
python3 tools/import_enchant_palette.py --repo /path/to/SkyHanni-REPO \
  --skyhanni-jar /path/to/your/SkyHanni-9.8.0.jar
```

Chroma is animated per glyph using SkyHanni's smooth HSB curve and the observed
0.75 saturation. This is a native text adaptation, **not pixel parity** with its
per-fragment shader. Advanced color overrides, reflow/sorting and enchant
description removal are not added.

## Scrollable tooltips

The old pack enabled **Skysoft 0.1.33 Tooltip Scroll**: wheel speed 10,
start-on-top, smooth movement. Tall text item tooltips start at their top;
wheel down reveals lower lines, Shift+wheel pans horizontally. The viewport is
bounded and clipped; changing the item/slot resets the movement.
Wheel input is consumed only over the recently rendered item slot, not search
panels, settings, or unrelated screens. Item List's existing scroll handling
remains separate. Tooltips with image components keep their native renderer;
their scrolling is not claimed. WASD/chat tooltip scrolling is not ported.

## Ender Chest/backpack viewer

The storage cache follows Skyblocker's `BackpackPreview`. With the combined
overlay enabled, SkyCore adapts Enhanced Storage 2.0.0's bottom inventory and
live-slot layout:

- Open pages manually once, then hover their icons in **Storage**.
- Ender Chest pages 1–9 and backpack slots 1–18 are distinguished.
- The navigation row and player inventory are never captured as storage.
- Clicking another card explicitly opens that page; cached slots cannot
  receive clicks. A page switch waits for the server menu and cannot discard
  a stack held on the cursor.
- The open page and bottom inventory take manual pickup, shift-click, drag
  and hotbar swaps using the slots of the same server menu. Mouse actions use
  the mutable container hook instead of waiting for the next client tick.
- Player and chest slots share one 50 ms snapshot for drawing. The overlay
  decodes at most two visible cached cards per frame, skips clipped slots,
  and keeps a cached page visible until the incoming menu's navigation row
  confirms that its contents arrived. Known locked cards can't send opens.
- The private cache is flushed after leaving storage, rather than rewriting
  the file on every page transition.

The private cache is `skyblock_core/storage_previews.json` in instance mod data.
Persistent entries require an observed account identity and explicit `Profile:`
tab entry. Without a verified profile, only current-world memory is used.
The cache is never a bundled dataset and must not be uploaded. NBT numeric types
are retained in its stored SNBT; undecodable pages are omitted, not drawn empty.

## Auction clipboard

An explicit left-click on **Item price**, **Set Item Price**, or
**Create BIN Auction** in the exact **Create BIN Auction** menu copies the
offered slot-13 item's fresh Lowest BIN minus 50,000 coins, as plain digits.
The on-screen notice says **Lowest BIN copied to your clipboard** and includes
the amount; no chat message is sent. The price button makes it available before
pasting into the price editor.

No automatic listing, price entry, confirmation or purchase is performed.
Missing/stale prices, prices at or below 50,000, and clipboard failures show
an on-screen warning without replacing the clipboard. This is a generic item
Lowest BIN suggestion, not a valuation of every upgrade, pet level or stack.
Review the amount before manually creating an auction.

## Absorption

SkySoft heart rendering mirrors the last received local-player absorption
metadata, including reductions and zero. Client-side clamping cannot erase a
server-owned shield early. No arbitrary five-second refresh, healing, damage
change or fabricated refill is performed. Login/respawn, death and leaving the
world clear the mirror; another mod's complete health-HUD replacement is respected.

## Configuration and validation

The reported native `E0308` in the absorption HUD was caused by using the API's
`GuiDraw` for the engine's output buffer. Both the helper and its manifest binding
now use `horizon_client::hud_layout::GuiDraw`; health inputs remain API inputs.
No SDK library is replaced. A metadata-only check against the actual native SDK
reproduced both errors before the fix and passed afterward. Applying all 39
mixins to an isolated copy of the real FNR inputs and typechecking the complete
transformed client crate also passed. Linking and in-game validation remain
separate; no game rebuild was performed for this correction.

The inventory features have independent F8 switches under Visuals → Economy:
Croesus Run States, Scrollable Tooltips, Enchant Colors, Ender Chest / Backpack
Previews, and Auction Lowest BIN Clipboard.

Rust policy/unit checks cover claim precedence, crossed-out Kismet components,
enchant thresholds/exceptions, bounded scroll, page identity, typed NBT encoding,
fresh prices and the clipboard amount. The absorption mixins also pass isolated
application on a control FNR wrapper. These checks do **not** establish native,
Windows, or Hypixel graphical compatibility. No game or full native rebuild was
run for this batch.

See `licenses/skyhanni/NOTICE.md`, the existing Skyblocker notice and Skysoft
notice. Their separately licensed adaptations remain identified.
