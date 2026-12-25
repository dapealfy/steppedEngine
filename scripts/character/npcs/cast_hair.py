"""Hair for the heads that cast_blend.py makes. First the old hair goes, then new one is laid, lock
by lock: each is a flat bar along some places above the bald head, and all of them melt into one
surface. Its strands come last: cast_paint.py asks `Strands` for each pixel of the picture, so that
they are as fine as that is.

Lengths are in metres: y up, z ahead, x to the left of the person, 0 between the eyes.
"""

import numpy as np
from scipy import ndimage, sparse
from scipy.sparse.linalg import spsolve
from scipy.spatial import cKDTree

import cast_face as W
import surface as F
from match import COUNT, Evener, normals_of, smooth

GREY = np.array([0.30, 0.55, 0.15])
# How large the cells are of the grid in which locks melt together.
CELL = 0.0008
# The middle of the neck, and from how many degrees around it on it lies behind the ears.
NECK, BEHIND = np.array([0.0, 0.0, -0.022]), 60.0


def unit(it):
    return it / np.maximum(np.linalg.norm(it, axis=-1, keepdims=True), 1e-12)


def dot(a, b):
    return np.einsum("...i,...i->...", a, b)


# ---------------------------------------------------------------------------------------------
# The bald head


def all_around(count):
    """Ways in all directions, equally far from each other."""
    index = np.arange(count) + 0.5
    high, turn = 1.0 - 2.0 * index / count, np.pi * (1.0 + 5**0.5) * index
    flat = np.sqrt(1.0 - high * high)
    return np.column_stack([flat * np.sin(turn), high, flat * np.cos(turn)])


def way_of(around, high):
    """A way from the middle of the head: `around` in degrees, 0 ahead and 90 to its left, and how
    many degrees it goes up."""
    around, high = np.radians(around), np.radians(high)
    return np.stack([np.cos(high) * np.sin(around), np.sin(high) * np.ones_like(around), np.cos(high) * np.cos(around)], -1)


class Skull:
    """How far the skin below the hair is from the middle of the head, for each way from there."""

    MIDDLE = np.array([0.0, 0.030, -0.018])

    def __init__(self, donor, new, marks, old, fuller=0.0):
        """`old` are places on the old hair, and `fuller` how much further out the skin may be than that low on
        the back of the head."""
        base = donor.base
        # A natural head as large as the face, and going over into it.
        top = W.curve(np.array(marks["top"], float))
        below = np.interp(new[:, 0], top[:, 0], top[:, 1], -9.0, -9.0) - new[:, 1]
        face = donor.used & (below > 0.004) & (new[:, 2] > 0.0) & (new[:, 1] > marks["chin"][1] + 0.01) & (normals_of(new, donor.triangles)[:, 2] > 0.0)
        move, _ = W.alike(base.places[np.flatnonzero(face)], new[face])
        own = move(base.places[:COUNT])
        behind = donor.used & (own[:, 2] < -0.03)
        way = Evener(donor.triangles, COUNT).spread((new - own) * face[:, None], face + 0.05 * behind, 0.3, rounds=500)
        bald = own + way
        # Without its ears, and without what lies in its mouth.
        out = ~donor.used
        for rings in (base.mouth, *base.eyes):
            out[base.inside_of(rings[1], rings[0][0])] = True
        for side, ear in ((1.0, bald[list(W.EAR)]), (-1.0, bald[base.other[list(W.EAR)]])):
            out |= np.linalg.norm((bald - ear.mean(0) - [side * 0.012, 0.0, -0.016]) / [0.026, 0.042, 0.026], axis=1) < 1.0
        # Nor shoulders, which are not seen from its middle past the jaw.
        out |= (bald[:, 1] < -0.115) | (np.hypot(bald[:, 0], bald[:, 2] + 0.018) > 0.125) & (bald[:, 1] < -0.02)
        # Corners alone would be too few.
        faces = donor.triangles[~out[donor.triangles].any(1)]
        steps = (np.arange(6) + 1.0 / 3.0) / 6.0
        a, b = (it.ravel() for it in np.meshgrid(steps, steps))
        inside = np.stack([1.0 - a - b, a, b], 1)[a + b < 1.0]
        points = np.einsum("kc,tcx->tkx", inside, bald[faces]).reshape(-1, 3) - self.MIDDLE
        far = np.linalg.norm(points, axis=1)
        self.ways = all_around(24_000)
        away, index = cKDTree(points / far[:, None]).query(self.ways, k=12, workers=4)
        much = np.exp(-((away / 0.022) ** 2)) + 1e-9
        natural = (much * far[index]).sum(1) / much.sum(1)
        # Whoever had short hair knows better how far out it may be.
        old = old - self.MIDDLE
        far = np.linalg.norm(old, axis=1)
        self.tree = cKDTree(self.ways)
        most = np.zeros(len(self.ways))
        np.maximum.at(most, self.tree.query(old / far[:, None], workers=4)[1], far)
        around, up = np.degrees(np.arctan2(self.ways[:, 0], self.ways[:, 2])), np.degrees(np.arcsin(self.ways[:, 1]))
        more = fuller * np.interp(up, [-60.0, -53.0, -36.0, -15.0, 5.0, 20.0], [1.55, 1.35, 0.7, 0.35, 0.1, 0.0]) * smooth(85.0, 130.0, np.abs(around))
        most = np.where(most > 0.0, most - 0.0012 + more, 9.0)
        far = np.minimum(natural, most)
        # Without any edges.
        away, index = self.tree.query(self.ways, k=60, workers=4)
        much = np.exp(-((away / 0.035) ** 2))
        for _ in range(2):
            far = (much * far[index]).sum(1) / much.sum(1)
        self.far = far
        # Which way its surface faces there.
        side = unit(np.cross(self.ways, [0.0, 1.0, 1e-3]))
        up = np.cross(side, self.ways)
        step = 0.03
        at = lambda way: unit(way) * self.radius(unit(way))[:, None]
        a = at(self.ways + step * side) - at(self.ways - step * side)
        b = at(self.ways + step * up) - at(self.ways - step * up)
        out = unit(np.cross(a, b))
        self.out = out * np.sign(dot(out, self.ways))[:, None]

    def mixed(self, ways, values):
        away, index = self.tree.query(ways, k=7, workers=4)
        much = np.exp(-((away / 0.016) ** 2)) + 1e-9
        return np.einsum("...k,...kx->...x", much, values.reshape(len(values), -1)[index]) / much.sum(-1)[..., None]

    def radius(self, ways):
        return self.mixed(ways, self.far)[..., 0]

    def up(self, ways):
        return unit(self.mixed(ways, self.out))

    def at(self, ways, lift=0.0):
        """Places on it, or so far above."""
        ways = unit(ways)
        return self.MIDDLE + ways * self.radius(ways)[..., None] + np.asarray(lift)[..., None] * self.up(ways)

    def above(self, places):
        """Which way places are, and how far above its surface."""
        off = places - self.MIDDLE
        far = np.linalg.norm(off, axis=-1)
        ways = off / np.maximum(far, 1e-9)[..., None]
        return ways, (far - self.radius(ways)) * dot(self.up(ways), ways)


class Line:
    """Where hair begins on a head: how high that is, all around it."""

    def __init__(self, skull, points):
        """`points` say for some degrees around the left side how high it is, in metres above the eyes."""
        around, high = np.array(points, float).T
        around, high = np.concatenate([-around[::-1], around]), np.concatenate([high[::-1], high])
        self.around = np.arange(-180.0, 181.0, 2.0)
        wanted = ndimage.gaussian_filter1d(np.interp(self.around, around, high), 1.6, mode="wrap")
        up = np.arange(-60.0, 88.0, 1.0)
        a, b = np.meshgrid(self.around, up, indexing="ij")
        y = skull.at(way_of(a, b))[..., 1]
        self.up = np.array([np.interp(it, row, up) for it, row in zip(wanted, y)])
        self.skull = skull

    @classmethod
    def known(cls, around, up):
        """One that was worked out before."""
        it = cls.__new__(cls)
        it.around, it.up = around, up
        return it

    def __call__(self, around):
        return np.interp((np.asarray(around) + 180.0) % 360.0 - 180.0, self.around, self.up)

    def inside(self, ways):
        """How far ways are from it, in metres on the head: more than 0 where hair grows."""
        around = np.degrees(np.arctan2(ways[..., 0], ways[..., 2]))
        up = np.degrees(np.arcsin(np.clip(ways[..., 1], -1.0, 1.0)))
        # It may be steep, and is closer to the side then.
        slope = np.gradient(self.up, self.around)
        steep = np.interp(around, self.around, slope) / np.maximum(np.cos(np.radians(up)), 0.2)
        return np.radians(up - self(around)) / np.sqrt(1.0 + steep**2) * 0.095

    def along(self, step, low=-180.0, high=180.0):
        """Ways on it, so many metres from each other."""
        around = np.linspace(low, high, 2000)
        places = self.skull.at(way_of(around, self(around)))
        long = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(places, axis=0), axis=1))])
        count = int(long[-1] / step)
        return np.interp((np.arange(count) + 0.5) / count * long[-1], long, around)


# ---------------------------------------------------------------------------------------------
# Locks


def resampled(line, *values, step=0.0016):
    """A line with places so far from each other, and other numbers along with it."""
    long = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    count = max(int(np.ceil(long[-1] / step)) + 1, 4)
    at = np.linspace(0.0, long[-1], count)
    of = lambda it: np.stack([np.interp(at, long, it[:, k]) for k in range(it.shape[1])], 1) if np.ndim(it) == 2 else np.interp(at, long, np.broadcast_to(it, len(line)))
    return (of(line), at, *(of(it) for it in values))


class Lock:
    """`up` is the way its flat side faces, and `wide` and `thick` are how far it reaches from its middle.
    `begins` is where along it its hair starts to cover the skin."""

    def __init__(self, line, up, wide, thick, twist=0.0, tone=1.0, begins=None):
        self.line, self.long, up, self.wide, self.thick = resampled(np.asarray(line, float), np.asarray(up, float), wide, thick)
        ahead = unit(np.gradient(self.line, axis=0))
        up = unit(up - ahead * dot(up, ahead)[:, None])
        aside = np.cross(ahead, up)
        if twist:
            c, s = np.cos(twist * self.long)[:, None], np.sin(twist * self.long)[:, None]
            up, aside = c * up + s * aside, c * aside - s * up
        self.ahead, self.up, self.aside, self.tone = ahead, up, aside, tone
        self.begins = -9.0 if begins is None else begins


