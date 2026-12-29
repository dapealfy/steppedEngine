"""Makes the player's character from the models that came from Tripo: the body, a sleeveless shirt,
shorts and a shoe, which lie in assets/downloads/tripo. Later on he gets another shirt: see below.
With `PLAYER_BODY=meshy` in front of the command his body is the one that the user made with Meshy from
a picture of him in a T-pose: see further below.

    python3 -I scripts/character/player/make.py WORK [--shirt blue|none] [--go-on] [--from STEP] [--out FILE.glb]

WORK is a folder outside of the project with room for 1.5 GB, where the steps keep what they have
worked out. With --go-on whatever has been done there stays as it is, after a step has failed. With
--from that step runs again, and all that builds on it: `--from clothpaint` after changing the
colours of the clothes there, for example. The character goes to assets/people/kupang.glb, or to
FILE.glb. After that he gets his moves, and both are packed for the game:

    python3 -I scripts/character/capture.py assets/people/kupang.glb assets/downloads/moves
    cargo run --release -p studio-assets --bin prepare-assets -- people

His clothes can come from another folder of assets/downloads than `tripo`: with `PLAYER_CLOTHES=meshy` in
front of the command, player-shirt.glb, player-shorts.glb and player-shoe.glb are taken from
assets/downloads/meshy, and keep the colours that they came with instead of being painted charcoal and
black. `--from garment-shorts` is enough for that in a WORK where he is finished, once the files
log/garment-shirt.done, thin-shirt.done, garment-shoe.done, thin-shoe.done and fit-shoe.done are gone.
What he wears now came like this: see meshy.json.

With `PLAYER_BODY=meshy` his body comes from assets/downloads/meshy: rafael-body-8k.glb is the mesh with a
sharp picture of his skin, rafael-body-4k.glb the same mesh with the colours that the user chose, and
rafael-body-rigged.glb a lighter copy with Meshy's joints. meshy.py brings him from the T-pose into the pose in
which the player's skeleton rests, with arms as long as its bones; from there on the steps are the same, but
his skin, his brows, his beard and his lips are his own. That needs a WORK of its own. `PLAYER_BULK=1.5` in front
of the command makes him half as much again stronger than he is without it (1), and 0 leaves him as the model came:
muscles.py has every muscle. `--from meshy` does it again for all that builds on his body.

With --shirt blue he wears the light blue shirt that Pak Gede gives him in the first chapter, and all
else stays as it is. WORK has to be a folder where he is finished in his sleeveless one: only the steps
of the shirt run again, in WORK/blue. This one is made of a shirt from the streets,
assets/downloads/npcs/outfits/m-batik-shirt.glb, of which only the shape is left: measure.py cuts it to
his measure, drape.py lays it on him, and its colour, seams and buttons are new. It goes to
assets/people/kupang-shirt.glb, moves like kupang.glb and needs no moves of its own.

With --shirt none he wears nothing but his briefs, and all of his skin is there. That is the body below what he
buys in the shops, in any mix: it goes to assets/people/wardrobe/kupang.glb, see scripts/character/wardrobe. It
is made in WORK/bare, out of a WORK where he is finished as well.

The new body stands on the bones of the old character, so that all recordings of kupang-moves.glb
fit him, and he has the old eyes, beard and brows. That is why assets/people/kupang.blend and
assets/people/reference/kupang-original.glb are needed as well. His clothes are drawn as a part of
his skin, in the places of its picture that are free because the skin below them is left out.

His lips are cut apart, with teeth, gums and a tongue behind them, and he gets lashes. How his face
moves goes into the file as morph targets with names: he shuts his eyes (`shut`, of which `glide` is
the part that keeps the lids on the balls), opens his mouth, smiles or is sad, raises or knits his
brows, and makes his lips round. How far each goes lies in face.py: `--from face` after changing it.

The names of the steps are below, with what each builds on. One alone, to look closer:

    PLAYER_WORK=WORK PLAYER_LOOK=1 Blender -b --factory-startup -P scripts/character/player/hide.py

PLAYER_LOOK=1 puts pictures of the arrays into WORK/look. BLENDER=/path/to/blender takes another one
than the installed. What a step has printed is in WORK/log.
"""

import os
import shutil
import subprocess
import sys
import time
from concurrent.futures import FIRST_COMPLETED, ThreadPoolExecutor, wait

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
BLENDER = os.environ.get("BLENDER", "/Applications/Blender.app/Contents/MacOS/Blender")
# Each needs up to 2 GB of memory, and most have to wait for each other anyway.
AT_ONCE = 2
NEEDED = (
    "assets/downloads/tripo/player-body.glb",
    "assets/downloads/tripo/player-shirt.glb",
    "assets/downloads/tripo/player-shorts.glb",
    "assets/downloads/tripo/player-shoe.glb",
    "assets/people/kupang.blend",
    "assets/people/reference/kupang-original.glb",
)

BODY = os.environ.get("PLAYER_BODY", "tripo")
MESHY_NEEDS = (
    "assets/downloads/meshy/rafael-body-4k.glb",
    "assets/downloads/meshy/rafael-body-8k.glb",
    "assets/downloads/meshy/rafael-body-rigged.glb",
)

