"""The second half of cast_heads.py: hangs the heads of the people in the story on the bones, paints
their pictures, gives them eyes, lashes and teeth, and works out how all of it moves."""

import json
import os
import struct
import zlib

import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

import cast_hair as H
import cast_heads as C
import cast_face as W
import surface as F
from basis import HEAD, SIDE
from cast_touch import Touch
from match import COUNT, NAMES, normals_of, smooth

GREY = np.array([0.30, 0.55, 0.15])
# Up to this far above the cut through it the neck turns from that of the body into their own.
NECK = 0.060
# How far above the skin of the body it lies there, and how deep below that it ends.
RISES, SINKS = 0.0008, 0.0024
# Single strands of hair on a model are thinner than this.
STRAND = 0.0021


class Onto:
    """The surface of a model, to ask what is closest to a place."""

    def __init__(self, scan, left_out):
        faces = scan.faces[~left_out[scan.faces].any(1)]
        self.scan, self.faces = scan, faces
        self.corners = np.unique(faces)
        self.tree = cKDTree(scan.places[self.corners])
        order = np.argsort(faces.reshape(-1), kind="stable")
        self.around = order // 3
        count = np.bincount(faces.reshape(-1), minlength=len(scan.places))
        self.count, self.begin = count, np.cumsum(count) - count

    def __call__(self, places, most=8, keys=None):
        """For each place the closest face, how much its corners count there, and how far it is.
        `keys` are what its tree is asked for, if those are not the places."""
        index, share, far = np.zeros(len(places), int), np.zeros((len(places), 3)), np.zeros(len(places))
        for first in range(0, len(places), 200_000):
            rows = slice(first, first + 200_000)
            own = places[rows]
            corner = self.corners[self.tree.query(own if keys is None else keys[rows], workers=4)[1]]
            begin, count = self.begin[corner], np.minimum(self.count[corner], most)
            best = np.full(len(own), 9.0)
            for it in range(count.max()):
                face = self.around[begin + np.minimum(it, count - 1)]
                much = closest_shares(own, *(self.scan.places[self.faces[face][:, k]] for k in range(3)))
                at = np.einsum("nk,nkx->nx", much, self.scan.places[self.faces[face]])
                away = np.linalg.norm(at - own, axis=1)
                better = away < best
                best[better], index[rows][better], share[rows][better] = away[better], face[better], much[better]
            far[rows] = best
        return index, share, far

    def of(self, found, values):
        index, share, _ = found
        return np.einsum("nk,nkx->nx", share, values[self.faces[index]])


def closest_shares(p, a, b, c):
    """How much the corners of triangles count at the place on each that is closest to a point."""
    ab, ac, ap = b - a, c - a, p - a
    dot = lambda u, v: np.einsum("ij,ij->i", u, v)
    aa, bb, cc = dot(ab, ab), dot(ac, ac), dot(ab, ac)
    d, e = dot(ap, ab), dot(ap, ac)
    whole = np.maximum(aa * bb - cc * cc, 1e-24)
    v, w = (bb * d - cc * e) / whole, (aa * e - cc * d) / whole
    inside = (v >= 0.0) & (w >= 0.0) & (v + w <= 1.0)
    # Otherwise it lies on one of the edges.
    s = np.clip(d / np.maximum(aa, 1e-24), 0.0, 1.0)
    t = np.clip(e / np.maximum(bb, 1e-24), 0.0, 1.0)
    bc = c - b
    r = np.clip(dot(p - b, bc) / np.maximum(dot(bc, bc), 1e-24), 0.0, 1.0)
    zero = np.zeros_like(s)
    edges = np.stack([np.stack([1 - s, s, zero], 1), np.stack([1 - t, zero, t], 1), np.stack([zero, 1 - r, r], 1)], 1)
    corners = np.stack([a, b, c], 1)
    far = np.linalg.norm(np.einsum("nek,nkx->nex", edges, corners) - p[:, None], axis=2)
    best = edges[np.arange(len(p)), far.argmin(1)]
    return np.where(inside[:, None], np.stack([1 - v - w, v, w], 1), best)


def read_picture(path):
    """A PNG that surface.py has saved."""
    data, at, body, size = open(path, "rb").read(), 8, b"", None
    while at < len(data):
        long, kind = struct.unpack(">I4s", data[at : at + 8])
        if kind == b"IHDR":
            size = struct.unpack(">IIBB", data[at + 8 : at + 18])
        elif kind == b"IDAT":
            body += data[at + 8 : at + 8 + long]
        at += 12 + long
    wide, high, _, colour = size
    channels = {2: 3, 6: 4}[colour]
    rows = np.frombuffer(zlib.decompress(body), np.uint8).reshape(high, 1 + wide * channels)
    assert (rows[:, 0] == 2).all(), f"{path} was not saved by surface.py"
    return np.cumsum(rows[:, 1:].reshape(high, wide, channels), 0, np.uint8)


def read_part(path, **kinds):
    """Some of the lists of a part that surface.py has written: `kinds` says how many numbers of
    which type belong together in each."""
    data = open(path, "rb").read()
    long = struct.unpack("<I", data[8:12])[0]
    lists = json.loads(data[12 : 12 + long])["arrays"]
    result = {}
    for name, (kind, width) in kinds.items():
        at, size = lists[name]
        result[name] = np.frombuffer(data[12 + long + at : 12 + long + at + size], kind).reshape(-1, width)
    return result


