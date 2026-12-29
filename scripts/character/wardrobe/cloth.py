"""What cloth is painted with: where each pixel of a cut's picture lies on him, what threads, seams and zips look like
there, and colours. paint.py makes the pictures with it, and the files in looks/ say what each garment looks like.

Axes as in the game: y up, z ahead, x to his left. Lengths are in metres, unless a name says millimetres.
"""

import os

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
FOLDER = os.path.join(ROOT, "assets", "downloads", "wardrobe")
MM = 0.001
TAU = 2 * np.pi
# What the pieces of a shoe are, by the numbers that shoes.py gives them.
PARTS = ("side", "stay", "heel", "toe", "vamp", "tongue", "lining", "insole", "laces", "sole", "band")


def linear(value):
    """How much light an sRGB value from 0 to 1 stands for."""
    value = np.asarray(value, "f4")
    return np.where(value <= 0.04045, value / 12.92, ((np.maximum(value, 0) + 0.055) / 1.055) ** 2.4).astype("f4")


def shown(light):
    light = np.clip(light, 0, 1)
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055).astype("f4")


def colour(it):
    """A colour like "#1a2b3c", as light."""
    return linear(np.array([int(it[at : at + 2], 16) for at in (1, 3, 5)], "f4") / 255) if isinstance(it, str) else np.asarray(it, "f4")


def ramp(value, low, high):
    """From 0 to 1 as a number goes from `low` to `high`."""
    share = np.clip((value - low) / (high - low), 0, 1)
    return share * share * (3 - 2 * share)


def band(value, low, high, soft):
    """1 between two numbers and 0 outside of them, with edges so soft."""
    return np.clip((value - low) / soft + 0.5, 0, 1) * np.clip((high - value) / soft + 0.5, 0, 1)


def line(away, wide, soft):
    """1 as close to a line as half of `wide`."""
    return np.clip((0.5 * wide - np.abs(away)) / soft + 0.5, 0, 1)


def mixed(a, b, share):
    share = np.asarray(share, "f4")
    return a + (b - a) * (share[..., None] if share.ndim and share.ndim < np.ndim(a) + (np.ndim(a) == 1) else share)


SIDE = 1024
CHANCES = np.random.default_rng(7).random((SIDE, SIDE)).astype("f4")


def noise(u, v, seed=0):
    """Soft random numbers from 0 to 1, with one new number for each step of 1."""
    u, v = np.asarray(u, "f4") + 37.13 * seed + 500, np.asarray(v, "f4") + 91.7 * seed + 500
    i, j = np.floor(u).astype(np.int32), np.floor(v).astype(np.int32)
    p, q = u - i, v - j
    p, q = p * p * (3 - 2 * p), q * q * (3 - 2 * q)
    at = lambda di, dj: CHANCES[(j + dj) % SIDE, (i + di) % SIDE]
    top = at(0, 0) * (1 - p) + at(1, 0) * p
    return top * (1 - q) + (at(0, 1) * (1 - p) + at(1, 1) * p) * q


def clouds(u, v, seed=0, rounds=4):
    """The same with ever finer numbers on top of each other."""
    total, much = np.zeros(np.shape(u), "f4"), 0.5
    for it in range(rounds):
        total += much * noise(u * 2**it, v * 2**it, seed + 13 * it)
        much *= 0.5
    return total / (1 - 0.5**rounds)


def chance(i, j, seed=0):
    """One random number for each cell."""
    return CHANCES[(np.asarray(j, np.int64) * 7 + 131 * seed) % SIDE, (np.asarray(i, np.int64) * 13 + 57 * seed) % SIDE]


