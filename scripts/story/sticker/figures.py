"""The black figures in the letters, each as a list of outlines. They stand on y = 0 and reach up to about y = -1;
`put` brings them to their place in the picture. A figure that has openings gives them as a second list."""

import json
from pathlib import Path

import numpy as np

from .draw import box, curve, disc, mix, outline, stroke, through


def put(outlines, x, y, size, turn=0.0):
    """Figures moved to x, y, made `size` high and turned by some degrees."""
    angle = np.radians(turn)
    around = np.array([[np.cos(angle), np.sin(angle)], [-np.sin(angle), np.cos(angle)]])
    return [it * size @ around + (x, y) for it in outlines]


def leaf(root, angle, long, chance, sag=1.0, count=25):
    """One leaf of a coconut palm: a bent rib, and narrow leaflets on both sides that hang down."""
    steps = 30
    along = np.linspace(0, 1, steps)
    start = np.array([np.cos(angle), -np.sin(angle)])
    ways = start + np.outer(along ** 1.5, (0.22 * np.sign(start[0]), 1.35 * sag))
    ways /= np.hypot(*ways.T)[:, None]
    rib = np.asarray(root) + np.concatenate([[[0, 0]], np.cumsum(ways[:-1], 0)]) * long / (steps - 1)
    blades = [stroke(rib, [0.034 * long, 0.022 * long, 0.008 * long])]
    for side in (-1, 1):
        for place in np.linspace(0.17, 0.985, count) + chance.uniform(-0.008, 0.008, count):
            at = np.array([np.interp(place, along, rib[:, i]) for i in (0, 1)])
            way = np.array([np.interp(place, along, ways[:, i]) for i in (0, 1)])
            across = side * np.array([-way[1], way[0]])
            towards = way * (0.85 + 0.55 * place) + across * (0.80 if across[1] > 0 else 0.52) + (0, 0.50)
            towards /= np.hypot(*towards)
            size = long * chance.uniform(0.85, 1.12) * (0.25 if across[1] > 0 else 0.20)
            size *= np.sin(np.pi * (0.16 + 0.74 * place)) ** 0.8
            wide = 0.5 * long * 0.027 * np.array([-towards[1], towards[0]])
            middle, tip = at + towards * size * 0.5 + (0, 0.02 * size), at + towards * size + (0, 0.14 * size)
            blades.append(np.array([at - wide * 0.6, middle - wide, tip, middle + wide, at + wide * 0.6]))
    return blades


def palm(lean=0.12, bend=0.05, crown=0.30, seed=1, angles=(-42, -20, 2, 21, 41, 63, 88, 112, 134, 156, 178, 200, 222)):
    """A coconut palm: `lean` is how far its crown stands to the right of its foot, `crown` how long its leaves are."""
    chance = np.random.default_rng(seed)
    head = np.array([lean, -1 + crown * 0.62])
    trunk = through([(0, 0.03), (lean * 0.10 - bend * 0.35, -0.14), (lean * 0.40 - bend * 0.8, 0.45 * head[1]),
                     (lean * 0.80 - bend * 0.4, 0.78 * head[1]), head])
    shapes = [stroke(trunk, [0.056, 0.036, 0.029, 0.026, 0.024, 0.023])]
    for angle in angles:
        angle = np.radians(angle + chance.uniform(-6, 6))
        rising = np.sin(angle)
        long = crown * chance.uniform(0.88, 1.10) * (0.90 if rising < 0 else 1 - 0.12 * rising ** 4)
        shapes += leaf(head, angle, long, chance, sag=1.0 if rising > 0 else 0.60)
    for x, y in ((-0.030, 0.026), (0.027, 0.030), (-0.003, 0.042), (0.047, 0.014), (-0.050, 0.010)):
        shapes.append(disc(head[0] + x, head[1] + y, 0.018, 0.021, 16))
    return shapes


