#!/usr/bin/env python3
"""Downloads the recordings of people in motion that are listed in assets/moves.json, for
scripts/character/capture.py. They come from the motion capture database of Carnegie
Mellon University, mocap.cs.cmu.edu, as Bruce Hahne converted them to BVH, out of a copy
on GitHub. Their use is free, see ASSETS.md. Files that are already here and intact are
left alone, and what arrives has to match the list.
Run it from anywhere: scripts/fetch-moves.py [ID...]"""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DOWNLOADS = ROOT / "assets" / "downloads" / "moves"
SITE = "https://raw.githubusercontent.com/una-dinosauria/cmu-mocap/master/data"
AGENT = "asset-fetch/1.0 (command line)"
# More than this at once needs the user's word first.
LIMIT = 500_000_000


def intact(path, source):
    if not path.is_file() or path.stat().st_size != source["size"]:
        return False
    return hashlib.sha1(path.read_bytes()).hexdigest() == source["sha1"]


def main():
    sources = json.loads((ROOT / "assets" / "moves.json").read_text())
    if chosen := set(sys.argv[1:]):
        sources = [source for source in sources if source["id"] in chosen]
    for source in sources:
        if not re.fullmatch(r"\d+_\d+", source["id"]):
            sys.exit(f"unexpected name: {source['id']}")
    missing = [(DOWNLOADS / f"{it['id']}.bvh", it) for it in sources]
    missing = [(path, it) for path, it in missing if not intact(path, it)]
    total = sum(it["size"] for _, it in missing)
    print(f"{len(missing)} files to download, {total / 1e6:.0f} MB")
    if total > LIMIT:
        sys.exit("That is more than 500 MB, so ask first, or name some of the recordings.")
    if not missing:
        return
    DOWNLOADS.mkdir(parents=True, exist_ok=True)
    lines = []
    for path, it in missing:
        folder = f"{int(it['id'].split('_')[0]):03}"
        lines.append(f'url = "{SITE}/{folder}/{it["id"]}.bvh"\noutput = "{path}"\n')
    command = ["curl", "--parallel", "--parallel-max", "4", "-sS", "--fail", "--proto", "=https"]
    command += ["--retry", "3", "--max-time", "600", "-A", AGENT, "--config", "-"]
    subprocess.run(command, input="".join(lines), text=True, check=True)
    broken = [str(path) for path, it in missing if not intact(path, it)]
    if broken:
        sys.exit("These files arrived broken: " + ", ".join(broken))
    print("all of them arrived intact")


if __name__ == "__main__":
    main()