class Clay:
    """A grid that says how far each of its places is outside of all that was put into it."""

    def __init__(self, low, high, cell=CELL):
        self.cell, self.low = cell, np.asarray(low, float)
        self.shape = tuple(np.ceil((np.asarray(high) - low) / cell).astype(int) + 1)
        self.value = np.full(self.shape, 0.02, np.float32)
        self.which = np.full(self.shape, -1, np.int16)

    def field(self, of, coarse=4):
        """Puts in what a function says for places, asked for some of them only: it is smooth."""
        axes = [np.arange(0, it + coarse, coarse) for it in self.shape]
        some = np.stack(np.meshgrid(*axes, indexing="ij"), -1) * self.cell + self.low
        value = of(some.reshape(-1, 3)).reshape(some.shape[:3]).astype(np.float32)
        for axis, long in enumerate(self.shape):
            at = np.arange(long) / coarse
            first = np.minimum(at.astype(int), value.shape[axis] - 2)
            much = (at - first).astype(np.float32).reshape([-1 if it == axis else 1 for it in range(3)])
            value = np.take(value, first, axis) * (1.0 - much) + np.take(value, first + 1, axis) * much
        self.put(tuple(slice(0, it) for it in self.shape), value, -2, 0.0009)

    def put(self, window, value, which, melt):
        old = self.value[window]
        near = np.clip(0.5 + 0.5 * (old - value) / melt, 0.0, 1.0)
        self.which[window] = np.where(value < old, which, self.which[window])
        self.value[window] = old + near * (value - old) - melt * near * (1.0 - near)

    def add(self, lock, which, melt=0.0008):
        cell = self.cell
        reach = float(max(lock.wide.max(), lock.thick.max())) + 3.0 * cell
        low = np.clip(np.floor((lock.line.min(0) - reach - self.low) / cell).astype(int), 0, self.shape)
        high = np.clip(np.ceil((lock.line.max(0) + reach - self.low) / cell).astype(int) + 1, 0, self.shape)
        if (high - low < 2).any():
            return
        window = tuple(slice(a, b) for a, b in zip(low, high))
        value = np.full(tuple(high - low), 0.02, np.float32)
        half = int(np.ceil(reach / cell))
        steps = np.arange(-half, half + 1)
        box = np.stack(np.meshgrid(steps, steps, steps, indexing="ij"), -1).reshape(-1, 3)
        box = box[np.linalg.norm(box, axis=1) <= half + 0.5]
        spacing = 0.5 * float(np.median(np.diff(lock.long)))
        middle = np.round((lock.line - self.low) / cell).astype(int)
        size = np.array(value.shape)
        for first in range(0, len(lock.line), 24):
            own = slice(first, first + 24)
            at = middle[own][:, None] + box[None]
            off = (at * cell + self.low - lock.line[own][:, None]).astype(np.float32)
            x, y, z = (np.einsum("nkx,nx->nk", off, it[own].astype(np.float32)) for it in (lock.ahead, lock.aside, lock.up))
            w, t = lock.wide[own][:, None].astype(np.float32), lock.thick[own][:, None].astype(np.float32)
            x = np.maximum(np.abs(x) - spacing, 0.0)
            least = np.minimum(w, t)
            far = (np.sqrt((y / w) ** 2 + (z / t) ** 2 + (x / least) ** 2) - 1.0) * least
            at = at - low
            good = ((at >= 0) & (at < size)).all(2) & (far < 3.0 * cell)
            np.minimum.at(value.reshape(-1), np.ravel_multi_index(tuple(at[good].T), value.shape), far[good])
        self.put(window, value, which, melt)

    def at(self, places):
        """How far outside places are."""
        return ndimage.map_coordinates(self.value, ((places - self.low) / self.cell).T, order=1, mode="constant", cval=0.02)

    def surface(self):
        """The surface between inside and outside: one place in each cell that it goes through, its faces
        with four corners each, and whose it is there."""
        f, inside = self.value, self.value < 0.0
        cells = tuple(it - 1 for it in f.shape)
        count = np.zeros(cells, np.int8)
        corners = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
        for c in corners:
            count += inside[tuple(slice(it, it + long) for it, long in zip(c, cells))]
        active = (count > 0) & (count < 8)
        at = np.argwhere(active)
        number = np.full(cells, -1, np.int32)
        number[active] = np.arange(len(at))
        total, many = np.zeros((len(at), 3)), np.zeros(len(at))
        value = lambda c: f[at[:, 0] + c[0], at[:, 1] + c[1], at[:, 2] + c[2]].astype(float)
        for axis in range(3):
            for c in corners:
                if c[axis]:
                    continue
                a, b = value(c), value(tuple(1 if k == axis else c[k] for k in range(3)))
                cross = (a < 0.0) != (b < 0.0)
                spot = np.tile(np.array(c, float), (len(at), 1))
                spot[:, axis] = np.where(cross, a / np.where(cross, a - b, 1.0), 0.0)
                total += spot * cross[:, None]
                many += cross
        places = self.low + self.cell * (at + total / many[:, None])
        quads = []
        for axis in range(3):
            u, v = (axis + 1) % 3, (axis + 2) % 3
            low, high = [slice(None)] * 3, [slice(None)] * 3
            low[axis], high[axis] = slice(0, -1), slice(1, None)
            a, b = inside[tuple(low)], inside[tuple(high)]
            for flip, where in ((False, a & ~b), (True, ~a & b)):
                e = np.argwhere(where)
                e = e[(e[:, u] > 0) & (e[:, v] > 0) & (e[:, u] < f.shape[u] - 1) & (e[:, v] < f.shape[v] - 1)]
                own = []
                for du, dv in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
                    c = e.copy()
                    c[:, u] += du
                    c[:, v] += dv
                    own.append(number[c[:, 0], c[:, 1], c[:, 2]])
                own = np.stack(own, 1)
                quads.append(own[:, ::-1] if flip else own)
        quads = np.concatenate(quads)
        near = np.clip(np.round((places - self.low) / self.cell).astype(int), 0, np.array(f.shape) - 1)
        return places, quads[(quads >= 0).all(1)], self.which[near[:, 0], near[:, 1], near[:, 2]].astype(int)


def evened(places, quads, rounds, share=0.5):
    """The same surface without the steps of its grid."""
    ends = np.concatenate([quads[:, [0, 1]], quads[:, [1, 2]], quads[:, [2, 3]], quads[:, [3, 0]]])
    a, b = np.concatenate([ends[:, 0], ends[:, 1]]), np.concatenate([ends[:, 1], ends[:, 0]])
    many = np.maximum(np.bincount(a, minlength=len(places)), 1)[:, None]
    for it in range(rounds):
        around = np.stack([np.bincount(a, places[b, k], len(places)) for k in range(3)], 1) / many
        # Back out again after each step in, or thin locks would vanish.
        places = places + (share if it % 2 == 0 else -1.04 * share) * (around - places)
    return places


# ---------------------------------------------------------------------------------------------
# Strands

LUCK = np.random.default_rng(11).normal(size=(4, 4096))


def wavy(at, own, seed):
    """Random numbers that change smoothly along a line, others for each `own`."""
    whole = np.floor(at).astype(np.int64)
    t = at - whole
    t = t * t * (3.0 - 2.0 * t)
    pick = lambda it: LUCK[seed % 4][(it * 7919 + own * 104729 + seed * 31) % 4096]
    return pick(whole) * (1.0 - t) + pick(whole + 1) * t


def threads(across, along, own, wide, long, seed):
    """Numbers that change from thread to thread, and slowly along each: threads are `wide`, and stay
    alike for about `long`."""
    # They wander a little to the side.
    a = across / wide + 0.55 * wavy(along / long * 0.9, own * 3 + 1, seed + 5)
    whole = np.floor(along / long).astype(np.int64)
    t = along / long - whole
    t = t * t * (3.0 - 2.0 * t)
    one, two = (wavy(a, own * 131 + it * 17, seed) for it in (whole, whole + 1))
    return (one * (1.0 - t) + two * t) / np.sqrt(t * t + (1.0 - t) ** 2)


# What is added to the numbers of locks for the layer below them.
BELOW = 16384


