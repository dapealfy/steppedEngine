"""A fan on a stand of its own, white and blue, whose cage has dust in it. The middle of its blades is 1.02 m high."""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine  # noqa: E402
from parts import bar, box, net, put, turned  # noqa: E402
from shape import begin  # noqa: E402

WHITE, BLUE, DARK, STEEL = (206, 206, 200), (74, 124, 168), (52, 54, 58), (168, 168, 164)
HIGH, FAR, WIRES = 1.02, 0.205, 30


def ring(far, y, thick, few=20):
    turn = np.linspace(0, 2 * np.pi, few, endpoint=False)
    return bar(np.stack([far * np.cos(turn), np.full(few, y), HIGH + far * np.sin(turn)], 1), thick, 3, 2 * np.pi * far / few, 0.0012, True)


def cage(model):
    """Wires from its middle to its rim, in front and behind."""
    for front, count in ((True, WIRES), (False, WIRES // 2)):
        middle, bulge, seam = (-0.088, -0.082, -0.030) if front else (0.036, 0.034, -0.026)
        for turn in 2 * np.pi * (np.arange(count) + (0.5 if front else 0)) / count:
            way = np.array([np.cos(turn), 0, np.sin(turn)])
            line = [np.array([0, y, HIGH]) + way * far for far, y in ((0.035, middle), (0.150, bulge), (0.192, (bulge + seam) / 2), (FAR, seam))]
            put(model, bar(line, 0.0013, 3, 0.07, 0.0010), STEEL, 0.4, 0.6, 1, dirty=0.4)
        put(model, ring(0.120, bulge, 0.0013, 16), STEEL, 0.4, 0.6, 2, dirty=0.4)
    put(model, ring(FAR, -0.028, 0.0045), WHITE, 0.4, seed=3, dirty=0.3)
    put(model, turned([(0.040, -0.004), (0.040, 0.004), (0.034, 0.008), (0, 0.009)], (0, -0.086, HIGH), (0, -1, 0), few=14), BLUE, 0.35, seed=4, dirty=0.1)


def blades(model):
    for number in range(3):
        out = []
        for along, across in ((90, 80), (6, 4)):
            far, side = np.meshgrid(np.linspace(0.030, 0.186, along), np.linspace(-1, 1, across), indexing="ij")
            wide = 0.62 * np.sin(np.pi * np.clip((far - 0.005) / 0.200, 0, 1)) ** 0.5
            turn = 2 * np.pi * number / 3 + side * wide + 0.8 * (far - 0.03)
            y = -0.030 + 0.020 * side * (1 - 0.35 * far / 0.19)
            at = np.stack([far * np.cos(turn), y, HIGH + far * np.sin(turn)], -1).reshape(-1, 3)
            quads = net(along, across)
            out.append((np.concatenate([at, at + [0, 0.0016, 0]]), np.concatenate([quads, quads[:, ::-1] + len(at)])))
        put(model, out, BLUE, 0.35, seed=5 + number, dirty=0.35)
    put(model, turned([(0.030, -0.02), (0.032, 0.02), (0.022, 0.032), (0, 0.034)], (0, -0.030, HIGH), (0, -1, 0), few=10), BLUE, 0.35, seed=9)


def main():
    out = begin()
    model = Fine()
    put(model, turned([(0, 0), (0.172, 0), (0.176, 0.006), (0.170, 0.018), (0.120, 0.030), (0.034, 0.040), (0.026, 0.075), (0, 0.075)], few=22, step=0.002), WHITE, 0.45, seed=10, dirty=0.3, dust=0.6)
    # Its pole is in two pieces: the middle of a single one would lie in the clamp, and what nobody sees is left out.
    for foot, head in ((0.07, 0.47), (0.51, 0.86)):
        put(model, turned([(0.0105, foot), (0.0105, head)], few=8), STEEL, 0.4, 0.3, 11)
    put(model, turned([(0.017, 0.46), (0.021, 0.47), (0.021, 0.51), (0.017, 0.52)], few=8), WHITE, 0.45, seed=12, dirty=0.4)
    put(model, box((-0.040, -0.036, 0.800), (0.040, 0.036, 0.915), 0.010), WHITE, 0.45, seed=13, dirty=0.35)
    for number in range(4):
        x = -0.027 + 0.018 * number
        put(model, box((x - 0.006, -0.045, 0.880 if number else 0.876), (x + 0.006, -0.030, 0.892 if number else 0.888), 0.002, False, 0.001), BLUE if number else DARK, 0.4, seed=14)
    put(model, box((-0.014, 0.030, 0.905), (0.014, 0.075, 0.985), 0.006), WHITE, 0.45, seed=15, dirty=0.3)
    put(model, turned([(0, -0.090), (0.034, -0.088), (0.052, -0.070), (0.056, -0.030), (0.056, 0.030), (0.046, 0.040), (0, 0.040)], (0, 0.078, HIGH), (0, -1, 0), few=14), WHITE, 0.45, seed=16, dirty=0.3, dust=0.5)
    put(model, turned([(0.006, 0), (0.006, 0.03), (0.010, 0.032), (0.010, 0.046), (0, 0.048)], (0, 0.110, HIGH + 0.050), few=6), WHITE, 0.45, seed=17)
    cage(model)
    blades(model)
    model.save(out)


if __name__ == "__main__":
    main()
