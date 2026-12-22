#!/usr/bin/env python3
"""Check public-repository hygiene, configuration and owner-required README formatting."""
import json
import hashlib
import unicodedata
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
    # Unmodified SkyBlockPv 1.10.1 NEU sprites (CC BY 4.0, see licenses/skyblockpv/).
    "assets/skyblock_core/textures/gui/sprites/profile_neu/box/box.png": "e0ab63138ccfda25da92851b85e73fd3738c39647a7eb1f00564c72e91988895",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/box/rounded_box_thin.png": "b65e4482d5b3a23c23958e065bb7da9615575e2ba304c810c5b6f20c39638bf3",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/box/title.png": "ef33c366580ff8d4da6d19700378b32c1b7d369e210809308ada2ae2f0cfa657",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/buttons/disabled.png": "d483da57d9f62d3f37a7e39acfbdf02ce6b38ba7be21d1353f9b482342453ee4",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/buttons/normal.png": "c348cd82b4f60e1db165742a592fa4a175c294f324163d77a2cad3081a687562",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/item/clipboard.png": "9c72d804232055a774dee158c005d5aa7bbf12e0c163a024e03105c9a3bf6efa",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/item/pickaxe.png": "5f0ca6aed8618d773c1ba254778df6c7d9e33520c05fe21420d109bc9dfeee62",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/item/sword.png": "8bd9a34d523be0c2d54eb748d92fee56ffb49414f683e563fd995abc4ab037e5",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/alchemy.png": "a72dfb916ec28ecc02cd919286b3c3241ecc4192020f307660a2674ab931e70b",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/carpentry.png": "be34f1f2dab6574d465128e1004d9d36a49fbf9cbee0eed323c616a4f383baee",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/combat.png": "04c44897c33d29bd8674437c23314e213ad7080d0f3eb7fad81f4851db418397",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/enchanting.png": "6a07a7d6cd3e06924c8d4c00d823c043b1490443ab51cd40ba6241f9ddb532d8",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/farming.png": "0719ec631676729e4297374ccefec3b2c97e88444268f766986fe7155e8098a2",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/fishing.png": "399b10fe67a3139afcc717c47615cbc4b3a4830717a274c38f92a6771a1754c1",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/foraging.png": "c4ece348ec5de465197e20e35a7da33556ce6e77ef4b2db5eb1af4b691d28deb",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/hunting.png": "bc39b6804a4edf82c1b692b92a33ba8eb3d35828b9369b4ead3aa2c09b95a401",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/mining.png": "be01a84e5fedb5a60e136685a9db630c97f8278e6e0df96cf26dc91c287020fe",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/runecrafting.png": "63b85240edfcca61e030b5bc9960f8cbe17d12c995ecdc589a1421de40b28bd8",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/social.png": "28793186726cb98e03f81824b6e818a3e9d29edbf1ce8f391b7dc341c6779a51",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/skill/taming.png": "654a2fe737443f2b43d42e9daf9a0532c03b4fdb668a87921b774e448b25a29c",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/slayer/inferno_demonlord.png": "e7a2b1be651b286c1e93561a6e688cf4b4ee15b77fea562ec8c0d030ff0ac3d5",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/slayer/revenant.png": "f4bb0d9916d89b4fcc88d8c8e43543f536293c0934984b307f558f9385b51906",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/slayer/sven.png": "c53faa2acacda7d918b9c39fa14220c6e614b66c59893d37311661ea62b4c9b0",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/slayer/tarantula.png": "56f59f0cfbec2214a7c46406b0c7d72d161e63fb3f659b132d3fad50a143a290",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/slayer/vampire.png": "66a36f23760cf49da0e148ce733dc39ed842ee622291024901f8e7120e6abbda",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/icon/slayer/voidgloom.png": "34e12a27a4879c3c5c60262fdc7079910afdc0fcdc2da40b9a664a270c73cabd",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/progressbar/background.png": "fa27af207c5858ee2e0e5f93e52d6d642c998c0ea37bc69bd990190fb9c5797d",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/progressbar/foreground.png": "93347cadf2d3f85b765b81eabe9121191472e19521a3c4e4917feb1c6fbdcdc4",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/progressbar/foreground_maxed.png": "79653f5d522942ec69535017419c7a05e685c784794867b9ccd37c694e1a5065",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/inventory/singular.png": "355b4f4f311ba040d9b5396988ad5d086e31f7125d9824790918bc6dcf37df13",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/tabs/left/hovered.png": "a733db03c3d2b1e2ff482c9c837f8a007bbd7bfe8de64e7821555d4a0c047abf",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/tabs/left/normal.png": "afed7f297c7c2deffc4fe05a190b306514840288975273d1a06e3da4db06c4b4",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/tabs/left/selected.png": "591615a99ac1a1fe901de7e796c588cc4c21e4d115450264c4354f8d6f04bd9a",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/tabs/left/selected_hovered.png": "7e08244a3e4397263d36b9722738d288a86e0ed0e5fb08cf85e8be94c43e6f3d",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/tabs/top/hovered.png": "7ac0e0a9153deeb6d8aa2d314add84c3379a22025571a0d0947561102af1fee8",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/tabs/top/normal.png": "c8a2f4fe82bc5f4bd74fcfa14f20fb0621fe39ab36ca546c58abc803b2b5bec9",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/tabs/top/selected.png": "f6404a91a99ecff7542e7bfaf2a4bfa0c61de7aad20639f485527904b7ae9b17",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/tabs/top/selected_hovered.png": "587759002ca49efcd3a704c70c02bf490ce9205e34260e10e3b0ebd81eb37947",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/textbox/hovered.png": "d483da57d9f62d3f37a7e39acfbdf02ce6b38ba7be21d1353f9b482342453ee4",
    "assets/skyblock_core/textures/gui/sprites/profile_neu/textbox/normal.png": "c348cd82b4f60e1db165742a592fa4a175c294f324163d77a2cad3081a687562",

    "assets/skyblock_core/textures/gui/leap_button.png": "153bae925e6b6181020b340778b523bd75334fcb67887bf65e79dd6843e63272",
    "assets/skyblock_core/textures/gui/leap_button_highlighted.png": "1af8d79ddc853499808ae41b5290de5465c00beecc11f28887b689a6719f093d",
    "assets/skyblock_core/textures/gui/stella_caret_down.png": "7ee585b713973a0830b9d54ae7c22b06e1f27c448d325b5e9b91655b1e70829f",
    "assets/skyblock_core/textures/gui/stella_caret_right.png": "2a1acabfbc8d16242115f2e614f0c8623a7eba548511884670ab7769056fd641",
    "assets/skyblock_core/textures/gui/stella_edit_locations.png": "1a9276c673b6f155d47d0101d32d59ee95dec20442cba7fbef278f2d39e53333",
    "assets/skyblock_core/textures/gui/stella_font.png": "1eb7c6bff7df27bb07fb156f09b0f8917c4b483c856e394c51c527fddb5c7491",

    # Unmodified Enhanced Storage 2.0.0 sprites (GPL-3.0-only, see licenses/enhanced_storage/).
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/dark/page/page_card_active_dark.png": "056c5930b5e3e7b0984d96ebe20e0460aed4977e7718e6e09eabc727c9138c32",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/dark/page/page_card_hover_dark.png": "2ddc319d7a08dd302ec86da66b72e8a19a1e3f5260140aa427f0f772042cb2b8",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/dark/page/page_card_idle_dark.png": "642dedc05aa1de8a8c9b8ddf925d173ea744e883e3912501d982996fdaa76d61",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/dark/page/storage_slot_dark.png": "13559f9bc15241aad532474150399eca73ed2c9393a560b17e7be6cb2dfa4967",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/dark/panel/main_panel_dark.png": "348fe5091f32e33e300bc4899335c51ba8c94231cac778c2eccb2f722fc04808",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/dark/panel/storage_inventory_dark.png": "a84e25951412969c1728a818454ad77a92a109dd17f3c20b8cc92a97ed3abbed",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/light/page/page_card_active.png": "22a57bb614c7162bd909cbb4c7acf1c9ac8312043fe2dda4fbc11c33fb0e5e9c",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/light/page/page_card_hover.png": "4c679b369ed3eacf06f1d78de3b855287ebde54d37ec7b1c04c090a44b3b65c8",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/light/page/page_card_idle.png": "3e086e1b365bb51d3bd64b884ef3fc0646ed229c9f44d22f18f2dc35210457b7",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/light/page/storage_slot.png": "f657453525d95c6f5c67fdaedb8feb5ed339c6716712ad2cfc9ce33070785beb",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/light/panel/main_panel.png": "6e12490ffbc9963310031c3c6290322a2865b00505a270c83ae16fb100d220f2",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/light/panel/storage_inventory.png": "2dfb7ef1c7d83eddc7c9bc5994ac1672513c1dfb6817cdb4042e5fb090c8e992",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/transparent/page/page_card_active_trans.png": "6e0c55e10c559b564df511b38a6305e95e0bf108470beb5dbd61c3e3953f23ab",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/transparent/page/page_card_hover_trans.png": "8623490c9960d4cf55d6a4efe7f1517acab5f51a6ec44651c075d566c7054663",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/transparent/page/page_card_idle_trans.png": "5929ad0c51b3bce4f40767386242906a7695f68be8a1713d1df119329da97de0",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/transparent/page/storage_slot_trans.png": "3fa0f07f3ffb6bacee6143ccaca05c4f7f70be033c6354c7334cc6844f131868",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/transparent/panel/main_panel_trans.png": "0e4100a41e39f5dab139fa3b4e86e2ee3e0e105df405a596ff8ae69a5f80fa70",
    "assets/skyblock_core/textures/gui/sprites/storage_overlay/transparent/panel/storage_inventory_trans.png": "6dcfb8e4f4306f5305f4c9b7dc8025dcafce7119ab61368d7d36eab88019fd04",
}


