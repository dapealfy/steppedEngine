"""A wheel of a food cart, as from a strong bicycle: a black tyre with a worn tread, a rim of steel, thirty-six
spokes that cross each other, and a hub on its axle. It stands on z = 0, 0.62 m high, and its axle runs along y.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, clouds, facing, mixed, net, noise  # noqa: E402
from parts import RUST, bar, put, turned  # noqa: E402
from shape import begin, smooth  # noqa: E402

# How far the middle of the tyre is from the axle, and how thick it is.
FAR, THICK = 0.288, 0.022
MIDDLE = FAR + THICK
SPOKES = 36


def around(profile, step, count):
    """A ring: `profile` has pairs of how far from the axle and how far along it."""
    profile = np.asarray(profile, float)
    turn = np.linspace(0, 2 * np.pi, count, endpoint=False)
    out = profile[:, None, 0]
    at = np.stack([out * np.cos(turn), np.broadcast_to(profile[:, None, 1], (len(profile), count)), out * np.sin(turn)], -1)
    return at.reshape(-1, 3), net(len(profile), count, True)[:, ::-1], turn


def tyre(model):
    angle = np.linspace(0, 2 * np.pi, 150)
    ring = lambda it, thick: np.stack([FAR + thick * np.cos(it), thick * np.sin(it)], 1)
    at, faces, turn = around(ring(angle, THICK), 0, 1900)
    a = np.repeat(angle, 1900)
    t = np.tile(turn, len(angle))
    # Its tread: a row of blocks in the middle, and slanting ones beside it.
    outer = smooth(0.30, 0.62, np.cos(a))
    along, across = t * FAR, a * THICK
    across = (across + np.pi * THICK) % (2 * np.pi * THICK) - np.pi * THICK
    blocks = smooth(-0.35, 0.05, np.sin(along / 0.0032 + 1.1 * np.sign(across) * np.abs(across) / 0.0032)) * smooth(0.0006, 0.0014, np.abs(np.abs(across) - 0.0060))
    worn = smooth(-0.2, 0.9, clouds(at, 0.08, 3, 3))
    way = facing(at, faces)
    letters = smooth(0.55, 0.62, np.sin(a)) * smooth(0.80, 0.74, np.sin(a))
    lines = np.sin(a * 60) * letters
    lift = outer * (-0.0022 * (1 - blocks) * (1 - 0.55 * worn)) + 0.00025 * lines
    at = at + way * lift[:, None]
    dust = np.clip(0.55 * outer * (1 - blocks) + 0.35 * smooth(0.1, 0.9, clouds(at, 0.05, 4, 4)) + 0.25 * smooth(0.10, 0.0, at[:, 2] + MIDDLE), 0, 1)
    colour = mixed(np.array([34, 34, 36.0]), np.array([128, 116, 98.0]), 0.62 * dust)
    colour = mixed(colour, (52, 52, 54), 0.5 * outer * blocks * worn)
    low = around(ring(np.linspace(0, 2 * np.pi, 9), THICK * 1.04), 0, 40)
    model.add(at + [0, 0, MIDDLE], faces, colour, 0.86 - 0.12 * blocks * outer, 0.0, (low[0] + [0, 0, MIDDLE], low[1]))


def steel(model, made, seed, rusty=0.45, bright=170):
    (at, faces), few = made
    put(model, ((at, faces), few), (bright, bright + 2, bright + 4), 0.30, 0.85, seed, dirty=0.35, rusty=rusty)


def rim(model):
    deep, half = 0.262, 0.0155
    profile = [(FAR - 0.004, -half), (FAR - 0.013, -half - 0.001), (deep + 0.004, -0.009), (deep, -0.004), (deep, 0.004), (deep + 0.004, 0.009), (FAR - 0.013, half + 0.001), (FAR - 0.004, half)]
    from cloth import spaced

    fine = around(spaced(np.array(profile), 0.0009, False), 0, 1500)
    few = around(profile[1:-1], 0, 36)
    steel(model, ((fine[0] + [0, 0, MIDDLE], fine[1]), (few[0] + [0, 0, MIDDLE], few[1])), 4)


def spokes(model):
    for spoke in range(SPOKES):
        side = 1 if spoke % 2 else -1
        lean = 1 if (spoke // 2) % 2 else -1
        end = 2 * np.pi * spoke / SPOKES
        start = end + lean * 1.05
        a = np.array([0.0215 * np.cos(start), side * 0.0235, 0.0215 * np.sin(start) + MIDDLE])
        b = np.array([0.2625 * np.cos(end), side * 0.0035, 0.2625 * np.sin(end) + MIDDLE])
        (at, faces), few = bar([a, b], 0.0014, few=3, step=0.0012)
        # Three corners of so thin a rod are enough, a little thicker so that it does not break up from afar.
        put(model, ((at, faces), few), (186, 188, 190), 0.26, 0.9, 20 + spoke, dirty=0.15, rusty=0.3)
        way = (b - a) / np.linalg.norm(b - a)
        nipple = bar([b - way * 0.014, b + way * 0.002], 0.0024, step=0.0010)
        put(model, nipple, (150, 150, 146), 0.4, 0.8, 60 + spoke, drawn=False, rusty=0.4)


def hub(model):
    place, along = (0, 0, MIDDLE), (0, 1, 0)
    outline = [(0.0, -0.030), (0.0145, -0.030), (0.0145, -0.0262), (0.0265, -0.0255), (0.0265, -0.0215), (0.0150, -0.0195), (0.0125, -0.012), (0.0125, 0.012), (0.0150, 0.0195), (0.0265, 0.0215), (0.0265, 0.0255), (0.0145, 0.0262), (0.0145, 0.030), (0.0, 0.030)]
    steel(model, turned(outline, place, along, few=10, step=0.0009), 5, 0.35, 150)
    # The axle with a nut at each end.
    steel(model, turned([(0.0, -0.062), (0.0055, -0.062), (0.0055, 0.062), (0.0, 0.062)], place, along, few=6, step=0.0009), 6, 0.6, 130)
    for side in (-1, 1):
        low, high = sorted((side * 0.036, side * 0.046))
        steel(model, turned([(0.0, low), (0.0112, low), (0.0118, low + 0.001), (0.0118, high - 0.001), (0.0112, high), (0.0, high)], place, along, few=6, step=0.0012), 7, 0.5, 140)
        # Grease that has caught dust.
        (at, faces), few = turned([(0.0, side * 0.0302 - 0.0004), (0.0128, side * 0.0302 - 0.0004), (0.0128, side * 0.0302 + 0.0004), (0.0, side * 0.0302 + 0.0004)], place, along, step=0.0012)
        model.add(at, faces, np.array([44, 38, 32.0]) * (1 + 0.2 * noise(at, 0.004, 3))[:, None], 0.7, 0.0, False)


def valve(model):
    a = np.array([0.0, 0.0, MIDDLE - 0.262])
    put(model, bar([a, a + [0, 0, 0.026]], 0.0030, step=0.0010), (30, 30, 32), 0.6, 0.0, 9, drawn=False)
    put(model, bar([a + [0, 0, 0.012], a + [0, 0, 0.030]], 0.0022, step=0.0010), (176, 150, 84), 0.35, 0.8, 9, drawn=False)


def main():
    out = begin()
    model = Fine()
    tyre(model)
    rim(model)
    spokes(model)
    hub(model)
    valve(model)
    model.save(out)


if __name__ == "__main__":
    main()
