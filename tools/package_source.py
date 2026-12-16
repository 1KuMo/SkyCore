#!/usr/bin/env python3
"""Create a deterministic, source-only archive of a clean Git commit."""
import argparse
import gzip
import io
import pathlib
import subprocess
import tarfile

ROOT = pathlib.Path(__file__).resolve().parents[1]


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=pathlib.Path, default=ROOT / "dist")
    args = parser.parse_args()
    if git("status", "--porcelain").strip():
        parser.error("Commit or set aside changes first; never package a dirty working tree")
    subprocess.run(["python3", str(ROOT / "tools/check_repo.py")], check=True)
    commit = git("rev-parse", "HEAD").decode().strip()
    stamp = int(git("show", "-s", "--format=%ct", "HEAD"))
    prefix = f"SkyCore-{commit[:12]}"
    args.output.mkdir(parents=True, exist_ok=True)
    output = args.output / f"{prefix}.tar.gz"
    with output.open("wb") as raw, gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as zipped:
        with tarfile.open(fileobj=zipped, mode="w") as archive:
            for name in sorted(filter(None, git("ls-files", "-z").decode().split("\0"))):
                payload = git("show", f"HEAD:{name}")
                entry = tarfile.TarInfo(f"{prefix}/{name}")
                entry.size = len(payload)
                entry.mtime = stamp
                entry.mode = 0o644
                archive.addfile(entry, io.BytesIO(payload))
    print(output)


if __name__ == "__main__":
    main()
