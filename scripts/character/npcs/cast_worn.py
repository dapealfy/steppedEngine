"""Makes what two people of the story wear out of clothes that people in the streets have: for the foreman
on the pier an undershirt with a towel around his neck, and shorts with rubber boots, and for the worn-out
DJ a linen shirt that he has slept in.

    python cast_worn.py CACHE OUT m-undershirt m-dock-shorts m-linen-worn

reads `OUT/m-tank-top.part`, `OUT/m-cargo-shorts.part`, `OUT/m-linen-shirt.part` and `OUT/m-chinos.part` with
their pictures, which clothes.py has cut, and writes `OUT/NAME.part`, `OUT/NAME-colour.png`, whose alpha says how open each place is, and
`OUT/NAME-bumps.png`, as cast_cloth.py does for other clothes of the story.

Lengths are in metres, in the frame of the shared body: y up, z ahead, x to the left of the person.
"""

import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np
from scipy import ndimage
from scipy.spatial import ConvexHull, cKDTree

import surface as F
from basis import Basis, bones_of
from cast_cloth import Part
from cast_paint import noise, openness, read_picture
from match import NAMES, normals_of, smooth

SIZE = (2048, 1024)
# How heavy both of them are, as mix.rs has it.
FOREMAN, DJ = 0.8, -0.1
FLIP = np.array([-1.0, 1.0, 1.0])


def unit(it):
    return it / np.maximum(np.linalg.norm(it, axis=-1, keepdims=True), 1e-12)


def linear(red, green, blue):
    return F.linear(np.array([red, green, blue], np.float32)).astype(float)


class Ground:
    """What cloth lies on: how far places are above some surfaces, and which way those face."""

    def __init__(self, surfaces, apart=0.0035):
        points, normals = [], []
        for places, faces in surfaces:
            corners, sides = places[faces], normals_of(places, faces)[faces]
            # As many points on each face as it is large.
            parts = np.clip(2 ** np.ceil(np.log2(np.maximum(np.sqrt(F.areas(places, faces)) / apart, 1.0))), 1, 16)
            for cuts in (1, 2, 4, 8, 16):
                own = parts == cuts
                if not own.any():
                    continue
                steps = (np.arange(cuts) + 1.0 / 3.0) / cuts
                a, b = (it.ravel() for it in np.meshgrid(steps, steps))
                inside = np.stack([1.0 - a - b, a, b], 1)[a + b < 1.0]
                points.append(np.einsum("kc,fcx->fkx", inside, corners[own]).reshape(-1, 3))
                normals.append(np.einsum("kc,fcx->fkx", inside, sides[own]).reshape(-1, 3))
        self.points, self.normals = np.concatenate(points), unit(np.concatenate(normals))
        self.tree = cKDTree(self.points)

    def __call__(self, places, count=8):
        far, near = self.tree.query(places, k=count, workers=4)
        much = 1.0 / (far**2 + 0.002**2)
        much /= much.sum(1, keepdims=True)
        out = unit(np.einsum("nk,nkx->nx", much, self.normals[near]))
        off = places[:, None] - self.points[near]
        return np.einsum("nk,nkx,nkx->n", much, off, self.normals[near]), out, far[:, 0]


def curve(points, count):
    """A smooth line through some points, with places equally far from each other."""
    from scipy.interpolate import CubicSpline

    points = np.asarray(points, float)
    at = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    fine = CubicSpline(at, points)(np.linspace(0.0, at[-1], 2000))
    long = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(fine, axis=0), axis=1))])
    return np.stack([np.interp(np.linspace(0.0, long[-1], count), long, fine[:, it]) for it in range(points.shape[1])], 1), long[-1]


# ---------------------------------------------------------------------------------------------
# The towel


def hung(ground, long=0.86, wide=0.125, cell=0.0080, lower=0.035, thick=0.0065, rounds=900, seed=4):
    """A towel, folded once along its length, that lies around a neck and hangs down in front: where its
    places go under their own weight, in rows along it."""
    rows, columns = int(round(long / cell)) + 1, int(round(wide / cell)) + 1
    luck = np.random.default_rng(seed)
    # It begins a little above the shoulders, like a scarf that somebody lays there.
    line = np.array([[0.112, 1.02, 0.215], [0.108, 1.20, 0.200], [0.108, 1.36, 0.165], [0.108, 1.475, 0.085], [0.104, 1.525, 0.000], [0.066, 1.545, -0.075], [0.0, 1.550, -0.105]])
    line = np.concatenate([line, line[-2::-1] * FLIP])
    middle, whole = curve(line, 1201)
    at = (np.arange(rows) - 0.5 * (rows - 1)) * cell
    along = np.linspace(-0.5 * whole, 0.5 * whole, 1201)
    of = lambda it: np.stack([np.interp(at + lower, along, it[:, k]) for k in range(3)], 1)
    # Its inner edge lies at the neck, its outer one on the shoulders.
    across = np.array([[1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, -0.05, 0.05], [0.95, -0.30, 0.0], [0.80, -0.60, -0.05], [0.45, -0.85, -0.25], [0.0, -0.95, -0.30]])
    across = np.concatenate([across, across[-2::-1] * FLIP])
    share = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    ways = unit(np.stack([np.interp((along + 0.5 * whole) / whole, share / share[-1], across[:, k]) for k in range(3)], 1))
    aside = (np.arange(columns) - 0.5 * (columns - 1)) * cell
    places = of(middle)[:, None] + aside[None, :, None] * unit(of(ways))[:, None]
    places = places + luck.normal(0.0, 0.0015, places.shape)
    number = np.arange(rows * columns).reshape(rows, columns)
    # What holds its places together: threads both ways, across, and stiffness against bending.
    groups = []

    def tie(a, b, rest, strong):
        a, b = a.ravel(), b.ravel()
        if len(a):
            groups.append((a, b, rest, strong))

    for first in (0, 1):
        tie(number[first:-1:2], number[first + 1 :: 2], cell, 1.0)
        tie(number[:, first:-1:2], number[:, first + 1 :: 2], cell, 1.0)
        tie(number[first:-1:2, :-1], number[first + 1 :: 2, 1:], 2**0.5 * cell, 0.35)
        tie(number[first:-1:2, 1:], number[first + 1 :: 2, :-1], 2**0.5 * cell, 0.35)
    for first in range(4):
        chosen = np.arange(first, rows - 2, 4), np.arange(first, columns - 2, 4)
        tie(number[chosen[0]], number[chosen[0] + 2], 2.0 * cell, 0.16)
        tie(number[:, chosen[1]], number[:, chosen[1] + 2], 2.0 * cell, 0.10)
    # Diagonals that share a corner must not move it at once.
    parted = []
    for a, b, rest, strong in groups:
        left = np.arange(len(a))
        while len(left):
            ends = np.concatenate([a[left], b[left]])
            _, first = np.unique(ends, return_index=True)
            only = np.zeros(len(ends), bool)
            only[first] = True
            good = only[: len(left)] & only[len(left) :]
            parted.append((a[left[good]], b[left[good]], rest, strong))
            left = left[~good]
    now = places.reshape(-1, 3)
    fast, step = np.zeros_like(now), 0.008
    least = 0.5 * thick + 0.0015
    for turn in range(rounds):
        fast[:, 1] -= 9.81 * step
        fast *= 0.985 if turn < 0.6 * rounds else 0.95
        was, now = now, now + fast * step
        for it in range(10):
            for a, b, rest, strong in parted:
                way = now[b] - now[a]
                far = np.linalg.norm(way, axis=1)
                push = (0.5 * strong * (far - rest) / np.maximum(far, 1e-9))[:, None] * way
                now[a] += push
                now[b] -= push
            if it % 5 == 4:
                high, out, far = ground(now)
                deep = np.maximum(least - high, 0.0) * (far < 0.06)
                now += deep[:, None] * out
                # It does not slide where it lies on something.
                slide = now - was
                slide -= np.einsum("ij,ij->i", slide, out)[:, None] * out
                hold = np.minimum(1.0, 0.75 * deep / np.maximum(np.linalg.norm(slide, axis=1), 1e-9)) * (deep > 0.0)
                now -= hold[:, None] * slide
        fast = (now - was) / step
        speed = np.linalg.norm(fast, axis=1)
        fast *= np.minimum(1.0, 1.5 / np.maximum(speed, 1e-9))[:, None]
    print(f"  the towel: {rows} x {columns} places, still moves by {1000.0 * speed.mean():.1f} mm in a second")
    return now.reshape(rows, columns, 3), at, aside