def meru(tiers=7):
    """The tower of a temple: a shrine on a base of stone, under roofs of black palm fibre, always an odd number."""
    shapes = [box(-0.215, -0.030, 0.215, 0.02), box(-0.185, -0.060, 0.185, 0), box(-0.150, -0.112, 0.150, 0),
              box(-0.172, -0.128, 0.172, -0.110), box(-0.082, -0.21, 0.082, -0.12)]
    shapes += [box(x - 0.008, -0.21, x + 0.008, -0.12) for x in (-0.142, 0.142)]
    eave, step = 0.200, 0.108
    for tier in range(tiers):
        half = 0.235 * (1 - 0.70 * tier / (tiers - 1))
        following = 0.235 * (1 - 0.70 * (tier + 1) / (tiers - 1))
        neck = 0.50 * following if tier < tiers - 1 else 0.012
        top = eave + step - (0.020 if tier < tiers - 1 else -0.012)
        slope = ((half * 0.74, -eave - 0.046), (neck * 1.22 + 0.01, -top + 0.018), (neck, -top))
        points = outline((half, -eave), (half + 0.002, -eave - 0.010), (half - 0.010, -eave - 0.026), slope, (0, -top))
        half_roof = points[points[:, 0] >= 0]
        shapes.append(np.concatenate([half_roof, half_roof[::-1] * (-1, 1)]))
        if tier < tiers - 1:
            shapes.append(box(-neck, -eave - step - 0.004, neck, -top + 0.004))
        eave += step
        step *= 0.955
    shapes += [disc(0, -eave - 0.018, 0.013), np.array([(-0.007, -eave - 0.02), (0, -eave - 0.085), (0.007, -eave - 0.02)])]
    return [it * (1, 1 / (eave + 0.085)) for it in shapes]


def gate():
    """A split gate: two halves of one tower, cut apart, with steps between them."""
    gap = 0.050
    # From the ground up: how far each storey reaches out, how high it ends, and how far its ledge stands out.
    storeys = [(0.330, 0.040, 0.0), (0.305, 0.080, 0.0), (0.262, 0.115, 0.014), (0.228, 0.345, 0.026), (0.196, 0.480, 0.024),
               (0.160, 0.600, 0.022), (0.126, 0.705, 0.020), (0.094, 0.795, 0.017), (0.064, 0.870, 0.014)]
    line, under = [(0.0, 0.03), (storeys[0][0], 0.03)], 0.0
    for out, top, ledge in storeys:
        line += [(out, -under), (out, -top + (0.030 if ledge > 0.02 else 0.018 if ledge else 0))]
        if ledge:
            line += [(out + ledge * 0.6, -top + 0.014), (out + ledge * 0.6, -top + 0.008), (out + ledge, -top + 0.004),
                     (out + ledge * 1.08, -top - 0.022), (out + ledge * 0.40, -top - 0.008), (out - 0.004, -top - 0.006)]
        under = top
    line += [(0.040, -0.880), (0.043, -0.905), (0.030, -0.925), (0.026, -0.960), (0.0, -1.0)]
    half = np.array(line) + (gap, 0)
    stairs = [box(-gap - 0.02 - 0.016 * i, -0.030 * (3 - i), gap + 0.02 + 0.016 * i, 0.03) for i in range(3)]
    return [half, half * (-1, 1), *stairs]


def wall(left, right, high=0.2):
    """A low wall with a cap, and a post with a knob at its end."""
    way = 1 if right > left else -1
    end = right - way * 0.022
    knob = np.array([(end - 0.022, -high - 0.09), (end, -high - 0.150), (end + 0.022, -high - 0.09)])
    return [box(left, -high, right, 0.05), box(left, -high - 0.022, right + way * 0.012, -high),
            box(end - 0.030, -high - 0.075, end + 0.030, 0.05), box(end - 0.040, -high - 0.090, end + 0.040, -high - 0.070), knob]


