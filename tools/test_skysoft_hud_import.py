import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("import_skysoft_hud.py")
spec = importlib.util.spec_from_file_location("skysoft_import", SCRIPT)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class SkysoftImportTests(unittest.TestCase):
    def test_disabled_feature_does_not_import_its_enabled_suboptions(self):
        source = {
            "disabled": {"enabled": False, "details": {"enabled": True}},
            "parent": {"enabled": True, "child": {"enabled": True}},
        }
        self.assertEqual(module.enabled_features(source), ["parent", "parent.child"])

    def test_preserves_hud_settings_without_enabling_the_unfinished_port(self):
        with tempfile.TemporaryDirectory(prefix="skysoft-import.") as tmp:
            root = Path(tmp)
            source = root / "source.json"
            out = root / "port.json"
            player = {"customBars": {"enabled": True, "manaPosition": {
                "x": 53, "y": 36, "scale": 1.1, "horizontalAnchor": "CENTER",
            }, "details": {"mana": {"barColor": "0:255:123:184:255", "label": "Énergie"}}}}
            pet = {"general": {"enabled": True, "position": {
                "horizontalAnchor": "END", "horizontalObjectAnchor": "CENTER",
            }}}
            chat = {"timestamps": {"enabled": True, "settings": {
                "format": "TWENTY_FOUR_HOUR",
            }}}
            config = {
                "configMigrationVersion": 27,
                "gui": {"playerHud": player, "information": {
                    "realTimeDisplay": {"enabled": True},
                    "spotifyDisplay": {"enabled": True, "settings": {"clientId": "not-imported"}},
                }},
                "pets": {"petDisplay": {"display": pet}},
                "chat": chat,
            }
            source.write_text(json.dumps(config, ensure_ascii=False), encoding="utf-8-sig")
            before = source.read_bytes()
            subprocess.run([sys.executable, str(SCRIPT), str(source), "--output", str(out)], check=True, capture_output=True)
            generated = out.read_bytes()
            self.assertNotIn(b"\r\n", generated)
            self.assertFalse(generated.startswith(b"\xef\xbb\xbf"))
            imported = json.loads(generated.decode("utf-8"))
            self.assertEqual(imported["playerHud"], player)
            self.assertEqual(imported["petDisplay"], pet)
            self.assertEqual(imported["chat"], chat)
            self.assertFalse(imported["enabled"])
            self.assertNotIn("spotifyDisplay", imported["information"])
            self.assertEqual(source.read_bytes(), before)


if __name__ == "__main__":
    unittest.main()
