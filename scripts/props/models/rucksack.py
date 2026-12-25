"""A cheap school rucksack that lies on its back, half full: clothes in its lower half and some exercise books
above them. Its cloth is cut, sewn and dropped onto what is in it, so its folds are where they would be.

Its front with the pocket looks up, its top to the front (-y), and its straps lie beside it. The cloth is
light grey, which the game dyes. What must not be dyed is darker than 45: zips, piping, webbing, netting.
"""

import os
import sys

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cloth import beside, calmed, curve, cut_out, fallen, inside, ribbon, solid, spaced, split, where_on  # noqa: E402
from fine import Fine, clouds, facing, fewer, flat, grown, mixed, net, noise, pipe  # noqa: E402
from shape import begin, smooth  # noqa: E402

# How it is cut: the bag, and the pocket on its front, which reaches from one place to another. y goes down.
WIDE, HIGH, TOP, FOOT = 0.296, 0.436, 0.112, 0.042
# How deep it is at its foot and at its top, and by how much its front is smaller on every side.
DEEP, DEEP_ABOVE, LESS = 0.140, 0.082, 0.014
POCKET_WIDE, POCKET, POCKET_DEEP, POCKET_LESS = 0.216, (0.014, 0.196), 0.034, 0.005
STEP = 0.006
# How high its back lies while it falls.
GROUND = 0.004
# How its walls have begun to give way: how much of its depth is left, and how much less at its foot, how far they
# lean out beside the clothes and above those, and how differently from one place to the next.
LOW, FOOT_LOW, BESIDE_CLOTHES, ABOVE_THEM, UNEVEN = 0.85, 0.17, 0.65, -0.15, 0.30
# Where a zip is across the side of the bag and across that of its pocket, as a share of how deep that is, and how
# far down both reach.
ZIP, ZIP_END = 0.66, 0.075
POCKET_ZIP, POCKET_ZIP_END = 0.52, 0.092
# The leather patch with two slots above the pocket: where it is, and from its middle to its edges.
PATCH, PATCH_WIDE = (0.0, -0.092), 0.0235

CLOTH, THREAD, TAPE, TEETH = (205, 205, 203), (38, 38, 41), (27, 27, 30), (44, 44, 45)
PIPING, WEBBING, PADDING, LEATHER, METAL, PLASTIC = (31, 31, 34), (30, 30, 33), (37, 37, 41), (42, 37, 34), (44, 43, 42), (24, 24, 26)


# ------------------------------------------------------------------------------------------------ the cut


def rounded(wide, low, high, upper, lower, step):
    """A rectangle with round corners, which turns left, as points that are so far apart. It begins in the middle
    of its foot."""
    line = [[[0.0, high]]]
    for turn, x, y, r in ((1, -1, 1, lower), (2, -1, -1, upper), (3, 1, -1, upper), (4, 1, 1, lower)):
        angle = (turn + np.linspace(0, 1, 60)) * np.pi / 2
        line.append(np.stack([x * (wide / 2 - r) + r * np.cos(angle), (high - r if y > 0 else low + r) + r * np.sin(angle)], 1))
    return spaced(np.concatenate(line), step)


def bag(step=STEP):
    return rounded(WIDE, -HIGH / 2, HIGH / 2, TOP, FOOT, step)


def pocket(step=STEP):
    return rounded(POCKET_WIDE, *POCKET, 0.052, 0.028, step)


def deep_at(y):
    """How deep the bag is so far down."""
    return DEEP_ABOVE + (DEEP - DEEP_ABOVE) * smooth(-HIGH / 2, 0.45 * HIGH / 2, y)


def boxed(border, deep, less, back):
    """The cloth of something like a box, whose front is smaller by `less` on every side: what goes around it, its
    front, and its back if it has one. Returns its points before it has any folds, the triangles of each piece, and
    where each point is on the flat pattern of the side and of the front: the place on its border and how far it is
    from the back to the front, from 0 to 1, or the place on the front itself."""
    count, rows = len(border), 2 * max(int(round(np.max(deep(border[:, 1])) / STEP / 0.866 / 2)), 1)
    middle, half = (border.max(0) + border.min(0)) / 2, (border.max(0) - border.min(0)) / 2
    smaller = lambda at: middle + (at - middle) * (1 - less / half)
    between = (border + np.roll(border, -1, 0)) / 2
    points, place = [], []
    for row in range(rows + 1):
        line, share = between if row % 2 else border, row / rows
        flat_ = line * (1 - share) + smaller(line) * share
        points.append(np.concatenate([flat_, share * deep(line[:, 1:])], 1))
        place.append(np.pad(line, ((0, 0), (0, 1)), constant_values=share))
    i = np.arange(count)
    j = (i + 1) % count
    around = []
    for row in range(rows):
        a, b = row * count, (row + 1) * count
        around += [(a + i, b + j, b + i), (a + i, a + j, b + j)] if row % 2 else [(a + i, a + j, b + i), (a + j, b + j, b + i)]
    pieces = {"side": np.concatenate([np.stack(it, 1) for it in around])}
    own = [it.copy() for it in place]
    own[-1] = np.pad(smaller(border), ((0, 0), (0, 1)), constant_values=1.0)
    for name, line, share, first, step in (("front", smaller(border), 1.0, rows * count, STEP), ("back", border, 0.0, 0, 2.5 * STEP))[: 2 if back else 1]:
        flat_, faces = cut_out(line, step)
        start = sum(map(len, points))
        flat_ = flat_[count:]
        # Its height follows that of the border beside it.
        low, high = line[:, 1].min(), line[:, 1].max()
        before = np.clip(low + (flat_[:, 1:] - low), low, high)
        points.append(np.concatenate([flat_, share * deep(middle[1] + (before - middle[1]) / (1 - (less / half[1] if share else 0)))], 1))
        for it in (place, own):
            it.append(np.pad(flat_, ((0, 0), (0, 1)), constant_values=share))
        faces = np.where(faces < count, faces + first, faces - count + start)
        pieces[name] = faces if name == "front" else faces[:, ::-1]
    return np.concatenate(points), pieces, {"side": np.concatenate(place), "front": np.concatenate(own), "back": np.concatenate(place)}


