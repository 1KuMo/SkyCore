# Detexturify item metadata

`data/skyblock_core/detexturify-items.json` is a snapshot of https://data.starred.foo/items.json,
downloaded 2026-12-18 (5,012 entries). It maps SkyBlock item IDs to their
pre-resource-pack Minecraft models and optional head profile properties.
No Mojang assets or decompiled source are included.

Reference behavior: Detexturify 0.1.6+26.2 by Starred
(declared license: BSD 3-Clause). The Rust implementation is visual-only:
automatic restoration is limited to `hypixel_skyblock:*` models with known
IDs. Explicit item-ID replacements also work on heads with a vanilla model.
Unknown models keep the server fallback, and local resource pack/CIT
rendering remains active.

Optional config: `detexturify.enabled` (default true), `keep_custom` (array
of SkyBlock IDs), `replacements` (ID-to-model map). Restart after changes.
The server pack handshake/cache is left to Horizon: this port does not fake
download acknowledgments or block packs from unrelated servers. Color shaders
and full vanilla tooltip restoration are not implemented here.