class Shoulders:
    """The skin of the shared body around the neck, where heads end in it: its triangles, and what
    their `corners` have in each of the `lists`."""

    CUTS = 4

    def __init__(self, places, corners, lists, low):
        self.corners, self.lists = corners[places[corners][:, :, 1].min(1) > low], dict(lists, places=places)
        self.tri = places[self.corners]
        # Its triangles are large, so that each is known by the middles of sixteen small ones.
        steps = (np.arange(self.CUTS) + 1.0 / 3.0) / self.CUTS
        a, b = (it.ravel() for it in np.meshgrid(steps, steps))
        inside = np.stack([1.0 - a - b, a, b], 1)
        inside = np.where((inside[:, :1] > 0.0), inside, np.stack([a + b - 1.0, 1.0 - a, 1.0 - b], 1))
        self.many = len(inside)
        self.tree = cKDTree(np.einsum("kc,tcx->tkx", inside, self.tri).reshape(-1, 3))

    def __call__(self, places, tries=6):
        """For each place the closest triangle, and how much each of its corners counts there."""
        index = self.tree.query(places, k=tries, workers=4)[1] // self.many
        own = np.repeat(places, tries, 0)
        shares = closest_shares(own, *(self.tri[index.ravel()][:, it] for it in range(3)))
        far = np.linalg.norm(np.einsum("nk,nkx->nx", shares, self.tri[index.ravel()]) - own, axis=1).reshape(index.shape)
        rows, best = np.arange(len(places)), far.argmin(1)
        return index[rows, best], shares.reshape(len(places), tries, 3)[rows, best]

    def of(self, found, name):
        """What the skin has of one of its lists there."""
        index, share = found
        return np.einsum("nk,nkx->nx", share, self.lists[name][self.corners[index]].astype(float))


def bumps_of(tri, flat, own, n, side, good, steep=(0.15, 0.45)):
    """What a picture of bumps has to say where a surface faces `n`, for it to face `side` in the
    game. `tri` and `flat` are its triangles in space and in the picture, `own` the one of each
    pixel, and `good` how sure that is."""
    # Which way the picture goes on to the right and down along the surface, as crowd.wgsl
    # works it out from pixel to pixel.
    e1, e2 = (tri[:, it] - tri[:, 0] for it in (1, 2))
    d1, d2 = (flat[:, it] - flat[:, 0] for it in (1, 2))
    a, b = np.cross(e2[own], n), np.cross(n, e1[own])
    right = a * d1[own, :1] + b * d2[own, :1]
    down = a * d1[own, 1:] + b * d2[own, 1:]
    turn = np.sign(np.einsum("ij,ij->i", np.cross(e1, e2)[own], n))
    scale = turn / np.sqrt(np.maximum(np.maximum((right**2).sum(1), (down**2).sum(1)), 1e-30))
    right, down = right * scale[:, None], down * scale[:, None]
    dot = lambda u, v: np.einsum("ij,ij->i", u, v)
    up = dot(side, n)
    p, q = dot(side, right), dot(side, down)
    rr, dd, rd = dot(right, right), dot(down, down), dot(right, down)
    whole = np.maximum(rr * dd - rd * rd, 1e-12)
    x, y = (dd * p - rd * q) / whole, (rr * q - rd * p) / whole
    # What looks away is a fold, too.
    good = good * smooth(*steep, up)
    length = np.sqrt(x * x + y * y + np.maximum(up, 0.05) ** 2)
    return np.stack([x, y], 1) * (good / length)[:, None]


def look(light):
    """Colours as eyes compare them: how bright, how red and how blue."""
    root = np.cbrt(np.maximum(light, 0.0))
    return np.stack([0.40 * np.cbrt(light @ GREY), root[..., 0] - root[..., 1], root[..., 2] - root[..., 1]], -1)


def noise(points, seed):
    """Random numbers from 0 to 1 that change smoothly from place to place."""
    whole = np.floor(points).astype(np.int64)
    part = points - whole
    part = part * part * (3.0 - 2.0 * part)
    total = np.zeros(len(points))
    for corner in range(8):
        step = np.array([corner & 1, corner >> 1 & 1, corner >> 2 & 1])
        at = whole + step
        mixed = (at[:, 0] * 73856093 ^ at[:, 1] * 19349663 ^ at[:, 2] * 83492791 ^ seed * 2654435761) & 0xFFFFFFFF
        mixed = (mixed ^ mixed >> 15) * 2246822519 & 0xFFFFFFFF
        mixed = (mixed ^ mixed >> 13) * 3266489917 & 0xFFFFFFFF
        total += np.prod(np.where(step, part, 1.0 - part), 1) * ((mixed ^ mixed >> 16) / 2**32)
    return total


def openness(points, normals, places, faces, middle, reach, size=300, ways=96, start=0.0010):
    """How much of all that lies in front of some points is open. What is further away than
    `reach` from the `middle` hides nothing."""
    index = np.arange(ways) + 0.5
    high = 1.0 - 2.0 * index / ways
    turn = np.pi * (1.0 + 5**0.5) * index
    flat = np.sqrt(1.0 - high * high)
    seen, total = np.zeros(len(points)), np.zeros(len(points))
    from_ = points + start * normals - middle
    corners = places[faces] - middle
    corners = corners[(np.linalg.norm(corners, axis=2) < 1.6 * reach).any(1)]
    for way in np.column_stack([flat * np.cos(turn), high, flat * np.sin(turn)]):
        faces_it = normals @ way
        if (faces_it > 0.0).sum() == 0:
            continue
        side = np.cross(way, [0.0, 1.0, 0.0] if abs(way[1]) < 0.9 else [1.0, 0.0, 0.0])
        side /= np.linalg.norm(side)
        up = np.cross(side, way)
        scale = 0.5 * size / reach
        flat_ = np.stack([corners @ side, corners @ up], 2) * scale + 0.5 * size
        deep = nearest_of(flat_, corners @ way, size)
        x, y = (from_ @ side) * scale + 0.5 * size - 0.5, (from_ @ up) * scale + 0.5 * size - 0.5
        own, clear = from_ @ way, np.zeros(len(points))
        i, j = np.floor(x).astype(int), np.floor(y).astype(int)
        s, t = x - i, y - j
        for dx, dy, much in ((0, 0, (1 - s) * (1 - t)), (1, 0, s * (1 - t)), (0, 1, (1 - s) * t), (1, 1, s * t)):
            at = deep[np.clip(j + dy, 0, size - 1), np.clip(i + dx, 0, size - 1)]
            clear += much * (own > at - 0.9 / scale)
        much = np.maximum(faces_it, 0.0)
        seen += much * clear
        total += much
    return seen / np.maximum(total, 1e-9)


