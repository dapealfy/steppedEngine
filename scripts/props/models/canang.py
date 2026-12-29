"""The daily offering of the island: a square tray of young palm leaf, whose corners are pinned together with thin
ribs, with flowers of four colours in it, one for each side of the world, shredded pandan in the middle and a stick
of incense. It is 0.15 m wide and stands on z = 0. `canang` was put down this morning, and `canangold` is from
yesterday: dry, brown at its edges and with what is left of the incense.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, clouds, facing, fewer, mixed, net, noise  # noqa: E402
from parts import bar, curve, smooth  # noqa: E402
from shape import begin  # noqa: E402

DICE = np.random.default_rng(23)
HALF, HIGH = 0.066, 0.030


def both(model, at, faces, colour, rough, drawn=None, inner=0.86):
    """A thin sheet that one sees from both sides."""
    model.add(at, faces, colour, rough, 0.0, drawn)
    back = None if drawn is None else False if drawn is False else (drawn[0], drawn[1][:, ::-1])
    model.add(at - 0.00022 * facing(at, faces), faces[:, ::-1], np.asarray(colour) * inner, rough, 0.0, back)


def leaf_paint(at, along, across, old, seed, green):
    """Young palm leaf: pale, almost white at its foot, green at its edges, with fine lines along it."""
    lines = noise(np.stack([along * 0.04, across, across * 0], 1), 0.0007, seed)
    colour = mixed(np.array([230, 224, 176.0]), np.array([170, 184, 92.0]), np.clip(green + 0.25 * clouds(at, 0.03, 3, seed), 0, 1))
    colour = colour * (1 + 0.05 * lines)[:, None]
    spots = smooth(0.55, 0.85, clouds(at, 0.012, 4, seed + 3))
    colour = mixed(colour, (150, 112, 62), 0.5 * spots)
    if old:
        colour = mixed(colour, np.array([168, 132, 78.0]) * (1 + 0.1 * lines)[:, None], 0.75 + 0.2 * np.clip(clouds(at, 0.02, 3, seed + 4), -1, 1))
    return colour


def tray(model, old):
    """Its four sides lean outwards and bend a little, and at each corner two of them are pinched together to a
    tip that points out and up."""
    count, rows = 560, 60

    def shape(turn, up):
        # A square whose corners are drawn out into tips, more so higher up.
        cos, sin = np.cos(turn), np.sin(turn)
        far = (np.abs(cos) ** 7 + np.abs(sin) ** 7) ** (-1 / 7)
        corner = np.exp(-(((np.abs(np.abs(cos) - np.abs(sin))) / 0.085) ** 2))
        wide = HALF * (0.84 + 0.19 * up ** 0.8)
        bow = 1 + 0.030 * np.sin(np.pi * up) * (1 - corner)
        out = wide * far * bow + corner * (0.004 + 0.011 * up)
        # The upper edge hangs a little between the corners.
        high = HIGH * up * (0.90 + 0.13 * corner + 0.05 * np.sin(3 * turn + 1.0))
        return np.stack([out * cos, out * sin, high], -1)

    turn = np.linspace(0, 2 * np.pi, count, endpoint=False)
    t, u = np.meshgrid(turn, np.linspace(0, 1, rows), indexing="xy")
    at = shape(t, u).reshape(-1, 3)
    faces = net(rows, count, True)
    a, b = np.meshgrid(np.concatenate([np.pi / 4 * np.arange(1, 9, 2) + it for it in (-0.10, 0.0, 0.10)] + [np.pi / 2 * np.arange(4)]), [0.0, 1.0], indexing="xy")
    a = np.sort(a, axis=1)
    few = shape(a, b).reshape(-1, 3), net(2, a.shape[1], True)
    along = t.reshape(-1) * HALF
    green = 0.08 + 0.42 * u.reshape(-1) ** 3 + 0.40 * smooth(0.96, 1.0, u.reshape(-1))
    wrinkles = 0.00035 * noise(np.stack([along, at[:, 2], along * 0], 1), (0.010, 0.004, 1), 5)
    at = at + facing(at, faces) * wrinkles[:, None]
    both(model, at, faces, leaf_paint(at, along, at[:, 2], old, 7, green), 0.52, few)
    # Its floor.
    x, y = np.meshgrid(np.linspace(-1, 1, 90), np.linspace(-1, 1, 90), indexing="xy")
    floor = np.stack([x * HALF * 0.86, y * HALF * 0.86, 0.0015 + 0.0006 * noise(np.stack([x, y, x * 0], -1), 0.4, 6)], -1).reshape(-1, 3)
    few = np.array([[-1, -1, 0.0012 / HALF], [1, -1, 0.0012 / HALF], [1, 1, 0.0012 / HALF], [-1, 1, 0.0012 / HALF]]) * [HALF * 0.86, HALF * 0.86, HALF]
    model.add(floor, net(90, 90), leaf_paint(floor, floor[:, 0], floor[:, 1], old, 8, 0.2), 0.6, 0.0, (few, np.array([[0, 1, 2], [0, 2, 3]])))
    # The tips of the leaves stick out at the corners, and a rib pins each of them.
    for number, corner in enumerate(np.pi / 4 * np.arange(1, 9, 2)):
        way = np.array([np.cos(corner), np.sin(corner), 0.0])
        side = np.array([-way[1], way[0], 0.0])
        long = [0.046, 0.030, 0.041, 0.022][number]
        lean = DICE.uniform(-0.35, 0.35)
        start = way * HALF * 1.20 + [0, 0, HIGH * 0.62]
        line = np.array([start, start + way * 0.4 * long + side * 0.2 * lean * long + [0, 0, 0.22 * long], start + way * long + side * lean * long + [0, 0, [0.62, 0.35, 0.18, 0.5][number] * long]])
        strip(model, line, 0.0062, old, 20 + number, 0.55)


def strip(model, places, wide, old, seed, green, up=(0, 0, 1.0)):
    """A narrow strip of leaf that ends in a tip, with a fold along its middle."""
    for_fine, for_game = curve(places, 0.0005), curve(places, 0.018)
    made = []
    for line, across in ((for_fine, 13), (for_game if len(for_game) > 2 else np.asarray(places, float), 2)):
        way = np.gradient(line, axis=0)
        way /= np.linalg.norm(way, axis=1)[:, None]
        side = np.cross(way, up)
        side /= np.maximum(np.linalg.norm(side, axis=1), 1e-6)[:, None]
        out = np.cross(side, way)
        share = np.linspace(0, 1, len(line))
        half = 0.5 * wide * np.clip((1 - share) / 0.55, 0.02, 1) ** 0.8
        v = np.linspace(-1, 1, across)
        at = line[:, None] + side[:, None] * (half[:, None] * v[None])[..., None] - out[:, None] * (0.22 * half[:, None] * np.abs(v)[None])[..., None]
        made.append((at.reshape(-1, 3), net(len(line), across)))
    (at, faces), few = made
    along, across = np.repeat(np.arange(len(for_fine)) * 0.0005, 13), np.tile(np.linspace(-0.5, 0.5, 13) * wide, len(for_fine))
    both(model, at, faces, leaf_paint(at, along, across, old, seed, green), 0.5, few)


def petal(model, middle, way, lean, size, kind, paint, seed, old, drawn):
    """One petal. `way` is where its tip points on the ground, and `lean` how far it stands up."""
    long, wide, bend, ruffle = {
        "bract": (1.0, 0.72, 0.30, 0.10), "broad": (0.92, 1.0, 0.42, 0.14), "ruffled": (0.80, 0.62, 0.35, 0.30), "floret": (0.55, 0.52, 0.15, 0.06),
    }[kind]

    def shape(u, v, grain):
        if kind == "bract":
            half = np.sin(np.pi * np.clip(u, 0, 1) ** 0.85) ** 0.75 * (1 - 0.25 * u)
        elif kind == "ruffled":
            half = np.clip(0.30 + 0.70 * np.sin(np.pi * np.clip(0.10 + 0.72 * u, 0, 1)), 0, 1)
        else:
            half = np.sin(np.pi * np.clip(0.06 + 0.86 * u, 0, 1)) ** 0.6
        x = size * long * (u - 0.5)
        y = 0.5 * size * wide * half * v
        z = size * bend * ((u - 0.45) ** 2 * 1.2 - 0.35 * v * v * half)
        if grain:
            z = z + size * ruffle * u * noise(np.stack([x + 0.3 * seed, y, 0 * x], -1), size * 0.22, seed) + size * 0.05 * np.sin(6 * v + seed) * u
        cos, sin = np.cos(lean), np.sin(lean)
        x, z = x * cos - z * sin, x * sin + z * cos
        a, b = np.cos(way), np.sin(way)
        return np.stack([middle[0] + x * a - y * b, middle[1] + x * b + y * a, middle[2] + z], -1)

    rows, across = (34, 24) if kind != "floret" else (18, 14)
    u, v = np.meshgrid(np.linspace(0, 1, rows), np.linspace(-1, 1, across), indexing="ij")
    at, faces = shape(u, v, True).reshape(-1, 3), net(rows, across)
    few = False
    if drawn:
        p, q = np.meshgrid([0.0, 0.5, 1.0], [-1.0, 1.0], indexing="ij")
        few = shape(p, q, False).reshape(-1, 3), net(3, 2)
    # What reaches the sides of the tray bends up along them.
    room = 0.965 * HALF * (0.84 + 0.19 * np.clip(at[:, 2] / HIGH, 0, 1) ** 0.8)
    over = np.maximum(np.abs(at[:, :2]) - room[:, None], 0) * (at[:, 2:] < HIGH + 0.002)
    at = at + np.column_stack([-np.sign(at[:, 0]) * over[:, 0], -np.sign(at[:, 1]) * over[:, 1], 0.8 * over.sum(1)])
    at[:, 2] = np.maximum(at[:, 2], 0.0025)
    s, t = u.reshape(-1), v.reshape(-1)
    veins = np.abs(np.sin(9 * t * (1.2 - 0.5 * s) + 3 * s)) ** 6
    colour = np.asarray(paint, np.float32) * DICE.uniform(0.86, 1.10) * (1 + 0.05 * noise(at, 0.004, seed))[:, None]
    colour = mixed(colour, np.asarray(paint, np.float32) * 0.70, 0.35 * veins + 0.30 * smooth(0.30, 0.0, s))
    colour = mixed(colour, np.minimum(np.asarray(paint, np.float32) * 1.25 + 18, 255), 0.35 * smooth(0.70, 1.0, s))
    if old:
        colour = mixed(colour, np.array([118, 84, 54.0]), np.clip(0.55 + 0.55 * clouds(at, 0.010, 3, seed) + 0.4 * smooth(0.7, 1.0, np.maximum(s, np.abs(t))), 0, 0.95))
    both(model, at, faces, colour, 0.58, few, 0.9)


def flowers(model, old):
    """A heap with a colour for each corner of the world. Returns how high it is at any place."""
    heap = lambda x, y: 0.017 + 0.021 * np.clip(1 - np.maximum(np.abs(x), np.abs(y)) / (HALF * 1.05), 0, 1) ** 0.6
    kinds = [
        # The corner, the kind of petal, its size, its paints and how many.
        ((1, 1), "broad", 0.026, [(240, 142, 150), (246, 170, 170), (234, 118, 134)], 74),
        ((-1, 1), "bract", 0.027, [(186, 30, 138), (204, 52, 154), (158, 22, 118)], 66),
        ((-1, -1), "ruffled", 0.021, [(248, 170, 18), (252, 192, 36), (240, 146, 14)], 120),
        ((1, -1), "ruffled", 0.024, [(210, 28, 32), (228, 44, 40), (184, 18, 28)], 86),
    ]
    number = 0
    for corner, kind, size, paints, count in kinds:
        for one in range(count):
            x, y = np.array(corner) * HALF * DICE.uniform(0.04, 0.88, 2)
            # Those that come first lie below the others.
            z = heap(x, y) * (0.40 + 0.62 * one / count) + 0.002
            petal(model, (x, y, z), DICE.uniform(0, 2 * np.pi), DICE.uniform(-0.75, 0.75), size * DICE.uniform(0.82, 1.15), kind, paints[number % len(paints)], number, old, one > count - 5)
            number += 1
    # A few heads of blue hydrangea between the pink and the purple ones.
    for one in range(26):
        x, y = HALF * DICE.uniform(-0.26, 0.20), HALF * DICE.uniform(0.60, 0.88)
        middle = np.array([x, y, heap(x, y) + 0.003 + 0.005 * DICE.random()])
        tilt = DICE.uniform(-0.4, 0.4)
        for leaf in range(4):
            way = tilt + leaf * np.pi / 2
            petal(model, middle + 0.0042 * np.array([np.cos(way), np.sin(way), 0.15]), way, 0.25, 0.015, "floret", [(150, 186, 218), (186, 208, 226), (206, 222, 214)][one % 3], 400 + 4 * one + leaf, old, False)
    return heap


def pandan(model, heap, old):
    """Leaves cut into threads as fine as hair, that curl as they dry."""
    for one in range(170):
        turn, far = DICE.uniform(0, 2 * np.pi), 0.030 * np.sqrt(DICE.random())
        middle = np.array([far * np.cos(turn), far * np.sin(turn), 0.0])
        way, bend = DICE.uniform(0, 2 * np.pi), DICE.uniform(-150, 150)
        long = DICE.uniform(0.018, 0.040)
        share = np.linspace(-0.5, 0.5, 34)
        angle = way + bend * long * share + 0.9 * np.sin(DICE.uniform(4, 11) * share + one)
        step = long / 33 * np.stack([np.cos(angle), np.sin(angle)], 1)
        flat = middle[:2] + np.cumsum(step, 0) - step.sum(0) / 2
        top = heap(0.0, 0.0) * (0.82 + 0.34 * one / 170) + 0.005 * (1 - (np.hypot(flat[:, 0], flat[:, 1]) / 0.045) ** 2)
        high = np.maximum(top + 0.0035 * np.sin(DICE.uniform(5, 14) * share + 2 * one), 0.004)
        from fine import pipe

        at, faces = pipe(np.column_stack([flat, high]), 0.00075 * np.clip(1.2 - 1.6 * np.abs(share), 0.35, 1), 7)
        shade = DICE.uniform(0.7, 1.25)
        colour = mixed(np.array([46, 104, 44.0]), np.array([112, 152, 74.0]), smooth(-0.3, 0.7, noise(at, 0.007, one))) * shade
        if old:
            colour = mixed(colour, (104, 92, 52), 0.7)
        model.add(at, faces, np.clip(colour, 0, 255), 0.6, 0.0, False)


def cover(model, old):
    """What the game draws of the heap: one skin over all flowers, at the height where most of them are."""
    points = np.concatenate([it[0] for it in model.seen[4:]])
    grid = np.linspace(-0.94, 0.94, 9) * HALF
    x, y = np.meshgrid(grid, grid, indexing="xy")
    high = np.zeros_like(x)
    for index in np.ndindex(x.shape):
        near = (np.abs(points[:, 0] - x[index]) < 0.0065) & (np.abs(points[:, 1] - y[index]) < 0.0065) & (points[:, 2] < 0.05)
        high[index] = np.quantile(points[near, 2], 0.86) if near.sum() > 20 else 0.010
    edge = np.maximum(np.abs(x), np.abs(y)) > 0.93 * HALF
    high[edge] = np.minimum(high[edge], 0.020)
    return np.stack([x, y, high], -1).reshape(-1, 3), net(9, 9)


def incense(model, old):
    """A thin stick of bamboo, red at its foot, whose upper half burns down to grey ash."""
    foot, top = np.array([0.020, 0.030, 0.012]), np.array([0.052, 0.058, 0.150 if not old else 0.070])
    line = np.array([foot, 0.5 * (foot + top) + [0.001, -0.001, 0.0], top])
    (at, faces), few = bar(line, 0.00115, few=3, far=0.2, step=0.0006)
    share = np.clip((at[:, 2] - foot[2]) / (0.150 - foot[2]), 0, 1)
    colour = mixed(np.array([186, 32, 34.0]), np.array([112, 74, 50.0]), smooth(0.38, 0.40, share))
    colour = mixed(colour, (176, 172, 164), smooth(0.80, 0.82, share))
    colour = mixed(colour, (232, 96, 30), np.exp(-(((share - 0.80) / 0.010) ** 2)) * (0 if old else 1))
    if old:
        colour = mixed(colour, (52, 42, 38), smooth(0.36, 0.40, share))
    low = few[0].copy()
    middle = low.mean(0)
    # From afar it would break up, so the game draws it a little thicker.
    axis = (top - foot) / np.linalg.norm(top - foot)
    along = ((low - middle) @ axis)[:, None] * axis
    low = middle + along + 1.25 * (low - middle - along)
    model.add(at, faces, colour, 0.75, 0.0, (low, few[1]))


def main():
    path = begin()
    old = os.path.splitext(os.path.basename(path))[0] == "canangold"
    model = Fine()
    tray(model, old)
    heap = flowers(model, old)
    pandan(model, heap, old)
    skin = cover(model, old)
    # The skin has the place of the flowers that are only seen in its picture.
    model.drawn.append(skin)
    for places, wide in (
        ([(0.006, 0.040, 0.012), (0.010, 0.046, 0.050), (0.016, 0.050, 0.082)], 0.0070),
        ([(0.034, 0.024, 0.014), (0.040, 0.026, 0.046), (0.044, 0.024, 0.076)], 0.0060),
        ([(-0.046, 0.018, 0.012), (-0.050, 0.020, 0.044), (-0.058, 0.019, 0.066)], 0.0056),
    ):
        strip(model, np.array(places), wide, old, int(1000 * wide), 0.5, up=(0.3, -1.0, 0.0))
    incense(model, old)
    model.save(path)


if __name__ == "__main__":
    main()
