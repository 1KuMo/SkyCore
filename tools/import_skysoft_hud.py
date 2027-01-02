#!/usr/bin/env python3
"""Import saved Skysoft HUD settings, never its account/profile storage.

The source is read-only. Re-run explicitly after changing the Prism settings.
"""
import argparse
import json
import zipfile
from pathlib import Path


def enabled_features(value, path=""):
    if not isinstance(value, dict):
        return []
    gate = value.get("enabled", value.get("isEnabled"))
    if gate is False:
        return []
    result = [path] if gate is True else []
    for key, child in value.items():
        if isinstance(child, dict):
            result.extend(enabled_features(child, f"{path}.{key}" if path else key))
    return result


def active_boolean_options(value, path=""):
    if not isinstance(value, dict):
        return []
    if value.get("enabled", value.get("isEnabled")) is False:
        return []
    result = []
    for key, child in value.items():
        name = f"{path}.{key}" if path else key
        if child is True:
            result.append(name)
        elif isinstance(child, dict):
            result.extend(active_boolean_options(child, name))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("config", type=Path)
    parser.add_argument("--jar", type=Path, help="Copy the installed mod's licence notices")
    parser.add_argument("--output", type=Path, default=Path(__file__).resolve().parents[1] / "data/skyblock_core/skysoft_hud.json")
    args = parser.parse_args()
    source = json.loads(args.config.read_text(encoding="utf-8-sig"))
    # Keep the original field names, anchors, colours, offsets and modes.
    result = {
        # Do not silently replace the player's HUD with an unfinished port.
        # The source feature gates below remain imported exactly.
        "enabled": False,
        "petEnabled": False,
        "source": {"mod": "Skysoft", "version": "0.1.33", "migration": source["configMigrationVersion"]},
        "playerHud": source["gui"]["playerHud"],
        "information": {
            key: value for key, value in source["gui"]["information"].items()
            if key != "spotifyDisplay"  # OAuth configuration is not portable.
        },
        "petDisplay": source["pets"]["petDisplay"]["display"],
        "chat": source["chat"],
        "enabledFeatures": enabled_features(source),
        "activeBooleanOptions": active_boolean_options(source),
    }
    args.output.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n",
                           encoding="utf-8", newline="\n")
    if args.jar:
        destination = args.output.resolve().parents[2] / "licenses/skysoft"
        destination.mkdir(parents=True, exist_ok=True)
        with zipfile.ZipFile(args.jar) as jar:
            for name in ("LICENSE-skysoft", "LICENSE-GPL-3.0", "LICENSE-LGPL-2.1"):
                (destination / name).write_bytes(jar.read("META-INF/" + name))
    print(f"Imported HUD settings and {len(result['enabledFeatures'])} active feature gates into {args.output}")


if __name__ == "__main__":
    main()