# ------------------------------------------------------------------------------------------------ what is in it


def slab(x, y, z, middle, half, turn, rise, round_=0.003):
    """How far a place is outside of a flat box that is turned, and that rises towards its foot."""
    x, y, z = x - middle[0], y - middle[1], z - middle[2]
    c, s = np.cos(turn), np.sin(turn)
    x, y = c * x + s * y, c * y - s * x
    c, s = np.cos(rise), np.sin(rise)
    y, z = c * y + s * z, c * z - s * y
    a, b, d = (np.abs(it) - h + round_ for it, h in zip((x, y, z), half))
    return np.sqrt(np.maximum(a, 0) ** 2 + np.maximum(b, 0) ** 2 + np.maximum(d, 0) ** 2) + np.minimum(np.maximum(np.maximum(a, b), d), 0) - round_


def things(x, y, z):
    """Clothes rolled up in its lower half, and three exercise books that lean on them."""
    at = np.stack([x, y, z], -1)
    far = (np.abs((x - 0.008) / 0.118) ** 2.5 + np.abs((y - 0.100) / 0.110) ** 2.5 + np.abs(z / 0.100) ** 2.5) ** (1 / 2.5)
    clothes = (far - 1) * 0.100 + 0.0080 * noise(at, 0.070, 3) + 0.0030 * noise(at, 0.030, 4)
    books = [slab(x, y, z, (-0.010, -0.078, 0.038), (0.077, 0.100, 0.0055), 0.13, 0.25),
             slab(x, y, z, (-0.004, -0.075, 0.049), (0.076, 0.100, 0.0050), 0.03, 0.25),
             slab(x, y, z, (-0.018, -0.066, 0.060), (0.072, 0.096, 0.0045), 0.24, 0.23)]
    return np.minimum(clothes, np.minimum(np.minimum(books[0], books[1]), books[2]))


def sinking(rest, place, on_side):
    """The bag a moment after somebody has laid it down: its walls have begun to give way, outwards where clothes
    press against them and inwards above those."""
    y, share = rest[:, 1], place["side"][:, 2]
    border = spaced(bag(), 0.002)
    away, along = beside(place["side"][:, :2], border)
    low = LOW - FOOT_LOW * smooth(0.13, 0.205, y) + 0.05 * noise(flat(along, 0), 0.10, 5) * smooth(0.06, 0.0, away)
    now = rest.copy()
    now[:, 2] = GROUND + (rest[:, 2] - GROUND) * low
    way = np.roll(border, -1, 0) - np.roll(border, 1, 0)
    out = np.stack([way[:, 1], -way[:, 0]], 1) / np.linalg.norm(way, axis=1)[:, None]
    out = out[np.round(along / 0.002).astype(int) % len(border)]
    # As far as a line of that length has to bend if its ends come so much closer.
    slack = 2 / np.pi * deep_at(place["side"][:, 1]) * np.sqrt(low * (1 - low))
    much = mixed(ABOVE_THEM, BESIDE_CLOTHES, smooth(0.0, 0.10, y)) + UNEVEN * noise(flat(along, 0, 3), 0.075, 6)
    bend = np.sin(np.pi * share) + 0.35 * np.sin(2 * np.pi * share) * noise(flat(along, 0, 7), 0.05, 7)
    now[:, :2] += (on_side * slack * much * bend)[:, None] * out
    return now


def dropped(frames=60, **how):
    """The bag as it lies: its points before and after, its pieces and their patterns."""
    border = bag()
    rest, pieces, place = boxed(border, deep_at, LESS, True)
    rest[:, 2] += GROUND
    solid([[-1, -1, 0], [1, -1, 0], [1, 1, 0], [-1, 1, 0]], [[0, 1, 2], [0, 2, 3]])
    solid(*grown(things, (-0.14, -0.21, 0.006), (0.14, 0.215, 0.145), 0.0035))
    pins = np.zeros(len(rest))
    pins[np.unique(pieces["back"])] = 1
    side = np.zeros(len(rest), bool)
    side[np.unique(pieces["side"])] = True
    share, deep = place["side"][:, 2], deep_at(place["side"][:, 1])
    count = len(border)
    first = np.unique(pieces["side"]).max() + 1 - count
    front = place["front"]
    away = beside(front[:, :2], front[first : first + count, :2])[0]
    seam = np.where(side, np.maximum(smooth(0.007, 0.002, share * deep), smooth(0.007, 0.002, (1 - share) * deep)), smooth(0.007, 0.002, away) * (front[:, 2] == 1))
    zip_ = side * smooth(0.016, 0.010, np.abs(share - ZIP) * deep) * (place["side"][:, 1] < ZIP_END)
    stiff = np.maximum(seam, 0.6 * zip_)
    begins = sinking(rest, place, side & (pins == 0))
    now = fallen(begins, np.concatenate(list(pieces.values())), frames, rest=rest, pins=pins, stiff=stiff, **how)
    rest[:, 2] -= GROUND
    return rest, now, pieces, place