class Strands:
    """The hair of somebody, strand by strand, wherever cast_paint.py asks for it."""

    def __init__(self, held):
        self.lists = {key[5:]: held[key] for key in held.files if key.startswith("lock ")} if hasattr(held, "files") else {key[5:]: it for key, it in held.items() if key.startswith("lock ")}
        # All places of all locks in one tree, each lock far away from the others.
        self.own = self.lists["own"]
        self.tree = cKDTree(np.column_stack([self.lists["line"], 10.0 * self.own]))
        self.look = dict(zip(("black", "light", "grey", "sides"), self.lists["look"]))
        # How much green and blue there is in the colour of it, compared to red.
        self.hue = np.array([1.0, *self.lists.get("hue", (0.86, 0.78))])
        self.edge = Line.known(*self.lists["edge"])

    def __call__(self, places, normals, which, wide=None):
        """Its light, how much of a pixel it covers, and which way it faces, for places on locks, and on
        the layer below them, whose numbers are `BELOW` more. If there are several numbers for a place, it
        belongs to the lock that it lies deepest in. `wide` is how far a pixel reaches to the right and
        down: what is thinner than that evens out in it."""
        if wide is None:
            return self.seen(places, normals, self.closest(places, which))
        light, cover, side = np.zeros((len(places), 3)), np.zeros(len(places)), np.zeros((len(places), 3))
        for a, much in ((-0.5, 0.25), (0.0, 0.5), (0.5, 0.25)):
            for b, more in ((-0.5, 0.25), (0.0, 0.5), (0.5, 0.25)):
                at = places + a * wide[0] + b * wide[1]
                own = self.seen(at, normals, self.closest(at, which))
                light, cover, side = light + much * more * own[0], cover + much * more * own[1], side + much * more * own[2]
        return light, cover, unit(side)

    def closest(self, places, which):
        """One number for each place. Its corners alone know that only as finely as they lie."""
        if which.ndim == 1:
            return which
        result = which[:, 0].copy()
        mixed = np.flatnonzero((which != which[:, :1]).any(1))
        at, best = places[mixed], np.full(len(mixed), np.inf)
        for number in which[mixed].T:
            row = self.tree.query(np.column_stack([at, 10.0 * (number % BELOW)]), workers=4)[1]
            off, wide, thick = at - self.lists["line"][row], self.lists["wide"][row], self.lists["thick"][row]
            least = np.minimum(wide, thick)
            y, z = dot(off, self.lists["aside"][row]) / wide, dot(off, self.lists["up"][row]) / thick
            x = np.maximum(np.abs(dot(off, self.lists["ahead"][row])) - 0.0008, 0.0) / least
            far = (np.sqrt(x * x + y * y + z * z) - 1.0) * least
            # The layer shows where no lock is.
            far = np.where(number >= BELOW, 0.0003 + 1e-4 * np.clip(far, 0.0, 1.0), far)
            closer = far < best
            result[mixed[closer]], best[closer] = number[closer], far[closer]
        return result

    def seen(self, places, normals, which):
        """The same at single points."""
        below, which = which >= BELOW, which % BELOW
        row = self.tree.query(np.column_stack([places, 10.0 * which]), workers=4)[1]
        it = {key: self.lists[key][row] for key in ("line", "ahead", "aside", "up", "wide", "thick", "long", "begins", "tone")}
        # Between two of its places a lock is what both of them say, or there would be a step at each.
        x = dot(places - it["line"], it["ahead"])
        beside = np.clip(row + np.where(x > 0.0, 1, -1), 0, len(self.own) - 1)
        beside = np.where(self.own[beside] == self.own[row], beside, row)
        long = np.abs(self.lists["long"][beside] - it["long"])
        much = np.clip(np.abs(x) / np.maximum(long, 1e-6), 0.0, 1.0) * (beside != row)
        for key in it:
            wide = much[:, None] if it[key].ndim == 2 else much
            it[key] = it[key] + wide * (self.lists[key][beside] - it[key])
        for key in ("ahead", "aside", "up"):
            it[key] = unit(it[key])
        off = places - it["line"]
        x, y, z = dot(off, it["ahead"]), dot(off, it["aside"]) / it["wide"], dot(off, it["up"]) / it["thick"]
        along = it["long"] + x
        # Around the lock: where it gets narrow, its strands lie closer.
        across = np.arctan2(y, np.maximum(np.abs(z), 0.05) * np.sign(z + 1e-9)) * 0.0042
        own = which.astype(np.int64)
        coarse = lambda a: threads(a, along, own, 0.0021, 0.050, 0)
        fine = lambda a: threads(a, along, own, 0.0010, 0.030, 1)
        finest = lambda a: threads(a, along, own, 0.00052, 0.018, 2)
        step = 0.00018
        height = lambda a: 0.60 * coarse(a) + 0.42 * fine(a) + 0.20 * finest(a)
        now = height(across)
        slope = (height(across + step) - height(across - step)) / (2.0 * step)
        ahead = unit(it["ahead"] - normals * dot(it["ahead"], normals)[:, None])
        aside = np.cross(normals, ahead)
        aside *= np.sign(dot(aside, it["aside"] * z[:, None] - it["up"] * (y * it["wide"] / it["thick"])[:, None]))[:, None]
        side = unit(normals - (0.00030 * np.clip(slope, -2600.0, 2600.0))[:, None] * aside)
        # Some threads catch more light than others, and some are grey.
        bright = np.exp(0.42 * now) * it["tone"]
        light = self.look["black"] * bright[:, None] * self.hue
        luck = 0.88 * threads(across, along, own, 0.00074, 0.110, 3) + 0.42 * threads(across, along, own, 0.0060, 0.200, 2)
        sides = smooth(0.050, 0.068, np.abs(places[:, 0])) * smooth(-0.075, -0.010, places[:, 2])
        share = self.look["grey"] + self.look["sides"] * sides
        # What is above this for such a share of all threads.
        limit = np.interp(share, [0.0, 0.05, 0.10, 0.20, 0.35, 0.5, 1.0], [9.0, 1.45, 1.13, 0.74, 0.34, 0.0, -9.0])
        silver = smooth(limit - 0.22, limit + 0.22, luck)
        light += (0.62 * silver)[:, None] * (self.look["light"] * np.exp(0.30 * now)[:, None] * np.array([1.0, 0.965, 0.92]) - light)
        # At its root one strand after the other comes out of the skin.
        root = np.where(below, self.edge.inside(unit(places - Skull.MIDDLE)), along - it["begins"])
        root = root + 0.0021 * threads(across, along * 0.15, own, 0.00070, 0.05, 1) + 0.0010 * coarse(across)
        cover = smooth(-0.0012, 0.0024, root) * np.interp(root, [0.0, 0.004, 0.012], [0.62, 0.86, 1.0])
        return light, cover, side

    def downy(self, places, reach=0.013):
        """Single short hairs on the skin in front of all others: which places have some, how much of
        a pixel they cover, and their light."""
        roots = np.flatnonzero((self.lists["begins"] > -1.0) & (np.abs(self.lists["long"] - self.lists["begins"]) < 0.0009))
        at = {key: self.lists[key][roots].astype(float) for key in ("line", "ahead", "aside", "up")}
        far, index = cKDTree(at["line"]).query(places, distance_upper_bound=reach, workers=4)
        some = np.flatnonzero(np.isfinite(far))
        # Ears stand off the skin that it grows on.
        some = some[np.abs(dot(places[some] - at["line"][index[some]], at["up"][index[some]])) < 0.0028]
        index = index[some]
        off = places[some] - at["line"][index]
        x, y, own = dot(off, at["ahead"][index]), dot(off, at["aside"][index]), self.own[roots][index].astype(np.int64)
        cover = np.zeros(len(some))
        pick = lambda number, seed: LUCK[seed][(number * 7919 + own * 104729 + seed * 31) % 4096]
        for seed, apart in enumerate((0.00062, 0.00074, 0.00090, 0.00110)):
            # Each stands a little askew, and most of them close to the others.
            whole = np.floor(y / apart).astype(np.int64)
            for number in (whole - 1, whole, whole + 1):
                begin = 0.0010 - 0.0034 * np.abs(pick(number, seed)) * (1.0 + 0.8 * (pick(number + 77, seed) > 0.8))
                middle = (number + 0.5 + 0.30 * pick(number + 13, seed)) * apart + 0.16 * pick(number + 29, seed) * (x - begin) + 9.0 * pick(number + 41, seed) * (x - begin) ** 2
                much = 0.34 * np.exp(-(((y - middle) / 0.00017) ** 2)) * smooth(0.0, 0.0012, x - begin) * smooth(0.0065, 0.0030, x)
                cover = 1.0 - (1.0 - cover) * (1.0 - much)
        return some, cover, self.look["black"] * 1.3 * self.hue


# ---------------------------------------------------------------------------------------------
# What it looks like


def old_hair(places, faces, light):
    """Which corners of a model belong to the hair on its head, how much each looks like hair, and the
    colour of its skin."""
    cheeks = (np.abs(np.abs(places[:, 0]) - 0.038) < 0.012) & (np.abs(places[:, 1] + 0.036) < 0.012) & (places[:, 2] > 0.0)
    skin = np.median(light[cheeks], 0)
    root, bright, usual = np.cbrt(np.maximum(light, 0.0)), np.cbrt(light @ GREY), np.cbrt(skin @ GREY)
    warm = (root[:, 0] - root[:, 2]) / np.maximum(bright, 0.02) / ((np.cbrt(skin[0]) - np.cbrt(skin[2])) / usual)
    # The same as in cast_paint.py: much darker than skin, or grey.
    much = np.maximum(smooth(0.66, 0.46, bright / usual), smooth(0.72, 0.42, warm))
    own, first = F.welded(places, 1e-6)
    much = np.bincount(own, much, len(first)) / np.bincount(own, minlength=len(first))
    corners = own[faces]
    corners = corners[(much[corners] > 0.4).all(1)]
    piece = F.together(corners, len(first))
    size = np.bincount(piece[corners[:, 0]], minlength=len(first))
    return ((piece == size.argmax()) & (much > 0.4))[own], much[own], skin


def bun(skull, spec, luck):
    """All of it combed back and wound into a bun: the locks, and where hair begins."""
    line = Line(skull, spec["line"])
    base = way_of(180.0, spec.get("high", 38.0))
    locks = []
    step = np.linspace(0.0, 1.0, 40)
    full = spec.get("full", 0.0045)
    many = 0
    for layer, (apart, width, thick, lift) in enumerate(((0.0052, 0.0052, 0.0014, 0.0022), (0.0066, 0.0038, 0.0013, 0.0040), (0.013, 0.0024, 0.0010, 0.0054))):
        for around in line.along(apart):
            around = around + luck.normal(0.0, 0.8)
            up = line(around)
            root = way_of(around, up - 1.0 + 1.1 * luck.normal() * (layer == 0) + 1.6 * luck.random() * (layer == 1))
            # Its shortest way to the bun, with a small bow of its own.
            angle = np.arccos(np.clip(root @ base, -1.0, 1.0))
            begin = 0.0 if layer == 0 else luck.uniform(0.0, 0.10) if layer == 1 else luck.uniform(0.05, 0.45)
            t = begin + (0.965 - begin) * step
            ways = (np.sin((1.0 - t) * angle)[:, None] * root + np.sin(t * angle)[:, None] * base) / np.sin(angle)
            side = unit(np.cross(root, base))
            bow = 0.035 * np.sin(np.pi * t) * luck.normal(0.0, 0.45) + 0.012 * np.sin(np.pi * t) * np.sin(2.0 * np.pi * (1.4 * t + luck.random()))
            ways = unit(ways + bow[:, None] * side)
            long = t * angle * 0.095
            lifted = np.interp(long, [0.0, 0.004, 0.012, 0.030, 9.0], [-0.0013, -0.0004, 0.35 * lift, lift, lift])
            lifted = lifted + full * smooth(0.002, 0.045, long) * (0.45 + 0.55 * smooth(-0.1, 0.5, ways[:, 1]))
            # It heaps up where all of it comes together.
            lifted = lifted + 0.006 * smooth(0.55, 0.95, t) + 0.0006 * np.sin(2.0 * np.pi * (2.0 * t + luck.random())) * smooth(0.01, 0.03, long)
            if layer:
                lifted = np.where(t - begin < 0.08, lifted - 0.0022 * (1.0 - (t - begin) / 0.08) * (begin > 0.0), lifted)
            root_wide = [0.95, 0.98, 1.0, 1.0] if layer == 0 else [0.45, 0.75, 1.0, 1.0]
            wide = width * luck.uniform(0.8, 1.25) * np.interp(long, [0.0, 0.012, 0.030, 9.0], root_wide) * np.interp(t, [0.0, 0.45, 0.97], [1.0, 0.92, 0.42])
            if layer == 2:
                wide = wide * np.minimum(1.0, 0.25 + 5.0 * (t - begin))
            high = thick * np.interp(long, [0.0, 0.010, 0.030, 9.0], [0.50, 0.75, 1.0, 1.0]) * np.interp(t, [0.0, 0.5, 0.97], [1.0, 1.0, 1.35])
            places = skull.at(ways, lifted)
            begins = np.interp(-0.0002, lifted[: 12], np.linalg.norm(places[:12] - places[0], axis=1)) if begin == 0.0 else None
            locks.append(Lock(places, skull.up(ways), wide, high, tone=np.exp(luck.normal(0.0, 0.16)), begins=begins))
            many += 1
    # The bun: a rope of twisted locks that winds around its own middle.
    out = skull.up(base[None])[0]
    size = spec.get("size", 1.0)
    foot = skull.at(base[None], np.array([0.004]))[0]
    right = unit(np.cross(out, [0.0, 1.0, 0.0]))
    up = np.cross(right, out)
    turn = np.linspace(-0.6, 2.0 * np.pi * 1.9, 150)
    share = (turn - turn[0]) / (turn[-1] - turn[0])
    far = size * np.interp(share, [0.0, 0.08, 0.50, 0.80, 1.0], [0.0150, 0.0225, 0.0215, 0.0120, 0.0050])
    high = size * np.interp(share, [0.0, 0.08, 0.45, 0.75, 1.0], [0.0020, 0.0050, 0.0120, 0.0215, 0.0200])
    middle = foot + (far * np.cos(turn))[:, None] * right + (0.93 * far * np.sin(turn))[:, None] * up + high[:, None] * out
    thick = size * np.interp(share, [0.0, 0.10, 0.5, 0.85, 1.0], [0.0090, 0.0122, 0.0118, 0.0098, 0.0060])
    middle, long, thick = resampled(middle, thick)
    ahead = unit(np.gradient(middle, axis=0))
    first = unit(np.broadcast_to(out, middle.shape) - ahead * (ahead @ out)[:, None])
    second = np.cross(ahead, first)
    count = 7
    for it in range(count):
        # Each goes around the middle of the rope once in seven centimetres.
        angle = 2.0 * np.pi * (it / count + long / 0.085) + luck.normal(0.0, 0.12)
        way = np.cos(angle)[:, None] * first + np.sin(angle)[:, None] * second
        places = middle + (0.60 * thick)[:, None] * way
        locks.append(Lock(places, way, 0.56 * thick * luck.uniform(0.92, 1.1), 0.40 * thick, tone=np.exp(luck.normal(0.0, 0.14))))
    # Something in its middle, or one could look through it.
    solid = [Lock(np.stack([foot - 0.004 * out, foot + 0.016 * size * out]), np.stack([up, up]), 0.021 * size, 0.021 * size, tone=0.8)]
    return locks + solid, line, dict(foot=foot, out=out, right=right, up=up, size=size, full=lambda ways, inside: full * smooth(0.004, 0.047, inside) * (0.45 + 0.55 * smooth(-0.1, 0.5, ways[..., 1])))


