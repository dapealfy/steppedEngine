"""A cangkul, the hoe that people dig with on the islands: a forged blade that leans towards the hands, on a
handle of worn wood, with wet earth on it.

The handle goes straight up through the origin and stands on its lower end, and the blade points to the front.
Whoever digs with it holds it 0.62 and 0.95 m above its foot, where the wood is smooth.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, clouds, facing, flat, grown, joined, lumps, mixed, net, noise, pipe  # noqa: E402
from shape import begin, smooth, through  # noqa: E402

HANDLE, HANDS = 1.05, (0.62, 0.95)
# The eye of the blade around the handle: from where to where, and how thick its wall is.
EYE, WALL = (0.010, 0.056), 0.0055
# The angle between the blade and the handle above it, how long and how wide the blade is, and how round it
# bends towards the hands.
LEAN, LONG, WIDE, BEND = np.radians(65), 0.240, 0.170, 0.80
# Where the blade begins, to the back and upwards.
ROOT = (-0.0195, 0.0205)
STEEP = LEAN + LONG / BEND / 2

FRESH, DAMP, DRY = (60, 45, 33), (84, 64, 47), (128, 107, 83)
# Cracks from the upper end of the handle: which way they look, how far they go down, and how wide they gape.
SPLITS = ((0.5, 0.150, 0.0024), (2.3, 0.085, 0.0016), (3.7, 0.120, 0.0020), (5.2, 0.060, 0.0013))
# Cracks along the wood: which way, from where to where, how wide.
CRACKS = ((1.2, 0.09, 0.27, 0.0011), (4.4, 0.20, 0.42, 0.0009), (0.2, 0.34, 0.47, 0.0008), (3.0, 0.72, 0.84, 0.0008), (5.6, 0.70, 0.88, 0.0007))
# Knots: which way, how high, how large.
KNOTS = ((0.4, 0.285, 0.0060), (2.7, 0.770, 0.0048), (4.9, 0.520, 0.0040))


# ------------------------------------------------------------------------------------------------ the wood


def oval(up):
    """Half of what the handle measures from side to side and from front to back. It is thicker in the eye."""
    thick = smooth(0.13, 0.05, up)
    worn = 0.0006 * used(up)
    return 0.0163 + 0.0009 * thick - worn, 0.0176 + 0.0009 * thick - worn


def used(up):
    """How much hands have polished it."""
    low, high = HANDS
    return np.maximum(np.exp(-(((up - low) / 0.115) ** 2)), np.exp(-(((up - high) / 0.080) ** 2)))


def middle(up):
    """The axis is not quite straight, except where the blade sits."""
    far = smooth(0.07, 0.30, up)
    return far * (0.0026 * np.sin(5.2 * up + 0.6) + 0.0012 * np.sin(13 * up)), far * (0.0022 * np.sin(6.1 * up + 2.2) - 0.0010 * np.sin(11 * up))


def outline(turn, up):
    """The handle without its cracks: from its front to its left."""
    wide, long = oval(up)
    c, s = np.cos(turn), np.sin(turn)
    far = wide * long / np.hypot(long * s, wide * c)
    # A drawknife has left flat strips, which hands and years have nearly worn away.
    rough = smooth(0.10, 0.16, up) * (1 - 0.8 * used(up))
    strip = 2 * np.pi / 9
    at = (turn + 0.7 * up + 0.15 * np.sin(9 * up)) % strip - strip / 2
    far = far * (1 + 0.32 * rough * (np.cos(strip / 2) / np.cos(at) - 0.978))
    far = far + 0.0005 * rough * noise(np.stack([0.017 * s, 0.017 * c, up], -1), 0.07, 3)
    # Its edge at the top is round.
    far = far - 0.0024 * (1 - np.sqrt(1 - smooth_edge(up) ** 2))
    x, y = middle(up)
    return np.stack([x + far * s, y - far * c, up], -1)


def smooth_edge(up):
    return np.clip((up - HANDLE + 0.0035) / 0.0035, 0, 0.999)


def split(at):
    """How deep the cracks at the upper end are, from 0 to 1."""
    x, y = middle(at[..., 2])
    below = HANDLE - at[..., 2]
    deep = np.zeros(below.shape)
    for turn, reach, wide in SPLITS:
        out, aside = np.array([np.sin(turn), -np.cos(turn)]), np.array([np.cos(turn), np.sin(turn)])
        on = (at[..., 0] - x) * out[0] + (at[..., 1] - y) * out[1]
        off = (at[..., 0] - x) * aside[0] + (at[..., 1] - y) * aside[1]
        off = off + 0.0010 * noise(flat(below, on, turn), 0.022, 5) + 0.0003 * noise(flat(below, on, turn), 0.005, 6)
        gapes = wide * np.clip(1 - below / reach, 0, 1) ** 0.75 * smooth(-0.002, 0.012, on)
        deep = np.maximum(deep, smooth(0.5 * gapes + 0.0004, 0.35 * gapes, np.abs(off)) * smooth(0, 0.0006, gapes))
    return deep


def painted_wood(turn, up, at):
    """Its relief along the grain, its colour and how rough it is."""
    worn = np.clip(used(up) + 0.25 * noise(at, 0.045, 8), 0, 1) * smooth(0.0, 0.25, used(up))
    round_ = lambda a, b: (a - b + np.pi) % (2 * np.pi) - np.pi
    bent, knot = turn, np.zeros(turn.shape)
    for way, high, size in KNOTS:
        aside, above = 0.017 * round_(turn, way), up - high
        far = np.hypot(aside / size, above / (1.7 * size))
        # The grain flows around it.
        bent = bent - np.sign(aside) * 0.55 * np.exp(-((far / 1.6) ** 2)) * np.exp(-np.abs(aside) / 0.008)
        knot = np.maximum(knot, smooth(1.05, 0.80, far) * (0.75 + 0.25 * np.cos(14 * far)))
    grain = np.stack([0.017 * np.sin(bent), 0.017 * np.cos(bent), up], -1)
    wide = clouds(grain, (0.0060, 0.0060, 0.22), 3, 1)
    thin = clouds(grain, (0.0018, 0.0018, 0.060), 3, 2)
    pores = smooth(0.42, 0.75, noise(grain, (0.0011, 0.0011, 0.014), 4))
    relief = 0.00016 * thin * (1 - 0.85 * worn) - 0.00016 * pores * (1 - 0.6 * worn) + 0.0004 * knot

    crack = np.zeros(turn.shape)
    for way, low, high, size in CRACKS:
        off = 0.017 * round_(turn, way + 0.05 * np.sin(23 * up + way) + 0.03 * noise(flat(up, way), 0.02, 9))
        gapes = size * np.clip(np.sin(np.pi * np.clip((up - low) / (high - low), 0, 1)), 0, 1) ** 0.6
        crack = np.maximum(crack, smooth(0.5 * gapes + 0.0004, 0.2 * gapes, np.abs(off)) * smooth(0, 0.0004, gapes))
    crack = np.maximum(crack, split(at))

    old = mixed(mixed((104, 80, 57), (146, 117, 86), 0.5 + 0.9 * wide), (124, 115, 101), 0.35 + 0.4 * noise(at, 0.13, 12))
    pale = mixed((176, 138, 95), (208, 173, 127), 0.5 + 0.8 * wide)
    colour = mixed(old, pale, worn)
    # Where hands end, their dirt stays.
    colour = colour * (1 - 0.28 * smooth(0.02, 0.30, used(up)) * smooth(0.75, 0.40, used(up)))[..., None]
    colour = colour * (1 + (0.13 - 0.07 * worn) * thin - 0.30 * pores)[..., None]
    colour = mixed(colour, (74, 49, 32), 0.85 * knot)
    colour = mixed(colour, (30, 23, 17), 0.92 * crack)
    rough = mixed(mixed(0.86, 0.44, worn) + 0.05 * thin, 0.95, crack)
    return relief - 0.0028 * crack, colour, rough


def splashes(turn, up):
    """Drops of mud that dried where they hit it: how thick they are."""
    dice, thick = np.random.default_rng(5), np.zeros(turn.shape)
    for _ in range(130):
        way, high = dice.uniform(-np.pi, np.pi), 0.10 + 0.60 * dice.random() ** 1.8
        size = 0.0007 + 0.0024 * dice.random() ** 3
        rows = np.abs(up[:, 0] - high) < 3 * size
        aside = 0.017 * ((turn[rows] - way + np.pi) % (2 * np.pi) - np.pi)
        far = np.hypot(aside, (up[rows] - high) / dice.uniform(1.0, 2.6)) / size
        far = far + 0.35 * noise(flat(aside, up[rows], way), 0.9 * size, 25)
        thick[rows] = np.maximum(thick[rows], 0.16 * size * np.sqrt(np.clip(1 - far * far, 0, 1)))
    return thick


def handle(model):
    turns = np.linspace(0, 2 * np.pi, 180, endpoint=False)
    turn, up = np.meshgrid(turns, np.arange(0, HANDLE + 1e-6, 0.0007), indexing="xy")
    at = outline(turn, up)
    relief, colour, rough = painted_wood(turn, up, at)
    out = np.stack([np.sin(turn), -np.cos(turn), np.zeros(turn.shape)], -1)

    # Earth: thick above the eye, less further up, and what muddy hands have left.
    spots = clouds(at, (0.016, 0.016, 0.045), 5, 21)
    smear = clouds(at, (0.0045, 0.0045, 0.050), 4, 22)
    near = 1.25 * smooth(0.21, 0.05, up)
    film = smooth(0.05, 0.45, 0.5 * spots + 0.5 * smear + near - 0.55)
    hands = 0.60 * smooth(0.15, 0.75, 0.55 * smear + 0.45 * spots + 0.55 * np.exp(-(((up - 0.56) / 0.12) ** 2)) - 0.10)
    drops = splashes(turn, up)
    crumbs, _ = lumps(0.017 * turn, up, 0.0036, 27)
    thick = 0.0007 * film * np.clip(0.45 + 0.5 * clouds(at, 0.008, 3, 23) + 0.45 * crumbs, 0.1, 1.35) + drops
    earth = np.clip(np.maximum(np.maximum(film, hands), 0.8 * smooth(0, 0.0002, drops)), 0, 1)
    wet = np.clip(film * smooth(0.16, 0.05, up) + 0.3 * smooth(0, 0.0005, drops), 0, 1)
    mud = mixed(DRY, DAMP, np.clip(0.35 + 0.5 * film + 0.4 * spots, 0, 1))
    mud = mixed(mud, FRESH, 0.8 * wet) * (1 + 0.10 * clouds(at, 0.004, 3, 24))[..., None]
    colour = mixed(colour, mud, 0.94 * earth)
    # Wet wood is darker.
    colour = colour * (1 - 0.35 * smooth(0.14, 0.05, up) * (1 - earth))[..., None]
    rough = mixed(rough, mixed(0.92, 0.66, wet), earth)
    side = at + (relief + thick)[..., None] * out

    # What closes it at both ends: rings of the wood, with the cracks in them.
    def end(high, down):
        rim = side[0 if down else -1]
        shares = np.linspace(1, 0, 30)[1:]
        middle_ = rim.mean(0)
        rows = middle_ + (rim - middle_) * shares[:, None, None]
        # The rim has cracks in it, which the wood further inside must not follow.
        plain = at[0 if down else -1]
        rows = mixed(middle_ + (plain - middle_) * shares[:, None, None], rows, smooth(0.8, 1.0, shares)[:, None])
        rows[..., 2] = high + (-1 if down else 1) * 0.0008 * (1 - shares[:, None] ** 2)
        far = np.hypot(rows[..., 0] + 0.005, rows[..., 1] - 0.007)
        rings = np.sin(2 * np.pi * (far + 0.0009 * noise(rows, 0.009, 31)) / 0.0023) * np.clip(0.55 + 0.7 * noise(rows, 0.007, 36), 0, 1)
        gap = np.zeros(far.shape) if down else split(rows)
        rows[..., 2] += (-1 if down else 1) * (0.00012 * rings - 0.0040 * gap + 0.00020 * noise(rows, 0.0016, 32))
        shade = mixed(mixed((112, 88, 63), (150, 121, 88), 0.5 + 0.4 * rings), (96, 88, 78), 0.45)
        shade = mixed(shade, (28, 21, 16), 0.95 * gap)
        if down:
            # A wedge of iron keeps the blade on it, and wet earth hides most of that.
            wedge = smooth(0.0022, 0.0016, np.abs(rows[..., 1] + 0.001)) * smooth(0.0125, 0.0118, np.abs(rows[..., 0]))
            rows[..., 2] -= 0.0007 * wedge
            shade = mixed(shade, (92, 58, 38), wedge)
            earthy = smooth(-0.25, 0.25, clouds(rows, 0.012, 4, 33) + 0.15)
            rows[..., 2] -= 0.0012 * earthy * (0.7 + 0.4 * clouds(rows, 0.005, 3, 34))
            shade = mixed(shade, mixed(DAMP, FRESH, 0.5 + 0.5 * clouds(rows, 0.006, 3, 35)), 0.95 * earthy)
            return rows, shade, mixed(0.8, 0.5, earthy)
        return rows, shade, mixed(0.9, 0.97, gap)

    foot, top = end(0.0, True), end(HANDLE, False)
    whole = [np.concatenate([a[::-1], b, c]) for a, b, c in zip(foot, (side, colour, rough), top)]

    # What is drawn follows the same outline, with fewer points.
    ups = np.concatenate([[0, 0.004], np.linspace(0.06, HANDLE - 0.0035, 36), [HANDLE - 0.001, HANDLE]])
    few_turn, few_up = np.meshgrid(np.linspace(0, 2 * np.pi, 18, endpoint=False), ups, indexing="xy")
    few = outline(few_turn, few_up)
    few = np.concatenate([np.repeat(few[:1].mean(1, keepdims=True), 18, 1), few, np.repeat(few[-1:].mean(1, keepdims=True), 18, 1)])
    model.add(whole[0], net(len(whole[0]), 180, True), whole[1].reshape(-1, 3), whole[2].ravel(), 0.0, (few, net(len(few), 18, True)))


# ------------------------------------------------------------------------------------------------ the blade


def on_blade(y, z):
    """How far along the blade a place is, and how far on the side of the hands."""
    y, z = y - (ROOT[0] + BEND * np.cos(STEEP)), z - (ROOT[1] + BEND * np.sin(STEEP))
    return (STEEP - np.arctan2(-z, -y)) * BEND, BEND - np.hypot(y, z)


def from_blade(x, on, off):
    """The place that is so far along the blade and so far on the side of the hands."""
    steep = STEEP - on / BEND
    off = off + x * x / 1.8
    y = ROOT[0] + BEND * np.cos(STEEP) - (BEND - off) * np.cos(steep)
    z = ROOT[1] + BEND * np.sin(STEEP) - (BEND - off) * np.sin(steep)
    return np.stack(np.broadcast_arrays(x, y, z), -1)


SIDE = through([0, 0.008, 0.020, 0.034, 0.060, 0.140, 0.240], [0.021, 0.029, 0.051, 0.0735, 0.0795, 0.0825, WIDE / 2])
# It has been sharpened and worn down for years, on one side more than on the other.
WORN = through([-0.086, -0.070, -0.030, 0.010, 0.050, 0.074, 0.086], [0.0060, 0.0015, 0.0, 0.0006, 0.0035, 0.0085, 0.0150])
THICK = through([0.0, 0.020, 0.060, 0.150, 0.215, 0.234, 0.240], [0.0030, 0.0023, 0.0017, 0.0014, 0.0012, 0.0008, 0.0006])


def edge(x):
    """Where the blade ends, with the notches that stones have made."""
    nicks = 0.0010 * noise(flat(x, 0.0), 0.024, 41) + 0.0016 * smooth(0.50, 0.85, noise(flat(x, 0.3), 0.008, 42))
    return LONG - WORN(x) - nicks


def beyond(x, on):
    """How far a place on the blade is outside of its outline."""
    corner = 0.015
    a, b = np.abs(x) - SIDE(on) + corner, on - edge(x) + corner
    return np.maximum(np.hypot(np.maximum(a, 0), np.maximum(b, 0)) + np.minimum(np.maximum(a, b), 0) - corner, -on)


def thickness(x, on):
    rib = 0.0016 * np.exp(-((x / 0.013) ** 2)) * smooth(0.115, 0.02, on)
    # Hammered flat, but not quite.
    return THICK(on) + rib + 0.00016 * noise(flat(x, on, 0.7), 0.017, 43)


def earth(x, on, side):
    """How thick the earth is that sticks to one side of the blade: 1 for that of the hands, -1 for the other."""
    more = 1.0 if side > 0 else 0.45
    spread = clouds(flat(x, on, side), 0.060, 4, 51)
    from_, to = 0.118 + 0.026 * noise(flat(x, on, side), 0.050, 52), edge(x) - 0.016 + 0.014 * noise(flat(x, on, side), 0.034, 53)
    sticks = smooth(-0.012, 0.022, on - from_) * smooth(0.007, -0.006, on - to) * smooth(0.004, -0.008, beyond(x, on) - 0.003 * spread)
    sheet = smooth(-0.55, 0.10, spread + 0.4 * noise(flat(x, on, side), 0.018, 54))
    bent_x, bent_on = (0.0016 * noise(flat(x, on, side), 0.017, it) for it in (55, 57))
    large, one = lumps(x + bent_x, on + bent_on, 0.020, 56 + int(side))
    middle_, two = lumps(x + bent_x, on + bent_on, 0.0095, 58 + int(side))
    crumbs, three = lumps(x, on, 0.0040, 60 + int(side))
    clods = smooth(-0.15, 0.45, clouds(flat(x, on, side), 0.040, 3, 59))
    heap = 0.0052 * large * smooth(0.25, 0.75, one) + 0.0026 * middle_ * smooth(0.2, 0.7, two)
    thick = 0.0010 + more * (0.0020 * sheet + clods * heap) + 0.0011 * crumbs * smooth(0.1, 0.8, three)
    thick = thick * (1 + 0.20 * clouds(flat(x, on, side), 0.0042, 3, 60))
    # Thin smears further up.
    film = 0.0004 * smooth(0.15, 0.55, clouds(flat(x, on, side), (0.018, 0.050, 1), 4, 61)) * smooth(0.02, 0.09, on) * smooth(0.002, -0.004, beyond(x, on))
    return np.maximum(np.clip(thick, 0, 1) * sticks * sheet, film)


class Laid:
    """Something that is known for both sides of the blade, looked up in a net of half a millimetre."""

    def __init__(self, what, step=0.0005):
        self.step, self.low = step, np.array([-0.100, -0.010])
        x, on = np.meshgrid(np.arange(-0.100, 0.100, step), np.arange(-0.010, 0.260, step), indexing="ij")
        self.held = [what(x, on, side).astype(np.float32) for side in (-1, 1)]

    def __call__(self, x, on, side):
        a, b = (x - self.low[0]) / self.step, (on - self.low[1]) / self.step
        i = np.clip(a.astype(np.int32), 0, self.held[0].shape[0] - 2)
        j = np.clip(b.astype(np.int32), 0, self.held[0].shape[1] - 2)
        a, b = np.clip(a - i, 0, 1), np.clip(b - j, 0, 1)
        held = self.held[side > 0]
        return (held[i, j] * (1 - b) + held[i, j + 1] * b) * (1 - a) + (held[i + 1, j] * (1 - b) + held[i + 1, j + 1] * b) * a


def eye(x, y, z, grow=0.0):
    """How far a place is outside of the ring around the handle, without its hole."""
    wide, long = oval(z)
    flare = 0.0010 * smooth(0.024, EYE[0], z)
    far = np.hypot(x / (wide + WALL + flare), y / (long + WALL + flare))
    out = (far - 1) * (0.5 * (wide + long) + WALL)
    low, high = EYE
    a, b = out + 0.0018 - grow, np.abs(z - (low + high) / 2) - (high - low) / 2 + 0.0018 - grow
    return np.hypot(np.maximum(a, 0), np.maximum(b, 0)) + np.minimum(np.maximum(a, b), 0) - 0.0018


def blade(model):
    mud = Laid(earth)
    size = Laid(lambda x, on, _: thickness(x, on))
    out = Laid(lambda x, on, _: beyond(x, on))

    def steel(x, y, z):
        on, off = on_blade(y, z)
        off = off - x * x / 1.8
        a, b = np.abs(off) - size(x, on, 1) + 0.0004, out(x, on, 1) + 0.0004
        plate = np.hypot(np.maximum(a, 0), np.maximum(b, 0)) + np.minimum(np.maximum(a, b), 0) - 0.0004
        both = joined(eye(x, y, z), plate, 0.011)
        wide, long = oval(z)
        hole = (np.hypot(x / wide, y / long) - 1) * 0.5 * (wide + long) - 0.0002
        return np.maximum(both, -hole), on, off

    def body(x, y, z):
        metal, on, off = steel(x, y, z)
        lies = np.where(off > 0, mud(x, on, 1), mud(x, on, -1))
        over = mixed(-0.004, 0.0016, smooth(0.0004, 0.0030, lies))
        dirt = np.maximum(np.abs(off) - size(x, on, 1) - lies, out(x, on, 1) - over)
        return np.minimum(metal, dirt)

    at, faces = grown(body, (-0.093, -0.246, 0.004), (0.093, 0.030, 0.150), 0.0007)
    x, y, z = at.T
    metal, on, off = steel(x, y, z)
    thick = np.clip(metal, 0, 1)
    before_edge = edge(x) - on

    # The steel: black from the forge and rusty at the eye, and bright where the earth grinds it.
    spots = clouds(at, 0.030, 5, 71)
    fine = clouds(at, 0.0045, 4, 72)
    bright = smooth(0.036, 0.004, before_edge + 0.012 * noise(flat(x, on), (0.016, 0.08, 1), 73))
    rubbed = 0.55 * smooth(0.10, 0.20, on + 0.03 * spots) * (1 - bright)
    rims = smooth(-0.0035, 0.0, beyond(x, on)) * smooth(0.02, 0.05, on)
    rust = smooth(-0.10, 0.45, spots + 0.35 * fine + 0.5 * smooth(0.13, 0.02, on) - 0.15) * (1 - bright) * (1 - 0.6 * rubbed)
    lines = noise(np.stack([x + 0.0005 * noise(flat(x, on), 0.03, 74), on, off], -1), (0.0009, 0.060, 1), 75)
    colour = mixed((62, 58, 55), (104, 99, 94), np.clip(rubbed + 0.5 * rims + 0.12 * fine, 0, 1))
    colour = mixed(colour, mixed((62, 41, 30), (106, 70, 47), 0.5 + 0.6 * fine), 0.92 * rust)
    colour = mixed(colour, (196, 193, 187), np.clip(bright + 0.10 * lines, 0, 1)) * (1 + 0.10 * lines * (bright + rubbed))[:, None]
    rough = mixed(mixed(0.62, 0.90, rust), 0.30, bright) - 0.06 * lines * bright
    shine = mixed(mixed(0.80, 0.05, rust), 1.0, bright)

    # The earth on it: wet, with drier and paler edges where it is thin.
    dirty = smooth(0.00010, 0.00045, thick)
    grit = clouds(at, 0.0035, 4, 81)
    wet = np.clip(smooth(0.0006, 0.0026, thick) + 0.25 * noise(at, 0.025, 82), 0, 1)
    ground = mixed(mixed(DRY, DAMP, smooth(0.0002, 0.0014, thick + 0.0002 * grit)), FRESH, wet) * (1 + 0.16 * grit)[:, None]
    # Water stands on some of it.
    gloss = smooth(0.25, 0.75, clouds(at, 0.016, 4, 83)) * wet
    colour = mixed(colour, ground, dirty * mixed(0.80, 1.0, smooth(0.0002, 0.0008, thick)))
    rough = mixed(rough, mixed(mixed(0.95, 0.74, wet), 0.40, gloss), dirty)
    shine = shine * (1 - dirty)

    pits = 0.00010 * fine - 0.00022 * rust * smooth(0.2, 0.7, clouds(at, 0.0030, 3, 84))
    at = at + facing(at, faces) * (pits * (1 - dirty) + 0.00034 * grit * dirty)[:, None]
    model.add(at, faces, colour, rough, shine, 16000)
    straws(model, mud, size)


def straws(model, mud, size):
    """Bits of grass and roots in the earth."""
    dice = np.random.default_rng(8)
    for number in range(34):
        side = 1 if number % 3 else -1
        x, on, way = dice.uniform(-0.066, 0.066), dice.uniform(0.135, 0.205), dice.uniform(0, 2 * np.pi)
        steps = int(dice.integers(14, 42))
        turns = way + 0.9 * np.cumsum(dice.normal(0, 0.10, steps))
        xs, ons = x + np.cumsum(0.0011 * np.cos(turns)), on + np.cumsum(0.0011 * np.sin(turns))
        lies = mud(xs, ons, side)
        inside = (np.abs(xs) < 0.077) & (ons > 0.11) & (ons < 0.222) & (lies > 0.0009)
        if inside.sum() < 9:
            continue
        xs, ons, lies = xs[inside], ons[inside], lies[inside]
        # It dives into the earth and comes out again.
        lift = 0.0003 * np.sin(np.linspace(0, dice.uniform(3, 7), len(xs)) + way) - 0.0001
        line = from_blade(xs, ons, side * (size(xs, ons, 1) + lies + lift))
        thin = dice.uniform(0.0006, 0.0010) * np.linspace(1, 0.6, len(xs))
        shade = np.array([(158, 136, 92), (120, 96, 62), (92, 70, 48), (112, 118, 66)][int(dice.integers(4))])
        points, faces = pipe(line, thin, 6)
        model.add(points, faces, shade * dice.uniform(0.75, 1.05), 0.75, 0.0, False)


def main():
    out = begin()
    model = Fine()
    handle(model)
    blade(model)
    model.save(out)


main()
