"""A wok of black steel with hot oil in it, pieces of tempe that fry, and a flat ladle that leans on its rim."""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine  # noqa: E402
from parts import bar, box, clouds, mixed, net, put, smooth, spaced, turned  # noqa: E402
from shape import begin  # noqa: E402

BLACK, OIL, TEMPE = (38, 35, 33), (120, 74, 22), (168, 112, 48)
OUTSIDE = [(0, 0.000), (0.045, 0.002), (0.100, 0.021), (0.150, 0.056), (0.184, 0.098), (0.196, 0.120), (0.200, 0.121)]
LEVEL = 0.052


def oil(model):
    far = np.interp(LEVEL, [it[1] for it in OUTSIDE], [it[0] for it in OUTSIDE]) - 0.004
    out = []
    for rings, around in ((130, 520), (3, 18)):
        turn = np.linspace(0, 2 * np.pi, around, endpoint=False)
        away = np.linspace(0, far, rings)[:, None]
        at = np.stack([away * np.cos(turn), away * np.sin(turn), np.full((rings, around), LEVEL)], -1)
        out.append((at.reshape(-1, 3), net(rings, around, True)[:, ::-1]))
    at = out[0][0]
    foam = smooth(0.35, 0.75, clouds(at, 0.018, 4, 3) + 0.3 * smooth(0.10, 0.14, np.hypot(at[:, 0], at[:, 1])))
    model.add(at, out[0][1], mixed(np.asarray(OIL) * (1 + 0.15 * clouds(at, 0.05, 3, 4))[:, None], (206, 160, 84), 0.7 * foam), 0.08 + 0.35 * foam, 0.0, out[1])


def main():
    out = begin()
    model = Fine()
    inside = [(far - 0.003 if far else 0, high + 0.004) for far, high in OUTSIDE[::-1]]
    put(model, turned(OUTSIDE + inside, few=20), BLACK, 0.42, 0.55, 1, dirty=0.35, faded=0.2)
    oil(model)
    dice = np.random.default_rng(5)
    for number in range(9):
        turn, far = 2.399 * number, 0.030 + 0.085 * (number / 9) ** 0.7
        x, y, lean = far * np.cos(turn), far * np.sin(turn), dice.uniform(0, np.pi)
        moved = lambda at, x=x, y=y, lean=lean: np.stack([x + at[:, 0] * np.cos(lean) - at[:, 1] * np.sin(lean), y + at[:, 0] * np.sin(lean) + at[:, 1] * np.cos(lean), at[:, 2]], 1)
        put(model, box((-0.022, -0.014, LEVEL - 0.004), (0.022, 0.014, LEVEL + 0.006), 0.003, False, 0.0016, moved), TEMPE, 0.6, seed=10 + number, dirty=0.2, faded=0.3)
    for side in (-1, 1):
        line = [(side * 0.190, -0.045, 0.108), (side * 0.215, -0.036, 0.121), (side * 0.232, 0, 0.128), (side * 0.215, 0.036, 0.121), (side * 0.190, 0.045, 0.108)]
        put(model, bar(line, 0.0045, 5, 0.03), BLACK, 0.5, 0.5, 30, dirty=0.4)
    # The ladle: a long handle, and a blade that stands in the oil.
    put(model, bar([(0.060, 0.045, 0.050), (0.135, 0.105, 0.125), (0.265, 0.205, 0.245)], 0.0045, 5, 0.12), (150, 148, 142), 0.4, 0.8, 40, dirty=0.3)
    put(model, bar(spaced([(0.232, 0.180, 0.215), (0.300, 0.232, 0.278)], 0.004, False), 0.0095, 6, 0.09), (120, 78, 44), 0.7, seed=41)
    blade = lambda at: np.stack([0.045 + 0.78 * at[:, 0] - 0.55 * at[:, 1], 0.032 + 0.60 * at[:, 0] + 0.80 * at[:, 1], 0.036 + 0.62 * at[:, 0] + at[:, 2]], 1)
    put(model, box((-0.035, -0.038, -0.001), (0.035, 0.038, 0.001), 0.0008, False, 0.002, blade), (150, 148, 142), 0.4, 0.8, 42, dirty=0.3)
    model.save(out)


if __name__ == "__main__":
    main()