def scattered(count, luck):
    """Ways in all directions at random, but none too close to another."""
    ways = all_around(count)
    side = unit(np.cross(ways, [0.31, 0.88, 0.36]))
    off = luck.normal(0.0, 0.32 * np.sqrt(4.0 * np.pi / count), (count, 2))
    return unit(ways + off[:, :1] * side + off[:, 1:] * np.cross(ways, side))


def flat(skull, spec, luck):
    """Straight hair a hand's breadth long that falls from the crown to all sides, and in front away
    from its parting. A helmet has pressed it down, and what looks out below that sticks out."""
    line = Line(skull, spec["line"])
    crown, part = way_of(*np.array(spec.get("crown", [168.0, 60.0]), float)), spec.get("part", 0.10)
    long, press = spec.get("long", 0.100), spec.get("press", 0.0050)
    tangent = lambda ways, it: it - ways * dot(ways, it)[..., None]

    def flow(ways, sides):
        away = tangent(ways, ways - crown)
        turn = np.arccos(np.clip(ways @ crown, -1.0, 1.0))
        way = unit(away) + 0.9 * np.exp(-turn / 0.30)[:, None] * np.cross(ways, unit(away))
        ahead = smooth(0.05, 0.55, ways[:, 2]) * smooth(0.15, 0.60, ways[:, 1])
        way += (spec.get("sweep", 1.0) * ahead * sides)[:, None] * tangent(ways, np.broadcast_to([1.0, 0.0, 0.0], ways.shape))
        return unit(way + (0.75 * smooth(0.55, -0.15, ways[:, 1]))[:, None] * tangent(ways, np.broadcast_to([0.0, -1.0, 0.0], ways.shape)))

    def full(ways, inside):
        """How high the hair lies on the head: least below the helmet, and most below its edge."""
        low = smooth(0.35, -0.10, ways[..., 1])
        return (press + spec.get("sides", 0.0030) * low) * smooth(0.0, 0.026, inside)

    # How far past the line where hair begins it ends, for degrees around: it leaves the ears free.
    around, least_past, most_past = np.array(spec.get("ends", [[0, 14, 32], [30, 12, 34], [55, 12, 38], [66, 6, 26], [74, -2, 4], [106, -2, 3], [116, 1, 8], [180, 2, 11]]), float).T
    step, locks = 0.0025, []
    for count, least, most, thick, lift, share in spec.get("layers", ((520, 0.0045, 0.0066, 0.0017, 0.0004, 1.0), (460, 0.0024, 0.0040, 0.0013, 0.0014, 0.9), (460, 0.0010, 0.0019, 0.0009, 0.0021, 0.75))):
        roots = scattered(count, luck)
        roots = roots[(line.inside(roots) > 0.003) & (luck.random(count) < share)]
        # Whoever is close to the parting falls to its side.
        sides = np.tanh((roots[:, 0] - part * smooth(0.0, 0.5, roots[:, 2])) / 0.05)
        its = long * luck.uniform(0.72, 1.12, len(roots)) * (0.55 + 0.45 * smooth(-0.35, 0.45, roots[:, 1]))
        ways, paths = roots.copy(), [roots]
        lean = luck.normal(0.0, 0.10 if thick > 0.001 else 0.20, len(roots))
        for index in range(int(1.15 * long / step)):
            way = flow(ways, sides)
            way = unit(way + (lean * (1.0 + 0.6 * np.sin(0.13 * index + 7.0 * lean)))[:, None] * np.cross(ways, way))
            ways = unit(ways + way * (step / 0.098))
            paths.append(ways)
        for index, path in enumerate(np.stack(paths, 1)):
            inside = line.inside(path)
            turn = np.abs(np.degrees(np.arctan2(path[:, 0], path[:, 2])))
            past = 0.001 * (np.interp(turn, around, least_past) + luck.random() ** 0.8 * (np.interp(turn, around, most_past) - np.interp(turn, around, least_past)))
            gone = np.flatnonzero(inside < -past)
            count = min(int(its[index] / step), gone[0] if len(gone) else len(path))
            if count < 6:
                continue
            path, inside = path[:count], inside[:count]
            at = np.arange(count) * step
            t = at / at[-1]
            hold = np.interp(inside, [-0.045, -0.020, 0.0, 0.030], [0.0016, 0.0024, 0.0040, 0.0])
            lifted = np.maximum(full(path, inside), hold) + lift + 0.0006 * np.sin(2.0 * np.pi * (1.3 * t + luck.random()))
            # Out of the skin, and at the end out or in again.
            lifted *= np.interp(at, [0.0, 0.014, 9.0], [0.15, 1.0, 1.0])
            low = smooth(0.25, -0.20, path[-1, 1]) * (1.0 - 0.8 * smooth(0.3, 0.7, path[-1, 2]))
            flick = luck.normal(0.0004, 0.0012) + low * spec.get("flick", 0.006) * abs(luck.normal(0.5, 0.6))
            lifted += flick * smooth(0.45, 1.05, t) ** 1.5
            wide = luck.uniform(least, most) * np.interp(t, [0.0, 0.15, 0.55, 0.85, 1.0], [0.55, 1.0, 1.0, 0.55, 0.10])
            high = thick * luck.uniform(0.85, 1.25) * np.interp(t, [0.0, 0.15, 0.6, 1.0], [0.7, 1.0, 1.0, 0.35])
            # Nothing that falls over a forehead ends in a straight line.
            fringe = smooth(-0.004, -0.012, inside[-1]) * smooth(62.0, 45.0, turn[-1])
            curl = lambda much, begin: (0.001 * much * fringe * np.clip((t - begin) / (1.0 - begin), 0.0, None) ** 2)[:, None]
            up = skull.up(path)
            aside = unit(np.cross(up, np.gradient(path, axis=0)))
            places = skull.at(path, np.maximum(lifted, 0.0004)) + curl(luck.normal(0.0, 5.0), 0.45) * aside
            tone = np.exp(luck.normal(0.0, 0.15))
            locks.append(Lock(places, up, wide * (1.0 - 0.35 * fringe * smooth(0.45, 0.8, t)), high, twist=luck.normal(0.0, 5.0), tone=tone))
            # Its end comes apart into thinner ones of all lengths.
            for _ in range(luck.integers(1, 4) if fringe > 0.5 else 0):
                first, last = int(luck.uniform(0.30, 0.55) * count), int(luck.uniform(0.72, 1.0) * count)
                if last - first < 6:
                    continue
                own, s = slice(first, last), np.linspace(0.0, 1.0, last - first)
                off = 0.001 * (luck.uniform(-0.6, 0.6) * 1000.0 * wide[first] * s**0.5 + luck.normal(0.0, 6.0) * s**2)
                rises = 0.0006 + luck.uniform(0.0, 0.0022) * s
                thin = luck.uniform(0.0006, 0.0016) * np.interp(s, [0.0, 0.3, 0.7, 1.0], [0.5, 1.0, 0.8, 0.08])
                locks.append(Lock(
                    places[own] + off[:, None] * aside[own] + rises[:, None] * up[own], up[own], thin, np.minimum(0.6 * thin + 0.0003, high[own]),
                    twist=luck.normal(0.0, 8.0), tone=tone * np.exp(luck.normal(0.0, 0.10)),
                ))
    return locks, line, dict(full=lambda ways, inside: full(ways, inside) - 0.0010)


def crop(skull, spec, luck):
    """Hair as short as a finger is wide. It lies the way it grows, from the crown to all sides, but too
    short to lie flat: every tuft ends a little off the head."""
    line = Line(skull, spec["line"])
    crown = way_of(*np.array(spec.get("crown", [168.0, 62.0]), float))
    long, short = spec.get("long", 0.021), spec.get("short", 0.010)
    deep, thin = spec.get("deep", 0.0085), spec.get("thin", 0.0026)
    top = lambda ways: smooth(-0.10, 0.55, ways[..., 1])
    tangent = lambda ways, it: it - ways * dot(ways, it)[..., None]

    def flow(ways):
        away = unit(tangent(ways, ways - crown))
        turn = np.arccos(np.clip(ways @ crown, -1.0, 1.0))
        way = away + 0.9 * np.exp(-turn / 0.30)[:, None] * np.cross(ways, away)
        way += (spec.get("sweep", 0.35) * smooth(0.05, 0.55, ways[:, 2]) * smooth(0.10, 0.60, ways[:, 1]))[:, None] * tangent(ways, np.broadcast_to([1.0, 0.0, 0.0], ways.shape))
        # Beside the head it grows down, and back behind the ears.
        down = tangent(ways, np.broadcast_to([0.0, -1.0, -0.25], ways.shape))
        return unit(way + (0.85 * smooth(0.55, -0.10, ways[:, 1]))[:, None] * down)

    def fades(ways):
        """How far from its edge it is as thick as elsewhere: a barber cuts it shorter and shorter towards the nape."""
        around = np.degrees(np.arctan2(ways[..., 0], ways[..., 2]))
        return 0.016 + spec.get("fades", 0.026) * smooth(88.0, 135.0, np.abs(around))

    def full(ways, inside):
        """How thick it is, without the ends that stand off."""
        return (thin + (deep - thin) * top(ways)) * smooth(-0.002, 1.25 * fades(ways), inside)

    # How far past the line where hair begins it ends, for degrees around: it leaves the ears free.
    around, past = np.array(spec.get("ends", [[0, 9], [50, 7], [66, 4], [74, 0], [106, 0], [116, 2], [180, 4]]), float).T
    step, locks = 0.0016, []
    for count, wide, thick, rises, share in spec.get("layers", ((3600, 0.0030, 0.0011, 0.0010, 1.0), (3000, 0.0019, 0.0008, 0.0022, 0.9), (2600, 0.0010, 0.0006, 0.0034, 0.7))):
        roots = scattered(count, luck)
        roots = roots[(line.inside(roots) > 0.0005) & (luck.random(count) < share)]
        begin = line.inside(roots)
        wholly = smooth(0.0, fades(roots), begin)
        its = (short + (long - short) * top(roots)) * (0.45 + 0.55 * wholly) * luck.uniform(0.72, 1.18, len(roots))
        lean, ways, paths = luck.normal(0.0, 0.26, len(roots)), roots.copy(), [roots]
        for index in range(int(1.25 * long / step)):
            way = flow(ways)
            ways = unit(ways + unit(way + lean[:, None] * np.cross(ways, way)) * (step / 0.098))
            paths.append(ways)
        for index, path in enumerate(np.stack(paths, 1)):
            inside = line.inside(path)
            turn = np.abs(np.degrees(np.arctan2(path[:, 0], path[:, 2])))
            gone = np.flatnonzero(inside < -0.001 * np.interp(turn, around, past) * luck.uniform(0.4, 1.0))
            count = min(max(int(its[index] / step), 4), gone[0] if len(gone) else len(path))
            if count < 4:
                continue
            path, inside = path[:count], inside[:count]
            t = np.linspace(0.0, 1.0, count)
            small = 0.30 + 0.70 * wholly[index]
            front = smooth(0.35, 0.75, path[0, 2]) * smooth(0.30, 0.60, path[0, 1])
            off = rises * luck.uniform(0.4, 1.5) * (1.0 + spec.get("stands", 1.2) * front + 0.5 * top(path[0]))
            lifted = full(path, np.maximum(inside, 0.0)) * np.interp(t, [0.0, 0.35, 1.0], [0.25, 0.9, 1.0]) + 0.0004 + off * small * t**1.4
            # At the edge one sees single hairs come out of the skin.
            begins = 0.0004 if begin[index] < 0.007 else None
            if begins is not None:
                lifted -= 0.0011 * np.interp(t * its[index], [0.0, 0.0035], [1.0, 0.0])
            places = skull.at(path, lifted)
            # Straight hair, but each tuft is bent a little.
            up = skull.up(path)
            aside = unit(np.cross(up, np.gradient(path, axis=0)))
            places = places + (0.0010 * luck.normal(0.0, 1.0) * t**2)[:, None] * aside
            locks.append(Lock(
                places, up, wide * small * luck.uniform(0.75, 1.25) * np.interp(t, [0.0, 0.25, 0.65, 1.0], [0.6, 1.0, 0.85, 0.16]),
                thick * small * np.interp(t, [0.0, 0.3, 1.0], [0.8, 1.0, 0.35]), twist=luck.normal(0.0, 14.0), tone=np.exp(luck.normal(0.0, 0.17)), begins=begins,
            ))
    return locks, line, dict(full=lambda ways, inside: full(ways, inside) - 0.0006)