# What a step is called, its script with the words it gets, and which steps come before it.
STEPS = {
    # the body
    "old": (("old",), ()),
    "model": (("model",), ()),
    "light": (("light", "full"), ("model",)),
    "fingers": (("fingers",), ("old", "light")),
    "register": (("register",), ("fingers",)),
    "fine": (("fine",), ("register",)),
    "hands": (("hands",), ("fingers",)),
    "cut": (("cut",), ("hands",)),
    "light-cut": (("light", "cut"), ("cut",)),
    "thin": (("thin",), ("light-cut",)),
    "stand": (("stand",), ("thin",)),
    "rig": (("rig",), ("stand", "fine")),
    "daylight": (("daylight",), ("rig",)),
    "wide": (("wide",), ("daylight",)),
    # its picture and its hair
    "charts": (("charts",), ("rig",)),
    "unwrap": (("unwrap",), ("charts",)),
    "bake": (("bake",), ("unwrap",)),
    "texels": (("texels",), ("unwrap",)),
    "paint": (("paint",), ("bake", "texels")),
    "gutter": (("gutter",), ("paint",)),
    "strands": (("strands",), ("unwrap", "daylight")),
    # the clothes
    "dress": (("dress",), ("wide",)),
    "garment-shirt": (("garment", "shirt"), ()),
    "garment-shorts": (("garment", "shorts"), ()),
    "garment-shoe": (("garment", "shoe"), ()),
    "thin-shirt": (("thincloth", "shirt"), ("garment-shirt",)),
    "thin-shorts": (("thincloth", "shorts"), ("garment-shorts",)),
    "thin-shoe": (("thincloth", "shoe"), ("garment-shoe",)),
    "fit-shoe": (("fitshoe",), ("thin-shoe", "old")),
    "fit-shorts": (("fitcloth", "shorts"), ("thin-shorts", "dress")),
    "fit-shirt": (("fitcloth", "shirt"), ("thin-shirt", "fit-shorts")),
    "hide": (("hide",), ("fit-shirt", "fit-shoe", "unwrap")),
    "lids": (("lids",), ("hide",)),
    "clothlay": (("clothlay",), ("lids",)),
    "bake-shirt": (("clothbake", "shirt"), ("clothlay",)),
    "bake-shorts": (("clothbake", "shorts"), ("clothlay",)),
    "clothpaint": (("clothpaint",), ("bake-shirt", "bake-shorts", "gutter")),
    "bands": (("bands",), ("clothpaint",)),
    # his face, which moves
    "mouth": (("mouth",), ("lids",)),
    "face": (("face",), ("mouth", "old")),
    # all together
    "shade": (("shade",), ("face", "bands")),
    "write": (("write", "WORK/kupang.glb"), ("shade", "strands")),
}
# Meshy's body comes in another way, and its skin is painted from its own two pictures.
MESHY_STEPS = {
    "old": (("old",), ()),
    "skins": (("meshyskin",), ()),
    "meshy": (("meshy",), ("old", "skins")),
    "fine": (("fine",), ("meshy",)),
    "thin": (("thin",), ("meshy",)),
    "rig": (("rig",), ("thin", "fine")),
    "bake-sharp": (("bake", "colour8", "baked8"), ("unwrap",)),
    "paint": (("ownpaint",), ("bake", "bake-sharp", "texels")),
    "lids": (("ownlids",), ("hide", "paint")),
}
TRIPO_ONLY = ("model", "light", "fingers", "register", "hands", "cut", "light-cut", "stand")
# The same for the blue shirt.
BLUE_STEPS = {
    "garment-shirt": (("garment", "shirt"), ()),
    "tailor": (("tailor",), ("garment-shirt",)),
    "drape": (("drape",), ("tailor",)),
    "wear": (("wear",), ("drape",)),
    "hide": (("hide",), ("wear",)),
    "lids": (("lids",), ("hide",)),
    "clothlay": (("clothlay",), ("lids",)),
    "shirtpaint": (("shirtpaint",), ("clothlay",)),
    "mouth": (("mouth",), ("lids",)),
    "face": (("face",), ("mouth",)),
    "shade": (("shade",), ("face", "shirtpaint")),
    "write": (("write", "WORK/kupang.glb"), ("shade",)),
}
BLUE_NEEDS = ("assets/downloads/npcs/outfits/m-batik-shirt.glb",)
# And with nothing on.
BARE_STEPS = {
    "hide": (("hide",), ()),
    "lids": (("ownlids" if BODY == "meshy" else "lids",), ("hide",)),
    "clothpaint": (("clothpaint",), ()),
    "mouth": (("mouth",), ("lids",)),
    "face": (("face",), ("mouth",)),
    "shade": (("shade",), ("face",)),
    "write": (("write", "WORK/kupang.glb"), ("shade", "clothpaint")),
}
# What these steps make anew. All else in their folder leads to where he wears the other shirt.
ANEW = {
    "blue", "bare", "clothes", "log", "look", "hide.npz", "lids.npz", "mouth.npz", "face.npz", "clothlay.npz", "painted_dressed.npz",
    "alpha_dressed.npy", "bands.npz", "shade.npz", "skin.png", "kupang.glb",
}


