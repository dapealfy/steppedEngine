"""What stands out of the skin and what lies deeper: bones, tendons, veins, nails, creases and fine lines.
All of it is worked out for places on the arm at rest, so that the mesh and the pictures of the skin can
ask for the same thing. Heights are in millimetres here, and so are all other lengths.

`Relief.large` is what the mesh can show, `Relief.small` all that is finer.
"""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from arm import FINGERS, NAMES, smooth, unit

bell = lambda far, wide: np.exp(-0.5 * (far / wide) ** 2)


def noise(points, seed):
    """Random numbers from 0 to 1 that change smoothly from place to place."""
    whole = np.floor(points).astype(np.int64)
    part = points - whole
    part = part * part * (3.0 - 2.0 * part)
    total = np.zeros(len(points))
    for corner in range(8):
        step = np.array([corner & 1, corner >> 1 & 1, corner >> 2 & 1])
        total += np.prod(np.where(step, part, 1.0 - part), 1) * lot(whole + step, seed)
    return total


def lot(cells, seed):
    """One random number from 0 to 1 for each cell of a grid."""
    mixed = (cells[..., 0] * 73856093 ^ cells[..., 1] * 19349663 ^ cells[..., 2] * 83492791 ^ seed * 2654435761) & 0xFFFFFFFF
    mixed = (mixed ^ mixed >> 15) * 2246822519 & 0xFFFFFFFF
    mixed = (mixed ^ mixed >> 13) * 3266489917 & 0xFFFFFFFF
    return (mixed ^ mixed >> 16) / 2**32


def cloudy(points, seed, steps=3):
    """Noise of several sizes at once, around 0."""
    total, much = np.zeros(len(points)), 0.0
    for it in range(steps):
        total += (noise(points * 2.0**it + 7.3 * it, seed + it) - 0.5) * 0.55**it
        much += 0.55**it
    return 2.0 * total / much


def cells(points, seed, ragged=0.85):
    """How far each place is from the border between two cells of a network without order: 0 on the border.
    A cell is about 1 wide."""
    result = np.zeros(len(points), np.float32)
    steps = np.array([[x, y, z] for x in (-1, 0, 1) for y in (-1, 0, 1) for z in (-1, 0, 1)])
    for begin in range(0, len(points), 200000):
        own = points[begin : begin + 200000]
        whole = np.floor(own).astype(np.int64)
        first, second = np.full(len(own), 9.0), np.full(len(own), 9.0)
        for step in steps:
            cell = whole + step
            middle = cell + 0.5 + ragged * (np.stack([lot(cell, seed + it) for it in range(3)], 1) - 0.5)
            far = np.linalg.norm(own - middle, axis=1)
            second = np.where(far < first, first, np.minimum(second, far))
            first = np.minimum(first, far)
        result[begin : begin + 200000] = second - first
    return result


def to_line(flat, line):
    """How far each place is from a line through some points, and how far along it that is (0 to 1)."""
    line = np.asarray(line, float)
    best, along = np.full(len(flat), 1e9), np.zeros(len(flat))
    long = np.linalg.norm(np.diff(line, axis=0), axis=1)
    begin = np.concatenate([[0.0], np.cumsum(long)])
    for it in range(len(line) - 1):
        way = line[it + 1] - line[it]
        share = np.clip(((flat - line[it]) @ way) / max(way @ way, 1e-12), 0.0, 1.0)
        far = np.linalg.norm(flat - line[it] - share[:, None] * way, axis=1)
        near = far < best
        best[near], along[near] = far[near], (begin[it] + share[near] * long[it]) / begin[-1]
    return best, along


def curve(points, steps=8):
    """A smooth line through some points."""
    points = np.asarray(points, float)
    ends = np.concatenate([[2 * points[0] - points[1]], points, [2 * points[-1] - points[-2]]])
    result = []
    for it in range(1, len(ends) - 2):
        a, b, c, d = ends[it - 1 : it + 3]
        for t in np.linspace(0.0, 1.0, steps, endpoint=False):
            result.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3))
    return np.array(result + [points[-1]])