def jukung():
    """An outrigger boat from its side, one unit long, with somebody at the helm: the boat, its sail, and the battens
    and seams of the sail."""
    keel = [((0.43, -0.105), (0.30, -0.030), (0.0, 0.0)), ((-0.28, 0.004), (-0.44, -0.080), (-0.535, -0.255)), (-0.510, -0.262)]
    rail = [((-0.42, -0.140), (-0.30, -0.100), (0.0, -0.090)), ((0.26, -0.092), (0.40, -0.130), (0.500, -0.232))]
    beak = [(0.570, -0.262), (0.540, -0.240), (0.585, -0.225)]
    float_ = through([(-0.50, 0.050), (-0.2, 0.066), (0.2, 0.066), (0.44, 0.050), (0.54, 0.018)])
    boat = [outline((0.545, -0.222), *keel, *rail, *beak), stroke(float_, [0.010, 0.019, 0.019, 0.016, 0.008])]
    for x in (-0.25, 0.24):
        way = np.sign(x)
        arm = through([(x, -0.085), (x + 0.02 * way, -0.128), (x + 0.055 * way, -0.085), (x + 0.075 * way, 0.058)])
        boat.append(stroke(arm, [0.017, 0.015, 0.013]))
    back = through([(-0.372, -0.11), (-0.385, -0.20), (-0.368, -0.285)])
    paddle, mast = np.array([(-0.39, -0.175), (-0.545, -0.045)]), np.array([(0.090, -0.08), (0.075, -0.62)])
    boat += [disc(-0.365, -0.318, 0.031, 0.036), stroke(back, [0.085, 0.080, 0.040])]
    boat += [stroke(paddle, [0.012, 0.022]), stroke(mast, [0.018, 0.012])]
    tack, peak, clew = np.array((0.330, -0.170)), np.array((-0.060, -1.0)), np.array((-0.430, -0.420))
    front, foot = curve(tack, (0.245, -0.46), (0.085, -0.80), peak), curve(clew, (-0.16, -0.345), (0.10, -0.250), tack)
    cloth = np.concatenate([front, curve(peak, (-0.140, -0.80), (-0.270, -0.60), clew), foot])
    battens = [stroke(np.concatenate([[tack + (0.012, 0.018)], front, [peak + (-0.012, -0.028)]]), [0.020, 0.017, 0.009]),
               stroke(np.concatenate([[clew + (-0.024, -0.006)], foot]), [0.010, 0.015, 0.018])]
    for part in (0.30, 0.55, 0.78):
        battens.append(stroke(np.array([mix(tack, peak, part) + (0.018, 0), mix(tack, clew, part) + (0, 0.010)]), [0.007]))
    return boat, [cloth], battens


def birds(places):
    """Birds far away: two bent wings each."""
    shapes = []
    for x, y, size, lift in places:
        wing = [(0, 0), (0.30, -0.26 * lift), (0.62, -0.20 * lift), (1.0, 0.10)]
        for side in (-1, 1):
            shapes.append(stroke(through(np.array(wing) * (side, 1) * size + (x, y)), [0.15 * size, 0.13 * size, 0.02 * size]))
    return shapes


def rafael():
    """The player's character in the middle of a step, with his travel bag: its outline, and what is open within it.
    walker.json is the edge of his model in the game, posed by the first moment of his recorded walk, from the side."""
    lines = [np.array(it) for it in json.loads((Path(__file__).parent / "walker.json").read_text())]
    corners = [(-0.165, -0.074, 0.062), (0.165, -0.082, 0.055), (0.165, 0.076, 0.052), (-0.165, 0.084, 0.066)]
    bag = put([outline(*((*it, 0.62) for it in corners))], -0.215, -0.500, 1, -9)
    strap = through([(0.02, -0.845), (-0.045, -0.80), (-0.115, -0.74), (-0.225, -0.65), (-0.335, -0.545)])
    handle = through([(-0.29, -0.565), (-0.265, -0.605), (-0.205, -0.618), (-0.165, -0.585)])
    bag += [stroke(strap, [0.022]), stroke(handle, [0.016])]
    return lines[:1] + bag, lines[1:]