def filled_pocket(place, now, pieces, frames=50, **how):
    """The pocket on it, with a flat box and a bunch of keys in it."""
    front = pieces["front"]
    solid(now, np.concatenate([pieces["side"], front]), 0.0012)
    way = calmed(facing(now, front), front, 12)
    way /= np.maximum(np.linalg.norm(way, axis=1), 1e-9)[:, None]
    border = pocket()
    flat_, own, where = boxed(border, lambda y: np.full(np.shape(y), POCKET_DEEP), POCKET_LESS, False)

    def lifted(at, high):
        corners, shares = where_on(at, place["front"][:, :2], front)
        return (now[corners] * shares[..., None]).sum(1) + high[:, None] * (way[corners] * shares[..., None]).sum(1)

    box = grown(lambda x, y, z: np.minimum(slab(x, y, z, (-0.030, 0.112, 0.012), (0.050, 0.034, 0.010), 0.35, 0.0), slab(x, y, z, (0.052, 0.138, 0.010), (0.022, 0.030, 0.008), -0.5, 0.0, 0.006)),
                (-0.11, 0.02, 0.0), (0.11, 0.2, 0.03), 0.0025)
    solid(lifted(box[0][:, :2], box[0][:, 2]), box[1], 0.0012)
    begins = lifted(flat_[:, :2], np.maximum(flat_[:, 2], 0.0016))
    side = np.zeros(len(flat_), bool)
    side[np.unique(own["side"])] = True
    share = where["side"][:, 2]
    away = beside(where["front"][:, :2], where["front"][np.unique(own["side"])[-len(border) :], :2])[0]
    seam = np.where(side, smooth(0.007, 0.002, (1 - share) * POCKET_DEEP), smooth(0.007, 0.002, away))
    after = fallen(begins, np.concatenate(list(own.values())), frames, rest=flat_, pins=side & (share == 0), stiff=seam, **how)
    return after, own, where


# ------------------------------------------------------------------------------------------------ how cloth is sewn


def stitched(along, away, first=0.0045, pitch=0.0058):
    """A row of stitches so far from a seam: how it pulls the cloth in, and where its thread lies."""
    phase = (along / pitch) % 1
    thread = smooth(0.04, 0.14, phase) * smooth(0.78, 0.68, phase) * smooth(0.00105, 0.00060, np.abs(away - first))
    return 0.00038 * thread - 0.00050 * np.exp(-(((away - first) / 0.0011) ** 2)), thread


def drawn_in(along, away, seed):
    """Small folds that a seam draws into the cloth beside it, and the cloth going down into the seam."""
    folds = noise(flat(along, 0.35 * away, seed), (0.0085, 0.013, 1), seed) + 0.5 * noise(flat(along, 0.2 * away, seed), (0.0042, 0.013, 1), seed + 1)
    return 0.00075 * folds * np.exp(-away / 0.010) * smooth(0, 0.002, away) - 0.0010 * np.exp(-((away / 0.0020) ** 2))


def crumpled(at, seed):
    """Creases that stay in cheap cloth with plastic on its back."""
    ridges = sum(share * (0.5 - np.abs(noise(at, size, seed + size * 900))) for size, share in ((0.050, 1.0), (0.027, 0.6), (0.013, 0.3)))
    return 0.0011 * ridges * np.clip(0.55 + 0.6 * noise(at, 0.09, seed + 9), 0.1, 1.2)