def shell(net, thick):
    """Both sides of a folded towel, with round edges. Returns places, how far each is along and across
    it from 0 to 1, whether it is its outer side, and the triangles."""
    rows, columns = net.shape[:2]
    index = np.arange(rows * columns).reshape(rows, columns)
    a, b, c, d = index[:-1, :-1].ravel(), index[1:, :-1].ravel(), index[1:, 1:].ravel(), index[:-1, 1:].ravel()
    faces = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
    flat = net.reshape(-1, 3)
    out = normals_of(flat, faces)
    s, t = np.meshgrid(np.linspace(0.0, 1.0, rows), np.linspace(0.0, 1.0, columns), indexing="ij")
    # Thinner at all of its edges, where it is round.
    edge = np.minimum(np.minimum(t, 1.0 - t) * (columns - 1), np.minimum(s, 1.0 - s) * (rows - 1))
    half = 0.5 * thick * np.interp(edge, [0.0, 1.0, 2.0], [0.55, 0.93, 1.0]).reshape(-1, 1)
    places = np.concatenate([flat + half * out, flat - half * out])
    count = len(flat)
    rim = np.concatenate([index[0, :-1], index[:-1, -1], index[-1, :0:-1], index[:0:-1, 0]])
    after = np.roll(rim, -1)
    faces = np.concatenate([faces, faces[:, ::-1] + count, np.stack([rim, rim + count, after], 1), np.stack([after, rim + count, after + count], 1)])
    # All the way around, triangles look outwards.
    return places, np.tile(np.stack([s.ravel(), t.ravel()], 1), (2, 1)), np.arange(2 * count) < count, faces


# ---------------------------------------------------------------------------------------------
# Rubber boots


