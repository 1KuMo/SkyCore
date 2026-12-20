#!/usr/bin/env python3
"""Check public-repository hygiene, configuration and owner-required README formatting."""
import json
import hashlib
import pathlib
import re
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]
TITLE = "# SkyCore ૮₍ ´˶• ᴥ •˶` ₎ა"
SIGNATURE = (
    "```text\n"
    " /\\_/\\  \n"
    "( o.o ) \n"
    " > ^ <  \n"
    "           ____  __    __   ____\n"
    "          (_  _)/  \\  / _\\ (    \\\n"
    "            )( (  O )/    \\ ) D (\n"
    "           (__) \\__/ \\_/\\_/(____/\n"
    "```"
)
LICENSED_PNG = {
    "assets/skyblock_core/textures/gui/leap_button.png": "153bae925e6b6181020b340778b523bd75334fcb67887bf65e79dd6843e63272",
    "assets/skyblock_core/textures/gui/leap_button_highlighted.png": "1af8d79ddc853499808ae41b5290de5465c00beecc11f28887b689a6719f093d",
    "assets/skyblock_core/textures/gui/stella_caret_down.png": "7ee585b713973a0830b9d54ae7c22b06e1f27c448d325b5e9b91655b1e70829f",
    "assets/skyblock_core/textures/gui/stella_caret_right.png": "2a1acabfbc8d16242115f2e614f0c8623a7eba548511884670ab7769056fd641",
    "assets/skyblock_core/textures/gui/stella_edit_locations.png": "1a9276c673b6f155d47d0101d32d59ee95dec20442cba7fbef278f2d39e53333",
    "assets/skyblock_core/textures/gui/stella_font.png": "1eb7c6bff7df27bb07fb156f09b0f8917c4b483c856e394c51c527fddb5c7491",
}


def check():
    failures = []
    files = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=ROOT).decode().split("\0")
    forbidden = {".jar", ".class", ".so", ".dll", ".dylib", ".hmod", ".zip", ".log"}
    for name in sorted(set(filter(None, files))):
        path = ROOT / name
        if path.is_symlink():
            failures.append(f"Published symlink: {name}")
        if path.suffix in forbidden or name.startswith((".horizon/", "target/", ".local/")):
            failures.append(f"Generated/private/binary file: {name}")
        if path.stat().st_size > 10 * 1024 * 1024:
            failures.append(f"File over 10 MiB: {name}")
        if name in LICENSED_PNG:
            data = path.read_bytes()
            if not data.startswith(b"\x89PNG\r\n\x1a\n") or hashlib.sha256(data).hexdigest() != LICENSED_PNG[name]:
                failures.append(f"Unreviewed licensed UI asset: {name}")
            continue
        try:
            text = path.read_text(encoding="utf-8")
        except UnicodeError:
            failures.append(f"Unexpected binary: {name}")
            continue
        if re.search(r"/home/[a-zA-Z0-9_-]+/|/Users/[a-zA-Z0-9_-]+/", text):
            failures.append(f"Machine-specific home path: {name}")
        if re.search(r"gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{40,}|-----BEGIN (?:RSA |OPENSSH )?PRIVATE KEY-----", text):
            failures.append(f"Possible credential: {name}")
    for path in (ROOT / "data").rglob("*.json"):
        try:
            json.loads(path.read_text())
        except (ValueError, UnicodeError) as error:
            failures.append(f"Invalid JSON: {path.relative_to(ROOT)}: {error}")
    protection = json.loads((ROOT / "data/skyblock_core/skysoft_protection.json").read_text())
    if protection["profile"] != "default" or protection["protected_item_uuids"] or protection["locked_slots"]:
        failures.append("Personal protection defaults must not be published")
    bindings = json.loads((ROOT / "data/skyblock_core/slot_bindings.json").read_text())
    if bindings["slotBindings"]:
        failures.append("Personal slot bindings must not be published")
    readme = (ROOT / "README.md").read_text()
    if readme.splitlines()[0] != TITLE:
        failures.append("Owner-required README title changed")
    if not readme.rstrip("\n").endswith(SIGNATURE):
        failures.append("Owner-required final ASCII signature changed")
    if "> **Note:**" not in readme or "AI" not in readme:
        failures.append("Keep a courteous, honest AI note before the final ASCII art")
    for file in ("Cargo.toml", "horizon-mod.toml", "rust-toolchain.toml"):
        tomllib.loads((ROOT / file).read_text())
    if failures:
        print("\n".join(failures), file=sys.stderr)
        return 1
    print("Repository hygiene, JSON/TOML and README contracts: OK")
    return 0


if __name__ == "__main__":
    sys.exit(check())