class Look:
    """What a piece of cloth looks like at each of its points, as one thing after the other is sewn onto it."""

    def __init__(self, at, seed):
        self.relief = crumpled(at, seed) + 0.00010 * noise(at, 0.0022, seed + 2)
        self.colour = np.asarray(CLOTH, np.float32) * (1 + 0.018 * clouds(at, 0.05, 4, seed + 3))[:, None]
        self.rough = 0.80 + 0.05 * noise(at, 0.03, seed + 4)
        self.metal = np.zeros(len(at), np.float32)
        # Dirt of the ground, which stays grey when the cloth is dyed.
        spots = smooth(0.55, 1.15, clouds(at, 0.060, 5, seed + 5))
        self.colour = mixed(self.colour, (104, 92, 76), 0.55 * spots)

    def lies(self, where, colour, rough, metal=0.0):
        self.colour, self.rough, self.metal = mixed(self.colour, colour, where), mixed(self.rough, rough, where), mixed(self.metal, metal, where)

    def seam(self, along, away, seed):
        relief, thread = stitched(along, away)
        self.relief = self.relief * smooth(0, 0.012, away) + drawn_in(along, away, seed) + relief
        self.lies(0.92 * thread, THREAD, 0.7)

    def zip(self, along, across, until, seed):
        """A zip, for places that are so far from its middle, and as far as `until` goes from 0 to 1."""
        off = np.abs(across)
        relief, thread = stitched(along, off, 0.0128)
        gap = smooth(0.0092, 0.0084, off) * until
        tooth = (along / 0.0027 + 0.5 * (across > 0)) % 1
        tooth = smooth(0.05, 0.25, tooth) * smooth(0.80, 0.60, tooth) * smooth(0.0033, 0.0026, off) * gap
        edge = np.exp(-(((off - 0.0100) / 0.0011) ** 2))
        near = until * smooth(0.020, 0.013, off)
        own = drawn_in(along, np.maximum(off - 0.0092, 0), seed) + relief + 0.00045 * edge
        self.relief = mixed(self.relief, mixed(own, -0.0012, gap), near) + 0.0011 * tooth + 0.0002 * gap * noise(flat(along, across), 0.0012, seed)
        self.lies(0.92 * thread * near * (1 - gap), THREAD, 0.7)
        self.lies(gap, TAPE, 0.82)
        self.lies(tooth, TEETH, 0.38)


def pieces_of(points, place, faces, times):
    """One piece of the cloth by itself, made so many times finer, with its places on the flat pattern."""
    used, own = np.unique(faces, return_inverse=True)
    points, place, faces = points[used], place[used], own.reshape(-1, 3)
    for _ in range(times):
        points, faces, place = split(points, faces, place)
    return points, faces, place


def smaller(line, less):
    """The border of a front, as `boxed` cuts it."""
    middle, half = (line.max(0) + line.min(0)) / 2, (line.max(0) - line.min(0)) / 2
    return middle + (line - middle) * (1 - less / half)


def behind_netting(place):
    """The wall of the bag that nobody sees, because a pocket of netting lies on it."""
    far, deep = place[:, 2] * deep_at(place[:, 1]), deep_at(place[:, 1])
    return (np.abs(place[:, 0]) > 0.1) & (np.abs(place[:, 1] - 0.120) < 0.058) & (far > 0.013) & (far < deep - 0.013)


def sewn(model, points, place, pieces, border, deep, less, zip_, end, seed, times=3, hidden=None, more=None):
    """What `boxed` cut and what has fallen since then, with its seams and its zip."""
    fine = spaced(border, 0.002)
    side = pieces["side"]
    if hidden is not None:
        side = side[~behind_netting(place["side"])[side].all(1)]
    at, faces, where = pieces_of(points, place["side"], side, times)
    _, along = beside(where[:, :2], fine)
    share, far = where[:, 2], deep(where[:, 1])
    look = Look(flat(along, share * far, 0.1 * seed), seed)
    look.seam(along, share * far, seed + 1)
    look.seam(along, (1 - share) * far, seed + 2)
    look.zip(along, (share - zip_) * far, smooth(end, end - 0.002, where[:, 1]), seed + 3)
    put(model, at, faces, look)

    shown = pieces["front"]
    if hidden is not None:
        shown = shown[~hidden(place["front"][:, :2])[shown].all(1)]
    at, faces, where = pieces_of(points, place["front"], shown, times)
    away, along = beside(where[:, :2], smaller(fine, less))
    look = Look(flat(where[:, 0], where[:, 1], 0.1 * seed + 0.5), seed + 10)
    look.seam(along, away, seed + 11)
    if more:
        more(look, where)
    put(model, at, faces, look)
    # What the game draws is one piece, so that nothing gapes.
    low = [pieces_of(points, place["side"], faces, 1)[:2] for faces in (side, shown)]
    at = np.concatenate([it[0] for it in low])
    faces = np.concatenate([low[0][1], low[1][1] + len(low[0][0])])
    _, first, own = np.unique(at.round(6), axis=0, return_index=True, return_inverse=True)
    return at[first], own.reshape(-1)[faces]


def patch(look, where):
    """The leather patch with two slots."""
    x, y = where[:, 0] - PATCH[0], where[:, 1] - PATCH[1]
    a, b = np.abs(x + y) / 2**0.5 - PATCH_WIDE + 0.004, np.abs(x - y) / 2**0.5 - PATCH_WIDE + 0.004
    out = np.hypot(np.maximum(a, 0), np.maximum(b, 0)) + np.minimum(np.maximum(a, b), 0) - 0.004
    on = smooth(0.0003, -0.0004, out)
    along = np.arctan2(y, x) * 0.024
    relief, thread = stitched(along, -out, 0.0032, 0.0048)
    slot = smooth(0.0002, -0.0004, np.hypot(np.abs(x) - 0.0095, np.maximum(np.abs(y) - 0.0085, 0)) - 0.0022)
    look.relief = look.relief * (1 - 0.7 * smooth(0.006, 0.0, out)) + on * (0.0013 + relief - 0.0020 * slot + 0.00012 * noise(where, 0.0017, 41))
    look.lies(on, LEATHER, 0.62)
    look.lies(on * thread, (24, 22, 21), 0.8)
    look.lies(on * slot, (8, 8, 8), 0.95)


