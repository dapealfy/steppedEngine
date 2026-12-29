#!/usr/bin/env python3
"""Turns models into props: the boats, benches, crates and bags that stand in the game.

    scripts/props/make.py                  makes every prop again whose model or recipe has changed
    scripts/props/make.py bench ferry      makes these
    scripts/props/make.py add fridge fridge.glb high=2.1 turn=90
                                           takes a new model in and makes it
    scripts/props/make.py look fridge      pictures a model as it came from all sides: shots/props/fridge.png
    scripts/props/make.py build helmet     builds a model that is made by hand, and makes it: models/helmet.py says how
    scripts/props/make.py take fan ceiling_fan high=0.5
                                           makes a prop of a free model that scripts/fetch-assets.py has downloaded

Then `cargo run --release --bin prepare-assets -- props` packs all of them into assets/library/props.pack,
and `Prop` in crates/town/src/props.rs has to know the name.

A model is a GLB of any size, with colours, roughness and metal. It lies in assets/downloads/props/NAME.glb,
which is not part of the repository. Tripo has made most of them, and some are free ones from Poly Haven. Those made by hand are a script in models/, which
builds them inside of Blender; what they have in common is in models/shape.py. What it takes to make a prop of a
model stands in recipes/NAME.json:

    wide, long or high   how many metres it measures from left to right, from front to back or upwards: one of them
    turn                 degrees about the upright axis that bring its front to where Blender's -y points, which is
                         +z in the game. In the first picture of `look` its front should look at you
    tilt                 [["x", 90], ...]: turns before that, for a model that lies on its side
    water                how many metres of it are below the water, for things that float
    sink                 how many metres of it are in the ground
    triangles            how many the finest version has: 12000 if nothing is said
    side                 pixels along each side of its picture: 1024 if nothing is said, or 512 or 2048
    boxes                how many boxes at most are solid for people and cars: 3 if nothing is said, 0 for none
    solid                [[[x, y, z], [x, y, z]], ...]: these boxes instead, in metres and with y up, for things like
                         a rack, in which there is more air than wood
    cut                  [[[x, y, z], [x, y, z]], ...]: what lies in these boxes goes, in metres and Blender's axes
    stretch              [["x", from, to, more], ...]: makes what lies between two places longer by so many metres
    lid                  [height above the water, half width]: closes an open boat, so that no sea is seen inside
    dye                  [[r, g, b], [r, g, b]]: what has the first colour gets the second one, from 0 to 255
    colour, bright       a colour of our own instead of the model's, and how much brighter it gets
    stone                {"colour": [r, g, b], "dirt": 1, "moss": 1, "keeps": 0}: the thing is of old stone, black with algae
                         and green with moss. See aged.py
    rough, metal         [from, to]: into which range its roughness goes. metal: the same everywhere
    made                 "by hand": models/NAME.py builds it, in metres and turned the right way
    script               the name of that script if it builds several models, such as all the fish
    from                 the free model it is made of: assets/downloads/FROM/model.gltf
    like                 another prop that is made of the same model
    without              names of materials: what is made of them goes, such as the glass over the face of a clock
    wipe                 [[picture, [left, top, right, bottom], [left, top]], ...]: covers a part of one of its
                         pictures, such as the name of a maker, with another part of it as large. "turned" at the end
                         turns that by half a circle
    beside               how far, in metres, NAME.low.glb may lie beside NAME.glb, where it is much plainer
    stays                true: its origin stays where it was built, for what somebody holds. Or else it is the middle
                         of its foot
    rows                 for goods on a board: {"count": [across, deep, up], "apart": the same in metres, "loose": metres,
                         "turn": degrees, "gone": [[one, back, level], ...]}. The same thing stands there so many
                         times, and all of them share one picture. See `beside_each_other` in bake.py
    shares, least        how many triangles the versions have, as shares of the finest, and how many at least: for
                         something as plain as a tin, of which there are many
    tripo                where it comes from, for the record

The results are assets/town/props/NAME.prop with the versions for all distances and their pictures, and NAME.json
with its size and its solid boxes. It takes Blender half a minute to two minutes for each.
"""

