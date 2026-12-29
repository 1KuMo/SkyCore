#!/usr/bin/env python3
"""Import only explicitly requested SkySoft inventory buttons and public icons.

Never opens storage/account/profile/cache files. Source settings stay read-only.
"""
import argparse
import json
import pathlib
import zipfile

FIELDS = ("x", "y", "icon", "playerInvOnly", "anchorRight", "anchorBottom",
          "backgroundIndex", "command", "requiredKey", "scale", "isUserCreated")


def extract_buttons(config):
    source = config["inventory"]["controls"]["inventoryButtons"]
    return {
        "enabled": bool(source.get("enabled", False)),
        "settings": {"clickType": source.get("settings", {}).get("clickType", "MOUSE_DOWN")},
        "details": {"tooltipDelay": source.get("details", {}).get("tooltipDelay", 600)},
        "buttons": [{k: b[k] for k in FIELDS if k in b} for b in source.get("buttons", [])],
    }


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--config", required=True, type=pathlib.Path)
    p.add_argument("--jar", required=True, type=pathlib.Path)
    p.add_argument("--output", required=True, type=pathlib.Path)
    a = p.parse_args()
    result = extract_buttons(json.loads(a.config.read_text(encoding="utf-8-sig")))
    requested = {b["icon"][9:] for b in result["buttons"]
                 if isinstance(b.get("icon"), str) and b["icon"].startswith("skyblock:")}
    models = {}
    with zipfile.ZipFile(a.jar) as z:
        manifest = json.loads(z.read("fabric.mod.json"))
        if manifest.get("id") != "skysoft" or manifest.get("version") != "0.1.33":
            raise ValueError("Reference must be SkySoft 0.1.33")
        # Public item-list metadata only. No private storage or downloaded skins.
        items = json.loads(z.read("assets/skysoft/data/item_list/items.json"))
        for item in items:
            components = item.get("components", {})
            ident = components.get("minecraft:custom_data", {}).get("id", "")
            if ident in requested:
                models[f"skyblock:{ident}"] = {"id": item["id"], "components": {
                    k: v for k, v in components.items()
                    if k in ("minecraft:profile", "minecraft:custom_data",
                             "minecraft:dyed_color", "minecraft:custom_name")}}
        pets = json.loads(z.read("assets/skysoft/data/item_list/pets.json"))
        for ident in requested:
            if ";" not in ident:
                continue
            kind, tier = ident.rsplit(";", 1)
            tiers = ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY", "MYTHIC"]
            rarity = tiers[int(tier)] if tier.isdigit() and int(tier) < len(tiers) else tier
            info = pets.get(kind, {}).get("tiers", {}).get(rarity, {})
            if "item" in info:
                models[f"skyblock:{ident}"] = info["item"]
    a.output.parent.mkdir(parents=True, exist_ok=True)
    a.output.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n",
                        encoding="utf-8", newline="\n")
    a.output.with_name("inventory_button_icons.json").write_text(
        json.dumps({"source": "SkySoft 0.1.33 public item-list models", "models": models},
                   ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8", newline="\n")
    print(f"Imported {len(result['buttons'])} slots, "
          f"{sum(bool(b.get('command')) for b in result['buttons'])} active commands, "
          f"{len(models)} public icons")


if __name__ == "__main__":
    main()