def put(model, at, faces, look, drawn=False):
    model.add(at + look.relief[:, None] * facing(at, faces), faces, look.colour, look.rough, look.metal, drawn)


# ------------------------------------------------------------------------------------------------ what is sewn on


def rounder(line, times=3):
    """A closed line made finer in the way in which the border of a piece of cloth gets finer."""
    for _ in range(times):
        before, after = np.roll(line, 1, 0), np.roll(line, -1, 0)
        line = np.stack([0.75 * line + 0.125 * (before + after), (line + after) / 2], 1).reshape(-1, line.shape[1])
    return line


def piped(model, points, faces, ring, seed, thick=0.0021):
    """A cord in a cover of cloth along a seam."""
    way = facing(points, faces)[ring]
    line = rounder(np.concatenate([points[ring], way], 1))
    line = line[:, :3] + 0.0012 * line[:, 3:] / np.linalg.norm(line[:, 3:], axis=1)[:, None]
    fine = spaced(line, 0.0008)
    at, triangles = pipe(fine, thick, 14, True)
    out = at - np.repeat(np.concatenate([fine, fine[:1]]), 14, 0)
    along = np.repeat(np.arange(len(fine) + 1) * 0.0008, 14)
    at = at + out * (0.06 * noise(flat(along, 0, seed), 0.005, seed) + 0.03 * noise(np.pad(out, ((0, 0), (0, 0))) + np.pad(along[:, None], ((0, 0), (0, 2))), 0.0025, seed + 1))[:, None]
    model.add(at, triangles, mixed(PIPING, (40, 40, 43), 0.5 + 0.5 * noise(at, 0.01, seed)), 0.78, 0.0, pipe(spaced(line, 0.0125), thick * 1.03, 5, True))


def woven(across, half):
    """The ribs along a strap, from 0 to 1."""
    return 0.5 + 0.5 * np.cos(2 * np.pi * across / 0.0050) * (np.abs(across) < half - 0.0020)


def above(points):
    """What lies on the ground isn't in it."""
    return np.concatenate([points[:, :2], np.maximum(points[:, 2:], 0.0003)], 1)


def lying(points, faces):
    return above(points), faces


def strap(model, places, lean, half, thick, colour, seed, few=0.011):
    """A flat strap through some places. `lean` is how far it is turned around itself at each of them."""
    held = np.concatenate([np.asarray(places, float), np.asarray(lean, float)[:, None]], 1)
    for step, count in ((0.0008, None), (few, 1)):
        line = curve(held, step)
        if count is None:
            u = np.linspace(-1, 1, int(2 * half / 0.0008))
            outline = np.concatenate([np.stack([half * u, thick * (1 - u**8)], 1)[::-1], np.stack([half * u, -thick * (1 - u**8)], 1)[1:-1]])
            at, faces = ribbon(line[:, :3], line[:, 3], outline)
            rows = len(line) + 2
            across = np.tile(outline[:, 0], rows)
            ribs = woven(across, half)
            relief = 0.00034 * ribs + 0.0004 * noise(at, 0.02, seed)
            edge = smooth(0.8, 1.0, np.abs(across) / half)
            fine = at + relief[:, None] * facing(at, faces), faces, mixed(colour, tuple(1.35 * it for it in colour), 0.5 * edge + 0.45 * ribs), 0.80
        else:
            outline = np.array([(half, 0), (0.6 * half, thick), (-0.6 * half, thick), (-half, 0), (0, -thick)])
            model.add(above(fine[0]), *fine[1:], 0.0, lying(*ribbon(line[:, :3], line[:, 3], outline)))


def padded(model, places, lean, seed, half=0.0310, thick=0.0098):
    """The broad soft part of a shoulder strap, with a bound edge."""
    held = np.concatenate([np.asarray(places, float), np.asarray(lean, float)[:, None]], 1)
    cushion = lambda u: 0.0024 + (thick - 0.0024) * smooth(1.0, 0.60, np.abs(u)) * (1 - 0.10 * u * u)
    made = []
    for step, count in ((0.0009, 72), (0.012, 9)):
        line = curve(held, step)
        long = np.linspace(0, 1, len(line))
        # It is narrow where it is sewn on.
        wide = half * (0.62 + 0.38 * smooth(0.0, 0.16, long)) * (1 - 0.42 * smooth(0.90, 1.0, long))
        high = (0.35 + 0.65 * smooth(0.0, 0.10, long)) * (1 - 0.45 * smooth(0.93, 1.0, long))
        u = np.linspace(-1, 1, count)
        top = np.stack([u[::-1], cushion(u[::-1])], 1)
        low = np.stack([u[1:-1], np.full(count - 2, -0.0006)], 1) if step < 0.005 else np.array([(0.0, -0.0006)])
        outline = np.concatenate([top, low])[None] * np.stack([wide, high], 1)[:, None]
        made.append((*ribbon(line[:, :3], line[:, 3], outline), len(line), outline.shape[1], np.concatenate([top, low])[:, 0]))
    at, faces, rows, count, u = made[0]
    across, along = np.tile(u, rows + 2), np.repeat(np.arange(rows + 2) * 0.0009, count)
    off = (1 - np.abs(across)) * half
    relief, thread = stitched(along, off, 0.0068)
    binding = smooth(0.0056, 0.0050, off)
    folds = noise(flat(along, across * 0.012, seed), (0.016, 0.03, 1), seed)
    relief = relief + 0.0009 * folds * smooth(0.004, 0.014, off) + 0.00035 * binding + 0.00012 * noise(at, 0.0018, seed + 1)
    colour = mixed(mixed(PADDING, (43, 43, 47), 0.5 + 0.5 * clouds(at, 0.02, 4, seed + 2)), TAPE, binding)
    colour = mixed(colour, (20, 20, 22), 0.8 * thread)
    model.add(above(at + relief[:, None] * facing(at, faces)), faces, colour, 0.84, 0.0, lying(*made[1][:2]))


