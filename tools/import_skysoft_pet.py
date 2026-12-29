#!/usr/bin/env python3
"""Extract public pet constants from Skysoft; never reads player/profile storage."""
import argparse
import hashlib
import json
from pathlib import Path
import zipfile


def extract(jar_path):
    with zipfile.ZipFile(jar_path) as jar:
        manifest = json.loads(jar.read("fabric.mod.json"))
        if manifest.get("id") != "skysoft" or manifest.get("version") != "0.1.33":
            raise ValueError("This importer is pinned to Skysoft 0.1.33")
        raw = jar.read("assets/skysoft/data/pet_constants.json")
    data = json.loads(raw)
    if not data["pet_levels"] or not all(
        type(x) is int and x > 0 for x in data["pet_levels"]
    ):
        raise ValueError("Invalid Skysoft pet level table")
    return {
        "source": {
            "mod": "Skysoft",
            "version": "0.1.33",
            "resource": "assets/skysoft/data/pet_constants.json",
            "sha256": hashlib.sha256(raw).hexdigest(),
        },
        "data": data,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--jar", required=True, type=Path)
    parser.add_argument(
        "--output", type=Path,
        default=Path(__file__).resolve().parents[1] / "data/skyblock_core/skysoft_pet_constants.json",
    )
    args = parser.parse_args()
    data = extract(args.jar)
    args.output.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n",
                           encoding="utf-8", newline="\n")
    # Only public model descriptions, never textures downloaded from a player
    # account or the private Skysoft profile store.
    with zipfile.ZipFile(args.jar) as jar:
        pets = json.loads(jar.read("assets/skysoft/data/item_list/pets.json"))
        items = json.loads(jar.read("assets/skysoft/data/item_list/items.json"))
        animations = json.loads(jar.read("assets/skysoft/data/pet_animations.json"))
    allowed = {"minecraft:profile", "minecraft:custom_data", "minecraft:custom_name",
               "minecraft:dyed_color", "minecraft:enchantment_glint_override"}
    def model(item):
        return {"id": item["id"], "components": {
            k: v for k, v in item.get("components", {}).items() if k in allowed
        }}
    held = set(data["data"]["pet_item_display_name_to_id"].values())
    visuals = {
        "pets": {k: {tier: model(info["item"]) for tier, info in pet["tiers"].items()}
                 for k, pet in pets.items()},
        "items": {item["components"]["minecraft:custom_data"]["id"]: model(item)
                  for item in items
                  if (ident := item.get("components", {}).get("minecraft:custom_data", {}).get("id", ""))
                  and (ident in held or ident.startswith("PET_SKIN_") or any(
                      "PET ITEM" in line.get("text", "")
                      for line in item.get("components", {}).get("minecraft:lore", [])))},
        "animations": animations["skins"],
    }
    args.output.with_name("skysoft_pet_visuals.json").write_text(
        json.dumps(visuals, ensure_ascii=False, separators=(",", ":")) + "\n",
        encoding="utf-8", newline="\n")
    print(f"Extracted public pet constants into {args.output}")


if __name__ == "__main__":
    main()
