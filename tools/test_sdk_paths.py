"""Exercise SDK directory links and cleanup without starting Horizon."""

from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from bootstrap_sdk import link_directory
import test_geometry


class SdkPathTests(unittest.TestCase):
    def test_junction_or_symlink_preserves_source_when_staging_is_removed(self):
        with tempfile.TemporaryDirectory(prefix="skycore [SDK] géométrie ") as tmp:
            root = Path(tmp)
            source = root / "SDK de référence"
            source.mkdir()
            marker = source / "Cargo.toml"
            marker.write_bytes(b"[workspace]\n")
            with tempfile.TemporaryDirectory(prefix="build [test] ", dir=root) as staging:
                link = Path(staging) / ".horizon"
                link_directory(link, source)
                self.assertTrue(link.samefile(source))
                self.assertEqual((link / marker.name).read_bytes(), marker.read_bytes())
            self.assertEqual(marker.read_bytes(), b"[workspace]\n")

    def test_geometry_reuses_bootstrapped_sdk_without_launcher_data(self):
        with tempfile.TemporaryDirectory() as tmp:
            sdk = Path(tmp) / "SDK"
            crate = sdk / test_geometry.API
            crate.mkdir(parents=True)
            for path in (sdk, crate):
                (path / "Cargo.toml").write_bytes(b"# fixture\n")
            with (
                patch.object(test_geometry, "SDK", sdk),
                patch.object(test_geometry, "launcher_home", side_effect=AssertionError),
                patch.object(test_geometry.subprocess, "run") as cargo,
                patch("sys.argv", ["test_geometry.py"]),
            ):
                cargo.return_value.returncode = 0
                self.assertEqual(test_geometry.main(), 0)
                self.assertIn("--locked", cargo.call_args.args[0])


if __name__ == "__main__":
    unittest.main()