def small(model, distance, half, middle, axes, colour, rough, metal=0.0, few=60):
    """A little thing of plastic or metal: how far places are outside of it, in its own axes."""
    half = np.asarray(half)
    at, faces = grown(distance, -half - 0.002, half + 0.002, 0.0005)
    model.add(np.asarray(middle) + at @ np.asarray(axes), faces, mixed(colour, tuple(1.5 * it for it in colour), 0.35 + 0.5 * noise(at, 0.004, 3)), rough, metal, few)


def axes_of(way, up):
    """Three axes: along, to the side and up."""
    way = np.asarray(way, float) / np.linalg.norm(way)
    side = np.cross(up, way)
    side /= np.linalg.norm(side)
    return np.stack([way, side, np.cross(way, side)])


def buckle(model, middle, way):
    """What shortens the strap: a frame with two bars."""
    def frame(x, y, z):
        out = slab(x, y, z, (0, 0, 0), (0.0145, 0.0195, 0.0030), 0, 0, 0.0025)
        holes = np.minimum(slab(x, y, z, (-0.0062, 0, 0), (0.0036, 0.0138, 0.02), 0, 0, 0.001), slab(x, y, z, (0.0056, 0, 0), (0.0036, 0.0138, 0.02), 0, 0, 0.001))
        return np.maximum(out, -holes)

    small(model, frame, (0.0145, 0.0195, 0.003), middle, axes_of(way, [0, 0, 1.0]), PLASTIC, 0.38, 0.0, 150)


def slider(model, tree, middle, way, out, falls):
    """What one pulls a zip with, and a cord with a rubber end that hangs from it."""
    axes = axes_of(way, out)
    body = lambda x, y, z: np.minimum(slab(x, y, z, (0, 0, 0), (0.0062, 0.0046, 0.0024), 0, 0, 0.0018), slab(x, y, z, (-0.0005, 0, 0.0030), (0.0042, 0.0013, 0.0016), 0, 0, 0.001))
    small(model, body, (0.0062, 0.0046, 0.0046), middle + 0.0016 * axes[2], axes, METAL, 0.40, 0.9, 60)
    start = middle + 0.0052 * axes[2]
    line = onto(tree, np.array([start + it * np.asarray(falls) for it in np.linspace(0, 1, 12)]), 0.0022)
    line[0] = start
    line[1] = (start + line[2]) / 2 + 0.001 * axes[2]
    line = curve(line, 0.0008)
    long = np.arange(len(line)) * 0.0008
    last = long[-1]
    thick = 0.0012 + 0.0013 * smooth(last - 0.026, last - 0.0245, long) - 0.0008 * smooth(last - 0.002, last, long)
    at, faces = pipe(line, thick, 14)
    rubber = np.repeat(np.concatenate([long[:1], long, long[-1:]]) > last - 0.025, 14)
    thin = np.unique(np.clip(np.arange(0, len(line) + 9, 9), 0, len(line) - 1))
    model.add(at, faces, np.where(rubber[:, None], PLASTIC, WEBBING), np.where(rubber, 0.45, 0.85), 0.0, pipe(line[thin], thick[thin], 5))


def onto(tree, line, above):
    """The same line, but so far above the cloth."""
    out = []
    for it in line.tolist():
        place, way, _, _ = tree.find_nearest(Vector(it))
        out.append(np.array(place) + np.array(way) * above)
    return np.array(out)


