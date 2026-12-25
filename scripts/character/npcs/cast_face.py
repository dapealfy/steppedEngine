"""Lays a face that can move onto the head and shoulders of somebody that Tripo made.

The base mesh of MakeHuman has lids, lips, the inside of a mouth, teeth, and shapes for what a
face can do (all of it CC0). Here its face is moulded onto the surface of a model, so that lids
end where the eyes of the model begin, and lips meet where its lips meet. What it needs to know
for that stands in cast.json: some places that a person has pointed out in pictures of the model.

Lengths are in metres once a model is `Scan`ned: y up, z ahead, x to the left of the person.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

from match import B, COUNT, NAMES, Evener, normals_of, smooth

# The main character's face: from eye to eye, from there down to the mouth and to the chin, and
# across the cheekbones, and how much of it others may have. Matches heads.py.
FACE = np.array([0.0704, 0.0735, 0.130, 0.1495])
LARGE = {"male": 0.925, "female": 0.91}

# Rings of the base mesh around the left eye, from inside of the lid outwards, each given by
# two corners above the middle of it: where the inside begins, both edges of the lid's rim, and
# what follows on the skin.
EYE_RINGS = ((7748, 7747), (13352, 13353), (6785, 6784), (11465, 11466), (6787, 6786), (6789, 6788))
# The same around the lips: inside, where they meet, and on the skin up to around the red.
MOUTH_RINGS = ((520, 7267), (474, 7229), (468, 7224), (509, 7257), (467, 7223), (466, 7222), (455, 7214), (362, 7118))
# Corners of a ring around an eye: at the temple and at the nose, counted along the ring.
OUTER, INNER = 7, 22
# Where the left ear begins: above, in front of its hole, and at its lobe.
EAR = (12048, 12055, 12349)
NOSE_TIP, UNDER_NOSE, CHIN, CHIN_TIP, BRIDGE = 297, 5342, 732, 5211, 135


class Base:
    """The head of the base mesh, with the parts of it that move."""

    def __init__(self, sex, years, muscle=0.5, weight=0.5):
        self.base = base = B.Base()
        self.shares = B.build(base, sex, years, dict(asian=1.0), muscle=muscle, weight=weight, height=0.5, proportions=0.5)
        self.places = base.moved(self.shares) * 0.1
        faces, corners = base.faces_of("body")
        quads, flat = np.array(faces), np.array(corners)
        neck = self.places[CHIN, 1] - 0.075
        kept = self.places[quads][:, :, 1].min(1) > neck
        self.quads, self.flat = quads[kept], base.uv[flat[kept]]
        self.near, self.around = {}, {}
        for index, quad in enumerate(quads.tolist()):
            for it in range(4):
                a, b = quad[it], quad[(it + 1) % 4]
                self.near.setdefault(a, set()).add(b)
                self.near.setdefault(b, set()).add(a)
                self.around.setdefault(a, set()).add(index)
        flip = base.places[:COUNT] * [-1.0, 1.0, 1.0]
        self.other = nearest(base.places[:COUNT], flip)[1][:, 0]
        left = [self.ring(*it) for it in EYE_RINGS]
        self.eyes = [left, [self.other[it] for it in left]]
        self.mouth = [self.ring(*it) for it in MOUTH_RINGS]

    def ring(self, a, b):
        """All corners of a ring that goes through two of them, in its order."""
        result = [a, b]
        while True:
            u, v = result[-2:]
            ahead = [it for it in self.near[v] if it != u and not self.around[u] & self.around[v] & self.around[it]]
            if ahead == [a]:
                return np.array(result)
            assert len(ahead) == 1 and len(result) < 200, f"no ring through {a} and {b}"
            result.append(ahead[0])

    def inside_of(self, ring, begin):
        """All corners on one side of a ring, beginning from one of them."""
        wall, seen, todo = set(ring.tolist()), {begin}, [begin]
        while todo:
            for it in self.near[todo.pop()]:
                if it not in seen and it not in wall:
                    seen.add(it)
                    todo.append(it)
        return np.array(sorted(seen))

    def shape(self, name):
        """How far one of its shapes moves each corner, in metres."""
        result = np.zeros_like(self.places)
        rows, moves = self.base.shape(name)
        result[rows] = moves * 0.1
        return result


def nearest(places, wanted, count=1):
    """How far the closest places are from each wanted one, and which they are."""
    try:
        from scipy.spatial import cKDTree

        far, index = cKDTree(places).query(wanted, k=count)
        return np.asarray(far).reshape(len(wanted), count), np.asarray(index).reshape(len(wanted), count)
    except ImportError:
        from mathutils.kdtree import KDTree

        tree = KDTree(len(places))
        for index, it in enumerate(places.tolist()):
            tree.insert(it, index)
        tree.balance()
        found = [tree.find_n(it, count) for it in np.asarray(wanted).tolist()]
        return np.array([[it[2] for it in row] for row in found]), np.array([[it[1] for it in row] for row in found])


class Scan:
    """The surface of a model from Tripo in metres, with what was pointed out on it."""

    def __init__(self, held, person, sex):
        self.marks = {name: np.array(at, float) for name, at in person["marks"].items()}
        self.unit = self.size_of(sex)
        eyes = 0.5 * (self.marks["iris left"] + self.marks["iris right"])[:2]
        self.zero = np.array([eyes[0], eyes[1], 0.0])
        self.places = (held["places"].astype(float) - self.zero) * self.unit
        self.normals = held["normals"].astype(float)
        self.uv, self.faces, self.picture = held["uv"], held["faces"], held["picture"]
        # On heads that cast_blend.py has made: the colours of corners that the picture does not have, and
        # to which lock of their hair each belongs, or -1 for skin.
        self.light = held["light"].astype(float) if "light" in held else np.full((len(self.places), 3), -1.0)
        self.which = held["which"].astype(int) if "which" in held else np.full(len(self.places), -1)
        # Only what can be seen from in front is needed for the face.
        ahead = np.flatnonzero((self.places[:, 2] > np.percentile(self.places[:, 2], 35)) & (self.normals[:, 2] > -0.6) & (self.places[:, 1] > -0.17) & (self.which < 0))
        self.ahead, self.front, self.sides = ahead, self.places[ahead], self.normals[ahead]
        self.tall = nearest_flat(self.front[:, :2])
        self.around, self.arounds = self.front, self.sides
        self.laid = bool((self.which >= 0).any())
        if self.laid:
            # Below hair that was laid the neck is as clean behind as it is in front.
            self.edge = held["lock edge"]
            x, y, z = self.places.T
            ears = (np.abs(x) > 0.055) & (z > -0.052) & (np.abs(y + 0.021) < 0.042)
            out = x * self.normals[:, 0] + (z + 0.022) * self.normals[:, 2] > 0.2 * np.hypot(x, z + 0.022)
            behind = np.flatnonzero((self.which < 0) & (z + 0.022 < -0.09 * np.abs(x)) & (y < 0.030) & (y > -0.17) & ~ears & out)
            self.around, self.arounds = np.concatenate([self.front, self.places[behind]]), np.concatenate([self.sides, self.normals[behind]])

    def below_hair(self, places):
        """How many degrees above the line where laid hair begins some places are, as seen from the middle
        of the head."""
        off = places / self.unit + self.zero - [0.0, 0.030, -0.018]
        around, up = np.degrees(np.arctan2(off[:, 0], off[:, 2])), np.degrees(np.arctan2(off[:, 1], np.hypot(off[:, 0], off[:, 2])))
        return up - np.interp(around, *self.edge)

    def size_of(self, sex):
        """How many metres a unit of the model is, so that the face gets its right size."""
        at = self.marks
        eyes = 0.5 * (at["iris left"] + at["iris right"])
        mouth = 0.5 * (at["mouth left"] + at["mouth right"])
        own = [np.linalg.norm((at["iris left"] - at["iris right"])[:2]), eyes[1] - mouth[1], eyes[1] - at["chin"][1], at["cheeks"][1] - at["cheeks"][0]]
        return LARGE[sex] / np.sort(np.array(own) / FACE)[1:3].mean()

    def at(self, spot):
        """A place that was pointed out, in metres as seen from in front."""
        return (np.asarray(spot, float)[..., :2] - self.zero[:2]) * self.unit

    def hit(self, flat, wide=0.0006):
        """What one sees from in front there: how far ahead the surface is."""
        flat = np.atleast_2d(flat)
        far, index = self.tall(flat, 24)
        deep = self.front[index, 2]
        good = (far < wide) & (self.sides[index, 2] > 0.02)
        best = np.where(good, deep, -9.0).max(1)
        return np.where(best > -8.0, best, deep[:, 0])


    def beside(self, place, side):
        """What one sees there from the side: the outermost place so high and so far ahead."""
        away = np.hypot(self.places[:, 1] - place[1], self.places[:, 2] - place[2])
        away = np.where((self.places[:, 0] * side > 0.0) & (self.which < 0), away, 9.0)
        near = np.flatnonzero(away < max(0.0015, away.min() + 0.0005))
        return np.array([side * np.abs(self.places[near, 0]).max(), place[1], place[2]])


def nearest_flat(points):
    from scipy.spatial import cKDTree

    tree = cKDTree(points)
    return lambda wanted, count: tree.query(wanted, k=count)


def curve(points, count=200):
    """A smooth line through some points, as many close ones on it."""
    points = np.asarray(points, float)
    long = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))])
    from_, slopes = long, np.gradient(points, long, axis=0)
    at = np.linspace(0.0, long[-1], count)
    index = np.clip(np.searchsorted(from_, at, "right") - 1, 0, len(points) - 2)
    step = (from_[index + 1] - from_[index])[:, None]
    t = ((at - from_[index])[:, None]) / step
    a, b, u, v = points[index], points[index + 1], slopes[index] * step, slopes[index + 1] * step
    return a * (2 * t**3 - 3 * t**2 + 1) + u * (t**3 - 2 * t**2 + t) + b * (3 * t**2 - 2 * t**3) + v * (t**3 - t**2)


def along(line, shares):
    """The places on a line after such shares of its length."""
    long = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    return np.stack([np.interp(np.asarray(shares) * long[-1], long, line[:, it]) for it in range(line.shape[1])], 1)


def shares_of(places):
    long = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(places, axis=0), axis=1))])
    return long / long[-1]


class Ball:
    """An eyeball: a sphere whose front is where the model has its eye."""

    def __init__(self, scan, upper, lower, iris, side):
        # What lies well between the lids is the eye.
        x, y = scan.front[:, 0], scan.front[:, 1]
        high, low = np.interp(x, upper[:, 0], upper[:, 1], -9.0, -9.0), np.interp(x, lower[:, 0], lower[:, 1], 9.0, 9.0)
        within = (y < high - 0.0012) & (y > low + 0.0012) & (scan.sides[:, 2] > 0.3)
        seen = scan.front[within]
        outermost = scan.hit(seen[:, :2])
        seen = seen[seen[:, 2] > outermost - 0.0006]
        wide = np.linalg.norm(upper[-1] - upper[0])
        self.size = float(np.clip(0.425 * wide, 0.0112, 0.0128))
        middle = seen[np.hypot(seen[:, 0] - iris[0], seen[:, 1] - iris[1]) < 0.0045]
        # Its middle lies behind the middle of the opening, a little towards the iris.
        flat = 0.5 * (0.5 * (upper[0] + upper[-1]) + 0.25 * (along(upper, [0.5])[0] + along(lower, [0.5])[0]) * 2.0)
        flat = 0.35 * flat + 0.65 * iris[:2]
        rise = np.sqrt(np.maximum(self.size**2 - (seen[:, 0] - flat[0]) ** 2 - (seen[:, 1] - flat[1]) ** 2, 0.0))
        self.middle = np.array([flat[0], flat[1], float(np.median(seen[:, 2] - rise))])
        self.seen, self.iris, self.side = len(seen), iris, side
        self.off = float(np.std(seen[:, 2] - rise))
        self.front = float(np.median(middle[:, 2])) if len(middle) else self.middle[2] + self.size

    def deep(self, flat, over=0.0):
        """How far ahead its surface lies there."""
        size = self.size + over
        return self.middle[2] + np.sqrt(np.maximum(size**2 - ((flat - self.middle[:2]) ** 2).sum(-1), 0.0))


def lids(base, scan, side):
    """Where the rings of the lids around an eye go: corners, places, and the eyeball."""
    name = "left" if side == 0 else "right"
    upper, lower = curve(scan.at(scan.marks[f"upper {name}"])), curve(scan.at(scan.marks[f"lower {name}"]))
    if side:
        upper[:, 0] *= -1.0
        lower[:, 0] *= -1.0
    iris = scan.at(scan.marks[f"iris {name}"])
    flip = np.array([-1.0, 1.0]) if side else np.ones(2)
    ball = Ball(scan, upper * flip if not side else (upper * flip)[::-1], lower * flip if not side else (lower * flip)[::-1], iris, side)
    rings = base.eyes[side]
    count = len(rings[0])
    above = [(INNER + it) % count for it in range(count - INNER + OUTER + 1)]
    below = [INNER - it for it in range(INNER - OUTER + 1)]
    corners, places = [], []

    def put(ring, order, flat, deep):
        corners.append(ring[order])
        places.append(np.column_stack([flat * flip, deep]))

    middle = 0.5 * (along(upper, [0.5])[0] + along(lower, [0.5])[0])
    for line, order, is_low in ((upper, above, False), (lower, below, True)):
        share = shares_of(base.places[rings[2][order], :2])
        on = along(line, share)
        bow = np.sin(np.pi * share)[:, None]
        away = np.array([0.0, -1.0 if is_low else 1.0])
        # The outer edge of the rim lies on the skin, the inner one touches the eye.
        rim = on + away * bow * (0.0012 if is_low else 0.0004)
        skin = scan.hit((rim + away * bow * 0.0006) * flip)
        ball_at = ball.deep(on * flip, 0.0004)
        outer = np.maximum(skin, ball.deep(rim * flip, 0.0011))
        inner = np.minimum(ball_at, outer - 0.0003)
        ends = slice(None) if not is_low else slice(1, -1)
        put(rings[2], np.array(order)[ends], rim[ends], outer[ends])
        put(rings[1], np.array(order)[ends], (on + away * bow * 0.0002)[ends], inner[ends])
        # Further in it goes around the eye.
        hidden = on + (on - middle) * [0.06, 0.0] + away * (0.0006 + 0.0032 * bow)
        put(rings[0], np.array(order)[ends], hidden[ends], ball.deep(hidden * flip, 0.0003)[ends])
    return np.concatenate(corners), np.concatenate(places), ball


def lips(base, scan):
    """Where the rings of the lips go: corners, places and how strongly."""
    line, top, low = (curve(scan.at(scan.marks[it])) for it in ("lips", "lip top", "lip low"))
    ring = base.mouth[1]
    above, below = [*range(28, 38), *range(0, 11)], list(range(28, 9, -1))
    corners, places, much = [], [], []
    deep = scan.hit(line, 0.0009)
    deep = np.convolve(np.pad(deep, 6, mode="edge"), np.ones(13) / 13.0, mode="valid")
    # The corners of a mouth lie a little deeper than what is around them.
    deep -= 0.0016 * np.abs(np.linspace(-1.0, 1.0, len(deep))) ** 10
    for order, shift in ((above, 0.00006), (below, -0.00006)):
        share = shares_of(base.places[ring[order], :2])
        on = along(np.column_stack([line, deep]), share)
        on[:, 1] += shift * np.sin(np.pi * share)
        ends = slice(None) if shift > 0 else slice(1, -1)
        corners.append(ring[order][ends])
        places.append(on[ends])
        much.append(np.full(len(on[ends]), 1.0))
    for order, border in ((above, top), (below, low)):
        own = base.mouth[5][order]
        on = along(border, shares_of(base.places[own, :2]))
        corners.append(own[2:-2])
        places.append(np.column_stack([on, scan.hit(on)])[2:-2])
        much.append(np.full(len(on) - 4, 0.25))
    return np.concatenate(corners), np.concatenate(places), np.concatenate(much)


def warp(known, wanted, places, soft=0.0):
    """Moves places as some known ones among them move, and all others smoothly with them."""
    count = len(known)
    far = np.linalg.norm(known[:, None] - known[None], axis=2)
    side = np.column_stack([np.ones(count), known])
    matrix = np.block([[far - soft * np.eye(count), side], [side.T, np.zeros((4, 4))]])
    answer = np.linalg.solve(matrix, np.concatenate([wanted - known, np.zeros((4, 3))]))
    result = places.astype(float).copy()
    for begin in range(0, len(places), 4000):
        part = places[begin : begin + 4000]
        away = np.linalg.norm(part[:, None] - known[None], axis=2)
        result[begin : begin + 4000] += away @ answer[:count] + np.column_stack([np.ones(len(part)), part]) @ answer[count:]
    return result


def alike(known, wanted):
    """The turn, the size and the shift that bring some places as close to others as can be."""
    a, b = known.mean(0), wanted.mean(0)
    u, s, v = np.linalg.svd((wanted - b).T @ (known - a))
    flip = np.diag([1.0, 1.0, np.sign(np.linalg.det(u @ v))])
    turn = u @ flip @ v
    size = np.trace(np.diag(s) @ flip) / ((known - a) ** 2).sum()
    return lambda it: size * (it - a) @ turn.T + b, size


class Fit:
    """The face of the base mesh on somebody."""

    def __init__(self, base, scan):
        self.base, self.scan = base, scan
        self.triangles = np.concatenate([base.quads[:, [0, 1, 2]], base.quads[:, [0, 2, 3]]])
        self.used = np.unique(base.quads)
        self.balls, self.fixed, self.at = [], [], []
        for side in range(2):
            corners, places, ball = lids(base, scan, side)
            self.balls.append(ball)
            self.fixed.append(corners)
            self.at.append(places)
        corners, places, much = lips(base, scan)
        self.lid_count = sum(len(it) for it in self.fixed)
        self.fixed.append(corners)
        self.at.append(places)
        strong = [np.ones(self.lid_count), much]
        for corner, place, share in self.spots():
            self.fixed.append(np.array([corner]))
            self.at.append(place[None])
            strong.append(np.array([share]))
        alone = np.arange(sum(len(it) for it in strong)) >= self.lid_count + len(much)
        self.fixed, self.at, self.strong = np.concatenate(self.fixed), np.concatenate(self.at), np.concatenate(strong)
        self.fixed, first = np.unique(self.fixed, return_index=True)
        self.at, self.strong, self.alone = self.at[first], self.strong[first], alone[first]
        self.closed()

    def spots(self):
        """Single places that were pointed out: corner, place and how strongly."""
        base, scan = self.base, self.scan
        P = base.places
        on = lambda flat: np.array([*flat, float(scan.hit(flat)[0])])
        yield NOSE_TIP, on(scan.at(scan.marks["nose tip"])), 0.5
        yield UNDER_NOSE, on(scan.at(scan.marks["nose low"])), 0.5
        yield BRIDGE, on(scan.at(scan.marks["bridge"])), 0.4
        normals = normals_of(P[:COUNT], self.triangles)
        tip = P[NOSE_TIP]
        wing = np.flatnonzero((np.abs(P[:COUNT, 1] - tip[1] + 0.006) < 0.006) & (P[:COUNT, 2] > tip[2] - 0.022) & (P[:COUNT, 2] < tip[2] - 0.008) & (P[:COUNT, 0] > 0.010) & (P[:COUNT, 0] < 0.024))
        wing = wing[normals[wing, 0].argmax()]
        for corner, name, way in ((wing, "nose left", -1.0), (base.other[wing], "nose right", 1.0)):
            flat = scan.at(scan.marks[name])
            yield corner, np.array([*flat, float(scan.hit(flat + [way * 0.0008, 0.0])[0])]), 0.4
        chin = scan.at(scan.marks["chin"])
        yield CHIN, np.array([*chin, float(scan.hit(chin + [0.0, 0.0015])[0]) - 0.002]), 0.4
        for side in range(2):
            for corner, (ahead, up) in zip(EAR, scan.marks[("ear left", "ear right")[side]]):
                place = np.array([0.0, (up - scan.zero[1]) * scan.unit, ahead * scan.unit])
                yield (base.other[corner] if side else corner), scan.beside(place, 1.0 - 2.0 * side), 0.45
        brow = np.array([6983, 6980, 6979, 6981, 6999, 7024])
        for name, own in (("brow left", brow), ("brow right", base.other[brow])):
            line = curve(scan.at(scan.marks[name]))
            for corner, flat in zip(own, along(line, np.linspace(0.04, 0.96, len(brow)))):
                yield corner, on(flat), 0.15

    def closed(self):
        """What lies inside, where the surface of a model says nothing."""
        base = self.base
        within = [base.inside_of(base.mouth[1], base.mouth[0][0])]
        for rings in base.eyes:
            within.append(base.inside_of(rings[1], rings[0][0]))
        self.inside = np.zeros(COUNT, bool)
        self.inside[np.concatenate(within)] = True

    def mould(self, rounds=(4.0, 2.0, 1.0, 0.5, 0.25, 0.12, 0.06, 0.04), tell=False, body=None):
        """Moves it onto the surface of the model. `body` are the places of the shared body, if the skin
        behind the ears is known, too."""
        base = self.base
        firm = self.strong >= 0.4
        begin, _ = alike(base.places[self.fixed[firm]], self.at[firm])
        everything = begin(base.places)
        self.everything = warp(everything[self.fixed[firm]], self.at[firm], everything, 0.0004)
        calm = self.calm = self.calmness()
        now = self.everything[:COUNT].copy()
        if body is not None:
            # Far behind the face that is only a guess, and the body that it stands on a better one.
            known = self.used[(now[self.used, 2] > 0.0) & (now[self.used, 1] > now[CHIN, 1]) & (normals_of(now, self.triangles)[self.used, 2] > 0.0)]
            begin = alike(body[known], now[known])[0](body)
            much = smooth(85.0, 110.0, np.degrees(np.arctan2(np.abs(begin[:, 0]), begin[:, 2] + 0.022)))
            now += much[:, None] * (begin - now)
        evener = Evener(self.triangles, COUNT)
        far = 0.014
        for step, stiff in enumerate(rounds):
            much = calm + (1.0 - calm) * smooth(0.1, 1.0, stiff)
            # Single places only lead the way, or there would be a dent at each of them.
            strong = np.where(self.alone, smooth(0.1, 2.0, stiff), 1.0) * self.strong
            led = strong > 0.01
            now, off, sure = self.closer(now, self.triangles, self.used, evener, stiff, far, much, (self.fixed[led], self.at[led], strong[led]), self.inside)
            if tell:
                print(f"  round {step + 1}: {off:.2f} mm off, {sure:.2f} sure", flush=True)
            far = max(0.8 * far, 0.005)
        now = self.unfolded(now)
        # What lies behind the lips goes on from them.
        for ring, before, back in ((0, 1, 0.0012),):
            own, lip = base.mouth[ring], base.mouth[before]
            now[own] = now[lip] + (self.everything[own] - self.everything[lip]) + [0.0, 0.0, -back]
        self.now = self.tucked(now)
        return self.now

    def unfolded(self, now):
        """Where the coarse face folded over in a deep crease, its corners go to the middle of
        those around them, until it lies flat."""
        evener = Evener(self.triangles, COUNT)
        degree = np.maximum(evener.degree, 1.0)[:, None]
        free = np.zeros(COUNT, bool)
        free[self.used] = True
        # Ears are none of its business.
        free &= (self.calm > 0.95) & ~self.inside & (now[:, 2] > -0.025)
        now = now.copy()
        for _ in range(60):
            a, b, c = (now[self.triangles[:, it]] for it in range(3))
            sides = np.cross(b - a, c - a)
            sides /= np.maximum(np.linalg.norm(sides, axis=1, keepdims=True), 1e-15)
            around = normals_of(now, self.triangles)
            for _ in range(3):
                around = around + evener.around(around) / degree
                around /= np.maximum(np.linalg.norm(around, axis=1, keepdims=True), 1e-12)
            folded = np.einsum("ij,ij->i", sides, around[self.triangles].mean(1)) < 0.25
            corners = np.unique(self.triangles[folded & free[self.triangles].all(1)])
            if not len(corners):
                break
            now[corners] += 0.6 * (evener.around(now) / degree - now)[corners]
        return now

    def tucked(self, now):
        """Behind the corners of the mouth its inside goes back at once, and so it does behind the
        cheeks. Otherwise some of it would come out when they move."""
        base = self.base
        within = base.inside_of(base.mouth[1], base.mouth[0][0])
        now = now.copy()
        far, _ = nearest(now[base.mouth[1]], now[within], 1)
        now[within] += smooth(0.004, 0.013, far.reshape(-1))[:, None] * (now[within] * [-0.12, 0.0, 0.0] + [0.0, 0.0, -0.0050])
        for corner, side in ((10, 1.0), (28, -1.0)):
            far = np.linalg.norm(now[within] - now[base.mouth[1][corner]], axis=1)
            now[within] += smooth(0.011, 0.002, far)[:, None] * [-0.0022 * side, 0.0, -0.0036]
        return now

    def calmness(self):
        """Where skin has folds that such a coarse face can't follow, and has to stay smooth:
        around the eyes and at the corners of the mouth. There it is 0, and 1 everywhere else."""
        base = self.base
        calm = np.ones(COUNT)
        for rings in base.eyes:
            away = np.linalg.norm((base.places[:COUNT] - base.places[rings[2]].mean(0)) / [0.026, 0.017, 0.030], axis=1)
            calm = np.minimum(calm, smooth(0.75, 1.15, away))
        for middle in base.places[base.mouth[1][[10, 28]]]:
            calm = np.minimum(calm, smooth(0.5, 1.2, np.linalg.norm(base.places[:COUNT] - middle, axis=1) / 0.009))
        return calm

    def closer(self, now, triangles, used, evener, stiff, far, share, fixed=None, free=None):
        """One step of a surface towards that of the model."""
        scan = self.scan
        normals = normals_of(now, triangles)
        away, index = nearest(scan.around, now[used], 12)
        fits = np.einsum("nij,nj->ni", scan.arounds[index], normals[used])
        # Close ones whose surface looks the same way, the outermost of them.
        offset = scan.around[index] - now[used][:, None]
        out = np.einsum("nij,nj->ni", offset, normals[used])
        score = np.where((fits > 0.45) & (away < away[:, :1] + 0.0008), out, -9.0)
        best = score.argmax(1)
        row = np.arange(len(used))
        sure = (score[row, best] > -8.0) * smooth(0.4, 0.8, fits[row, best]) * smooth(far, 0.4 * far, np.abs(out[row, best]))
        side = scan.arounds[index[row, best]]
        gap = np.einsum("ij,ij->i", offset[row, best], side)[:, None] * side
        known, much = np.zeros_like(now), np.zeros(len(now))
        known[used], much[used] = gap, sure * share[used]
        if free is not None:
            much[free] = 0.0
        if fixed is not None:
            corners, places, strong = fixed
            known[corners] = places - now[corners]
            much[corners] = 40.0 * strong
        now = now + evener.spread(known, much, stiff, rounds=80)
        return now, 1000.0 * np.median(np.abs(out[row, best][sure > 0.5])), float(sure.mean())

    def region(self, basis, over):
        """Which faces belong to the face that moves and to the neck below it, and how far each
        corner is from their border: in front of the ears, below hair or cap, and down to where
        the neck of the shared body begins."""
        base, scan, now = self.base, self.scan, self.now
        ears = [now[list(EAR)], now[base.other[list(EAR)]]]
        limit, lobe = np.full(COUNT, -9.0), np.zeros(COUNT)
        for side, ear in enumerate(ears):
            order = np.argsort(ear[:, 1])
            ahead = np.interp(now[:, 1], ear[order, 1], ear[order, 2])
            # Below the lobe the jaw goes on ahead.
            ahead += np.clip(ear[order[0], 1] - now[:, 1], 0.0, 1.0) * 0.45
            mine = now[:, 0] * (1.0 - 2.0 * side) > 0.0
            limit, lobe = np.where(mine, ahead + 0.007, limit), np.where(mine, ear[order[0], 1], lobe)
        top = curve(scan.at(scan.marks["top"]))
        below = now[:, 1] < np.interp(now[:, 0], top[:, 0], top[:, 1], -9.0, -9.0) - 0.002
        # Around the neck it ends below the lobes, and at the back below the hair.
        middle = ears[0][:, 2].mean() * 0.5 + ears[1][:, 2].mean() * 0.5
        nape = lobe - 0.007 - (0.0 if scan.laid else 0.016) * smooth(middle + 0.005, middle - 0.030, now[:, 2])
        fine = (now[:, 2] > limit) & below | (now[:, 1] < nape) | self.inside
        # Below hair that was laid it goes on behind the ears, so that its border is not seen there.
        self.nape = np.zeros(COUNT, bool)
        if scan.laid:
            behind = np.flatnonzero((now[:, 2] < limit - 0.007 - 0.036) & (scan.below_hair(now) < 9.0))
            self.nape[behind] = nearest(scan.places[scan.which < 0], now[behind], 1)[0].reshape(-1) < 0.008
            fine |= self.nape
        own = basis.own_neck & (basis.above > -over)
        chosen = (fine & (own | self.inside))[base.quads].all(1)
        self.chosen = whole(base.quads, chosen, COUNT, (base.quads == NOSE_TIP).any(1).argmax())
        quads = base.quads[self.chosen]
        edges, count = np.unique(np.sort(np.concatenate([quads[:, [it, (it + 1) % 4]] for it in range(4)]), 1), axis=0, return_counts=True)
        rim = np.unique(edges[count == 1])
        # Where the body goes on is no border.
        rim = rim[basis.above[rim] > 0.012]
        self.border = distance(now, edges, rim)
        return self.chosen, self.border

    def stand(self, basis):
        """How the model turns and shifts to stand on the shared body, whose head is larger by
        `size`: as if it had been made smaller around the joint that it turns on."""
        face = np.unique(self.base.quads[self.chosen])
        face = face[~self.inside[face] & ~self.nape[face]]
        neck = np.flatnonzero(basis.own_neck & (np.abs(basis.above) < 0.02) & ~self.inside)
        known = np.concatenate([face, neck])
        a, b = self.now[known], basis.places[known]
        much = np.concatenate([np.full(len(face), 1.0 / len(face)), np.full(len(neck), 0.25 / len(neck))])[:, None]
        much /= much.sum()
        begin, end = (much * a).sum(0), (much * b).sum(0)
        u, s, v = np.linalg.svd((much * (b - end)).T @ (a - begin))
        turn = u @ np.diag([1.0, 1.0, np.sign(np.linalg.det(u @ v))]) @ v
        size = float(s.sum() / (much * (a - begin) ** 2).sum())
        joint = basis.joints[NAMES.index("Head")]
        shift = joint + (end - joint) / size - turn @ begin
        self.turn, self.shift = turn, shift
        return turn, size, shift, joint

    def found(self, places):
        """For places on the model, all in its metres: the closest face of the mould, how much
        each of its corners counts there, and how far outside of it the place is."""
        from scipy.spatial import cKDTree

        quads = self.base.quads
        if not hasattr(self, "many"):
            s, t = (it.ravel() for it in np.meshgrid(np.linspace(0.08, 0.92, 6), np.linspace(0.08, 0.92, 6)))
            self.much = np.stack([(1 - s) * (1 - t), s * (1 - t), s * t, (1 - s) * t], 1)
            self.many = np.einsum("kc,qcx->qkx", self.much, self.now[quads]).reshape(-1, 3)
            normals = normals_of(self.now, self.triangles)
            self.ways = np.einsum("kc,qcx->qkx", self.much, normals[quads]).reshape(-1, 3)
            self.tree = cKDTree(self.many)
        away, index = self.tree.query(places, k=1, workers=4)
        out = np.einsum("ij,ij->i", places - self.many[index], self.ways[index])
        return index // len(self.much), self.much[index % len(self.much)], out, away

    def of(self, spots, values):
        """What the corners of the mould have of something, at places that were `found`."""
        quad, much = spots[:2]
        own = np.asarray(values, float)[self.base.quads[quad]]
        return np.einsum("nc,nc->n", much, own) if own.ndim == 2 else np.einsum("nc,ncx->nx", much, own)

    def beside(self, basis, over=0.005):
        """Which faces of the model are still seen when the moulded face covers it, down to
        the cut through the neck."""
        import surface as F

        scan = self.scan
        spots = self.found(scan.places)
        quad, _, out, away = spots
        deep = np.where(self.chosen[quad], self.of(spots, np.minimum(self.border, 1.0)), -1.0)
        covered = (deep > over) & (out < 0.008) & (away < 0.030)
        covered |= self.inside[self.base.quads].any(1)[quad] & (away < 0.02)
        # Hair may hang in front of a face.
        covered &= scan.which < 0
        low = self.of(spots, (basis.own_neck & (basis.above > 0.0)).astype(float)) < 0.5
        kept = ~(covered | low)[scan.faces].any(1)
        # Crumbs inside of the head go.
        weld, first = F.welded(scan.places)
        piece = F.together(weld[scan.faces[kept]], len(first))[weld[scan.faces[:, 0]]]
        size = np.bincount(piece[kept], minlength=len(first))
        return kept & (size[piece] > 4000)

    def on_body(self, places, spots, basis, build):
        """Where places of the model go on the shared body, made `build` heavier: as they are,
        but for the neck, which ends exactly on that of the body."""
        off = basis.places + build * basis.heavier - (self.now @ self.turn.T + self.shift)
        neck = basis.own_neck.astype(float)
        much = smooth(0.060, 0.006, self.of(spots, basis.above)) * self.of(spots, neck)
        return places @ self.turn.T + self.shift + much[:, None] * self.of(spots, off * neck[:, None])


def whole(quads, chosen, count, begin):
    """Of the chosen faces those that hang together with one of them, without thin tips."""
    chosen = chosen.copy()
    for _ in range(3):
        # A face that has hardly any chosen one beside it only frays the border.
        pairs = {}
        beside = np.zeros(len(quads), int)
        for index in np.flatnonzero(chosen):
            quad = quads[index]
            for it in range(4):
                key = (min(quad[it], quad[(it + 1) % 4]), max(quad[it], quad[(it + 1) % 4]))
                other = pairs.pop(key, None)
                if other is None:
                    pairs[key] = index
                else:
                    beside[index] += 1
                    beside[other] += 1
        chosen &= beside >= 2
    label = np.full(count, count)
    own = quads[chosen]
    label[np.unique(own)] = np.unique(own)
    while True:
        least = label[own].min(1)
        new = label.copy()
        for it in range(4):
            np.minimum.at(new, own[:, it], least)
        if (new == label).all():
            break
        label = new
    result = np.zeros(len(quads), bool)
    result[np.flatnonzero(chosen)[label[own[:, 0]] == label[quads[begin, 0]]]] = True
    return result


def distance(places, edges, begin):
    """How far each corner is from some, along the edges of a mesh."""
    far = np.full(len(places), 9.0)
    far[begin] = 0.0
    long = np.linalg.norm(places[edges[:, 0]] - places[edges[:, 1]], axis=1)
    while True:
        before = far.copy()
        np.minimum.at(far, edges[:, 0], before[edges[:, 1]] + long)
        np.minimum.at(far, edges[:, 1], before[edges[:, 0]] + long)
        if np.abs(far - before).max() < 1e-7:
            return far