import json
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
RECIPES = HERE / "recipes"
DOWNLOADS = ROOT / "assets/downloads"
MODELS = DOWNLOADS / "props"
PROPS = ROOT / "assets/town/props"
BLENDER = "/Applications/Blender.app/Contents/MacOS/Blender"


def blender(script, *words):
    """Runs a script inside of Blender and returns the lines that are its own."""
    command = [BLENDER, "-b", "--factory-startup", "--python-exit-code", "1", "-P", str(HERE / script), "--", *map(str, words)]
    done = subprocess.run(command, capture_output=True, text=True)
    lines = [it for it in done.stdout.splitlines() if it.startswith(("  ", "index: ")) or "triangles" in it]
    print("\n".join(it for it in lines if not it.startswith("index: ")), flush=True)
    if done.returncode:
        sys.exit(done.stdout[-2000:] + done.stderr[-2000:])
    return lines


def model_of(name, recipe):
    return DOWNLOADS / recipe["from"] / "model.gltf" if "from" in recipe else MODELS / f"{recipe.get('like', name)}.glb"


def make(name):
    print(name, flush=True)
    recipe = json.loads((RECIPES / f"{name}.json").read_text())
    words = json.dumps({key: value for key, value in recipe.items() if key not in ("about", "tripo", "from", "like")})
    lines = blender("bake.py", name, model_of(name, recipe), words, PROPS)
    index = next(it for it in lines if it.startswith("index: "))
    (PROPS / f"{name}.json").write_text(json.dumps(json.loads(index[7:]), separators=(", ", ": ")) + "\n")


def build(name):
    """Builds a model that is made by hand, and makes a prop of it."""
    MODELS.mkdir(parents=True, exist_ok=True)
    print(name, flush=True)
    script = json.loads((RECIPES / f"{name}.json").read_text()).get("script", name)
    blender(f"models/{script}.py", MODELS / f"{name}.glb")
    make(name)


def stale(name):
    made = PROPS / f"{name}.prop"
    recipe = RECIPES / f"{name}.json"
    sources = [recipe, model_of(name, json.loads(recipe.read_text()))]
    return sources[1].exists() and (not made.exists() or made.stat().st_mtime < max(it.stat().st_mtime for it in sources))


def add(name, model, *words):
    MODELS.mkdir(parents=True, exist_ok=True)
    if Path(model).resolve() != (MODELS / f"{name}.glb").resolve():
        shutil.copyfile(model, MODELS / f"{name}.glb")
    note(name, {"about": f"{name}, from {Path(model).name}"}, words)
    make(name)


def take(name, model, *words):
    note(name, {"about": f"{name}, from Poly Haven", "from": model}, words)
    make(name)


def note(name, first, words):
    """Writes the recipe, or changes what is in it already."""
    path = RECIPES / f"{name}.json"
    recipe = json.loads(path.read_text()) if path.exists() else first
    for word in words:
        key, value = word.split("=", 1)
        recipe[key] = json.loads(value)
    if not {"wide", "long", "high"} & recipe.keys():
        sys.exit("say how large it is: wide=, long= or high= so many metres")
    path.write_text(json.dumps(recipe, indent=1, ensure_ascii=False) + "\n")


def look(name):
    path = RECIPES / f"{name}.json"
    recipe = json.loads(path.read_text()) if path.exists() else {}
    sheet = ROOT / f"shots/props/{name}.png"
    sheet.parent.mkdir(parents=True, exist_ok=True)
    blender("look.py", sheet, model_of(name, recipe), recipe.get("turn", 0))
    print(sheet)


def main():
    first, *rest = sys.argv[1:] or [""]
    if first == "add":
        add(*rest)
    elif first == "take":
        take(*rest)
    elif first == "build":
        for name in rest:
            build(name)
    elif first == "look":
        for name in rest:
            look(name)
    else:
        for name in sys.argv[1:] or sorted(it.stem for it in RECIPES.glob("*.json") if stale(it.stem)):
            make(name)


main()
