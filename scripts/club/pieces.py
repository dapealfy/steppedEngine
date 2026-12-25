"""Walls, stairs, counters, lamps, curtains and other things that several rooms of the
club have. Each is built in the place and direction of the kit that it gets."""

import math
import random

import numpy as np

from kit import TAU, arch_height, unit, vec
from materials import GLOWS

# Light, in linear colours.
WARM = (1.0, 0.56, 0.22)
AMBER = (1.0, 0.42, 0.10)
CANDLE = (1.0, 0.48, 0.15)
RED = (1.0, 0.045, 0.025)
PINK = (1.0, 0.12, 0.34)
GREEN = (0.10, 1.0, 0.30)
BLUE = (0.10, 0.26, 1.0)
COOL = (0.72, 0.84, 1.0)
WHITE = (1.0, 0.88, 0.70)


class Rooms:
    """Numbers of the rooms. Match club.rs."""

    STREET, GARDEN, BAR, LOUNGE, STAIRS, HALL, MIRRORS, CINEMA, VELVET, ROOF, SHELL = range(11)


# Walls.


def wall(kit, a, b, low, high, front, back, holes=(), thick=0.3, rooms=(0, 0), reveal=None, tints=((1, 1, 1), (1, 1, 1)),
         finer=(1.0, 1.0), colour=(0.5, 0.45, 0.4), sides=(True, True), solid=True, shift=(0, 0), top=None, lower=0.0):
    """A wall between two places, seen from its front with `a` on the left. Holes are
    left, low, right and high, from `a` and from the foot, or arches. Its front ends
    `lower` than its back, as it does below eaves."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    long = float(np.linalg.norm(b - a))
    degrees = math.degrees(math.atan2(b[1] - a[1], b[0] - a[0]))
    own = kit.placed((a[0], a[1], low), degrees)
    height = high - low
    half = 0.5 * thick
    heap = kit.heap
    mirrored = []
    for hole in holes:
        if isinstance(hole, dict):
            mirrored.append({**hole, "left": long - hole["right"], "right": long - hole["left"]})
        else:
            mirrored.append((long - hole[2], hole[1], long - hole[0], hole[3]))
    if sides[0] and front:
        heap.room = rooms[0]
        own.patch((0, -half, 0), (1, 0, 0), (0, 0, 1), long, height - lower, front, holes, tints[0], finer[0], shift)
    if sides[1] and back:
        heap.room = rooms[1]
        own.patch((long, half, 0), (-1, 0, 0), (0, 0, 1), long, height, back, mirrored, tints[1], finer[1], shift)
    heap.room = rooms[1] if rooms[1] else rooms[0]
    if rooms[0] != rooms[1]:
        for hole in holes:
            l, low_, r, top_ = (hole["left"], hole["low"], hole["right"], hole["top"]) if isinstance(hole, dict) else hole
            gate(own, rooms, [(l, 0, low_), (r, 0, low_), (r, 0, top_), (l, 0, top_)])
    material = reveal or back or front
    if thick > 0.02:
        for hole in holes:
            frame(own, hole, half, material)
        if top:
            own.box((0, -half, height - 0.001), (long, half, height + 0.001), top, skip="wesnd", fine=1.5)
    if solid:
        blocks(own, long, height - lower, half, holes, colour)
    return own


def gate(kit, rooms, places):
    """An opening that shows one room to those in another."""
    kit.heap.gates.append(dict(rooms=list(rooms), places=[kit.world(it).tolist() for it in places]))


def frame(own, hole, half, material):
    """The inner faces of a hole in a wall."""
    if isinstance(hole, dict):
        l, r, low, spring = hole["left"], hole["right"], hole["low"], hole["spring"]
        xs = [l] + [0.5 * (l + r) + 0.5 * (r - l) * -math.cos(math.pi * k / hole["steps"]) for k in range(1, hole["steps"])] + [r]
        for x0, x1 in zip(xs, xs[1:]):
            z0, z1 = float(arch_height(hole, x0)), float(arch_height(hole, x1))
            own.quad([(x0, half, z0), (x1, half, z1), (x1, -half, z1), (x0, -half, z0)], material)
        top = spring
    else:
        l, low, r, top = hole
        own.quad([(l, half, top), (r, half, top), (r, -half, top), (l, -half, top)], material, fine=0.8)
        if low > 0.01:
            own.quad([(l, -half, low), (r, -half, low), (r, half, low), (l, half, low)], material, fine=0.8)
    own.quad([(l, -half, low), (l, half, low), (l, half, top), (l, -half, top)], material, fine=0.7)
    own.quad([(r, half, low), (r, -half, low), (r, -half, top), (r, half, top)], material, fine=0.7)


def blocks(own, long, height, half, holes, colour):
    """What is left of a wall around its holes, as boxes to bump into."""
    # Heads fit below the crown of an arch, though one sees through up to its top.
    boxes = []
    for hole in holes:
        if isinstance(hole, dict):
            boxes.append((hole["left"], hole["low"], hole["right"], 0.35 * hole["spring"] + 0.65 * hole["top"], hole["top"]))
        else:
            boxes.append((*hole, hole[3]))
    marks = sorted({0.0, long, *(min(max(it[0], 0), long) for it in boxes), *(min(max(it[2], 0), long) for it in boxes)})
    start = None
    for left, right in zip(marks, marks[1:]):
        middle = 0.5 * (left + right)
        gaps = sorted((it[1], it[3], it[4]) for it in boxes if it[0] < middle < it[2])
        if not gaps:
            if start is None:
                start = left
            continue
        if start is not None:
            own.solid((start, -half, 0), (left, half, height), colour)
            start = None
        below = 0.0
        for low, high, top in gaps:
            if low > below + 0.02:
                own.solid((left, -half, below), (right, half, low), colour)
            if top > high + 0.02:
                own.solid((left, -half, high), (right, half, top), None)
            below = top
        if below < height - 0.02:
            own.solid((left, -half, below), (right, half, height), colour)
    if start is not None:
        own.solid((start, -half, 0), (long, half, height), colour)


def floor(kit, x0, y0, x1, y1, z, material, holes=(), tint=(1, 1, 1), finer=1.0, spin=False, shift=(0, 0), thick=0.0, colour=(0.3, 0.25, 0.2)):
    own = [(h[0] - x0, h[1] - y0, h[2] - x0, h[3] - y0) for h in holes]
    kit.patch((x0, y0, z), (1, 0, 0), (0, 1, 0), x1 - x0, y1 - y0, material, own, tint, finer, shift, spin)
    if thick:
        level(kit, x0, y0, x1, y1, z - thick, z, holes, colour)


def ceiling(kit, x0, y0, x1, y1, z, material, holes=(), tint=(1, 1, 1), finer=1.0, spin=False, shift=(0, 0)):
    own = [(h[0] - x0, y1 - h[3], h[2] - x0, y1 - h[1]) for h in holes]
    kit.patch((x0, y1, z), (1, 0, 0), (0, -1, 0), x1 - x0, y1 - y0, material, own, tint, finer, shift, spin)


def level(kit, x0, y0, x1, y1, low, high, holes=(), colour=(0.3, 0.25, 0.2)):
    """A slab to stand on, around holes."""
    xs = sorted({x0, x1, *(it[0] for it in holes), *(it[2] for it in holes)})
    ys = sorted({y0, y1, *(it[1] for it in holes), *(it[3] for it in holes)})
    for a, b in zip(ys, ys[1:]):
        run = None
        for c, d in zip(xs, xs[1:]):
            x, y = 0.5 * (c + d), 0.5 * (a + b)
            if any(h[0] < x < h[2] and h[1] < y < h[3] for h in holes):
                if run:
                    kit.solid((run[0], a, low), (run[1], b, high), colour)
                run = None
            else:
                run = (run[0] if run else c, d)
        if run:
            kit.solid((run[0], a, low), (run[1], b, high), colour)


def skirt(kit, a, b, low, high, material, holes=(), deep=0.03, rail="beam", tint=(1, 1, 1), spin=False):
    """Panels along the foot of a wall, on the front of the line from `a` to `b`."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    long = float(np.linalg.norm(b - a))
    own = kit.placed((a[0], a[1], 0), math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])))
    at = 0.0
    for left, right in sorted(holes) + [(long, long)]:
        if left - at > 0.05:
            own.box((at, -deep, low), (left, 0, high - 0.05), material, tint, fine=0.7, skip="nd", spin=spin, shift=vec(0, 0, -low))
            if rail:
                own.box((at, -deep - 0.025, high - 0.06), (left, 0, high), rail, bevel=0.008, fine=0.9, skip="n", spin=True)
                own.box((at, -deep - 0.018, low), (left, 0, low + 0.12), rail, bevel=0.006, fine=0.9, skip="nd", spin=True)
        at = right


