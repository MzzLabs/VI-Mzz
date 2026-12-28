"""Reproduce the Stable MZZ 0.0.3 integration from pinned vendor archives."""
import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
SOURCE = "9b875d210161cca6fef400466d800b3280723732cf52f13eb8bcede1fca8b8c8"
UNIVERSAL = "eee480e0a40017ea2a8523c6638ce36a11c5576791c55975e8ad9da1ddc24048"
OVERRIDE = "c064ccb1683d1378bc10aca55439a761172e4e52a31f58047ea2f3e9bbf17ec6"


def check(data, expected, name):
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"SHA-256 mismatch: {name}")


def restore(z):
    inputs = json.loads((HERE / "inputs.json").read_text("utf8"))
    for name, digest in inputs.items():
        dest = (HERE.parent / name).resolve()
        dest.relative_to(HERE.parent)
        data = z.read("larp-more-better-0.6.3/" + name)
        check(data, digest, name)
        if dest.exists():
            check(dest.read_bytes(), digest, name)
        else:
            dest.parent.mkdir(parents=True, exist_ok=True)
            with dest.open("xb") as f:
                f.write(data)
    print("Verified build inputs:", len(inputs))


def pack(z, output):
    root = "larp-more-better-v0.6.3-universal/"
    manifest = HERE / "VI Mzz Engine.json"
    cfg = json.loads(manifest.read_text("utf8"))
    check(z.read(root + cfg["entrypoint"]), cfg["sha256"], "renderer")
    for name, digest in cfg["dependencies"].items():
        check(z.read(root + "bin/" + name), digest, name)
    patch = HERE / "mzz-local-shadows-063.json"
    check(patch.read_bytes(), OVERRIDE, patch.name)
    files = {manifest.name: manifest, "bin/shader_overrides/" + patch.name: patch}
    for name in ("mzz-003-stable.ini", "mzz-003-stable-fsr2x.ini"):
        files["mzz/" + name] = HERE / name
    with ZipFile(output, "x") as out:
        for item in z.infolist():
            if item.is_dir():
                continue
            name = item.filename.removeprefix(root)
            if name == item.filename or name in files:
                raise ValueError(item.filename)
            out.writestr(name, z.read(item))
        for name, path in files.items():
            out.writestr(name, path.read_bytes())
    with ZipFile(output) as out:
        bad = out.testzip()
        if bad:
            raise ValueError(bad)
    print("Verified renderer, override and dependencies:", len(cfg["dependencies"]))


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("action", choices=["pack", "restore"])
    p.add_argument("archive", type=Path)
    p.add_argument("output", nargs="?", type=Path)
    a = p.parse_args()
    if (a.action == "pack") != bool(a.output):
        p.error("only pack requires a new output ZIP path")
    with a.archive.open("rb") as stream:
        check(stream.read(), SOURCE if a.action == "restore" else UNIVERSAL, a.archive)
        with ZipFile(stream) as archive:
            if a.action == "restore":
                restore(archive)
            else:
                pack(archive, a.output)

