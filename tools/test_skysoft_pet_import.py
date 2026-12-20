import hashlib
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

from import_skysoft_pet import extract


class PetConstantsImportTests(unittest.TestCase):
    def test_extracts_only_public_constants_without_changing_the_archive(self):
        data = {
            "pet_levels": [100, 110],
            "pet_rarity_offset": {"COMMON": 0},
            "custom_pet_leveling": {"BINGO": {"rarity_offset": {"LEGENDARY": 0}}},
        }
        raw = json.dumps(data).encode()
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "skysoft.jar"
            with zipfile.ZipFile(path, "w") as jar:
                jar.writestr("fabric.mod.json", '{"id":"skysoft","version":"0.1.33"}')
                jar.writestr("assets/skysoft/data/pet_constants.json", raw)
                jar.writestr("unrelated.json", '{"private":"not imported"}')
            before = path.read_bytes()
            result = extract(path)
            self.assertEqual(result["data"], data)
            self.assertEqual(result["source"]["sha256"], hashlib.sha256(raw).hexdigest())
            self.assertEqual(path.read_bytes(), before)
            self.assertNotIn("private", json.dumps(result))

    def test_invalid_level_table_is_rejected(self):
        for values in ([], [True], [-1], [1.5]):
            with self.subTest(values=values), tempfile.TemporaryDirectory() as temp:
                path = Path(temp) / "bad.jar"
                with zipfile.ZipFile(path, "w") as jar:
                    jar.writestr("fabric.mod.json", '{"id":"skysoft","version":"0.1.33"}')
                    jar.writestr("assets/skysoft/data/pet_constants.json",
                                 json.dumps({"pet_levels": values}))
                with self.assertRaises(ValueError):
                    extract(path)

    def test_other_versions_cannot_be_mislabeled_as_the_reference_version(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "other.jar"
            with zipfile.ZipFile(path, "w") as jar:
                jar.writestr("fabric.mod.json", '{"id":"skysoft","version":"0.1.26"}')
                jar.writestr("assets/skysoft/data/pet_constants.json", '{"pet_levels":[100]}')
            with self.assertRaises(ValueError):
                extract(path)


if __name__ == "__main__":
    unittest.main()
