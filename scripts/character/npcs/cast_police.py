"""Makes the uniform of the police out of what other people wear: a dark shirt with a badge, patches and a
name strip, tucked in below a belt with a holster, a radio and pouches, and a cap. The heads that go into the
cap are those of people in the streets, whose hair is pressed down below it.

    python cast_police.py CACHE OUT male female

reads `OUT/m-watchman-shirt.part` and `OUT/m-chinos.part` with their pictures, and the heads. It writes
`OUT/m-police-shirt.part` with its two pictures, as cast_worn.py does, `OUT/head-officer.part` and
`OUT/head-officer2.part`. For a woman these are `OUT/f-police-shirt.part` and `OUT/head-officer3.part`, and
`OUT/f-police-trousers.part`, which are the trousers of the men in her cut.

Lengths are in metres, in the frame of the shared body: y up, z ahead, x to the left of the person. Angles go
around it from the front to the left, in degrees.
"""

import json
import os
import shutil
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

import surface as F
from basis import Basis
from cast_cloth import LETTERS, Part
from cast_paint import read_picture
from cast_things import tube
from cast_worn import SIZE, Garment, Ground, linear, unit
from match import NAMES, normals_of, smooth

Part.KINDS.update({"hair": ("<f4", 0), "place": ("<u4", 0)})

# What cloth and things are made of, as in pictures.
NAVY, DEEP_NAVY = linear(30, 37, 60), linear(27, 33, 50)
LEATHER, NYLON, PLASTIC, STEEL = linear(25, 25, 27), linear(30, 31, 33), linear(22, 22, 24), linear(150, 152, 158)
GOLD, WHITE, BLUE, RED = linear(214, 170, 74), linear(232, 232, 226), linear(24, 52, 118), linear(168, 34, 30)
# The kinds of what is sewn or hung on it: which one a pixel belongs to says how it is painted.
CLOTH, CROWN, VISOR, SHIELD, SLEEVE, STRIP, RANK, BELT, THING, RADIO, METAL, CAPBADGE, UNDER, BOOT = range(14)
# How heavy the one is that it is made on: both men are close to that.
BUILD = {"male": 0.05, "female": -0.05}
# Where the middle of a waist is.
BEHIND = 0.020


def around(places, behind=BEHIND):
    """Which way places lie from the middle of somebody, and how far."""
    return np.degrees(np.arctan2(places[..., 0], places[..., 2] - behind)) % 360.0, np.hypot(places[..., 0], places[..., 2] - behind)


class Ring:
    """Some number for each angle, smooth all the way around."""

    STEP = 5.0

    def __init__(self, values):
        self.values = values

    @classmethod
    def of(cls, turn, value, share=0.95, wide=8.0, soft=1.6):
        """What some places have there: nearly the most of what lies within `wide` degrees."""
        ways = np.arange(0.0, 360.0, cls.STEP)
        found = []
        for way in ways:
            near = np.abs((turn - way + 180.0) % 360.0 - 180.0) < wide
            found.append(np.quantile(value[near], share) if near.sum() > 2 else np.nan)
        found = np.array(found)
        there = np.isfinite(found)
        found = np.interp(ways, ways[there], found[there], period=360.0)
        return cls(ndimage.gaussian_filter1d(found, soft, mode="wrap"))

    def __call__(self, turn):
        count = len(self.values)
        return np.interp(np.asarray(turn) % 360.0, np.arange(count + 1) * self.STEP, np.append(self.values, self.values[0]))


def grid(rows, columns, closed=False):
    """The triangles between rows of places. Around a closed one the last column is the first again."""
    index = np.arange(rows * columns).reshape(rows, columns)
    a, b, c, d = index[:-1, :-1].ravel(), index[1:, :-1].ravel(), index[1:, 1:].ravel(), index[:-1, 1:].ravel()
    return np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)])


def facing(places, faces, ways):
    """The same triangles, turned so that they look where `ways` say."""
    corners = places[faces]
    out = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    ways = np.broadcast_to(ways, places.shape)[faces].mean(1)
    return faces[:, ::-1] if np.einsum("ij,ij->", out, ways) < 0.0 else faces


def smooth_normals(places, faces):
    """Normals that go on smoothly where a piece is only cut in its picture."""
    own, first = F.welded(places, 1e-6)
    return unit(normals_of(places[first], own[faces]))[own]


