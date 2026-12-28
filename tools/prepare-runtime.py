"""Restore only the binary prerequisites listed for a source snapshot."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys


def checked_path(root, key):
    parts = key.split("/")
    if not all(re.fullmatch(r"[a-zA-Z0-9._ +@()-]+", p) and p not in (".", "..", ".git") for p in parts):
        raise ValueError(f"Unsafe manifest entry {key!r}")
    item = root
    for part in parts:
        item /= part
        if item.is_symlink() or item.resolve() != item:
            raise ValueError(f"Indirect path {item}")
    return item


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def prepare(target, source, check):
    target = target.resolve(strict=True)
    metadata = json.loads(checked_path(target, "VERSION.json").read_bytes())
    pending = []
    for key, expected in metadata["external_files"].items():
        dest = checked_path(target, key)
        if dest.exists():
            if not dest.is_file() or digest(dest) != expected:
                raise ValueError(f"Unexpected existing file {key}")
            continue
        if source is None:
            raise ValueError(f"Missing file {key}")
        origin = checked_path(source, key)
        if not origin.is_file() or digest(origin) != expected:
            raise ValueError(f"Invalid source for {key}")
        pending.append((origin, dest, expected))
    for key, info in metadata["submodules"].items():
        import subprocess
        folder = checked_path(target, key)
        if not folder.is_dir():
            raise ValueError(f"Provide {key} at {info['revision']} first")
        for flag, expected in [(["rev-parse", "HEAD"], info["revision"]),
                               (["status", "--porcelain"], "")]:
            value = subprocess.check_output(["git", "-C", str(folder), *flag], text=True)
            if value.strip() != expected:
                raise ValueError(f"Check revision and local changes in {key}")
    if not check:
        for origin, dest, expected in pending:
            content = origin.read_bytes()
            if hashlib.sha256(content).hexdigest() != expected:
                raise ValueError(f"Source changed {origin}")
            dest.parent.mkdir(parents=True, exist_ok=True)
            with dest.open("xb") as stream:
                stream.write(content)
    print(metadata["version"], "verified", len(metadata["external_files"]),
          "would copy" if check else "copied", len(pending))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("target", type=Path, help="runtime/<version> in a working copy")
    cli.add_argument("--from-dir", type=Path, help="matching upstream or archive root")
    cli.add_argument("--check", action="store_true", help="validate only, no copies")
    args = cli.parse_args()
    try:
        prepare(args.target, args.from_dir.resolve(strict=True) if args.from_dir else None, args.check)
    except (OSError, ValueError, KeyError) as exc:
        sys.exit(str(exc))
