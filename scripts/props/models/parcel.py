"""A parcel in brown paper, folded at its ends, wound with brown tape and tied crosswise with sisal string. One
of its corners is torn, and clear plastic shows there. It lies flat, its length from left to right."""

import os
import sys

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cloth import curve, spaced  # noqa: E402
from fine import Fine, cells, clouds, facing, fewer, flat, grown, mixed, net, noise, pipe  # noqa: E402
from shape import begin, smooth  # noqa: E402

# Half of its length, half of its depth, and its height.
LONG, DEEP, HIGH = 0.150, 0.105, 0.130
ROUND = 0.0042
# The string is so thick, and leaves the middle by so much to the right and to the back.
STRING, ASIDE, BACK = 0.00155, 0.012, -0.008
# Bands of tape across it: where they are, how far they lean, and half of how wide they are.
BANDS = ((-0.084, 0.055, 0.0225), (0.081, -0.035, 0.0225))
# Which corner is torn, and the straight fold behind it, from which a piece of the paper stands up: its middle,
# and which way that piece reaches.
TORN = np.array([LONG, -DEEP, HIGH])
FOLD, REACHES = TORN + [-0.0262, 0.0112, 0], np.array([-0.80, 0.60, 0.0])

PAPER, PALE, DARK = (172, 131, 86), (201, 166, 121), (124, 90, 57)
TAPE, SISAL, PLASTIC = (120, 76, 38), (190, 160, 106), (205, 203, 196)


def body(x, y, z):
    """How far a place is outside of it: a box whose sides bulge, and whose edges the string pulls in."""
    a, b, c = x / LONG, y / DEEP, (2 * z - HIGH) / HIGH
    swell = lambda p, q: np.clip(1 - p * p, 0, 1) * np.clip(1 - q * q, 0, 1)
    at = np.stack([x, y, z], -1)
    lumps = 0.0011 * noise(at, 0.085, 2) + 0.0005 * noise(at, 0.035, 3)
    out_x = np.abs(x) - LONG - 0.0020 * swell(b, c) - lumps
    out_y = np.abs(y) - DEEP - 0.0028 * swell(a, c) - lumps
    out_z = np.abs(z - HIGH / 2) - HIGH / 2 - np.where(z > HIGH / 2, 0.0034, 0.0) * swell(a, b) - np.where(z > HIGH / 2, lumps, 0)
    # The string cuts into the edges that it goes over.
    cut = lambda off: 0.0026 * np.exp(-((off / 0.0075) ** 2))
    out_x, out_z = out_x + cut(y - BACK) * smooth(0.55, 1.0, np.abs(c)), out_z + np.maximum(cut(y - BACK) * smooth(0.86, 1.0, np.abs(a)), cut(x - ASIDE) * smooth(0.80, 1.0, np.abs(b)))
    out_y = out_y + cut(x - ASIDE) * smooth(0.55, 1.0, np.abs(c))
    # One corner has been hit.
    hit = 0.007 * np.exp(-((np.linalg.norm(at - np.array([-LONG, -DEEP, HIGH]), axis=-1) / 0.020) ** 2))
    a, b, c = out_x + ROUND + hit, out_y + ROUND + hit, out_z + ROUND + hit
    return np.sqrt(np.maximum(a, 0) ** 2 + np.maximum(b, 0) ** 2 + np.maximum(c, 0) ** 2) + np.minimum(np.maximum(np.maximum(a, b), c), 0) - ROUND


def line_at(off, wide):
    return np.exp(-((off / wide) ** 2))


def folded(at, way):
    """The flaps at its two ends: how high each place lies on the others, and where paper is creased. The flap
    from above goes under that from below, and both over those from the sides."""
    end = smooth(0.55, 0.80, np.abs(way[:, 0]))
    y, z = np.abs(at[:, 1]), at[:, 2]
    side = np.sign(at[:, 0])
    # Both flaps are narrower the further they reach.
    above = np.minimum(z - 0.040 - 0.004 * side, (DEEP - 0.002) - y - 0.96 * (HIGH - z)) + 0.0010 * noise(flat(at[:, 1], z, side), 0.03, 5)
    below = np.minimum(0.082 + 0.006 * side * at[:, 1] / DEEP - z, (DEEP - 0.001) - y - 0.94 * z) + 0.0010 * noise(flat(at[:, 1], z, side), 0.03, 6)
    on = lambda it: smooth(-0.0003, 0.0004, it)
    lifts = lambda it: on(it) * (0.00060 + 0.00075 * np.exp(-np.clip(it, 0, 1) / 0.006))
    height = np.maximum(lifts(above), on(below) * (0.00060 + 0.75 * lifts(below)) + 0.0002 * on(below) * on(above))
    crease = np.maximum(line_at(above, 0.0008), line_at(below, 0.0008))
    under = np.maximum(line_at(above + 0.0012, 0.0011), line_at(below + 0.0012, 0.0011))
    return end * height, end * crease, end * under