def check():
    failures = []
    files = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=ROOT).decode().split("\0")
    forbidden = {".jar", ".class", ".so", ".dll", ".dylib", ".hmod", ".zip", ".log"}
    portable_paths = {}
    for name in sorted(set(filter(None, files))):
        path = ROOT / name
        parts = pathlib.PurePosixPath(name).parts
        for part in parts:
            base = part.split(".", 1)[0].upper()
            if (part.endswith((" ", ".")) or any(ch in '<>:"\\|?*' or ord(ch) < 32 for ch in part)
                    or re.fullmatch(r"CON|PRN|AUX|NUL|COM[1-9¹²³]|LPT[1-9¹²³]", base)):
                failures.append(f"Path unsupported on Windows: {name}")
                break
        for size in range(1, len(parts) + 1):
            spelling = "/".join(parts[:size])
            normalized = unicodedata.normalize("NFC", spelling).casefold()
            prior = portable_paths.setdefault(normalized, spelling)
            if prior != spelling:
                failures.append(f"Case-insensitive path collision: {prior} and {spelling}")
                break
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
            json.loads(path.read_text(encoding="utf-8"))
        except (ValueError, UnicodeError) as error:
            failures.append(f"Invalid JSON: {path.relative_to(ROOT)}: {error}")
    protection = json.loads((ROOT / "data/skyblock_core/skysoft_protection.json").read_text(encoding="utf-8"))
    if protection["profile"] != "default" or protection["protected_item_uuids"] or protection["locked_slots"]:
        failures.append("Personal protection defaults must not be published")
    bindings = json.loads((ROOT / "data/skyblock_core/slot_bindings.json").read_text(encoding="utf-8"))
    if bindings["slotBindings"]:
        failures.append("Personal slot bindings must not be published")
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    if readme.splitlines()[0] != TITLE:
        failures.append("Owner-required README title changed")
    if not readme.rstrip("\n").endswith(SIGNATURE):
        failures.append("Owner-required final ASCII signature changed")
    if "> **Note:**" not in readme or "AI" not in readme:
        failures.append("Keep a courteous, honest AI note before the final ASCII art")
    for file in ("Cargo.toml", "horizon-mod.toml", "rust-toolchain.toml"):
        tomllib.loads((ROOT / file).read_text(encoding="utf-8"))
    if failures:
        print("\n".join(failures), file=sys.stderr)
        return 1
    print("Repository hygiene, JSON/TOML and README contracts: OK")
    return 0


if __name__ == "__main__":
    sys.exit(check())