def netted(model, points, pieces, place, side):
    """A pocket of netting at one side of the bag, with an elastic band along its upper edge."""
    fine = spaced(bag(), 0.002)
    held = place["side"]
    _, along = beside(held[:, :2], fine)
    faces = pieces["side"]
    faces = faces[np.ptp(along[faces], axis=1) < 0.05]
    down, across = np.linspace(0.052, 0.188, 27), np.linspace(0.0, 1.0, 19)
    turned = beside(np.stack([np.full(27, side * WIDE / 2), down], 1), fine)[1]
    u, v = np.meshgrid(turned, across, indexing="ij")
    deep = deep_at(down)[:, None]
    pattern = np.stack([along, held[:, 2] * deep_at(held[:, 1])], 1)
    corners, shares = where_on(np.stack([u, 0.006 + v * (deep - 0.012)], -1).reshape(-1, 2), pattern, faces)
    base = (points[corners] * shares[..., None]).sum(1).reshape(27, 19, 3)
    calm = base.copy()
    # The band is taut, it doesn't follow every fold.
    for _ in range(40):
        calm[0, 1:-1] = (calm[0, :-2] + 2 * calm[0, 1:-1] + calm[0, 2:]) / 4
    for _ in range(14):
        calm = soft(calm)
    way = np.cross(np.gradient(calm, axis=1), np.gradient(calm, axis=0))
    way /= np.linalg.norm(way, axis=2)[..., None]
    outside = calm - points[np.unique(faces)].mean(0)
    if (way * outside).sum() < 0:
        way = -way
    over = np.maximum(((base - calm) * way).sum(-1), 0)
    for _ in range(6):
        over = np.maximum(over, soft(over))
    for _ in range(4):
        over = soft(over)
        over[0, 1:-1] = (over[0, :-2] + 2 * over[0, 1:-1] + over[0, 2:]) / 4
    top = np.linspace(0, 1, 27)[:, None]
    bulge = 0.0105 * np.sin(np.pi * across) ** 0.7 * (1 - top) ** 0.8 + 0.0030 * np.sin(np.pi * across) ** 0.5 * np.sin(np.pi * top) ** 0.5
    low = calm + way * (np.maximum(over, 0) * np.sin(np.pi * np.clip(across, 0.02, 0.98)) ** 0.3 + 0.0022 + bulge)[..., None]
    low[:, [0, -1]] = base[:, [0, -1]] + 0.0008 * way[:, [0, -1]]
    low[-1] = base[-1] + 0.0006 * way[-1]
    # The band is turned in.
    rim = np.concatenate([(low[:1] + base[:1]) / 2 - 0.004 * way[:1], low])
    many, wide = 200, 130
    grid = stretched(stretched(rim, many, 0), wide, 1)
    a = np.linspace(-1 / 27, 1, many)[:, None] * 0.140
    b = np.linspace(0, 1, wide)[None] * 0.120
    triangles = net(many, wide)
    flip = (facing(grid.reshape(-1, 3), triangles) * stretched(stretched(np.concatenate([way[:1], way]), many, 0), wide, 1).reshape(-1, 3)).sum() < 0
    triangles = triangles[:, ::-1] if flip else triangles
    p, q = (a + b) / 0.0052, (a - b) / 0.0052
    strand = np.maximum(smooth(0.30, 0.42, np.abs(p % 1 - 0.5)), smooth(0.30, 0.42, np.abs(q % 1 - 0.5)))
    band = smooth(0.0125, 0.0118, a) * np.ones_like(b)
    gathers = noise(flat(b, a * 0.3), (0.0058, 0.03, 1), 71 + side) * smooth(0.034, 0.004, a)
    relief = (0.0011 * gathers + mixed(0.00045 * strand, 0.0007 + 0.0002 * np.sin(2 * np.pi * a / 0.0022), band)).ravel()
    seen = mixed((112, 112, 111), (30, 30, 33), strand)
    colour = mixed(seen, (33, 33, 36), band).reshape(-1, 3)
    at = grid.reshape(-1, 3)
    plain = net(*rim.shape[:2])
    model.add(at + relief[:, None] * facing(at, triangles), triangles, colour, 0.85, 0.0, (rim.reshape(-1, 3), plain[:, ::-1] if flip else plain))


def soft(grid):
    """Every place takes the mean of itself and its neighbours, and the rim stays."""
    out = grid.copy()
    out[1:-1, 1:-1] = (grid[1:-1, 1:-1] * 2 + grid[:-2, 1:-1] + grid[2:, 1:-1] + grid[1:-1, :-2] + grid[1:-1, 2:]) / 6
    return out


def stretched(grid, count, axis):
    """The same net with so many rows or columns, along smooth lines through it."""
    grid = np.moveaxis(grid, axis, 0)
    at = np.linspace(0, len(grid) - 1, count)
    i = np.minimum(at.astype(int), len(grid) - 2)
    f = (at - i).reshape(-1, *[1] * (grid.ndim - 1))
    a, b, c, d = grid[np.maximum(i - 1, 0)], grid[i], grid[i + 1], grid[np.minimum(i + 2, len(grid) - 1)]
    out = 0.5 * (2 * b + (c - a) * f + (2 * a - 5 * b + 4 * c - d) * f**2 + (3 * b - a - 3 * c + d) * f**3)
    return np.moveaxis(out, 0, axis)


# ------------------------------------------------------------------------------------------------ all of it


