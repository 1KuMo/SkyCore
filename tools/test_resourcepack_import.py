"""Migration regression: real zip files/images, no game or personal data."""
import io
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

from PIL import Image
from import_resourcepacks import migrate


class MigrationTest(unittest.TestCase):
    def test_import_preserves_originals_options_and_animation_and_is_idempotent(self):
        with tempfile.TemporaryDirectory(dir="/tmp/opencode") as root:
            root = Path(root)
            source, dest, vanilla = [root / n for n in ("java", "rust", "vanilla")]
            (source / "resourcepacks").mkdir(parents=True)
            dest.mkdir()
            vanilla.mkdir()
            (dest / "options.txt").write_text('resourcePacks:["vanilla"]\nfov:95\n')
            original_options = (dest / "options.txt").read_bytes()
            name = "§aMy Pack.zip"
            (source / "options.txt").write_text("resourcePacks:" + json.dumps(["vanilla", "file/" + name]) + "\n")
            output = io.BytesIO()
            Image.new("RGBA", (2, 4), (255, 255, 255, 255)).save(output, "PNG")
            original = source / "resourcepacks" / name
            with zipfile.ZipFile(original, "w") as archive:
                archive.writestr("pack.mcmeta", '{"pack":{"pack_format":97,"description":"fixture"}}')
                for kind in ("still", "flow"):
                    path = f"assets/minecraft/textures/block/water_{kind}.png"
                    archive.writestr(path, output.getvalue())
                    archive.writestr(path + ".mcmeta", '{"animation":{"frametime":3}}')
            before = original.read_bytes()
            report = migrate(source, dest, vanilla)
            self.assertEqual(report["copied"], [name])
            self.assertEqual((dest / "resourcepacks" / name).read_bytes(), before)
            self.assertEqual(original.read_bytes(), before)
            self.assertEqual((dest / "options.txt").read_bytes(), original_options)
            generated = dest / "resourcepacks/SkyBlock Core - Lava to Water.zip"
            with zipfile.ZipFile(generated) as archive:
                png = archive.read("assets/minecraft/textures/block/lava_still.png")
                image = Image.open(io.BytesIO(png))
                self.assertEqual(image.size, (2, 4))
                self.assertEqual(image.getpixel((0, 0)), (63, 118, 228, 255))
                self.assertEqual(json.loads(archive.read("assets/minecraft/textures/block/lava_still.png.mcmeta")), {"animation": {"frametime": 3}})
            generated_before = generated.read_bytes()
            self.assertEqual(migrate(source, dest, vanilla), report)
            self.assertEqual(generated.read_bytes(), generated_before)
            (dest / "resourcepacks" / name).write_bytes(b"user change")
            with self.assertRaises(FileExistsError):
                migrate(source, dest, vanilla)
            self.assertEqual((dest / "resourcepacks" / name).read_bytes(), b"user change")


if __name__ == "__main__":
    unittest.main()