def swept(skull, spec, luck):
    """Hair as long as a hand that was combed back with ten fingers: over the head and down to the collar. What
    holds it is a pair of sunglasses that has been pushed up into it, and some strands have come out of that."""
    line = Line(skull, spec["line"])
    long, high = spec.get("long", 0.150), spec.get("high", 0.0150)
    tangent = lambda ways, it: it - ways * dot(ways, it)[..., None]
    around_of = lambda ways: np.abs(np.degrees(np.arctan2(ways[..., 0], ways[..., 2])))
    # Where the glasses are, as an angle above the middle of the head, and how it runs in waves.
    glasses = spec.get("glasses", 60.0)
    waves = luck.normal(0.0, 22.0, (5, 3)), luck.uniform(0.0, 2.0 * np.pi, 5)
    wave = lambda ways: np.sin(ways @ waves[0].T + waves[1]).sum(-1) / 5**0.5

    def flow(ways):
        behind = smooth(0.20, -0.55, ways[:, 2])
        beside = smooth(0.45, 0.85, np.abs(ways[:, 0]))
        to = np.stack([0.10 * ways[:, 0] * (1.0 - behind), -1.15 * behind - 0.30 * beside, -1.0 + 0.95 * behind], 1)
        way = unit(tangent(ways, to))
        return unit(way + (0.16 * wave(ways))[:, None] * np.cross(ways, way))

    def full(ways, inside):
        """How high it lies: most above the forehead, where it was lifted off, but not below the glasses."""
        top = smooth(-0.05, 0.75, ways[..., 1])
        front = smooth(0.15, 0.60, ways[..., 2]) * top
        up = np.degrees(np.arctan2(ways[..., 1], np.maximum(ways[..., 2], 1e-3)))
        pressed = 1.0 - 0.50 * np.exp(-(((up - glasses) / 9.0) ** 2)) * front
        return (0.0042 + (high - 0.0042) * top * (0.72 + 0.28 * front)) * pressed * smooth(-0.001, 0.021, inside)

    # How far past the line where hair begins it ends, for degrees around: it leaves the ears free.
    around, least_past, most_past = np.array(spec.get("ends", [[0, 0, 0], [60, 0, 1], [74, 0, 1], [100, 0, 3], [114, 3, 14], [135, 7, 22], [180, 8, 24]]), float).T
    step, locks = 0.0030, []
    for count, least, most, thick, lift, share in spec.get("layers", ((560, 0.0050, 0.0078, 0.0021, 0.0002, 1.0), (520, 0.0026, 0.0044, 0.0015, 0.0016, 0.9), (620, 0.0009, 0.0018, 0.0009, 0.0028, 0.8))):
        roots = scattered(count, luck)
        begin = line.inside(roots)
        # Many of them begin at the forehead, where one looks into it.
        roots = roots[(begin > 0.0008) & (luck.random(count) < share)]
        more = way_of(luck.uniform(-72.0, 72.0, count // 5), np.zeros(count // 5))
        turn = np.degrees(np.arctan2(more[:, 0], more[:, 2]))
        roots = np.concatenate([roots, way_of(turn, line(turn) + luck.uniform(0.2, 9.0, len(turn)))])
        its = long * luck.uniform(0.68, 1.12, len(roots))
        lean, ways, paths = luck.normal(0.0, 0.07 if thick > 0.001 else 0.17, len(roots)), roots.copy(), [roots]
        for index in range(int(1.15 * long / step)):
            way = flow(ways)
            ways = unit(ways + unit(way + (lean * np.cos(0.10 * index + 9.0 * lean))[:, None] * np.cross(ways, way)) * (step / 0.103))
            paths.append(ways)
        for index, path in enumerate(np.stack(paths, 1)):
            inside, turn = line.inside(path), around_of(path)
            past = 0.001 * (np.interp(turn, around, least_past) + luck.random() * (np.interp(turn, around, most_past) - np.interp(turn, around, least_past)))
            gone = np.flatnonzero((inside < -past) & (np.arange(len(path)) > 2))
            count = min(int(its[index] / step), gone[0] if len(gone) else len(path))
            if count < 6:
                continue
            path, inside, turn = path[:count], inside[:count], turn[:count]
            at = np.arange(count) * step
            t = at / at[-1]
            # At the back it hangs down from where it is thickest, and doesn't follow the neck.
            hold = np.interp(inside, [-0.045, -0.020, 0.0, 0.030], [0.0060, 0.0052, 0.0040, 0.0]) + 0.0042 * smooth(98.0, 125.0, turn) * smooth(0.030, 0.010, inside)
            lifted = np.maximum(full(path, np.maximum(inside, 0.0)), hold * smooth(0.02, 0.04, at)) + lift + 0.0011 * wave(1.6 * path) * smooth(0.01, 0.05, at)
            # At the forehead it comes out of the skin steeply, and bends back.
            lifted *= np.interp(at, [0.0, 0.004, 0.018, 9.0], [0.0, 0.30, 1.0, 1.0])
            lifted -= 0.0009 * np.interp(at, [0.0, 0.004], [1.0, 0.0])
            low = smooth(0.10, -0.30, path[-1, 1])
            lifted += (luck.normal(0.0004, 0.0012) + low * spec.get("flick", 0.007) * luck.normal(0.5, 0.7)) * smooth(0.5, 1.05, t) ** 1.5
            # Beside the forehead it is thin.
            small = 0.45 + 0.55 * smooth(0.0, 0.013, inside[0])
            wide = small * luck.uniform(least, most) * np.interp(t, [0.0, 0.12, 0.6, 0.88, 1.0], [0.55, 1.0, 0.95, 0.50, 0.10])
            deep = small * thick * luck.uniform(0.85, 1.25) * np.interp(t, [0.0, 0.12, 0.6, 1.0], [0.6, 1.0, 1.0, 0.35])
            up = skull.up(path)
            aside = unit(np.cross(up, np.gradient(path, axis=0)))
            places = skull.at(path, lifted)
            # Nor does it go into every dent on its way.
            calm = ndimage.gaussian_filter1d(places, 7.0, axis=0, mode="nearest") + 0.0024 * up
            places += (smooth(95.0, 120.0, turn) * smooth(0.02, 0.05, at) * smooth(1.0, 0.8, t))[:, None] * (calm - places)
            places += (0.0022 * luck.normal(0.0, 1.0) * np.sin(2.0 * np.pi * (at / 0.075 + luck.random())) * smooth(0.02, 0.06, at))[:, None] * aside
            begins = 0.0006 if line.inside(path[:1])[0] < 0.010 else None
            locks.append(Lock(places, up, wide, deep, twist=luck.normal(0.0, 5.0), tone=np.exp(luck.normal(0.0, 0.20)), begins=begins))
    # What has come loose falls to both sides of the forehead.
    for turn, reach, bow in spec.get("loose", ((22.0, 0.062, 0.020), (30.0, 0.085, 0.026), (-27.0, 0.074, 0.022), (-39.0, 0.050, 0.016), (41.0, 0.070, 0.014))):
        root = way_of(turn, line(turn) + 3.0)[None]
        begin, up = skull.at(root)[0], skull.up(root)[0]
        t = np.linspace(0.0, 1.0, 26)[:, None]
        sign = np.sign(turn)
        for _ in range(3):
            off = luck.normal(0.0, 0.0022, 2)
            down = begin + (0.012 * np.sin(np.pi * np.minimum(t * 1.6, 1.0)) + 0.004) * up + [sign * (bow + off[0]), 0.0, 0.004] * t**0.8 + [0.0, -reach * luck.uniform(0.75, 1.1), 0.0] * t**1.5 + [off[1], 0.0, 0.0]
            # Never into the face.
            ways, above = skull.above(down)
            down += np.maximum(0.0030 - above, 0.0)[:, None] * skull.up(ways)
            wide = luck.uniform(0.0007, 0.0013) * np.interp(t[:, 0], [0.0, 0.3, 0.7, 1.0], [0.6, 1.0, 0.8, 0.15])
            locks.append(Lock(down, skull.up(ways), wide, 0.6 * wide + 0.0002, twist=luck.normal(0.0, 6.0), tone=np.exp(luck.normal(0.0, 0.15))))
    middle = way_of(0.0, glasses)[None]
    out = skull.up(middle)[0]
    out = unit(out * [0.0, 1.0, 1.0])
    foot = skull.at(middle, np.array([full(middle, np.array([0.04]))[0] + spec.get("rests", 0.0050)]))[0]
    right = np.array([1.0, 0.0, 0.0])
    return locks, line, dict(full=lambda ways, inside: full(ways, inside) - 0.0012, glasses=np.stack([foot, out, right, np.cross(out, right)]))


STYLES = {"bun": bun, "flat": flat, "crop": crop, "swept": swept}


def around_ears(donor, new, places, reach=1.0):
    """Which places belong to an ear or lie close to it."""
    result = np.zeros(len(places), bool)
    for side, corners in ((1.0, list(W.EAR)), (-1.0, donor.base.other[list(W.EAR)])):
        result |= np.linalg.norm((places - new[corners].mean(0) - [side * 0.012, 0.002, -0.016]) / (reach * np.array([0.028, 0.043, 0.027])), axis=1) < 1.0
    return result


def bare(places, light, sure, wanted, count=60):
    """The colour of the skin around some places, evenly."""
    some = np.flatnonzero(sure)
    some = some[:: max(len(some) // 60_000, 1)]
    far, index = cKDTree(places[some]).query(wanted, k=count, workers=4)
    much = 1.0 / (far**2 + 0.004**2) ** 2
    return np.einsum("nk,nkc->nc", much, light[some][index]) / much.sum(1, keepdims=True)


def toned(places, light, sure, wanted, cell=0.008, count=160):
    """The colour of new skin: that of the skin around it on all sides. From the closest places alone there
    would be a line in the middle of a neck, where both of its sides are equally far."""
    at, own = places[sure], light[sure]
    group = np.unique(np.floor(at / cell).astype(int), axis=0, return_inverse=True)[1].reshape(-1)
    many = np.bincount(group)
    mean = lambda it: np.stack([np.bincount(group, it[:, k]) for k in range(3)], 1) / many[:, None]
    middles, colours = mean(at), mean(own)
    tree, result = cKDTree(middles), np.empty((len(wanted), 3))
    for begin in range(0, len(wanted), 20_000):
        far, index = tree.query(wanted[begin : begin + 20_000], k=min(count, len(middles)), workers=4)
        much = np.minimum(many[index], 60) / (far**2 + 0.004**2) ** 2
        result[begin : begin + 20_000] = np.einsum("nk,nkc->nc", much, colours[index]) / much.sum(1, keepdims=True)
    return result


def ears_of(other, new, marks, skin, size, stands=None):
    """The ears of somebody else, on this head and in the colour of its skin. `stands` says how far they
    stand out at most: they are turned until they do."""
    held, scan = other.held, other.scan
    near = np.flatnonzero(around_ears(other, other.now, scan.places, 1.3))
    light = F.Picture(held["picture"]).at(held["uv"].astype(np.float32), np.ones(len(held["uv"])))
    old, _, usual = old_hair(scan.places, held["faces"], light)
    chosen = np.zeros(len(scan.places), bool)
    chosen[near] = True
    hold, faces = F.used(held["faces"][(chosen & ~old)[held["faces"]].all(1)], len(scan.places))
    # Only what hangs together with them, and not the skin of the neck.
    weld, first = F.welded(scan.places[hold], 1e-6)
    piece = F.together(weld[faces], len(first))[weld[faces[:, 0]]]
    kept = np.bincount(piece)[piece] > 8000
    kept &= around_ears(other, other.now, scan.places[hold], 1.06)[faces].all(1)
    more, faces = F.used(faces[kept], len(hold))
    hold = hold[more]
    before = scan.places[hold]
    from cast_blend import turned

    move = other.pull(new)
    places = move(before)
    for side, name in ((1.0, "ear left"), (-1.0, "ear right")):
        # The face goes on differently in front of them, but they begin where those of the model did.
        spots = np.array([scan.beside(np.array([0.0, (up - scan.zero[1]) * scan.unit, ahead * scan.unit]), side) for ahead, up in scan.marks[name]])
        was, wanted = move(spots), np.array(marks[name])[:, ::-1]
        own = side * before[:, 0] > 0.0
        middle = was.mean(0)
        places[own] = middle + size * (places[own] - middle) + [0.0, *(wanted.mean(0) - middle[1:])]
        if stands is not None:
            # Around where it begins in front.
            hinge, turn = np.array([middle[0], *wanted.mean(0)]), 0.0
            x, y, z = (places[own] - hinge).T
            far = lambda: side * (np.cos(turn) * x + side * np.sin(turn) * z)
            was = far().max()
            for _ in range(6):
                turn += (far().max() - stands) / 0.030
            places[own] = hinge + np.column_stack([side * far(), y, np.cos(turn) * z - side * np.sin(turn) * x])
            print(f"  the ear at {side:+.0f} stood out by {1000.0 * was:.1f} mm, and is turned by {np.degrees(turn):.0f} degrees")
    normals = turned(before, places, held["normals"][hold].astype(float), faces)
    # Dark roots of his hair are left along its edge, and white ones grow out of old ears.
    border = edge_of(faces, len(hold), before)
    light = light[hold] * (skin / usual)
    redness = light[:, 0] / np.maximum(light[:, 2], 1e-4)
    dark = (border < 0.0035) | (redness < 0.62 * np.median(redness)) & (light @ GREY > 0.8 * np.median(light @ GREY))
    light[dark] = bare(before, light, ~dark & (border < 0.010), before[dark], 30)
    return places, normals, faces, light


def seated(ears, new, donor, ground):
    """Ears that stand as far out as the skin in front of them does. Only there they have skin of their
    own that goes along with a face: above and behind them hair was cut off."""
    places, normals, faces, light = ears
    border = edge_of(faces, len(places), places)
    at, out = (np.concatenate([it[k][np.unique(it[2])] for it in ground]) for k in (0, 1))
    places = places.copy()
    for side, corners in ((1.0, list(W.EAR)), (-1.0, donor.base.other[list(W.EAR)])):
        begin = new[corners][np.argsort(new[corners][:, 1])]
        own = side * places[:, 0] > 0.0
        rim = np.flatnonzero(own & (border < 0.002) & (places[:, 2] > np.interp(places[:, 1], begin[:, 1], begin[:, 2]) + 0.001))
        there = (side * at[:, 0] > 0.030) & (side * out[:, 0] > 0.30)
        far, index = cKDTree(at[there][:, 1:]).query(places[rim][:, 1:], k=4, distance_upper_bound=0.0025, workers=4)
        known = np.isfinite(far)
        high = np.where(known, side * at[there][np.where(known, index, 0), 0], -9.0).max(1)[known[:, 0]]
        above = float(np.median(side * places[rim[known[:, 0]], 0] - high)) if len(high) else 0.0
        places[own, 0] -= side * (above - 0.0004)
        print(f"  the ear at {side:+.0f} was {1000.0 * above:.1f} mm too far out, as {len(high)} places in front of it say")
    return places, normals, faces, light


def beneath(places, ears):
    """The skin below ears, further in wherever it would come out in them."""
    at, normals, faces, _ = ears
    border, held = edge_of(faces, len(at), at), np.zeros(len(at), bool)
    held[np.unique(faces)] = True
    places = places.copy()
    for side in (1.0, -1.0):
        own = np.flatnonzero(held & (side * at[:, 0] > 0.0) & (border > 0.0045) & (side * normals[:, 0] > 0.1))
        near = np.flatnonzero((side * places[:, 0] > 0.03) & (np.abs(places[:, 1:] - at[own].mean(0)[1:]) < 0.05).all(1))
        far, index = cKDTree(at[own][:, 1:]).query(places[near][:, 1:], k=16, distance_upper_bound=0.0018, workers=4)
        known = np.isfinite(far)
        low = np.where(known, side * at[own][np.where(known, index, 0), 0], 9.0).min(1) - 0.0016
        places[near, 0] = side * np.minimum(side * places[near, 0], low)
    return places


def uncovered(skin, cover):
    """What is left of a piece of skin where another one does not lie over it, or under it."""
    at, tris = skin
    places, faces = cover
    border = edge_of(faces, len(places), places)
    inner = places[border > 0.003]
    way = lambda it: np.column_stack([np.radians(turn_of(it)) * 0.075, it[:, 1]])
    far = cKDTree(way(inner)).query(way(at), workers=4)[0]
    hold, tris = F.used(tris[~(far < 0.0016)[tris].all(1)], len(at))
    return at[hold], tris


def rooted(skin, ground, reach=0.0090):
    """The same ears, or another piece of skin, whose edges go down to the skin around them."""
    places, normals, faces, light = skin
    at, side = (np.concatenate([it[k][np.unique(it[2])] for it in ground]) for k in (0, 1))
    hold = np.unique(faces)
    border = np.full(len(places), 1.0)
    border[hold] = edge_of(faces, len(places), places)[hold]
    rim, near = np.flatnonzero(border < 0.0004), np.flatnonzero(border < reach)
    far, index = cKDTree(at).query(places[rim], workers=4)
    way = at[index] - 0.0008 * side[index] - places[rim]
    way[far > 0.014] = 0.0
    # What is close to its edge goes along with that, less and less.
    far, index = cKDTree(places[rim]).query(places[near], k=24, workers=4)
    much = 1.0 / (far + 0.0008) ** 2
    places = places.copy()
    places[near] += smooth(reach, 0.0010, border[near])[:, None] * np.einsum("nk,nkx->nx", much, way[index]) / much.sum(1, keepdims=True)
    # There it also faces the way that the skin below does.
    normals = np.array(normals, float)
    normals[near] = unit(normals_of(places, faces)[near] + 0.6 * normals[near])
    far, index = cKDTree(at).query(places[near], workers=4)
    much = smooth(0.7 * reach, 0.0006, border[near]) * smooth(0.0040, 0.0015, far)
    normals[near] = unit(normals[near] + much[:, None] * (side[index] - normals[near]))
    return places, normals, faces, light


def faded(skin, ground, reach=0.0100):
    """A piece of skin that goes over into another one below it towards its edges: it gets as high as that,
    faces the same way and has its colour. Two that only cross each other would leave a ridge."""
    places, normals, faces, light = skin
    hold = np.unique(faces)
    border = edge_of(faces, len(places), places)[hold]
    near, border = hold[border < reach], border[border < reach]
    at, side, colour = (np.concatenate([it[k][np.unique(it[2])] for it in ground]) for k in (0, 1, 3))
    far, index = cKDTree(at).query(places[near], k=8, workers=4)
    much = 1.0 / (far + 0.0005) ** 2
    mean = lambda values: np.einsum("nk,nkx->nx", much, values[index]) / much.sum(1, keepdims=True)
    way = unit(mean(side))
    off = dot(places[near] - mean(at), way)
    # Only where there is something below it.
    share = smooth(reach, 0.0020, border) * smooth(0.0050, 0.0030, far[:, 0])
    places, normals, light = places.copy(), np.array(normals, float), np.array(light, float)
    places[near] -= (share * (off + 0.0003 * smooth(0.0040, 0.0010, border)))[:, None] * way
    normals[near] = unit(normals[near] + share[:, None] * (way - normals[near]))
    return places, normals, faces, light, near, share, mean(colour)


def scratched(places, normals, colour, light, faces, clean, dark, marks):
    """Takes single hairs that were modelled onto temples and cheeks for scratches out of the picture:
    whatever is much rougher than skin beside a face."""
    eyes = [marks[name] for name in ("iris left", "iris right")]
    off = np.min([np.hypot((places[:, 0] - it[0]) / 1.25, places[:, 1] - it[1]) for it in eyes], 0)
    beside = (np.abs(places[:, 0]) > 0.040) & (off > 0.024) & (places[:, 1] > -0.105) & (places[:, 2] < 0.066) & (places[:, 1] < 0.070)
    soft = unit(F.softened(normals, faces, 30, 0.6))
    rough = beside & ((dot(normals, soft) < 0.955) | (dark > 0.12))
    if not rough.any():
        return
    far = cKDTree(places[rough]).query(places, distance_upper_bound=0.0045, workers=4)[0]
    close = np.flatnonzero(far < 0.0045)
    sure = clean & (far > 0.0045)
    much = smooth(0.0042, 0.0018, far[close])[:, None]
    own = np.where(colour[close, :1] >= 0.0, colour[close], light[close])
    colour[close] = own + much * (bare(places, light, sure, places[close]) - own)
    # Those hairs are surfaces of their own, so that it has to come from the skin around them. That also
    # says how high skin would be there.
    some = np.flatnonzero(sure)
    some = some[:: max(len(some) // 60_000, 1)]
    far, index = cKDTree(places[some]).query(places[close], k=40, workers=4)
    share = 1.0 / (far**2 + 0.004**2) ** 2
    share /= share.sum(1, keepdims=True)
    way = unit(np.einsum("nk,nkx->nx", share, normals[some][index]))
    # Whatever is further off than a few hairs is something else.
    off = np.clip(np.einsum("nk,nkx,nkx->n", share, places[close][:, None] - places[some][index], normals[some][index]), -0.003, 0.003)
    normals[close] += much * (way - normals[close])
    places[close] -= much * off[:, None] * way
    print(f"  {int(rough.sum())} rough places beside the face")


def plugged(model, x, y, reach, wide=None):
    """Takes something out of a forehead that was left there of a cap or of its shade, so far around a place, or
    `wide` to both sides, and puts smooth skin there that goes over into what is around it."""
    places, faces, normals = model["places"], model["faces"], model["normals"]
    # A circle, or nearly a rectangle.
    off_of = lambda a, b: np.hypot(a, b) if wide is None else reach * ((a / wide) ** 4 + (b / reach) ** 4) ** 0.25
    far = np.where(places[:, 2] > 0.0, off_of(places[:, 0] - x, places[:, 1] - y), 1.0)
    skin = model["which"] < 0
    faces = faces[~(skin & (far < reach))[faces].any(1)]
    held = np.zeros(len(places), bool)
    held[faces] = True
    ring = np.flatnonzero(held & skin & (far < 2.4 * reach) & (normals[:, 2] > 0.2))
    form = lambda at: np.column_stack([np.ones(len(at)), at[:, :2] - [x, y], (at[:, :2] - [x, y]) ** 2, (at[:, 0] - x) * (at[:, 1] - y)])
    for most in (0.004, 0.0015, 0.0010):
        own = places[ring].astype(float)
        bow = np.linalg.lstsq(form(own), own[:, 2], rcond=None)[0]
        ring = ring[np.abs(own[:, 2] - form(own) @ bow) < most]
    own = places[ring].astype(float)
    step = 0.0005
    sides = [np.arange(-count, count + 1) * step for count in (int(np.ceil(it / step)) for it in (1.45 * reach if wide is None else wide + 0.004, 1.45 * reach))]
    a, b = np.meshgrid(*sides, indexing="ij")
    at = np.column_stack([x + a.ravel(), y + b.ravel(), np.zeros(a.size)])
    off = off_of(a.ravel(), b.ravel())
    tree, calm = cKDTree(own[:, :2]), (16, 0.0008) if wide is None else (160, 0.0040)

    def height(at, off):
        apart, near = tree.query(at[:, :2], k=calm[0])
        much = 1.0 / (apart + calm[1]) ** 2
        rest = (much * (own[near, 2] - (form(own) @ bow)[near])).sum(1) / much.sum(1)
        return form(at) @ bow + rest * smooth(0.5 * reach, 0.98 * reach, off)

    # At its edge it goes on below the skin that is still there: with fewer triangles it gets smaller.
    first = 0.98 if wide is None else 1.05
    at[:, 2] = height(at, off) - 0.0006 * smooth(first * reach, (first + 0.12) * reach, off)
    if wide is not None:
        # So long an edge would be seen as a step. What is around it comes to the same height there.
        close = np.flatnonzero(held & skin & (far >= reach) & (far < 1.9 * reach) & (normals[:, 2] > 0.2))
        much = smooth(1.9 * reach, 1.05 * reach, far[close])
        places[close, 2] += much * np.clip(height(places[close].astype(float), far[close]) - places[close, 2], -0.002, 0.002)
    index = np.arange(a.size).reshape(a.shape)
    p, q, r, s = index[:-1, :-1].ravel(), index[1:, :-1].ravel(), index[1:, 1:].ravel(), index[:-1, 1:].ravel()
    tris = np.concatenate([np.stack([p, q, r], 1), np.stack([p, r, s], 1)])
    hold, tris = F.used(tris[(off[tris] < (1.42 if wide is None else 1.13) * reach).all(1)], len(at))
    at = at[hold]
    light = F.Picture(model["picture"]).at(model["uv"].astype(np.float32), np.ones(len(places)))
    light = np.where(model["light"][:, :1] >= 0.0, model["light"], light)
    # Nothing of its shade, and no edge where new skin begins.
    bright = light[ring] @ GREY
    ring = ring[np.abs(bright / np.median(bright) - 1.0) < 0.10]
    sure = np.zeros(len(places), bool)
    sure[ring] = True
    tone = lambda spots: 0.5 * (bare(places, light, sure, spots, 300) + np.median(light[ring], 0))
    near = np.flatnonzero(held & skin & (far >= reach) & (far < 1.6 * reach))
    model["light"][near] = light[near] + smooth(1.6 * reach, 1.05 * reach, far[near])[:, None] * (tone(places[near]) - light[near])
    if wide is not None:
        round_ = normals_of(at, tris)
        apart, near = cKDTree(at).query(places[close], k=1)
        turn = unit(normals[close] + (smooth(1.6 * reach, 1.0 * reach, far[close]) * (apart < 0.002))[:, None] * (round_[near] - normals[close]))
        model["normals"][close] = turn
    new = dict(places=at, normals=normals_of(at, tris), uv=np.zeros((len(at), 2)), light=tone(at), which=np.full(len(at), -1))
    for key, value in new.items():
        model[key] = np.concatenate([model[key], value.astype(model[key].dtype)])
    model["faces"] = np.concatenate([faces, (tris + len(places)).astype(faces.dtype)])


def edge_of(faces, count, places):
    """How far each corner is from where a surface ends."""
    weld, first = F.welded(places, 1e-6)
    corners = weld[faces]
    sides = np.sort(np.concatenate([corners[:, [0, 1]], corners[:, [1, 2]], corners[:, [2, 0]]]), 1)
    ends, many = np.unique(sides, axis=0, return_counts=True)
    rim = np.unique(ends[many == 1])
    return cKDTree(places[first][rim]).query(places, workers=4)[0]


def grown(donor, new, model, marks, spec, ears=None, neck=None):
    """The model with new hair instead of the old, and what was pointed out on it. `ears` are those
    of somebody else, if hair has hidden its own, and `neck` the places and triangles of the body that
    it will stand on."""
    luck = np.random.default_rng(spec.get("seed", 1))
    places, faces, normals = model["places"], model["faces"], model["normals"]
    light = F.Picture(model["picture"]).at(model["uv"].astype(np.float32), np.ones(len(places)))
    known = model.get("light", np.full((len(places), 3), -1.0))
    light = np.where(known[:, :1] >= 0.0, known, light)
    old, much, _ = old_hair(places, faces, light)
    skull = Skull(donor, new, marks, places[old], spec.get("fuller", 0.0))
    locks, line, more = STYLES[spec["style"]](skull, spec, luck)
    ends = np.concatenate([it.line for it in locks])
    whole = skull.at(skull.ways)
    low, high = np.minimum(ends.min(0), whole[skull.ways[:, 1] > -0.75].min(0)) - 0.02, np.maximum(ends.max(0), whole.max(0)) + 0.02
    clay = Clay(low, high)
    # Below all of them lies a thin layer, so that no skin is seen between them. It is as thin as
    # its first hairs where it begins, or the ends of the locks would stand there like a comb.
    deep = spec.get("below", 0.0024)

    def layer(at):
        ways, above = skull.above(at)
        inside = line.inside(ways)
        return above - np.interp(inside, [-0.003, 0.0, 0.002, 0.008, 0.016], [-0.0040, -0.0004, 0.0005, 0.0013, deep]) - more["full"](ways, inside)

    clay.field(layer)
    for index, it in enumerate(locks):
        clay.add(it, index)
    # Nothing is left of the old hair, nor of single hairs beside it, nor of skin far below the new.
    ways, above = skull.above(places)
    inside = line.inside(ways)
    far = cKDTree(places[old][::7]).query(places, distance_upper_bound=0.030, workers=4)[0]
    wires = (much > 0.06) & (far < 0.030) & ((places[:, 2] < 0.052) | (places[:, 1] > 0.045))
    gone = F.grown(old | wires, faces, 7) | (inside > 0.004) & (clay.at(places) < -0.0012)
    # On the neck its last hairs lie on the skin like the edge of a scarf.
    gone |= (far < 0.011) & (places[:, 2] < -0.030) & (places[:, 1] < -0.030)
    if ears is not None:
        # Behind the ears nothing stays: what old hair has left there is neither clean nor even.
        gone |= around_ears(donor, new, places, 1.2) | (np.abs(turn_of(places) - 180.0) < 180.0 - BEHIND) & (places[:, 1] < 0.030)
    # Single pieces of skin between the old hairs go, too.
    kept = faces[~gone[faces].any(1)]
    weld, first = F.welded(places, 1e-6)
    piece = F.together(weld[kept], len(first))[weld[kept[:, 0]]]
    kept = kept[piece == np.bincount(piece).argmax()]
    clean = np.zeros(len(places), bool)
    clean[kept] = True
    clean &= (far > 0.010) & (much < 0.03)
    # Where it lay close to that there is its shade, and the ends of single hairs.
    # On the neck that shade reaches further.
    colour, dark = known.astype(float), much
    shade = (dark > 0.03) & (places[:, 2] < -0.010) & (places[:, 1] < -0.040)
    if shade.any():
        far = np.minimum(far, 0.003 + cKDTree(places[shade]).query(places, distance_upper_bound=0.030, workers=4)[0])
    close = np.flatnonzero(far < 0.013)
    much = smooth(0.013, 0.007, far[close])[:, None]
    colour[close] = light[close] + much * (bare(places, light, clean, places[close]) - light[close])
    calm, places = normals.copy(), places.copy()
    calm[close] += much * (unit(F.softened(normals, faces, 24, 0.6))[close] - normals[close])
    scratched(places, calm, colour, light, faces, clean, dark, marks)
    pieces = [(places, unit(calm), kept, colour, -1)]
    # Where nothing is left there is skin a little below that.
    at, tris = patch(skull, line)
    at = below_skin(at, skull, places[kept], normals[kept])
    behind = nape(skull, line, places[np.unique(kept)], normals[np.unique(kept)], neck if ears is not None else None)
    for at, tris in (uncovered((at, tris), behind), behind):
        pieces.append((at, normals_of(at, tris), tris, toned(places, light, clean, at), -1))
    # The skin that is left goes over into these at its edges, or each of them would be a step.
    at, side, tris, colour, near, share, below = faded(pieces[0][:4], pieces[1:])
    own = np.where(colour[near, :1] >= 0.0, colour[near], light[near])
    colour[near] = np.where(share[:, None] > 0.0, own + share[:, None] * (below - own), colour[near])
    pieces[0] = (at, side, tris, colour, -1)
    if ears is not None:
        ears = rooted(seated(ears, new, donor, pieces), pieces)
        at, side, tris, own, near, share, below = faded(ears, pieces, 0.0060)
        own[near] += share[:, None] * (below - own[near])
        ears = (at, side, tris, own)
        pieces = [(beneath(it[0], ears), *it[1:]) for it in pieces] + [(*ears, -1)]
    at, quads, which = clay.surface()
    at = evened(at, quads, 6)
    ways, above = skull.above(at)
    seen = (above > -0.0014) & ((above > 0.0030) | (line.inside(ways) > -0.006) | (which >= 0))
    quads = quads[seen[quads].all(1)]
    hold, tris = F.used(np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]]), len(at))
    at, which = at[hold], which[hold]
    # The layer below has the strands of the closest lock.
    own = np.concatenate([np.full(len(it.line), index) for index, it in enumerate(locks)])
    loose = which < 0
    which[loose] = own[cKDTree(ends).query(at[loose], workers=4)[1]] + BELOW
    pieces.append((at, normals_of(at, tris), tris, bare(places, light, clean, at), which))
    lists, count = [[] for _ in range(6)], 0
    for index, (at, side, tris, colour, whose) in enumerate(pieces):
        hold, tris = F.used(tris, len(at))
        uv = model["uv"][hold] if index == 0 else np.zeros((len(hold), 2))
        for it, value in zip(lists, (at[hold], side[hold], uv, tris + count, colour[hold], np.broadcast_to(whose, len(at))[hold])):
            it.append(value)
        count += len(hold)
    at, side, uv, tris, colour, whose = (np.concatenate(it) for it in lists)
    model = dict(
        places=at, normals=side, uv=uv, faces=tris.astype(np.int32), picture=model["picture"],
        light=colour.astype(np.float32), which=whose.astype(np.int16),
    )
    for spot in spec.get("mends", []):
        plugged(model, *spot)
    join = lambda name: np.concatenate([np.broadcast_to(getattr(it, name), len(it.line)) if np.ndim(getattr(it, name)) == 0 else getattr(it, name) for it in locks])
    for name in ("line", "ahead", "aside", "up", "wide", "thick", "long", "begins", "tone"):
        model[f"lock {name}"] = join(name).astype(np.float32)
    model["lock own"], model["lock edge"] = own, np.stack([line.around, line.up])
    if "glasses" in more:
        # Where sunglasses are pushed into it, which way they face, their left and what was up.
        model["glasses"] = more["glasses"]
    if "foot" in more:
        # Where the bun is, for what is stuck through it.
        model["bun"] = np.stack([more[it] for it in ("foot", "out", "right", "up")])
    model["lock look"] = np.array([spec.get("black", 0.011), spec.get("light", 0.16), spec.get("grey", 0.0), spec.get("sides", 0.0)])
    if "hue" in spec:
        model["lock hue"] = np.array(spec["hue"], float)
    print(f"  {len(locks)} locks, triangles: {[len(it[2]) for it in pieces]}")
    # The face that moves ends below them.
    around = np.linspace(-85.0, 85.0, 60)
    border = skull.at(way_of(around, line(around)))
    spots = np.array(marks["top"])
    order = np.argsort(border[:, 0])
    least = np.interp(spots[:, 0], border[order, 0], border[order, 1]) - 0.0040
    marks["top"] = np.column_stack([spots[:, 0], np.minimum(spots[:, 1], least)]).tolist()
    return model, marks


def patch(skull, line, reach=0.034):
    """The skin along the line where hair begins, as a surface of its own. On the neck there is `nape`."""
    around, up = np.arange(-180.0, 180.0, 0.8), np.arange(-60.0, 89.0, 0.8)
    a, b = np.meshgrid(around, up, indexing="ij")
    ways, inside = way_of(a, b).reshape(-1, 3), None
    inside = line.inside(ways)
    below = np.interp(np.abs(a.reshape(-1)), [95.0, 115.0], [reach, 0.003])
    chosen = (inside > -below) & (inside < 0.6 * reach)
    i, j = np.meshgrid(np.arange(len(around)), np.arange(len(up) - 1), indexing="ij")
    at = lambda i, j: ((i % len(around)) * len(up) + j).ravel()
    quads = np.stack([at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)], 1)
    quads = quads[chosen[quads].all(1)]
    hold, tris = F.used(np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]]), len(ways))
    return skull.at(ways[hold], np.full(len(hold), -0.0006)), tris


