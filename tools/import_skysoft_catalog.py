#!/usr/bin/env python3
"""Import non-Mojang SkyBlock variant metadata from the user's installed Skysoft.

No classes, textures, game assets or credentials are copied. The resulting data
is a fallback for enchantment/pet variants missing from SkyblockAPI items.
"""
import json
import pathlib
import sys
import zipfile

jar = pathlib.Path(sys.argv[1])
output = pathlib.Path(__file__).resolve().parents[1] / "data/skyblock_core/item_variants.json"
entries = []
with zipfile.ZipFile(jar) as archive:
    for enchant in json.loads(archive.read("assets/skysoft/data/item_list/enchantments.json")):
        identity = enchant["id"].removeprefix("ENCHANTMENT_")
        kind, level = identity.rsplit("_", 1)
        entries.append({
            "id": "minecraft:enchanted_book",
            "components": {
                "minecraft:custom_name": {"text": enchant["name"]},
                "minecraft:lore": [{"text": line} for line in enchant["lore"]],
                "minecraft:custom_data": {"id": "ENCHANTED_BOOK", "enchantments": {kind.lower(): int(level)}},
                "minecraft:enchantment_glint_override": True,
            },
        })
    for kind, pet in json.loads(archive.read("assets/skysoft/data/item_list/pets.json")).items():
        for tier, metadata in pet.get("tiers", {}).items():
            # Only level 1 is represented; never claim level-scaled stats from templates.
            entries.append({
                "id": "minecraft:player_head",
                "components": {
                    "minecraft:custom_name": {"text": f"[Lvl 1] {pet['name']} ({tier.title()})"},
                    "minecraft:lore": [{"text": f"{tier} PET"}, {"text": "Level 1 market reference"}],
                    "minecraft:custom_data": {"id": "PET", "petInfo": json.dumps({"type": kind, "tier": tier, "exp": 0})},
                    "minecraft:profile": {"properties": [{"name": "textures", "value": metadata["texture"]}]},
                },
            })
output.write_text(json.dumps(entries, ensure_ascii=False, separators=(",", ":")) + "\n",
                  encoding="utf-8", newline="\n")
print(f"Imported {len(entries)} variant entries into {output}")
