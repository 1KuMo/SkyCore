#!/usr/bin/env python3
"""Prepare the exact Horizon source SDK for offline Cargo tests (not a game build)."""
import argparse
import os
import pathlib
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]
URL = "https://github.com/horizon-rust/horizon.git"


def run(*args, cwd=None, capture=False):
    return subprocess.run(args, cwd=cwd, check=True, text=True,
                          stdout=subprocess.PIPE if capture else None).stdout


def link_directory(link, target):
    """Create a directory link without Windows Developer Mode privileges."""
    if os.name == "nt":
        env = dict(
            os.environ,
            SKYCORE_LINK_PARENT=str(link.parent.resolve()),
            SKYCORE_LINK_NAME=link.name,
            SKYCORE_TARGET=str(target.resolve(strict=True)),
        )
        subprocess.run(
            ["powershell.exe", "-NoProfile", "-NonInteractive", "-Command",
             "$ErrorActionPreference = 'Stop'; "
             "Set-Location -LiteralPath $env:SKYCORE_LINK_PARENT; "
             "New-Item -ItemType Junction -Path '.' -Name $env:SKYCORE_LINK_NAME "
             "-Target $env:SKYCORE_TARGET | Out-Null"],
            env=env, check=True,
        )
    else:
        link.symlink_to(target, target_is_directory=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=pathlib.Path,
                        help="Use an existing, trusted pinned source workspace instead of downloading")
    args = parser.parse_args()
    revision = tomllib.loads((ROOT / "horizon-mod.toml").read_text(encoding="utf-8"))["native"]["horizon"]
    sdk = ROOT / ".horizon/sdk/api"
    if args.source:
        source = args.source.resolve()
        if not (source / "crates/horizon-mod-api/Cargo.toml").is_file():
            parser.error("--source must be the Horizon workspace root, not its API crate")
        if os.path.lexists(sdk):
            if sdk.resolve() != source:
                parser.error(f"{sdk} already exists; refusing to replace it")
        else:
            sdk.parent.mkdir(parents=True, exist_ok=True)
            link_directory(sdk, source)
        print("Using caller-supplied SDK. Caller must verify its revision:", revision)
        return
    if sdk.is_symlink() or (os.name == "nt" and sdk.exists() and sdk.resolve() != sdk):
        parser.error("SDK is a local link; use --source explicitly or test from a fresh clone")
    if sdk.exists():
        actual = run("git", "rev-parse", "HEAD", cwd=sdk, capture=True).strip()
        if actual != revision:
            parser.error(f"Existing SDK is {actual}; expected {revision}. Refusing to overwrite it.")
        if run("git", "status", "--porcelain", cwd=sdk, capture=True).strip():
            parser.error("Existing SDK has modifications; refusing to treat it as a clean pinned SDK")
    else:
        sdk.mkdir(parents=True)
        run("git", "init", "--quiet", str(sdk))
        if os.name == "nt":
            run("git", "config", "--local", "core.longpaths", "true", cwd=sdk)
        run("git", "remote", "add", "origin", URL, cwd=sdk)
        run("git", "fetch", "--depth=1", "origin", revision, cwd=sdk)
        run("git", "checkout", "--detach", "--quiet", "FETCH_HEAD", cwd=sdk)
        actual = run("git", "rev-parse", "HEAD", cwd=sdk, capture=True).strip()
        if actual != revision:
            raise RuntimeError(f"SDK revision mismatch: {actual}")
    print(f"SDK ready: {revision}\n{sdk}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, subprocess.CalledProcessError, RuntimeError) as error:
        print(f"SDK setup failed: {error}", file=sys.stderr)
        sys.exit(1)
