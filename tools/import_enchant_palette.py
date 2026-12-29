#!/usr/bin/env python3
"""Import only SkyHanni's public enchant thresholds and applicable notices."""
import argparse
import hashlib
import json
import pathlib
import zipfile

ROOT = pathlib.Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=pathlib.Path, required=True)
    parser.add_argument("--skyhanni-jar", type=pathlib.Path, required=True)
    args = parser.parse_args()
    source = (args.repo / "constants/Enchants.json").read_bytes()
    catalogue = json.loads(source)
    lines = [
        "# SkyHanni Repo Enchants.json; MIT, copyright (c) 2022 hannibal2",
        "# Source SHA-256: " + hashlib.sha256(source).hexdigest(),
        "# kind\\tnbt_name\\tlore_name\\tgood_level\\tmax_level",
    ]
    for kind in ("NORMAL", "ULTIMATE", "STACKING"):
        for entry in sorted(catalogue[kind].values(), key=lambda e: e["nbtName"]):
            fields = [
                kind, entry["nbtName"], entry["loreName"],
                str(entry["goodLevel"]), str(entry["maxLevel"]),
            ]
            assert all("\t" not in f and "\n" not in f for f in fields)
            lines.append("\t".join(fields))
    (ROOT / "data/skyblock_core/enchant_palette.tsv").write_text(
        "\n".join(lines) + "\n", encoding="utf-8", newline="\n"
    )
    notice = ROOT / "licenses/skyhanni"
    notice.mkdir(parents=True, exist_ok=True)
    (notice / "REPO-MIT.txt").write_bytes((args.repo / "LICENSE").read_bytes())
    with zipfile.ZipFile(args.skyhanni_jar) as jar:
        license_text = jar.read("LICENSE")
        assert license_text.startswith(b"Mozilla Public License Version 2.0")
        (notice / "MPL-2.0.txt").write_bytes(license_text)
    print(f"Imported {len(lines) - 3} public enchant thresholds; no user configuration.")


if __name__ == "__main__":
    main()