def turn_of(places):
    """How far around the neck they are from in front, in degrees."""
    return np.degrees(np.arctan2(places[:, 0], places[:, 2] - NECK[2])) % 360.0


def nape(skull, line, places, normals, neck=None, step=0.0010):
    """The skin of the neck that old hair had covered: as far from the middle of the neck as what is
    left of it and the head above are, and evenly in between. `neck` are the places and triangles of the
    body that it goes over into."""
    middle = NECK
    turns, heights = np.arange(40.0, 321.0, 1.0), np.arange(-0.170, 0.060, step)
    shape = (len(turns), len(heights))

    def cells(at):
        off = at - middle
        a = np.degrees(np.arctan2(off[:, 0], off[:, 2])) % 360.0
        i, j = np.round(a - turns[0]).astype(int), np.round((at[:, 1] - heights[0]) / step).astype(int)
        good = (i >= 0) & (i < shape[0]) & (j >= 0) & (j < shape[1])
        return i, j, np.hypot(off[:, 0], off[:, 2]), good

    def mean(at):
        i, j, far, good = cells(at)
        index = i[good] * shape[1] + j[good]
        many = np.bincount(index, minlength=shape[0] * shape[1])
        return (np.bincount(index, far[good], len(many)) / np.maximum(many, 1)).reshape(shape), many.reshape(shape) > 0

    off = unit((places - middle) * [1.0, 0.0, 1.0])
    left, there = mean(places[dot(normals, off) > 0.30])
    a, b = np.meshgrid(np.arange(turns[0] - 4.0, turns[-1] + 5.0, 0.5), np.arange(-60.0, 40.0, 0.35), indexing="ij")
    ways = way_of(a, b).reshape(-1, 3)
    head, above = mean(skull.at(ways[line.inside(ways) > -0.0015], -0.0006))
    there = ndimage.binary_closing(np.pad(there, 4), iterations=3)[4:-4, 4:-4] & (left > 0.0)
    # Nor does the edge of what is left count, which stood off with the hair on it.
    there &= ndimage.distance_transform_edt(np.pad(there, 1, mode="edge"))[1:-1, 1:-1] > 3.0
    above &= ~there
    known = there | above
    far, strong = np.where(there, left, head), np.full(shape, 4.0)
    if neck is not None:
        corners, tris = neck
        middles, sides = corners[tris].mean(1), unit(np.cross(corners[tris[:, 1]] - corners[tris[:, 0]], corners[tris[:, 2]] - corners[tris[:, 0]]))
        ahead = unit((middles - middle) * [1.0, 0.0, 1.0])
        tris = tris[(middles[:, 1] < -0.040) & (middles[:, 1] > -0.160) & (dot(sides, ahead) > 0.4) & (np.linalg.norm((middles - middle)[:, [0, 2]], axis=1) > 0.035)]
        share = np.array([[i, j, 12 - i - j] for i in range(13) for j in range(13 - i)]) / 12.0
        out, base = mean(np.einsum("sk,tkx->tsx", share, corners[tris]).reshape(-1, 3))
        base &= (heights[None] < -0.048) & (heights[None] > -0.150) & (np.abs(turns[:, None] - 180.0) < 90.0) & ~known
        # Less and less sure towards its edges, or there would be a crease. A neck leans ahead further up, by
        # different angles for everybody.
        end = np.array([np.min(heights[row], initial=-0.048) for row in above])[:, None]
        sure = smooth(end + 0.004, end - 0.045, heights[None]) * smooth(90.0, 55.0, np.abs(turns[:, None] - 180.0))
        far, strong = np.where(base, out - 0.0008, far), np.where(base, 10.0 ** (3.0 * sure - 4.6), strong)
        known |= base
    # As even as a thin plate that is held where something is known.
    count = known.size
    line_of = lambda size: sparse.diags([1.0, -2.0, 1.0], [0, 1, 2], shape=(size - 2, size))
    bend = sparse.vstack([
        sparse.kron(line_of(shape[0]), sparse.identity(shape[1])), sparse.kron(sparse.identity(shape[0]), line_of(shape[1])),
        1.4 * sparse.kron(sparse.diags([-1.0, 1.0], [0, 1], shape=(shape[0] - 1, shape[0])), sparse.diags([-1.0, 1.0], [0, 1], shape=(shape[1] - 1, shape[1]))),
    ]).tocsr()
    hold = sparse.diags((strong * known + 1e-6).ravel())
    result = spsolve((bend.T @ bend + hold).tocsc(), (strong * known * far).ravel()).reshape(shape)
    top = np.array([np.max(heights[row], initial=-0.02) + 0.004 for row in above])
    chosen = ndimage.binary_dilation(~there, iterations=8) & (heights[None] < top[:, None])
    # Only what reaches up to the hair: elsewhere nothing was hidden.
    label, _ = ndimage.label(chosen)
    chosen &= np.isin(label, np.unique(label[above & chosen]))
    result -= 0.0005 * ndimage.binary_dilation(there, iterations=1)
    a, y = np.meshgrid(np.radians(turns), heights, indexing="ij")
    at = np.stack([np.sin(a) * result, y, np.cos(a) * result], 2).reshape(-1, 3) + middle
    i, j = np.meshgrid(np.arange(shape[0] - 1), np.arange(shape[1] - 1), indexing="ij")
    index = lambda i, j: (i * shape[1] + j).ravel()
    quads = np.stack([index(i, j), index(i + 1, j), index(i + 1, j + 1), index(i, j + 1)], 1)
    quads = quads[chosen.ravel()[quads].all(1)]
    hold, tris = F.used(np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]]), count)
    print(f"  the nape: {there.mean():.2f} known, {len(tris)} triangles up to {at[hold][:, 1].max():.3f} and down to {at[hold][:, 1].min():.3f}")
    return at[hold], tris


def below_skin(at, skull, places, normals, deep=0.0007):
    """The same places, but nowhere above the skin that lies close to them."""
    places, normals = places.reshape(-1, 3)[::5], normals.reshape(-1, 3)[::5]
    side = skull.up(unit(at - skull.MIDDLE))
    far, index = cKDTree(places).query(at, k=6, workers=4)
    # How far out the skin is there, where it faces the same way.
    out = dot(at[:, None] - places[index], normals[index])
    aside = np.sqrt(np.maximum(far**2 - out**2, 0.0))
    good = (dot(normals[index], side[:, None]) > 0.6) & (aside < 0.004) & (np.abs(out) < 0.012)
    push = np.where(good, out + deep, 0.0).max(1)
    much = np.maximum(push, 0.0)
    return at - much[:, None] * side