class Boot:
    """The left one of two rubber boots, as rings around the leg and then around the foot: they turn around
    a line above the instep. The first ones are the lining, then comes the edge above."""

    TOP = 0.372
    AROUND = 44

    def __init__(self, basis, body, skin):
        """`skin` are many places on the body, among which are those of the left leg."""
        self.basis = basis
        leg = skin[(skin[:, 0] > 0.02) & (skin[:, 1] < self.TOP + 0.03)]
        shin = leg[np.abs(leg[:, 1] - 0.15) < 0.01]
        self.high, self.ahead = 0.150, shin[:, 2].max() + 0.034
        tip = leg[leg[:, 1] < 0.05][:, 2].max()
        self.tip = tip + 0.017
        # Each ring: where it lies along the boot, a place and a way that its middle has, and its shape.
        rings = []
        for y in np.linspace(self.TOP, self.high, 15)[:-1]:
            near = leg[np.abs(leg[:, 1] - y) < 0.006]
            clear = np.interp(y, [0.15, 0.24, self.TOP], [0.016, 0.0165, 0.0140])
            rings.append((np.array([0.0, y, self.ahead]), np.array([0.0, 0.0, -1.0]), near[:, 0], self.ahead - near[:, 2], clear, 0.0))
        off = leg - [0.0, self.high, self.ahead]
        far, turn = np.hypot(off[:, 1], off[:, 2]), np.degrees(np.arctan2(-off[:, 1], -off[:, 2]))
        for angle in np.linspace(0.0, 90.0, 12)[:-1]:
            near = (np.abs(turn - angle) < 3.0) & (far < 0.26)
            way = np.array([0.0, -np.sin(np.radians(angle)), -np.cos(np.radians(angle))])
            rings.append((np.array([0.0, self.high, self.ahead]), way, leg[near, 0], far[near], np.interp(angle, [0.0, 25.0, 65.0, 90.0], [0.016, 0.0145, 0.0120, 0.0075]), angle))
        for z in np.linspace(self.ahead, tip - 0.012, 12):
            near = leg[(np.abs(leg[:, 2] - z) < 0.006) & (leg[:, 1] < self.high)]
            rings.append((np.array([0.0, self.high, z]), np.array([0.0, -1.0, 0.0]), near[:, 0], self.high - near[:, 1], 0.0075, 90.0))
        angles = np.linspace(0.0, 2.0 * np.pi, self.AROUND + 1)
        shapes = []
        for begin, way, x, deep, clear, angle in rings:
            flat = np.stack([x, deep], 1)
            if angle >= 90.0:
                # A boot is higher above the toes than they are.
                z = begin[2]
                least = np.interp(z, [self.ahead, self.ahead + 0.03, tip], [0.080, 0.066, 0.047])
                middle = 0.5 * (x.min() + x.max())
                flat = np.concatenate([flat, [[middle + it, self.high - least] for it in (-0.016, 0.0, 0.016)]])
            hull = flat[ConvexHull(flat).vertices]
            middle = 0.5 * (hull.min(0) + hull.max(0))
            # The support of it in each direction, which is smooth and never inside of the leg.
            ways = np.stack([np.cos(angles), np.sin(angles)], 1)
            reach = ((hull - middle) @ ways.T).max(0) + clear
            shapes.append((middle, reach))
        middles, reaches = np.array([it[0] for it in shapes]), np.array([it[1] for it in shapes])
        for _ in range(3):
            for it in (middles, reaches):
                it[1:-1] += 0.5 * (0.5 * (it[:-2] + it[2:]) - it[1:-1])
        # A leg is no tube, but a boot is one on the whole.
        count = self.AROUND
        evenly = lambda it, wide: ndimage.gaussian_filter1d(it[:, :-1], wide, axis=1, mode="wrap")
        reaches = np.concatenate([evenly(reaches, 1.3), evenly(reaches, 1.3)[:, :1]], 1)
        # From the support back to the curve that has it.
        bend = 0.5 * (np.roll(reaches[:, :-1], -1, 1) - np.roll(reaches[:, :-1], 1, 1)) / (2.0 * np.pi / count)
        bend = np.concatenate([bend, bend[:, :1]], 1)
        places = []
        for (begin, way, *_), middle, reach, slope in zip(rings, middles, reaches, bend):
            x = middle[0] + reach * np.cos(angles) - slope * np.sin(angles)
            deep = middle[1] + reach * np.sin(angles) + slope * np.cos(angles)
            places.append(begin + np.column_stack([x, np.zeros_like(x), np.zeros_like(x)]) + deep[:, None] * way)
        # Towards the toe it gets as round as a loaf, and closes like one.
        round_ = lambda it: np.sign(it) * np.abs(it) ** 0.78
        for it in range(len(places) - 7, len(places)):
            own = places[it]
            low, high = own.min(0), own.max(0)
            half = 0.5 * (high - low)
            loaf = 0.5 * (low + high) + np.column_stack([half[0] * round_(np.cos(angles)), -half[1] * round_(np.sin(angles)), np.zeros_like(angles)])
            places[it] = own + smooth(len(places) - 8, len(places) - 2, it) * (loaf - own)
        last = places[-1]
        middle = np.array([0.5 * (last[:, 0].min() + last[:, 0].max()), 0.018, last[0, 2]])
        long = self.tip - middle[2]
        for turn in np.radians([15, 30, 44, 57, 69, 79, 86, 90]):
            much = max(np.cos(turn), 0.0)
            places.append(middle + (last - middle) * np.array([much**0.70, much**0.80, 0.0]) + [0.0, 0.0, long * np.sin(turn)])
        places = np.array(places)
        places[..., 1] = np.maximum(places[..., 1], -0.002)
        # What stands in the sole is a little narrower than that.
        core = np.array([0.5 * (last[:, 0].min() + last[:, 0].max()), 0.0, tip - 0.045])
        front = smooth(tip - 0.050, tip - 0.020, places[..., 2]) * smooth(0.027, 0.019, places[..., 1])
        places += (0.13 * front)[..., None] * (core - places) * [1.0, 0.0, 1.0]
        # Above, rubber is doubled to a band, and inside there is a lining that goes down.
        upper, center = places[0].copy(), places[0].mean(0)
        out = unit((upper - center) * [1.0, 0.0, 1.0])
        lining = [places[4] - 0.0045 * out, places[2] - 0.0045 * out, upper - 0.0040 * out - [0.0, 0.003, 0.0], upper - 0.0012 * out + [0.0, 0.0012, 0.0], upper + 0.0018 * out + [0.0, 0.0004, 0.0], upper + 0.0028 * out - [0.0, 0.0030, 0.0]]
        band = [upper + 0.0028 * out - [0.0, 0.0130, 0.0], upper + 0.0010 * out - [0.0, 0.0150, 0.0]]
        self.inner = 3
        places = np.concatenate([lining, band, places[1:]])
        self.places = places
        rows, columns = places.shape[:2]
        index = np.arange(rows * columns).reshape(rows, columns)
        a, b, c, d = index[:-1, :-1].ravel(), index[1:, :-1].ravel(), index[1:, 1:].ravel(), index[:-1, 1:].ravel()
        self.faces = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])
        steps = np.linalg.norm(np.diff(places, axis=0), axis=2).mean(1)
        self.along = np.concatenate([[0.0], np.cumsum(steps)])
        self.around = angles / (2.0 * np.pi)

    def sole(self):
        """Its outline goes around the foot, a little further out than the boot. It has a heel."""
        low = self.places.reshape(-1, 3)
        low = low[(low[:, 1] < 0.040) & (low[:, 2] < self.tip)]
        begin, end = low[:, 2].min(), low[:, 2].max()
        count = 26
        z = begin + (end - begin) * 0.5 * (1.0 - np.cos(np.pi * np.arange(count + 1) / count))
        left, right = np.empty(count + 1), np.empty(count + 1)
        for it, at in enumerate(z):
            near = low[np.abs(low[:, 2] - at) < 0.010]
            left[it], right[it] = near[:, 0].max(), near[:, 0].min()
        middle = 0.5 * (left + right)
        # Round at both ends.
        ends = np.clip(np.minimum((z - begin) / 0.036, (end - z) / 0.036), 0.0, 1.0)
        half = 0.5 * (left - right) * np.sqrt(np.clip(1.0 - (1.0 - ends) ** 2, 0.0, 1.0))
        half = ndimage.gaussian_filter1d(half, 0.8) * (ends > 0.0)
        line = np.concatenate([np.stack([middle + half, z], 1), np.stack([middle - half, z], 1)[-2:0:-1]])
        # Outwards by some millimetres.
        ahead = np.roll(line, -1, 0) - np.roll(line, 1, 0)
        out = unit(np.stack([ahead[:, 1], -ahead[:, 0]], 1))
        line = line + 0.0058 * out
        arch = smooth(-0.022, -0.016, line[:, 1]) * smooth(0.034, 0.022, line[:, 1])
        low = -0.004 + 0.011 * arch
        rows = []
        for off, up in ((-0.012, 0.0215), (-0.0010, 0.0215), (0.0, 0.0195), (0.0, None), (-0.0015, -1.0)):
            y = low + 0.0015 if up is None else low if up == -1.0 else np.full(len(line), up)
            rows.append(np.stack([line[:, 0] + off * out[:, 0], y, line[:, 1] + off * out[:, 1]], 1))
        rows.append(np.stack([0.4 * rows[-1][:, 0] + 0.6 * rows[-1][:, 0].mean(), low, 0.985 * rows[-1][:, 2]], 1))
        places = np.array(rows)
        places = np.concatenate([places, places[:, :1]], 1)
        index = np.arange(places.shape[0] * places.shape[1]).reshape(places.shape[:2])
        a, b, c, d = index[:-1, :-1].ravel(), index[1:, :-1].ravel(), index[1:, 1:].ravel(), index[:-1, 1:].ravel()
        faces = np.concatenate([np.stack([a, c, b], 1), np.stack([a, d, c], 1)])
        long = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(places[2], axis=0), axis=1))])
        return places, faces, long / long[-1]

    def weights(self, places):
        """Below the knee it goes along with the shin, and around the foot with that and its toes."""
        joints = self.basis.joints
        shin, foot, toes = (NAMES.index("Left" + it) for it in ("Leg", "Foot", "ToeBase"))
        ahead = joints[toes] - joints[foot]
        ahead = ahead * [1, 0, 1] / np.linalg.norm(ahead[[0, 2]])
        off = places - [0.0, self.high, self.ahead]
        turn = np.degrees(np.arctan2(np.maximum(-off[:, 1], 0.0), np.maximum(-off[:, 2], 1e-6)))
        low = smooth(8.0, 52.0, turn) * (off[:, 1] < 0.0)
        share = smooth(-0.026, 0.026, (places - joints[toes]) @ ahead)
        result = np.zeros((len(places), len(NAMES)))
        result[:, shin], result[:, foot], result[:, toes] = 1.0 - low, low * (1.0 - share), low * share
        return result