def beams(kit, x0, y0, x1, y1, z, count, wide=0.18, high=0.24, material="beam", along="y", tint=(1, 1, 1)):
    """Beams below a ceiling at `z`, evenly spread."""
    for k in range(count):
        t = (k + 0.5) / count
        if along == "y":
            x = x0 + (x1 - x0) * t
            kit.box((x - wide / 2, y0, z - high), (x + wide / 2, y1, z), material, tint, 0.012, 0.9, skip="snu", spin=True)
        else:
            y = y0 + (y1 - y0) * t
            kit.box((x0, y - wide / 2, z - high), (x1, y + wide / 2, z), material, tint, 0.012, 0.9, skip="weu", spin=True)


def post(kit, x, y, low, high, wide=0.2, material="beam", tint=(1, 1, 1), foot=True, colour=(0.12, 0.08, 0.06)):
    h = wide / 2
    kit.box((x - h, y - h, low), (x + h, y + h, high), material, tint, 0.015, 0.6, skip="du", spin=True)
    if foot:
        kit.box((x - h - 0.04, y - h - 0.04, low), (x + h + 0.04, y + h + 0.04, low + 0.22), "stone", bevel=0.02, skip="d")
        kit.box((x - h - 0.05, y - h - 0.05, high - 0.16), (x + h + 0.05, y + h + 0.05, high - 0.02), material, tint, 0.02, skip="u", spin=True)
    kit.solid((x - h, y - h, low), (x + h, y + h, high), colour)


