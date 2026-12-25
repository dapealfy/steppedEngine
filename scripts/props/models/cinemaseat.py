"""One seat of an old cinema. It is tipped up, as they are when nobody sits in them, its red cover is full of cracks,
and dust lies on it. Some sixty of them stand in a hall, so it has few triangles. Rows of them are 0.55 m apart.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, cells  # noqa: E402
from parts import box, clouds, mixed, put, smooth, worn  # noqa: E402
from shape import begin  # noqa: E402

RED, IRON, WOOD, PLATE = (104, 26, 28), (44, 46, 48), (106, 66, 38), (176, 150, 84)


def leaning(angle, y, z):
    """Tips something over by so much around a line across the seat."""
    c, s = np.cos(angle), np.sin(angle)
    return lambda at: np.stack([at[:, 0], y + c * at[:, 1] + s * at[:, 2], z - s * at[:, 1] + c * at[:, 2]], 1)


def covered(model, low, high, turn, seed):
    """A cushion with a red cover, drawn in along two seams."""
    (flat, faces), few = box(low, high, 0.018, step=0.0022)
    x, z = flat[:, 0], flat[:, 2]
    high_part = (z - low[2]) / (high[2] - low[2])
    seam = np.minimum(np.abs(x - low[0] / 2.9), np.abs(x - high[0] / 2.9))
    drawn = 0.0035 * np.exp(-((seam / 0.006) ** 2)) + 0.0012 * clouds(flat, 0.05, 4, seed + 30)
    middle = (np.asarray(low) + high) / 2
    colour, rough, metal = worn(flat, faces, RED, 0.46, 0, seed, dirty=0.35, faded=0.22)
    edge, _ = cells(flat, (0.030, 0.030, 0.022), seed)
    cracks = smooth(0.05, 0.015, edge) * smooth(0.0, 0.8, clouds(flat, 0.10, 3, seed + 4))
    colour = mixed(colour, (52, 16, 16), 0.6 * cracks)
    points = turn(flat - np.sign(flat - middle) * np.array([0, 1, 0]) * drawn[:, None])
    dust = 0.55 * smooth(0.35, 1.0, high_part) * smooth(-0.6, 0.6, clouds(flat, 0.05, 4, seed + 9))
    model.add(points, faces, mixed(colour, (142, 132, 116), dust), np.clip(mixed(rough, 0.95, dust), 0, 1), metal, (turn(few[0]), few[1]))


def main():
    out = begin()
    model = Fine()
    covered(model, (-0.232, -0.030, 0.0), (0.232, 0.030, 0.520), leaning(0.24, 0.115, 0.400), 1)
    covered(model, (-0.225, -0.036, 0.0), (0.225, 0.036, 0.410), leaning(0.17, 0.010, 0.300), 2)
    # The board behind its back.
    put(model, box((-0.236, 0.031, -0.02), (0.236, 0.043, 0.535), 0.004, False, 0.003, leaning(0.24, 0.115, 0.400)), WOOD, 0.55, seed=3, dirty=0.4, dust=0.6)
    for side in (-1, 1):
        x = side * 0.252
        put(model, box((x - 0.013, 0.000, 0.0), (x + 0.013, 0.110, 0.590), 0.004, False, 0.003), IRON, 0.5, 0.2, 5, rusty=0.35, low=0.12)
        put(model, box((x - 0.018, -0.120, 0.0), (x + 0.018, 0.220, 0.022), 0.004, False, 0.003), IRON, 0.5, 0.2, 6, rusty=0.6, dust=0.5)
        put(model, box((x - 0.013, 0.100, 0.500), (x + 0.013, 0.235, 0.560), 0.004, False, 0.003), IRON, 0.5, 0.2, 7, rusty=0.3)
        put(model, box((x - 0.024, -0.190, 0.590), (x + 0.024, 0.170, 0.622), 0.008, True, 0.0025), WOOD, 0.4, seed=8, dirty=0.35, faded=0.2, dust=0.65)
    put(model, box((-0.022, 0.0425, 0.44), (0.022, 0.0455, 0.475), 0.001, False, 0.001, leaning(0.24, 0.115, 0.400)), PLATE, 0.4, 0.7, 9)
    model.save(out)


if __name__ == "__main__":
    main()
