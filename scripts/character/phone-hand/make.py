"""Makes the right hand of the player's character that holds a phone in front of his eyes, as one sees it
from there: assets/people/hand/phone-hand.glb, with the parts `hand`, `phone` and `glass`.

The thumb rests on the button at the right side of the phone and leaves the page free. For pressing keys the
hand has five moves (shape keys) that bring it over the edge onto the glass: up, down, left, right and press.

    Blender -b --factory-startup --python-exit-code 1 -P scripts/character/phone-hand/make.py -- WORK [STEP ...]

WORK is a folder for what lies between the steps. Without a STEP all are done, one after the other:

    pose      how the joints are bent so that the hand holds the phone           pose.py, arm.py
    shape     the fine surface, pressed against the phone                        shape.py
    layout    how that surface lies in its pictures                              layout.py
    paint     colour, bumps and roughness of the skin                            skin.py
    write     the file for the game                                              phone.py, shade.py, glbfile.py

To try something out, HAND_PICTURES=512 makes small pictures (usually 2048 pixels wide and high) and
HAND_FILE=some/where.glb writes the file to another place.

The mesh of the arm is that of MakeHuman (CC0), which the Blender add-on MPFB brings along; the colour of
the skin is that of assets/people/kupang.glb. Everything else is worked out here. Lengths are in metres,
the origin is the middle of the phone's glass, x goes right, y up, and z towards the eyes.
"""

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
# In a folder of its own: the game takes every file in assets/people itself for a whole person.
OUT = os.environ.get("HAND_FILE", os.path.join(ROOT, "assets", "people", "hand", "phone-hand.glb"))
STEPS = ("pose", "shape", "layout", "paint", "write")
SIZE = int(os.environ.get("HAND_PICTURES", 2048))


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    work, steps = words[0], words[1:] or STEPS
    os.makedirs(work, exist_ok=True)
    for step in steps:
        began = time.time()
        globals()[step](work)
        print(f"== {step}: {time.time() - began:.1f} s", flush=True)


def path(work, name):
    return os.path.join(work, name)


def pose(work):
    import pose as P

    P.save(path(work, "pose.npz"))


def shape(work):
    import shape as S

    S.save(path(work, "pose.npz"), path(work, "shape.npz"))


def layout(work):
    import layout as L

    L.save(path(work, "shape.npz"), path(work, "layout.npz"), SIZE)


def paint(work):
    import skin as K

    K.save(path(work, "shape.npz"), path(work, "layout.npz"), work, SIZE)


def write(work):
    import finish as W

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    W.save(work, OUT)


if __name__ == "__main__":
    main()
