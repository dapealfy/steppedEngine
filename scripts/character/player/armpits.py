"""Brings his armpits down to where they lie on a strong man. On the user's model the cleft between arm and trunk goes
up almost to his collar bones: seen from ahead his arms hang beside him like two poles, and his trunk looks narrow,
however thick his muscles are. On somebody who lifts, the outer edge of the chest runs over into the arm at about the
height of the nipples, the broad muscle of the back does the same behind, and between the two lies a short, shallow
hollow.

Here these are bodies of their own, which go from the trunk into the arm. The skin of the cleft that comes to lie
inside of them is spanned anew between chest and arm like a film, and then goes out to their surface.
"""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))

# On his left side, in metres, with him at rest: where each begins in the trunk and ends in the arm, and at both ends
# how far it reaches up and down and to the front and the back from there. They are as thick as this at so much of
# PLAYER_BULK, and with none at all by so much of it thinner.
FULL, THINNER = 1.5, 0.20
FOLDS = [
    ((0.105, -0.072, 1.312), (0.216, -0.038, 1.326), (0.040, 0.028), (0.034, 0.028)),  # the edge of the chest
    ((0.115, -0.068, 1.345), (0.214, -0.048, 1.356), (0.030, 0.024), (0.028, 0.024)),  # and what lies above it
    ((0.120, 0.060, 1.275), (0.214, 0.022, 1.318), (0.040, 0.030), (0.036, 0.028)),  # the broad back
    ((0.125, 0.060, 1.325), (0.214, 0.030, 1.338), (0.034, 0.028), (0.030, 0.028)),  # and what lies above it
    ((0.130, 0.000, 1.330), (0.214, 0.000, 1.334), (0.034, 0.050), (0.030, 0.045)),  # the hollow between them
]
# A line in the shoulder, from the chest to the arm: all of the new surface lies around it.
LINE = np.array([(0.100, 0.0, 1.350), (0.230, 0.0, 1.354)])
# Over how many metres they go over into each other and into his skin, and twice how far chest and arm are apart where
# the hollow between them ends.
SOFT, GAP = 0.022, 0.024
# So many corners beside the new surface give way when those on it spread out, so many times they do, and so often
# they are evened out at the end.
BESIDE, ROUNDS, LAST = 8, 20, 6


def far_from(p, fold):
    """How far places are from the surface of one of these bodies, less than 0 inside of it."""
    a, b, first, last = (np.array(it) for it in fold)
    way = b - a
    share = np.clip((p - a) @ way / (way @ way), 0, 1)[:, None]
    along = unit(way)
    up = unit(np.array([0, 0, 1.0]) - along * along[2])
    ahead = np.cross(up, along)
    size = first + (last - first) * share
    d = p - a - share * way
    long = np.linalg.norm(d, axis=1)
    scaled = np.sqrt((d @ up / size[:, 0]) ** 2 + ((d @ ahead) ** 2 + (d @ along) ** 2) / size[:, 1] ** 2)
    return np.where(scaled > 1e-6, long * (1 - 1 / np.maximum(scaled, 1e-6)), -size.min(1))


def nearest(tree, places):
    """How far a skin is from places, less than 0 behind it, and which of its triangles is the closest."""
    far, which = np.empty(len(places)), np.empty(len(places), int)
    for i, p in enumerate(places.tolist()):
        at, way, which[i], off = tree.find_nearest(Vector(p))
        far[i] = off if (Vector(p) - at).dot(way) >= 0 else -off
    return far, which


def joined(a, b, soft):
    """How far it is to two bodies that go over into each other softly."""
    near = np.maximum(soft - np.abs(a - b), 0) / np.maximum(soft, 1e-9)
    return np.minimum(a, b) - near * near * soft / 4


