"""A storm lantern that burns kerosene: red paint with chips and rust, a tank with a dent, a sooty glass behind
two crossed wires, and its wire handle, which hangs down behind.

The numbers are millimetres of the lantern whose proportions it has, Lantern_01 by Rajil Jose Macatangay (CC0,
Poly Haven). Its glass is only there where it is dirty: props aren't transparent, and one should see the flame.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cloth import calmed, curve, spaced  # noqa: E402
from fine import Fine, clouds, facing, flat, mixed, net, noise, pipe  # noqa: E402
from shape import begin, smooth  # noqa: E402

SIZE = 0.270 / 238.2
# How far out and how high, from the middle of the foot along the outside.
TANK = ((0, 1.8), (43.5, 1.4), (47.6, 0.0), (48.6, 1.1), (47.8, 2.4), (47.8, 5.2), (47.4, 8.1), (46.5, 10.9), (45.4, 13.9), (45.2, 20.6), (44.4, 21.6), (43.9, 22.8), (43.9, 29.3),
        (42.8, 30.3), (41.3, 31.9), (38.0, 35.0), (33.7, 37.8), (28.9, 39.6), (24.7, 40.3), (18.6, 41.4))
COLLAR = ((18.9, 41.2), (18.9, 42.0), (18.2, 42.5), (17.6, 43.6), (17.6, 49.3), (17.3, 51.3), (16.5, 53.2), (15.5, 54.9), (14.9, 56.7), (14.6, 59.0))
PLATE = ((13.6, 58.7), (24.2, 58.8), (26.1, 59.8), (26.7, 60.7), (27.0, 63.4), (28.0, 63.3), (28.5, 64.1), (28.0, 65.0), (27.1, 65.1), (26.4, 64.4), (26.1, 61.0), (24.8, 59.7), (13.4, 59.4),
         (11.7, 60.4), (11.5, 67.0), (10.8, 69.1), (9.7, 71.0), (8.3, 72.6), (6.5, 74.0), (0, 74.6))
GLASS = ((25.2, 62.5), (25.9, 66.8), (27.6, 69.3), (29.7, 71.6), (31.5, 74.4), (32.9, 77.4), (34.2, 80.4), (35.0, 83.4), (35.2, 87.1), (35.1, 90.8), (34.9, 94.6), (34.6, 98.2), (34.5, 101.5),
         (34.0, 104.7), (33.4, 107.9), (32.4, 110.9), (31.1, 113.9), (29.7, 116.8), (28.3, 119.4), (27.1, 122.1), (26.2, 124.6), (25.8, 128.0))
CHIMNEY = ((25.0, 134.0), (25.8, 128.0), (27.3, 125.0), (28.4, 125.9), (27.3, 127.3), (26.9, 131.4), (26.4, 132.4), (21.5, 137.7), (21.1, 138.7), (21.1, 164.8), (18.1, 167.6), (18.1, 190.6), (19.4, 191.8),
           (19.4, 194.8), (18.2, 194.8), (16.9, 191.1), (16.9, 172.0))
HOOD = ((25.4, 174.0), (25.6, 161.7), (26.5, 158.6), (28.0, 155.2), (30.3, 152.2), (33.1, 149.4), (34.7, 148.2), (35.5, 149.3), (33.9, 150.4), (31.3, 153.0), (29.1, 155.8), (27.7, 159.0), (26.9, 161.9),
        (26.9, 170.5), (26.1, 172.1), (26.1, 183.6), (25.7, 185.8), (24.5, 187.2), (22.4, 187.9), (18.0, 188.6))
LID = ((0, 204.6), (19.4, 204.4), (21.4, 203.0), (27.7, 201.5), (27.9, 200.1), (29.0, 200.1), (29.0, 202.3), (22.1, 204.1), (20.0, 206.7), (8.0, 207.0), (5.5, 208.2), (0, 208.4))
# The right one of the two pipes at its sides, seen from the front, from below the lid into the tank.
SIDE = ((22.5, 169.5), (32.0, 170.0), (40.5, 168.0), (45.8, 161.5), (47.5, 152.0), (49.6, 118.0), (52.6, 76.0), (54.4, 53.0), (52.4, 43.5), (46.0, 37.5), (37.0, 34.0))
# The wires around the glass: how high their middle is, how steep they are and how far away from it.
GUARDS = ((92.0, 0.80), (92.6, -0.80))
WICK = 83.0

RED, FADED = (140, 27, 22), (165, 52, 40)
STEEL, RUST, DEEP_RUST, ZINC = (92, 88, 83), (118, 70, 42), (62, 38, 27), (128, 125, 118)
SOOT, BRASS, MUD = (24, 20, 17), (116, 88, 50), (92, 72, 54)

# Where something has hit it: the place, how far that reaches, and which way it has been pushed, in millimetres.
DENTS = (((-34, -30, 17), 15, (3.0, 2.7, 0.2)), ((41, -21, 12), 9, (-1.9, 1.1, 0.0)), ((-15, -31, 152), 11, (1.2, 3.0, 1.8)), ((22, 14, 203), 14, (-0.6, -0.4, -2.6)),
         ((51, 0, 98), 22, (-2.4, 0.6, 0.0)), ((30, -12, 38), 9, (-0.6, 0.3, -1.6)))


def dented(at):
    """Where places of the lantern are after some years with it. It leans a little since then."""
    at = np.asarray(at, float)
    out = at.copy()
    for place, reach, way in DENTS:
        out += np.exp(-((np.linalg.norm(at - np.array(place) * SIZE, axis=-1) / (reach * SIZE)) ** 2))[..., None] * np.array(way) * SIZE
    for axis in range(3):
        out[..., axis] += 0.00035 * noise(at, 0.035, 60 + axis)
    above = np.maximum(at[..., 2] - 0.045, 0)
    out[..., 0] += 0.018 * above
    out[..., 1] -= 0.010 * above
    return out


def turned(profile, step=0.0005, around=None):
    """A body as from a lathe: fine for looking at it, and with as few triangles as one can do with."""
    profile = np.array(profile, float) * SIZE
    fine = spaced(profile, step, False)
    many = int(2 * np.pi * profile[:, 0].max() / 0.0006)
    few = around or int(np.clip(profile[:, 0].max() / 0.0018, 14, 30))
    out = []
    for line, count in ((fine, many), (plainer(profile), few)):
        turn = np.linspace(0, 2 * np.pi, count, endpoint=False)
        far = line[:, :1] * halfway(count)
        at = np.stack([far * np.cos(turn), far * np.sin(turn), np.repeat(line[:, 1:], count, 1)], -1)
        out.append((at.reshape(-1, 3), net(len(line), count, True)))
    return out


def halfway(corners):
    """How much larger something with so few corners has to be to lie as much outside of a circle as inside."""
    return 0.5 + 0.5 / np.cos(np.pi / corners)


def plainer(line, off=0.00032):
    """A line without the points that hardly change it."""
    if len(line) < 3:
        return line
    way = line[-1] - line[0]
    to = line[1:-1] - line[0]
    share = np.clip((to @ way) / max(way @ way, 1e-12), 0, 1)
    far = np.linalg.norm(to - share[:, None] * way, axis=1)
    worst = far.argmax()
    if far[worst] < off:
        return line[[0, -1]]
    return np.concatenate([plainer(line[: worst + 2], off)[:-1], plainer(line[worst + 1 :], off)])


def bent(places, thick, sides=(14, 5), step=(0.0006, 0.007), closed=False):
    """A wire through some places in millimetres, fine and plain."""
    places = np.array(places, float) * SIZE
    if closed:
        places = np.concatenate([places, places[:1]])
    out = []
    for around, far in zip(sides, step):
        line = curve(places, far) if len(places) > 2 else spaced(places, far, False)
        line = line[:-1] if closed else line
        out.append(pipe(line, thick * SIZE * halfway(around), around, closed))
    return out


# ------------------------------------------------------------------------------------------------ what it looks like


def rubbed(at, faces, times=10):
    """How much of an edge there is, where paint goes first: above nothing if it stands out."""
    return ((at - calmed(at, faces, times)) * facing(at, faces)).sum(1) / 0.00012


def painted(at, faces, seed=0, soot=0.0):
    """Red paint that has gone at edges, with rust there, some mud from below, and soot."""
    edge = np.clip(rubbed(at, faces), -1, 1.5)
    big, small = clouds(at, 0.026, 5, seed + 1), clouds(at, 0.0055, 4, seed + 2)
    chip = smooth(0.30, 0.52, 0.55 * edge + 0.36 * small + 0.30 * big - 0.12)
    around = smooth(0.02, 0.40, 0.55 * edge + 0.36 * small + 0.30 * big - 0.12) * (1 - chip)
    runs = smooth(0.15, 0.8, clouds(at, (0.0035, 0.0035, 0.040), 3, seed + 3)) * smooth(-0.4, 0.5, big)
    paint = mixed(RED, FADED, np.clip(0.35 + 0.5 * big + 0.5 * smooth(0.2, 1, facing(at, faces)[:, 2]), 0, 1)) * (1 + 0.07 * small)[:, None]
    paint = mixed(paint, (84, 40, 28), 0.55 * np.maximum(around, 0.55 * runs))
    metal = mixed(mixed(DEEP_RUST, RUST, 0.5 + 0.6 * small), STEEL, smooth(0.5, 1.1, edge + 0.4 * small))
    bare = smooth(0.5, 1.1, edge + 0.4 * small)
    colour, rough, shine = mixed(paint, metal, chip), mixed(0.42 + 0.16 * around + 0.10 * big, mixed(0.92, 0.45, bare), chip), 0.75 * chip * bare
    colour, rough, shine = dirty(at, colour, rough, shine, seed, soot)
    return at + facing(at, faces) * (-0.00016 * chip + 0.00004 * small)[:, None], colour, rough, shine


def dull(at, faces, seed=0, soot=0.0, colour=ZINC, rusty=0.0):
    """Bare metal: zinc or brass that has gone dull, and rusts."""
    big, small = clouds(at, 0.016, 5, seed + 11), clouds(at, 0.0035, 4, seed + 12)
    rust = smooth(0.15, 0.75, big + 0.5 * small + rusty)
    paint = mixed(mixed(colour, tuple(0.55 * it for it in colour), 0.5 + 0.5 * small), mixed(DEEP_RUST, RUST, 0.5 + 0.6 * small), rust)
    return at, *dirty(at, paint, mixed(0.46 + 0.10 * small, 0.90, rust), mixed(0.85, 0.05, rust), seed, soot)


def dirty(at, colour, rough, shine, seed, soot):
    low = smooth(0.030, 0.002, at[:, 2]) * 0.8
    mud = smooth(0.25, 0.75, clouds(at, 0.012, 5, seed + 21) * 0.6 + low)
    colour, rough, shine = mixed(colour, mixed(MUD, (124, 102, 78), 0.5 + 0.5 * clouds(at, 0.01, 3, seed + 22)), 0.9 * mud), mixed(rough, 0.95, mud), shine * (1 - mud)
    black = np.clip(soot * (1 + 0.45 * clouds(at, 0.018, 4, seed + 23)), 0, 1)
    return mixed(colour, SOOT, black), mixed(rough, 0.96, black), shine * (1 - black)


# ------------------------------------------------------------------------------------------------ its parts


def put(model, made, how, seed=0, **more):
    (at, faces), few = made
    soot = more.pop("soot", None)
    if soot is not None:
        more["soot"] = soot(at / SIZE)
    points, *look = how(at, faces, seed, **more)
    model.add(dented(points), faces, *look, (dented(few[0]), few[1]))


def pipes(model):
    """The two pipes at its sides: oval, with a groove pressed into them."""
    for side in (1, -1):
        out = []
        for count in (90, 10):
            line = curve([(x * SIZE, 0, z * SIZE) for x, z in SIDE], 0.0006)
            if count == 10:
                # It needs corners where something has hit it as well.
                line = plainer(np.concatenate([dented(line), line], 1), 0.0004)[:, 3:]
            way = np.gradient(line, axis=0)
            way /= np.linalg.norm(way, axis=1)[:, None]
            turn = np.linspace(0, 2 * np.pi, count, endpoint=False)
            across, deep = 5.7 * halfway(count) * np.cos(turn), 7.6 * halfway(count) * np.sin(turn)
            groove = 0.75 * (np.exp(-((across / 1.3) ** 2))) if count > 20 else 0
            deep = deep - np.sign(deep) * groove
            aside = np.stack([way[:, 2], np.zeros(len(line)), -way[:, 0]], 1)
            rows = line[:, None] + (across[None, :, None] * aside[:, None] + deep[None, :, None] * np.array([0, 1.0, 0])) * SIZE
            points, faces = rows.reshape(-1, 3), net(len(rows), count, True)
            points = points * [side, 1, 1]
            out.append((points, faces if side < 0 else faces[:, ::-1]))
        put(model, outwards(out), painted, 30 + side)
        # Where the handle hangs in it.
        ear = [bent([(side * 49.0, y, 157.4) for y in (-3.4, 3.4)], 3.0, (24, 8), (0.0006, 0.004)), bent([(side * 50.0, 0, 157.4), (side * 56.5, 0, 157.4)], 1.9, (20, 6), (0.0006, 0.004))]
        for it in ear:
            put(model, it, dull, 40, rusty=0.3)


def outwards(pair):
    """Turns the triangles around if they look inwards."""
    out = []
    for points, faces in pair:
        middle = points.mean(0)
        a, b, c = (points[faces[:, it]] - middle for it in range(3))
        out.append((points, faces if (a * np.cross(b, c)).sum() > 0 else faces[:, ::-1]))
    return out


def glass_out(high):
    """How far out the glass is at a height."""
    line = np.array(GLASS)
    return np.interp(high, line[:, 1], line[:, 0])


def wires(model):
    turn = np.linspace(0, 2 * np.pi, 40, endpoint=False)
    for number, (middle, steep) in enumerate(GUARDS):
        ring, out = [], 38.0
        for it in turn:
            for _ in range(4):
                high = np.clip(middle + steep * out * np.cos(it), 64.5, 122.5)
                out = glass_out(high) + 2.6
            ring.append((out * np.cos(it), out * np.sin(it), high))
        put(model, bent(ring, 1.05, (14, 4), (0.0006, 0.0085), True), dull, 50 + number, rusty=0.05)
    # What lifts the glass: a wire from pipe to pipe, with a lever at the right one.
    put(model, bent([(-51, 3, 60), (-40, 8, 60.5), (-24, 17, 61.5), (0, 24.6, 62), (24, 17, 61.5), (41, 8.5, 61.5), (50, 9.5, 63), (57, 9, 68), (60, 6, 77), (59.5, 4, 86), (56, 5.5, 88), (54.5, 7.5, 83)], 1.1, (14, 5), (0.0006, 0.009)),
        dull, 55, rusty=0.1)
    # The loop on its lid.
    put(model, bent([(-3.5, 0, 207.5), (-6.5, 0, 210), (-9.5, -0.6, 215), (-14, -1.6, 227), (-10.5, -2.4, 233), (0, -3.0, 237.4), (10.5, -2.4, 233), (14, -1.6, 227), (9.5, -0.6, 215), (6.5, 0, 210), (3.5, 0, 207.5)], 1.15, (14, 5), (0.0006, 0.008)),
        dull, 56, rusty=0.15)
    put(model, handle(), dull, 57, rusty=0.12)


def handle():
    """The big wire handle has fallen back and leans on the tank."""
    shape = np.array([(54.5, 0), (55.8, 6), (53.6, 22), (50.5, 56), (47.6, 82), (42.0, 104), (30.0, 122), (15.0, 131.5), (7.0, 132.5), (0, 130.5)])
    shape = np.concatenate([shape, shape[-2::-1] * [-1, 1]])
    tank = np.array(TANK[2:])
    for angle in np.radians(np.arange(60, 2, -0.5)):
        places = np.stack([shape[:, 0], shape[:, 1] * np.sin(angle), 157.4 - shape[:, 1] * np.cos(angle)], 1)
        low = places[places[:, 2] < 41]
        if len(low) and (np.hypot(low[:, 0], low[:, 1]) < np.interp(low[:, 2], tank[:, 1], tank[:, 0]) + 1.6).any():
            break
    places[len(places) // 2 + 1 :, 1] += 0.8
    return bent(places, 1.3, (16, 5), (0.0006, 0.010))


def fittings(model):
    # The cap of the tank, with a rim that fingers can hold, on a neck that leans to the front.
    way = np.array([0.10, -0.50, 0.86])
    way /= np.linalg.norm(way)
    side = np.cross(way, [0, 0, 1.0])
    side /= np.linalg.norm(side)
    up = np.cross(side, way)
    foot = np.array([3.0, -33.5, 33.0]) * SIZE
    for profile, how, seed, ribbed in ((((9.0, 0), (9.0, 6.0), (0, 6.2)), painted, 61, False), (((0, 4.9), (10.4, 4.9), (11.0, 5.5), (11.0, 10.4), (10.2, 11.3), (8.4, 11.6), (7.6, 12.6), (0, 13.0)), dull, 62, True)):
        made = []
        for number, (at, faces) in enumerate(turned(profile, around=16)):
            turn = np.arctan2(at[:, 1], at[:, 0])
            if ribbed and not number:
                on = smooth(10.2, 10.8, np.hypot(at[:, 0], at[:, 1]) / SIZE)
                at = at * (1 + np.pad((0.030 * on * np.cos(30 * turn))[:, None] * [1, 1], ((0, 0), (0, 1))))
            made.append((foot + at[:, :1] * side + at[:, 1:2] * up + at[:, 2:] * way, faces))
        put(model, outwards(made), how, seed, **({"rusty": 0.12} if how is dull else {}))
    # The wheel that turns the wick up, on its axle.
    way = np.array([0.80, -0.56, 0.20])
    way /= np.linalg.norm(way)
    start = np.array([10.0, -7.0, 48.0])
    put(model, bent([start, start + 34 * way], 1.2, (14, 5), (0.0006, 0.02)), dull, 63, rusty=0.1)
    side = np.cross(way, [0, 0, 1.0])
    side /= np.linalg.norm(side)
    up = np.cross(side, way)
    made = []
    for number, (at, faces) in enumerate(turned(((0, 33.0), (6.4, 33.0), (7.2, 33.6), (7.2, 35.2), (6.4, 35.8), (2.6, 35.8), (2.0, 37.0), (0, 37.2)), around=14)):
        turn = np.arctan2(at[:, 1], at[:, 0])
        if not number:
            at = at * (1 + np.pad((0.045 * smooth(6.0, 6.8, np.hypot(at[:, 0], at[:, 1]) / SIZE) * np.cos(22 * turn))[:, None] * [1, 1], ((0, 0), (0, 1))))
        made.append((start * SIZE + at[:, :1] * side + at[:, 1:2] * up + at[:, 2:] * way, faces))
    put(model, outwards(made), dull, 64, colour=BRASS)
    # Three strips that carry the lid.
    for it in (0.5, 2.6, 4.7):
        c, s = np.cos(it), np.sin(it)
        put(model, bent([(18.6 * c, 18.6 * s, 189.0), (18.9 * c, 18.9 * s, 204.8)], 1.5, (12, 4), (0.0006, 0.02)), dull, 65, soot=lambda at: 0.8 + 0 * at[:, 2])


def burner(model):
    """The wick with its flame. What is bright here only shines in the light that somebody puts there."""
    box = [(x, y) for x, y in ((-6.2, -2.0), (6.2, -2.0), (6.2, 2.0), (-6.2, 2.0))]
    rows = np.array([[(x, y, z) for x, y in box] for z in (72.0, WICK)] + [[(0, 0, WICK)] * 4]) * SIZE
    at, faces = rows.reshape(-1, 3), net(3, 4, True)
    model.add(dented(at), faces, (60, 46, 34), 0.8, 0.0)
    line = np.array([(0, 0, WICK - 1), (0, 0, WICK + 4), (0, 0, WICK + 9), (0.3, 0, WICK + 15), (0.7, 0, WICK + 21), (0.6, 0, WICK + 26), (0.4, 0, WICK + 30)])
    thick = np.array([3.4, 5.6, 6.6, 5.4, 3.3, 1.5, 0.3])
    made = []
    for count, step in ((40, 0.0006), (8, 0.0055)):
        places = curve(line * SIZE, step)
        at, faces = pipe(places, np.interp(places[:, 2], line[:, 2] * SIZE, thick * SIZE), count)
        at[:, 1] *= 0.6
        made.append((at, faces))
    (at, faces), few = outwards(made)
    high = smooth(WICK, WICK + 28, at[:, 2] / SIZE)
    model.add(dented(at), faces, mixed((255, 236, 176), (255, 178, 84), high), 0.9, 0.0, (dented(few[0]), few[1]))


def glass(model):
    """Soot under its upper rim, dust and specks everywhere else, more of them further up. All of the glass is
    there to be looked at, but only what is dirty gets drawn."""
    line = spaced(np.array(GLASS) * SIZE, 0.0006, False)
    turn = np.linspace(0, 2 * np.pi, 380, endpoint=False)
    at = np.stack([line[:, :1] * np.cos(turn), line[:, :1] * np.sin(turn), np.repeat(line[:, 1:], 380, 1)], -1).reshape(-1, 3)
    high = (at[:, 2] / SIZE - 62.5) / 65.5
    stain = clouds(at, 0.012, 5, 81)
    colour = mixed((96, 74, 50), (30, 22, 16), smooth(0.35, 0.85, high + 0.12 * stain)) * (1 + 0.2 * stain)[:, None]
    dice, points, faces = np.random.default_rng(12), [], []

    def place(turn, high):
        z = 62.5 + 65.5 * high
        out = glass_out(z)
        return np.array([out * np.cos(turn), out * np.sin(turn), z]) * SIZE

    # The band of soot, with a ragged lower edge.
    count = 44
    turns = np.linspace(0, 2 * np.pi, count, endpoint=False)
    lows = 0.80 + 0.055 * noise(np.stack([2 * np.cos(turns), 2 * np.sin(turns), 0 * turns], 1), 1.0, 5) + dice.uniform(-0.035, 0.035, count)
    for row in (lambda it: lows[it], lambda it: 0.90, lambda it: 1.0):
        points += [place(turns[it], row(it)) for it in range(count)]
    faces += net(3, count, True).tolist()
    # The rim at its foot.
    start = len(points)
    for row in (0.0, 0.035):
        points += [place(it, row) for it in turns]
    faces += (net(2, count, True) + start).tolist()
    # Specks and smears, fewer in front of the flame.
    for _ in range(330):
        where, high = dice.uniform(0, 2 * np.pi), 0.04 + 0.80 * dice.random() ** 0.55
        if 0.28 < high < 0.62 and dice.random() < 0.6:
            continue
        size, long, lean = dice.uniform(0.35, 1.05) * (0.8 + 0.8 * high**3), dice.uniform(1.0, 2.6), dice.normal(np.pi / 2, 0.5)
        start, corners = len(points), 5
        for corner in range(corners):
            way = 2 * np.pi * corner / corners + dice.uniform(-0.35, 0.35)
            a, b = size * long * dice.uniform(0.7, 1.3) * np.cos(way), size * dice.uniform(0.7, 1.3) * np.sin(way)
            points.append(place(where + (a * np.cos(lean) - b * np.sin(lean)) / 33, high + (a * np.sin(lean) + b * np.cos(lean)) / 65.5))
        faces += [[start, start + it, start + it + 1] for it in range(1, corners - 1)]
    model.add(dented(at), net(len(line), 380, True), colour, 0.85, 0.0, (dented(np.array(points)), np.array(faces)))


def main():
    out = begin()
    model = Fine()
    put(model, turned(TANK, around=30), painted, 1)
    holes = lambda at: 0.95 * smooth(1.35, 1.05, np.hypot(((np.arctan2(at[:, 1], at[:, 0]) * 17.6) % 5.53) - 2.76, at[:, 2] - 46.6))
    put(model, turned(COLLAR, around=18), dull, 2, colour=BRASS, rusty=-0.1, soot=holes)
    put(model, turned(PLATE, around=22), dull, 3, colour=BRASS, rusty=-0.05, soot=lambda at: 0.75 * smooth(60, 73, at[:, 2]) * (np.hypot(at[:, 0], at[:, 1]) < 13))
    put(model, turned(CHIMNEY, around=20), painted, 4, soot=lambda at: np.maximum(0.9 * smooth(176, 192, at[:, 2]), 0.75 * smooth(135, 126, at[:, 2])))
    put(model, turned(HOOD, around=24), painted, 5, soot=lambda at: 0.35 * smooth(182, 189, at[:, 2]))
    put(model, turned(LID, around=24), painted, 6, soot=lambda at: 0.9 * smooth(204.5, 201.0, at[:, 2]))
    pipes(model)
    wires(model)
    fittings(model)
    burner(model)
    glass(model)
    model.save(out)


if __name__ == "__main__":
    main()
