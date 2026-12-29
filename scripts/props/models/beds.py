"""A bed for two and one for one, as they stand in the homes of the island: a frame of dark wood with a board at its
head, a thick mattress under a printed sheet, pillows, the long bolster that everybody hugs at night, and a folded
blanket at its end. The head is at the back, along +y, and it stands on z = 0.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, clouds, facing, mixed, net, noise  # noqa: E402
from parts import box, smooth, worn  # noqa: E402
from shape import begin  # noqa: E402

LONG, TOP = 2.00, 0.50


def wood(model, low, high, seed, along=0, dark=(92, 56, 34)):
    (at, faces), few = box(low, high, 0.006, few=False, step=0.0030)
    order = {0: (0, 1, 2), 1: (1, 0, 2), 2: (2, 0, 1)}[along]
    p = at[:, order] + 0.31 * seed
    grain = clouds(p, (0.32, 0.006, 0.006), 4, seed)
    rings = np.sin(60 * p[:, 1] + 45 * p[:, 2] + 4 * clouds(p, (0.6, 0.05, 0.05), 3, seed + 1))
    colour = np.array(dark, np.float32) * (1 + 0.16 * grain + 0.07 * rings)[:, None]
    model.add(at, faces, *worn(at, faces, colour, 0.38, 0.0, seed, dirty=0.12, faded=0.05, low=0.05), few)


def cloth(model, place, size, high, shape, paint, seed, fine, few, rough=0.86, below=True):
    """Something soft and round: `shape` tells how high it is at places from -1 to 1 on it."""
    def made(count, grain):
        u, v = np.meshgrid(np.linspace(-1, 1, count[0]), np.linspace(-1, 1, count[1]), indexing="ij")
        h = shape(u, v)
        at = np.stack([place[0] + size[0] * u, place[1] + size[1] * v, place[2] + high * h], -1)
        if grain:
            p = at * [1, 1, 0] + 0.7 * seed
            folds = clouds(p, (0.16, 0.10, 1), 4, seed) * 0.55 + np.abs(noise(p, (0.05, 0.22, 1), seed + 2)) * 0.45
            at[..., 2] += 0.010 * folds * smooth(0.0, 0.5, h)
        return at.reshape(-1, 3), net(*count)

    at, faces = made(fine, True)
    if facing(at, faces)[len(at) // 2, 2] < 0:
        faces = faces[:, ::-1]
        low = made(few, False)
        low = (low[0], low[1][:, ::-1])
    else:
        low = made(few, False)
    colour = paint(at)
    way = facing(at, faces)
    shade = np.clip(0.80 + 0.24 * way[:, 2], 0, 1.04)
    model.add(at, faces, colour * shade[:, None], rough, 0.0, low)


def flowers(base, petal, leaf, scale, seed):
    """A sheet with flowers all over it."""
    def paint(at):
        # The cloth goes on down the sides.
        down = np.clip(TOP - at[:, 2], 0, 1)
        u, v = (at[:, 0] + np.sign(at[:, 0]) * down) / scale, (at[:, 1] + np.sign(at[:, 1]) * down) / scale
        cell = np.floor(np.stack([u, v], 1))
        out = np.full((len(at), 3), base, np.float32) * (1 + 0.02 * clouds(at, 0.004, 2, seed))[:, None]
        for i in (-1, 0, 1):
            for j in (-1, 0, 1):
                here = cell + [i, j]
                luck = np.sin(here @ [12.9898, 78.233] + seed) * 43758.5453
                luck = luck - np.floor(luck)
                other = np.sin(here @ [39.346, 11.135] + seed) * 24634.6345
                other = other - np.floor(other)
                x, y = u - here[:, 0] - 0.2 - 0.6 * luck, v - here[:, 1] - 0.2 - 0.6 * other
                far, turn = np.hypot(x, y), np.arctan2(y, x) + 6.28 * luck
                size = 0.24 + 0.20 * other
                stems = smooth(0.030, 0.012, np.abs(np.sin(turn - 1.0)) * far) * (far < size * 1.9) * (np.cos(turn - 1.0) > 0)
                out = mixed(out, leaf, 0.85 * stems)
                bloom = smooth(0.02, -0.02, far - size * (0.72 + 0.28 * np.cos(5 * turn)))
                out = mixed(out, np.asarray(petal, np.float32) * (0.82 + 0.35 * other)[:, None], bloom)
                out = mixed(out, (236, 196, 92), smooth(0.02, -0.02, far - 0.22 * size))
        return out
    return paint


def batik(ground, line, scale, seed):
    """Brown batik: rows of the slanting S that is on half of all blankets."""
    def paint(at):
        u, v = (at[:, 0] + at[:, 1]) / scale, (at[:, 0] - at[:, 1]) / scale
        wave = np.sin(2 * np.pi * v + 1.6 * np.sin(2 * np.pi * u))
        thin = smooth(0.24, 0.10, np.abs(wave))
        dots = smooth(0.16, 0.10, np.hypot((u % 1) - 0.5, (v % 1) - 0.5))
        out = np.full((len(at), 3), ground, np.float32)
        out = mixed(out, line, thin)
        out = mixed(out, (206, 172, 118), dots)
        return out * (1 + 0.05 * clouds(at, 0.003, 2, seed))[:, None]
    return paint


def bed(wide, pillows, sheet, blanket, dark):
    model = Fine()
    half, y = wide / 2, LONG / 2
    out = 0.05
    # The frame: posts, sides, the end and the board at the head with a rail on it.
    for x in (-half - out + 0.03, half + out - 0.03):
        wood(model, (x - 0.035, y, 0.0), (x + 0.035, y + 0.07, 1.06), 3, 2, dark)
        wood(model, (x - 0.035, -y - 0.07, 0.0), (x + 0.035, -y, 0.40), 5, 2, dark)
    wood(model, (-half - out, y + 0.012, 0.30), (half + out, y + 0.050, 0.96), 7, 0, dark)
    wood(model, (-half - out - 0.02, y - 0.012, 0.96), (half + out + 0.02, y + 0.080, 1.02), 8, 0, dark)
    for panel in range(3):
        a = -half + 0.05 + panel * (wide - 0.10) / 3
        wood(model, (a + 0.025, y - 0.004, 0.56), (a + (wide - 0.10) / 3 - 0.025, y + 0.014, 0.90), 9 + panel, 0, tuple(it * 1.14 for it in dark))
    wood(model, (-half - out, -y - 0.055, 0.16), (half + out, -y - 0.015, 0.36), 13, 0, dark)
    for x in (-half - out, half + out - 0.032):
        wood(model, (x, -y - 0.02, 0.17), (x + 0.032, y + 0.02, 0.32), 14 + (x > 0), 1, dark)
    # The mattress under its sheet, which hangs into the frame.
    def mattress(u, v):
        edge = np.minimum(1 - np.abs(u), (1 - np.abs(v)) * LONG / wide) * half / 0.065
        return np.sqrt(np.clip(1 - np.clip(1 - edge, 0, 1) ** 2, 0, 1))
    (at, faces), few = box((-half + 0.004, -y + 0.004, 0.27), (half - 0.004, y - 0.004, TOP - 0.055), 0.02, few=False, step=0.004)
    folds = clouds(at * [1, 1, 0.2], (0.07, 0.07, 1), 3, 20)
    model.add(at + facing(at, faces) * (0.004 * folds)[:, None], faces, sheet(at) * (0.80 + 0.10 * folds)[:, None], 0.88, 0.0, few)
    cloth(model, (0, 0, TOP - 0.062), (half - 0.002, y - 0.002), 0.062, mattress, sheet, 21, (int(wide / 0.0036), 540), (13, 15))
    # Pillows, a little tired.
    pillow = lambda u, v: (np.clip(1 - np.abs(u) ** 5, 0, 1) * np.clip(1 - np.abs(v) ** 4, 0, 1)) ** 0.5 * (1 - 0.18 * np.exp(-(u**2 + v**2) / 0.12))
    for number, x in enumerate(np.linspace(-half + 0.40, half - 0.40, pillows) if pillows > 1 else [0.0]):
        cloth(model, (x, y - 0.27, TOP - 0.004), (0.335, 0.215), 0.135, pillow, lambda it: sheet(it * [1, 1, 1] + 0.31) * 1.04, 30 + number, (190, 130), (9, 7))
    # The bolster lies along the bed.
    bolster = lambda u, v: np.clip(1 - u * u, 0, 1) ** 0.5 * np.clip(1 - np.abs(v) ** 9, 0, 1) ** 0.5
    x = 0.0 if pillows > 1 else half - 0.16
    cloth(model, (x, 0.12, TOP - 0.004), (0.115, 0.44), 0.200, bolster, lambda it: sheet(it + 0.77) * 1.02, 40, (90, 300), (9, 6))
    # The blanket, folded across its end in three layers.
    for layer in range(3):
        low, high = TOP - 0.002 + 0.020 * layer, 0.022
        edge = lambda u, v: np.clip(1 - np.clip((np.abs(v) - 0.93) / 0.07, 0, 1) ** 2, 0, 1) ** 0.5 * np.clip(1 - np.clip((np.abs(u) - 0.985) / 0.015, 0, 1) ** 2, 0, 1) ** 0.5
        cloth(model, (0.004 * layer, -y + 0.31 + 0.006 * layer, low), (half - 0.012 - 0.008 * layer, 0.245 - 0.012 * layer), high, edge, blanket, 50 + layer, (int(wide / 0.0040), 130), (5, 6))
    return model


def main():
    path = begin()
    name = os.path.splitext(os.path.basename(path))[0]
    made = {
        "bed": lambda: bed(1.60, 2, flowers((226, 222, 212), (176, 74, 88), (96, 128, 92), 0.17, 3), batik((92, 54, 36), (214, 186, 140), 0.085, 5), (92, 56, 34)),
        "singlebed": lambda: bed(0.96, 1, flowers((150, 178, 192), (238, 236, 226), (92, 130, 140), 0.13, 8), batik((54, 60, 84), (206, 200, 186), 0.080, 7), (134, 92, 58)),
    }[name]()
    made.save(path)


if __name__ == "__main__":
    main()
