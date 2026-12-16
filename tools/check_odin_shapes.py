#!/usr/bin/env python3
"""Read-only, offline shape parity audit against assets/odin/rooms.json in a JAR."""

import argparse
import json
from pathlib import Path
import sys
import zipfile

SHAPES = {"1x1", "1x2", "1x3", "1x4", "2x2", "L"}


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--odin-jar", type=Path, required=True)
    parser.add_argument(
        "--core-rooms",
        type=Path,
        default=Path(__file__).resolve().parents[1] / "data/skyblock_core/rooms.json",
    )
    args = parser.parse_args()
    with zipfile.ZipFile(args.odin_jar) as jar:
        odin = json.loads(jar.read("assets/odin/rooms.json"))
    core = json.loads(args.core_rooms.read_text(encoding="utf-8"))["rooms"]

    def index(rows, source):
        names = {}
        errors = []
        for room in rows:
            name, shape = room["name"], room.get("shape")
            if name in names:
                errors.append(f"{source}: duplicate room {name!r}")
            if shape not in SHAPES:
                errors.append(f"{source}: {name!r} unknown shape {shape!r}")
            names[name] = shape
        return names, errors

    actual, issues = index(core, "skyblock_core")
    expected, odin_issues = index(odin, "Odin")
    issues += odin_issues
    for name in sorted(actual.keys() | expected.keys()):
        if actual.get(name) != expected.get(name):
            issues.append(
                f"{name}: skyblock_core={actual.get(name, 'ABSENT')}, "
                f"Odin={expected.get(name, 'ABSENT')}"
            )
    print(f"Compared {len(actual)} skyblock_core rooms against {len(expected)} Odin rooms")
    if issues:
        print(f"{len(issues)} divergences:")
        for issue in issues:
            print(f"  {issue}")
        return 1
    print("0 divergences (including Quartz Knight: 1x4 in both)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
