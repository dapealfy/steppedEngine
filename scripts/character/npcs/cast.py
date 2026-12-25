"""Makes the people of the story for the game: heads that are seen from one metre away, and the
clothes that nobody else wears. Their models came from Tripo and lie in assets/downloads/npcs/cast
and outfits.

    PYTHON -I scripts/character/npcs/cast.py CACHE [--only NAME ...] [--out OUT]

PYTHON is one with numpy and scipy. CACHE is that of make.py, which has to run before this. A head
goes through cast_heads.py, cast_flat.py and cast_heads.py again. Whoever has no model of their own is
made by cast_blend.py from those of others, who have to be made before, with a face from the streets and
hair from cast_hair.py: "made of" in cast.json says how. cast_mend.py closes the gaps that are left in some
of them. Whoever a head belongs to gets arms and hands from cast_arms.py and cast_hands.py. Clothes go
through cast_thin.py, fit.py, clothes.py, for some of them cast_folds.py, and cast_cloth.py. What the
foreman on the pier and the DJ wear is put together by cast_worn.py from clothes of the streets. Whoever
wears an open shirt gets a chest from cast_chest.py in the end. All of it takes about twenty minutes on a
MacBook Air M2, and up to 4 GB of memory. `prepare-assets -- crowd` packs it.
"""

import json
import os
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from make import DOWNLOADS, blender

HEADS = ("bobby", "udin", "tini", "nyoman", "togar", "gede", "komang", "kadek", "rusli", "lex")
CLOTHES = ("m-feather-shirt", "m-rider-jacket", "f-vest-blouse", "m-watchman-shirt", "m-club-polo", "m-rider-jacket-old", "m-undershirt", "m-dock-shorts", "m-linen-worn")
# What cast_cloth.py makes from the model of another garment.
ALIKE = ("m-rider-jacket-old",)
# What cast_worn.py makes from what people in the streets wear.
WORN = ("m-undershirt", "m-dock-shorts", "m-linen-worn")
# Those that hang loosely enough for folds of their own.
LOOSE = ("m-feather-shirt",)
# Whose chest one sees, and in what.
OPEN = {"bobby": "m-feather-shirt"}


with open(os.path.join(HERE, "cast.json")) as file:
    # Who is made from others.
    MADE = [name for name, it in json.load(file).items() if "made of" in it]
# Whose finished head cast_mend.py repairs.
MENDED = ("rusli", "lex")


def python(script, *words):
    """Runs one of the scripts that need scipy, which Blender has not."""
    began = time.time()
    run = subprocess.run([sys.executable, "-I", os.path.join(HERE, f"{script}.py"), *words], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if run.returncode:
        raise SystemExit(f"{script} {' '.join(words)} failed:\n{run.stdout[-4000:]}")
    print(f"{run.stdout.strip()}\n{script} {' '.join(words[2:])}: {time.time() - began:.0f} s", flush=True)


def main():
    words = sys.argv[1:]
    if not words or words[0].startswith("-"):
        raise SystemExit(__doc__)
    cache = os.path.abspath(words[0])
    out = os.path.abspath(words[words.index("--out") + 1]) if "--out" in words else os.path.join(DOWNLOADS, "parts")
    only = [it for it in words[words.index("--only") + 1 :] if it in HEADS + CLOTHES] if "--only" in words else HEADS + CLOTHES
    if not os.path.exists(os.path.join(cache, "basis-male.npz")):
        raise SystemExit("make.py has to run first, with the same CACHE")
    if any(it in HEADS for it in only) and not os.path.exists(os.path.join(cache, "cast", "arm.npz")):
        blender("cast_arms", cache)
    for name in only:
        if name in ALIKE:
            python("cast_cloth", cache, out, name)
            continue
        if name in WORN:
            python("cast_worn", cache, out, name)
            continue
        if name in MADE:
            python("cast_blend", cache, name)
        else:
            blender("cast_thin", cache, name)
        if name in CLOTHES:
            blender("fit", cache, name)
            blender("clothes", cache, out, name)
            if name in LOOSE:
                python("cast_folds", cache, name)
            python("cast_cloth", cache, out, name)
        else:
            python("cast_heads", cache, out, "mould", name)
            blender("cast_flat", cache, name)
            python("cast_heads", cache, out, "paint", name)
            if name in MENDED:
                python("cast_mend", out, name)
            python("cast_hands", cache, out, name)
    for name, shirt in OPEN.items():
        if name in only or shirt in only:
            python("cast_chest", cache, out, name)
    print(f"done, in {out}")


if __name__ == "__main__":
    main()
