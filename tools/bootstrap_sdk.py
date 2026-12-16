#!/usr/bin/env python3
"""Prepare the exact Horizon source SDK for offline Cargo tests (not a game build)."""
import argparse
import pathlib
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]
URL = "https://github.com/horizon-rust/horizon.git"


def run(*args, cwd=None, capture=False):
    return subprocess.run(args, cwd=cwd, check=True, text=True,
                          stdout=subprocess.PIPE if capture else None).stdout


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=pathlib.Path,
                        help="Use an existing, trusted pinned source workspace instead of downloading")
    args = parser.parse_args()
    revision = tomllib.loads((ROOT / "horizon-mod.toml").read_text())["native"]["horizon"]
    sdk = ROOT / ".horizon/sdk/api"
    if args.source:
        source = args.source.resolve()
        if not (source / "crates/horizon-mod-api/Cargo.toml").is_file():
            parser.error("--source must be the Horizon workspace root, not its API crate")
        if sdk.exists() or sdk.is_symlink():
            if sdk.resolve() != source:
                parser.error(f"{sdk} already exists; refusing to replace it")
        else:
            sdk.parent.mkdir(parents=True, exist_ok=True)
            sdk.symlink_to(source, target_is_directory=True)
        print("Using caller-supplied SDK. Caller must verify its revision:", revision)
        return
    if sdk.is_symlink():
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