def nearest_of(flat, deep, size):
    """How close to the eye the closest triangle is in each pixel of a small picture."""
    low = np.clip(np.ceil(flat.min(1) - 0.5).astype(int), 0, size)
    high = np.clip(np.floor(flat.max(1) - 0.5).astype(int), -1, size - 1)
    extent = np.maximum(high - low + 1, 0)
    count = extent[:, 0] * extent[:, 1]
    u, v = flat[:, 1] - flat[:, 0], flat[:, 2] - flat[:, 0]
    whole = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
    count = np.where(np.abs(whole) < 1e-9, 0, count)
    which = np.repeat(np.arange(len(flat)), count)
    step = np.arange(len(which)) - np.repeat(np.cumsum(count) - count, count)
    x, y = low[which, 0] + step % np.maximum(extent[which, 0], 1), low[which, 1] + step // np.maximum(extent[which, 0], 1)
    px, py = x + 0.5 - flat[which, 0, 0], y + 0.5 - flat[which, 0, 1]
    s = (px * v[which, 1] - py * v[which, 0]) / whole[which]
    t = (u[which, 0] * py - u[which, 1] * px) / whole[which]
    ok = (s >= 0.0) & (t >= 0.0) & (s + t <= 1.0)
    which, s, t = which[ok], s[ok], t[ok]
    at = deep[which, 0] * (1 - s - t) + deep[which, 1] * s + deep[which, 2] * t
    result = np.full(size * size, -9.0)
    np.maximum.at(result, y[ok] * size + x[ok], at)
    return result.reshape(size, size)


class Surface:
    """What makes up a head, one piece after the other."""

    def __init__(self):
        self.names = ("places", "normals", "uv", "weights", "openness", "heavier", "stuff", "moves", "wet", "hair")
        self.lists = {it: [] for it in self.names}
        self.corners, self.count = [], 0

    def add(self, faces, **values):
        """What is not said is 0 everywhere."""
        count = len(values["places"])
        for name in self.names:
            self.lists[name].append(np.asarray(values.get(name, np.zeros(count))))
        self.corners.append(np.asarray(faces) + self.count)
        self.count += count

    def all(self):
        return {it: np.concatenate(self.lists[it]) for it in self.names}, np.concatenate(self.corners)


def deep(own, others):
    """How far it is from the middle of each triangle to whatever lies behind it, in metres."""
    a, b, c = others[:, 0], others[:, 1] - others[:, 0], others[:, 2] - others[:, 0]
    result = np.full(len(own), 1.0)
    for index, corners in enumerate(own):
        way = np.cross(corners[2] - corners[0], corners[1] - corners[0])
        way /= max(np.linalg.norm(way), 1e-15)
        side = np.cross(way, c)
        size = np.einsum("ij,ij->i", b, side)
        size = np.where(np.abs(size) < 1e-15, 1e-15, size)
        begin = corners.mean(0) - a
        u = np.einsum("ij,ij->i", begin, side) / size
        turned = np.cross(begin, b)
        v = turned @ way / size
        far = np.einsum("ij,ij->i", c, turned) / size
        far = far[(u >= 0.0) & (v >= 0.0) & (u + v <= 1.0) & (far > 0.00005)]
        if len(far):
            result[index] = far.min()
    return result