class Cut:
    """All pixels of a picture that a cut uses. For each it knows where that is on him (`x`, `y`, `z`), which way it
    faces, how far it is from each seam, and its place on the cloth as it lay on the table: `u` across and `v` up. On the
    trunk `u` is 0 in the middle of the front and of the back, on a sleeve or a leg it goes around that."""

    def __init__(self, name, size):
        held = np.load(os.path.join(FOLDER, "cuts", f"{name}.npz"))
        self.name, self.size = name, size
        faces, uv = held["faces"], held["uv"]
        self.at, corner, share = drawn(uv, size)
        three = faces[corner]
        give = lambda values: np.einsum("nk,nk...->n...", share, values[three]).astype("f4")
        flat = held["flat"] if "flat" in held else held["places"]
        self.x, self.y, self.z = give(flat).T
        self.now = give(held["places"])
        self.normal = give(held["normals"])
        self.normal /= np.maximum(np.linalg.norm(self.normal, axis=1, keepdims=True), 1e-6)
        self.layer = held["layer"][corner] if "layer" in held else np.zeros(len(corner), int)
        for key in ("neck", "hem", "cuff", "front", "arm"):
            setattr(self, key, give(held[f"to_{key}"]) if f"to_{key}" in held else np.full(len(corner), 9.0, "f4"))
        self.sleeve = give(held["sleeve"]) if "sleeve" in held else np.zeros(len(corner), "f4")
        # What a pixel of a shoe belongs to, and how far it is from the edge of that.
        self.part = held["part"][corner] if "part" in held else None
        self.edge = give(held["to_edge"]) if "to_edge" in held else None
        self.old = None
        if "picture" in held:
            old = linear(held["picture"] / 255.0)
            wide = old.shape[0] / size
            rows, columns = (((it + 0.5) * wide).astype(int) for it in np.divmod(self.at, size))
            self.old = old[rows, columns]
        # How large a pixel is on him.
        places = held["places"][faces]
        way = 0.5 * np.cross(places[:, 1] - places[:, 0], places[:, 2] - places[:, 0])
        large = np.linalg.norm(way, axis=1)
        self.pixel = float(np.sqrt(large.sum() / max(len(corner), 1)))
        # The large pieces of its picture are the front and the back of the cloth, and end at a seam. What is small
        # belongs to the side to which it faces.
        piece = pieces(uv)
        ahead, whole = np.bincount(piece, way[:, 2]), np.bincount(piece, large)
        side = np.where(whole > 0.04 * large.sum(), np.sign(ahead) * (np.abs(ahead) > 0.3 * whole), 0)[piece][corner]
        self.back = np.where(side == 0, self.normal[:, 2] < 0, side < 0)
        self.table(flat, faces, held)

    def table(self, flat, faces, held):
        """Works out `u` and `v`."""
        x, y, z = self.x, self.y, self.z
        self.on_arm = self.sleeve > 0.5
        self.v = y.copy()
        if self.part is not None:
            # Along a shoe, to its tip.
            self.u = z.copy()
        elif y.max() > 1.3:
            self.u = self.unrolled(x, y, z, flat[held["sleeve"] < 0.4] if "sleeve" in held else flat)
            arm = self.on_arm
            if arm.any():
                # From his shoulder down to his hand, and around that.
                side = np.sign(x[arm])
                shoulder = np.array([0.185, 1.42, -0.01])
                own = np.stack([np.abs(x[arm]), y[arm], z[arm]], 1)
                far = own[self.cuff[arm] < 0.03]
                way = (far.mean(0) if len(far) > 50 else own[own[:, 1] < np.quantile(own[:, 1], 0.05)].mean(0)) - shoulder
                self.long = float(np.linalg.norm(way))
                way /= np.linalg.norm(way)
                out = own - shoulder
                along = out @ way
                ahead = np.array([0, 0, 1.0]) - way[2] * way
                ahead /= np.linalg.norm(ahead)
                off = np.cross(way, ahead)
                turn = np.arctan2(out @ off, out @ ahead)
                # Its middle is on the outside of the arm.
                turn = np.angle(np.exp(1j * (turn - np.sign(np.array([1.0, 0, 0]) @ off) * np.pi / 2)))
                self.u[arm] = turn * 0.075
                self.v[arm] = 1.42 - along
                self.left = x > 0
        else:
            # Around each leg, from its outside, where it is 0, to the front, where it counts up.
            middle = 0.095 + 0.02 * ramp(-y, -0.5, -0.1)
            self.u = (np.arctan2(z - 0.005, np.abs(x) - middle) * 0.085).astype("f4")
            self.left = x > 0

    def unrolled(self, x, y, z, trunk):
        """How far around the trunk each pixel is, from the middle of the front or of the back."""
        heights = np.arange(0.86, 1.54, 0.01)
        sides = np.linspace(0, np.pi, 61)
        turn, row = np.arctan2(np.abs(trunk[:, 0]), trunk[:, 2]), trunk[:, 1]
        far = np.hypot(trunk[:, 0], trunk[:, 2])
        reach = np.zeros((len(heights), len(sides)))
        for i, h in enumerate(heights):
            own = np.abs(row - h) < 0.02
            if own.sum() < 30:
                reach[i] = np.nan
                continue
            cells = np.clip((turn[own] / np.pi * 60 + 0.5).astype(int), 0, 60)
            top = np.full(61, np.nan)
            for cell in np.unique(cells):
                top[cell] = np.quantile(far[own][cells == cell], 0.8)
            there = ~np.isnan(top)
            reach[i] = np.interp(np.arange(61), np.flatnonzero(there), top[there])
        good = ~np.isnan(reach[:, 0])
        reach = np.stack([np.interp(heights, heights[good], reach[good, it]) for it in range(61)], 1)
        for _ in range(4):
            reach[:, 1:-1] = (reach[:, :-2] + 2 * reach[:, 1:-1] + reach[:, 2:]) / 4
            reach[1:-1] = (reach[:-2] + 2 * reach[1:-1] + reach[2:]) / 4
        px, pz = reach * np.sin(sides), reach * np.cos(sides)
        long = np.concatenate([np.zeros((len(heights), 1)), np.hypot(np.diff(px, axis=1), np.diff(pz, axis=1)).cumsum(1)], 1)
        self.round = 2 * float(np.median(long[:, -1]))
        i = np.clip((y - heights[0]) / 0.01, 0, len(heights) - 1.001)
        turns = np.arctan2(np.abs(x), z)
        j = np.clip(turns / np.pi * 60, 0, 59.999)
        a, b = i.astype(int), j.astype(int)
        p, q = i - a, j - b
        at = lambda table: (table[a, b] * (1 - q) + table[a, b + 1] * q) * (1 - p) + (table[a + 1, b] * (1 - q) + table[a + 1, b + 1] * q) * p
        ahead = at(long)
        behind = at(long[:, [-1]] - long)
        # Where on the way around him it is, from the middle of the front to that of the back.
        self.turn = np.sign(x) * np.pi * ahead / np.maximum(ahead + behind, 1e-6)
        # Seen from outside `u` goes to the right on both sides.
        return np.where(self.back, -np.sign(x) * behind, np.sign(x) * ahead).astype("f4")

    def finish(self, light, gloss=0.0):
        """The picture, whose alpha says how much its cloth shines, with colours beyond the edges of its pieces."""
        size = self.size
        result = np.zeros((size * size, 4), "f4")
        known = np.zeros(size * size, bool)
        result[self.at, :3], known[self.at] = shown(light), True
        result[self.at, 3] = 0.25 * np.clip(gloss, 0, 1)
        result = result.reshape(size, size, 4)
        known = known.reshape(size, size)
        for _ in range(10):
            total, count = np.zeros_like(result), np.zeros((size, size, 1), "f4")
            for axis, step in ((0, 1), (0, -1), (1, 1), (1, -1)):
                near = np.roll(known, step, axis)
                total += np.roll(result, step, axis) * near[..., None]
                count += near[..., None]
            new = ~known & (count[..., 0] > 0)
            result[new] = total[new] / count[new]
            known |= new
        # What nobody sees is as the mean, which coarse versions need.
        result[~known] = result[known].mean(0)
        return (np.clip(result, 0, 1) * 255 + 0.5).astype("u1")


