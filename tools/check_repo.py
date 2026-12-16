#!/usr/bin/env python3
"""Check public-repository hygiene, configuration and owner-required README formatting."""
import json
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
