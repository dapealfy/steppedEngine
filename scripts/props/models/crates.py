"""A long crate of rough pine as goods come in, and its lid. There is dark foam in it, on which something can lie. What
is written on it is not what is in it.

Its long side looks along -y, and it stands on z = 0. The lid lies in its own frame: its hinge, along its back edge,
is the x axis, and it lies ahead of that.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, clouds, facing, mixed, noise  # noqa: E402
from parts import bar, box, curve, put, worn  # noqa: E402
from shape import begin, smooth  # noqa: E402
from solid import letters  # noqa: E402

# How long, deep and high it is without its lid, how thick its boards are, and where the foam in it ends.
LONG, DEEP, HIGH, THICK, FOAM = 1.08, 0.44, 0.30, 0.018, 0.232
LID = 0.020


def pine(at, faces, along, seed, ink=None):
    """Rough boards: rings and knots in the wood, grey from the weather, dirt in the corners. `along` is the axis that
    the board runs along, and `ink` tells how much paint lies on a place."""
    order = {0: (0, 1, 2), 1: (1, 0, 2), 2: (2, 0, 1)}[along]
    p = at[:, order] + [0.37 * seed, 0.11 * seed, 0.23 * seed]
    # The rings of the tree bend around knots.
    knots = [(0.23 * ((seed * 7 + it * 5) % 9) - 0.9, 0.018 * ((seed * 3 + it) % 5) - 0.03) for it in range(3)]
    bend = np.zeros(len(at))
    dark = np.zeros(len(at))
    across = at[:, order[1]] + at[:, order[2]]
    for x, y in knots:
        away = np.hypot((at[:, order[0]] - x) / 2.4, across - np.median(across) - y)
        bend += 0.020 * np.exp(-((away / 0.018) ** 2))
        dark = np.maximum(dark, smooth(0.0085, 0.0055, away))
    rings = np.sin(2 * np.pi * (across + bend + 0.010 * clouds(p, (0.55, 0.05, 0.05), 3, seed)) / 0.0115)
    fibre = clouds(p, (0.11, 0.0022, 0.0022), 3, seed + 1)
    patches = clouds(p, (0.30, 0.09, 0.09), 3, seed + 2)
    share = np.clip(0.42 + 0.20 * rings + 0.20 * fibre + 0.14 * patches, 0, 1)
    colour = mixed(np.array([206, 170, 120.0]), np.array([150, 104, 62.0]), share)
    colour = mixed(colour, (92, 56, 32), 0.85 * dark)
    colour = mixed(colour, (150, 142, 130), np.clip(0.30 + 0.25 * patches, 0, 0.6))
    if ink is not None:
        colour = mixed(colour, (30, 28, 27), ink * np.clip(0.86 + 0.5 * fibre + 0.3 * patches, 0, 1))
    return worn(at, faces, colour, 0.82 - 0.06 * fibre, 0.0, seed, dirty=0.34, faded=0.05)


def written(at, side):
    """What is stencilled on its long sides: how much ink there is."""
    out = np.zeros(len(at))
    for text, start, up, high in (("MANGOES", -0.215, 0.158, 0.066), ("KEEP DRY", -0.105, 0.052, 0.030)):
        ys, zs = np.arange(-600, 600, 1.0, dtype=np.float32), np.arange(0, 320, 1.0, dtype=np.float32)
        # `letters` runs along its first axis, to the right for whoever looks at the front.
        far = letters(ys, zs, text, (start * 1000, up * 1000), high * 1000, 1, "Anton-Regular.ttf")
        x = at[:, 0] if side < 0 else -at[:, 0]
        i, j = np.clip(np.round(x * 1000 + 600), 0, len(ys) - 1).astype(int), np.clip(np.round(at[:, 2] * 1000), 0, len(zs) - 1).astype(int)
        # A stencil has bridges, and its paint has run a little.
        bridge = smooth(1.6, 3.0, np.abs(((x - start) / high * 1.0 + 0.27) % 0.56 - 0.28) * high * 1000) if text == "MANGOES" else 1.0
        out = np.maximum(out, smooth(0.8, -0.6, far[i, j] + 1.2 * noise(at, 0.006, 3)) * bridge)
    return out


def board(model, low, high, along, seed, ink=None, step=0.0022):
    (at, faces), few = box(low, high, 0.0022, few=False, step=step)
    # Sawn wood is not quite straight.
    way = facing(at, faces)
    moved = at + way * (0.0006 * clouds(at, (0.05, 0.05, 0.05), 2, seed))[:, None]
    model.add(moved, faces, *pine(at, faces, along, seed, None if ink is None else ink(at) * (np.abs(way[:, 1]) > 0.7)), few)


def nails(model, places, out):
    for x, z, y in places:
        put(model, box((x - 0.0035, y - (0.0016 if out < 0 else 0), z - 0.0035), (x + 0.0035, y + (0 if out < 0 else 0.0016), z + 0.0035), 0.0012, step=0.0012), (110, 106, 100), 0.5, 0.8, 5, drawn=False, rusty=0.4)


def crate():
    model = Fine()
    x, y = LONG / 2, DEEP / 2
    seed = 1
    # Its floor stands on two bars, so that one can reach below it.
    for at in (-0.40, 0.40):
        board(model, (at - 0.03, -y, 0), (at + 0.03, y, 0.022), 1, seed)
        seed += 1
    board(model, (-x, -y, 0.022), (x, y, 0.022 + THICK), 0, seed)
    middle = 0.022 + (HIGH - 0.022) / 2
    for side in (-1, 1):
        for low, high in ((0.022, middle - 0.0018), (middle + 0.0018, HIGH)):
            seed += 1
            face = sorted((side * y, side * (y - THICK)))
            board(model, (-x, face[0], low), (x, face[1], high), 0, seed, lambda at, it=side: written(at, it))
            seed += 1
            face = sorted((side * x, side * (x - THICK)))
            board(model, (face[0], -y + THICK + 0.0008, low), (face[1], y - THICK - 0.0008, high), 1, seed)
        # Upright bars hold the boards together, and a rope is the handle at each end.
        for at in (-x + 0.045, x - 0.045):
            seed += 1
            face = sorted((side * y, side * (y + 0.016)))
            board(model, (at - 0.034, face[0], 0.004), (at + 0.034, face[1], HIGH - 0.002), 2, seed)
            nails(model, [(at + dx, z, side * (y + 0.016)) for dx in (-0.016, 0.016) for z in (0.075, 0.125, 0.205, 0.260)], side)
        seed += 1
        face = sorted((side * x, side * (x + 0.020)))
        board(model, (face[0], -y + 0.02, 0.196), (face[1], y - 0.02, 0.246), 1, seed)
        rope(model, side, x + 0.020)
    foam(model, x - THICK - 0.001, y - THICK - 0.001)
    return model


def rope(model, side, x):
    line = curve([(side * (x - 0.004), -0.105, 0.222), (side * (x + 0.012), -0.092, 0.216), (side * (x + 0.026), -0.05, 0.168), (side * (x + 0.030), 0.0, 0.152), (side * (x + 0.026), 0.05, 0.168), (side * (x + 0.012), 0.092, 0.216), (side * (x - 0.004), 0.105, 0.222)], 0.0022)
    (at, faces), few = bar(line[::10], 0.0075, 5, 0.05, 0.0016)
    turn = np.arctan2(at[:, 2] - 0.18, at[:, 0])
    twist = np.sin(at[:, 1] / 0.0042 + 2.2 * turn)
    colour = np.array([168, 140, 98.0]) * (0.78 + 0.22 * twist + 0.10 * noise(at, 0.003, 4))[:, None]
    model.add(at, faces, *worn(at, faces, colour, 0.9, 0.0, 9, dirty=0.4), few)


def foam(model, x, y):
    (at, faces), few = box((-x, -y, 0.05), (x, y, FOAM), 0.004, few=False, step=0.0028)
    crumbs = clouds(at, 0.006, 3, 21)
    model.add(at, faces, np.array([34, 35, 38.0]) * (1 + 0.16 * crumbs + 0.08 * clouds(at, 0.15, 3, 22))[:, None], 0.95, 0.0, few)


def lid():
    model = Fine()
    x = LONG / 2 + 0.004
    seed = 40
    for low, high in ((-DEEP - 0.012, -DEEP * 2 / 3 - 0.006), (-DEEP * 2 / 3 - 0.0025, -DEEP / 3 - 0.002), (-DEEP / 3 + 0.0015, 0.004)):
        seed += 1
        board(model, (-x, low, 0), (x, high, LID), 0, seed)
    for at in (-0.36, 0.36):
        seed += 1
        board(model, (at - 0.035, -DEEP + 0.03, LID), (at + 0.035, -0.03, LID + 0.016), 1, seed)
        for y in (-0.38, -0.33, -0.24, -0.19, -0.10, -0.05):
            for dx in (-0.016, 0.016):
                put(model, box((at + dx - 0.0035, y - 0.0035, LID + 0.0155), (at + dx + 0.0035, y + 0.0035, LID + 0.0172), 0.001, step=0.0012), (110, 106, 100), 0.5, 0.8, 5, drawn=False, rusty=0.4)
    return model


def main():
    path = begin()
    {"guncrate": crate, "cratelid": lid}[os.path.splitext(os.path.basename(path))[0]]().save(path)


if __name__ == "__main__":
    main()
