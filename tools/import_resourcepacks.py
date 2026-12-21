#!/usr/bin/env python3
"""One-shot Java -> Horizon migration; never launches/drives the user's game.

Requires Pillow only on the migration machine, not in the Rust client.
Original packs are copied byte-for-byte, never modified or overwritten.
"""
import argparse
import hashlib
import io
import json
from pathlib import Path
import shutil
import zipfile

from PIL import Image, ImageChops


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def copy_pack(source, destination):
    if source.is_file():
        if destination.exists():
            if destination.is_file() and digest(source) == digest(destination):
                return
            raise FileExistsError(f"Different pack already exists: {destination}")
        shutil.copy2(source, destination)
    else:
        # Merge without replacing any pre-existing file, even inside directories.
        destination.mkdir(parents=True, exist_ok=True)
        for child in source.iterdir():
            copy_pack(child, destination / child.name)


def option(path, key, default):
    if path.exists():
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.startswith(key + ":"):
                return json.loads(line.split(":", 1)[1])
    return default


def pack_resource(pack, name):
    if pack.is_dir():
        target = pack / name
        return target.read_bytes() if target.is_file() else None
    with zipfile.ZipFile(pack) as archive:
        try:
            return archive.read(name)
        except KeyError:
            return None


def lava_pack(target, water_packs, vanilla):
    """Keep actual lava physics/emission; replace just its visible sprites.

    Water sprites are grayscale: apply vanilla's default blue tint explicitly,
    because lava vertices intentionally do not receive biome water tint.
    """
    files = {}
    sources = {}
    for kind in ("still", "flow"):
        water = f"assets/minecraft/textures/block/water_{kind}.png"
        candidates = [*reversed(water_packs), vanilla]
        for pack in candidates:
            image = pack_resource(pack, water)
            if image is not None:
                sources[kind] = str(pack)
                break
        else:
            raise FileNotFoundError(water)
        rgba = Image.open(io.BytesIO(image)).convert("RGBA")
        # Water may already be colored by the selected pack; a multiply keeps its
        # custom detail and alpha rather than generating an unrelated flat tile.
        blue = Image.new("RGBA", rgba.size, (63, 118, 228, 255))
        tinted = ImageChops.multiply(rgba, blue)
        output = io.BytesIO()
        tinted.save(output, format="PNG")
        lava = f"assets/minecraft/textures/block/lava_{kind}.png"
        files[lava] = output.getvalue()
        metadata = pack_resource(pack, water + ".mcmeta")
        if metadata:
            files[lava + ".mcmeta"] = metadata
    files["pack.mcmeta"] = json.dumps({
        "pack": {
            "description": "SkyBlock Core — Lava looks like water (visual only)",
            "min_format": [97, 0], "max_format": [97, 65535],
        }
    }).encode()
    files["skyblock-core-migration.json"] = json.dumps({
        "water_sources": sources, "physics": "unchanged",
    }, ensure_ascii=False, indent=2).encode()
    # Do not silently overwrite an unrelated/user-edited pack.
    if target.exists():
        with zipfile.ZipFile(target) as old:
            if set(old.namelist()) == set(files) and all(old.read(k) == v for k, v in files.items()):
                return
        raise FileExistsError(f"Generated pack differs; choose another output name: {target}")
    with zipfile.ZipFile(target, "x", zipfile.ZIP_DEFLATED) as out:
        for name, data in files.items():
            out.writestr(name, data)


def migrate(source, destination, vanilla):
    target = destination / "resourcepacks"
    target.mkdir(parents=True, exist_ok=True)
    copied = []
    for pack in sorted((source / "resourcepacks").iterdir()):
        if pack.name.startswith("."):
            continue
        if pack.is_dir():
            if not (pack / "pack.mcmeta").is_file():
                continue  # e.g. a server data pack, not a client resource pack
        elif pack.suffix.lower() != ".zip":
            continue
        else:
            with zipfile.ZipFile(pack) as archive:
                if "pack.mcmeta" not in archive.namelist():
                    continue
        copy_pack(pack, target / pack.name)
        copied.append(pack.name)
    selected = option(source / "options.txt", "resourcePacks", ["vanilla"])
    water_packs = [
        target / name[5:] for name in selected
        if name.startswith("file/") and name[5:] in copied
    ]
    lava_name = "SkyBlock Core - Lava to Water.zip"
    lava_pack(target / lava_name, water_packs, vanilla)
    manifest = {
        "copied": copied,
        "suggested_resourcePacks": [
            "vanilla", *["file/" + p.name for p in water_packs], "file/" + lava_name,
        ],
        "notes": [
            "Original archives copied unchanged; old versions may show a compatibility warning.",
            "Mod-dependent formats (e.g. Catharsis/CIT) require client support; copying is not a port.",
            "Existing destination options and pack selection were not modified.",
        ],
    }
    report = destination / "skyblock-core-pack-import.json"
    if report.exists() and json.loads(report.read_text(encoding="utf-8")) != manifest:
        raise FileExistsError(report)
    report.write_text(
        json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    return manifest


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True, help="Java minecraft directory")
    parser.add_argument("--destination", type=Path, required=True, help="Horizon game directory")
    parser.add_argument("--vanilla", type=Path, required=True, help="Prepared resource root with assets/")
    args = parser.parse_args()
    print(json.dumps(migrate(args.source, args.destination, args.vanilla), ensure_ascii=False, indent=2))