# The nails: how far to the side of the last bone their middle is, half as wide as they are, where they begin
# and end on the way from the last joint to the tip, and the largest radius that their bend across may have.
NAILS = {
    "thumb": (0.9, 7.0, 15.6, 30.4, 22.0), "index": (-0.5, 5.2, 13.0, 27.2, 16.0), "middle": (-1.1, 4.9, 13.2, 26.0, 16.0),
    "ring": (-0.2, 4.7, 14.0, 27.4, 15.0), "little": (-0.4, 3.9, 12.6, 21.2, 13.0),
}

# Lines of the palm: places from above on the hand at rest, how deep, how wide, and how dark.
PALM = [
    ([(38, 84), (30, 80), (21, 73), (14, 64), (8.5, 54), (5.0, 44), (3.2, 34), (3.0, 24), (5.0, 15), (8.0, 9)], 0.62, 0.55, 1.0),
    ([(37, 82), (24, 78), (8, 73), (-10, 67), (-24, 60), (-33, 52)], 0.5, 0.5, 0.9),
    ([(1.5, 12), (-1.0, 24), (-3.5, 38), (-5.0, 52), (-6.0, 70)], 0.20, 0.45, 0.55),
    ([(17, 62), (11.5, 52), (8.5, 42), (7.5, 32), (9.0, 23)], 0.20, 0.40, 0.5),
    ([(-14, 13), (-12, 24), (-13, 37), (-17, 50)], 0.16, 0.40, 0.4),
    # The wrist: none of its lines goes all the way across.
    ([(-24, 5.0), (-15, 6.4), (-5, 7.8), (6, 7.5), (15, 6.3), (22, 4.2)], 0.22, 0.46, 0.55),
    ([(1, 3.6), (9, 2.8), (17, 0.8)], 0.10, 0.38, 0.35),
    ([(-25, -3.6), (-14, -2.8), (-3, -1.2), (7, -1.8)], 0.13, 0.42, 0.38),
    ([(1, -3.0), (12, -3.4), (24, -6.5)], 0.17, 0.42, 0.45),
    ([(-16, -12.6), (-7, -11.2), (3, -11.8)], 0.08, 0.40, 0.25),
    ([(-9, 11.8), (1, 11.0), (11, 9.2)], 0.12, 0.36, 0.35),
]


