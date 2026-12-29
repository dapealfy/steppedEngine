#!/usr/bin/env python3
"""Draws the adverts of the LED screens on the streets, picture by picture:

    scripts/make-screens.py [sheet FILE] [NAME ...]

The pictures go to assets/downloads/screens/NAME, and `cargo run --release -p studio-assets
--bin prepare-assets -- screens` packs them. With `sheet` it only draws ten moments of each
advert next to each other. What was filmed in Blender has to be there first:

    Blender -b -P scripts/screens/film.py -- [NAME ...]

An advert may be as long as it likes, but not shorter than five seconds."""

import shutil
import sys
from multiprocessing import Pool
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from screens.adverts import ADVERTS
from screens.motion import RATE, ROOT, TALL, WIDE

OUT = ROOT / "assets" / "downloads" / "screens"
SHORTEST = 5.0


def make(name):
    seconds, draw = ADVERTS[name]
    if seconds < SHORTEST:
        raise SystemExit(f"{name} is only {seconds} s long: no advert is shorter than {SHORTEST} s")
    draft = OUT / f"{name}.part"
    shutil.rmtree(draft, ignore_errors=True)
    draft.mkdir(parents=True)
    count = round(seconds * RATE)
    for number in range(count):
        draw(number / RATE).small().save(draft / f"{number:04}.jpg", quality=92, subsampling=0)
    shutil.rmtree(OUT / name, ignore_errors=True)
    draft.rename(OUT / name)
    return f"{name}: {count} pictures, {seconds} s"


def strip(name):
    seconds, draw = ADVERTS[name]
    row = Image.new("RGB", (10 * (WIDE + 4), TALL + 4), (90, 90, 90))
    for index in range(10):
        row.paste(draw(seconds * (index + 0.5) / 10).small(), (index * (WIDE + 4), 2))
    return row


def main():
    wanted = sys.argv[1:]
    sheet = Path(wanted[1]) if wanted[:1] == ["sheet"] else None
    names = (wanted[2:] if sheet else wanted) or list(ADVERTS)
    with Pool(3) as pool:
        if sheet:
            rows = pool.map(strip, names, 1)
            whole = Image.new("RGB", (rows[0].width, len(rows) * rows[0].height))
            for index, row in enumerate(rows):
                whole.paste(row, (0, index * row.height))
            whole.save(sheet)
        else:
            for line in pool.imap_unordered(make, names, 1):
                print(line, flush=True)


if __name__ == "__main__":
    main()