def block(half, round_, cuts=2):
    """A box with round edges: places, where each lies in its picture, which shows its six sides beside each
    other, and triangles."""
    half = np.asarray(half, float)
    places, flat, faces, count = [], [], [], 0
    corner = np.sin(np.linspace(0.0, 0.5 * np.pi, cuts + 1))
    for side in range(6):
        axis, sign = side // 2, 1.0 if side % 2 == 0 else -1.0
        u, v = (axis + 1) % 3, (axis + 2) % 3
        steps = lambda it: np.concatenate([-half[it] + round_ * (1.0 - np.cos(np.linspace(0.0, 0.5 * np.pi, cuts + 1))), half[it] - round_ * (1.0 - np.cos(np.linspace(0.5 * np.pi, 0.0, cuts + 1)))])
        a, b = np.meshgrid(steps(u), steps(v), indexing="ij")
        at = np.empty((*a.shape, 3))
        at[..., axis], at[..., u], at[..., v] = sign * half[axis], a, b
        core = np.clip(at, -(half - round_), half - round_)
        off = at - core
        at = core + round_ * off / np.maximum(np.linalg.norm(off, axis=-1, keepdims=True), 1e-12)
        own = grid(*a.shape)
        s, t = (a / half[u] + 1.0) / 2.0, (b / half[v] + 1.0) / 2.0
        flat.append(np.stack([(side % 3 + 0.03 + 0.94 * s) / 3.0, (side // 3 + 0.03 + 0.94 * t) / 2.0], -1).reshape(-1, 2))
        way = np.zeros(3)
        way[axis] = sign
        at = at.reshape(-1, 3)
        faces.append(facing(at, own, way) + count)
        places.append(at)
        count += len(at)
    return np.concatenate(places), np.concatenate(flat), np.concatenate(faces)


class Seen:
    """How far ahead the surface of something lies, seen from one side: `out` leads to the eye, `up` is up."""

    def __init__(self, places, faces, out, up=(0.0, 1.0, 0.0), fine=0.001):
        self.out = unit(np.asarray(out, float))
        self.right = unit(np.cross(np.asarray(up, float), self.out))
        self.up = np.cross(self.out, self.right)
        flat = np.stack([places @ self.right, places @ self.up], 1)
        deep = places @ self.out
        n = np.cross(places[faces[:, 1]] - places[faces[:, 0]], places[faces[:, 2]] - places[faces[:, 0]]) @ self.out
        faces = faces[n > 0.0]
        faces = faces[np.argsort(deep[faces].max(1))]
        self.low, self.fine = flat.min(0), fine
        size = np.ceil((flat.max(0) - self.low) / fine).astype(int) + 1
        face, share = F.drawn((flat[faces] - self.low) / fine / size, tuple(size))
        plane = np.full((size[1], size[0]), np.nan)
        known, own = face >= 0, faces[face[face >= 0]]
        s = share[known]
        plane[known] = deep[own[:, 0]] * (1.0 - s.sum(1)) + deep[own[:, 1]] * s[:, 0] + deep[own[:, 2]] * s[:, 1]
        # Between two triangles there may be a gap.
        near = ndimage.distance_transform_edt(~known, return_distances=False, return_indices=True)
        self.plane = plane[tuple(near)]

    def soft(self, wide):
        """The same without what is finer than some metres, but nowhere below the highest folds."""
        even = ndimage.gaussian_filter(self.plane, wide / self.fine)
        folds = ndimage.maximum_filter(np.clip(self.plane - even, 0.0, 0.004), int(wide / self.fine) + 1)
        self.plane = even + ndimage.gaussian_filter(folds, 0.5 * wide / self.fine)
        return self

    def at(self, flat):
        """Where on it some places lie that are given as seen from there, to the right and up."""
        spot = (flat - self.low) / self.fine - 0.5
        deep = ndimage.map_coordinates(self.plane, [spot[..., 1], spot[..., 0]], order=1, mode="nearest")
        return flat[..., :1] * self.right + flat[..., 1:] * self.up + deep[..., None] * self.out


def ink(text, hand, spots, size, soft=0.03):
    """How much of some places on a plane is covered by a line of text around its middle. `size` is how high a
    letter is."""
    with open(LETTERS) as file:
        letters = json.load(file)[hand]
    triangles, along = [], 0.0
    for it in text:
        own = letters[it]
        triangles.append((np.array(own["places"], float).reshape(-1, 2) * 0.001)[np.array(own["faces"], int).reshape(-1, 3)] + [along, 0.0])
        along += own["wide"] * 0.001
    triangles = np.concatenate(triangles)
    low, high = triangles.reshape(-1, 2).min(0), triangles.reshape(-1, 2).max(0)
    triangles = (triangles - 0.5 * (low + high)) / (high - low)[1]
    fine, edge = 160, 0.4
    wide = int((np.ptp(triangles[..., 0]) + 2 * edge) * fine)
    tall = int((1.0 + 2 * edge) * fine)
    flat = np.stack([(triangles[..., 0] * fine + 0.5 * wide) / wide, (0.5 * tall - triangles[..., 1] * fine) / tall], 2)
    picture = ndimage.binary_closing(F.drawn(flat, (wide, tall))[0] >= 0, iterations=2).astype(float)
    picture = ndimage.gaussian_filter(picture, max(soft * fine, 0.6))
    return ndimage.map_coordinates(picture, [0.5 * tall - spots[:, 1] / size * fine, 0.5 * wide + spots[:, 0] / size * fine], order=1, mode="constant")


def shield(t):
    """How wide a badge is at some height, from its tip at -1 to its upper edge at 1."""
    return np.where(t > 0.05, 1.0 - 0.06 * np.sin(np.pi * np.clip((t - 0.05) / 0.95, 0.0, 1.0)), np.sqrt(np.clip(1.0 - (np.clip(0.05 - t, 0.0, 1.05) / 1.05) ** 2.1, 0.0, 1.0)))


def emblem(s, t, soft=0.03):
    """The badge of the island's police, which nobody else has: a sun that rises behind a volcano, above the
    sea. `s` and `t` go from -1 to 1 across and up. Returns its colours, and how far each place stands out."""
    edge = lambda it: smooth(-soft, soft, it)
    light = np.tile(BLUE, (len(s), 1))
    high = np.zeros(len(s))

    def put(much, colour, up):
        nonlocal light, high
        light = light + much[:, None] * (colour - light)
        high = high + much * (up - high)

    turn, far = np.arctan2(s, t + 0.10), np.hypot(s, t + 0.10)
    rays = np.abs(((turn / (np.pi / 9.0)) + 0.5) % 1.0 - 0.5) * 2.0
    put(edge(0.80 - far) * edge(far - 0.42) * edge(0.62 - 0.55 * far - rays + 0.15) * edge(t + 0.10), GOLD, 0.6)
    put(edge(0.36 - far) * edge(t + 0.10), GOLD, 0.8)
    mountain = 0.24 - 1.00 * np.abs(s) ** 0.85 - 0.07 * smooth(0.12, 0.05, np.abs(s))
    put(edge(mountain - t) * edge(t + 0.40), linear(20, 78, 66), 1.0)
    put(edge(mountain - t) * edge(t - 0.02 - 0.05 * np.sin(s * 40.0)), WHITE, 1.0)
    for level in (-0.46, -0.61, -0.76):
        wave = level + 0.045 * np.sin(s * 13.0 + level * 20.0)
        put(edge(0.042 - np.abs(t - wave)) * edge(shield(t) * 0.80 - np.abs(s)), WHITE, 0.5)
    return light, high


class Fit:
    """How places around the body of a man move when he turns into a woman: like the skin close to them,
    since both bodies are made of the same places."""

    def __init__(self, man, woman, count=48, wide=0.022):
        self.tree, self.moves, self.count, self.wide = cKDTree(man), woman - man, count, wide

    def __call__(self, places):
        far, near = self.tree.query(places, k=self.count, workers=4)
        much = np.exp(-0.5 * (far**2 - far[..., :1] ** 2) / self.wide**2)
        return places + np.einsum("...k,...kx->...x", much / much.sum(-1, keepdims=True), self.moves[near])


def tailored(lists, fit, woman):
    """Where the corners of a garment of a man lie on her, their normals, and how much heavier each gets."""
    rest, faces = lists["places"].astype(float), lists["corners"].astype(int)
    now = fit(rest)
    near = cKDTree(woman.places).query(now, k=12, workers=4)[1]
    return now, unit(lists["normals"] + smooth_normals(now, faces) - smooth_normals(rest, faces)), woman.heavier[near].mean(1)


def trousers(cache, out):
    """The trousers of the men in the cut of a woman, with the same picture."""
    part, woman = Part(os.path.join(out, "m-chinos.part")), Basis(cache, "female")
    places, normals, heavier = tailored(part.lists, Fit(Basis(cache, "male").places, woman.places), woman)
    part.lists.update({name: it.astype("<f4") for name, it in (("places", places), ("normals", normals), ("heavier", heavier))})
    part.header.update(name="f-police-trousers", sex="female", cut="woman_trousers")
    F.write(os.path.join(out, "f-police-trousers.part"), part.header, part.lists)
    shutil.copy(os.path.join(out, "m-chinos.png"), os.path.join(out, "f-police-trousers.png"))


class Uniform(Garment):
    """The shirt of a policeman or a policewoman with all that is on it, on its way into the game."""

    def __init__(self, cache, out, sex, name, like, below):
        super().__init__(cache, out, name, like, "top", BUILD[sex])
        self.trimmed()
        self.hemmed(40)
        self.part.lists["places"] = self.places[0] - self.build * self.heavier[0]
        self.fit = lambda places: np.asarray(places, float)
        if sex != self.part.header["sex"]:
            self.tailored(cache, sex)
        self.relief = read_picture(os.path.join(out, f"{like}-bumps.png"))[..., :2] / 127.5 - 1.0
        if self.old.shape[2] == 3:
            self.old = np.concatenate([self.old, np.full_like(self.old[..., :1], 255)], 2)
        self.spot, self.wanted = [np.zeros((len(self.places[0]), 2))], []
        lists = Part(os.path.join(out, f"{below}.part")).lists
        self.under = lists["places"] + self.build * lists["heavier"].astype(float)
        self.under_heavier = lists["heavier"].astype(float)
        self.under_weights = np.stack([np.where(lists["bones"] == bone, lists["weights"], 0.0).sum(1) for bone in range(len(NAMES))], 1)
        self.under_faces = lists["corners"].astype(int)
        self.waist()

    def trimmed(self, rounds=8):
        """Takes away the teeth of the edge at the throat, where the shirt had been cut out of a model: triangles
        that hold on to the rest with only one side."""
        faces, own = self.faces[0], F.welded(self.places[0], 1e-6)[0]
        middle = self.places[0][faces].mean(1)
        throat = (np.abs(middle[:, 0]) < 0.10) & (middle[:, 1] > 1.36) & (middle[:, 2] > 0.0)
        sides = np.sort(np.stack([own[faces[:, [it, (it + 1) % 3]]] for it in range(3)], 1), 2)
        sides = sides[..., 0] * (own.max() + 1) + sides[..., 1]
        keep = np.ones(len(faces), bool)
        for _ in range(rounds):
            _, which, count = np.unique(sides[keep], return_inverse=True, return_counts=True)
            keep[np.flatnonzero(keep)[((count[which].reshape(-1, 3) == 1).sum(1) > 1) & throat[keep]]] = False
        self.faces[0], self.kinds[0], self.shown[0] = faces[keep], self.kinds[0][keep], self.shown[0][keep]

    def tailored(self, cache, sex):
        """Cuts the shirt for somebody else."""
        man, woman = self.basis, Basis(cache, sex)
        self.fit = Fit(man.places, woman.places)
        now, self.normals[0], self.heavier[0] = tailored(self.part.lists, self.fit, woman)
        self.places[0] = now + self.build * self.heavier[0]
        self.basis, self.body = woman, woman.places + self.build * woman.heavier
        self.part.header["sex"] = sex

    def waist(self):
        """Where the trousers end, and a belt around them."""
        turn, far = around(self.under)
        high = self.under[:, 1]
        trunk = np.abs(self.under[:, 0]) < 0.23
        self.top = Ring.of(turn[trunk], high[trunk], 0.995, soft=2.5)
        under = self.top(turn) - high
        reach = lambda a, b: Ring.of(turn[trunk & (under > a) & (under < b)], far[trunk & (under > a) & (under < b)], 0.97, 9.0, 1.8)
        self.upper, self.lower = reach(-0.01, 0.016), reach(0.030, 0.050)

    TALL, LOW = 0.048, 0.020

    def belt_at(self, turn, up):
        """How far out the belt lies on its inside. `up` is measured from its middle."""
        share = np.clip(up / self.TALL + 0.5, -0.5, 1.5)
        return self.lower(turn) + share * (self.upper(turn) - self.lower(turn)) + 0.0032

    def on_belt(self, turn, up=0.0, out=0.0):
        """A place on the belt, and the ways along it, up, and out of it."""
        middle = self.top(turn) - self.LOW + up
        way = np.array([np.sin(np.radians(turn)), 0.0, np.cos(np.radians(turn))])
        ahead = self.belt_at(turn + 2.0, up) * np.array([np.sin(np.radians(turn + 2.0)), 0.0, np.cos(np.radians(turn + 2.0))])
        ahead = ahead - self.belt_at(turn - 2.0, up) * np.array([np.sin(np.radians(turn - 2.0)), 0.0, np.cos(np.radians(turn - 2.0))])
        along = unit(ahead)
        normal = np.cross(np.array([0.0, 1.0, 0.0]), along)
        normal = -normal if normal @ way < 0.0 else normal
        return np.array([0.0, middle, BEHIND]) + self.belt_at(turn, up) * way + out * normal, along, np.array([0.0, 1.0, 0.0]), normal

    def tucked(self):
        """Puts the shirt into the trousers: what is below them goes, and above the belt it bulges a little."""
        places, faces = self.places[0], self.faces[0]
        turn, far = around(places)
        high = places[:, 1] - self.top(turn) - (0.5 * self.TALL - self.LOW)
        arms = self.weights[0][:, [index for index, name in enumerate(NAMES) if "Arm" in name or "Hand" in name]].sum(1)
        trunk = arms < 0.4
        # Folds that come out of the belt, and get weaker further up.
        folds = ndimage.gaussian_filter1d(np.random.default_rng(3).normal(0.0, 1.0, 360), 2.2, mode="wrap")
        folds = np.interp(turn + 60.0 * np.clip(high, 0.0, 0.2), np.arange(361), np.append(folds, folds[0]) / folds.std(), period=360.0)
        up = np.maximum(high, 0.0)
        least = self.belt_at(turn, 0.5 * self.TALL) - 0.0022
        most = least + 0.017 * (1.0 - np.exp(-up / 0.011)) + 0.45 * np.maximum(up - 0.02, 0.0) + 0.0030 * folds * (1.0 - np.exp(-up / 0.012)) * np.exp(-up / 0.045)
        near = trunk & (high < 0.16)
        # A little of the bulge also where the shirt lay closer.
        goal = np.minimum(far, most)
        goal = np.maximum(goal, least + 0.70 * (most - least) * smooth(0.055, 0.012, up))
        goal = np.where(high < 0.0, np.minimum(self.belt_at(turn, np.clip(high + 0.5 * self.TALL, -0.5 * self.TALL, 0.5 * self.TALL)) - 0.0022, goal), goal)
        share = np.where(near, goal / np.maximum(far, 1e-6), 1.0)
        now = places.copy()
        now[:, 0], now[:, 2] = places[:, 0] * share, BEHIND + (places[:, 2] - BEHIND) * share
        self.places[0] = now
        keep = (np.where(trunk, high, 1.0)[faces] > -0.020).any(1)
        self.faces[0], self.kinds[0], self.shown[0] = faces[keep], self.kinds[0][keep], self.shown[0][keep]
        # It moves with the trousers there, and no wind gets below it.
        low = smooth(0.075, -0.005, high) * trunk
        far_, near_ = cKDTree(self.under).query(now, k=8)
        much = 1.0 / (far_ + 0.004) ** 2
        much /= much.sum(1, keepdims=True)
        of = lambda values: np.einsum("nk,nkx->nx", much, values[near_])
        self.weights[0] += low[:, None] * (of(self.under_weights) - self.weights[0])
        self.off[0] = np.minimum(self.off[0], 0.010 + 0.05 * (1.0 - low))
        moved = np.linalg.norm(now - places, axis=1)
        fresh = smooth_normals(now, self.faces[0])
        self.normals[0] = unit(self.normals[0] + smooth(0.0008, 0.003, moved)[:, None] * (fresh - self.normals[0]))
        # The skin below its lower edge is no longer covered by it.
        turn, _ = around(self.body)
        out = (self.body[:, 1] < self.top(turn) - 0.012) & (self.basis.weights[:, [index for index, name in enumerate(NAMES) if "Arm" in name or "Hand" in name or "Fing" in name or "Tips" in name]].sum(1) < 0.4)
        self.high[out] = -1.0

    def fits(self):
        """Which parts of the picture are free, in cells of 8 pixels."""
        flat = self.uv[0][self.faces[0]]
        used = F.drawn(flat, SIZE)[0] >= 0
        used = ndimage.binary_dilation(used, iterations=5)
        self.taken = used.reshape(SIZE[1] // 8, 8, SIZE[0] // 8, 8).any((1, 3)).astype(float)

    def room(self, wide, high):
        """A free rectangle of so many pixels, as its left upper corner and its size in the picture."""
        cells = np.ones((-(-high // 8), -(-wide // 8)))
        rows, columns = self.taken.shape
        h, w = cells.shape
        total = np.pad(np.cumsum(np.cumsum(self.taken, 0), 1), ((1, 0), (1, 0)))
        clash = total[h:, w:] - total[:-h, w:] - total[h:, :-w] + total[:-h, :-w]
        spots = np.argwhere(clash < 0.5)
        if not len(spots):
            raise SystemExit(f"no room for {wide} x {high} pixels")
        row, column = spots[np.argmin(spots[:, 0] + 0.02 * spots[:, 1])]
        self.taken[row : row + h, column : column + w] = 1.0
        return np.array([column * 8 + 2.0, row * 8 + 2.0]) / SIZE, np.array([cells.shape[1] * 8 - 4.0, cells.shape[0] * 8 - 4.0]) / SIZE

    def sew(self, places, flat, faces, kind, pixels, spot=None, weights=None, heavier=None, off=0.0, wet=0.0, normals=None):
        """Adds a piece. `flat` says from 0 to 1 where its places lie in its part of the picture, which has so
        many `pixels`; `spot` where they lie on the piece itself, for the one who paints it."""
        count = len(places)
        self.wanted.append((len(self.uv), pixels))
        self.faces.append(faces + sum(len(it) for it in self.places))
        self.places.append(places)
        self.normals.append(smooth_normals(places, faces) if normals is None else normals)
        self.uv.append(np.clip(flat, 0.0, 1.0))
        self.spot.append(flat * 2.0 - 1.0 if spot is None else spot)
        self.weights.append(np.broadcast_to(weights, (count, len(NAMES))).copy())
        self.heavier.append(np.broadcast_to(heavier, (count, 3)).copy())
        self.off.append(np.broadcast_to(off, count).copy())
        self.wet.append(np.broadcast_to(wet, count).copy())
        self.kinds.append(np.full(len(faces), kind))
        self.shown.append(np.ones(len(faces), bool))

    def laid(self):
        """Gives each piece its room in the picture first, the largest ones before the others."""
        for piece, (wide, high) in sorted(self.wanted, key=lambda it: -it[1][0] * it[1][1]):
            corner, size = self.room(wide, high)
            self.uv[piece] = corner + self.uv[piece] * size
        self.spot = np.concatenate(self.spot)
        super().laid()

    def beside(self, places):
        """What the cloth below some places has: weights, how much heavier it gets, and how far it is off."""
        tree = getattr(self, "tree", None)
        if tree is None:
            used = np.unique(self.faces[0])
            self.tree = tree = (cKDTree(self.places[0][used]), used)
        far, near = tree[0].query(places, k=6)
        much = 1.0 / (far + 0.003) ** 2
        much /= much.sum(1, keepdims=True)
        of = lambda values: np.einsum("nk,nk...->n...", much, values[tree[1]][near])
        return of(self.weights[0]), of(self.heavier[0]), of(self.off[0])

    def laid_on(self, seen, middle, half, kind, pixels, shape=None, lift=0.0009, dome=0.0, turn=0.0, cells=(14, 14), wet=0.0, rigid=False, soft=False):
        """Sews a flat piece onto the cloth: `middle` is where, as seen from there, `half` how far it reaches to
        the right and up, and `shape` how wide it is at each height. A `rigid` one is of metal."""
        t, s = np.meshgrid(np.linspace(1.0, -1.0, cells[1] + 1), np.linspace(-1.0, 1.0, cells[0] + 1), indexing="ij")
        wide = np.ones_like(t) if shape is None else np.maximum(shape(t), 0.02)
        c, d = np.cos(np.radians(turn)), np.sin(np.radians(turn))
        x, y = s * wide * half[0], t * half[1]
        flat = np.stack([middle[0] + c * x - d * y, middle[1] + d * x + c * y], -1)
        places = seen.at(flat)
        if rigid:
            # On a plane that touches the cloth, and stands out from that.
            it = places.reshape(-1, 3)
            center = it.mean(0)
            out = np.linalg.svd(it - center)[2][2]
            out = out if out @ seen.out > 0.0 else -out
            off = (it - center) @ out
            places = (it - off[:, None] * out + np.quantile(off, 0.75) * out).reshape(places.shape)
            normal = np.broadcast_to(out, places.shape)
        else:
            rough = grid(*t.shape)
            it = places.reshape(-1, 3)
            normal = normals_of(it, facing(it, rough, seen.out)).reshape(places.shape)
        most = np.maximum(np.abs(s), np.abs(t))
        up = lift + dome * (1.0 - most**2)
        # Its edge goes down to the cloth.
        rows, columns = t.shape
        upper = places + up[..., None] * normal
        outer = np.pad(upper, ((1, 1), (1, 1), (0, 0)), mode="edge")
        low = np.pad(places, ((1, 1), (1, 1), (0, 0)), mode="edge") - 0.0006 * np.pad(normal, ((1, 1), (1, 1), (0, 0)), mode="edge")
        rim = np.zeros(outer.shape[:2], bool)
        rim[0], rim[-1], rim[:, 0], rim[:, -1] = True, True, True, True
        outer[rim] = low[rim]
        places = outer.reshape(-1, 3)
        faces = facing(places, grid(rows + 2, columns + 2), np.pad(normal, ((1, 1), (1, 1), (0, 0)), mode="edge").reshape(-1, 3))
        spot = np.stack([np.pad(s, 1, mode="edge"), np.pad(t, 1, mode="edge")], -1).reshape(-1, 2)
        around_ = np.where(rim.ravel()[:, None], 1.0, 0.985)
        picture = np.stack([0.5 + 0.5 * spot[:, 0] * around_[:, 0], 0.5 - 0.5 * spot[:, 1] * around_[:, 0]], 1)
        weights, heavier, off = self.beside(places)
        if rigid:
            weights, heavier, off = weights.mean(0), heavier.mean(0), 0.0
        self.sew(places, picture, faces, kind, pixels, spot, weights, heavier, off, wet)

    def of_belt(self, places):
        """How the belt moves at some places, and how much further out it is on somebody heavier."""
        far, near = cKDTree(self.under).query(places, k=40)
        weights, heavier = self.under_weights[near].mean(1), self.under_heavier[near].mean(1)
        # Nothing of it goes along with a single thigh.
        hips = NAMES.index("Hips")
        for side in ("LeftUpLeg", "RightUpLeg"):
            weights[:, hips] += 0.75 * weights[:, NAMES.index(side)]
            weights[:, NAMES.index(side)] *= 0.25
        return weights / weights.sum(1, keepdims=True), heavier

    def belt(self):
        """A broad belt of black webbing with a buckle, and four straps that hold it."""
        count, half, thick = 96, 0.5 * self.TALL, 0.0042
        turn = np.linspace(0.0, 360.0, count + 1)
        shape = np.array([[0.0, -0.6], [0.0, -0.985], [0.35, -1.0], [0.85, -0.96], [1.0, -0.86], [1.0, 0.0], [1.0, 0.86], [0.85, 0.96], [0.35, 1.0], [0.0, 0.985], [0.0, 0.6]])
        way = np.stack([np.sin(np.radians(turn)), np.zeros_like(turn), np.cos(np.radians(turn))], 1)
        rows = []
        for out, up in shape:
            far = self.belt_at(turn, up * half) + out * thick
            rows.append(np.array([0.0, 0.0, BEHIND]) + far[:, None] * way + np.stack([0.0 * turn, self.top(turn) - self.LOW + up * half, 0.0 * turn], 1))
        places = np.array(rows).reshape(-1, 3)
        faces = facing(places, grid(len(shape), count + 1), np.tile(way, (len(shape), 1)) * np.repeat(shape[:, :1] * 2.0 - 0.6, count + 1, 0))
        v, u = np.meshgrid(np.linspace(1.0, 0.0, len(shape)), turn / 360.0, indexing="ij")
        weights, heavier = self.of_belt(places)
        long = 2.0 * np.pi * self.upper.values.mean()
        self.sew(places, np.stack([u, v], -1).reshape(-1, 2), faces, BELT, (832, 40), np.stack([u * long, np.repeat(shape[:, 1:] * half, count + 1, 1)], -1).reshape(-1, 2), weights, heavier, 0.0, 0.30)
        self.thing(0.0, (0.031, 0.027, 0.0055), 0.0040, RADIO, (90, 56), out=0.0045, wet=0.62)
        self.thing(0.0, (0.0055, 0.0135, 0.0030), 0.0015, RADIO, (40, 24), out=0.0140, wet=0.62)
        for it in (28.0, 118.0, 242.0, 332.0):
            self.thing(it, (0.0095, 0.0275, 0.0030), 0.0014, THING, (40, 40), out=0.0035, wet=0.36)

    def thing(self, turn, half, round_, kind, pixels, up=0.0, out=0.0, lean=0.0, shape=None, wet=0.3, tilt=0.0, along=None):
        """Something hard on the belt: `half` is how far it reaches along it, up and out. Its back is `out` metres
        off the belt, and `up` is where its middle lies. It leans out below by `lean` degrees."""
        places, flat, faces = block(half, round_)
        if shape is not None:
            places = shape(places)
        places = places + [0.0, up, half[2]]
        # It turns around its upper end, and then in the plane of the belt.
        c, s = np.cos(np.radians(lean)), np.sin(np.radians(lean))
        y, z = places[:, 1].copy(), places[:, 2].copy()
        places[:, 1], places[:, 2] = c * y + s * z, c * z - s * y
        c, s = np.cos(np.radians(tilt)), np.sin(np.radians(tilt))
        x, y = places[:, 0].copy(), places[:, 1].copy()
        places[:, 0], places[:, 1] = c * x - s * y, s * x + c * y
        spot, right, upward, normal = self.on_belt(turn, 0.0, out)
        weights, heavier = (it.mean(0) for it in self.of_belt(np.array([self.on_belt(turn + it, 0.0, 0.0)[0] for it in (-6.0, 0.0, 6.0)])))
        world = spot + places[:, :1] * right + places[:, 1:2] * upward + places[:, 2:] * normal
        self.sew(world, flat, facing(world, faces, unit(world - world.mean(0))), kind, pixels, None, weights, heavier, 0.0, wet)

    def lean_of(self, turn, wide, low, out):
        """How far something so wide, which reaches so far down, has to lean out to stay clear of the hip."""
        spot, right, _, normal = self.on_belt(turn, 0.0, out)
        off = self.under - spot
        near = (np.abs(off @ right) < wide + 0.004) & (off[:, 1] < -0.020) & (off[:, 1] > -low) & (off @ normal > -0.06)
        return np.degrees(np.arctan(max(((off[near] @ normal + 0.003) / -off[near][:, 1]).max(initial=0.0), 0.0)))

    def gear(self, side=-1.0):
        """What a policeman has on his belt: a holster on the right, a radio on the left, two magazines in front of
        that, and behind it a pouch with handcuffs."""
        of = lambda it: it if side < 0.0 else 360.0 - it
        # The holster: a flat leather case that gets narrower below, a flap over it, and its loop.
        turn = of(266.0)
        lean = self.lean_of(turn, 0.035, 0.18, 0.006)
        def case(it):
            low = np.clip((0.085 - it[:, 1]) / 0.17, 0.0, 1.0)
            it = it.copy()
            it[:, 0] = it[:, 0] * (1.0 - 0.40 * low) + 0.010 * low
            it[:, 2] = it[:, 2] * (1.0 - 0.22 * low) - 0.004 * low
            return it
        self.thing(turn, (0.036, 0.092, 0.0165), 0.009, THING, (120, 128), up=-0.070, out=0.006, lean=lean, shape=case, wet=0.46)
        def flap(it):
            it = it.copy()
            low = np.clip((0.028 - it[:, 1]) / 0.056, 0.0, 1.0)
            it[:, 0] *= 1.0 - 0.32 * low**2
            it[:, 2] += 0.0025 * np.cos(np.clip(it[:, 0] / 0.040, -1.0, 1.0) * 0.5 * np.pi)
            return it
        self.thing(turn, (0.0385, 0.030, 0.0190), 0.0070, THING, (96, 72), up=-0.004, out=0.005, lean=lean, shape=flap, wet=0.46)
        self.thing(turn, (0.0058, 0.0058, 0.0030), 0.0024, METAL, (24, 24), up=-0.022, out=0.0425, lean=lean, wet=0.95)
        # The radio in its case, with a knob and a short antenna.
        turn = of(83.0)
        lean = self.lean_of(turn, 0.030, 0.10, 0.006)
        self.thing(turn, (0.0290, 0.034, 0.0185), 0.006, THING, (88, 64), up=-0.040, out=0.006, lean=lean, wet=0.40)
        self.thing(turn, (0.0265, 0.054, 0.0155), 0.0050, RADIO, (112, 112), up=0.000, out=0.009, lean=lean, wet=0.55)
        self.thing(turn - 5.0, (0.0050, 0.036, 0.0050), 0.0046, RADIO, (24, 48), up=0.088, out=0.0185, lean=lean, wet=0.45)
        self.thing(turn + 3.5, (0.0062, 0.0065, 0.0062), 0.0030, RADIO, (32, 24), up=0.059, out=0.0180, lean=lean, wet=0.45)
        # Two magazines in one pouch.
        for it in (46.0, 57.0):
            turn = of(it)
            self.thing(turn, (0.0165, 0.044, 0.0115), 0.0045, THING, (56, 64), up=-0.012, out=0.005, lean=self.lean_of(turn, 0.018, 0.06, 0.005), wet=0.40)
            self.thing(turn, (0.0175, 0.0165, 0.0130), 0.0045, THING, (56, 32), up=0.019, out=0.0052, lean=self.lean_of(turn, 0.018, 0.06, 0.005), wet=0.40)
            self.thing(turn, (0.0042, 0.0042, 0.0022), 0.0018, METAL, (16, 16), up=0.011, out=0.0305, lean=self.lean_of(turn, 0.018, 0.06, 0.005), wet=0.95)
        # The pouch for handcuffs.
        turn = of(143.0)
        lean = self.lean_of(turn, 0.045, 0.07, 0.005)
        self.thing(turn, (0.044, 0.039, 0.0160), 0.0120, THING, (96, 80), up=-0.010, out=0.005, lean=lean, wet=0.42)
        self.thing(turn, (0.045, 0.021, 0.0180), 0.0110, THING, (96, 48), up=0.011, out=0.0045, lean=lean, wet=0.42)
        self.thing(turn, (0.0055, 0.0055, 0.0028), 0.0024, METAL, (24, 24), up=-0.001, out=0.0405, lean=lean, wet=0.95)

    def sew_boots(self):
        """What makes boots out of black shoes: a shaft around each ankle that goes up into the trousers, with a
        padded edge."""
        low, high, count = 0.050, 0.205, 32
        ankle = (self.body[:, 1] > low - 0.03) & (self.body[:, 1] < high + 0.04) & (self.body[:, 0] > 0.02)
        faces = self.basis.triangles
        skin, turn = Ground([(self.body, faces[ankle[faces].all(1)])], 0.003).points, np.linspace(0.0, 360.0, count + 1)
        rows, rounds = np.linspace(low, high, 14), []
        for y in rows:
            near = skin[np.abs(skin[:, 1] - y) < 0.006]
            # Further up only what belongs to the leg counts, and further down the instep as well.
            near = near[near[:, 2] < near[:, 2].min() + 0.125 + 0.060 * smooth(0.120, 0.060, y)]
            middle = 0.5 * (near.min(0) + near.max(0)) * [1.0, 0.0, 1.0]
            off = near - middle
            reach = Ring.of(np.degrees(np.arctan2(off[:, 0], off[:, 2])) % 360.0, np.hypot(off[:, 0], off[:, 2]), 0.9, 16.0, 2.2)
            most = reach(turn) + 0.0062 + 0.0030 * smooth(0.165, 0.190, y)
            # In the trousers they stay clear of the cloth.
            cloth = self.under[(np.abs(self.under[:, 1] - y) < 0.012) & (self.under[:, 0] > 0.0)] - middle
            if y > self.under[:, 1].min() - 0.004 and len(cloth) > 40:
                inner = Ring.of(np.degrees(np.arctan2(cloth[:, 0], cloth[:, 2])) % 360.0, np.hypot(cloth[:, 0], cloth[:, 2]), 0.05, 18.0, 2.2)
                most = np.minimum(most, inner(turn) - 0.0045)
            rounds.append((middle, most))
        middles, reaches = (ndimage.gaussian_filter1d(np.array([it[at] for it in rounds]), 1.2, axis=0, mode="nearest") for at in (0, 1))
        way = np.stack([np.sin(np.radians(turn)), np.zeros_like(turn), np.cos(np.radians(turn))], 1)
        ring = lambda it, out, up=0.0: middles[it] + (reaches[it] + out)[:, None] * way + [0.0, rows[it] + up, 0.0]
        places = [ring(it, 0.0) for it in range(len(rows))] + [ring(-1, -0.0022, 0.0040), ring(-1, -0.0057, 0.0030), ring(-2, -0.0062)]
        places = np.array(places)
        count, columns = places.shape[:2]
        places = places.reshape(-1, 3)
        v, u = np.meshgrid(np.linspace(1.0, 0.0, count), turn / 360.0, indexing="ij")
        ways = np.tile(way, (count, 1)) * np.repeat(np.where(np.arange(count) < count - 2, 1.0, -1.0), columns)[:, None]
        near = cKDTree(self.body).query(places, k=10)[1]
        weights, heavier = self.basis.weights[near][..., : len(NAMES)].mean(1), self.basis.heavier[near].mean(1)
        spot = np.stack([((np.tile(turn, count) + 180.0) % 360.0 - 180.0), places[:, 1]], 1)
        swap = np.array([NAMES.index(it.replace("Left", "Right") if "Left" in it else it.replace("Right", "Left")) for it in NAMES])
        flip = np.array([-1.0, 1.0, 1.0])
        for side in (1.0, -1.0):
            there = places if side > 0.0 else places * flip
            faces = facing(there, grid(count, columns), ways if side > 0.0 else ways * flip)
            self.sew(there, np.stack([u, v], -1).reshape(-1, 2), faces, BOOT, (144, 72), spot, weights if side > 0.0 else weights[:, swap], heavier if side > 0.0 else heavier * flip, 0.0, 0.42)
        hidden = (self.body[:, 1] > low + 0.01) & (self.body[:, 1] < high - 0.02) & (np.abs(self.body[:, 0]) < 0.24) & (self.body[:, 2] < 0.075)
        self.high[hidden] = np.maximum(self.high[hidden], 0.005)

    def sew_under(self):
        """The black shirt that one sees in the open collar, with a round edge where the neck begins."""
        faces, normals = self.basis.triangles, normals_of(self.body, self.basis.triangles)
        shoulder = self.basis.joints[NAMES.index("LeftShoulder")][1]
        edge = lambda at: shoulder + 0.40 * (0.070 - at[:, 2])
        up = self.body[:, 1] - edge(self.body)
        near = (up < 0.010) & (up > -0.10) & (np.abs(self.body[:, 0]) < 0.100) & (self.body[:, 2] > -0.01)
        used, own = np.unique(faces[near[faces].all(1)], return_inverse=True)
        places = self.body[used] + 0.0040 * normals[used]
        places[:, 1] = np.minimum(places[:, 1], edge(places))
        weights, heavier = self.basis.weights[:, : len(NAMES)], self.basis.heavier
        flat = (places[:, :2] - places[:, :2].min(0)) / np.ptp(places[:, :2], axis=0)
        self.sew(places, flat, own.reshape(-1, 3), UNDER, (64, 40), None, weights[used], heavier[used], 0.0, 0.0)
        # Its edge is a ribbed band.
        band = np.flatnonzero((np.abs(up) < 0.012) & (np.abs(self.body[:, 0]) < 0.10) & (np.abs(self.body[:, 1] - shoulder) < 0.08))
        turn, far = around(self.body[band], 0.0)
        reach = Ring.of(turn, far, 0.6, 14.0, 2.0)
        ways = np.linspace(-120.0, 120.0, 41)
        line = np.stack([reach(ways) * np.sin(np.radians(ways)), np.zeros_like(ways), reach(ways) * np.cos(np.radians(ways))], 1)
        line[:, 1] = edge(line)
        line += 0.0035 * np.stack([np.sin(np.radians(ways)), np.zeros_like(ways), np.cos(np.radians(ways))], 1)
        places, faces = tube(line, 8, np.tile([0.0085, 0.0026], (len(line), 1)), up=np.array([0.0, 1.0, 0.0]))
        near = cKDTree(self.body).query(places, k=12)[1]
        flat = np.stack([np.append(np.repeat(np.linspace(0.0, 1.0, 41), 8), [0.0, 1.0]), np.append(np.tile(np.arange(8) / 8.0, 41), [0.5, 0.5])], 1)
        self.sew(places, flat, faces, UNDER, (96, 24), np.full((len(places), 2), 9.0), weights[near].mean(1), heavier[near].mean(1), 0.0, 0.0)

    def sew_cap(self, cap):
        """Puts the cap on: six pieces of cloth, a button above and the visor in front."""
        head = np.zeros(len(NAMES))
        head[NAMES.index("Head")] = 1.0
        rows, count = 22, 72
        turn = np.linspace(0.0, 360.0, count + 1) + 180.0
        # Behind its edge it goes a little up again on the inside.
        rise = np.linspace(0.0, 0.5 * np.pi, rows) ** 1.05 / (0.5 * np.pi) ** 0.05
        outer = np.stack([cap.at(turn, np.full_like(turn, it)) for it in rise])
        edge = outer[0]
        inward = np.stack([np.sin(np.radians(turn)), np.zeros_like(turn), np.cos(np.radians(turn))], 1)
        inner = np.stack([edge - 0.0034 * inward + [0.0, 0.016, 0.0], edge - 0.0030 * inward + [0.0, 0.0010, 0.0], edge - 0.0014 * inward - [0.0, 0.0006, 0.0]])
        places = np.concatenate([inner, outer]).reshape(-1, 3)
        faces = grid(rows + 3, count + 1)
        ways = np.concatenate([np.tile(-inward, (2, 1)), np.tile(inward + [0.0, 0.6, 0.0], (rows + 1, 1))])
        v, u = np.meshgrid(np.concatenate([[0.0, 0.03, 0.045], 0.06 + 0.94 * np.linspace(0.0, 1.0, rows)]), np.linspace(0.0, 1.0, count + 1), indexing="ij")
        spot = np.stack([np.tile(turn - 180.0, (rows + 3, 1)), v], -1).reshape(-1, 2)
        self.sew(places, np.stack([u, 1.0 - v], -1).reshape(-1, 2), facing(places, faces, ways), CROWN, (720, 144), spot, head, np.zeros(3), 0.0, 0.04)
        button, flat, tris = block((0.0075, 0.0040, 0.0075), 0.0039, 3)
        self.sew(button + cap.at(np.zeros(1), np.full(1, 0.5 * np.pi))[0] + [0.0, 0.0012, 0.0], flat, tris, VISOR, (32, 24), np.full((len(button), 2), 9.0), head, np.zeros(3), 0.0, 0.04)
        # The visor is bent, and a little lower at its sides.
        across, deep = 26, 7
        side = np.linspace(-1.0, 1.0, across + 1)
        root = cap.at(67.0 * side, np.zeros(across + 1))
        way = np.stack([np.sin(np.radians(67.0 * side)) * 0.42, np.zeros_like(side), np.ones_like(side)], 1)
        way = unit(way)
        long = 0.074 * (1.0 - np.abs(side) ** 2.7) ** 0.62
        shares = np.linspace(0.0, 1.0, deep + 1)
        sheet = lambda off: np.stack([root - 0.0035 * way + (it * (long + 0.0035))[:, None] * way + np.stack([0.0 * side, -0.31 * it * long - 0.10 * it * it * long + off + 0.0010, 0.0 * side], 1) for it in shares])
        upper, lower = sheet(0.0016), sheet(-0.0014)
        lip = 0.5 * (upper[-1] + lower[-1]) + 0.0012 * way
        places = np.concatenate([upper, lip[None], lower[::-1]]).reshape(-1, 3)
        ways = np.concatenate([np.tile([0.0, 1.0, 0.0], ((deep + 1) * (across + 1), 1)), way, np.tile([0.0, -1.0, 0.0], ((deep + 1) * (across + 1), 1))])
        faces = grid(2 * deep + 3, across + 1)
        level = np.concatenate([shares, [1.04], 1.08 + 1.0 - shares[::-1]])
        t, s = np.meshgrid(level, side, indexing="ij")
        self.sew(places, np.stack([0.5 + 0.5 * s, t / 2.08], -1).reshape(-1, 2), facing(places, faces, ways), VISOR, (240, 136), np.stack([s, t], -1).reshape(-1, 2), head, np.zeros(3), 0.0, 0.06)
        # A badge in front, sewn on.
        s, t = np.meshgrid(np.linspace(-1.0, 1.0, 9), np.linspace(1.0, -1.0, 9), indexing="xy")
        x, y = s * np.maximum(shield(t), 0.02) * 0.0185, 0.0365 + 0.0215 * t
        front = cap.front(x, y)
        out = cap.front_way(x, y)
        upper = front + 0.0013 * out
        rim = np.zeros((11, 11), bool)
        rim[0], rim[-1], rim[:, 0], rim[:, -1] = True, True, True, True
        places = np.pad(upper, ((1, 1), (1, 1), (0, 0)), mode="edge")
        places[rim] = np.pad(front - 0.0006 * out, ((1, 1), (1, 1), (0, 0)), mode="edge")[rim]
        places = places.reshape(-1, 3)
        spot = np.stack([np.pad(s, 1, mode="edge"), np.pad(t, 1, mode="edge")], -1).reshape(-1, 2)
        self.sew(places, np.stack([0.5 + 0.49 * spot[:, 0], 0.5 - 0.49 * spot[:, 1]], 1), facing(places, grid(11, 11), np.array([0.0, 0.3, 1.0])), CAPBADGE, (104, 120), spot, head, np.zeros(3), 0.0, 0.18)


class Cap:
    """A cap with a visor that fits some heads. Its lower edge goes higher in front than behind."""

    BEHIND, FRONT, SLOPE, TOP, POWER = 0.026, 1.678, 0.225, 1.766, 2.35

    def __init__(self, heads):
        """`heads` are the places of each, and how much further in they may go there."""
        found = []
        for places, flat in heads:
            turn, far = around(places, self.BEHIND)
            edge = self.FRONT + self.SLOPE * (places[:, 2] - 0.13)
            near = np.abs(places[:, 1] - edge) < 0.010
            front = smooth(75.0, 40.0, np.minimum(turn, 360.0 - turn))
            found.append((turn[near], (far - flat * (1.0 - front) + 0.0075 - 0.0042 * front)[near]))
        turn, far = (np.concatenate(it) for it in zip(*found))
        self.reach = Ring.of(turn, far, 0.96, 9.0, 1.8)

    def edge(self, turn):
        """How high its lower edge lies there."""
        ahead = self.BEHIND + self.reach(turn) * np.cos(np.radians(turn))
        return self.FRONT + self.SLOPE * (ahead - 0.13)

    def at(self, turn, rise):
        """A place on it: `rise` goes from 0 at its edge to a right angle at its top."""
        far = self.reach(turn) * np.maximum(np.cos(rise), 0.0) ** (2.0 / self.POWER)
        low = self.edge(turn)
        high = low + (self.TOP - low) * np.sin(rise) ** (2.0 / self.POWER)
        return np.stack([far * np.sin(np.radians(turn)), high, self.BEHIND + far * np.cos(np.radians(turn))], -1)

    def full(self, places, less=0.0):
        """More than 1 for places outside of it."""
        turn, far = around(places, self.BEHIND)
        low = self.edge(turn)
        up = np.maximum(places[..., 1] - low, 0.0) / (self.TOP - less - low)
        return (far / (self.reach(turn) - less)) ** self.POWER + up**self.POWER

    def front(self, x, y):
        """Where it lies at some places as seen from in front: `y` is measured up from its edge there."""
        high = self.edge(0.0) + y
        far = np.zeros_like(x)
        low, up = np.zeros_like(x), np.full_like(x, 0.2)
        for _ in range(30):
            far = 0.5 * (low + up)
            out = self.full(np.stack([x, high, self.BEHIND + far], -1)) > 1.0
            low, up = np.where(out, low, far), np.where(out, far, up)
        return np.stack([x, high, self.BEHIND + far], -1)

    def front_way(self, x, y, step=0.001):
        right = self.front(x + step, y) - self.front(x - step, y)
        above = self.front(x, y + step) - self.front(x, y - step)
        return unit(np.cross(right, above))

    def pressed(self, places, hair, less=0.0026):
        """The places of a head, with all of its hair inside of the cap or close below its edge."""
        turn, far = around(places, self.BEHIND)
        low = self.edge(turn)
        above = places[:, 1] > low - 0.001
        middle = np.array([0.0, 1.655, self.BEHIND])
        inner, outer = np.zeros(len(places)), np.ones(len(places))
        for _ in range(24):
            half = 0.5 * (inner + outer)
            out = self.full(middle + half[:, None] * (places - middle), less) > 1.0
            inner, outer = np.where(out, inner, half), np.where(out, half, outer)
        fits = self.full(places, less) <= 1.0
        now = np.where((above & ~fits)[:, None], middle + inner[:, None] * (places - middle), places)
        # Beside its edge hair is pressed, too.
        most = self.reach(turn) - 0.0022 + 0.50 * np.maximum(low - places[:, 1], 0.0)
        beside = ~above & hair & (places[:, 1] > low - 0.045) & (far > most)
        share = np.where(beside, most / np.maximum(far, 1e-6), 1.0)
        now[:, 0], now[:, 2] = now[:, 0] * share, self.BEHIND + (now[:, 2] - self.BEHIND) * share
        return now


def head_of(out, like, shift):
    """A head of the streets, moved a little so that one cap fits them all."""
    part = Part(os.path.join(out, f"head-{like}.part"))
    places = part.lists["places"].astype(float)
    much = smooth(1.50, 1.585, places[:, 1])[:, None]
    return part, places + much * np.asarray(shift, float)


# How much of the hair on a head goes flat below a cap.
FLAT = {"male": 0.0, "female": 0.014}
# Whose heads they have, how far those are moved, and what colour their skin gets, if another one.
HEADS = {
    "male": {"officer": ("eastasian-m-short", (0.0, 0.0, 0.0), (166, 108, 76)), "officer2": ("southeastasian-m-short", (0.0, 0.008, 0.009), None)},
    "female": {"officer3": ("southeastasian-f-short", (0.0, 0.004, 0.003), None)},
}


def heads(out, sex):
    """Writes the heads that belong into the cap, and returns that."""
    found = {name: head_of(out, like, shift) for name, (like, shift, _) in HEADS[sex].items()}
    cap = Cap([(places, FLAT[sex] * part.lists["hair"]) for part, places in found.values()])
    for name, (part, places) in found.items():
        like, shift, tint = HEADS[sex][name]
        lists, header = part.lists, part.header
        now = cap.pressed(places, lists["hair"] > 0.5)
        moved = np.linalg.norm(now - places, axis=1)
        lists["places"] = now.astype("<f4")
        off = lists["off"].astype(float).copy()
        loose = off > -0.5
        off[loose] = np.maximum(off[loose] - moved[loose], 0.0)
        lists["off"] = off.astype("<f4")
        header.update(name=name, kind="capped", eyes=[[a + b for a, b in zip(eye, shift)] for eye in header["eyes"]], mouth=[a + b for a, b in zip(header["mouth"], shift)])
        own = F.linear(np.array(header["skin"], np.float32))
        print(f"  {like} had skin of {header['skin']}")
        header["skin"] = header["skin"] if tint is None else list(tint)
        F.write(os.path.join(out, f"head-{name}.part"), header, lists)
        picture = read_picture(os.path.join(out, f"head-{like}.png")).astype(np.float32)
        light, hairy = F.linear(picture[..., :3]), picture[..., 3] / 255.0
        if tint is not None:
            # Lips and brows keep their own colour more than cheeks do, and hair and eyes all of it.
            warm = smooth(1.12, 1.45, light[..., 0] / np.maximum(light[..., 2], 1e-4)) * smooth(0.05, 0.16, light[..., 0]) * (1.0 - hairy)
            light = light * (1.0 + warm[..., None] * (linear(*tint) / own - 1.0))
        # Ears are of skin behind, too, where some of these had the colour of hair.
        ear = (np.abs(places[:, 0]) > 0.079) & (np.abs(places[:, 1] - 1.605) < 0.041) & (np.abs(places[:, 2] - 0.034) < 0.031)
        size = (picture.shape[1], picture.shape[0])
        behind = F.drawn(lists["uv"].astype(float)[lists["corners"][ear[lists["corners"].astype(int)].all(1)].astype(int)], size)[0] >= 0
        behind = ndimage.gaussian_filter(ndimage.binary_dilation(behind, iterations=2).astype(np.float32), 1.0) * smooth(0.10, 0.45, hairy)
        light += behind[..., None] * (linear(*header["skin"]) * [0.62, 0.52, 0.50] - light)
        F.save(os.path.join(out, f"head-{name}.png"), np.concatenate([F.shown(light), 255.0 * (hairy * (1.0 - behind))[..., None]], 2))
        print(f"head-{name}: {(moved > 0.0005).sum()} of {len(places)} corners pressed, up to {1000.0 * moved.max():.0f} mm")
    return cap


def painted(it, letters_at):
    """The colours of all that, and how far it stands out."""
    old = it.from_old()
    grey = lambda light: light[:, :3] @ np.array([0.30, 0.55, 0.15])
    x, y, z = it.at.T
    s, t = it.on(it.spot).T
    cloth = it.kind == CLOTH
    # The shirt in its own colour, with the shades that it had. Its buttons are dark ones.
    blue = smooth(1.20, 1.6, old[:, 2] / np.maximum(old[:, 0], 1e-4))
    usual = np.median(grey(old)[cloth & (blue > 0.5)])
    tone = np.clip(grey(old) / usual, 0.42, 1.25)
    it.light[cloth] = (NAVY * tone[:, None])[cloth]
    it.stained((1.0 - blue) * cloth, linear(56, 60, 72))
    it.light *= np.where(cloth, 1.0 + 0.06 * it.noise(0.0030, 7) + 0.05 * it.cloudy(0.060, 8), 1.0)[:, None]
    # Large letters on the back.
    back = cloth & (it.side[:, 2] < -0.2)
    letters = np.zeros(len(x))
    letters[back] = ink("POLISI", "heavy", np.stack([-x[back], y[back] - letters_at], 1), 0.062, 0.012)
    it.stained(0.96 * letters, WHITE * 0.86)
    # The cap: cloth in six pieces, with seams, a hem and eyelets.
    crown, visor = it.kind == CROWN, it.kind == VISOR
    it.light[crown | visor] = DEEP_NAVY
    it.light *= np.where(crown | visor, 1.0 + 0.10 * it.noise(0.0022, 9) + 0.05 * it.cloudy(0.030, 10), 1.0)[:, None]
    up = np.clip((t - 0.06) / 0.94, 0.0, 1.0)
    beside = (((s + 30.0) % 60.0) - 30.0) * np.cos(0.5 * np.pi * up**1.05) * 0.0018
    seam = crown * (t > 0.05)
    it.light *= (1.0 - 0.45 * seam * smooth(0.0011, 0.0004, np.abs(beside)))[:, None]
    stitch = smooth(0.0007, 0.0003, np.abs(np.abs(beside) - 0.0030)) * seam * (np.sin(up * 260.0) > -0.35)
    it.stained(0.30 * stitch, linear(74, 82, 108))
    it.lies += seam * (0.0009 * smooth(0.0052, 0.0016, np.abs(beside)) - 0.0011 * smooth(0.0010, 0.0003, np.abs(beside)))
    hem = crown * smooth(0.012, 0.004, np.abs(t - 0.30 * 0.0 - 0.175))
    it.light *= (1.0 - 0.22 * hem)[:, None]
    off = np.hypot((((s) % 60.0) - 30.0) * 0.0018 * np.cos(0.5 * np.pi * up), (up - 0.62) * 0.105)
    it.stained(0.85 * crown * smooth(0.0040, 0.0034, off), linear(20, 22, 30))
    it.stained(0.55 * crown * smooth(0.0010, 0.0004, np.abs(off - 0.0040)), linear(70, 78, 104))
    it.lies += crown * 0.0009 * smooth(0.0016, 0.0003, np.abs(off - 0.0040))
    it.stained(0.55 * crown * (t < 0.045), linear(12, 13, 18))
    # Rows of stitches along the edge of the visor, on both of its sides.
    row = np.where(t > 1.04, 2.08 - t, t)
    lines = np.abs(((row * 7.0) % 1.0) - 0.5) * 2.0
    lines = visor * (np.abs(s) < 1.5) * smooth(0.25, 0.06, lines) * (row > 0.05) * (row < 0.99)
    it.stained(0.28 * lines, linear(70, 78, 104))
    it.lies -= 0.0006 * lines
    # Boots: smooth leather, with laces that cross in front and a seam behind.
    boot = it.kind == BOOT
    it.light[boot] = linear(24, 24, 26)
    it.light *= np.where(boot, 1.0 + 0.14 * it.cloudy(0.030, 11), 1.0)[:, None]
    aside, up = np.abs(s) / 20.0, (t - 0.070) / 0.0135
    lace = boot * (np.abs(s) < 20.0) * (t < 0.178) * smooth(0.24, 0.12, np.abs((up + np.where(np.floor(up) % 2.0 < 1.0, 0.5, -0.5) * s / 20.0) % 1.0 - 0.5))
    it.stained(0.55 * lace, linear(46, 47, 50))
    it.lies += 0.0014 * lace - 0.0008 * boot * smooth(2.4, 1.0, np.abs(np.abs(s) - 24.0)) - 0.0008 * boot * smooth(2.0, 0.8, 180.0 - np.abs(s)) - 0.0010 * boot * smooth(0.0022, 0.0008, np.abs(t - 0.178))
    under = it.kind == UNDER
    it.light[under] = linear(19, 20, 23)
    it.light *= np.where(under & (s > 5.0), 1.0 + 0.30 * np.sin(np.degrees(np.arctan2(x, z)) * 2.4), 1.0)[:, None]
    # Badges: metal on the chest, woven ones on the cap and the sleeves.
    for kind in (SHIELD, CAPBADGE, SLEEVE):
        own = it.kind == kind
        a, b = s[own], t[own]
        wide = np.maximum(shield(b), 0.02)
        inner = np.minimum((1.0 - np.abs(a)) * wide, np.minimum(1.0 - b, (b + 1.0) * 0.8))
        light, high = emblem(a * wide, b)
        if kind == SLEEVE:
            light, high = emblem(a * wide * 1.30, (b + 0.20) * 1.30)
            low = smooth(0.43, 0.47, b)
            light += low[:, None] * (linear(16, 18, 26) - light)
            text = ink("POLISI", "heavy", np.stack([a * wide * 0.80, b - 0.67], 1), 0.30, 0.04)
            light += text[:, None] * (linear(236, 196, 84) - light)
            high = np.maximum(high * (1.0 - low), text)
        band = smooth(0.13, 0.10, inner)
        light += band[:, None] * ((GOLD if kind != SLEEVE else linear(226, 182, 76)) - light)
        line = smooth(0.030, 0.0, np.abs(inner - 0.135))
        light *= (1.0 - 0.6 * line)[:, None]
        if kind == SHIELD:
            # Polished on what stands out, and dark in between.
            light = light * (0.72 + 0.5 * np.maximum(high, band))[:, None]
        it.light[own] = light
        it.lies[own] += (0.0011 if kind == SHIELD else 0.0004) * np.maximum(high, 0.9 * band)
        if kind != SHIELD:
            it.light[own] *= (1.0 + 0.10 * np.sin((a * 90.0 + b * 90.0)))[:, None]
    strip = it.kind == STRIP
    edge = np.minimum((1.0 - np.abs(s)) * 0.042, (1.0 - np.abs(t)) * 0.0105)
    it.light[strip] = linear(17, 19, 27)
    it.stained(strip * 0.85 * smooth(0.0008, 0.0004, np.abs(edge - 0.0013)), linear(196, 198, 200))
    # Two bars on each shoulder.
    rank = it.kind == RANK
    it.light[rank] = linear(16, 18, 26)
    bars = np.maximum(smooth(0.16, 0.12, np.abs(t - 0.38)), smooth(0.16, 0.12, np.abs(t + 0.12))) * smooth(0.80, 0.76, np.abs(s))
    it.stained(rank * bars, linear(222, 184, 84))
    it.lies += rank * 0.0005 * bars
    # The belt is woven, and stitched along both of its edges.
    belt = it.kind == BELT
    it.light[belt] = NYLON
    it.light *= np.where(belt, 1.0 + 0.13 * np.sin(t * 2.0 * np.pi / 0.0042) + 0.10 * it.noise(0.0025, 14), 1.0)[:, None]
    it.stained(belt * 0.35 * smooth(0.0008, 0.0003, np.abs(np.abs(t) - 0.0195)) * (np.sin(s * 2.0 * np.pi / 0.0055) > -0.2), linear(92, 92, 94))
    # Leather with a fine grain and stitches along its edges, worn a little pale there.
    thing = it.kind == THING
    it.light[thing] = LEATHER
    uv = np.stack([s, t], 1)
    a, b = (uv[:, 0] + 1.0) * 1.5 % 1.0, (uv[:, 1] + 1.0) % 1.0
    inner = np.minimum(np.minimum(a, 1.0 - a), np.minimum(b, 1.0 - b))
    it.light *= np.where(thing, 1.0 + 0.10 * it.noise(0.0020, 15) + 0.12 * it.cloudy(0.020, 16), 1.0)[:, None]
    it.stained(thing * 0.30 * smooth(0.022, 0.008, np.abs(inner - 0.115)) * (np.sin((a + b) * 130.0) > -0.2), linear(96, 92, 86))
    it.stained(thing * 0.16 * smooth(0.075, 0.03, inner) * smooth(-0.2, 0.6, it.cloudy(0.012, 17)), linear(110, 104, 98))
    it.lies += thing * 0.00022 * it.noise(0.0018, 18)
    radio, metal = it.kind == RADIO, it.kind == METAL
    it.light[radio], it.light[metal] = PLASTIC, STEEL * 0.8
    it.light *= np.where(radio, 1.0 + 0.10 * it.noise(0.0012, 19), 1.0)[:, None]


def uniform(cache, out, sex):
    if sex == "female":
        trousers(cache, out)
    cap = heads(out, sex)
    it = Uniform(cache, out, sex, f"{sex[0]}-police-shirt", "m-watchman-shirt", {"male": "m-chinos", "female": "f-police-trousers"}[sex])
    it.tucked()
    it.fits()
    print(f"  {100.0 * (1.0 - it.taken.mean()):.0f} % of the picture is free")
    it.sew_cap(cap)
    it.sew_under()
    it.sew_boots()
    spots = {name: it.fit(np.array(at)) for name, at in dict(shield=(0.107, 1.366, 0.13), strip=(-0.105, 1.350, 0.13), sleeve=(0.252, 1.330, 0.018), rank=(0.172, 1.462, 0.012), letters=(0.0, 1.300, -0.12)).items()}
    front = Seen(it.places[0], it.faces[0], (0.0, 0.0, 1.0))
    it.laid_on(front, spots["shield"][:2], (0.0235, 0.0285), SHIELD, (152, 184), shield, lift=0.0022, dome=0.0022, cells=(12, 14), wet=0.80, rigid=True)
    # Nobody's name is on it.
    it.laid_on(Seen(it.places[0], it.faces[0], (0.0, 0.0, 1.0)).soft(0.003), spots["strip"][:2], (0.042, 0.0105), STRIP, (184, 48), lift=0.0018, cells=(16, 4), wet=0.05)
    for side in (1.0, -1.0):
        seen = Seen(it.places[0], it.faces[0], (side * 0.90, 0.40, 0.10)).soft(0.004)
        spot = spots["sleeve"] * [side, 1.0, 1.0]
        it.laid_on(seen, (spot @ seen.right, spot @ seen.up), (0.0310, 0.0375), SLEEVE, (136, 160), shield, lift=0.0026, cells=(14, 16), wet=0.04)
        above = Seen(it.places[0], it.faces[0], (side * 0.35, 0.92, 0.0), up=(side * -0.92, 0.35, 0.0)).soft(0.003)
        spot = spots["rank"] * [side, 1.0, 1.0]
        it.laid_on(above, (spot @ above.right, spot @ above.up), (0.0210, 0.0240), RANK, (72, 80), lift=0.0014, cells=(10, 12), wet=0.05)
    it.belt()
    it.gear()
    it.laid()
    painted(it, spots["letters"][1])
    it.save(it.shades(middle=np.array([0.0, 1.30, 0.03]), reach=0.50))
    # What it had of folds stays on the cloth.
    path = os.path.join(out, f"{it.name}-bumps.png")
    relief = read_picture(path).astype(np.float32)
    cloth = it.kind == CLOTH
    spots = it.rows[cloth], it.columns[cloth]
    relief[(*spots, slice(0, 2))] = np.clip(relief[(*spots, slice(0, 2))] + 127.5 * it.relief[spots], 0.0, 255.0)
    F.save(path, relief)


if __name__ == "__main__":
    for wanted in sys.argv[3:]:
        uniform(sys.argv[1], sys.argv[2], wanted)
