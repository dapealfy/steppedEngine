#!/usr/bin/env python3
"""Downloads the recordings listed in assets/sounds.json from the Internet Archive,
Wikimedia Commons and Freesound. All of them are in the public domain but the chant
of the kecak, whose makers have to be named wherever it is used. Files that are
already here and intact are left alone, and what arrives has to match the list.
Run it from anywhere: scripts/fetch-sounds.py [ID...]"""

import hashlib
import json
import subprocess
import sys
from pathlib import Path, PurePosixPath
from urllib.parse import unquote, urlparse

ROOT = Path(__file__).resolve().parent.parent
DOWNLOADS = ROOT / "assets" / "downloads" / "sounds"
HOSTS = {"archive.org", "upload.wikimedia.org", "cdn.freesound.org"}
AGENT = "asset-fetch/1.0 (command line)"
# More than this at once needs the user's word first.
LIMIT = 500_000_000


def place(source):
    """Where the file of a recording belongs."""
    url = urlparse(source["url"])
    if url.scheme != "https" or url.hostname not in HOSTS:
        sys.exit(f"unexpected address: {source['url']}")
    name = PurePosixPath(unquote(url.path)).name
    if not source["id"].replace("_", "").isalnum() or name in ("", ".", ".."):
        sys.exit(f"unexpected name: {source['id']}/{name}")
    return DOWNLOADS / source["id"] / name


def intact(path, source):
    if not path.is_file() or path.stat().st_size != source["size"]:
        return False
    return hashlib.sha1(path.read_bytes()).hexdigest() == source["sha1"]


def main():
    sources = json.loads((ROOT / "assets" / "sounds.json").read_text())
    if chosen := set(sys.argv[1:]):
        sources = [source for source in sources if source["id"] in chosen]
    missing = [(place(it), it) for it in sources]
    missing = [(path, it) for path, it in missing if not intact(path, it)]
    total = sum(it["size"] for _, it in missing)
    print(f"{len(missing)} files to download, {total / 1e6:.0f} MB")
    if total > LIMIT:
        sys.exit("That is more than 500 MB, so ask first, or name some of the sounds.")
    if not missing:
        return
    lines = []
    for path, it in missing:
        path.parent.mkdir(parents=True, exist_ok=True)
        lines.append(f'url = "{it["url"]}"\noutput = "{path}"\n')
    # The sites are run on donations, so one file after the other.
    command = ["curl", "-sS", "--fail", "--location", "--proto-redir", "=https"]
    command += ["--retry", "3", "--max-time", "600", "-A", AGENT, "--config", "-"]
    subprocess.run(command, input="".join(lines), text=True, check=True)
    broken = [str(path) for path, it in missing if not intact(path, it)]
    if broken:
        sys.exit("These files arrived broken: " + ", ".join(broken))
    print("all of them arrived intact")


if __name__ == "__main__":
    main()