def built(model, bag_, pocket_):
    points, pieces, place = bag_
    border, count = bag(), len(bag())
    covered = spaced(pocket(), 0.004)
    hidden = lambda at: inside(at, covered) & (beside(at, covered)[0] > 0.014)
    first = np.unique(pieces["side"]).max() + 1 - count
    low = [sewn(model, points, place, pieces, border, deep_at, LESS, ZIP, ZIP_END, 20, hidden=hidden, more=patch)]
    whole = np.concatenate([pieces["side"], pieces["front"]])
    piped(model, points, whole, np.arange(first, first + count), 61)
    piped(model, points, whole, np.arange(count), 62)

    more, own, where = pocket_
    edge, many = pocket(), len(pocket())
    start = np.unique(own["side"]).max() + 1 - many
    low.append(sewn(model, more, where, own, edge, lambda y: np.full(np.shape(y), POCKET_DEEP), POCKET_LESS, POCKET_ZIP, POCKET_ZIP_END, 40))
    piped(model, more, np.concatenate(list(own.values())), np.arange(start, start + many), 63, 0.0018)
    for at, faces in low:
        model.drawn.append(fewer(at, faces, 4 * (3600 if at is low[0][0] else 1500)))
    at, faces, _ = pieces_of(points, place["back"], pieces["back"], 1)
    model.add(at, faces, PADDING, 0.9)

    for side in (1, -1):
        netted(model, points, pieces, place, side)
    straps(model)

    sides = np.concatenate([it[0] for it in low]), np.concatenate([low[0][1], low[1][1] + len(low[0][0])])
    tree = BVHTree.FromPolygons(sides[0].tolist(), sides[1].tolist(), all_triangles=True)
    for (held, where_, faces, deep, share), (x, y), falls in (
        ((points, place["side"], pieces["side"], deep_at, ZIP), (0.085, -0.190), (0.020, -0.012, 0.030)),
        ((points, place["side"], pieces["side"], deep_at, ZIP), (0.055, -0.208), (-0.030, -0.006, 0.028)),
        ((more, where["side"], own["side"], lambda y: np.full(np.shape(y), POCKET_DEEP), POCKET_ZIP), (-0.090, 0.026), (-0.014, 0.030, -0.030)),
    ):
        near = np.argsort(np.hypot(where_[:, 0] - x, where_[:, 1] - y) + 3 * np.abs(where_[:, 2] - share) * 0.1 + 9.0 * ~np.isin(np.arange(len(where_)), faces))[:6]
        middle, out = held[near].mean(0), facing(held, faces)[near].mean(0)
        way = np.cross([0, 0, 1.0], out)
        slider(model, tree, middle, way, out / np.linalg.norm(out), falls)


def straps(model):
    """Both shoulder straps lie on the ground beside the bag, each in its own way, and the loop to hang it up."""
    turn = np.radians
    padded(model, [(0.058, -0.200, 0.0040), (0.100, -0.228, 0.0020), (0.158, -0.224, 0.0010), (0.206, -0.166, 0.0030), (0.223, -0.085, 0.0010), (0.214, -0.005, 0.0010), (0.200, 0.040, 0.0010)],
           turn([0, 3, 6, 12, 5, 0, 0]), 81)
    padded(model, [(-0.054, -0.202, 0.0040), (-0.098, -0.234, 0.0020), (-0.160, -0.243, 0.0010), (-0.222, -0.206, 0.0080), (-0.250, -0.130, 0.0100), (-0.232, -0.055, 0.0040), (-0.198, -0.010, 0.0010)],
           turn([0, -3, -8, -26, -22, -6, 0]), 85)
    strap(model, [(0.202, 0.034, 0.0050), (0.196, 0.060, 0.0060), (0.190, 0.090, 0.0030), (0.178, 0.135, 0.0060), (0.160, 0.176, 0.0110), (0.134, 0.194, 0.0070)], turn([0, 0, 8, 34, 30, 0]), 0.0125, 0.0009, WEBBING, 91)
    strap(model, [(-0.200, -0.016, 0.0050), (-0.190, 0.014, 0.0060), (-0.184, 0.045, 0.0030), (-0.190, 0.090, 0.0070), (-0.196, 0.132, 0.0100), (-0.178, 0.172, 0.0090), (-0.134, 0.194, 0.0070)], turn([0, 0, -10, -40, -36, -20, 0]), 0.0125, 0.0009, WEBBING, 92)
    # What is left over of both hangs out of the buckles.
    strap(model, [(0.197, 0.052, 0.0075), (0.204, 0.074, 0.0040), (0.222, 0.098, 0.0016), (0.243, 0.112, 0.0016), (0.262, 0.112, 0.0016)], turn([0, 4, 6, 0, 0]), 0.0122, 0.0008, WEBBING, 93)
    strap(model, [(-0.193, 0.006, 0.0075), (-0.205, 0.028, 0.0040), (-0.226, 0.046, 0.0016), (-0.240, 0.072, 0.0016), (-0.243, 0.096, 0.0016)], turn([0, -4, -6, 0, 0]), 0.0122, 0.0008, WEBBING, 94)
    buckle(model, (0.198, 0.050, 0.0058), (0.30, -1.0, 0.0))
    buckle(model, (-0.194, 0.002, 0.0058), (-0.35, -1.0, 0.0))
    strap(model, [(-0.030, -0.212, 0.0130), (-0.034, -0.232, 0.0125), (-0.026, -0.256, 0.0110), (0.002, -0.268, 0.0105), (0.030, -0.254, 0.0110), (0.036, -0.231, 0.0125), (0.031, -0.211, 0.0130)], turn([80, 76, 66, 60, 66, 76, 80]), 0.0098, 0.0011, WEBBING, 95, 0.007)


def main():
    out = begin()
    rest, now, pieces, place = dropped(**BAG_FALLS)
    flat_pocket = filled_pocket(place, now, pieces, **POCKET_FALLS)
    model = Fine()
    built(model, (now, pieces, place), flat_pocket)
    model.save(out)


# How the cloth falls.
BAG_FALLS = {"frames": 50, "bend": (20, 150)}
POCKET_FALLS = {"frames": 40, "bend": (20, 150)}


if __name__ == "__main__":
    main()
