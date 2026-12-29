"""What is on a tray in a fast food restaurant, and the wardrobe of every bedroom. `burgertray` has a burger in its
paper, fries in a box of red board and a cup with a lid and a straw on a tray of brown plastic. Everything stands on
z = 0, and its front looks along -y.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, cells, clouds, facing, mixed, net, noise  # noqa: E402
from parts import bar, box, put, turned, worn  # noqa: E402
from shape import begin, smooth, through  # noqa: E402

DICE = np.random.default_rng(9)
RED, CREAM, BROWN = (196, 34, 30), (250, 238, 210), (92, 60, 42)


def round_box(count, corner=6.0):
    turn = np.linspace(0, 2 * np.pi, count, endpoint=False)
    cos, sin = np.cos(turn), np.sin(turn)
    far = (np.abs(cos) ** corner + np.abs(sin) ** corner) ** (-1 / corner)
    return np.stack([cos * far, sin * far], 1)


def tray(model):
    """A flat tray with a raised rim, and a paper on it."""
    half = np.array([0.205, 0.145])
    profile = [(0.90, 0.004), (0.93, 0.0), (0.945, 0.003), (0.985, 0.019), (1.0, 0.020), (1.0, 0.017), (0.985, 0.015)]

    def made(count, rows):
        share = np.linspace(0, len(profile) - 1, rows)
        far = np.interp(share, np.arange(len(profile)), [it[0] for it in profile])
        high = np.interp(share, np.arange(len(profile)), [it[1] for it in profile])
        ring = round_box(count) * half
        shift = (far - 1)[:, None, None] * half.min() / half
        at = np.concatenate([ring[None] * (1 + shift), np.broadcast_to(high[:, None, None], (rows, count, 1))], 2)
        return at.reshape(-1, 3), net(rows, count, True)

    at, faces = made(700, 60)
    few = made(24, 5)
    if facing(at, faces)[700 * 30, 2] < 0 and facing(at, faces)[5, 2] > 0:
        faces, few = faces[:, ::-1], (few[0], few[1][:, ::-1])
    colour, rough, metal = worn(at, faces, BROWN, 0.40, 0.0, 1, dirty=0.1)
    model.add(at, faces, colour, rough, metal, few)
    model.add(at + facing(at, faces) * -0.0012, faces[:, ::-1], colour * 0.8, rough, metal, (few[0], few[1][:, ::-1]))
    # Its floor, with a printed paper.
    x, y = np.meshgrid(np.linspace(-1, 1, 420), np.linspace(-1, 1, 300), indexing="xy")
    p, q = x * half[0] * 0.86, y * half[1] * 0.83
    floor = np.stack([p, q, 0.0055 + 0.0006 * noise(np.stack([p, q, 0 * p], -1), 0.05, 2)], -1).reshape(-1, 3)
    p, q = floor[:, 0], floor[:, 1]
    paper = np.full((len(floor), 3), CREAM, np.float32)
    stripes = smooth(-0.05, 0.05, np.sin((p + q) / 0.0052))
    border = smooth(0.0, 0.002, np.maximum(np.abs(p) - 0.160, np.abs(q) - 0.105))
    paper = mixed(paper, RED, 0.9 * stripes * border)
    grease = smooth(0.30, 0.7, clouds(floor, 0.05, 4, 3))
    paper = mixed(paper, (214, 190, 140), 0.4 * grease)
    low = np.array([[-1, -1], [1, -1], [1, 1], [-1, 1]]) * half * [0.86, 0.83]
    model.add(floor, net(300, 420), paper, 0.7, 0.0, (np.column_stack([low, np.full(4, 0.0055)]), np.array([[0, 1, 2], [0, 2, 3]])))


def burger(model, place):
    """Two halves of a bun with seeds on it, meat, cheese, lettuce and tomato, half wrapped in paper."""
    x, y, z = place

    def disc(profile, colour, rough, seed, ruffle=0.0, waves=9, few=14):
        profile = np.array(profile, float)
        from cloth import spaced

        def made(line, count, grain):
            turn = np.linspace(0, 2 * np.pi, count, endpoint=False)
            out = line[:, None, 0] * (1 + ruffle * np.sin(waves * turn + seed)[None] * (line[:, None, 0] > 0.6 * profile[:, 0].max()))
            high = line[:, None, 1] + (ruffle * 0.10 * profile[:, 0].max() * np.sin(waves * 1.0 * turn + 1.0 + seed)[None] * (line[:, None, 0] / profile[:, 0].max()) ** 4 if ruffle else 0)
            at = np.stack([x + out * np.cos(turn), y + out * np.sin(turn), z + np.broadcast_to(high, out.shape)], -1).reshape(-1, 3)
            return at, net(len(line), count, True)

        at, faces = made(spaced(profile, 0.0008, False), 380, True)
        low = made(profile, few, False)
        return at, faces, low

    bun = lambda at, seed: mixed(np.array([222, 164, 92.0]), np.array([170, 98, 42.0]), np.clip(0.45 + 0.45 * smooth(z + 0.018, z + 0.062, at[:, 2]) + 0.25 * clouds(at, 0.03, 3, seed), 0, 1))
    at, faces, low = disc([(0.0, 0.0), (0.046, 0.0), (0.052, 0.006), (0.051, 0.014), (0.0, 0.015)], None, 0.6, 1)
    model.add(at, faces, bun(at, 1), 0.62, 0.0, low)
    at, faces, low = disc([(0.0, 0.015), (0.060, 0.015), (0.062, 0.017), (0.0, 0.019)], None, 0.5, 2, 0.10, 11)
    model.add(at, faces, mixed(np.array([96, 150, 48.0]), np.array([176, 206, 96.0]), smooth(-0.2, 0.7, clouds(at, 0.012, 3, 2))), 0.45, 0.0, low)
    at, faces, low = disc([(0.0, 0.019), (0.053, 0.019), (0.055, 0.025), (0.053, 0.031), (0.0, 0.031)], None, 0.6, 3)
    at = at + facing(at, faces) * (0.0011 * clouds(at, 0.006, 3, 3))[:, None]
    model.add(at, faces, np.array([96, 56, 36.0]) * (1 + 0.28 * clouds(at, 0.005, 4, 4))[:, None], 0.5, 0.0, low)
    # Cheese hangs over it in four corners.
    u, v = np.meshgrid(np.linspace(-1, 1, 110), np.linspace(-1, 1, 110), indexing="xy")
    for fine in (True, False):
        if not fine:
            u, v = np.meshgrid(np.linspace(-1, 1, 5), np.linspace(-1, 1, 5), indexing="xy")
        far = np.hypot(u, v) * 0.051
        sheet = np.stack([x + 0.051 * u, y + 0.051 * v, z + 0.0325 - 0.55 * np.clip(far - 0.051, 0, 1)], -1).reshape(-1, 3)
        if fine:
            seen = sheet, net(110, 110)
    model.add(*seen, (250, 178, 44), 0.35, 0.0, (sheet, net(5, 5)))
    model.add(seen[0] - [0, 0, 0.0012], seen[1][:, ::-1], (230, 158, 36), 0.35, 0.0, False)
    dome = through([0.0, 0.004, 0.012, 0.022, 0.032, 0.036], [0.050, 0.055, 0.054, 0.045, 0.024, 0.0])
    lines = [(0.0, 0.033), (0.047, 0.033)] + [(float(dome(h)), 0.0345 + h) for h in np.linspace(0.0, 0.036, 9)]
    at, faces, low = disc(lines, None, 0.4, 5)
    colour = bun(at, 6)
    seeds = np.zeros(len(at))
    for _ in range(70):
        turn, up = DICE.uniform(0, 2 * np.pi), DICE.uniform(0, 1.05)
        middle = np.array([x + 0.052 * np.sin(up) * np.cos(turn), y + 0.052 * np.sin(up) * np.sin(turn)])
        lean = DICE.uniform(0, np.pi)
        a, b = at[:, 0] - middle[0], at[:, 1] - middle[1]
        far = np.hypot((a * np.cos(lean) + b * np.sin(lean)) / 1.7, -a * np.sin(lean) + b * np.cos(lean))
        seeds = np.maximum(seeds, smooth(0.0013, 0.0009, far) * (at[:, 2] > z + 0.045))
    at = at + facing(at, faces) * (0.0009 * seeds)[:, None]
    model.add(at, faces, mixed(colour, (246, 226, 178), seeds), 0.38 + 0.2 * seeds, 0.0, low)


def fries(model, place):
    """A box of red board with a round notch, and long thin fries that stand in it."""
    x, y, z = place
    tall, wide, deep = 0.085, 0.080, 0.036

    def side(count, rows, front):
        u, v = np.meshgrid(np.linspace(-1, 1, count), np.linspace(0, 1, rows), indexing="xy")
        top = tall * ((0.78 + 0.22 * u**2) if front else (1.22 - 0.30 * u**2))
        w = 0.5 * wide * (0.70 + 0.30 * v)
        bulge = (1 - u * u) * 0.35 + 0.10
        off = (-1 if front else 1) * deep * bulge * (0.72 + 0.28 * v)
        at = np.stack([x + w * u, y + off, z + 0.002 + top * v], -1).reshape(-1, 3)
        faces = net(rows, count)
        return at, faces if front else faces[:, ::-1]

    for front in (True, False):
        at, faces = side(180, 180, front)
        low = side(7, 3, front)
        u, v = (at[:, 0] - x) / 0.04, (at[:, 2] - z) / tall
        ring = np.hypot((at[:, 0] - x), (at[:, 2] - z - 0.036))
        colour = mixed(np.full((len(at), 3), RED, np.float32), np.array(CREAM, np.float32), smooth(0.0185, 0.0180, ring) if front else 0 * ring)
        mark = smooth(0.0004, -0.0004, np.abs(ring - 0.0120) - 0.0022) + smooth(0.0004, -0.0004, np.maximum(np.abs(at[:, 0] - x) - 0.0022, np.abs(at[:, 2] - z - 0.036) - 0.012))
        colour = mixed(colour, (240, 168, 30), np.clip(mark, 0, 1) if front else 0 * ring)
        model.add(at, faces, colour, 0.45, 0.0, low)
        model.add(at - 0.0008 * facing(at, faces), faces[:, ::-1], (232, 222, 200), 0.7, 0.0, (low[0], low[1][:, ::-1]))
    for one in range(30):
        a = np.array([x + DICE.uniform(-0.024, 0.024), y + DICE.uniform(-0.010, 0.010), z + 0.010])
        b = a + [DICE.uniform(-0.016, 0.016), DICE.uniform(-0.010, 0.012), DICE.uniform(0.070, 0.112)]
        way = (b - a) / np.linalg.norm(b - a)
        aside = np.cross(way, [0, 1.0, 0])
        aside /= np.linalg.norm(aside)
        other = np.cross(way, aside)
        spin, thick = DICE.uniform(0, np.pi / 2), 0.0036
        square = [(np.cos(spin + it) * thick * 1.35, np.sin(spin + it) * thick * 1.35) for it in np.arange(4) * np.pi / 2]

        def stick(steps, around):
            corners = np.concatenate([np.array(square), np.array(square[:1])])
            line = np.stack([np.interp(np.linspace(0, 4, 4 * around, endpoint=False), np.arange(5), corners[:, axis]) for axis in (0, 1)], 1)
            share = np.linspace(0, 1, steps)
            ends = np.concatenate([[0.0], np.ones(steps), [0.0]])
            share = np.concatenate([[0.0], share, [1.0]])
            bend = 0.004 * np.sin(np.pi * share) * np.sin(one)
            at = a + (b - a) * share[:, None, None] + (line[None, :, :1] * aside + line[None, :, 1:] * other) * ends[:, None, None] + (bend[:, None] * aside)[:, None]
            return at.reshape(-1, 3), net(steps + 2, 4 * around, True)

        at, faces = stick(90, 7)
        low = stick(2, 1)
        if (np.einsum("ij,ij->i", facing(at, faces), at - (a + ((at - a) @ way)[:, None] * way)) < 0).mean() > 0.5:
            faces, low = faces[:, ::-1], (low[0], low[1][:, ::-1])
        colour = mixed(np.array([246, 206, 104.0]), np.array([206, 140, 50.0]), smooth(0.0, 0.8, clouds(at, 0.012, 3, one)))
        model.add(at, faces, colour, 0.5, 0.0, low)


def cup(model, place):
    """A cup of paper with a lid and a straw."""
    wall = [(0.0, 0.0), (0.0275, 0.0), (0.0285, 0.002), (0.0400, 0.118), (0.0415, 0.121), (0.0415, 0.125), (0.0385, 0.1285), (0.0345, 0.1290), (0.0335, 0.1265), (0.0, 0.1265)]
    (at, faces), low = turned(wall, place, few=14, step=0.0008)
    turn, high = np.arctan2(at[:, 1] - place[1], at[:, 0] - place[0]), at[:, 2] - place[2]
    u = turn * 0.035
    wave = 0.050 + 0.008 * np.sin(3 * turn)
    colour = mixed(np.full((len(at), 3), CREAM, np.float32), np.array(RED, np.float32), smooth(wave + 0.0004, wave - 0.0004, high))
    colour = mixed(colour, (240, 168, 30), smooth(0.0004, -0.0004, np.abs(high - wave - 0.004) - 0.0016))
    for middle in (-np.pi / 2, np.pi / 2):
        away = np.hypot(((turn - middle + np.pi) % (2 * np.pi) - np.pi) * 0.036, high - 0.084)
        colour = mixed(colour, RED, smooth(0.0174, 0.0170, away))
        colour = mixed(colour, (240, 168, 30), smooth(0.0004, -0.0004, np.abs(away - 0.0110) - 0.0021))
    lid = high > 0.1185
    colour = np.where(lid[:, None], np.array([236, 238, 240.0]), colour)
    model.add(at, faces, colour, np.where(lid, 0.25, 0.5), 0.0, low)
    x, y, z = place
    straw = bar([(x + 0.008, y, z + 0.120), (x + 0.012, y - 0.002, z + 0.185), (x + 0.030, y - 0.010, z + 0.205)], 0.0030, few=5, far=0.04, step=0.0010)
    (at, faces), low = straw
    along = at[:, 2] + 0.35 * np.arctan2(at[:, 1] - y, at[:, 0] - x - 0.010) * 0.006
    model.add(at, faces, mixed(np.array(RED, np.float32), np.array([246, 244, 240.0]), smooth(-0.2, 0.2, np.sin(along / 0.0016))), 0.35, 0.0, low)


def burgertray():
    model = Fine()
    tray(model)
    burger(model, (-0.085, -0.020, 0.006))
    fries(model, (0.045, 0.045, 0.006))
    cup(model, (0.130, -0.035, 0.006))
    # A bag of sauce and a napkin.
    (at, faces), low = box((-0.005, -0.105, 0.0062), (0.050, -0.070, 0.0125), 0.003, few=False, step=0.0008)
    puff = clouds(at, 0.02, 2, 3)
    colour = mixed(np.full((len(at), 3), RED, np.float32), np.array([250, 246, 238.0]), smooth(0.0002, -0.0002, np.abs(at[:, 1] + 0.0875) - 0.0065))
    model.add(at + facing(at, faces) * (0.0006 * puff)[:, None], faces, colour, 0.35, 0.0, low)
    return model


# ------------------------------------------------------------------------------------------------ the wardrobe


def wardrobe():
    """Two doors of teak veneer, one of them with a mirror, a drawer below and a carved board on top."""
    model = Fine()
    wide, deep, tall = 1.20, 0.56, 1.95
    x, y = wide / 2, deep / 2

    def wood(low, high, seed, along, tone=1.0, edge=0.004):
        (at, faces), few = box(low, high, edge, few=False, step=0.0040)
        order = {0: (0, 1, 2), 1: (1, 0, 2), 2: (2, 0, 1)}[along]
        p = at[:, order] + 0.37 * seed
        grain = clouds(p, (0.45, 0.010, 0.010), 4, seed)
        rings = np.sin(34 * p[:, 1] + 30 * p[:, 2] + 5 * clouds(p, (0.8, 0.09, 0.09), 3, seed + 1))
        colour = np.array([146, 92, 50.0]) * tone * (1 + 0.15 * grain + 0.10 * rings)[:, None]
        model.add(at, faces, *worn(at, faces, colour, 0.30, 0.0, seed, dirty=0.10, faded=0.04, low=0.06), few)

    wood((-x, -y + 0.02, 0.07), (x, y, tall), 1, 2, 0.86)
    for a in (-x, x - 0.06):
        for b in (-y + 0.03, y - 0.08):
            wood((a, b, 0.0), (a + 0.06, b + 0.05, 0.075), 2, 2, 0.7)
    wood((-x - 0.03, -y - 0.012, tall), (x + 0.03, y + 0.005, tall + 0.045), 3, 0, 0.9)
    wood((-x + 0.02, -y - 0.002, 0.10), (x - 0.02, -y + 0.022, 0.34), 4, 0)
    for number, (a, b) in enumerate(((-x + 0.02, -0.004), (0.004, x - 0.02))):
        wood((a, -y - 0.002, 0.355), (b, -y + 0.022, tall - 0.02), 5 + number, 2)
        if number == 0:
            # Panels that stand out a little.
            for low, high in ((0.42, 0.98), (1.05, tall - 0.10)):
                wood((a + 0.07, -y - 0.010, low), (b - 0.07, -y, high), 8 + number, 2, 1.10, 0.005)
        else:
            (at, faces), few = box((a + 0.07, -y - 0.006, 0.50), (b - 0.07, -y, tall - 0.12), 0.002, few=False, step=0.004)
            model.add(at, faces, np.array([176, 188, 192.0]) * (1 + 0.03 * clouds(at, 0.3, 3, 5))[:, None], 0.08, 0.9, few)
        knob = b - 0.045 if number == 0 else a + 0.045
        put(model, bar([(knob, -y - 0.002, 1.02), (knob, -y - 0.026, 1.035), (knob, -y - 0.026, 1.115), (knob, -y - 0.002, 1.13)], 0.0055, few=5, far=0.05), (186, 156, 92), 0.3, 0.85, 12 + number)
    for a in (-0.28, 0.28):
        put(model, turned([(0.0, 0.0), (0.010, 0.001), (0.009, 0.012), (0.016, 0.018), (0.015, 0.027), (0.0, 0.030)], (a, -y - 0.002, 0.22), (0, -1, 0), few=8), (186, 156, 92), 0.3, 0.85, 14)
    return model


def main():
    path = begin()
    {"burgertray": burgertray, "wardrobe": wardrobe}[os.path.splitext(os.path.basename(path))[0]]().save(path)


if __name__ == "__main__":
    main()