def creased(at):
    """Thin sharp lines where the paper has been crumpled before, from 0 to 1, and how it lies between them."""
    lines, lie = 0.0, 0.0
    for size, share, seed in ((0.085, 1.0, 11), (0.043, 0.8, 12), (0.021, 0.5, 13)):
        inwards, number = cells(at + 0.05 * size * noise(at, size, seed)[..., None], size, seed)
        much = smooth(-0.35, 0.55, noise(at, 1.7 * size, seed + 5))
        lines = np.maximum(lines, share * much * line_at(inwards * size, 0.0007))
        lie = lie + share * size * much * (number - 0.5) * np.minimum(inwards, 0.30)
    return lines, lie


def taped(at, way):
    """Where tape lies, from 0 to 1, how far a place is from its nearest edge, and how far along it is."""
    x, y, z = at.T
    out = np.full(len(at), 1.0)
    along = np.zeros(len(at))
    around = np.where(np.abs(way[:, 1]) > 0.7, z, y)
    for place, lean, half in BANDS:
        off = np.abs(x - place - lean * np.where(np.abs(way[:, 1]) > 0.7, np.sign(y) * DEEP, y)) - half
        out, along = np.where(off < out, off, out), np.where(off < out, around, along)
    # A strip at each end holds the flaps, and reaches a little onto the top.
    reach = np.where(np.abs(way[:, 0]) > 0.7, 0.0, np.abs(LONG - np.abs(x)) - 0.036 - 0.0012 * np.abs(((y / 0.0022) % 2) - 1))
    strip = np.maximum(np.abs(y - 0.036 - 0.03 * np.sign(x) * (z - 0.07)) - 0.0225, reach)
    strip = np.where((np.abs(way[:, 0]) > 0.7) | (z > HIGH / 2), strip, 1.0)
    out, along = np.where(strip < out, strip, out), np.where(strip < out, x + z, along)
    return smooth(0.00025, -0.00025, out), out, along