class Head:
    """Somebody's head on its way into the game."""

    def __init__(self, cache, out, name):
        self.cache, self.out, self.name = cache, out, name
        self.person, self.fit, self.basis = C.fitted(cache, name)
        self.build = self.person["kind"].get("build", 0.0)
        # Whether cast_hair.py has laid its hair.
        self.laid = bool((self.fit.scan.which >= 0).any())
        held = np.load(os.path.join(cache, "cast", f"{name}-flat.npz"))
        self.places, self.own = held["places"], held["of"]
        self.faces, self.part, self.piece, self.uv = (held[it] for it in ("faces", "part", "piece", "uv"))
        self.sheet = C.Sheet(self.fit.base.quads[self.fit.chosen])
        self.is_sheet = self.own >= 0
        self.spots = self.fit.found(self.places[~self.is_sheet])
        low = self.basis.neck[1] - 0.060
        # As the game has it, where its upper edge reaches further into the neck.
        held = read_part(
            os.path.join(out, f"body-{self.person['sex']}.part"),
            places=("<f4", 3), normals=("<f4", 3), heavier=("<f4", 3), uv=("<f4", 2), openness=("<f4", 1), corners=("<u4", 3),
        )
        self.shoulders = Shoulders(held["places"].astype(float) + self.build * held["heavier"], held["corners"], held, low)
        self.seam = self.seams()
        self.hang()
        self.trimmed()
        self.bared()
        self.bend()

    def of(self, values):
        """What the corners of the base mesh have, for all places of the head."""
        values = np.asarray(values, float)
        result = np.zeros((len(self.places), *values.shape[1:]))
        result[self.is_sheet] = self.sheet.spread(values)[self.own[self.is_sheet]]
        result[~self.is_sheet] = self.fit.of(self.spots, values)
        return result

    def turned(self, ways):
        return ways @ self.fit.turn.T

    def on_body(self, places):
        """Places on the model, but for its neck, where they are on the shared body."""
        return self.turned(places) + self.fit.shift

    def hang(self):
        """Puts it onto the shared body, whose neck it goes on from without a step."""
        fit, basis = self.fit, self.basis
        neck = basis.own_neck.astype(float)
        off = (basis.places + self.build * basis.heavier - self.on_body(fit.now)) * neck[:, None]
        self.above = np.where(self.of(neck) > 0.5, self.of(basis.above), 9.0)
        self.joins = smooth(NECK, 0.006, self.above)
        self.stand = self.on_body(self.places) + self.joins[:, None] * self.of(off)
        self.ended()
        self.tucked()
        # Where hair and ears go on below the border of the face, they stay below it.
        self.under = np.zeros(len(self.places))
        rest = ~self.is_sheet
        within = fit.of(self.spots, np.minimum(fit.border, 1.0)) * fit.chosen[self.spots[0]] * (np.abs(self.spots[2]) < 0.002)
        self.under[rest] = smooth(0.0006, 0.0026, within)
        self.stand -= (0.0007 * self.under)[:, None] * normals_of(self.stand, self.faces)
        self.heavier = self.of(basis.heavier) * self.joins[:, None]
        weights = self.of(basis.weights)
        self.weights = weights / np.maximum(weights.sum(1, keepdims=True), 1e-9)
        self.flat_normals = normals_of(self.places, self.faces)
        self.normals = self.facing()

    def seams(self):
        """How close each place is to where the skin of the face goes on as that of the model."""
        fit = self.fit
        rim = fit.edges[(fit.border[fit.edges] == 0.0).all(1)]
        ends = fit.now[rim]
        steps = np.linspace(0.0, 1.0, 5)[:, None, None]
        far = cKDTree((ends[:, 0] + steps * (ends[:, 1] - ends[:, 0])).reshape(-1, 3)).query(self.places)[0]
        result = smooth(0.014, 0.003, far)
        # Hair and ears stand off it.
        result[~self.is_sheet] *= smooth(0.0028, 0.0010, np.abs(self.spots[2]))
        return result

    def ended(self):
        """Lays the end of the neck just above the skin of the body, and lets it go into that all
        around at the same height."""
        low = np.flatnonzero(self.above < 0.034)
        found = self.shoulders(self.stand[low])
        way = self.shoulders.of(found, "normals")
        way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)
        high = np.einsum("ij,ij->i", self.stand[low] - self.shoulders.of(found, "places"), way)
        above = self.above[low]
        wanted = np.maximum(high, RISES)
        wanted += smooth(0.007, 0.002, above) * (RISES - (RISES + SINKS) * smooth(0.002, -0.009, above) - wanted)
        # The skin of the body ends a little higher up, and from there on nothing tells how high
        # this lies: a jaw right above it would be folded.
        self.stand[low] += ((wanted - high) * smooth(0.024, 0.014, above))[:, None] * way

    def tucked(self):
        """Lets the skin of the nape go in under the end of the hair, which a thick neck would
        stand off from like a collar."""
        if self.person.get("bare neck") or self.laid:
            return
        ear = self.on_body(self.fit.now[[W.EAR[2]]])[0, 2]
        middle = np.array([0.0, ear + 0.010])
        used = np.zeros(len(self.stand), bool)
        used[self.faces] = True
        behind = self.stand[:, 2] < ear - 0.004
        def around(places):
            off = places[:, [0, 2]] - middle
            return np.arctan2(off[:, 0], -off[:, 1]), np.linalg.norm(off, axis=1)
        skin = np.flatnonzero(self.is_sheet & behind)
        hair = np.flatnonzero(~self.is_sheet & used & behind & (self.stand[:, 1] < self.stand[skin, 1].max() + 0.012))
        angle, far = around(self.stand[skin])
        its, reach = around(self.stand[hair])
        steps = np.radians(np.arange(-90.0, 91.0, 6.0))
        low, off = np.full(len(steps), np.nan), np.full(len(steps), np.nan)
        for index, step in enumerate(steps):
            near = np.abs(its - step) < np.radians(5.0)
            if near.sum() < 6:
                continue
            high = self.stand[hair[near], 1]
            low[index] = np.quantile(high, 0.03)
            end = near.copy()
            end[near] = high < low[index] + 0.006
            beside = (np.abs(angle - step) < np.radians(7.0)) & (np.abs(self.stand[skin, 1] - low[index] - 0.003) < 0.006)
            if beside.any():
                off[index] = np.median(far[beside]) - np.median(reach[end]) + 0.0014
        known = np.isfinite(off)
        if not known.any():
            return
        off = ndimage.gaussian_filter1d(np.maximum(np.interp(steps, steps[known], off[known]), 0.0), 1.0, mode="nearest")
        low = ndimage.gaussian_filter1d(np.interp(steps, steps[known], low[known]), 1.0, mode="nearest")
        begin = np.interp(angle, steps, low)
        much = np.interp(angle, steps, off) * smooth(begin - 0.036, begin, self.stand[skin, 1]) * smooth(ear - 0.004, ear - 0.016, self.stand[skin, 2])
        print(f"{self.name}: the nape goes in by up to {1000 * much.max():.1f} mm")
        ways = np.stack([np.sin(angle), np.zeros(len(angle)), -np.cos(angle)], 1)
        self.stand[skin] -= much[:, None] * ways

    def trimmed(self):
        """Cuts strands of hair off that stick out in front of the ears like wires: `trim` says
        around which place on the left, and how far that reaches to each side."""
        if "trim" not in self.person:
            return
        middle, reach = np.array(self.person["trim"], float)
        # The same on the right.
        at = self.stand[self.faces]
        off = np.linalg.norm((np.concatenate([np.abs(at[..., :1]), at[..., 1:]], 2) - middle) / reach, axis=2)
        around = np.flatnonzero((off < 1.6).any(1))
        tried = around[(off[around] < 1.0).all(1) & ~self.is_sheet[self.faces[around]].any(1)]
        far = deep(at[tried], at[around])
        # Places on both sides of a border in the picture are one here.
        same = np.unique(np.round(self.stand, 6), axis=0, return_inverse=True)[1].reshape(-1)
        faces = same[self.faces]
        gone = np.zeros(len(self.faces), bool)
        gone[tried] = far < STRAND
        # Where they begin they are thicker.
        beside = np.zeros(same.max() + 1, bool)
        beside[faces[gone]] = True
        gone[tried] |= beside[faces[tried]].any(1) & (far < 1.6 * STRAND)
        # And nothing may be left in the air.
        piece = F.together(faces[~gone], len(beside))
        size = np.bincount(piece[faces[~gone, 0]], minlength=len(beside))
        gone[tried] |= size[piece[faces[tried, 0]]] < 400
        self.faces, self.part, self.piece, self.uv = (it[~gone] for it in (self.faces, self.part, self.piece, self.uv))

    def bared(self):
        """Shoulders stand off a neck that is thicker than that of the base mesh. For somebody
        without hair there the back of the head comes down onto the skin of the neck instead,
        and ends a little below it."""
        if not self.person.get("bare neck"):
            return
        fit, rest = self.fit, ~self.is_sheet
        ear = self.on_body(fit.now[[W.EAR[2]]])[0, 2]
        behind = lambda places: smooth(ear, ear - 0.012, places[:, 2])
        neck = self.stand[self.is_sheet]
        high = neck[behind(neck) > 0.9, 1].max()
        much = smooth(high + 0.030, high, self.stand[rest, 1]) * behind(self.stand[rest])
        within = np.zeros(len(self.places))
        within[rest] = fit.of(self.spots, np.minimum(fit.border, 1.0)) * fit.chosen[self.spots[0]]
        sides = self.turned(fit.of(self.spots, normals_of(fit.now, fit.triangles)))
        sides /= np.maximum(np.linalg.norm(sides, axis=1, keepdims=True), 1e-9)
        way = -(much * (self.spots[2] + 0.0009 * smooth(0.0, 0.003, within[rest])))[:, None] * sides
        if self.laid:
            # Hair that hangs over the nape goes as far as the skin below it.
            hair = self.fit.scan.which[cKDTree(self.fit.scan.places).query(self.places[rest], workers=4)[1]] >= 0
            far, near = cKDTree(self.places[rest][~hair]).query(self.places[rest][hair], k=8, workers=4)
            share = 1.0 / (far + 0.001) ** 2
            way[hair] = np.einsum("nk,nkx->nx", share, way[~hair][near]) / share.sum(1, keepdims=True)
        self.stand[rest] += way
        far = (within[self.faces].min(1) > 0.006) & (self.stand[self.faces][:, :, 1].max(1) < high)
        kept = self.is_sheet[self.faces].any(1) | ~far
        self.faces, self.part, self.piece, self.uv = (it[kept] for it in (self.faces, self.part, self.piece, self.uv))

    def facing(self):
        """Which way its places face. At the cut through the neck that is what the body's do, and
        where the face ends what those of the whole mould do."""
        normals = normals_of(self.stand, self.faces)
        normals += self.seam[:, None] * (self.turned(self.of(normals_of(self.fit.now, self.fit.triangles))) - normals)
        normals += smooth(0.012, 0.0, self.above)[:, None] * (self.of(self.basis.normals) - normals)
        return normals / np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)

    def bend(self):
        """How each place and its normal move for whatever a face can do."""
        fit, sheet = self.fit, self.sheet
        moves = C.Moves(fit)
        before = sheet.rounded(fit.now, normals_of(fit.now, fit.triangles))
        self.ways, self.leans = [], []
        for way in [*(moves.ways[it] for it in C.SHAPES), moves.rest]:
            after = fit.now + way[:COUNT]
            own = sheet.rounded(after, normals_of(after, fit.triangles)) - before
            result = np.zeros_like(self.places)
            result[self.is_sheet] = own[self.own[self.is_sheet]]
            result[~self.is_sheet] = fit.of(self.spots, way[:COUNT])
            # Hair far off the skin stays where it is.
            result[~self.is_sheet] *= smooth(0.012, 0.004, np.abs(self.spots[2]))[:, None]
            moved = self.turned(result)
            self.ways.append(moved)
            self.leans.append(normals_of(self.stand + moved, self.faces) - normals_of(self.stand, self.faces))
        self.moves = moves
        rest = self.ways.pop()
        self.ways, self.leans = np.stack(self.ways, 1), np.stack(self.leans[:-1], 1)
        # Its lids come down to where they are at rest, and shut from there.
        self.stand = self.stand + rest
        self.ways[:, 0] -= rest
        self.normals = self.facing()
        shut = np.linalg.norm(self.ways[:, 0], axis=1) > 2e-5
        self.leans[:, 0] = np.where(shut[:, None], normals_of(self.stand + self.ways[:, 0], self.faces) - normals_of(self.stand, self.faces), 0.0)
        still = np.linalg.norm(self.ways, axis=2).max(1) < 2e-5
        self.ways[still], self.leans[still] = 0.0, 0.0

    def eyes_of_model(self):
        """Which places of the model belong to its painted eyes."""
        scan, result = self.fit.scan, np.zeros(len(self.fit.scan.places), bool)
        for side, ball in enumerate(self.fit.balls):
            rings = self.fit.base.eyes[side]
            now = self.fit.now
            rim = now[rings[1]]
            turn = np.arctan2(rim[:, 1] - ball.middle[1], rim[:, 0] - ball.middle[0])
            order = np.argsort(turn)
            at = scan.places - ball.middle
            near = np.abs(at).max(1) < 0.022
            own = at[near]
            edge = np.interp(np.arctan2(own[:, 1], own[:, 0]), turn[order], np.hypot(*(rim[order, :2] - ball.middle[:2]).T), period=2 * np.pi)
            off = np.abs(np.linalg.norm(own, axis=1) - ball.size)
            result[np.flatnonzero(near)[(np.hypot(own[:, 0], own[:, 1]) < edge + 0.0002) & (off < 0.0022) & (own[:, 2] > 0.0)]] = True
        return result

    def painted(self):
        """The picture of its skin and hair, that of its finest shape, and how much is hair."""
        fit, scan = self.fit, self.fit.scan
        size = (C.WIDE, C.HIGH)
        face, share = F.drawn(self.uv, size)
        known = face >= 0
        own, s = face[known], share[known]
        much = np.concatenate([1.0 - s.sum(1, keepdims=True), s], 1)
        corners = self.faces[own]
        mix = lambda values: np.einsum("nk,nk...->n...", much, np.asarray(values, float)[corners])
        at = mix(self.places)
        onto = Onto(scan, self.eyes_of_model())
        found = onto(at)
        fine = np.where(self.part[own] == 0, 1.0, 1.4)
        light = F.Picture(scan.picture).at(onto.of(found, scan.uv).astype(np.float32), fine).astype(float)
        side = onto.of(found, scan.normals)
        side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
        self.cover = None
        if self.laid:
            light, side = self.stranded(onto, found, light, side, self.part[own] == 3, own)
        n = mix(self.flat_normals)
        n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        # What lies far off is a fold that the coarser surface does not have.
        steep = (0.45, 0.80)
        bumps = bumps_of(self.places[self.faces], self.uv, own, n, side, smooth(0.0035, 0.0015, found[2]), steep)
        # Where lids and lips meet, nothing of the model may show: they are parted there now.
        close = self.of(self.closeness())
        hidden = mix(close) > 0.5
        inner = self.part[own] == 2
        colours, relief = np.zeros((C.HIGH, C.WIDE, 3)), np.zeros((C.HIGH, C.WIDE, 2))
        colours[known], relief[known] = light, bumps
        sure = known.copy()
        bun = self.below_bun(light, at, own)
        sure[known] = ~hidden & ~inner & ~bun
        colours = F.filled(colours, sure).astype(float)
        relief[known] *= (~hidden & ~inner)[:, None]
        # Along the edges of its pieces both sides have to look the same.
        relief *= smooth(0.5, 4.5, ndimage.distance_transform_edt(known))[..., None]
        # The model has steps between its own triangles.
        of_face = np.isin(self.part[face], (0, 1)) & known
        even = ndimage.gaussian_filter(relief, [0.9, 0.9, 0.0]) / np.maximum(ndimage.gaussian_filter(known.astype(float), 0.9), 0.3)[..., None]
        relief = np.where(of_face[..., None], even, relief)
        self.at, self.much, self.corner, self.drawn, self.known = at, much, corners, own, known
        light = colours[known]
        light = self.lined(light, mix, inner)
        hair, cap = self.hairy(light, mix)
        self.above_drawn = mix(self.above)
        colours[known] = light
        threads = np.zeros(known.shape)
        threads[known] = hair
        Touch(self, colours, relief, threads, mix).all()
        light, hair = self.lone(colours[known], sure[known], at, own, bun), threads[known]
        light = self.blackened(self.greyed(light, hair), hair)
        light, lower = self.matched(light, hair, mix)
        colours[known] = light
        # The skin of the body has no finer shape than that of its surface.
        relief[known] *= smooth(0.001, 0.016, self.above_drawn)[:, None]
        cover = np.zeros(known.shape)
        cover[known] = hair
        pixels = np.concatenate([F.shown(F.filled(colours, known)), 255.0 * F.filled(cover[..., None], known)], 2)
        relief = F.filled(relief, known)
        bumps = np.concatenate([127.5 + 127.5 * np.clip(relief, -1.0, 1.0), np.zeros((*known.shape, 1)), np.full((*known.shape, 1), 255.0)], 2)
        self.cap = cap
        return pixels, bumps, lower

    def stranded(self, onto, found, light, side, rest, drawn):
        """The same for hair that was laid lock by lock: its strands are drawn for this very picture.
        `drawn` are the faces of its pixels."""
        scan = self.fit.scan
        own = onto.of(found, np.concatenate([np.maximum(scan.light, 0.0), (scan.light[:, :1] >= 0.0).astype(float)], 1))
        light = light * (1.0 - own[:, 3:]) + own[:, :3]
        around = scan.which[onto.faces[found[0]]]
        whose = around[np.arange(len(around)), found[1].argmax(1)]
        hair = np.flatnonzero((whose >= 0) & rest)
        strands = H.Strands(np.load(os.path.join(self.cache, "cast", f"{self.name}-model.npz")))
        places = onto.of(found, scan.places)[hair] / scan.unit + scan.zero
        # How far a pixel reaches to the right and down.
        tri, flat = self.places[self.faces[drawn[hair]]], self.uv[drawn[hair]] * [C.WIDE, C.HIGH]
        (a, b), (c, d) = ((it[:, 1] - it[:, 0], it[:, 2] - it[:, 0]) for it in (tri, flat))
        whole = c[:, 0] * d[:, 1] - c[:, 1] * d[:, 0]
        whole = np.where(np.abs(whole) < 1e-3, 1e-3, whole)[:, None]
        wide = [np.clip(it / whole / scan.unit, -0.001, 0.001) for it in (a * d[:, 1:] - b * c[:, 1:], b * c[:, :1] - a * d[:, :1])]
        lit, cover, facing = strands(places, side[hair], around[hair], wide)
        light, side, self.cover = light.copy(), side.copy(), np.where(rest, 0.0, -1.0)
        light[hair] += cover[:, None] * (lit - light[hair])
        side[hair], self.cover[hair] = facing, cover
        # In front of it there are single hairs on the skin.
        bare = np.flatnonzero(whose < 0)
        some, cover, dark = strands.downy(onto.of(found, scan.places)[bare] / scan.unit + scan.zero)
        light[bare[some]] += cover[:, None] * (dark - light[bare[some]])
        return light, side

    def below_bun(self, light, at, own):
        """Where the closest that the model has for the skin of the neck is the hair above it."""
        result = np.zeros(len(at), bool)
        if self.person.get("bun"):
            behind = np.isin(self.part[own], (0, 1)) & (at[:, 2] < self.fit.now[W.EAR[2], 2] - 0.02)
            grey = behind & (light[:, 2] > 0.45 * light[:, 0])
            result[behind] = cKDTree(at[grey]).query(at[behind], distance_upper_bound=0.005)[0] < 0.005
        return result

    def lone(self, light, sure, at, own, bun):
        """Beside some skin lies something else in the picture, or the model has shade or an eye
        there. It gets the colour of the skin next to it in space: small pieces of the lids, that
        are folded away while they are open, and the neck below a bun."""
        skin, piece = np.isin(self.part[own], (0, 1)), self.piece[own]
        largest = np.bincount(piece[skin]).argmax()
        middles = np.array([it.middle for it in self.fit.balls])
        near = np.linalg.norm(at[:, None] - middles[None], axis=2).min(1) < 0.024
        alone = skin & (bun | near & (piece != largest))
        if alone.any():
            around = np.flatnonzero(skin & sure & ~alone)
            far, index = cKDTree(at[around]).query(at[alone], k=16)
            much = 1.0 / (far + 0.0005) ** 2
            light[alone] = np.einsum("nk,nkx->nx", much / much.sum(1, keepdims=True), light[around][index])
        return light

    def closeness(self):
        """Which corners of the base mesh lie where lids touch the eye, or a lip the other one."""
        base, now, result = self.fit.base, self.fit.now, np.zeros(COUNT)
        for rings in base.eyes:
            result[np.concatenate(rings[:2])] = 1.0
        # The shade in the corners of a mouth would come out with them.
        for corner in base.mouth[1][[10, 28]]:
            result = np.maximum(result, smooth(0.0048, 0.0028, np.linalg.norm(now - now[corner], axis=1)))
        result[np.concatenate(base.mouth[:2])] = 1.0
        # Between lips there is a light line, too.
        result[base.mouth[2]] = 0.46
        return result

    def wetness(self):
        """How much the corners of the base mesh shine. The rims of the lids, the lips and all that
        is behind them are wet, and a nose is a little greasy."""
        base, now = self.fit.base, self.fit.now
        result = 0.40 * smooth(0.020, 0.007, np.linalg.norm((now[:COUNT] - now[W.NOSE_TIP]) / [1.0, 1.5, 1.2], axis=1))
        for ring, much in zip(base.mouth, (1.0, 1.0, 0.75, 0.6, 0.5, 0.2)):
            result[ring] = much
        for rings in base.eyes:
            for ring, much in zip(rings, (1.0, 1.0, 0.6)):
                result[ring] = much
        result[base.inside_of(base.mouth[1], base.mouth[0][0])] = 1.0
        return result

    def lined(self, light, mix, inner):
        """Paints the wet rims of the lids, and the inside of lids and mouth."""
        base, now = self.fit.base, self.fit.now
        rim, mouth, deep = np.zeros(COUNT), np.zeros(COUNT), np.zeros(COUNT)
        for rings in base.eyes:
            rim[np.concatenate(rings[:2])] = 1.0
        within = base.inside_of(base.mouth[1], base.mouth[0][0])
        mouth[within] = 1.0
        mouth[base.mouth[1]] = 0.5
        front = now[base.mouth[1], 2].max()
        deep[within] = np.clip((front - now[within, 2]) / 0.016, 0.0, 1.0)
        tone = np.median(light[~inner], 0)
        pink = tone * [1.06, 0.78, 0.78] + [0.03, 0.012, 0.012]
        light = light + (0.55 * smooth(0.35, 0.9, mix(self.of(rim))))[:, None] * (pink - light)
        red, dark = np.array([0.20, 0.058, 0.050]), np.array([0.050, 0.010, 0.009])
        lining = red + mix(self.of(deep))[:, None] * (dark - red)
        # The red of the lower lip goes on over its edge.
        lower = np.zeros(COUNT)
        lower[np.concatenate([base.mouth[it][13:26] for it in (2, 3, 4)])] = 1.0
        self.lip = np.median(light[~inner & (mix(self.of(lower)) > 0.7)], 0)
        light[inner & (mix(self.of(mouth)) > 0.02)] = self.lip
        much = smooth(0.45, 1.0, mix(self.of(mouth)))
        light = light + much[:, None] * (lining - light)
        # The other side of the lids is never seen, but may shine through the smaller pictures.
        back = inner & (mix(self.of(mouth)) < 0.05)
        light[back] = pink
        return light

    def hairy(self, light, mix):
        """How much of each pixel is hair, and which corners belong to a cap."""
        bright = np.cbrt(light @ GREY)
        root = np.cbrt(np.maximum(light, 0.0))
        eyes = 0.5 * (self.fit.balls[0].middle + self.fit.balls[1].middle)
        at = self.at - eyes
        cheeks = (self.part[self.drawn] == 0) & (np.abs(np.abs(at[:, 0]) - 0.038) < 0.012) & (np.abs(at[:, 1] + 0.036) < 0.012)
        skin = np.median(light[cheeks], 0)
        self.skin = skin
        level, warm = np.cbrt(skin @ GREY), (np.cbrt(skin[0]) - np.cbrt(skin[2])) / np.cbrt(skin @ GREY)
        ratio = (root[:, 0] - root[:, 2]) / np.maximum(bright, 0.02) / warm
        # Hair is much darker than skin, or grey: skin in the shade only gets redder.
        hair = np.maximum(smooth(0.66, 0.46, bright / level), smooth(0.72, 0.42, ratio))
        if self.cover is not None:
            hair = np.where(self.cover >= 0.0, self.cover, hair)
        lips = self.of(self.lips())
        hair *= 1.0 - smooth(0.2, 0.7, mix(lips))
        hair[self.part[self.drawn] == 2] = 0.0
        hole = self.nostrils(at)
        hair *= 1.0 - hole
        cap = np.zeros(len(self.places), bool)
        if self.person.get("cap"):
            cap = self.capped(light)
            hair *= 1.0 - smooth(0.3, 0.7, mix(cap.astype(float)))
        self.tone = np.median(light[hair > 0.9], 0) if (hair > 0.9).any() else 0.2 * skin
        return np.clip(hair, 0.0, 1.0), cap

    def lips(self):
        base, result = self.fit.base, np.zeros(COUNT)
        result[np.concatenate(base.mouth[:6])] = 1.0
        return result

    def nostrils(self, at):
        """Dark spots that are no hair: the holes of the nose."""
        eyes = 0.5 * (self.fit.balls[0].middle + self.fit.balls[1].middle)
        below = self.fit.now[W.UNDER_NOSE] - eyes
        return smooth(1.2, 0.8, np.linalg.norm((at - below - [0.0, 0.002, -0.006]) / [0.017, 0.007, 0.012], axis=1))

    def capped(self, light):
        """Which corners of all but the face belong to a cap: what has its colour, and hangs
        together with the top of it."""
        count = len(self.places)
        total = np.stack([np.bincount(self.corner.ravel(), (self.much * light[:, it : it + 1]).ravel(), count) for it in range(3)], 1)
        light = total / np.maximum(np.bincount(self.corner.ravel(), self.much.ravel(), count), 1e-9)[:, None]
        rest = ~self.is_sheet
        crown = rest & (self.places[:, 1] > self.places[:, 1].max() - 0.030)
        seen = look(light)
        middle = np.median(seen[crown], 0)
        like = rest & (np.linalg.norm((seen - middle) * [0.8, 1.6, 1.6], axis=1) < 0.075)
        faces = self.faces[like[self.faces].all(1)]
        piece = F.together(faces, count)
        size = np.bincount(piece[faces[:, 0]], minlength=count)
        cap = like & (piece == size.argmax())
        # Without holes and frayed edges.
        return F.softened(cap.astype(float), self.faces, 6, 0.6) > 0.5

    def greyed(self, light, hair):
        """Hair that turns grey at the temples."""
        much = self.person.get("grey sides", 0.0)
        if not much:
            return light
        eyes = 0.5 * (self.fit.balls[0].middle + self.fit.balls[1].middle)
        at = self.at - eyes
        ear = self.fit.scan.marks["ear left"].mean(0)[0] * self.fit.scan.unit
        side = smooth(0.050, 0.066, np.abs(at[:, 0])) * smooth(0.055, 0.012, at[:, 1]) * smooth(ear - 0.075, ear - 0.020, at[:, 2])
        # In threads that run backwards and a little down.
        along = np.column_stack([at[:, 0] * 160.0, (at[:, 1] + 0.35 * at[:, 2]) * 2100.0, at[:, 2] * 90.0])
        thread = 0.6 * noise(along, 1) + 0.4 * noise(along * [1.0, 2.3, 1.7], 2)
        share = much * side * hair * smooth(0.30, 0.62, thread + 0.25 * (side - 0.5))
        own = light @ GREY
        silver = np.array([0.285, 0.28, 0.27]) * (0.55 + 6.0 * own + 0.5 * thread)[:, None]
        return light + share[:, None] * (silver - light)

    def blackened(self, light, hair):
        """Hair that reads as black from everywhere: cast.json says how bright it may be at most,
        on the head and beside the ears. Brows and what grows below the nose have tones of their own."""
        most = self.person.get("hair")
        if most is None:
            return light
        at = self.at - 0.5 * (self.fit.balls[0].middle + self.fit.balls[1].middle)
        in_front = (np.abs(at[:, 0]) < 0.056) & (at[:, 1] < 0.045) & (at[:, 2] > -0.045)
        own = np.maximum(light @ GREY, 1e-5)
        dark = (most * (1.0 - np.exp(-own / most)))[:, None] * np.array([1.0, 0.95, 0.93])
        return light + (hair * ~in_front)[:, None] * (dark - light)

    def matched(self, light, hair, mix):
        """Its neck in the colour of the body that it stands on, and the skin of that body."""
        basis = self.basis
        lower = F.linear(read_picture(os.path.join(self.out, f"head-{self.person['skin of']}.png"))[HEAD:, :, :3]).astype(float)
        uv = basis.uv.reshape(-1, 2)
        who = basis.kept.reshape(-1)
        near = np.abs(basis.above[who]) < 0.012
        near &= basis.own_neck[who]
        sample = lambda it: it[np.clip((uv[near, 1] * SIDE - HEAD).astype(int), 0, SIDE - HEAD - 1), np.clip((uv[near, 0] * SIDE).astype(int), 0, SIDE - 1)]
        of_body = np.median(sample(lower), 0)
        above = mix(self.above)
        around = (above > 0.004) & (above < 0.040) & (hair < 0.1)
        own = np.median(light[around], 0)
        # The whole body gets the colour of the neck, and its lights and shades stay.
        lower = np.clip(lower * (own / of_body), 0.0, 1.0)
        # Then the neck goes over into it, evenly all around.
        turn = np.arctan2(self.at[:, 0], self.at[:, 2] - self.fit.scan.places[:, 2].mean())
        bins = np.floor((turn / (2 * np.pi) + 0.5) * 24).astype(int) % 24
        table = np.array([np.median(light[around & (bins == it)], 0) if (around & (bins == it)).sum() > 200 else own for it in range(24)])
        table = 0.25 * np.roll(table, 1, 0) + 0.5 * table + 0.25 * np.roll(table, -1, 0)
        place = (turn / (2 * np.pi) + 0.5) * 24 - 0.5
        i = np.floor(place).astype(int)
        s = (place - i)[:, None]
        around = table[i % 24] * (1 - s) + table[(i + 1) % 24] * s
        much = smooth(0.040, 0.0, above)[:, None]
        light = light * (1.0 + much * (own / around - 1.0))
        # At its very end it has the colours that the body has there.
        low = np.flatnonzero(self.above < 0.034)
        column, row = (self.shoulders.of(self.shoulders(self.stand[low]), "uv") * SIDE - 0.5).T
        there = np.zeros((len(self.places), 4))
        there[low] = 1.0
        for it in range(3):
            there[low, it] = ndimage.map_coordinates(lower[..., it], [row - HEAD, column], order=1, mode="nearest")
        there = F.softened(there, self.faces, 3, 0.6)
        there = mix(there[:, :3] / np.maximum(there[:, 3:], 1e-6))
        return light + smooth(0.022, 0.003, above)[:, None] * (there - light), lower


def paint(cache, out, name):
    head = Head(cache, out, name)
    pixels, bumps, lower = head.painted()
    if "pen" in head.person.get("wears", []):
        import cast_things

        head.inks = cast_things.inked(head.known, pixels, bumps)
    F.save(os.path.join(out, f"cast-{name}-colour.png"), pixels)
    F.save(os.path.join(out, f"cast-{name}-bumps.png"), bumps)
    upper = np.broadcast_to(head.skin, (HEAD, SIDE, 3))
    whole = np.concatenate([upper, lower])
    F.save(os.path.join(out, f"cast-{name}.png"), np.concatenate([F.shown(whole), np.zeros((SIDE, SIDE, 1))], 2))
    import cast_finish

    cast_finish.write(head)