class Cloth:
    """A garment while it is painted: how much light each of its pixels gives back, and how much it shines. It knows
    all that its cut knows. `where` is always a share from 0 to 1 for each pixel, or for all of them."""

    def __init__(self, cut):
        self.cut = cut
        self.light = np.full((len(cut.at), 3), 0.5, "f4")
        self.shine = np.zeros(len(cut.at), "f4")
        self.worn_below = "#e8e6e1"
        self.trunk = ~cut.on_arm
        self.ahead = self.trunk & ~cut.back
        self.behind = self.trunk & cut.back

    def __getattr__(self, name):
        return getattr(self.cut, name)

    def dye(self, what, where=1.0):
        self.light = mixed(self.light, colour(what), where)

    def shade(self, much, where=1.0):
        self.light = self.light * (1 + np.asarray(where, "f4") * (np.asarray(much, "f4") - 1))[..., None]

    def gleam(self, much, where=1.0):
        self.shine = self.shine + (much - self.shine) * where

    def knit(self, rough=0.05):
        """No cloth is quite even: threads close up, and spots as large as a coin."""
        self.shade(1 + rough * (1.3 * noise(self.u / MM, self.v / MM, 3) - 0.65) + rough * (clouds(self.u / 0.03, self.v / 0.03, 4) - 0.5) * 1.6)

    def heather(self, other, much=0.35):
        """Threads of another colour among the others."""
        streaks = noise(self.u / (0.9 * MM), self.v / (4 * MM), 5) * 0.6 + noise(self.u / (4 * MM), self.v / (0.9 * MM), 6) * 0.4
        self.dye(other, much * ramp(streaks, 0.35, 0.75))

    def seam(self, away, much=0.62, wide=1.3 * MM):
        """Where two pieces of cloth meet, with a little shadow on both sides."""
        self.shade(much, line(away, wide, 1.2 * MM))
        self.shade(0.90, 1 - ramp(np.abs(away), 0, 7 * MM))

    def stitch(self, away, along, thread=None, every=3.4 * MM, wide=0.8 * MM):
        """A line of stitches, which lie in the cloth."""
        self.shade(0.86, line(away, 3.2 * MM, 1.6 * MM))
        on = line(away, wide, 0.9 * MM) * np.clip(4 * (0.36 - np.abs((along / every) % 1 - 0.5)), 0, 1)
        if thread is None:
            self.shade(1.16, on)
        else:
            self.dye(thread, 0.9 * on)

    def rib(self, where, along, every=2.9 * MM, deep=0.24):
        """Knitted ribs, as at collars and cuffs."""
        self.shade(1 - deep * (0.5 + 0.5 * np.cos(TAU * along / every)), where)

    @property
    def round_neck(self):
        """How far around his neck each pixel is."""
        return np.arctan2(self.x, self.z + 0.02) * 0.09

    def hems(self, thread=None, high=22 * MM, two=True):
        """The hem and the ends of the sleeves or legs, turned over and sewn."""
        for away in (self.hem, self.cuff):
            self.shade(0.86, 1 - ramp(away, 0, 2.5 * MM))
            self.stitch(away - high, self.u, thread)
            if two:
                self.stitch(away - high + 6 * MM, self.u, thread)

    def tee(self, cloth, collar=None, thread=None, high=19 * MM, ribbed=True):
        """What every T-shirt has: its colour, a ribbed collar, seams and hems."""
        self.dye(cloth)
        if collar:
            self.dye(collar, 1 - ramp(self.neck, high - 0.6 * MM, high + 0.6 * MM))
        self.knit()
        if ribbed:
            self.rib(1 - ramp(self.neck, high - 2 * MM, high), self.round_neck)
        self.seam(self.neck - high)
        self.seam(self.arm, 0.70)
        self.hems(thread)

    def stripes(self, value, bands):
        """Bands of colour where a number lies between two others: (from, to, colour)."""
        for low, high, what in bands:
            self.dye(what, band(value, low, high, 1.0 * MM))

    def grain(self, much=1.0, fine=26):
        """What the cloth of the cut was like that it was made from: its folds and seams."""
        light = self.old @ np.array([0.2126, 0.7152, 0.0722], "f4") + 0.004
        around = blurred(light, self.at, self.size, max(fine * self.size // 2048, 2))
        self.shade(np.clip(light / around, 0.3, 1.8) ** much)

    def trousers(self, cloth, thread=None, grain=1.0, high=26 * MM, two=False, seams=True):
        """What trousers have, long or short: their colour, seams along both sides of the legs, and hems."""
        self.dye(cloth)
        self.knit(0.04)
        self.grain(grain)
        if seams:
            leg = self.y < 0.86
            self.seam(np.where(leg, self.u, 1.0), 0.68)
            self.seam(np.where(leg & (self.y < 0.78), 0.267 - np.abs(self.u), 1.0), 0.72)
            self.stitch(np.where(leg, self.u + 4 * MM, 1.0), self.v, thread)
        self.hems(thread, high, two)

    def shirt(self, cloth, thread=None, grain=0.0, ends=None, high=16 * MM):
        """What shirts and jackets have: their colour, seams at the shoulders, and hems. `ends` is the colour of ribs at
        the hem and at the ends of the sleeves."""
        self.dye(cloth)
        self.knit(0.045)
        if grain:
            self.grain(grain)
        self.seam(self.arm, 0.62)
        self.stitch(np.where(self.on_arm, 1.0, self.arm - 4 * MM), self.v + self.u, thread)
        if ends:
            on = np.maximum(1 - ramp(self.hem, 0.046, 0.048), (1 - ramp(self.cuff, 0.046, 0.048)) * self.on_arm)
            self.dye(ends, on)
            self.rib(on, self.u, 4 * MM)
            self.seam(self.hem - 0.047, 0.55)
            self.seam(np.where(self.on_arm, self.cuff - 0.047, 1.0), 0.55)
        else:
            self.hems(thread, high, False)

    def yoke(self, what=None, thread=None, high=1.36, drop=0.0):
        """The part over his shoulders, front and back."""
        away = self.v - high + drop * np.abs(self.u) * ~self.cut.back
        on = ramp(away, -0.5 * MM, 0.5 * MM) * self.trunk
        if what is not None:
            self.dye(what, on)
        self.seam(np.where(self.trunk, away, 1.0), 0.6)
        self.stitch(np.where(self.trunk, away - 4 * MM, 1.0), self.u, thread)

    def shoe(self, side, sole="#e4e1da", laces="#e9e7e3", thread=None, gloss=0.35, **parts):
        """A shoe: what is not named has the colour of its sides."""
        for index, name in enumerate(PARTS):
            what = dict(side=side, sole=sole, laces=laces, lining="#2b2b2d", insole="#3a3a3c").get(name, side)
            on = self.part == index
            self.dye(parts.get(name, what), on)
            self.gleam(gloss if name not in ("laces", "lining", "insole", "sole") else 0.25 if name == "sole" else 0.0, on)
        self.shade(1 + 0.07 * (noise(self.u / MM, (self.v + self.x) / MM, 3) - 0.5) + 0.05 * (clouds(self.u / 0.02, (self.v + self.x) / 0.02, 4) - 0.5))
        leather = np.isin(self.part, [PARTS.index(it) for it in ("side", "stay", "heel", "toe", "vamp", "tongue")])
        self.rib((self.part == PARTS.index("band")) * 1.0, self.u, 3.2 * MM, 0.30)
        self.shade(0.60, line(self.edge, 1.6 * MM, 1.2 * MM))
        self.shade(0.88, 1 - ramp(self.edge, 0, 5 * MM))
        self.stitch(np.where(leather & (self.part != PARTS.index("vamp")), self.edge - 3.2 * MM, 1.0), self.u + self.v, thread, 2.8 * MM, 0.7 * MM)
        # A groove runs around the sole, and dirt gathers at its foot.
        rubber = self.part == PARTS.index("sole")
        self.shade(0.72, line(self.v - 3 * MM, 1.4 * MM, 1.0 * MM) * rubber)
        self.shade(0.80, ramp(-self.v, 0.016, 0.026) * rubber)

    @property
    def outer(self):
        """The sides of a shoe, from its heel to its laces."""
        return np.isin(self.part, [PARTS.index("side"), PARTS.index("heel"), PARTS.index("stay")]) * (np.abs(self.normal[:, 0]) > 0.35)

    def badge(self, picture, wide, along=0.03, high=0.040, turn=0.0, **more):
        """A sign on both sides of a shoe. Its tip is ahead on the right of it."""
        across, up = self.u - along, self.v - high
        if turn:
            across, up = across * np.cos(turn) + up * np.sin(turn), up * np.cos(turn) - across * np.sin(turn)
        self.stamp(picture, across, up, wide, self.outer * 1.0, **more)

    def denim(self, dark, light, thread="#b9803a", wash=1.0, gone=0.0):
        """Jeans, with the seams, pockets and worn places of those that they were cut from. `wash` above 1 leaves them
        darker, and `gone` takes all that is worn out of them."""
        old = self.old
        lit = np.log(old @ np.array([0.2126, 0.7152, 0.0722], "f4") + 0.003)
        low, high = np.quantile(lit[::37], [0.03, 0.985])
        share = np.clip((lit - low) / (high - low), 0, 1) ** wash
        if gone:
            share = share * (1 - gone) + gone * np.clip(0.42 + 0.9 * (share - blurred(share, self.at, self.size, 40 * self.size // 2048)), 0, 1)
        self.dye(mixed(np.broadcast_to(colour(dark), old.shape), colour(light), share))
        self.shade(0.94 + 0.12 * (((self.u + self.v) / (1.5 * MM)) % 1))
        self.dye(thread, 0.85 * ramp(old[:, 0] / np.maximum(old[:, 2], 1e-3), 1.05, 1.6) * ramp(old[:, 0], 0.03, 0.10))

    def aside(self, picture, high, wide, where=1.0, both=True, ahead=0.0, **more):
        """Prints a picture on the outside of a leg, or of both."""
        across = np.where(self.left, -self.u, self.u) - ahead
        where = np.asarray(where) * (np.abs(self.u) < 0.13) * (self.y < 0.86)
        self.stamp(picture, across, self.v - high, wide, where if both else where * self.left, **more)

    def thigh_pockets(self, top=0.685, wide=0.150, high=0.175, flap=0.052, what=None, thread=None, snap=None):
        """Large pockets on the outsides of his thighs, with flaps."""
        across, down = np.where(self.left, -self.u, self.u) - 6 * MM, top - self.y
        out = np.abs(self.u) < 0.13
        for low, more in ((high, 0.0), (flap, 3 * MM)):
            inside = np.minimum(np.minimum(0.5 * wide + more - np.abs(across), down + more), low - down)
            self.patch(np.where(out, inside, -1), across + down, what, thread)
        if snap:
            for side in (-0.045, 0.045):
                on = np.clip((5 * MM - np.hypot(across - side, down - flap + 13 * MM)) / MM + 0.5, 0, 1) * out
                self.dye(snap, on)
                self.gleam(0.8, on)

    def seat_pockets(self, what=None, thread=None):
        """On his back side, of which his shirt leaves the lower half to see."""
        across, down = np.abs(self.x) - 0.085, 0.885 - self.y
        inside = np.minimum(np.minimum(0.062 - np.abs(across), down), 0.135 - 0.018 * np.abs(across) / 0.062 - down)
        self.patch(np.where(self.normal[:, 2] < -0.2, inside, -1), across + down, what, thread)

    def hip_pockets(self, thread=None):
        """Slanting openings at his hips."""
        slant = (self.z + 0.02 - 0.55 * (self.y - 0.785)) * 0.88
        there = (np.abs(self.x) > 0.09) & (self.y > 0.785) & (self.z > -0.03)
        self.seam(np.where(there, slant, 1.0), 0.45, 2 * MM)
        self.stitch(np.where(there, slant - 5 * MM, 1.0), self.y, thread)

    def stamp(self, picture, across, up, wide, where=1.0, much=0.96, gloss=0.18):
        """Prints a picture so wide with its middle at 0 of `across` and `up`, which count in metres."""
        high, long = picture.shape[:2]
        some = np.flatnonzero(np.broadcast_to(where, self.u.shape) * (np.abs(across) < 0.5 * wide) * (np.abs(up) < 0.5 * wide * high / long) > 0)
        i = (across[some] / wide + 0.5) * long - 0.5
        j = (0.5 - up[some] / (wide * high / long)) * high - 0.5
        got = sampled(picture, i, j)
        share = got[:, 3] * much * np.broadcast_to(where, self.u.shape)[some]
        # The threads show through a little.
        share = share * (0.93 + 0.07 * noise(self.u[some] / MM, self.v[some] / MM, 9))
        ink = got[:, :3] / np.maximum(got[:, 3:], 1e-4)
        self.light[some] = mixed(self.light[some], ink, share)
        self.shine[some] += (gloss - self.shine[some]) * share

    def chest(self, picture, wide, high=1.27, aside=0.0, **more):
        self.stamp(picture, self.u - aside, self.v - high, wide, self.ahead, **more)

    def shoulders(self, picture, wide, high=1.24, aside=0.0, **more):
        """On his back."""
        self.stamp(picture, self.u - aside, self.v - high, wide, self.behind, **more)

    def both(self, picture, wide, high=1.25, larger=1.15, aside=0.0, **more):
        """On his chest, and somewhat larger on his back, which one sees most of the time."""
        self.chest(picture, wide, high, aside, **more)
        self.shoulders(picture, wide * larger, high + 0.01, aside, **more)

    def tiled(self, picture, wide, where=1.0, u=None, v=None, much=1.0, turn=0.0):
        """Cloth that is printed all over with a picture whose edges fit each other."""
        u, v = self.u if u is None else u, self.v if v is None else v
        if turn:
            u, v = u * np.cos(turn) - v * np.sin(turn), u * np.sin(turn) + v * np.cos(turn)
        high, long = picture.shape[:2]
        # Front, back and sleeves are cut from different places of it.
        shift = 0.37 * self.cut.back + 0.21 * self.on_arm + 0.13 * (self.on_arm & (self.x > 0))
        got = sampled(picture, ((u / wide + shift) * long) % long, ((-v / (wide * high / long) + shift) * high) % high, True)
        self.light = mixed(self.light, got[:, :3] / np.maximum(got[:, 3:], 1e-4), got[:, 3] * much * where)

    def pocket(self, middle, top, wide, high, flap=0.0, what=None, thread=None, both=True, point=0.0):
        """A pocket on his chest, or on both sides of it, with stitches around it. `point` lets it end in one."""
        u = np.abs(self.u) if both else self.u
        across, down = u - middle, top - self.v
        low = high - point * np.abs(across) / (0.5 * wide)
        inside = np.minimum(np.minimum(0.5 * wide - np.abs(across), down), low - down)
        self.patch(np.where(self.ahead, inside, -1), across + down, what, thread)
        if flap:
            low = flap - 0.35 * flap * np.abs(across) / (0.5 * wide)
            inside = np.minimum(np.minimum(0.5 * wide + 2 * MM - np.abs(across), down + 3 * MM), low - down)
            self.patch(np.where(self.ahead, inside, -1), across + down, what, thread)

    def patch(self, inside, along, what=None, thread=None):
        """Cloth sewn onto cloth: `inside` is how far each pixel is from its edge."""
        self.shade(0.80, ramp(inside, -6 * MM, 0) * (inside < 0))
        if what is not None:
            self.dye(what, ramp(inside, -0.5 * MM, 0.5 * MM))
        self.shade(0.60, line(inside, 1.2 * MM, 1.0 * MM))
        self.stitch(np.where(inside > 0, inside - 3.5 * MM, 1.0), along, thread)

    def zip(self, tape, teeth="#c9c9c6", wide=9 * MM, thread=None):
        """A zip down the front. Where the front is open, half of it is at each of its edges."""
        opens = self.front.min() < 1
        away = self.front if opens else np.where(self.ahead, np.abs(self.u), 9.0)
        side = self.x > 0
        self.shade(0.72, ramp(away, wide + 7 * MM, wide) * (away > wide))
        on = band(away, -1, wide, 0.8 * MM)
        self.dye(tape, on)
        self.shade(1 - 0.22 * (((self.v + 0.6 * away) / (1.6 * MM)) % 1 > 0.5), on)
        self.shade(0.55, line(away - wide, 1.2 * MM, 0.8 * MM))
        self.stitch(away - wide - 4 * MM, self.v, thread)
        tooth = band(away, -1, 2.9 * MM, 0.6 * MM)
        self.dye(teeth, tooth)
        self.shade(0.45 + 0.65 * (((self.v / (2.7 * MM) + 0.5 * side) % 1) < 0.62), tooth)
        self.gleam(0.9, tooth)
        own = away < 2 * MM
        if not own.any():
            return
        # The slider waits at the top, or down at one side.
        at = self.v[own & side].min() + 11 * MM if opens else self.v[own].max() - 20 * MM
        down = at - self.v
        slider = band(away, -1, 5.2 * MM, 0.7 * MM) * band(down, -7 * MM, 7 * MM, 0.7 * MM) * (side if opens else 1)
        pull = band(away, -1, 3.2 * MM, 0.7 * MM) * band(down, 8 * MM, 31 * MM, 0.7 * MM) * (0 if opens else 1)
        both = np.maximum(slider, pull)
        self.shade(0.55, ramp(away, 9 * MM, 3 * MM) * band(down, -8 * MM, 33 * MM, 3 * MM) * (0 if opens else 1))
        self.dye(teeth, both)
        self.shade(0.7 + 0.5 * ramp(away, 4 * MM, 0), both)
        self.gleam(1.0, both)

    def finish(self):
        """What is worn below an open front is plain, whatever was painted on it."""
        low = self.layer == 1
        if low.any():
            self.light[low] = colour(self.worn_below)
            self.shine[low] = 0
            before = self.light.copy()
            self.knit()
            self.rib(1 - ramp(self.neck, 17 * MM, 19 * MM), self.round_neck)
            self.seam(self.neck - 19 * MM)
            self.light = np.where(low[:, None], self.light, before)
        return self.cut.finish(np.clip(self.light, 0.012, 0.82), self.shine)


def sampled(picture, i, j, around=False):
    """What a picture shows between its pixels."""
    high, long = picture.shape[:2]
    a, b = np.floor(i).astype(int), np.floor(j).astype(int)
    p, q = (i - a)[:, None], (j - b)[:, None]
    at = lambda x, y: picture[y % high, x % long] if around else picture[np.clip(y, 0, high - 1), np.clip(x, 0, long - 1)]
    return (at(a, b) * (1 - p) + at(a + 1, b) * p) * (1 - q) + (at(a, b + 1) * (1 - p) + at(a + 1, b + 1) * p) * q


def pieces(uv):
    """Which faces hang together in a picture: a number for each."""
    corners = np.unique(np.round(uv.reshape(-1, 2) * 65536).astype(np.int64) @ [1 << 20, 1], return_inverse=True)[1].reshape(-1, 3)
    own = np.arange(corners.max() + 1)
    while True:
        least = own[corners].min(1)
        new = own.copy()
        for it in range(3):
            np.minimum.at(new, corners[:, it], least)
        new = new[new]
        if (new == own).all():
            return np.unique(own[corners[:, 0]], return_inverse=True)[1]
        own = new


def drawn(uv, size):
    """Which pixels the faces cover: the number of each, the face, and the shares of its corners."""
    points = uv.astype(float) * size
    low = np.maximum(np.floor(points.min(1) - 0.5).astype(int), 0)
    high = np.minimum(np.ceil(points.max(1) + 0.5).astype(int), size - 1)
    owner = np.full(size * size, -1, np.int32)
    shares = np.zeros((size * size, 3), "f4")
    deep = np.full(size * size, -9.0, "f4")
    wide, tall = high[:, 0] - low[:, 0] + 1, high[:, 1] - low[:, 1] + 1
    # Faces with boxes of about the same size are done together.
    group = np.maximum(wide, tall)
    for limit_low, limit in ((0, 4), (4, 8), (8, 12), (12, 18), (18, 28), (28, 48), (48, 96), (96, size)):
        some = np.flatnonzero((group > limit_low) & (group <= limit) & (wide > 0) & (tall > 0))
        step = max(1, 4_000_000 // (limit * limit))
        for start in range(0, len(some), step):
            own = some[start : start + step]
            n = int(group[own].max())
            dx, dy = np.meshgrid(np.arange(n), np.arange(n))
            px = low[own, 0][:, None] + dx.ravel()[None]
            py = low[own, 1][:, None] + dy.ravel()[None]
            a, b, c = (points[own, it][:, None] for it in range(3))
            cx, cy = px + 0.5, py + 0.5
            whole = (b[..., 0] - a[..., 0]) * (c[..., 1] - a[..., 1]) - (b[..., 1] - a[..., 1]) * (c[..., 0] - a[..., 0])
            whole = np.where(np.abs(whole) < 1e-9, 1e-9, whole)
            one = ((c[..., 0] - b[..., 0]) * (cy - b[..., 1]) - (c[..., 1] - b[..., 1]) * (cx - b[..., 0])) / whole
            two = ((a[..., 0] - c[..., 0]) * (cy - c[..., 1]) - (a[..., 1] - c[..., 1]) * (cx - c[..., 0])) / whole
            three = 1 - one - two
            least = np.minimum(np.minimum(one, two), three)
            # A pixel beside a face still belongs to it if its middle is close enough.
            slack = -0.75 * np.maximum(np.maximum(np.hypot(*(b - a).transpose(2, 0, 1)), np.hypot(*(c - b).transpose(2, 0, 1))), np.hypot(*(a - c).transpose(2, 0, 1))) / np.abs(whole)
            inside = (least >= slack) & (px < size) & (py < size)
            who, which = np.nonzero(inside)
            cell = py[who, which] * size + px[who, which]
            depth = np.minimum(least[who, which], 0)
            order = np.argsort(depth, kind="stable")
            who, which, cell, depth = who[order], which[order], cell[order], depth[order]
            better = depth > deep[cell]
            who, which, cell, depth = who[better], which[better], cell[better], depth[better]
            deep[cell], owner[cell] = depth, own[who]
            shares[cell] = np.stack([one[who, which], two[who, which], three[who, which]], 1)
    at = np.flatnonzero(owner >= 0)
    share = np.clip(shares[at], 0, 1)
    return at, owner[at], share / share.sum(1, keepdims=True)


def blurred(values, at, size, reach):
    """Numbers at some pixels of a picture, evened out over so many pixels to each side."""
    values = np.asarray(values, "f4").reshape(len(at), -1)
    whole = np.zeros((size * size, values.shape[1] + 1), "f4")
    whole[at, :-1], whole[at, -1] = values, 1
    whole = whole.reshape(size, size, -1)
    for _ in range(2):
        for axis in (0, 1):
            sums = np.cumsum(np.pad(whole, [(reach + 1, reach) if it == axis else (0, 0) for it in range(3)]), axis, dtype="f8")
            n = whole.shape[axis]
            high, low = np.take(sums, np.arange(n) + 2 * reach + 1, axis), np.take(sums, np.arange(n), axis)
            whole = ((high - low) / (2 * reach + 1)).astype("f4")
    whole = whole.reshape(size * size, -1)[at]
    return (whole[:, :-1] / np.maximum(whole[:, -1:], 1e-6)).squeeze()