# ---------------------------------------------------------------------------------------------
# Garments and their pictures


class Garment:
    """Clothes that are put together from pieces, on their way into the game."""

    def __init__(self, cache, out, name, like, cut, build, high=1.0):
        """`like` is the garment that it begins with, whose picture gets the upper `high` of the new one."""
        self.name, self.out, self.build = name, out, build
        self.part = Part(os.path.join(out, f"{like}.part"))
        self.basis = Basis(cache, self.part.header["sex"])
        self.body = self.basis.places + build * self.basis.heavier
        lists, header = self.part.lists, self.part.header
        header.update(name=name, size=list(SIZE), shines=0.0, fabric=[0.0, 0.0, 0.0], dyed=0.0, cut=cut)
        worn = lists["places"] + build * lists["heavier"].astype(float)
        # What only the story wears has a picture of its colours and one of its folds.
        pictures = [os.path.join(out, f"{like}{it}.png") for it in ("-colour", "")]
        self.old = read_picture(next(it for it in pictures if os.path.exists(it)))
        weights = np.stack([np.where(lists["bones"] == bone, lists["weights"], 0.0).sum(1) for bone in range(len(NAMES))], 1)
        self.places, self.normals, self.uv, self.weights = [worn], [lists["normals"].astype(float)], [lists["uv"] * [1.0, high]], [weights]
        self.heavier, self.off, self.wet = [lists["heavier"].astype(float)], [lists["off"].astype(float)], [np.zeros(len(worn))]
        self.faces, self.kinds, self.high = [lists["corners"].astype(int)], [np.zeros(len(lists["corners"]), int)], lists["high"].astype(float)
        self.shown = [np.ones(len(lists["corners"]), bool)]
        self.hue, self.first = high, len(worn)

    def hemmed(self, rounds=16):
        """Evens the edges of the garment that it began with, which had been cut from a model corner by corner."""
        places, faces = self.places[0], self.faces[0]
        own, first = F.welded(places, 1e-6)
        ends = np.concatenate([own[faces[:, [it, (it + 1) % 3]]] for it in range(3)])
        ends, count = np.unique(np.sort(ends[ends[:, 0] != ends[:, 1]], 1), axis=0, return_counts=True)
        ends = ends[count == 1]
        a, b = np.concatenate([ends[:, 0], ends[:, 1]]), np.concatenate([ends[:, 1], ends[:, 0]])
        many = np.bincount(a, minlength=len(first))
        rim = many == 2
        now = places[first].copy()
        for turn in range(2 * rounds):
            around = np.stack([np.bincount(a, now[b, it], len(first)) for it in range(3)], 1) / np.maximum(many, 1)[:, None]
            now[rim] += (0.5 if turn % 2 == 0 else -0.52) * (around - now)[rim]
        self.places[0] = now[own]

    def add(self, places, uv, weights, faces, kind, wet=0.0, normals=None, shown=None):
        """Another piece, whose corners are heavier as the skin below them is. Its picture shows only those of
        its faces that are `shown`: the others have the same places in it."""
        skin = Ground([(self.body, self.basis.triangles)], 0.004)
        near = cKDTree(self.body).query(places, k=4)
        much = 1.0 / (near[0] + 0.004) ** 2
        much /= much.sum(1, keepdims=True)
        self.heavier.append(np.einsum("nk,nkx->nx", much, self.basis.heavier[near[1]]))
        self.off.append(np.clip(skin(places)[0], 0.0, 0.06))
        self.faces.append(faces + sum(len(it) for it in self.places))
        self.places.append(places)
        self.normals.append(normals_of(places, faces) if normals is None else normals)
        self.uv.append(uv)
        self.weights.append(weights)
        self.wet.append(np.full(len(places), wet))
        self.kinds.append(np.full(len(faces), kind))
        self.shown.append(np.ones(len(faces), bool) if shown is None else shown)

    def laid(self):
        """Works out what each pixel of its pictures shows."""
        for name in ("places", "normals", "uv", "weights", "heavier", "off", "wet", "faces", "kinds", "shown"):
            setattr(self, name, np.concatenate(getattr(self, name)))
        tri, flat = self.places[self.faces], self.uv[self.faces]
        face, share = F.drawn(flat[self.shown], SIZE)
        self.known = face >= 0
        self.own, s = np.flatnonzero(self.shown)[face[self.known]], share[self.known]
        self.much = np.concatenate([1.0 - s.sum(1, keepdims=True), s], 1)
        self.at, self.side = self.on(self.places), unit(self.on(self.normals))
        self.kind = self.kinds[self.own]
        self.rows, self.columns = np.nonzero(self.known)
        # How many metres it is from one pixel to the next, to the right and down.
        e1, e2 = tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]
        d1, d2 = (flat[:, 1] - flat[:, 0]) * SIZE, (flat[:, 2] - flat[:, 0]) * SIZE
        whole = d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0]
        whole = np.where(np.abs(whole) < 1e-9, 1e-9, whole)[:, None]
        self.right = np.clip(np.linalg.norm((e1 * d2[:, 1:] - e2 * d1[:, 1:]) / whole, axis=1), 1e-4, 0.02)[self.own]
        self.down = np.clip(np.linalg.norm((e2 * d1[:, :1] - e1 * d2[:, :1]) / whole, axis=1), 1e-4, 0.02)[self.own]
        self.light, self.lies = np.zeros((len(self.at), 3)), np.zeros(len(self.at))

    def on(self, values):
        return np.einsum("nk,nk...->n...", self.much, values[self.faces[self.own]])

    def from_old(self, wide=0.0):
        """What the garment that it began with shows there, as light, and how much of that could be dyed."""
        picture = np.concatenate([F.linear(self.old[..., :3]), self.old[..., 3:] / 255.0], 2).astype(float)
        if wide:
            picture = ndimage.gaussian_filter(picture, [wide, wide, 0], mode="nearest")
        uv = self.on(self.uv) / [1.0, self.hue]
        spot = [uv[:, 1] * picture.shape[0] - 0.5, uv[:, 0] * picture.shape[1] - 0.5]
        return np.stack([ndimage.map_coordinates(picture[..., it], spot, order=1, mode="nearest") for it in range(4)], 1)

    def noise(self, size, seed, stretch=(1.0, 1.0, 1.0)):
        """From -1 to 1, with spots of about that size in metres."""
        return 2.0 * noise(self.at * stretch / size + 100.0, seed) - 1.0

    def cloudy(self, size, seed, stretch=(1.0, 1.0, 1.0)):
        return (self.noise(size, seed, stretch) + 0.5 * self.noise(0.5 * size, seed + 1, stretch) + 0.25 * self.noise(0.25 * size, seed + 2, stretch)) / 1.3

    def stained(self, much, light):
        self.light += np.clip(much, 0.0, 1.0)[:, None] * (np.asarray(light, float) - self.light)

    def shades(self, step=2, reach=0.55, middle=None, least=0.0):
        """How open each place is, among all that he is made of."""
        things = np.concatenate([self.places, self.body])
        faces = np.concatenate([self.faces, self.basis.triangles + len(self.places)])
        some = (self.rows % step == 0) & (self.columns % step == 0)
        middle = 0.5 * (self.places.min(0) + self.places.max(0)) if middle is None else middle
        seen = openness(self.at[some], self.side[some], things, faces, middle, reach, size=420, ways=72, start=0.0025)
        picture, there = np.zeros((SIZE[1] // step, SIZE[0] // step, 1)), np.zeros((SIZE[1] // step, SIZE[0] // step), bool)
        picture[self.rows[some] // step, self.columns[some] // step, 0], there[self.rows[some] // step, self.columns[some] // step] = seen, True
        picture = F.filled(picture, there)[..., 0]
        return np.clip(ndimage.map_coordinates(picture, [self.rows / step, self.columns / step], order=1, mode="nearest"), least, 1.0)

    def save(self, shade):
        """`lies` is how far each pixel stands out, in metres: its slope is what the picture of bumps holds."""
        plane = np.zeros((*self.known.shape, 1))
        plane[self.known, 0] = self.lies
        plane = F.filled(plane, self.known)[..., 0]
        down, right = np.gradient(plane)
        slope = np.stack([right[self.known] / self.right, down[self.known] / self.down], 1)
        relief, colours = np.zeros((*self.known.shape, 2)), np.zeros((*self.known.shape, 4))
        relief[self.known] = slope / np.sqrt(1.0 + (slope**2).sum(1, keepdims=True))
        colours[self.known] = np.column_stack([np.clip(self.light, 0.0, 1.0), shade])
        colours, relief = F.filled(colours, self.known), F.filled(relief, self.known)
        F.save(os.path.join(self.out, f"{self.name}-colour.png"), np.concatenate([F.shown(colours[..., :3]), 255.0 * colours[..., 3:]], 2))
        F.save(os.path.join(self.out, f"{self.name}-bumps.png"), np.concatenate([127.5 + 127.5 * np.clip(relief, -1.0, 1.0), np.zeros((*self.known.shape, 1))], 2))
        bones, weights = F.four(self.weights)
        lists = dict(
            places=(self.places - self.build * self.heavier).astype("<f4"), normals=self.normals.astype("<f4"), uv=self.uv.astype("<f4"), bones=bones, weights=weights,
            openness=np.ones(len(self.places), "<f4"), heavier=self.heavier.astype("<f4"), corners=self.faces.astype("<u4"), off=self.off.astype("<f4"), wet=self.wet.astype("<f4"),
            high=self.high.astype("<f4"),
        )
        F.write(os.path.join(self.out, f"{self.name}.part"), self.part.header, lists)
        print(f"{self.name}: {len(self.faces)} triangles, {len(self.places)} corners, {100.0 * self.known.mean():.0f} % of its picture used", flush=True)


def undershirt(cache, out):
    """An undershirt that was white once, and the towel that he wipes his face with."""
    it = Garment(cache, out, "m-undershirt", "m-tank-top", "top", FOREMAN, 0.84)
    basis, body = it.basis, it.body
    it.hemmed()
    worn, faces = it.places[0], it.faces[0]
    ground = Ground([(body, basis.triangles[body[basis.triangles][:, :, 1].min(1) > 1.0]), (worn, faces[worn[faces][:, :, 1].min(1) > 0.95])])
    net, _, _ = hung(ground, long=0.98, wide=0.120, lower=0.030, rounds=500)
    places, spots, outer, tris = shell(net, 0.0065)
    _, out_, _ = ground(places[outer])
    if np.einsum("ij,ij->i", normals_of(places, tris)[outer], out_).mean() < 0.0:
        tris = tris[:, ::-1]
    # Both sides have the same picture, but not quite: something as thin as its edge needs a width there.
    s = 0.5 + (spots[:, 0] - 0.5) * np.where(outer, 0.990, 0.982)
    t = 0.5 + (spots[:, 1] - 0.5) * np.where(outer, 0.95, 0.88)
    # It goes along with the shirt below it, which would come through when he lifts an arm.
    far, near = cKDTree(worn).query(places, k=5)
    much = 1.0 / (far + 0.004) ** 2
    weights = np.einsum("nk,nkb->nb", much / much.sum(1, keepdims=True), it.weights[0][near])
    weights[:, bones_of("Hand", "Fingers", "Tips", "Head", "Neck")] = 0.0
    # Where an arm moves it most it lies a little looser.
    _, out_, _ = ground(places)
    places = places + (0.0045 * smooth(0.02, 0.25, weights[:, bones_of("Arm")].sum(1)))[:, None] * out_
    weights /= weights.sum(1, keepdims=True)
    it.add(places, np.stack([s, 0.850 + 0.146 * t], 1), weights, tris, 1, shown=outer[tris].all(1))
    it.laid()
    old, cloth, towel = it.from_old(), it.kind == 0, it.kind == 1
    x, y, z = it.at.T
    # The shirt: thin cotton with fine ribs, bound at its edges.
    bound = np.zeros(it.known.shape)
    bound[it.known] = cloth * smooth(0.05, 0.25, (old[:, 2] - old[:, 0]) / np.maximum(old[:, 2], 1e-3))
    bound = ndimage.gaussian_filter(bound, 1.0)[it.known]
    white = linear(212, 205, 190)
    it.light[cloth] = white
    it.light *= (1.0 + 0.035 * it.cloudy(0.020, 11))[:, None]
    # Where it is wet it lets skin through, and where it dries again salt and dirt stay.
    front, back = z > 0.0, z <= 0.0
    wet = np.exp(-((x / 0.075) ** 2) - ((y - 1.33) / 0.13) ** 2) * front + np.exp(-((x / 0.070) ** 2) - ((y - 1.28) / 0.17) ** 2) * back
    wet = np.maximum(wet, np.exp(-(((np.abs(x) - 0.215) / 0.045) ** 2) - ((y - 1.27) / 0.075) ** 2))
    wet = wet + 0.34 * it.cloudy(0.06, 21)
    it.stained(0.50 * smooth(0.36, 0.72, wet) * cloth, linear(178, 156, 128))
    it.stained(0.12 * smooth(0.05, 0.0, np.abs(wet - 0.38)) * smooth(-0.3, 0.4, it.cloudy(0.05, 25)) * cloth, linear(150, 128, 92))
    grime = smooth(0.10, 0.75, it.cloudy(0.11, 31, (1.0, 0.6, 1.0)) + 0.55 * smooth(1.10, 0.92, y) * front - 0.1)
    it.stained(0.42 * grime * cloth, linear(118, 100, 78))
    smears = smooth(0.42, 0.75, it.cloudy(0.045, 41, (0.35, 1.0, 1.0))) * smooth(1.20, 1.05, y) * smooth(0.18, 0.12, np.abs(x)) * front
    it.stained(0.55 * smears * cloth, linear(74, 62, 50))
    it.light *= (1.0 - 0.12 * bound * cloth)[:, None]
    aside = np.where(np.abs(it.side[:, 0]) > 0.72, z, x)
    ribs = 0.00010 * np.sin(2.0 * np.pi * aside / 0.0042) * (1.0 - bound)
    creases = 0.0011 * it.cloudy(0.055, 51, (1.0, 0.45, 1.0)) + 0.0006 * it.cloudy(0.022, 61, (1.0, 0.7, 1.0))
    it.lies += np.where(cloth, ribs + creases + 0.0010 * bound, 0.0)
    # The towel: loops, two woven stripes at each of its ends, and a hem.
    uv = it.on(it.uv)
    s, t = uv[:, 0], (uv[:, 1] - 0.850) / 0.146
    end = np.minimum(s, 1.0 - s) * 0.98
    faded = 0.5 + 0.5 * it.cloudy(0.09, 71)
    blue = linear(96, 128, 150)[None] * (1.0 - 0.30 * faded[:, None]) + linear(150, 160, 160)[None] * (0.30 * faded[:, None])
    it.light[towel] = blue[towel]
    woven = lambda a, b: smooth(a - 0.0008, a + 0.0008, end) * smooth(b + 0.0008, b - 0.0008, end)
    stripes = np.maximum(woven(0.066, 0.084), woven(0.092, 0.099)) * towel
    it.stained(0.88 * stripes, linear(204, 198, 180))
    hem = smooth(0.012, 0.010, end) * towel
    it.stained(0.35 * hem, linear(186, 186, 176))
    loops = it.noise(0.0024, 81) + 0.6 * it.noise(0.0013, 82)
    it.light *= np.where(towel, np.exp(0.10 * loops * (1.0 - stripes) * (1.0 - hem)), 1.0)[:, None]
    it.stained(0.40 * smooth(0.15, 0.80, it.cloudy(0.06, 91)) * towel, linear(104, 94, 76))
    it.stained(0.30 * smooth(0.12, 0.03, np.abs(s - 0.5)) * towel * smooth(-0.4, 0.5, it.cloudy(0.03, 95)), linear(92, 84, 68))
    it.lies += np.where(towel, 0.00026 * loops * (1.0 - 0.85 * stripes) * (1.0 - 0.8 * hem) - 0.0007 * np.maximum(stripes, 0.6 * hem) + 0.0009 * it.cloudy(0.030, 97), 0.0)
    it.save(it.shades(middle=np.array([0.0, 1.20, 0.04])))


def dock_shorts(cache, out):
    """Old shorts, and the rubber boots of everybody who stands in fish water all day."""
    it = Garment(cache, out, "m-dock-shorts", "m-cargo-shorts", "shorts", FOREMAN, 0.66)
    basis, body = it.basis, it.body
    low = basis.triangles[body[basis.triangles][:, :, 1].max(1) < 0.6]
    boot = Boot(basis, body, Ground([(body, low)], 0.003).points)
    places, faces = boot.places.reshape(-1, 3), boot.faces
    along, around = np.meshgrid(boot.along / boot.along[-1], boot.around, indexing="ij")
    sole, tris, long = boot.sole()
    deep, round_ = np.meshgrid(np.linspace(0.0, 1.0, len(sole)), long, indexing="ij")
    for side, sign in enumerate((1.0, -1.0)):
        flip = np.array([sign, 1.0, 1.0])
        turned = lambda it_: it_ if sign > 0.0 else it_[:, ::-1]
        weights = boot.weights(places)
        soles = boot.weights(sole.reshape(-1, 3))
        if sign < 0.0:
            left, right = bones_of("Left"), bones_of("Right")
            swap = np.arange(len(NAMES))
            swap[left], swap[right] = right, left
            weights, soles = weights[:, swap], soles[:, swap]
        uv = np.stack([0.5 * side + 0.004 + 0.492 * along.ravel(), 0.672 + 0.250 * around.ravel()], 1)
        it.add(places * flip, uv, weights, turned(faces), 1 + side, wet=0.80)
        uv = np.stack([0.5 * side + 0.004 + 0.492 * round_.ravel(), 0.932 + 0.064 * deep.ravel()], 1)
        it.add(sole.reshape(-1, 3) * flip, uv, soles, turned(tris), 3 + side, wet=0.35)
    # Nobody sees the shins in them.
    shin = (body[:, 1] < Boot.TOP - 0.045) & (basis.weights[:, bones_of("Leg", "Foot", "Toe")].sum(1) > 0.5)
    it.high[shin] = np.maximum(it.high[shin], 0.010)
    it.laid()
    old, fine = it.from_old(), it.from_old(1.2)
    cloth, rubber, sole = it.kind == 0, (it.kind == 1) | (it.kind == 2), it.kind >= 3
    x, y, z = it.at.T
    grey = lambda light: light[:, :3] @ np.array([0.30, 0.55, 0.15])
    usual = np.median(grey(old)[cloth])
    # The cloth of the old picture in another colour, washed and worn.
    much = np.clip(grey(old) / usual, 0.35, 1.6)[:, None]
    it.light[cloth] = (linear(84, 80, 72) * much)[cloth]
    it.stained(0.35 * smooth(0.0, 0.7, it.cloudy(0.10, 12)) * cloth, linear(126, 118, 102))
    it.stained(0.50 * smooth(0.25, 0.75, it.cloudy(0.07, 22) + 0.35 * smooth(0.72, 0.60, y)) * cloth, linear(58, 48, 38))
    weave = 0.00009 * (np.sin(2.0 * np.pi * (x + 0.6 * y) / 0.0030) + np.sin(2.0 * np.pi * (z + 0.6 * y) / 0.0030))
    # What was painted dark there lies deeper.
    it.lies += np.where(cloth, 0.0022 * np.clip(np.cbrt(grey(fine) / usual), 0.6, 1.3) + weave + 0.0009 * it.cloudy(0.045, 32), 0.0)
    # Rubber: one colour, scuffed, with dust that has dried on it, and mud further down.
    it.light[rubber] = linear(44, 58, 48)
    it.light *= np.where(rubber, 1.0 + 0.10 * it.cloudy(0.05, 42), 1.0)[:, None]
    band = rubber & (y > Boot.TOP - 0.0135)
    it.light[band] *= 0.72
    dust = smooth(-0.5, 0.8, it.cloudy(0.050, 52) + 0.5 * it.cloudy(0.03, 55, (1.6, 0.35, 1.6))) * smooth(0.34, 0.06, y)
    it.stained(0.50 * dust * rubber, linear(126, 120, 104))
    drops = smooth(0.62, 0.74, it.noise(0.0075, 62) + 0.10 * it.noise(0.003, 63)) * smooth(-0.5, 0.4, it.noise(0.05, 64)) * smooth(0.26, 0.12, y)
    mud = np.maximum(0.55 * drops, smooth(-0.020, 0.045, 0.040 + 0.030 * it.cloudy(0.045, 72) - y) * (0.75 + 0.25 * it.cloudy(0.012, 75)))
    it.stained(0.62 * mud * rubber, linear(108, 98, 80))
    scuffs = smooth(0.60, 0.78, it.cloudy(0.020, 82, (0.4, 1.6, 0.6))) * smooth(0.13, 0.05, y) * smooth(0.02, 0.10, z)
    it.stained(0.45 * scuffs * rubber, linear(120, 124, 112))
    it.lies += np.where(rubber, 0.0004 * mud * (1.0 + it.noise(0.004, 92)) + 0.0010 * it.cloudy(0.060, 93, (1.0, 1.6, 1.0)) * smooth(0.10, 0.17, y) * smooth(0.34, 0.24, y), 0.0)
    # The sole is of lighter rubber, with grooves.
    it.light[sole] = linear(150, 132, 98)
    it.stained(0.55 * smooth(-0.3, 0.6, it.cloudy(0.03, 102)) * sole, linear(88, 74, 56))
    uv = it.on(it.uv)
    round_ = (uv[:, 0] % 0.5 - 0.004) / 0.492
    grooves = smooth(0.25, 0.55, np.abs(((round_ * 58.0) % 1.0) - 0.5) * 2.0) * smooth(0.0135, 0.0110, y) * sole
    it.light *= (1.0 - 0.35 * grooves)[:, None]
    it.lies -= 0.0016 * grooves
    shade = it.shades(middle=np.array([0.0, 0.50, 0.04]), reach=0.62)
    it.save(shade)


def linen(cache, out):
    """A linen shirt that was expensive once, and has been slept in since."""
    it = Garment(cache, out, "m-linen-worn", "m-linen-shirt", "long", DJ)
    # His trousers stay below it.
    trousers = Part(os.path.join(out, "m-chinos.part")).lists
    below = Ground([(trousers["places"] + DJ * trousers["heavier"].astype(float), trousers["corners"].astype(int))], 0.005)
    places, faces = it.places[0], it.faces[0]
    own, first = F.welded(places, 1e-6)
    spots = places[first]
    ends = np.unique(np.sort(np.concatenate([own[faces[:, [a, (a + 1) % 3]]] for a in range(3)]), 1), axis=0)
    a, b = np.concatenate([ends[:, 0], ends[:, 1]]), np.concatenate([ends[:, 1], ends[:, 0]])
    many = np.maximum(np.bincount(a, minlength=len(first)), 1)
    for _ in range(4):
        high, way, far = below(spots)
        push = np.clip(0.0070 - high, 0.0, 0.03) * (far < 0.035) * smooth(0.80, 0.84, spots[:, 1])
        # What is around such a place gives way with it.
        for _ in range(12):
            push = np.maximum(push, 0.93 * np.bincount(a, push[b], len(first)) / many)
        spots = spots + push[:, None] * way
    it.places[0] = spots[own]
    moved = np.linalg.norm(it.places[0] - places, axis=1)
    fresh = normals_of(it.places[0], faces)
    it.normals[0] = unit(it.normals[0] + smooth(0.001, 0.004, moved)[:, None] * (fresh - it.normals[0]))
    print(f"  {(moved > 0.002).sum()} of its corners lie further out now, the most by {1000.0 * moved.max():.0f} mm")
    it.laid()
    old, fine = it.from_old(), it.from_old(1.0)
    x, y, z = it.at.T
    grey = lambda light: light[:, :3] @ np.array([0.30, 0.55, 0.15])
    usual = np.median(grey(old))
    much = np.clip(grey(old) / usual, 0.30, 1.35)[:, None]
    it.light[:] = linear(212, 204, 186) * much**0.85
    front, back = z > 0.02, z <= 0.02
    trunk = np.abs(x) < 0.20
    # Sweat that has dried, wine, and what one gets from sitting on the ground.
    wet = np.exp(-(((np.abs(x) - 0.205) / 0.055) ** 2) - ((y - 1.27) / 0.085) ** 2) + 0.8 * np.exp(-((x / 0.060) ** 2) - ((y - 1.30) / 0.15) ** 2) * back + 0.30 * it.cloudy(0.06, 221)
    it.stained(0.34 * smooth(0.30, 0.75, wet), linear(166, 146, 112))
    it.stained(0.30 * smooth(1.470, 1.515, y) * smooth(0.10, 0.07, np.abs(x)), linear(150, 128, 92))
    dirt = smooth(0.0, 0.8, it.cloudy(0.09, 231, (1.0, 0.6, 1.0)) + 0.8 * smooth(1.02, 0.86, y) * trunk + 0.3 * smooth(1.10, 1.00, y) * ~trunk - 0.15)
    it.stained(0.30 * dirt, linear(134, 118, 94))
    drops = (0.5 + 0.5 * it.noise(0.020, 241) + 0.12 * it.noise(0.007, 242)) * np.exp(-(((x + 0.055) / 0.055) ** 2) - ((y - 1.17) / 0.075) ** 2) * front
    # It has been washed since, but not at once: most of it is left where it dried last, at its edge.
    it.stained(0.26 * smooth(0.38, 0.62, drops) + 0.22 * np.exp(-(((drops - 0.45) / 0.035) ** 2)), linear(124, 66, 62))
    # Threads that are thicker here and there, as in all linen.
    aside = np.where(np.abs(it.side[:, 0]) > 0.72, z, x)
    slubs = it.noise(0.0016, 251, (0.05, 1.0, 0.05)) + it.noise(0.0016, 252, (1.0, 0.05, 1.0))
    it.light *= (1.0 + 0.035 * slubs)[:, None]
    weave = 0.00005 * (np.sin(2.0 * np.pi * aside / 0.0022) + np.sin(2.0 * np.pi * y / 0.0022))
    # Creases that stay: sharp ridges between places where nothing was folded.
    # They run far across the cloth, and hardly ever around something.
    def ridge(size, seed, turn, long=4.0):
        c, s = np.cos(np.radians(turn)), np.sin(np.radians(turn))
        spots = np.stack([c * aside + s * y, (c * y - s * aside) / long, 0.6 * np.where(np.abs(it.side[:, 0]) > 0.72, x, z)], 1)
        return (1.0 - np.abs(2.0 * noise(spots / size + 7.0 * seed, seed) - 1.0)) ** 5

    creases = 0.0017 * ridge(0.075, 261, 32.0) + 0.0014 * ridge(0.065, 262, -40.0) + 0.0008 * ridge(0.040, 263, 82.0) + 0.0005 * ridge(0.024, 266, 12.0, 3.0)
    creases = creases * smooth(-0.5, 0.5, it.cloudy(0.10, 264)) + 0.0012 * it.cloudy(0.050, 265, (1.0, 0.6, 1.0))
    # The front has been modelled with folds of its own, the back without any.
    creases *= np.where(front & trunk, 0.45, 1.0)
    it.light *= (1.0 - 0.10 * smooth(0.0002, 0.0014, creases))[:, None] ** 0.5
    it.lies += creases + weave + 0.00003 * slubs + 0.0020 * np.clip(np.cbrt(grey(fine) / usual), 0.6, 1.25)
    it.save(it.shades(middle=np.array([0.0, 1.20, 0.02])))


if __name__ == "__main__":
    makers = {"m-undershirt": undershirt, "m-dock-shorts": dock_shorts, "m-linen-worn": linen}
    for wanted in sys.argv[3:]:
        makers[wanted](sys.argv[1], sys.argv[2])