class Side:
    """The skin around one armpit, seen as if it was the left one."""

    def __init__(self, places, triangles, arms, sign, much):
        self.sign = np.array([sign, 1.0, 1.0])
        thick = 1 - THINNER * (1 - much / FULL)
        self.folds = [(a, b, thick * np.array(first), thick * np.array(last)) for a, b, first, last in FOLDS]
        p = places * self.sign
        here = (p[:, 0] > 0.04) & (p[:, 0] < 0.34) & (p[:, 2] > 1.05) & (p[:, 2] < 1.50)
        self.ids = np.flatnonzero(here)
        number = np.full(len(p), -1)
        number[self.ids] = np.arange(len(self.ids))
        self.t = number[triangles[here[triangles].all(1)]][:, :: int(sign)]
        self.p, self.n = p[self.ids], len(self.ids)
        self.e, count = np.unique(np.sort(np.concatenate([self.t[:, [0, 1]], self.t[:, [1, 2]], self.t[:, [2, 0]]]), 1), axis=0, return_counts=True)
        self.many = np.maximum(np.bincount(self.e.ravel(), minlength=self.n), 1)[:, None]
        self.rim = np.bincount(self.t.ravel(), minlength=self.n) == 0
        self.rim[self.e[count == 1].ravel()] = True
        # Chest and arm by themselves: they lie so close together that each has to be asked alone.
        own = arms[self.ids][self.t].mean(1) > 0.5
        with_ = [np.bincount(self.t[it].ravel(), minlength=self.n) > 0 for it in (~own, own)]
        self.cleft = with_[0] & with_[1]
        # Beyond the line where one is cut off the other nobody can tell its inside from its outside.
        self.parts = [(BVHTree.FromPolygons(self.p.tolist(), self.t[it].tolist()), self.cleft[self.t[it]].any(1)) for it in (~own, own)]

    def around(self, x):
        """The mean of the neighbours of every corner."""
        a, b = self.e.T
        return np.stack([np.bincount(a, x[b, c], self.n) + np.bincount(b, x[a, c], self.n) for c in range(x.shape[1])], 1) / self.many

    def far(self, q):
        """How far places are from the skin as it is to be, less than 0 inside of him."""
        both = []
        for tree, cut in self.parts:
            far, which = nearest(tree, q)
            both.append(np.where(cut[which], np.abs(far), far))
        out = joined(*both, GAP * (1 - ramp(q[:, 2], 1.300, 1.335)))
        folds = far_from(q, self.folds[0])
        for it in self.folds[1:]:
            folds = joined(folds, far_from(q, it), SOFT)
        return joined(out, folds, SOFT)

    def between(self, x, free):
        """The free corners get what lies evenly between all others."""
        x = x.copy()
        flat = lambda y: self.many * (y - self.around(y)) * free[:, None]
        r = -flat(x)
        z = r / self.many
        q, now = z.copy(), (r * z).sum(0)
        for _ in range(1500):
            pull = flat(q)
            step = now / np.maximum((q * pull).sum(0), 1e-30)
            x += step * q
            r -= step * pull
            z = r / self.many
            new = (r * z).sum(0)
            if new.max() < 1e-13:
                break
            q, now = z + new / np.maximum(now, 1e-30) * q, new
        return x

    def out(self, p, free):
        """The free corners go straight away from the line in his shoulder until they lie on the new surface. No step is
        longer than the surface is away."""
        ids = np.flatnonzero(free)
        along = unit(LINE[1] - LINE[0])
        way = p[ids] - LINE[0]
        way = unit(way - (way @ along)[:, None] * along)
        q = p.copy()
        for _ in range(16):
            q[ids] -= way * np.clip(0.95 * self.far(q[ids]), -0.02, 0.02)[:, None]
        return q

    def back(self, p, free, times, step=0.0005):
        """Corners that lie close to the new surface go straight onto it."""
        ids = np.flatnonzero(free)
        at = p[ids]
        for _ in range(times):
            off = self.far(at)
            way = np.stack([(self.far(at + step * it) - off) / step for it in np.eye(3)], 1)
            at -= way * np.clip(off / np.maximum((way * way).sum(1), 0.25), -0.005, 0.005)[:, None]
        q = p.copy()
        q[ids] = at
        return q


def lowered(places, triangles, arms, much):
    """The same skin with lower armpits. `arms` is how much of each place his arms hold, and `much` is PLAYER_BULK."""
    out = places.copy()
    for sign in (1.0, -1.0):
        side = Side(places, triangles, arms, sign, much)
        free = (side.far(side.p) < -0.0003) & ~side.rim
        p = side.out(side.between(side.p, free), free)
        # Then all of it spreads out evenly over the new surface, and the skin beside it gives way a little. What goes
        # on in the same direction for a while gets there far sooner.
        share, ring = np.where(free, 1.0, 0.0)[:, None], free
        for _ in range(BESIDE):
            ring = (side.around(ring[:, None].astype('f8'))[:, 0] > 0) | ring
            share += ring[:, None] * (~free)[:, None] / (BESIDE + 1)
        share[side.rim] = 0
        going, speed = share[:, 0] > 0, np.zeros((side.n, 3))
        for turn in range(ROUNDS):
            for _ in range(8):
                speed = 0.9 * speed + 0.35 * share * (side.around(p) - p)
                p += speed
            p = side.back(p, going, 1 if turn < ROUNDS - 1 else 4)
        # Where chest and arm come together the surface has an edge: it gets as soft as skin is.
        for _ in range(LAST):
            p += 0.5 * share * (side.around(p) - p)
        off = np.abs(side.far(p[going]))
        out[side.ids] = p * side.sign
        print('armpit: the cleft went up to', np.round(side.p[free, 2].max(), 3), '; corners that moved', int(free.sum()), 'off the new surface by mm, half of them and most', np.round(1000 * np.percentile(off, [50, 100]), 2))
    return out
