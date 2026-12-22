# SkyBlockPv 1.10.1 — NEU theme

These GUI sprites and their nine-slice metadata originate from the
[SkyBlockPv mod](https://github.com/meowdding/skyblock-pv), by its contributors.
They are retained under the upstream
[SkyBlockPv License v1.1](https://github.com/meowdding/skyblock-pv/blob/3ba30547892a0c0cdfd8284d050a186687a3c5f9/LICENSE),
which licenses non-code content under
[Creative Commons Attribution 4.0 International](https://creativecommons.org/licenses/by/4.0/).

Source release: [SkyBlockPv 1.10.1 for Minecraft 26.2](https://modrinth.com/mod/skyblock-pv/version/3KqYO7C4).
The selected files in the release's `assets/skyblock-pv/textures/gui/sprites/neu/`
plus the inventory slot, shared `icon/item`, `icon/skill`, `icon/slayer`, and
`progressbar` sprites
are unchanged except for relocation under
`assets/skyblock_core/textures/gui/sprites/profile_neu/`. No JAR, Java code,
screenshot or player data is included. The Rust layout is an independent
implementation referencing the original NEU appearance.

## Pet reference data

`data/skyblock_core/pv_pet_reference.json` contains public resource data from
the reference Prism profile's repositories used by SkyBlockPv:

- [meowdding-repo `pv/pets`](https://github.com/meowdding/meowdding-repo/tree/4ab50fcc6c8830b9e4e1eccf3d895befe63890e7/repo/pv/pets):
  XP curves, rarity offsets, and caps. The generated `pv/pets.json` source
  was indexed as `5c96c7519b76fdfb96922b9502bb4e59a9e44c4607bd7925c37890424ee3667c`;
  duplicated dragon curves were consolidated.
- [SkyblockAPI/Repo](https://github.com/SkyblockAPI/Repo), transformed from
  NotEnoughUpdates-REPO: pet text templates, tier stats, skin texture hashes,
  held item visuals/stats, and the 69 Dye item texture hashes. The reference cache identifies the `pets`,
  `items`, and `constants` inputs as `dc50ef94ba6161d820f2a00b8b782f08ea325a8a`,
  `17a05739efc9b4e9f7f630ac7f2955dab07de235`, and
  `7f5c665a621c2b7b01ee3d0e45167f1e3c625594`, respectively.

Both data sources are MIT; see [PET-DATA-MIT.txt](PET-DATA-MIT.txt). Only the
texture hashes are kept from Minecraft texture properties. No profile cache,
Java code, image downloads, or account properties are redistributed.

The Catacombs cumulative XP table in `src/profile_viewer.rs` is from
[meowdding-repo `pv/catacombs.json`](https://github.com/meowdding/meowdding-repo/blob/master/repo/pv/catacombs.json)
(MIT; reference cache index `ac3419f42897d49dfb8abd989b0025bb9b609ee78c022b9c42f14dabf029d127`).

## Other reference data

- `pv_neu_reference.json` uses the Meowdding Repo tables `pv/skull_textures.json`,
  `pv/slayer.json`, `pv/rift.json`, `pv/chocolate_factory.json`, and `pv/foraging.json`
  for menu icons, thresholds and reference IDs. Essence and faction rabbit
  icons are texture hashes from the SkyblockAPI/Repo item snapshot cited above.
  Mining uses the same cache's `pv/gear/mining.json`, `pv/fossils.json`, and
  `pv/corpse_milestones.json` for the item lists and Glacite progress.
- `pv_skill_trees.json` keeps node IDs, names, locations, maxima and rewards from
  `mining/hotm.json` and `foraging/hotf.json` (reference cache index entries
  `7e6ccb469fc1455ebf107e6138057b3e8b0dfded0adb9e7d81de69bc27a84592` and
  `08a7b8aa1bdeab7bda0158d30cd05dec08a2a6e3e3f4cd973a7a2a3e09b0e763`).
- `pv_bestiary.json` keeps categories, mob IDs, icons and kill thresholds from
  `neu/bestiary.json` (reference cache index entry
  `ce0596816282988fec948bc2d942542e58de709bf7e6029e9634fab7f2ddd2ad`).
  Kill thresholds are capped per mob using the source definitions.

The transformed data retains the [MIT notices](PET-DATA-MIT.txt). Where the
upstream metadata includes a head profile, only the public texture hash is kept.
