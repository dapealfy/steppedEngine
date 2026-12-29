"""Paints the clothes that the four chains sell, one picture for each, and writes the list of all that he can wear.

    /usr/bin/python3 scripts/character/wardrobe/paint.py [--size 1024] [ID ...]

The cuts have to be there before: tailor.py and shoes.py make them. What each garment looks like stands in looks/, one
file for each chain. The pictures go to assets/downloads/wardrobe, where prepare-assets finds them, and the list to
assets/people/wardrobe/clothes.json.
"""

import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from PIL import Image

import looks.sixty, looks.arigon, looks.trigger, looks.nirwana  # noqa: E401
from cloth import FOLDER, HERE, ROOT, Cloth, Cut
from looks import SOLD

# What nobody sells: he has it from the beginning, or somebody gives it to him.
OWN = [
    dict(id="tank-top", shown="Red Tank Top", sort="tee"),
    dict(id="blue-shirt", shown="Light Blue Shirt", sort="shirt"),
    dict(id="navy-shorts", shown="Navy Shorts", sort="shorts"),
    dict(id="white-shoes", shown="White Shoes", sort="shoes"),
]
SORTS = ("tee", "shirt", "shorts", "pants", "shoes")


def main():
    words = sys.argv[1:]
    size = int(words.pop(words.index("--size") + 1)) if "--size" in words else 0
    names = [it for it in words if it != "--size"]
    cuts = {it["cut"]: it for it in json.load(open(os.path.join(HERE, "cuts.json")))}
    listed = OWN + [
        dict(id=it["id"], shown=it["shown"], sort=cuts[it["cut"]]["sort"], price=it["price"], shop=it["shop"], cut=it["cut"])
        for it in sorted(SOLD, key=lambda it: SORTS.index(cuts[it["cut"]]["sort"]))
    ]
    assert len({it["id"] for it in listed}) == len(listed), "two garments have the same name"
    with open(os.path.join(ROOT, "assets", "people", "wardrobe", "clothes.json"), "w") as file:
        file.write("[\n" + ",\n".join("  " + json.dumps(it) for it in listed) + "\n]\n")
    # One cut after the other, since it takes a while to find out where each of its pixels lies.
    known, cut = None, None
    for it in sorted(SOLD, key=lambda it: it["cut"]):
        if names and it["id"] not in names:
            continue
        start = time.time()
        if known != it["cut"]:
            known, cut = it["cut"], Cut(it["cut"], size or (1024 if cuts[it["cut"]]["sort"] == "shoes" else 2048))
        cloth = Cloth(cut)
        it["paint"](cloth)
        Image.fromarray(cloth.finish()).save(os.path.join(FOLDER, it["id"] + ".png"), compress_level=1)
        print(f"{it['id']}: {time.time() - start:.1f} s", flush=True)


if __name__ == "__main__":
    main()