def wrapped(model):
    """The parcel without its string. Returns what one can lay things onto."""
    points, faces = grown(body, (-LONG - 0.006, -DEEP - 0.006, -0.004), (LONG + 0.006, DEEP + 0.006, HIGH + 0.006), 0.00072)
    way = facing(points, faces)
    height, crease, under = folded(points, way)
    lines, lie = creased(points)
    tape, edge, along = taped(points, way)
    fibres, blot = clouds(points, (0.0030, 0.0012, 0.0012), 3, 21), clouds(points, 0.045, 5, 22)

    colour = mixed(PAPER, DARK, np.clip(0.18 + 0.32 * blot, 0, 1)) * (1 + 0.06 * fibres + 0.03 * clouds(points, 0.0025, 2, 23))[:, None]
    round_edge = smooth(0.90, 0.72, np.abs(way).max(1))
    pale = np.clip(0.55 * lines + 0.9 * crease + 0.55 * round_edge * (0.6 + 0.5 * blot), 0, 1)
    colour = mixed(mixed(colour, PALE, 0.75 * pale), (84, 58, 36), 0.65 * under)
    rough = 0.86 - 0.05 * fibres
    # Something has dripped onto it.
    stain = smooth(0.0, 0.0016, 0.021 + 0.004 * noise(points, 0.02, 25) - np.hypot(points[:, 0] + 0.041, points[:, 1] - 0.056)) * (points[:, 2] > HIGH / 2)
    colour = colour * (1 - 0.16 * stain - 0.14 * stain * line_at(np.hypot(points[:, 0] + 0.041, points[:, 1] - 0.056) - 0.020, 0.0016))[:, None]

    bubbles = noise(np.stack([edge, along, 0 * edge], 1), (0.006, 0.026, 1), 31)
    wrinkles = line_at(cells(np.stack([edge, along, 0 * edge], 1), (0.052, 0.017, 1), 32)[0], 0.035) * smooth(-0.2, 0.4, noise(points, 0.03, 33))
    brown = mixed(TAPE, colour, 0.16) * (1 + 0.12 * smooth(0.1, 0.6, bubbles) + 0.10 * wrinkles)[:, None]
    brown = mixed(brown, (66, 40, 20), 0.6 * line_at(edge + 0.0004, 0.0005))
    colour, rough = mixed(colour, brown, tape), mixed(rough, 0.24 + 0.10 * smooth(0, 0.6, bubbles), tape)

    # The torn corner: plastic under the paper, whose edge is frayed and pale.
    off = np.linalg.norm((points - TORN) / [1.35, 1.0, 1.15], axis=1) - 0.029 + 0.0055 * noise(points, 0.018, 41) + 0.0016 * noise(points, 0.004, 42)
    off = np.maximum(off, (points - FOLD) @ REACHES)
    folds = np.maximum(line_at(cells(points, (0.019, 0.013, 0.024), 44)[0] * 0.018, 0.0006), 0.6 * line_at(cells(points, 0.008, 45)[0] * 0.008, 0.0005))
    folds = folds * smooth(-0.45, 0.35, noise(points, 0.011, 46))
    hole = smooth(0.0003, -0.0003, off)
    film = clouds(points, (0.012, 0.020, 0.010), 4, 43)
    shows = mixed(PLASTIC, (150, 146, 136), np.clip(0.3 + 0.7 * film, 0, 1))
    shows = mixed(shows, (240, 240, 238), 0.45 * folds)
    frayed = smooth(0.0030, 0.0006, off) * (1 - hole)
    colour = mixed(mixed(colour, (216, 188, 148), 0.85 * frayed), shows, hole)
    colour = mixed(colour, (70, 52, 36), 0.7 * line_at(off + 0.0009, 0.0010))
    rough = mixed(rough, 0.10 + 0.08 * np.abs(film), hole)

    relief = height + 0.055 * lie - 0.00022 * lines + 0.00003 * fibres
    relief = mixed(relief, 0.35 * relief + 0.00030 + 0.00016 * bubbles + 0.00022 * wrinkles, tape)
    relief = mixed(relief + 0.0009 * frayed, -0.0009 + 0.0007 * film + 0.0005 * folds, hole)
    # Its foot lies flat on whatever is below it.
    relief = relief * smooth(0.0, 0.0025, points[:, 2] - 0.0002)
    model.add(points + relief[:, None] * way, faces, colour, rough, 0.0, 1500)
    plain = fewer(points, faces, 40000)
    return BVHTree.FromPolygons(plain[0].tolist(), plain[1].tolist(), all_triangles=True)


def onto(tree, line, above):
    """The same line, but so far above the surface."""
    out = []
    for it in line.tolist():
        place, way, _, _ = tree.find_nearest(Vector(it))
        out.append(np.array(place) + np.array(way) * above)
    return np.array(out)


def string(model, line, closed, seed):
    """Two strands of sisal, turned around each other."""
    fine = spaced(line, 0.0006, closed)
    points, faces = pipe(fine, 1.0, 18, closed)
    rows = len(points) // 18
    turn, along = np.meshgrid(np.linspace(0, 2 * np.pi, 18, endpoint=False), np.arange(rows) * 0.0006)
    middle = points.reshape(rows, 18, 3).mean(1, keepdims=True)
    way = (points.reshape(rows, 18, 3) - middle)
    strand = np.abs(np.cos(turn - 2 * np.pi * along / 0.0105))
    hairs = noise(flat(along, turn * 0.0004 + along * 0.15, seed), (0.004, 0.0004, 1), seed)
    thick = STRING * (0.80 + 0.30 * strand + 0.07 * hairs) * (1 + 0.08 * noise(flat(along, 0, seed), 0.02, seed + 1))
    if not closed:
        thick[[0, -1]] = 0
    colour = mixed((112, 86, 50), SISAL, np.clip(strand * 1.1 + 0.15 * hairs, 0, 1).ravel()) * (1 + 0.12 * noise(flat(along, 0, seed), 0.012, seed + 2)).reshape(-1, 1)
    plain = curve(line, 0.0085) if not closed else spaced(line, 0.0095)
    model.add((middle + way / np.maximum(np.linalg.norm(way, axis=2, keepdims=True), 1e-9) * thick[..., None]).reshape(-1, 3), faces, colour, 0.92, 0.0, pipe(plain, STRING * 0.98, 5, closed))