def balustrade(kit, a, b, z, high=1.0, material="lacquer", rail="counter", gap=0.14, colour=(0.2, 0.02, 0.02), rise=0.0, turned=True):
    """Turned posts and a hand rail from one place to another. `rise` is how much higher
    its far end is."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    long = float(np.linalg.norm(b - a))
    own = kit.placed((a[0], a[1], z), math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])))
    count = max(1, round(long / gap))
    slope = rise / long if long else 0
    for k in range(count):
        x = (k + 0.5) * long / count
        foot = own.placed((x, 0, slope * x))
        if turned:
            foot.lathe([(0.022, 0.06), (0.022, 0.16), (0.032, 0.20), (0.017, 0.26), (0.03, 0.44), (0.03, 0.52), (0.014, 0.66), (0.026, 0.74), (0.02, 0.80), (0.02, high - 0.05)], material, sides=6)
        else:
            foot.box((-0.008, -0.008, 0.05), (0.008, 0.008, high - 0.04), material, skip="du")
    way = vec(long, 0, rise)
    own.beam(vec(0, 0, high), vec(0, 0, high) + way, 0.075, 0.05, rail, bevel=0.012)
    own.beam(vec(0, 0, 0.045), vec(0, 0, 0.045) + way, 0.05, 0.035, rail if turned else material)
    steps = max(1, math.ceil(rise / 0.5)) if rise else 1
    for k in range(steps):
        own.solid((k * long / steps, -0.04, slope * k * long / steps), ((k + 1) * long / steps, 0.04, slope * (k + 1) * long / steps + high), colour, look="rail")


def newel(kit, x, y, z, high=1.15, material="counter", colour=(0.1, 0.05, 0.04)):
    kit.box((x - 0.06, y - 0.06, z), (x + 0.06, y + 0.06, z + high), material, bevel=0.012, skip="d", spin=True)
    kit.placed((x, y, z + high)).lathe([(0.03, 0), (0.05, 0.03), (0.06, 0.08), (0.045, 0.13), (0.0, 0.155)], material, sides=10)


def stairs(kit, x0, x1, y0, z0, z1, treads, tread, material="counter", riser="star_tiles", colour=(0.15, 0.09, 0.07)):
    """Straight stairs that lead away from whoever stands before them."""
    rise = (z1 - z0) / treads
    for k in range(treads):
        y, z = y0 + k * tread, z0 + k * rise
        kit.quad([(x0, y, z), (x1, y, z), (x1, y, z + rise - 0.035), (x0, y, z + rise - 0.035)], riser, fine=0.7)
        if k < treads - 1:
            kit.box((x0 - 0.02, y - 0.03, z + rise - 0.035), (x1 + 0.02, y + tread, z + rise), material, bevel=0.008, fine=0.7, skip="n", spin=False)
    ramp(kit, x0, x1, y0 - tread * 0.5, y0 + (treads - 0.5) * tread, z0, z1, colour)


def ramp(kit, x0, x1, y0, y1, z0, z1, colour=(0.2, 0.2, 0.2)):
    """What one walks up. It is as thin as a board."""
    kit.heap.solids.append(dict(kind="ramp", low=[x0, y0, z0], high=[x1, y1, z1], colour=colour, look="plaster", soft=False,
                                at=kit.at.tolist(), turn=kit.rotation.tolist(), scale=kit.scale))


# Doors and shutters.


def french_door(kit, width, high, open_=0.0, material="green_planks", glass=True, hand=1):
    """One leaf that hangs on its left edge, if `hand` is 1, and is open by so many degrees."""
    leaf = kit.placed((0, 0, 0), open_ * hand)
    s = hand
    t = 0.045

    def box(x0, z0, x1, z1, deep=t, what=material, bevel=0.006):
        leaf.box((min(s * x0, s * x1), -deep / 2, z0), (max(s * x0, s * x1), deep / 2, z1), what, bevel=bevel, spin=z1 - z0 > abs(x1 - x0))

    box(0, 0.02, 0.10, high)
    box(width - 0.10, 0.02, width, high)
    box(0.10, high - 0.11, width - 0.10, high)
    box(0.10, 0.02, width - 0.10, 0.24)
    box(0.10, 0.82, width - 0.10, 0.92)
    box(0.12, 0.24, width - 0.12, 0.82, 0.02)
    if glass:
        for k in range(1, 4):
            z = 0.92 + (high - 0.11 - 0.92) * k / 4
            box(0.10, z - 0.014, width - 0.10, z + 0.014, 0.03, bevel=0.0)
        box(width / 2 - 0.014, 0.92, width / 2 + 0.014, high - 0.11, 0.03, bevel=0.0)
        x0, x1 = sorted((s * 0.10, s * (width - 0.10)))
        leaf.quad([(x0, 0, 0.92), (x1, 0, 0.92), (x1, 0, high - 0.11), (x0, 0, high - 0.11)], "pane")
    else:
        slats(leaf, s * 0.10, s * (width - 0.10), 0.92, high - 0.11, material)
    leaf.rod((s * (width - 0.05), -0.06, 1.02), (s * (width - 0.05), -0.06, 1.16), 0.008, "brass", sides=6)
    x0, x1 = sorted((0, s * width))
    leaf.solid((x0, -t / 2, 0), (x1, t / 2, high), None)


def slats(kit, x0, x1, z0, z1, material, step=0.055):
    x0, x1 = sorted((x0, x1))
    count = int((z1 - z0) / step)
    for k in range(count):
        z = z0 + (k + 0.5) * (z1 - z0) / count
        kit.quad([(x0, -0.016, z - 0.024), (x1, -0.016, z - 0.024), (x1, 0.016, z + 0.024), (x0, 0.016, z + 0.024)], material)
        kit.quad([(x1, 0.016, z - 0.020), (x0, 0.016, z - 0.020), (x0, -0.012, z - 0.026), (x1, -0.012, z - 0.026)], material)


def shutters(kit, width, high, open_=0.0, material="timber"):
    """A pair of shutters around the middle of the kit, on the front of a wall."""
    for s in (-1, 1):
        leaf = kit.placed((s * width / 2, -0.03, 0), s * -open_)
        w = width / 2 - 0.01
        xs = sorted((0, -s * w))
        t = 0.035
        for x0, z0, x1, z1 in ((0, 0, 0.07, high), (w - 0.07, 0, w, high), (0.07, 0, w - 0.07, 0.09), (0.07, high - 0.09, w - 0.07, high), (0.07, high * 0.48, w - 0.07, high * 0.48 + 0.08)):
            a, b = sorted((-s * x0, -s * x1))
            leaf.box((a, -t / 2, z0), (b, t / 2, z1), material, bevel=0.005, spin=z1 - z0 > x1 - x0)
        slats(leaf, xs[0] + 0.07, xs[1] - 0.07, 0.09, high * 0.48, material)
        slats(leaf, xs[0] + 0.07, xs[1] - 0.07, high * 0.48 + 0.08, high - 0.09, material)


# Bars.


def counter(kit, long, deep=0.62, high=1.12, front="carved", top="counter", foot_rail=True, lit=AMBER, power=26.0, colour=(0.12, 0.07, 0.05), ends="we"):
    """A bar from 0 to `long`, whose guests stand at its front. It is lit from below its edge."""
    kit.box((0, 0.10, 0.10), (long, deep - 0.06, high - 0.09), front, fine=0.5, skip="du" + "".join(it for it in "we" if it not in ends), shift=vec(0, 0, -0.06))
    kit.box((0, 0.14, 0), (long, deep - 0.1, 0.10), "black", skip="du")
    kit.box((-0.02, -0.14, high - 0.075), (long + 0.02, deep, high), top, bevel=0.018, fine=0.5, spin=False)
    kit.box((0, -0.02, high - 0.13), (long, deep - 0.04, high - 0.075), "beam", bevel=0.008, fine=0.6, spin=True)
    count = max(2, round(long / 1.1))
    for k in range(count + 1):
        x = k * long / count
        kit.box((max(0, x - 0.05), 0.04, 0.0), (min(long, x + 0.05), 0.12, high - 0.13), "beam", bevel=0.01, fine=0.5, skip="u", spin=True)
    if foot_rail:
        kit.rod((0.0, -0.10, 0.22), (long, -0.10, 0.22), 0.022, "brass", sides=8)
        for k in range(count + 1):
            x = min(max(k * long / count, 0.06), long - 0.06)
            kit.rod((x, -0.10, 0.22), (x, 0.06, 0.22), 0.012, "brass", sides=6)
    if lit:
        # A strip of light behind the edge, which nobody sees.
        kit.quad([(0.02, 0.015, high - 0.14), (long - 0.02, 0.015, high - 0.14), (long - 0.02, -0.005, high - 0.14), (0.02, -0.005, high - 0.14)][::-1], "glow", tint=np.array(lit) * 2.0)
        for k in range(count):
            kit.lamp(((k + 0.5) * long / count, -0.02, high - 0.16), lit, power * long / count / 1.1, size=(long / count, 0.03), aim=(0, 0.12, -1))
    kit.solid((-0.02, -0.12, 0), (long + 0.02, deep, high), None)


BOTTLES = [
    # Radius, height of the shoulder and of the neck, how wide the neck is.
    (0.038, 0.20, 0.30, 0.013), (0.044, 0.17, 0.27, 0.015), (0.036, 0.21, 0.32, 0.012), (0.048, 0.15, 0.24, 0.017), (0.040, 0.18, 0.29, 0.014),
]
# Brown, two greens, whisky, rum, clear, wine, bitter and gin.
GLASSES = [(0.060, 0.020, 0.005), (0.010, 0.045, 0.014), (0.045, 0.055, 0.010), (0.260, 0.110, 0.020), (0.160, 0.050, 0.010), (0.300, 0.330, 0.320), (0.035, 0.004, 0.007), (0.300, 0.016, 0.010), (0.035, 0.100, 0.150)]


def bottle(kit, dice, sides=8):
    """A bottle with one of the invented labels."""
    r, shoulder, high, neck = BOTTLES[dice.randrange(len(BOTTLES))]
    tint = np.array(GLASSES[dice.randrange(len(GLASSES))])
    own = kit.placed((0, 0, 0), dice.uniform(0, 360))
    own.lathe([(0.0, 0.002), (r * 0.92, 0.002), (r, 0.012), (r, shoulder), (r * 0.72, shoulder + 0.028), (neck, shoulder + 0.055), (neck, high - 0.03)], "bottle", tint, sides, smooth=60)
    own.lathe([(neck * 1.15, high - 0.035), (neck * 1.15, high), (0, high)], "black" if dice.random() < 0.5 else "gold", sides=6)
    which = dice.randrange(16)
    u0, v1 = (which % 4) * 0.25 + 0.006, 1 - (which // 4) * 0.25 - 0.006
    size = 0.238
    n, wide = 4, 1.9
    z0, z1 = shoulder * 0.24, shoulder * 0.84
    label = r * 1.02
    # Towards the front, whichever way the bottle stands.
    front = kit.placed((0, 0, 0), dice.uniform(-25, 25))
    for k in range(n):
        a0, a1 = -math.pi / 2 - wide / 2 + wide * k / n, -math.pi / 2 - wide / 2 + wide * (k + 1) / n
        p = [(label * math.cos(a), label * math.sin(a)) for a in (a0, a1)]
        s0, s1 = u0 + size * k / n, u0 + size * (k + 1) / n
        front.quad([(*p[0], z0), (*p[1], z0), (*p[1], z1), (*p[0], z1)], "labels", pictures=[(s0, v1 - size), (s1, v1 - size), (s1, v1), (s0, v1)])


def bottles(kit, long, dice, gap=0.095, deep=0.0):
    """A row of bottles along x."""
    x = 0.05
    while x < long - 0.04:
        if dice.random() < 0.94:
            bottle(kit.placed((x, dice.uniform(-0.012, 0.012) + deep, 0)), dice)
        x += gap * dice.uniform(0.94, 1.25)


def glass(kit, dice, kind=None):
    """A drinking glass, upside down where it hangs."""
    kind = dice.randrange(3) if kind is None else kind
    if kind == 0:
        profile = [(0.030, 0.0), (0.034, 0.11)]
    elif kind == 1:
        profile = [(0.030, 0.0), (0.006, 0.008), (0.005, 0.075), (0.030, 0.10), (0.036, 0.15), (0.030, 0.19)]
    else:
        profile = [(0.030, 0.0), (0.005, 0.008), (0.005, 0.09), (0.055, 0.15)]
    kit.lathe(profile, "glass", sides=8, smooth=70)


def shelf_box(kit, x0, z0, x1, z1, dice, deep=0.26, light=WARM, power=5.0, back="black_planks", rows=1, fill=0.095):
    """An open box on a wall, full of bottles, with a lamp of its own. Its back is at y = 0."""
    t = 0.028
    kit.box((x0, -deep, z0), (x1, 0, z0 + t), "beam", bevel=0.004, fine=0.6, spin=False)
    kit.box((x0, -deep, z1 - t), (x1, 0, z1), "beam", bevel=0.004, fine=0.6)
    kit.box((x0, -deep, z0 + t), (x0 + t, 0, z1 - t), "beam", bevel=0.004, fine=0.6, skip="du", spin=True)
    kit.box((x1 - t, -deep, z0 + t), (x1, 0, z1 - t), "beam", bevel=0.004, fine=0.6, skip="du", spin=True)
    kit.quad([(x0 + t, -0.004, z0 + t), (x1 - t, -0.004, z0 + t), (x1 - t, -0.004, z1 - t), (x0 + t, -0.004, z1 - t)], back, fine=0.22)
    for row in range(rows):
        bottles(kit.placed((x0 + t, -0.07 - 0.095 * row, z0 + t + (0.0 if row == 0 else 0.0))), x1 - x0 - 2 * t, dice, fill)
    if light:
        x = 0.5 * (x0 + x1)
        spot = kit.placed((x, -deep * 0.62, z1 - t))
        spot.lathe([(0.0, -0.016), (0.022, -0.016), (0.026, 0.0)], "glow", tint=np.array(light) * 5, sides=8)
        kit.lamp((x, -deep * 0.62, z1 - t - 0.03), light, power, 0.03, aim=(0, 0.28, -1), cone=150, blend=0.8)


# Lamps.


def bulb(kit, at, colour=WARM, size=0.03, glow=7.0, socket=True, sides=6):
    own = kit.placed(at)
    own.ball((0, 0, 0), size, "glow", tint=np.array(colour) * glow, sides=sides, rings=4)
    if socket:
        own.lathe([(size * 0.45, size * 0.7), (size * 0.5, size * 2.2), (0.0, size * 2.3)], "black", sides=5)


def string(kit, a, b, sag=0.35, gap=0.55, colour=WARM, glow=7.0, power=3.2, size=0.027, light_every=3):
    """Bulbs on a cable that hangs between two places."""
    a, b = np.asarray(a, float), np.asarray(b, float)
    long = np.linalg.norm(b - a)
    n = max(6, int(long / 0.5))
    t = np.linspace(0, 1, n + 1)
    line = a + (b - a) * t[:, None]
    line[:, 2] -= sag * 4 * t * (1 - t)
    kit.tube(line, 0.006, "cord", sides=3)
    count = int(long / gap)
    for k in range(count):
        s = (k + 0.5) / count
        at = a + (b - a) * s
        at[2] -= sag * 4 * s * (1 - s) + size * 2.3
        bulb(kit, at, colour, size, glow, sides=5)
        if k % light_every == light_every // 2:
            kit.lamp(at - (0, 0, 0.04), colour, power * light_every, 0.05)


def umbrella(kit, at, radius, which=0, tilt=0.0, way=0.0, glow=0.0):
    """A paper umbrella that hangs from a ceiling, seen from below."""
    own = kit.placed(at, way, tilt)
    n = 14
    u, v = 0.25 + 0.5 * (which % 2), 0.75 - 0.5 * (which // 2)
    deep = radius * 0.32
    rings = [(0.0, 0.0), (0.5, 0.30), (1.0, 1.0)]
    for up in (False, True):
        for (r0, d0), (r1, d1) in zip(rings, rings[1:]):
            for k in range(n):
                a0, a1 = TAU * k / n, TAU * (k + 1) / n
                quad = [(r0, d0, a0), (r1, d1, a0), (r1, d1, a1), (r0, d0, a1)]
                p = [(radius * r * math.cos(a), radius * r * math.sin(a), -deep * d + (0.004 if up else 0)) for r, d, a in quad]
                q = [(u + 0.248 * r * math.cos(a), v + 0.248 * r * math.sin(a)) for r, d, a in quad]
                if not up:
                    p, q = p[::-1], q[::-1]
                own.quad(p, "umbrella", pictures=q, glow=glow)
    own.rod((0, 0, 0.05), (0, 0, -radius * 0.85), 0.011, "wood", sides=5)
    own.lathe([(0.0, -radius * 0.90), (0.02, -radius * 0.88), (0.016, -radius * 0.78)], "black", sides=6)


def lantern(kit, at, size=0.28, colour=(1.0, 0.10, 0.04), glow=0.9, power=14.0, drop=0.5, light=None):
    """A round silk lantern with a tassel. `drop` is how long its cord is."""
    own = kit.placed(at)
    n = 12
    profile = [(size * math.cos(t), size * 0.80 * math.sin(t)) for t in np.linspace(-1.25, 1.25, 9)]
    own.lathe(profile, "glow", tint=np.array(colour) * glow, sides=n, smooth=80)
    for s in (-1, 1):
        z = s * size * 0.80 * math.sin(1.25)
        r = size * math.cos(1.25)
        own.lathe([(r * 1.05, z - 0.02), (r * 1.05, z + 0.02), (0.0, z + 0.02)] if s > 0 else [(0.0, z - 0.02), (r * 1.05, z - 0.02), (r * 1.05, z + 0.02)], "gold", sides=8)
    for k in range(n):
        a = TAU * k / n
        own.tube([(p[0] * 1.012 * math.cos(a), p[0] * 1.012 * math.sin(a), p[1]) for p in profile], 0.0035, "gold", sides=3)
    z = -size * 0.80 * math.sin(1.25) - 0.02
    own.lathe([(0.012, z - 0.30), (0.024, z - 0.10), (0.014, z - 0.06), (0.018, z - 0.03), (0.004, z)], "red_leather", sides=6)
    own.rod((0, 0, -z), (0, 0, -z + drop), 0.005, "cord", sides=3)
    if power:
        kit.lamp(np.asarray(at, float), light or tuple(0.6 * np.array(colour) + 0.4 * np.array((1.0, 0.45, 0.15))), power, size * 0.8)


def hang(kit, prop, top, cord=0.4, scale=1.0, degrees=0.0, colour=WARM, power=60.0, glow=5.0, radius=0.25, tint=(1, 1, 1), chain="brass"):
    """A lamp of the library that hangs from a place, with its light in its middle."""
    own = kit.placed(np.asarray(top, float) - (0, 0, cord), degrees, scale=scale)
    for part in prop.parts:
        m = kit.materials[part.material]
        shines = m.kind == GLOWS
        tints = np.ones((len(part.places), 4))
        tints[:, :3] = np.array(colour) * glow if shines else tint
        kit.heap.add(own.world(part.places), own.turned(part.normals), part.pictures, tints, part.faces, m.number)
    if cord > 0.02:
        kit.rod(np.asarray(top, float) - (0, 0, cord), top, 0.008, chain, sides=4)
    if power:
        middle = np.asarray(top, float) - (0, 0, cord - 0.5 * (prop.low[2] + prop.high[2]) * scale)
        kit.lamp(middle, colour, power, radius)


# From the foot of a flame to its tip: a little blue, bright, and red in the end.
FLAME = [(0.0, (0.10, 0.13, 0.42)), (0.13, (0.30, 0.16, 0.12)), (0.28, (0.62, 0.30, 0.07)), (0.45, (1.0, 0.62, 0.26)), (0.66, (1.0, 0.56, 0.20)), (0.84, (0.72, 0.29, 0.06)), (1.0, (0.36, 0.09, 0.01))]


def shining(kit, prop, colour, glow=5.0, tint=(1, 1, 1)):
    """A prop, some of whose materials shine in a colour. Flames have their own."""
    for part in prop.parts:
        m = kit.materials[part.material]
        tints = np.ones((len(part.places), 4))
        if "flame" in part.material:
            tints[:, :3] = glow * np.stack([np.interp(part.pictures[:, 1], [it[0] for it in FLAME], [it[1][k] for it in FLAME]) for k in range(3)], axis=1)
        else:
            tints[:, :3] = np.array(colour) * glow if m.kind == GLOWS else tint
        kit.heap.add(kit.world(part.places), kit.turned(part.normals), part.pictures, tints, part.faces, m.number)


def floodlight(kit, at, aim, colour, power, cone=80.0, glow=4.0, body="black_iron", stand=0.15):
    """A flat lamp on a bracket that lights something from below, `stand` above the ground."""
    at, aim = np.asarray(at, float), np.asarray(aim, float)
    way = unit(aim - at)
    side = unit(np.cross((0, 0, 1), way))
    up = np.cross(way, side)

    def place(x, y, z):
        return at + x * side + y * up + z * way

    wide, high, deep = 0.13, 0.09, 0.07
    back = [place(x * 0.7, y * 0.7, -deep) for x, y in ((-wide, -high), (wide, -high), (wide, high), (-wide, high))]
    front = [place(x, y, 0.0) for x, y in ((-wide, -high), (wide, -high), (wide, high), (-wide, high))]
    kit.quad([back[1], back[0], back[3], back[2]], body)
    for k in range(4):
        j = (k + 1) % 4
        kit.quad([back[k], back[j], front[j], front[k]], body)
    glass = [place(x * 0.88, y * 0.85, -0.012) for x, y in ((-wide, -high), (wide, -high), (wide, high), (-wide, high))]
    for k in range(4):
        j = (k + 1) % 4
        kit.quad([front[k], front[j], glass[j], glass[k]], body)
    kit.quad(glass, "glow", tint=np.array(colour) * glow)
    # Its bracket goes around it and down to the ground.
    ends = [place(s * (wide + 0.015), 0, -0.03) for s in (-1, 1)]
    for it in ends:
        kit.rod(it, it - (0, 0, stand - 0.01), 0.008, body, sides=5)
    kit.rod(ends[0] - (0, 0, stand - 0.01), ends[1] - (0, 0, stand - 0.01), 0.010, body, sides=5)
    if power:
        kit.lamp(at + 0.03 * way, colour, power, 0.06, aim=way, cone=cone)


def spot(kit, at, aim, colour, power, cone=60.0, body="black_iron", glow=6.0, long=0.22, wide=0.075):
    """A stage lamp that points somewhere."""
    at, aim = np.asarray(at, float), np.asarray(aim, float)
    way = unit(aim - at)
    own = kit.placed(at)
    end = way * long
    own.tube([vec(0, 0, 0), end * 0.7, end], [wide * 0.72, wide, wide], body, sides=8, caps=True)
    n = unit(np.cross(way, (0, 0, 1)) if abs(way[2]) < 0.99 else (1, 0, 0))
    m = np.cross(n, way)
    ring = [end * 1.01 + 0.86 * wide * (n * math.cos(a) + m * math.sin(a)) for a in np.linspace(0, TAU, 10, endpoint=False)]
    own.fan(ring, way, "glow", tint=np.array(colour) * glow)
    own.rod((0, 0, 0.0), (0, 0, 0.16), 0.012, body, sides=5)
    if power:
        kit.lamp(at + way * (long + 0.03), colour, power, 0.04, aim=way, cone=cone, blend=0.6)


def neon(kit, strokes, colour, radius=0.011, glow=9.0, power=0.0, back=True):
    """Glass tubes along lines in the plane of x and z, as they are seen from the front."""
    for stroke in strokes:
        p = np.array([(x, 0.0, z) for x, z in stroke])
        kit.tube(p, radius, "glow", tint=np.array(colour) * glow, sides=6, caps=True)
        for k in range(0, len(p), 5):
            kit.rod(p[k], p[k] + (0, 0.05, 0), 0.005, "black", sides=4)
        if power:
            long = np.linalg.norm(np.diff(p, axis=0), axis=1).sum()
            middle = p[len(p) // 2]
            kit.lamp(middle - (0, 0.05, 0), colour, power * long, 0.05)


def letters(words, high=0.3, gap=0.28, slant=0.18):
    """Lines of the letters that the neon signs need, one stroke after the other."""
    def curve(cx, cz, rx, rz, a0, a1, n=12):
        return [(cx + rx * math.cos(math.radians(a0 + (a1 - a0) * k / n)), cz + rz * math.sin(math.radians(a0 + (a1 - a0) * k / n))) for k in range(n + 1)]

    shapes = {
        "S": (0.55, [curve(0.28, 0.75, 0.24, 0.23, 30, 270) + curve(0.28, 0.27, 0.26, 0.25, 90, -150)]),
        "E": (0.5, [[(0.48, 1.0), (0.04, 1.0), (0.04, 0.0), (0.48, 0.0)], [(0.04, 0.52), (0.40, 0.52)]]),
        "L": (0.46, [[(0.04, 1.0), (0.04, 0.0), (0.44, 0.0)]]),
        "V": (0.6, [[(0.02, 1.0), (0.29, 0.0), (0.56, 1.0)]]),
        "A": (0.6, [[(0.02, 0.0), (0.29, 1.0), (0.56, 0.0)], [(0.12, 0.36), (0.46, 0.36)]]),
        "B": (0.55, [[(0.04, 0.0), (0.04, 1.0)] + curve(0.24, 0.76, 0.22, 0.24, 90, -90) + curve(0.24, 0.26, 0.27, 0.26, 90, -90) + [(0.04, 0.0)]]),
        "R": (0.55, [[(0.04, 0.0), (0.04, 1.0)] + curve(0.24, 0.75, 0.25, 0.25, 90, -90) + [(0.04, 0.5)], [(0.24, 0.5), (0.52, 0.0)]]),
        "O": (0.62, [curve(0.30, 0.5, 0.27, 0.5, 90, 450, 24)]),
        "N": (0.6, [[(0.04, 0.0), (0.04, 1.0), (0.52, 0.0), (0.52, 1.0)]]),
        "I": (0.14, [[(0.06, 0.0), (0.06, 1.0)]]),
        "T": (0.5, [[(0.0, 1.0), (0.48, 1.0)], [(0.24, 1.0), (0.24, 0.0)]]),
        "D": (0.58, [[(0.04, 0.0), (0.04, 1.0)] + curve(0.2, 0.5, 0.34, 0.5, 90, -90, 16) + [(0.04, 0.0)]]),
        " ": (0.35, []),
    }
    x, strokes = 0.0, []
    for it in words:
        wide, lines = shapes[it]
        for line in lines:
            fine = []
            for (a, b), (c, d) in zip(line, line[1:]):
                n = max(1, int(math.hypot(c - a, d - b) / 0.14))
                fine += [(a + (c - a) * k / n, b + (d - b) * k / n) for k in range(n)]
            fine.append(line[-1])
            strokes.append([((x + a + slant * b) * high, b * high) for a, b in fine])
        x += wide + gap * 0.5
    return strokes, x * high


# Cloth.


def curtain(kit, wide, high, material="velvet", folds=9, deep=0.07, tie=0.0, tint=(1, 1, 1), both=True, seed=1):
    """Hangs from its top edge at y = 0, `wide` metres to the right. With `tie` it is
    gathered to that side, from -1 to 1, at a third of its height."""
    dice = random.Random(seed)
    phase = [dice.uniform(0, TAU) for _ in range(3)]
    nu, nv = folds * 6, max(8 if tie else 5, round(high / 0.7))

    def shape(s, t):
        down = 1 - t
        x = s * wide
        gather = 0.0
        if tie:
            gather = np.exp(-(((t - 0.36) / 0.17) ** 2)) * 0.78 + np.where(t < 0.36, 0.34 * (1 - np.exp(-(((t - 0.36) / 0.17) ** 2))), 0)
            goal = wide * (0.5 + 0.5 * tie)
            x = x + (goal - x) * gather
        amp = deep * (0.55 + 0.45 * down) * (1 - 0.35 * gather)
        y = -amp * (np.sin(s * folds * TAU + phase[0]) + 0.35 * np.sin(s * folds * TAU * 2.0 + phase[1] + 2 * t)) * 0.6 - deep
        return x, y, t * high

    kit.surface(shape, nu, nv, material, tint, both=both, metres=(wide * 1.5, high))
    if tie:
        x = wide * (0.5 + 0.5 * tie)
        kit.placed((x * 0.94 + 0.03 * wide, -deep, high * 0.36)).lathe([(wide * 0.13, -0.03), (wide * 0.14, 0.03)], "gold", sides=10)


# Big things.


def speaker(kit, wide=0.7, high=1.1, deep=0.6, cones=2, solid=True):
    kit.box((-wide / 2, -deep / 2, 0), (wide / 2, deep / 2, high), "black_planks", tint=(0.6, 0.6, 0.6), bevel=0.02, fine=0.5)
    for k in range(cones):
        r = min(wide * 0.40, high / cones * 0.42)
        z = high * (k + 0.5) / cones
        own = kit.placed((0, -deep / 2 - 0.003, z), 0, 90)
        own.lathe([(0.0, 0.035), (r * 0.28, 0.02), (r * 0.30, -0.02), (r * 0.80, 0.012), (r * 0.88, 0.03), (r * 0.97, 0.012), (r, 0.0)][::-1], "rubber", sides=18, smooth=50)
    if solid:
        kit.solid((-wide / 2, -deep / 2, 0), (wide / 2, deep / 2, high), None)


def disco_ball(kit, at, radius=0.5, rows=14):
    """A ball of small mirrors. Each of them faces its own way."""
    own = kit.placed(at)
    for row in range(rows):
        a0, a1 = -math.pi / 2 + math.pi * row / rows, -math.pi / 2 + math.pi * (row + 1) / rows
        m = 0.5 * (a0 + a1)
        count = max(4, round(2 * rows * math.cos(m)))
        for k in range(count):
            b0, b1 = TAU * (k + 0.06) / count, TAU * (k + 0.94) / count
            c0, c1 = a0 + 0.05 * (a1 - a0), a1 - 0.05 * (a1 - a0)
            p = [(radius * math.cos(c) * math.cos(b), radius * math.cos(c) * math.sin(b), radius * math.sin(c)) for c, b in ((c0, b0), (c0, b1), (c1, b1), (c1, b0))]
            own.quad(p, "mirror_ball")
    own.ball((0, 0, 0), radius * 0.985, "black", sides=16, rings=8)
    own.rod((0, 0, radius), (0, 0, radius + 0.10), 0.05, "black_iron", sides=8, caps=True)


def bicycle(kit, tint=(0.3, 0.05, 0.04), light=False):
    """An old bicycle that stands along x, with its hind wheel at 0."""
    r = 0.34
    for x in (0.0, 1.05):
        angles = np.linspace(0, TAU, 25)[:-1]
        kit.tube([(x + r * math.cos(a), 0, r + r * math.sin(a)) for a in angles], 0.016, "rubber", sides=5, closed=True)
        for k in range(7):
            a = math.pi * k / 7
            c, s = r * math.cos(a), r * math.sin(a)
            kit.tube([(x - c, 0, r - s), (x + c, 0, r + s)], 0.0025, "steel", sides=3)
        kit.rod((x, -0.05, r), (x, 0.05, r), 0.022, "steel", sides=6)
        kit.tube([(x + (r + 0.03) * math.cos(a), 0, r + (r + 0.03) * math.sin(a)) for a in np.linspace(0.4, 2.9, 11)], 0.022, "black_iron", tint, sides=5, flat=0.5)
    hub, crank, seat, head, fork = (0, 0, r), (0.42, 0, 0.30), (0.30, 0, 0.78), (0.86, 0, 0.82), (1.05, 0, r)
    for a, b, w in ((hub, crank, 0.013), (hub, seat, 0.012), (crank, seat, 0.016), (crank, head, 0.018), (seat, head, 0.016), (head, fork, 0.014), (seat, (0.27, 0, 0.90), 0.013), (head, (0.82, 0, 0.98), 0.014)):
        kit.rod(a, b, w, "white", tint=np.array(tint) * 1.5, sides=6)
    kit.box((0.12, -0.08, 0.90), (0.40, 0.08, 0.95), "leather", bevel=0.03)
    kit.tube([(0.66, -0.27, 0.98), (0.80, -0.20, 1.03), (0.82, 0, 1.0), (0.80, 0.20, 1.03), (0.66, 0.27, 0.98)], 0.012, "steel", sides=5)
    kit.placed((0.42, 0, 0.30), 0, 90).lathe([(0.10, -0.004), (0.10, 0.004)], "steel", sides=14)
    kit.placed((0.94, 0, 0.92), 0, 0).ball((0, 0, 0), 0.05, "glow" if light else "steel", tint=np.array(WARM) * 5 if light else (1, 1, 1), sides=8, rings=4)


def rug(kit, x, y, z, wide, long, which=0, degrees=0.0, tint=(1, 1, 1)):
    """A carpet around a place."""
    own = kit.placed((x, y, z + 0.012), degrees)
    u = 0.5 * which
    own.quad([(-wide / 2, -long / 2, 0), (wide / 2, -long / 2, 0), (wide / 2, long / 2, 0), (-wide / 2, long / 2, 0)], "rugs", tint, [(u + 0.004, 0.004), (u + 0.496, 0.004), (u + 0.496, 0.996), (u + 0.004, 0.996)], fine=0.22)
    for s in (-1, 1):
        own.quad([(-wide / 2, s * long / 2, 0), (wide / 2, s * long / 2, 0), (wide / 2, s * (long / 2 + 0.012), -0.012), (-wide / 2, s * (long / 2 + 0.012), -0.012)][:: -s], "rugs", tint, [(u + 0.01, 0.01), (u + 0.49, 0.01), (u + 0.49, 0.02), (u + 0.01, 0.02)])


def picture(kit, prop, inner, uv, scale=1.0, material="posters", tint=(1, 1, 1)):
    """A picture in a frame on a wall that is at y = 0 of the kit. `inner` is how wide and
    high the picture is, and `uv` its corner and size on its sheet."""
    own = kit.placed((0, 0, 0), scale=scale)
    if prop:
        own.model(prop)
    w, h = inner
    u, v, du, dv = uv
    own.quad([(-w / 2, -0.012, -h / 2), (w / 2, -0.012, -h / 2), (w / 2, -0.012, h / 2), (-w / 2, -0.012, h / 2)], material, tint, [(u, v), (u + du, v), (u + du, v + dv), (u, v + dv)], fine=0.5)


def poster_uv(which):
    """Where one of the eight posters is on its sheet."""
    return (0.25 * (which % 4), 1 - 0.375 * (which // 4 + 1), 0.25, 0.375)


def cover_uv(which):
    return (0.25 * which, 0.0, 0.25, 0.25)


def sign_uv(name):
    """Where a board is on the sheet of signs: its corner and size, from the lower left."""
    def at(x, y, w, h):
        return (x / 1024, 1 - (y + h) / 1024, w / 1024, h / 1024)

    return {
        "name": at(0, 0, 1024, 256), "station": at(0, 256, 1024, 160), "cocktails": at(0, 416, 256, 256), "tonight": at(256, 416, 256, 256),
        "clock": at(516, 420, 248, 248), "door": at(768, 416, 256, 256), "bar": at(0, 672, 256, 128), "cinema": at(256, 672, 256, 128),
        "toilet": at(512, 672, 256, 128), "roof": at(768, 672, 256, 128), "desk": at(0, 800, 1024, 224),
    }[name]


def sign(kit, name, wide, high, material="signs", tint=(1, 1, 1), glow=1.0):
    """A board that hangs flat on a wall at y = 0, around its middle."""
    u, v, du, dv = sign_uv(name)
    kit.quad([(-wide / 2, -0.02, -high / 2), (wide / 2, -0.02, -high / 2), (wide / 2, -0.02, high / 2), (-wide / 2, -0.02, high / 2)], material, tint, [(u, v), (u + du, v), (u + du, v + dv), (u, v + dv)], fine=0.7, glow=glow)
    kit.box((-wide / 2, -0.019, -high / 2), (wide / 2, 0, high / 2), "beam", skip="sn", spin=True)


def mural(kit, which, wide, high, tint=(1, 1, 1)):
    """One of the four stencils, on a wall at y = 0."""
    u, v = 0.5 * (which % 2), 0.5 - 0.5 * (which // 2)
    kit.quad([(-wide / 2, -0.004, -high / 2), (wide / 2, -0.004, -high / 2), (wide / 2, -0.004, high / 2), (-wide / 2, -0.004, high / 2)], "murals", tint, [(u, v), (u + 0.5, v), (u + 0.5, v + 0.5), (u, v + 0.5)], fine=0.6)


def ivy(kit, points, dice, props, scale=(0.5, 0.9), names=("fern",)):
    """Plants that sit along a line, each turned its own way."""
    for at in points:
        name = names[dice.randrange(len(names))]
        kit.placed(at, dice.uniform(0, 360), dice.uniform(-12, 12), scale=dice.uniform(*scale)).model(props(name))


def creeper(kit, spots, dice, size=0.62, hanging=False, tint=(1, 1, 1)):
    """Climbing leaves on a wall at y = 0: a clump around each place (x, z), or strands
    that hang down from it."""
    for x, z in spots:
        half = 0.5 * size * dice.uniform(0.8, 1.35)
        u, v = 0.5 * dice.randrange(2), 0.0 if hanging else 0.5
        lean = dice.uniform(3, 14) if hanging else dice.uniform(-4, 20)
        own = kit.placed((x, -dice.uniform(0.03, 0.11), z), dice.uniform(-16, 16), -lean, dice.uniform(-7, 7) if hanging else dice.uniform(0, 360))
        low, high = (-2 * half, 0.0) if hanging else (-half, half)
        own.quad([(-half, 0, low), (half, 0, low), (half, 0, high), (-half, 0, high)], "leaves", np.array(tint) * dice.uniform(0.75, 1.2),
                 [(u, v), (u + 0.5, v), (u + 0.5, v + 0.5), (u, v + 0.5)], fine=0.3)


def overgrown(kit, x0, x1, top, deep, dice, thick=1.0, size=0.62, tint=(1, 1, 1)):
    """A wall that leaves grow over from its top edge down, here further than there."""
    a, b = dice.uniform(0, TAU), dice.uniform(0, TAU)

    def reach(x):
        return deep * (0.45 + 0.35 * math.sin(1.1 * x + a) + 0.20 * math.sin(2.7 * x + b))

    for k in range(max(1, round((x1 - x0) * 3.4 * thick * (0.6 + 0.4 * deep)))):
        x = dice.uniform(x0, x1)
        far = max(reach(x), 0.05)
        creeper(kit, [(x, top - far * dice.random() ** 1.4)], dice, size, tint=tint)
        if k % 3 == 0:
            creeper(kit, [(x, top - 0.9 * far)], dice, size, True, tint)


def climber(kit, x, top, dice, wide=1.0, size=0.6):
    """A creeper with a stem, which climbs up a wall at y = 0 from the ground."""
    a, b = dice.uniform(0, TAU), dice.uniform(0, TAU)

    def way(z):
        return x + 0.20 * math.sin(1.1 * z + a) + 0.08 * math.sin(3.1 * z + b)

    heights = np.linspace(0, 0.96 * top, 16)
    kit.tube([(way(z), -0.025, z) for z in heights], np.linspace(0.030, 0.010, 16), "beam", tint=(1.6, 1.4, 1.2), sides=5)
    for k in range(4):
        z = top * (0.30 + 0.16 * k)
        side = 1 if k % 2 else -1
        kit.tube([(way(z) + side * wide * 0.22 * t, -0.022, z + 0.42 * t - 0.10 * t * t) for t in np.linspace(0, 1.6, 6)], np.linspace(0.014, 0.006, 6), "beam", tint=(1.6, 1.4, 1.2), sides=4)
    # Few leaves at its foot, many further up.
    for k in range(round(top * 5.5)):
        z = top * (0.22 + 0.78 * dice.random() ** 0.8)
        far = wide * (0.15 + 0.42 * math.sin(math.pi * min(z / top, 1.0) ** 1.5))
        creeper(kit, [(way(z) + dice.uniform(-far, far), z)], dice, size * dice.uniform(0.75, 1.1))


def panels(kit, a, b, low, high, count, material, dice, deep=0.05):
    """Framed panels side by side on a wall at y = 0, from `a` to `b`."""
    edge = 0.09
    for z in (low, high - edge):
        kit.box((a, -deep, z), (b, 0, z + edge), "beam", bevel=0.01, fine=0.6, skip="n", spin=False)
    wide = (b - a - edge) / count
    for k in range(count + 1):
        x = a + k * wide
        kit.box((x, -deep + 0.004, low + edge), (x + edge, 0, high - edge), "beam", bevel=0.01, fine=0.6, skip="nud", spin=True)
        if k < count:
            kit.quad([(x + edge, -0.012, low + edge), (x + wide, -0.012, low + edge), (x + wide, -0.012, high - edge), (x + edge, -0.012, high - edge)], material,
                     fine=0.35, shift=(dice.uniform(0, 1), dice.uniform(0, 1)))


def books_around(kit, x, y, z, dice, half=0.66):
    """A square shelf around a post, with old books on all four sides and a lamp below."""
    own = kit.placed((x, y, z))
    for at in (0.0, 0.29):
        own.box((-half, -half, at), (half, half, at + 0.035), "beam", bevel=0.008, fine=0.5)
    own.box((-half + 0.05, -half + 0.05, 0.035), (half - 0.05, half - 0.05, 0.285), "books", fine=0.4, skip="ud", shift=vec(dice.uniform(0, 1), dice.uniform(0, 1), -0.035 + 0.25 * dice.randrange(4)))
    for sx in (-1, 1):
        for sy in (-1, 1):
            own.box((sx * (half - 0.025) - 0.025, sy * (half - 0.025) - 0.025, 0.035), (sx * (half - 0.025) + 0.025, sy * (half - 0.025) + 0.025, 0.29), "beam", skip="ud", spin=True)
            own.beam((sx * 0.12, sy * 0.12, -0.42), (sx * (half - 0.12), sy * (half - 0.12), 0.0), 0.05, 0.05, "beam")
    for s in (-1, 1):
        own.placed((s * 0.40, 0, 0)).lathe([(0.0, -0.018), (0.028, -0.018), (0.034, 0.0)], "glow", tint=np.array(WARM) * 5, sides=8)
        own.lamp((s * 0.40, 0, -0.05), WARM, 20, 0.04, aim=(0, 0, -1), cone=150, blend=0.8)


def urn(kit, props, plant, scale=1.0, colour=(0.05, 0.035, 0.03), size=0.24, high=0.45):
    """A dark pot with a plant in it."""
    kit.lathe([(0.0, 0.0), (size * 0.62, 0.0), (size * 0.72, 0.05), (size * 1.0, high * 0.55), (size * 0.92, high * 0.86), (size * 1.02, high), (size * 0.86, high), (size * 0.84, high - 0.05), (0.0, high - 0.05)], "leather", tint=np.array(colour) / 0.03, sides=14, smooth=45)
    kit.placed((0, 0, high - 0.06), scale=scale).model(props(plant))
    kit.solid((-size, -size, 0), (size, size, high), None, soft=True)
