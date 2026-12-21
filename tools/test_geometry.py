#!/usr/bin/env python3
"""Run Cargo geometry tests against Horizon's pinned source SDK."""

import argparse
import os
from pathlib import Path
import subprocess


REVISION = "7ec3f5b46c2cd06bff377e8080bffef3e7edff19"
REPO = Path(__file__).resolve().parents[1]
API = Path("crates") / "horizon-mod-api"


def launcher_home():
    if override := os.environ.get("HORIZON_LAUNCHER_HOME"):
        return Path(override)
    if os.name == "nt":
        if appdata := os.environ.get("APPDATA"):
            return Path(appdata) / "horizon-launcher"
        raise ValueError("APPDATA is unset; pass the SDK crate path explicitly")
    data = Path(os.environ.get("XDG_DATA_HOME", ""))
    if not data.is_absolute():
        data = Path.home() / ".local" / "share"
    return data / "horizon-launcher"


def provision_sdk(crate):
    crate = crate.resolve(strict=True)
    if crate.parts[-2:] != API.parts or not (crate / "Cargo.toml").is_file():
        raise ValueError(f"Expected a Horizon SDK crate at {API}: {crate}")
    root = crate.parents[1]
    if not (root / "Cargo.toml").is_file():
        raise ValueError(f"Missing SDK workspace manifest: {root / 'Cargo.toml'}")

    link = REPO / ".horizon" / "sdk" / "api"
    link.parent.mkdir(parents=True, exist_ok=True)
    if not os.path.lexists(link):
        if os.name == "nt":
            # Environment values are data, not interpolated into shell source.
            env = dict(os.environ, SKYCORE_SDK_LINK=str(link), SKYCORE_SDK_ROOT=str(root))
            subprocess.run(
                [
                    "powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
                    "$ErrorActionPreference = 'Stop'; "
                    "New-Item -ItemType Junction -Path $env:SKYCORE_SDK_LINK "
                    "-Target $env:SKYCORE_SDK_ROOT | Out-Null",
                ],
                env=env,
                check=True,
            )
        else:
            link.symlink_to(root, target_is_directory=True)
    if not link.exists() or not link.samefile(root):
        raise ValueError(f"Existing SDK workspace differs: {link} (expected {root})")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sdk", nargs="?", type=Path, help="path to the pinned horizon-mod-api crate")
    args = parser.parse_args()
    try:
        crate = args.sdk or launcher_home() / "native" / "source" / REVISION / API
        provision_sdk(crate)
        # A failed lock check is actionable; never overwrite a dirty lockfile.
        return subprocess.run(
            ["cargo", "test", "--locked", "--manifest-path", str(REPO / "Cargo.toml"), "--lib"],
            cwd=REPO,
        ).returncode
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Geometry setup failed: {error}\n")


if __name__ == "__main__":
    raise SystemExit(main())