def tied(model, tree):
    """Once around its length and once around its middle, with a knot where both meet."""
    loop = lambda half, other: np.array([(-half, 0), (half, 0), (half, HIGH), (-half, HIGH)])
    lean = 0.010
    long = spaced(loop(LONG, None), 0.002)
    long = np.stack([long[:, 0], BACK + lean * long[:, 0] / LONG, long[:, 1]], 1)
    string(model, onto(tree, long, 0.82 * STRING), True, 51)
    across = spaced(loop(DEEP, None), 0.002)
    across = np.stack([ASIDE - lean * across[:, 0] / DEEP, across[:, 0], across[:, 1]], 1)
    line = onto(tree, across, 0.82 * STRING)
    near = np.exp(-((np.hypot(line[:, 0] - ASIDE, line[:, 1] - BACK) / 0.007) ** 2)) * (line[:, 2] > HIGH / 2)
    line[:, 2] += 1.7 * STRING * near
    string(model, line, True, 52)

    top = tree.find_nearest(Vector((ASIDE, BACK, HIGH + 0.01)))[0].z
    at = lambda x, y, z: (ASIDE + x, BACK + y, top + z)
    knot = [at(-0.006, -0.004, 0.0022), at(-0.0005, -0.0055, 0.0050), at(0.0052, -0.0010, 0.0062), at(0.0020, 0.0052, 0.0056), at(-0.0048, 0.0030, 0.0046), at(-0.0040, -0.0036, 0.0068), at(0.0030, -0.0040, 0.0084),
            at(0.0060, 0.0030, 0.0060), at(0.0010, 0.0060, 0.0036)]
    ends = [[at(0.0010, 0.0060, 0.0036), at(0.006, 0.0110, 0.0040), at(0.0160, 0.0190, 0.0), at(0.027, 0.0205, 0.0), at(0.036, 0.0290, 0.0), at(0.043, 0.0420, 0.0)],
            [at(-0.006, -0.004, 0.0022), at(-0.0110, -0.0100, 0.0040), at(-0.0200, -0.0140, 0.0), at(-0.0300, -0.0250, 0.0), at(-0.0330, -0.0370, 0.0)]]
    string(model, curve(knot, 0.0012), False, 53)
    for number, places in enumerate(ends):
        line = curve(places, 0.0012)
        flat_ = onto(tree, line, 0.85 * STRING)
        line = np.where((line[:, 2] > flat_[:, 2])[:, None] & (np.arange(len(line)) < 9)[:, None], line, flat_)
        string(model, line, False, 54 + number)


def flap(model, tree):
    """The piece of paper that has been torn open and stands off."""
    u, v = np.meshgrid(np.linspace(0, 1, 46), np.linspace(-1, 1, 61), indexing="ij")
    wide = 0.0150 * (1 - 0.70 * u**1.3) + 0.0011 * noise(flat(u, v), (0.12, 0.3, 1), 61)
    points = FOLD + REACHES * (0.027 * u - 0.0012)[..., None] + np.array([0.60, 0.80, 0.0]) * (v * wide + 0.004 * u)[..., None]
    below = np.array([(tree.ray_cast(Vector((*it[:2], 1.0)), Vector((0, 0, -1)))[0] or (0, 0, HIGH))[2] for it in points.reshape(-1, 3).tolist()]).reshape(u.shape)
    points[..., 2] = below + 0.0004 + 0.0150 * u**1.7 + 0.0012 * u * noise(flat(u, v), (0.4, 0.5, 1), 63)
    torn = np.maximum(smooth(0.90, 0.99, np.abs(v)), smooth(0.93, 0.99, u))
    colour = mixed(mixed(PAPER, PALE, 0.45), (222, 196, 158), torn) * (1 + 0.05 * clouds(points, 0.004, 3, 62))[..., None]
    few = points[::9, ::12]
    model.add(points.reshape(-1, 3), net(46, 61), colour.reshape(-1, 3), 0.9, 0.0, (few.reshape(-1, 3), net(*few.shape[:2])))


def main():
    out = begin()
    model = Fine()
    tree = wrapped(model)
    tied(model, tree)
    flap(model, tree)
    model.save(out)


if __name__ == "__main__":
    main()