class Relief:
    def __init__(self, arm, rest, triangles):
        """`rest` are the places of the fine mesh at rest."""
        self.arm = arm
        self.tree = BVHTree.FromPolygons((rest * 1000.0).tolist(), triangles.tolist())
        self.heads, self.tails = arm.heads * 1000.0, arm.tails * 1000.0
        self.frames = {}
        for finger, own in zip(FINGERS, arm.nails):
            up = unit(arm.side[own].mean(0))
            for joint in (1, 2, 3):
                it = NAMES.index(f"{finger}{joint}")
                along = unit(arm.tails[it] - arm.heads[it])
                out = unit(up - along * (up @ along))
                # Which way is across, which along, and which out of the back of the finger.
                self.frames[f"{finger}{joint}"] = (self.heads[it], np.stack([np.cross(along, out), along, out], 1))
        self.fit_nails(rest * 1000.0)
        self.find_lines()

    def local(self, name, places):
        """Places as seen from a bone: across, along, and out of its back."""
        head, frame = self.frames[name]
        return (places - head) @ frame

    def of(self, follows, *names):
        return follows[:, [NAMES.index(it) for it in names]].sum(1)

    def fit_nails(self, rest):
        """How high the surface lies where the nails are, as a gentle hill that bends across and along."""
        self.hills = {}
        for finger, (aside, half, begin, end, bend) in NAILS.items():
            flat = self.local(finger + "3", rest)
            u, v = flat[:, 0] - aside, flat[:, 1] - 0.5 * (begin + end)
            near = (np.abs(u) < 0.92 * half) & (np.abs(v) < 0.46 * (end - begin)) & (flat[:, 2] > 0.0)
            hill = np.linalg.lstsq(self.powers(u[near], v[near]), flat[near, 2], rcond=None)[0]
            # At least as bent as real ones are.
            hill[3], hill[4] = min(hill[3], -0.5 / bend), min(hill[4], -0.004)
            hill[:3] += np.linalg.lstsq(self.powers(u[near], v[near])[:, :3], flat[near, 2] - self.powers(u[near], v[near]) @ hill, rcond=None)[0]
            self.hills[finger] = hill
            print(f"{finger}: its nail bends across with a radius of {-0.5 / hill[3]:.1f} mm, along with one of {-0.5 / hill[4]:.0f} mm")

    @staticmethod
    def powers(u, v):
        return np.stack([np.ones(len(u)), u, v, u * u, v * v], 1)

    def on_skin(self, origin, way):
        """Where one comes out who goes from a place inside of the arm in some direction."""
        way = unit(np.asarray(way, float))
        origin = np.asarray(origin, float)
        hit = self.tree.ray_cast(Vector(origin + way * 70.0), Vector(-way), 70.0)[0]
        return np.array(hit) if hit is not None else origin + way * 15.0

    def find_lines(self):
        """Tendons and veins as lines on the skin."""
        frame = lambda name: self.frames[name]
        back = lambda name, share, turn=0.0: self.on_skin(
            frame(name)[0] + share * (self.tails - self.heads)[NAMES.index(name)],
            np.cos(np.radians(turn)) * frame(name)[1][:, 2] + np.sin(np.radians(turn)) * frame(name)[1][:, 0],
        )
        at = lambda x, y, z=0.0, way=(0.0, 0.0, 1.0): self.on_skin((x, y, z), way)
        # The bone of the lower arm that ends beside the thumb is where the wrist is.
        side = lambda y, turn, x=0.0: self.on_skin((x, y, 4.0), (np.cos(np.radians(turn)), 0.0, np.sin(np.radians(turn))))
        self.tendons = [
            # On the inside of the wrist two strings stand out as the hand holds something.
            (curve([at(3.0, 9), at(3.5, 0), at(3.0, -15), at(1.0, -40), at(-2.0, -75), at(-4.0, -120)]), 0.72, 2.4),
            (curve([at(13.5, 10), at(13.0, 0), at(12.0, -15), at(9.5, -40), at(6.5, -75), at(3.0, -115)]), 0.60, 2.5),
            # That which stretches the thumb runs down its back and past the wrist.
            (curve([back("thumb3", 0.10), back("thumb2", 0.75), back("thumb2", 0.40), back("thumb2", 0.05), back("thumb1", 0.45, 8), side(20, -22), side(2, -40)]), 0.55, 2.0),
            (curve([back("thumb2", 0.08, -28), back("thumb1", 0.55, -32), side(24, 8), side(6, 2), side(-12, -6)]), 0.70, 2.3),
        ]
        for finger, x in (("index", 6), ("middle", 1), ("ring", -5), ("little", -11)):
            self.tendons.append((curve([back(finger + "1", 0.0), at(*(0.55 * self.heads[NAMES.index(finger + "1")][:2] + 0.45 * np.array([x, 15.0])), 0.0, (0, 0, -1)), at(x, 14, 0.0, (0, 0, -1))]), 0.65, 1.9))
        self.veins = [
            # From the back of the thumb over the wrist and up the arm.
            (curve([back("thumb2", 0.45, -38), back("thumb2", 0.05, -45), back("thumb1", 0.40, -52), side(26, -8), side(8, 14), side(-14, 22), side(-38, 14), side(-66, 24), side(-100, 16), side(-150, 26)]), 0.62, 1.25),
            (curve([side(-38, 14), side(-58, 40), side(-82, 52), side(-120, 70)]), 0.42, 1.0),
            (curve([at(-9, -16), at(-7, -34), at(-12, -56), at(-8, -84), at(-13, -120)]), 0.30, 1.0),
            (curve([at(9, 3), at(18, -14), at(16, -34), at(20, -52)]), 0.26, 0.9),
            (curve([at(-30, 60, 0, (0, 0, -1)), at(-22, 44, 0, (0, 0, -1)), at(-14, 30, 0, (0, 0, -1)), at(-6, 8, 0, (0, 0, -1)), at(2, -20, 0, (0, 0, -1)), at(8, -60, 0, (0, 0, -1))]), 0.70, 1.3),
            (curve([at(24, 78, 0, (0, 0, -1)), at(16, 56, 0, (0, 0, -1)), at(4, 40, 0, (0, 0, -1)), at(-14, 30, 0, (0, 0, -1))]), 0.60, 1.2),
        ]

    # ---- what the mesh can show ----

    def large(self, places, normals, follows):
        """How far the skin lies further out than that of the smooth mesh."""
        places = places * 1000.0
        result = np.zeros(len(places))
        # Bones: joints are thicker than what lies between them.
        for finger in FINGERS:
            thick = 1.15 if finger == "thumb" else 0.75
            for joint, much in ((2, 0.55), (3, 0.6)) if finger != "thumb" else ((2, 0.9), (3, 0.75)):
                flat = self.local(f"{finger}{joint}", places)
                own = self.of(follows, f"{finger}{joint - 1}", f"{finger}{joint}")
                out = normals @ self.frames[f"{finger}{joint}"][1][:, 2]
                sides = np.abs(normals @ self.frames[f"{finger}{joint}"][1][:, 0])
                # The knuckle has a hump on each side of its middle.
                hump = 0.8 * sides + 0.75 * np.clip(out, 0.0, 1.0) * (0.75 + 0.35 * np.minimum(np.abs(flat[:, 0]) / 6.0, 1.0))
                result += much * thick * bell(flat[:, 1], 5.5 if finger == "thumb" else 4.0) * hump * own
                long = np.linalg.norm((self.tails - self.heads)[NAMES.index(f"{finger}{joint}")])
                if joint == 2:
                    result -= 0.65 * thick * bell(flat[:, 1] - 0.52 * long, 0.20 * long) * (0.9 * sides + 0.35 * np.clip(out, 0.0, 1.0)) * self.of(follows, f"{finger}2")
        # The pad of a finger is full right up to the tip.
        for finger in FINGERS:
            flat, end = self.local(finger + "3", places), NAILS[finger][3]
            out = normals @ self.frames[finger + "3"][1]
            full = 0.8 if finger == "thumb" else 0.6
            result += full * bell(flat[:, 1] - (end - 5.0), 4.5) * np.clip(-out[:, 2], 0.0, 1.0) * self.of(follows, finger + "3")
        for line, high, wide in self.tendons + self.veins:
            far, along = to_line(places, line)
            result += high * bell(far, wide) * smooth(0.0, 0.10, along) * smooth(1.0, 0.85, along)
        # The balls of the thumb and of the little finger, tense from holding.
        inside = np.clip(normals[:, 2], 0.0, 1.0)
        x, y = places[:, 0], places[:, 1]
        palm = 1.0 - self.of(follows, "index1", "middle1", "ring1", "little1", "forearm", "thumb3")
        result += 2.6 * bell(np.hypot((x - 27.0) / 13.0, (y - 34.0) / 18.0), 1.0) * inside * palm
        result += 0.8 * bell(np.hypot((x + 24.0) / 9.0, (y - 30.0) / 19.0), 1.0) * inside * palm
        # The large lines, as wide as the mesh can show them.
        for line, deep, wide, _ in PALM[:2] + PALM[5:9]:
            far, along = to_line(places[:, :2], curve(line))
            result -= 0.65 * deep * bell(far, 1.7) * smooth(0.0, 0.08, along) * smooth(1.0, 0.92, along) * smooth(0.1, 0.5, normals[:, 2])
        return result + self.nails(places, normals, follows, 0.60) + self.folds(places, normals, follows, 0.9)

    def nail(self, finger, places):
        """Where places are on a nail: how far outside of its outline (negative on it), how far beyond its
        front edge, and its places from side to side and from its root on, from -1 to 1 and 0 to 1."""
        aside, half, begin, end, bend = NAILS[finger]
        flat = self.local(finger + "3", places)
        u, v = flat[:, 0] - aside, flat[:, 1]
        share = np.clip(np.abs(u) / half, 0.0, 1.4)
        side = np.abs(u) - half * (0.90 + 0.10 * smooth(begin, begin + 0.45 * (end - begin), v) - 0.09 * smooth(begin + 0.55 * (end - begin), end, v))
        root = begin + 0.30 * half * share**2.6 - v
        front = v - (end - 0.21 * half * share**2.2)
        k = 1.1
        # A soft corner between the side and the root, a sharper one in front.
        back = k * np.log(np.exp(np.clip(side / k, -30, 30)) + np.exp(np.clip(root / k, -30, 30)))
        rim = 0.45 * np.log(np.exp(np.clip(back / 0.45, -60, 60)) + np.exp(np.clip(front / 0.45, -60, 60)))
        return rim, front, u / half, (v - begin) / (end - begin), flat

    def nails(self, places, normals, follows, soft):
        """Nails lie in their bed: a bent plate, skin that rises around it, and a free edge in front."""
        result = np.zeros(len(places))
        for finger, (aside, half, begin, end, bend) in NAILS.items():
            it = np.flatnonzero((self.of(follows, finger + "3") > 0.5) & (normals @ self.frames[finger + "3"][1][:, 2] > -0.15))
            rim, front, u, v, flat = self.nail(finger, places[it])
            near = rim < 5.0
            it, rim, front, u, v, flat = it[near], rim[near], front[near], u[near], v[near], flat[near]
            hill = self.hills[finger]
            across, ahead = flat[:, 0] - aside, flat[:, 1] - 0.5 * (begin + end)
            # The middle stands higher than on the mesh, whose nails are flat.
            arch = (0.35 if finger == "thumb" else 0.25) * np.clip(1.0 - u * u, 0.0, 1.0) * smooth(-0.05, 0.45, v)
            plate = self.powers(across, ahead) @ hill + arch
            facing = np.clip(normals[it] @ self.frames[finger + "3"][1][:, 2], 0.25, 1.0)
            high = np.clip((plate - 0.10 - flat[:, 2]) * facing, -0.8, 1.2)
            on = smooth(soft, -soft, rim)
            beside = smooth(-soft, soft, rim) * smooth(1.5, -0.5, front)
            # The folds at its sides run out towards the front edge.
            aside_ = beside * smooth(-0.3, -5.5, front)
            # At the root the skin is thin and lies nearly as low as the nail.
            thin = 1.0 - 0.55 * smooth(0.35, -0.05, v) * smooth(1.0, 0.6, np.abs(u))
            fold = thin * (0.42 * bell(rim - 1.25, 0.95) * aside_ - 0.34 * bell(rim - 0.10, 0.6 * soft + 0.06) * smooth(0.2, -2.5, front))
            step = -0.30 * bell(front - 0.55, 0.50) * smooth(1.05, 0.70, np.abs(u)) * smooth(-0.1, 0.3, front)
            result[it] += high * on + fold + step
        return result

    def folds(self, places, normals, follows, wide):
        """Creases across the joints: many fine ones on the back, one or two deep ones inside."""
        result = np.zeros(len(places))
        for finger in FINGERS:
            for joint in (2, 3):
                name = f"{finger}{joint}"
                own = self.of(follows, f"{finger}{joint - 1}", name)
                it = np.flatnonzero(own > 0.3)
                flat = self.local(name, places[it])
                out = normals[it] @ self.frames[name][1][:, 2]
                sway = 0.9 * cloudy(np.stack([flat[:, 0] / 6.0, np.zeros(len(it)), np.full(len(it), 3.1 * joint)], 1), 60 + FINGERS.index(finger), 2)
                inner = smooth(0.15, 0.6, -out) * own[it]
                for shift, deep in ((0.6, 0.55), (-2.2, 0.25)) if joint == 3 else ((1.2, 0.5), (-1.8, 0.5)):
                    result[it] -= deep * bell(flat[:, 1] - shift - sway, max(wide, 0.45)) * inner
        return result

    # ---- what only the pictures can show ----

    def small(self, places, normals, follows, fine):
        """All lines and pores. `fine` is how many millimetres wide a pixel is. Returns heights, and how much
        of a crease there is, for its colour."""
        places = places * 1000.0
        high, dark = np.zeros(len(places)), np.zeros(len(places))
        inner = self.palmar(places, normals, follows)
        for line, deep, wide, tone in PALM:
            far, along = to_line(places[:, :2], curve(line))
            near = np.flatnonzero((far < 4.0) & (normals[:, 2] > 0.0))
            wavy = far[near] + 0.35 * cloudy(places[near] / 3.0, 70, 2)
            much = smooth(0.0, 0.12, along[near]) * smooth(1.0, 0.86, along[near]) * smooth(0.05, 0.4, normals[near, 2])
            much *= 0.75 + 0.5 * noise(places[near] / 5.0, 71)
            # A soft furrow, not a cut: half as deep as it is wide, a faint line in it, and a wide shade around that.
            high[near] -= 0.42 * deep * much * bell(wavy, 1.05 * wide)
            dark[near] = np.maximum(dark[near], tone * much * (0.20 * bell(wavy, 0.70 * wide) + 0.20 * bell(wavy, 2.4 * wide)))
        self.lines_of_palm(places, normals, high, dark, inner)
        self.wrinkles(places, normals, follows, high, dark)
        # The skin is a net of little fields. On the back they are clear to see, inside they are ridges.
        nail = self.on_nails(places, normals, follows)
        back = (1.0 - inner) * (1.0 - nail)
        some = np.flatnonzero(back > 0.02)
        stretch = self.along_limb(places[some], follows[some])
        net = cells(stretch / [0.78, 1.15, 0.95], 80)
        wide = cells(stretch / [1.9, 3.1, 2.3] + 0.25 * cloudy(places[some] / 4.0, 81, 2)[:, None], 82)
        # On the inside of the arm it is finer than on the back of the hand.
        under = smooth(0.0, 0.7, normals[some, 2]) * smooth(12.0, -8.0, places[some, 1])
        field = 0.050 * np.minimum(net / 0.30, 1.0) ** 0.7 + 0.036 * (1.0 - 0.72 * under) * np.minimum(wide / 0.18, 1.0) ** 0.7
        calm = 0.80 - 0.17 * self.of(follows[some], "thumb1", "thumb2", "wrist", "forearm") * (1.0 - under)
        high[some] += back[some] * (field - 0.07) * (0.65 + 0.7 * noise(places[some] / 7.0, 83)) * (1.0 - 0.35 * under) * calm
        dark[some] = np.maximum(dark[some], 0.11 * (1.0 - 0.75 * under) * back[some] * (1.0 - np.minimum(wide / 0.14, 1.0)))
        # Pores, one here and there between the fields.
        spot = np.linalg.norm(stretch / 1.55 - np.floor(stretch / 1.55) - 0.5, axis=1) * 1.55
        there = lot(np.floor(stretch / 1.55).astype(np.int64), 84) > 0.45
        high[some] -= 0.045 * back[some] * there * bell(spot, 0.17)
        some = np.flatnonzero((inner > 0.02) & (nail < 0.5))
        high[some] += inner[some] * self.ridges(places[some], follows[some], fine[some])
        # Pixels as wide as the lines themselves would only turn them into dirt.
        clear = smooth(0.75, 0.30, fine)
        return clear * (high * (1.0 - nail) + self.on_plate(places, normals, follows, fine) + 0.4 * (high * nail)), dark * (1.0 - nail)

    def palmar(self, places, normals, follows):
        """How much a place belongs to the inside of the hand, whose skin is of another kind."""
        out = normals[:, 2].copy()
        for finger in FINGERS:
            own = self.of(follows, *(f"{finger}{it}" for it in (1, 2, 3)))
            way = normals @ -self.frames[finger + "3"][1][:, 2] if finger == "thumb" else 0.5 * (normals @ -self.frames[finger + "2"][1][:, 2] + normals @ -self.frames[finger + "3"][1][:, 2])
            out = out * (1.0 - own) + way * own
        tip = np.zeros(len(places))
        for finger in FINGERS:
            flat = self.local(finger + "3", places)
            tip += self.of(follows, finger + "3") * smooth(NAILS[finger][3] - 3.0, NAILS[finger][3] + 1.0, flat[:, 1])
        # The border is wider and more ragged on the thumb, of which one sees the side.
        thumb = self.of(follows, "thumb1", "thumb2", "thumb3")
        edge = 0.06 * cloudy(places / 6.0, 90, 3) + 0.30 * thumb * cloudy(places / 9.0, 92, 3)
        wide = 0.22 + 0.26 * thumb
        inner = smooth(-1.0, 1.0, (out + edge + 0.45 * tip) / wide)
        # It ends at the wrist.
        return inner * smooth(-1.0, 8.0, places[:, 1] + 3.0 * cloudy(places / 9.0, 91, 2) + 0.004 * places[:, 0] ** 2)

    def along_limb(self, places, follows):
        """Places turned so that the second number runs along the finger or the arm that they belong to."""
        result = places.copy()
        for finger in FINGERS:
            for joint in (1, 2, 3):
                own = self.of(follows, f"{finger}{joint}")
                if finger == "thumb" or joint > 1:
                    some = own > 0.5
                    result[some] = self.local(f"{finger}{joint}", places[some]) + 40.0 * joint
        return result

    def lines_of_palm(self, places, normals, high, dark, inner):
        """Fine lines without a name that cross the balls of the thumb and of the little finger."""
        luck = np.random.default_rng(12)
        some = np.flatnonzero((inner > 0.1) & (places[:, 1] < 75.0) & (normals[:, 2] > 0.1))
        flat = places[some, :2]
        for kind in range(74):
            if kind < 40:
                # On the ball of the thumb: some along the line around it, more of them across.
                middle = np.array([luck.uniform(9, 42), luck.uniform(14, 58)])
                way = np.arctan2(middle[1] - 36.0, middle[0] - 52.0) + (0.5 * np.pi if kind % 3 == 0 else 0.0) + luck.normal(0.0, 0.25)
                long = luck.uniform(5, 15)
            else:
                middle = np.array([luck.uniform(-36, 2), luck.uniform(13, 56)])
                way, long = np.radians(luck.choice([25.0, 105.0, 150.0])) + luck.normal(0.0, 0.22), luck.uniform(5, 16)
            step = np.array([np.cos(way), np.sin(way)])
            bow = luck.normal(0.0, 0.09) * long * np.array([-step[1], step[0]])
            line = curve([middle - 0.5 * long * step, middle + bow, middle + 0.5 * long * step], 5)
            near = np.linalg.norm(flat - middle, axis=1) < 0.6 * long + 2.0
            far, along = to_line(flat[near], line)
            far += 0.22 * cloudy(places[some][near] / 2.2, 100 + kind, 1)
            much = np.sin(np.pi * np.clip(along, 0.0, 1.0)) ** 0.7 * luck.uniform(0.4, 1.0)
            index = some[near]
            high[index] -= 0.045 * much * bell(far, 0.24)
            dark[index] = np.maximum(dark[index], 0.11 * much * bell(far, 0.38))

    def wrinkles(self, places, normals, follows, high, dark):
        """The backs of the joints, where skin has to spare for bending."""
        luck = np.random.default_rng(4)
        for finger in FINGERS:
            for joint in (2, 3):
                name = f"{finger}{joint}"
                if finger == "thumb" and joint == 2:
                    continue
                own = self.of(follows, f"{finger}{joint - 1}", name)
                some = np.flatnonzero(own > 0.3)
                flat = self.local(name, places[some])
                out = normals[some] @ self.frames[name][1][:, 2]
                half = 9.5 if finger == "thumb" else 8.0 if joint == 2 else 6.5
                # Fainter on the thumb, or he would look old.
                there = smooth(0.05, 0.5, out) * (0.68 if finger == "thumb" else 1.0)
                lines = np.linspace(-1.0, 1.0, 9 if joint == 3 else 11) * (7.0 if finger == "thumb" else 5.5 if joint == 2 else 4.0)
                for number, at in enumerate(lines):
                    at = at + luck.normal(0.0, 0.35)
                    shift, wide = luck.normal(0.0, 0.18) * half, half * luck.uniform(0.55, 1.05)
                    u = (flat[:, 0] - shift) / wide
                    sway = 0.55 * cloudy(np.stack([flat[:, 0] / 3.2, np.full(len(some), 5.7 * number), np.zeros(len(some))], 1), 200 + joint, 3)
                    # They come together at the sides.
                    far = flat[:, 1] - at * (1.0 - 0.38 * np.minimum(u * u, 1.5)) - sway
                    much = np.clip(1.0 - u * u, 0.0, 1.0) ** 0.6 * there * luck.uniform(0.55, 1.0) * (1.0 - 0.45 * abs(at) / 7.0) * own[some]
                    much *= 0.6 + 0.8 * noise(np.stack([flat[:, 0] / 2.5, np.full(len(some), 3.3 * number), np.zeros(len(some))], 1), 210)
                    high[some] -= 0.18 * much * bell(far, 0.24) - 0.05 * much * bell(np.abs(far) - 0.75, 0.40)
                    dark[some] = np.maximum(dark[some], 0.62 * much * bell(far, 0.30))

    def on_nails(self, places, normals, follows):
        result = np.zeros(len(places))
        for finger in FINGERS:
            it = np.flatnonzero((self.of(follows, finger + "3") > 0.5) & (normals @ self.frames[finger + "3"][1][:, 2] > -0.1))
            result[it] = smooth(0.10, -0.10, self.nail(finger, places[it])[0])
        return result

    def on_plate(self, places, normals, follows, fine):
        """Nails have faint ridges along them, and a sharp edge all around that the mesh cannot show."""
        result = np.zeros(len(places))
        for index, finger in enumerate(FINGERS):
            it = np.flatnonzero((self.of(follows, finger + "3") > 0.5) & (normals @ self.frames[finger + "3"][1][:, 2] > -0.1))
            rim, front, u, v, flat = self.nail(finger, places[it])
            stripes = cloudy(np.stack([flat[:, 0] / 0.8, flat[:, 1] / 30.0, np.full(len(it), index * 9.0)], 1), 300, 2)
            on = smooth(0.0, -0.4, rim)
            result[it] += 0.010 * stripes * on
            beside = smooth(0.6, -0.2, front)
            wide = np.hypot(0.11, 0.75 * fine[it])
            result[it] -= 0.16 * bell(rim - 0.08, wide) * 0.11 / wide * beside
            # The skin at the root is thin and a little ragged.
            wide = np.hypot(0.16, 0.75 * fine[it])
            result[it] += 0.05 * bell(rim - 0.42 - 0.12 * cloudy(places[it] / 1.4, 301 + index, 2), wide) * 0.16 / wide * beside
        return result

    def ridges(self, places, follows, fine):
        """The lines of the finger tips and, fainter, of the whole palm: about two to a millimetre."""
        phase = np.zeros(len(places))
        done = np.zeros(len(places), bool)
        for index, finger in enumerate(FINGERS):
            some = np.flatnonzero(self.of(follows, finger + "3") > 0.5)
            flat = self.local(finger + "3", places[some])
            # Around the middle of the pad they turn, below it they run across. Around the tip they go on.
            middle = 0.50 * NAILS[finger][3] + 1.5
            u, v = flat[:, 0] - (0.8 if index % 2 else -0.6), flat[:, 1] - middle
            w = np.minimum(flat[:, 2] + 6.0, 0.0) * 0.2
            loop = np.sqrt((1.05 * u) ** 2 + np.where(v > 0.0, 0.85 * v, 1.25 * v) ** 2 + 0.3) + w
            low = smooth(-3.0, -9.0, v)
            phase[some] = (1.0 - low) * loop + low * (6.0 - v)
            done[some] = True
        rest = ~done
        x, y = places[rest, 0], places[rest, 1]
        thumb = np.hypot(x - 58.0, 0.9 * (y - 30.0))
        outer = 0.75 * x + 0.66 * y
        much = smooth(-4.0, 8.0, x)
        phase[rest] = much * thumb + (1.0 - much) * (outer + 60.0)
        phase += 0.55 * cloudy(places / 5.0, 310, 2)
        wave = np.cos(2.0 * np.pi * phase / 0.52)
        # Ridges are broad, the furrows between them narrow, and sweat glands dot them.
        furrow = -np.clip(-wave - 0.15, 0.0, 1.0)
        much = np.where(done, 0.045, 0.017) * smooth(0.26, 0.13, fine)
        broken = (0.7 + 0.6 * noise(places / 1.1, 311)) * np.where(done, 1.0, 0.3 + 1.4 * noise(places / 6.5, 313))
        return much * furrow * broken + 0.018 * cloudy(places / 0.9, 312, 2)
