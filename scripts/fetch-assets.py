#!/usr/bin/env python3
"""Downloads the textures and models listed in assets/sources.json from Poly
Haven, through its API. Everything there is CC0. Files that are already here and
intact are left alone. Run it from anywhere: scripts/fetch-assets.py [ID...]"""

import hashlib
import json
import subprocess
import sys
from pathlib import Path, PurePosixPath
from urllib.parse import urlparse

ROOT = Path(__file__).resolve().parent.parent
DOWNLOADS = ROOT / "assets" / "downloads"
AGENT = "Terrain Studio"
# More than this at once needs the user's word first.
LIMIT = 500_000_000


def ask(asset):
    """What files there are for an asset."""
    url = f"https://api.polyhaven.com/files/{asset}"
    command = ["curl", "-sS", "--fail", "--max-time", "90", "-A", AGENT, url]
    return json.loads(subprocess.run(command, check=True, capture_output=True).stdout)


def wanted(source):
    """The files of one asset, as pairs of a name and what the API says about it."""
    files, size = ask(source["id"]), source["resolution"]
    if source["kind"] == "texture":
        for name in source["maps"]:
            yield f"{name}.jpg", files[name][size]["jpg"]
    else:
        model = files["gltf"][size]["gltf"]
        yield "model.gltf", model
        yield from model["include"].items()
        # The JPEGs in a model have no room for transparency, so it comes on its own.
        if "alpha" in source:
            yield "alpha.png", files[source["alpha"]][size]["png"]


def place(folder, name):
    path = PurePosixPath(name)
    if path.is_absolute() or ".." in path.parts:
        sys.exit(f"{name} leads out of its folder")
    return folder / path


def intact(path, about):
    return path.is_file() and hashlib.md5(path.read_bytes()).hexdigest() == about["md5"]


def main():
    sources = json.loads((ROOT / "assets" / "sources.json").read_text())
    if chosen := set(sys.argv[1:]):
        sources = [source for source in sources if source["id"] in chosen]
    missing = []
    for source in sources:
        for name, about in wanted(source):
            url = urlparse(about["url"])
            if url.scheme != "https" or not (url.hostname or "").endswith(".polyhaven.org"):
                sys.exit(f"unexpected address: {about['url']}")
            path = place(DOWNLOADS / source["id"], name)
            if not intact(path, about):
                missing.append((path, about))
    total = sum(about["size"] for _, about in missing)
    print(f"{len(missing)} files to download, {total / 1e6:.0f} MB")
    if total > LIMIT:
        sys.exit("That is more than 500 MB, so ask first, or name some of the assets.")
    if not missing:
        return
    lines = []
    for path, about in missing:
        path.parent.mkdir(parents=True, exist_ok=True)
        lines.append(f'url = "{about["url"]}"\noutput = "{path}"\n')
    command = ["curl", "--parallel", "--parallel-max", "4", "-sS", "--fail"]
    command += ["--retry", "3", "--max-time", "600", "-A", AGENT, "--config", "-"]
    subprocess.run(command, input="".join(lines), text=True, check=True)
    broken = [str(path) for path, about in missing if not intact(path, about)]
    if broken:
        sys.exit("These files arrived broken: " + ", ".join(broken))
    print("all of them arrived intact")


if __name__ == "__main__":
    main()
