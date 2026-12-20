# Inventory CPU bottleneck and crash-detail cache

## Local capture

A roughly 37-second local capture, including about 32 seconds with the
inventory open, showed:

- inventory open: roughly 78–85 FPS, 11–12 ms CPU per frame and
  0.85–1.1 ms GPU time;
- after closing: roughly 175–179 FPS and 5.2 ms CPU per frame;
- `item_crash_details`: 3,122 of 9,021 main-thread CPU samples, about 34.6%
  of the whole capture. This is inclusive sampling attribution, not an
  additive breakdown or a guaranteed speedup.

Horizon builds crash details before drawing each item. Its
`format!("{extra:?}")` repeatedly formats all components, including the
preserved server data in `Wire`, even when the item is unchanged.
`T: inf (immediate)` confirmed that the observed slowdown was not a frame
limiter cap. Raw captures, machine details and personal settings are not
included in this repository.

## Source fix

The `cached_item_crash_details` mixin intercepts only
`horizon_client::game::item_draw::item_crash_details`.

- All three original keys and their values remain: Item Type, Item Components,
  Item Foil. Models, textures and gameplay are unchanged.
- Only component Debug text is cached by `Arc<StackData>` identity.
  Item type and foil are read on every call.
- Keeping the Arc prevents address reuse from matching a different item.
  `ItemStack::data_mut` uses `Arc::make_mut`, so component changes get a new
  identity and diagnostic.
- Per-thread LRU: at most 128 entries and 8 MiB of retained text. Components
  retained by these entries are additional memory. Oversized diagnostics are
  still complete, but are not cached.

## Validation and limits

Four dependency-free tests of `src/item_crash_cache.rs` pass through
`rustc --test`: reuse, copy-on-write updates, LRU eviction and the text budget.
No SDK or game is compiled by these tests.

The mixin has not passed a native build or an in-game performance comparison.
A native rebuild and measurement remain required; no target FPS is promised.
Earlier manual comparisons also identified costs from Item List and menu blur.
Those features are not removed or disabled by this patch.
