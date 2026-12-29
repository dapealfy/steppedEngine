#!/usr/bin/env python3
"""Draws what is printed in and around the mini markets, gas stations and restaurants, as
pages in assets/town/stores, and cuts the letters of their signs out as shapes
that stand out of the wall (signs.json there). It needs Pillow and numpy, and the
typefaces that make-signs.py uses. The results are kept in the repository. Whoever
names pages gets only those, and all of the letters."""

import json
import sys
from pathlib import Path

from banners import fastfood, outline, stores

OUT = Path(__file__).resolve().parent.parent / "assets" / "town" / "stores"
PAGES = stores.PAGES | fastfood.PAGES
SIGNS = stores.SIGNS | fastfood.SIGNS
SHARES = stores.SHARES | fastfood.SHARES


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[1:] or PAGES:
        page = PAGES[name]()
        assert page.size == (stores.SIDE, stores.SIDE), name
        page.save(OUT / f"{name}.jpg", quality=94, subsampling=0, optimize=True)
        print(name)
    signs = {name: {"share": SHARES[name], **outline.cut(draw())} for name, draw in SIGNS.items()}
    file = OUT / "signs.json"
    file.write_text(json.dumps(signs, separators=(",", ":")))
    for name, sign in signs.items():
        print(name, f"{sign['wide']:.2f} wide,", sum(len(it["triangles"]) // 3 for it in sign["layers"]), "triangles")
    print(f"{file.stat().st_size / 1e3:.0f} kB of letters")


if __name__ == "__main__":
    main()
