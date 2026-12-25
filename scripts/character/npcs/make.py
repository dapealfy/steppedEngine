"""Makes the people in the streets and their clothes for the game, from the models that came
from Tripo and lie in assets/downloads/npcs/people and outfits.

    python3 -I scripts/character/npcs/make.py CACHE [bodies] [heads] [fit] [cut] [--only NAME ...] [--out OUT]

Without a step it does all of them, one after the other. CACHE is a folder outside of the
project with room for 1.1 GB, where later runs find what earlier ones have worked out. Whatever
a step builds on is worked out first if it is not there yet. What the game needs goes to
assets/downloads/npcs/parts, or to OUT. `prepare-assets -- crowd` packs it. The people of the
story and what they wear come from cast.py, which has to run after this.

bodies  the body that all men share and the one that all women share, and shoes for them
heads   everybody's head, with their hair and the picture of their skin
fit     puts the clothes onto the shared bodies, first what is worn below
cut     hangs the clothes on the bones and paints their pictures

All of it takes about eight minutes on a MacBook Air M2, and gives the same files every time. Up
to four Blenders run at once, which needs most of 8 GB of memory: nothing big should run beside
it. BLENDER=/path/to/blender takes another one than the installed.
"""

import os
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
DOWNLOADS = os.path.join(ROOT, "assets", "downloads", "npcs")
BLENDER = os.environ.get("BLENDER", "/Applications/Blender.app/Contents/MacOS/Blender")
STEPS = ("bodies", "heads", "fit", "cut")
AT_ONCE = 4
# What only the people of the story wear, which cast.py makes after this.
STORY = ("m-feather-shirt", "m-rider-jacket", "f-vest-blouse", "m-watchman-shirt", "m-club-polo")
# These hold two pieces in one model.
PAIRS = ("f-bikini-sport", "f-bikini-tropical")
# Whatever is worn below has to fit before tops do, which leave room for all of it.
BELOW = (
    "m-chinos", "m-jeans", "m-joggers", "m-cargo-shorts", "m-board-shorts",
    "f-jeans-dark", "f-linen-trousers", "f-denim-shorts", "f-midi-skirt",
)


def names(kind, only):
    """What there is of a kind, each with its pieces, which one Blender makes."""
    found = sorted(it[:-4] for it in os.listdir(os.path.join(DOWNLOADS, kind)) if it.endswith(".glb"))
    found = [it for it in found if it not in STORY and (only is None or it in only)]
    return [(f"{it}:0", f"{it}:1") if it in PAIRS else (it,) for it in found]


def blender(script, *words):
    """Runs one of the scripts beside this one, and tells what it has printed about its work."""
    began = time.time()
    command = [BLENDER, "-b", "--factory-startup", "--python-exit-code", "1", "-P", os.path.join(HERE, f"{script}.py"), "--", *words]
    run = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    if run.returncode:
        raise SystemExit(f"{script} {' '.join(words)} failed:\n{run.stdout[-4000:]}")
    print(f"{script} {' '.join(words[1:])[:110]}: {time.time() - began:.0f} s", flush=True)


def beside(jobs):
    """Does all of these beside each other, and stops if one of them fails."""
    with ThreadPoolExecutor(AT_ONCE) as pool:
        list(pool.map(lambda it: blender(*it), jobs))


def shared(script, before, things):
    """One job for each Blender, with every fourth of these things."""
    jobs = [[piece for it in things[first::AT_ONCE] for piece in it] for first in range(AT_ONCE)]
    beside([(script, *before, *it) for it in jobs if it])


def main():
    words = sys.argv[1:]
    if not words or words[0].startswith("-") or words[0] in STEPS:
        raise SystemExit(__doc__)
    cache, words = os.path.abspath(words[0]), words[1:]
    out = os.path.join(DOWNLOADS, "parts")
    if "--out" in words:
        at = words.index("--out")
        out = os.path.abspath(words[at + 1])
        del words[at : at + 2]
    only = words[words.index("--only") + 1 :] if "--only" in words else None
    steps = words[: words.index("--only")] if "--only" in words else words
    if unknown := [it for it in steps if it not in STEPS]:
        raise SystemExit(f"there is no step {unknown[0]}: they are {', '.join(STEPS)}")
    os.makedirs(cache, exist_ok=True)
    os.makedirs(out, exist_ok=True)
    people, clothes = names("people", only), names("outfits", only)
    if unknown := set(only or ()) - {it[0].split(":")[0] for it in people + clothes}:
        raise SystemExit(f"there is no model of {', '.join(sorted(unknown))} in {DOWNLOADS}")

    def there(name):
        return os.path.exists(os.path.join(cache, f"{name}.npz"))

    # What a step builds on comes first, if the cache does not hold it yet.
    steps = steps or list(STEPS)
    if "cut" in steps and "fit" not in steps and not all(there(f"fitted/{it}") for pair in clothes for it in pair):
        steps.insert(steps.index("cut"), "fit")
    if "bodies" not in steps and not (there("basis-female") and there("basis-male")):
        steps.insert(0, "bodies")
    for step in steps:
        if step == "bodies":
            for script, more in (("bodies", ()), ("basis", ()), ("rest", (out,))):
                beside([(script, cache, *more, sex) for sex in ("female", "male")])
        elif step == "heads":
            # The first of each sex finds out where the underwear is, for all others.
            firsts = [next((it for it in people if sex in it[0]), None) for sex in ("-f-", "-m-")]
            shared("heads", (cache, out), [it for it in firsts if it])
            shared("heads", (cache, out), [it for it in people if it not in firsts])
        elif step == "fit":
            sexes = {it[0][0] for it in clothes if it[0] not in BELOW}
            lacking = {(it,) for it in BELOW if it[0] in sexes and not there(f"fitted/{it}")}
            shared("fit", (cache,), sorted(lacking | {it for it in clothes if it[0] in BELOW}))
            shared("fit", (cache,), [it for it in clothes if it[0] not in BELOW])
        else:
            shared("clothes", (cache, out), clothes)
    print(f"done, in {out}")


if __name__ == "__main__":
    main()
