#!/usr/bin/env python3
"""Downloads the models of cars, boats and the scooter that are listed in assets/cars.json.
Their makers put them on Sketchfab under CC BY 4.0, and Objaverse, a collection by the
Allen Institute for AI, hands them out without an account. ASSETS.md names their makers,
and says where the other four cars come from. Files that are already here and intact are
left alone, and what arrives has to match the list.
Run it from anywhere: scripts/fetch-cars.py [ID...]"""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOWNLOADS = ROOT / "assets" / "downloads" / "cars"
SITE = "https://huggingface.co/datasets/allenai/objaverse/resolve/main/glbs"
AGENT = "asset-fetch/1.0 (command line)"
# More than this at once needs the user's word first.
LIMIT = 500_000_000


def intact(path, source):
    if not path.is_file() or path.stat().st_size != source["size"]:
        return False
    return hashlib.sha1(path.read_bytes()).hexdigest() == source["sha1"]


def main():
    sources = json.loads((ROOT / "assets" / "cars.json").read_text())
    if chosen := set(sys.argv[1:]):
        sources = [source for source in sources if source["id"] in chosen]
    for source in sources:
        name = f"{source['id']}/{source['part']}/{source['model']}"
        if not re.fullmatch(r"[a-z]+/\d{3}-\d{3}/[0-9a-f]{32}", name):
            sys.exit(f"unexpected name: {name}")
    missing = [(DOWNLOADS / it["id"] / "model.glb", it) for it in sources]
    missing = [(path, it) for path, it in missing if not intact(path, it)]
    total = sum(it["size"] for _, it in missing)
    print(f"{len(missing)} files to download, {total / 1e6:.0f} MB")
    if total > LIMIT:
        sys.exit("That is more than 500 MB, so ask first, or name some of the models.")
    if not missing:
        return
    lines = []
    for path, it in missing:
        path.parent.mkdir(parents=True, exist_ok=True)
        lines.append(f'url = "{SITE}/{it["part"]}/{it["model"]}.glb"\noutput = "{path}"\n')
    command = ["curl", "--parallel", "--parallel-max", "4", "-sS", "--fail", "--location"]
    command += ["--proto", "=https", "--proto-redir", "=https"]
    command += ["--retry", "3", "--max-time", "600", "-A", AGENT, "--config", "-"]
    subprocess.run(command, input="".join(lines), text=True, check=True)
    broken = [str(path) for path, it in missing if not intact(path, it)]
    if broken:
        sys.exit("These files arrived broken: " + ", ".join(broken))
    print("all of them arrived intact")


if __name__ == "__main__":
    main()
