"""A gas stove with two flames, as it stands on a table: a box of thin steel that has seen a lot of grease, with
two knobs in front. Pans stand 0.13 m above its feet.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine  # noqa: E402
from parts import bar, box, clouds, facing, mixed, put, smooth, turned, worn  # noqa: E402
from shape import begin  # noqa: E402

STEEL, BLACK, BRASS, GREASE = (176, 173, 166), (34, 33, 32), (150, 116, 60), (74, 48, 24)
FLAMES = (-0.19, 0.19)


def body(model):
    (at, faces), few = box((-0.345, -0.185, 0.020), (0.345, 0.185, 0.092), 0.010, step=0.0022)
    colour, rough, metal = worn(at, faces, STEEL, 0.34, 0.85, 1, dirty=0.35, faded=0.05)
    # Grease has run and burnt in around the flames.
    near = np.min([np.hypot(at[:, 0] - x, at[:, 1]) for x in FLAMES], axis=0)
    burnt = smooth(0.17, 0.08, near + 0.035 * clouds(at, 0.03, 4, 5)) * smooth(0.2, 0.8, facing(at, faces)[:, 2])
    runs = smooth(0.5, 1.1, clouds(at, (0.012, 0.05, 0.06), 4, 9)) * smooth(-0.17, -0.186, at[:, 1])
    share = np.clip(0.85 * burnt + 0.7 * runs, 0, 1)
    model.add(at, faces, mixed(colour, GREASE, share), mixed(rough, 0.55, share), metal * (1 - share), few)


def main():
    out = begin()
    model = Fine()
    body(model)
    for x in (-0.31, 0.31):
        for y in (-0.15, 0.15):
            put(model, turned([(0, 0), (0.016, 0), (0.013, 0.022), (0, 0.022)], (x, y, 0), few=6), BLACK, 0.8)
    for side, x in enumerate(FLAMES):
        put(model, turned([(0, 0.0935), (0.055, 0.0930), (0.098, 0.0945), (0.104, 0.0985), (0.108, 0.0950), (0.108, 0.090)], (x, 0, 0), few=16), BLACK, 0.45, 0.2, 20 + side, dirty=0.6)
        put(model, turned([(0.050, 0.090), (0.050, 0.104), (0.044, 0.112), (0.020, 0.114), (0.016, 0.108), (0, 0.108)], (x, 0, 0), few=12), BRASS, 0.5, 0.7, 30 + side, dirty=0.8)
        for turn in np.arange(4) * np.pi / 2 + np.pi / 4:
            way = np.array([np.cos(turn), np.sin(turn), 0])
            line = [np.array([x, 0, z]) + way * far for far, z in ((0.112, 0.092), (0.114, 0.116), (0.106, 0.127), (0.045, 0.127))]
            put(model, bar(line, 0.0042, 4, 0.03), BLACK, 0.7, 0.3, 40, dirty=0.4)
        knob = [(0, 0), (0.021, 0), (0.021, 0.006), (0.016, 0.009), (0.015, 0.024), (0.012, 0.026), (0, 0.026)]
        put(model, turned(knob, (x, -0.185, 0.054), (0, -1, 0), few=10), BLACK, 0.4, 0.0, 50 + side, dirty=0.3)
    put(model, bar([(0.25, 0.18, 0.05), (0.27, 0.24, 0.045), (0.31, 0.27, 0.02), (0.35, 0.27, 0.004)], 0.007, 5, 0.05), (196, 104, 34), 0.6, seed=60, dirty=0.3)
    model.save(out)


if __name__ == "__main__":
    main()
