#!/usr/bin/env python3
"""Build SkyCore through Horizon's official native pipeline, never plain cargo build."""
import argparse
import pathlib
import subprocess
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[1]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--launcher", default="horizon-launcher",
                        help="Path to a launcher compatible with the pinned Horizon revision")
    parser.add_argument("--instance", required=True, help="Existing Horizon instance name or ID")
    parser.add_argument("--trust-native-code", action="store_true",
                        help="Explicit consent: native code runs with your user permissions")
    args = parser.parse_args()
    if not args.trust_native_code:
        parser.error("Review the code first, then explicitly pass --trust-native-code")
    manifest = tomllib.loads((ROOT / "horizon-mod.toml").read_text())
    print("Pinned Horizon:", manifest["native"]["horizon"], flush=True)
    print("Building and selecting a native version for instance:", args.instance, flush=True)
    subprocess.run([args.launcher, "native-build", str(ROOT), "--instance", args.instance,
                    "--trust-native-code"], check=True)
    print("Build complete. Start the native version printed by the launcher, not the base Nightly.")


if __name__ == "__main__":
    main()