def second_folder(work, name):
    """The folder for another outfit in the one where he is finished in the first."""
    if not os.path.exists(mark(work, "write")):
        raise SystemExit(f"he is not finished in {work}: first make him without --shirt")
    folder = os.path.join(work, name)
    os.makedirs(os.path.join(folder, "clothes", "shirt"), exist_ok=True)
    here = [it for it in os.listdir(work) if it not in ANEW] + [f"clothes/{it}" for it in os.listdir(f"{work}/clothes") if it != "shirt"]
    for it in here:
        if not os.path.lexists(os.path.join(folder, it)):
            os.symlink(os.path.join(work, it), os.path.join(folder, it))
    return folder


def run(steps, step, work, more):
    """One step in a Blender of its own."""
    began = time.time()
    (script, *words), _ = steps[step]
    words = [it.replace("WORK", work) for it in words]
    command = [BLENDER, "-b", "--factory-startup", "--python-exit-code", "1", "-P", os.path.join(HERE, f"{script}.py"), "--", *words]
    done = subprocess.run(
        command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, env={**os.environ, "PLAYER_WORK": work, **more}
    )
    with open(os.path.join(work, "log", f"{step}.txt"), "w") as log:
        log.write(done.stdout)
    if done.returncode:
        raise SystemExit(f"{step} failed:\n{done.stdout[-3000:]}")
    open(mark(work, step), "w").close()
    return time.time() - began


def mark(work, step):
    """The empty file that says that a step has been done."""
    return os.path.join(work, "log", f"{step}.done")


def after(steps, step):
    """This step and all that build on it."""
    found = {step}
    while more := {it for it, (_, before) in steps.items() if found & set(before)} - found:
        found |= more
    return found


def main():
    words = sys.argv[1:]
    if not words or words[0].startswith("-"):
        raise SystemExit(__doc__)
    work, words = os.path.abspath(words[0]), words[1:]
    steps, needed, more, name = STEPS, NEEDED, {}, "kupang.glb"
    if BODY == "meshy":
        steps = {**{it: how for it, how in STEPS.items() if it not in TRIPO_ONLY}, **MESHY_STEPS}
        needed = (*NEEDED[1:], *MESHY_NEEDS)
    if "--shirt" in words:
        number = words.index("--shirt")
        shirt = "".join(words[number + 1:number + 2])
        if shirt not in ("blue", "none"):
            raise SystemExit("the only other shirt is the blue one: --shirt blue, or --shirt none")
        del words[number:number + 2]
        more = {"PLAYER_SHIRT": shirt, "PLAYER_FIRST": work}
        if shirt == "none":
            steps, needed, name = BARE_STEPS, (), os.path.join("wardrobe", "kupang.glb")
        else:
            steps, needed, name = BLUE_STEPS, BLUE_NEEDS, "kupang-shirt.glb"
            if BODY == "meshy":
                steps = {**steps, "lids": (("ownlids",), ("hide",))}
        work = second_folder(work, "blue" if shirt == "blue" else "bare")
    out, again = os.path.join(ROOT, "assets", "people", name), set(steps)
    while words:
        if words[0] == "--out" and len(words) > 1:
            out = os.path.abspath(words[1])
        elif words[0] == "--from" and len(words) > 1 and words[1] in steps:
            again = after(steps, words[1])
        elif words[0] == "--go-on":
            again, words = set(), ["", *words]
        else:
            raise SystemExit(f"what is {' '.join(words[:2])}? The steps are {', '.join(steps)}")
        words = words[2:]
    if lacking := [it for it in needed if not os.path.exists(os.path.join(ROOT, it))]:
        raise SystemExit(f"there is no {' and no '.join(lacking)}")
    for folder in ("log", "look"):
        os.makedirs(os.path.join(work, folder), exist_ok=True)
    done = {it for it in steps if it not in again and os.path.exists(mark(work, it))}
    todo, running, began = set(steps) - done, {}, time.time()
    for step in todo:
        if os.path.exists(mark(work, step)):
            os.remove(mark(work, step))
    with ThreadPoolExecutor(AT_ONCE) as pool:
        while todo or running:
            for step in [it for it in steps if it in todo and set(steps[it][1]) <= done]:
                todo.remove(step)
                running[pool.submit(run, steps, step, work, more)] = step
            for it in wait(running, return_when=FIRST_COMPLETED).done:
                step = running.pop(it)
                try:
                    print(f"{step}: {it.result():.0f} s", flush=True)
                except SystemExit:
                    # What waits for its turn does not begin any more.
                    pool.shutdown(wait=True, cancel_futures=True)
                    raise
                done.add(step)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    shutil.copyfile(os.path.join(work, "kupang.glb"), out)
    print(f"done in {(time.time() - began) / 60:.1f} minutes: {out}")


if __name__ == "__main__":
    main()
