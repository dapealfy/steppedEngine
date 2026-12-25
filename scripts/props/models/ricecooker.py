"""A rice cooker for a family, cream with pink flowers, a handle over its lid, and one small lamp that shows that
it keeps the rice warm.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine  # noqa: E402
from parts import bar, box, mixed, put, smooth, turned, worn  # noqa: E402
from shape import begin  # noqa: E402

CREAM, BLACK, STEEL, PINK, LEAF = (226, 218, 200), (40, 38, 38), (176, 174, 168), (204, 92, 116), (96, 134, 82)


def flowers(at):
    """How much of the pink and of the green there is on its side."""
    turn, pink, green = np.arctan2(at[:, 0], -at[:, 1]), 0.0, 0.0
    for middle, high, size in ((0.95, 0.150, 0.030), (1.40, 0.105, 0.022), (0.62, 0.095, 0.017), (-1.05, 0.140, 0.030), (-0.68, 0.095, 0.020), (-1.48, 0.100, 0.018), (2.5, 0.14, 0.028), (-2.5, 0.12, 0.028)):
        across, up = 0.138 * ((turn - middle + np.pi) % (2 * np.pi) - np.pi), at[:, 2] - high
        far, way = np.hypot(across, up), np.arctan2(up, across)
        pink = np.maximum(pink, smooth(1.0, 0.86, far / (size * (0.72 + 0.28 * np.cos(5 * way + middle)))) * (0.65 + 0.35 * smooth(0.1, 0.5, far / size)))
        leaf = np.hypot((across * 0.8 + up * 0.6 + size * 1.15) / 1.0, (up * 0.8 - across * 0.6) / 0.38) / (size * 0.62)
        stem = np.abs(across + 0.25 * up) / 0.0011 + 99 * (up > 0) + 99 * (up < -2.2 * size)
        green = np.maximum(green, np.maximum(smooth(1.0, 0.85, leaf), smooth(1.6, 0.8, stem)))
    return pink, green * (1 - np.clip(pink * 2, 0, 1))


def main():
    out = begin()
    model = Fine()
    put(model, turned([(0, 0), (0.118, 0), (0.122, 0.004), (0.124, 0.018)], few=20), BLACK, 0.6, seed=1, dirty=0.4)
    (at, faces), few = turned([(0.124, 0.016), (0.134, 0.022), (0.138, 0.040), (0.139, 0.205), (0.136, 0.214)], few=22, step=0.0011)
    colour, rough, metal = worn(at, faces, CREAM, 0.3, 0, 2, dirty=0.3, faded=0.04, low=0.06)
    pink, green = flowers(at)
    model.add(at, faces, mixed(mixed(colour, LEAF, 0.85 * green), PINK, 0.9 * np.clip(pink, 0, 1)), rough, metal, few)
    put(model, turned([(0.140, 0.212), (0.141, 0.218), (0.139, 0.224)], few=22), STEEL, 0.3, 0.8, 3)
    put(model, turned([(0.137, 0.222), (0.134, 0.238), (0.112, 0.254), (0.070, 0.262), (0, 0.264)], few=22), CREAM, 0.3, seed=4, dirty=0.25, faded=0.04)
    put(model, turned([(0.020, 0.258), (0.020, 0.268), (0.014, 0.270), (0, 0.268)], (0.05, 0.045, 0), few=10), STEEL, 0.35, 0.7, 5)
    put(model, bar([(-0.141, 0, 0.190), (-0.146, 0.010, 0.250), (-0.090, 0.018, 0.296), (0.090, 0.018, 0.296), (0.146, 0.010, 0.250), (0.141, 0, 0.190)], 0.0085, 6, 0.05), BLACK, 0.5, seed=6, dirty=0.2)
    put(model, box((-0.032, -0.152, 0.030), (0.032, -0.128, 0.098), 0.005, step=0.0012), BLACK, 0.35, seed=7, dirty=0.15)
    put(model, box((-0.012, -0.164, 0.036), (0.012, -0.150, 0.050), 0.003, False, 0.0012), CREAM, 0.4, seed=8)
    for x, colour in ((-0.013, (150, 30, 24)), (0.013, (255, 176, 40))):
        put(model, turned([(0, 0), (0.0050, 0), (0.0050, 0.002), (0, 0.003)], (x, -0.1515, 0.080), (0, -1, 0), few=8), colour, 0.25, seed=9, dirty=0.0)
    put(model, box((-0.040, -0.150, 0.224), (0.040, -0.126, 0.240), 0.005, step=0.0015), BLACK, 0.4, seed=10)
    model.save(out)


if __name__ == "__main__":
    main()
