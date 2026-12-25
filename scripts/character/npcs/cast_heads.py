"""Makes the heads of the people in the story, who are seen from one metre away: a face that can
shut its eyes, talk, frown and smile, with real eyes, lashes, teeth and a tongue, and with
pictures that show every pore and every hair.

    python3 scripts/character/npcs/cast_heads.py CACHE OUT mould bobby udin ...
    Blender -b --factory-startup -P scripts/character/npcs/cast_flat.py -- CACHE bobby udin ...
    python3 scripts/character/npcs/cast_heads.py CACHE OUT paint bobby udin ...

needs numpy and scipy. The heads and shoulders from Tripo lie in assets/downloads/npcs/cast, and
cast.json says where in them lids, lips and the like are. It writes `OUT/cast-NAME.part`, the
skin of the body as `cast-NAME.png`, and for the head `cast-NAME-colour.png` and `-bumps.png`.

Lengths are in metres: y up, z ahead, x to the left of the person.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import cast_face as W
import surface as F
from basis import OVER, Basis
from match import COUNT, NAMES, Evener, normals_of, smooth

HERE = os.path.dirname(os.path.abspath(__file__))
# The pictures of a head.
WIDE, HIGH = 2048, 1024
# What its surfaces are made of. Matches `stuff` in crates/assets/src/crowd.rs.
FINE, CAP, EYE, LASH, TOOTH, GUM, GOLD, HORN = 8, 9, 10, 11, 12, 13, 14, 15
# What a face can do, in this order. Matches `MOVES` there.
SHAPES = ("shut", "open", "raise", "knit", "smile", "sulk")
# How large the iris is on a ball with a radius of one. Matches crowd.wgsl.
IRIS = 0.49
# How much of a movement of the base mesh is one of ours at its strongest. A person who talks
# opens the mouth by one and a half centimetres, and hardly ever as far as they could.
SHARES = {
    "open": {"mouth-open": 0.36, "mouth-part-later": 0.22},
    "raise": {"eyebrows-left-up": 0.9, "eyebrows-right-up": 0.9, "eyebrows-left-extern-up": 0.35, "eyebrows-right-extern-up": 0.35},
    "knit": {"eyebrows-left-down": 0.9, "eyebrows-right-down": 0.9, "nose-compression": 0.8},
    "smile": {"mouth-corner-puller": 0.62, "mouth-elevation": 0.10},
    "sulk": {"mouth-depression": 0.62},
}


class Sheet:
    """The moulded face with each of its faces cut into four. It knows which corners of the
    base mesh each of its own lies between."""

    def __init__(self, quads):
        self.base, own = np.unique(quads, return_inverse=True)
        own = own.reshape(-1, 4)
        ends = np.sort(np.stack([own, np.roll(own, -1, 1)], 2).reshape(-1, 2), 1)
        self.edges, side = np.unique(ends, axis=0, return_inverse=True)
        self.own, self.side = own, side.reshape(-1, 4)
        side = self.side + len(self.base)
        middle = len(self.base) + len(self.edges) + np.arange(len(own))
        self.count = int(middle[-1]) + 1
        (a, b, c, d), (ab, bc, cd, da) = own.T, side.T
        fine = [(a, ab, middle, da), (ab, b, bc, middle), (middle, bc, c, cd), (da, middle, cd, d)]
        self.quads = np.stack([np.stack(it, 1) for it in fine], 1).reshape(-1, 4)
        # Which of the given faces each fine one is a part of.
        self.of = np.repeat(np.arange(len(own)), 4)

    def spread(self, values):
        """What the corners of the base mesh have, for all of its own."""
        own = np.asarray(values, float)[self.base]
        return np.concatenate([own, own[self.edges].mean(1), own[self.own].mean(1)])

    def rounded(self, places, normals):
        """The same for places, on a smooth surface that goes through those of the base mesh."""
        at, up = places[self.base], normals[self.base]
        a, b = self.edges.T
        way = at[b] - at[a]
        bow = lambda it, way: np.einsum("ij,ij->i", way, up[it])[:, None] * up[it]
        middle = 0.5 * (at[a] + at[b]) - (bow(a, way) + bow(b, -way)) / 8.0
        return np.concatenate([at, middle, 2.0 * middle[self.side].mean(1) - at[self.own].mean(1)])

    def triangles(self, places):
        """Its faces as triangles, each cut along its shorter diagonal."""
        a, b, c, d = (places[self.quads[:, it]] for it in range(4))
        first = (np.linalg.norm(a - c, axis=1) <= np.linalg.norm(b - d, axis=1))[:, None]
        q = self.quads
        one = np.where(first, q[:, [0, 1, 2]], q[:, [0, 1, 3]])
        two = np.where(first, q[:, [0, 2, 3]], q[:, [1, 2, 3]])
        return np.stack([one, two], 1).reshape(-1, 3), np.repeat(self.of, 2)


def highest(x, z):
    """What a thread touches that is pulled tight over the line z(x)."""
    kept = []
    for at in zip(x, z):
        while len(kept) > 1 and (kept[-1][1] - kept[-2][1]) * (at[0] - kept[-1][0]) <= (at[1] - kept[-1][1]) * (kept[-1][0] - kept[-2][0]):
            kept.pop()
        kept.append(at)
    return np.array(kept).T


class Moves:
    """How far each corner of the base mesh goes for each thing that a face can do."""

    def __init__(self, fit):
        self.fit, self.base = fit, fit.base
        now, total = fit.now, len(fit.everything)
        fade = smooth(0.0, 0.016, np.minimum(fit.border, 1.0))
        self.ways = {}
        for name in SHAPES[1:]:
            way = np.zeros((total, 3))
            for part, share in SHARES[name].items():
                way += share * self.base.shape(f"expression/units/asian/{part}")
            way[:COUNT] *= fade[:, None]
            self.ways[name] = way
        shut, low = np.zeros((total, 3)), np.zeros((total, 3))
        for side in range(2):
            both, below = self.lids(side, now)
            shut[:COUNT] += both
            low[:COUNT] += below
        self.ways = {"shut": shut, **self.ways}
        self.low = low
        self.relax()
        # Whoever smiles with the eyes, too, lifts the lower lids.
        self.ways["smile"] = self.ways["smile"] + 0.8 * low

    def relax(self, covers=0.667, reaches=-0.97):
        """Where lids lie at rest: all of the models stare. The upper one hides a sixth of the iris,
        and the lower one meets it. Both are heights from its middle, in shares of its radius."""
        now, shut = self.fit.now, self.ways["shut"][:COUNT]
        rest = np.zeros((COUNT, 3))
        # How far each lid comes on its way, for both eyes: first the upper one.
        self.eased = []
        for side, ball in enumerate(self.fit.balls):
            around = (np.linalg.norm(now - ball.middle, axis=1) < 0.05) & ((now[:, 0] > 0.0) == (ball.middle[0] > 0.0))
            pair = []
            for rim, goal, most, only in ((0, covers, 0.35, False), (1, reaches, 0.85, True)):
                corners = np.array(self.rims(side)[rim])
                near = np.abs(now[corners, 0] - ball.middle[0]) < 0.5 * IRIS * ball.size
                high = (now[corners, 1] - ball.middle[1])[near].mean() / (IRIS * ball.size)
                way = shut[corners, 1][near].mean() / (IRIS * ball.size)
                much = float(np.clip((goal - high) / way, 0.0, most))
                pair.append(much)
                own = around & (np.abs(self.low[:COUNT]).max(1) > 0.0 if only else np.abs(shut - self.low[:COUNT]).max(1) > 0.0)
                # They go around the eye, as in crowd.wgsl.
                open_ = now[own] - ball.middle
                straight = open_ + much * shut[own]
                far = (1.0 - much) * np.linalg.norm(open_, axis=1) + much * np.linalg.norm(open_ + shut[own], axis=1)
                rest[own] = ball.middle + straight * (far / np.maximum(np.linalg.norm(straight, axis=1), 1e-9))[:, None] - now[own]
            self.eased.append(pair)
        self.rest = rest

    def rims(self, side):
        """The corners along the edges of the upper and the lower lid of an eye."""
        ring = self.base.eyes[side][2]
        count = len(ring)
        above = [ring[(W.INNER + it) % count] for it in range(count - W.INNER + W.OUTER + 1)]
        return above, [ring[W.INNER - it] for it in range(1, W.INNER - W.OUTER)]

    def lids(self, side, now):
        """How the lids of an eye come together, and how far the lower one alone goes."""
        base, ball = self.base, self.fit.balls[side]
        rings = base.eyes[side]
        count = len(rings[0])
        above = np.array([(W.INNER + it) % count for it in range(count - W.INNER + W.OUTER + 1)])
        below = np.array([W.INNER - it for it in range(W.INNER - W.OUTER + 1)])
        upper, lower = now[rings[2][above]], now[rings[2][below]]
        upper, lower = (it[np.argsort(it[:, 0])] for it in (upper, lower))
        up = lambda x: np.interp(x, upper[:, 0], upper[:, 1])
        low = lambda x: np.interp(x, lower[:, 0], lower[:, 1])
        # The upper lid comes down most of the way.
        meet = lambda x: low(x) + 0.13 * (up(x) - low(x))
        # Shut lids are taut from one corner of the eye to the other, over the ball between them.
        x = np.linspace(upper[0, 0], upper[-1, 0], 80)
        z = ball.deep(np.column_stack([x, meet(x)]))
        z[0], z[-1] = upper[0, 2], upper[-1, 2]
        taut = lambda at, held=highest(x, z): np.interp(at, *held)
        known, much = np.zeros((COUNT, 3)), np.zeros(COUNT)
        only = np.zeros((COUNT, 3))
        for order, sign in ((above, 1.0), (below, -1.0)):
            ends = slice(None) if sign > 0 else slice(1, -1)
            rows = np.arange(len(order))[ends]
            bow = np.sin(np.pi * np.linspace(0.0, 1.0, len(order)))[ends]
            for ring, gap, over in ((2, 0.00035, 0.0011), (1, 0.00005, 0.0004), (0, 0.0012, 0.0003)):
                own = rings[ring][order][rows]
                x = now[own, 0]
                flat = np.column_stack([x, meet(x) + sign * gap * bow])
                # What lies behind the corners of the eye, beside the ball, stays there.
                stays = 0.0 if ring == 2 else smooth(0.88, 1.0, np.linalg.norm(now[own, :2] - ball.middle[:2], axis=1) / ball.size)
                goal = np.column_stack([flat, taut(x) + over * bow + stays * (now[own, 2] - taut(x))])
                known[own], much[own] = goal - now[own], 1.0
                if sign < 0:
                    only[own] = known[own]
        # Skin follows its rim, less and less, up to the brow and down to the cheek.
        rim = np.concatenate([rings[2][above], rings[2][below[1:-1]]])
        away = np.linalg.norm(now[:, None] - now[rim][None], axis=2)
        index, far = away.argmin(1), away.min(1)
        is_up = index < len(above)
        edges = self.fit.edges
        along = W.distance(now, edges, rim)
        reach = np.where(is_up, 0.0135, 0.0095)
        share = np.clip(1.0 - along / reach, 0.0, 1.0) ** 1.6
        share[self.fit.inside] = 0.0
        hidden = np.isin(np.arange(COUNT), np.concatenate([rings[it] for it in range(3)]))
        # The way of the closest places of the rim, evened out along it.
        near = np.exp(-((away - far[:, None]) / 0.0016) ** 2)
        near /= near.sum(1, keepdims=True)
        way = near @ known[rim] * share[:, None]
        goal = now + way
        # It lies on the eye or on the skin that was there before, whichever is further out.
        flat = goal[:, :2]
        on_eye = ball.deep(flat, 0.0012 + 0.35 * np.minimum(along, 0.004))
        before = np.where(goal[:, 1] >= up(goal[:, 0]), self.surface(flat), -9.0)
        goal[:, 2] = np.maximum(goal[:, 2], np.maximum(on_eye, np.minimum(before, now[:, 2] + 0.002)))
        moved = np.where(hidden[:, None], known, np.where((share > 0.0)[:, None], goal - now, 0.0))
        # Without any kinks, but for the rims themselves.
        moved = F.softened(moved, self.fit.triangles, 4, 0.5, (share > 0.0) & ~hidden)
        return moved, np.where(is_up[:, None], 0.0, moved)

    def surface(self, flat):
        """How far ahead the moulded skin lies there, as seen from in front."""
        now, used = self.fit.now, self.fit.skin
        far, index = W.nearest(now[used][:, :2], flat, 6)
        share = 1.0 / np.maximum(far, 1e-5) ** 2
        return (share * now[used][index, 2]).sum(1) / share.sum(1)


def caruncle(corner, ball, rings=6, steps=16):
    """What fills the inner corner of an eye, from its small red bump to the ball."""
    aside = np.sign(corner[0] - ball.middle[0])
    way = np.array([0.80 * aside, 0.35 * (corner[1] - ball.middle[1]) / ball.size, 0.56])
    touches = ball.middle + ball.size * way / np.linalg.norm(way)
    long = corner - touches
    half = 0.5 * np.linalg.norm(long)
    along = long / (2.0 * half)
    ahead = np.cross(along, [0.0, 1.0, 0.0])
    ahead *= np.sign(ahead[2]) / np.linalg.norm(ahead)
    frame = np.stack([along, np.cross(ahead, along), ahead])
    turn = np.arange(steps) / steps * 2.0 * np.pi
    ways = [[0.0, 0.0, 1.0]]
    for it in np.linspace(0.0, 0.5 * np.pi, rings + 1)[1:]:
        ways += np.column_stack([np.sin(it) * np.cos(turn), np.sin(it) * np.sin(turn), np.full(steps, np.cos(it))]).tolist()
    ways = np.array(ways)
    row = lambda ring, step: 1 + ring * steps + step % steps
    faces = [[0, row(0, it), row(0, it + 1)] for it in range(steps)]
    for ring in range(rings - 1):
        for it in range(steps):
            a, b, c, d = row(ring, it), row(ring + 1, it), row(ring + 1, it + 1), row(ring, it + 1)
            faces += [[a, b, c], [a, c, d]]
    size = np.array([1.22 * half, 0.0050, 0.0021])
    # The bump itself is where the lids meet.
    high = 1.0 + 0.45 * np.exp(-(((ways[:, 0] - 0.45) / 0.30) ** 2)) * (ways[:, 2] > 0.0)
    own = size * ways * np.column_stack([np.ones(len(ways)), np.ones(len(ways)), high])
    middle = 0.5 * (corner + touches) - 0.0027 * ahead + [0.0, 0.0016, 0.0]
    faces = np.array(faces)
    places = middle + own @ frame
    normals = normals_of(places, faces)
    if (normals @ ahead).sum() < 0.0:
        faces, normals = faces[:, ::-1], -normals
    return places, normals, faces


def eyeball(ball, side, rings=15, steps=32, open_=1.42):
    """The front of an eye, finer where the iris is."""
    turn = np.arange(steps) / steps * 2.0 * np.pi
    far = open_ * (np.arange(1, rings + 1) / rings) ** 1.1
    ways = [[0.0, 0.0, 1.0]]
    for it in far:
        ways += np.column_stack([np.sin(it) * np.cos(turn), np.sin(it) * np.sin(turn), np.full(steps, np.cos(it))]).tolist()
    ways = np.array(ways)
    row = lambda ring, step: 1 + ring * steps + step % steps
    faces = [[0, row(0, it), row(0, it + 1)] for it in range(steps)]
    for ring in range(rings - 1):
        for it in range(steps):
            a, b, c, d = row(ring, it), row(ring + 1, it), row(ring + 1, it + 1), row(ring, it + 1)
            faces += [[a, b, c], [a, c, d]]
    return ball.middle + ball.size * ways, ways, np.array(faces)


def tooth(wide, high, deep, taper, across=7, up=7):
    """The front of a tooth that stands on y = 0 and faces ahead, a little rounded everywhere."""
    s, t = np.meshgrid(np.linspace(-1.0, 1.0, across), np.linspace(0.0, 1.0, up))
    s, t = s.ravel(), t.ravel()
    # Straight at the edge that bites, with round corners, and narrower where the gum begins.
    half = 0.5 * wide * (1.0 - taper * t**2) * (1.0 - 0.10 * (1.0 - smooth(0.0, 0.16, t)))
    x = half * np.sign(s) * np.abs(s) ** 0.85
    y = high * t + 0.0006 * np.abs(s) ** 4 * (1.0 - t)
    z = -deep * (0.55 * np.abs(s) ** 3.0 + 0.45 * np.abs(s) ** 8 + 0.30 * (1.0 - t) ** 6 + 0.10 * t**2)
    faces = []
    for j in range(up - 1):
        for i in range(across - 1):
            a = j * across + i
            faces += [[a, a + 1, a + across + 1], [a, a + across + 1, a + across]]
    # Its lower edge has some depth.
    row = np.arange(across)
    count = across * up
    back = np.column_stack([0.92 * x[row], y[row] + 0.0002, z[row] - 0.0022])
    faces += [it for i in range(across - 1) for it in ([count + i, count + i + 1, i + 1], [count + i, i + 1, i])]
    return np.concatenate([np.column_stack([x, y, z]), back]), np.array(faces)


# How wide and how high teeth are, from the middle outwards, in millimetres, and how much
# narrower they get towards the gum.
UPPER = ((8.4, 9.6, 0.16), (6.5, 8.6, 0.20), (7.5, 9.4, 0.22), (6.9, 8.0, 0.12), (6.7, 7.4, 0.10), (9.6, 6.8, 0.06))
LOWER = ((5.2, 8.2, 0.18), (5.8, 8.4, 0.18), (6.7, 9.2, 0.20), (6.9, 8.0, 0.12), (7.0, 7.4, 0.10), (10.2, 6.6, 0.06))


def teeth(front, wide):
    """Both rows of teeth and their gums: for each a surface, whether it is a gum, and whether it
    goes with the jaw. `front` is where the edge of the upper ones begins in the middle, and
    `wide` how much wider than usual the mouth is."""
    # The rows go back along such a bow.
    aside = np.linspace(0.0, 0.030, 400)
    deep = 0.0092 * (aside / 0.018) ** 2 + 0.0150 * (aside / 0.025) ** 6
    long = np.concatenate([[0.0], np.cumsum(np.hypot(np.diff(aside), np.diff(deep)))])
    parts = []
    luck = np.random.default_rng(4)
    for lower, row in ((False, UPPER), (True, LOWER)):
        # The lower ones stand a little behind the upper ones, and end behind them.
        begin = front + ([0.0, 0.0016, -0.0024] if lower else [0.0, 0.0, 0.0])
        size = wide * (0.94 if lower else 1.0)
        for sign in (1.0, -1.0):
            at = 0.0
            for index, (w, h, taper) in enumerate(row):
                w, h = 0.001 * w, 0.001 * h
                middle = at + 0.5 * w
                at += w * 0.985
                x, z = np.interp(middle, long, aside), np.interp(middle, long, deep)
                x1, z1 = np.interp(middle + 1e-4, long, aside), np.interp(middle + 1e-4, long, deep)
                turn = np.arctan2(z1 - z, x1 - x) + luck.normal(0.0, 0.03)
                places, faces = tooth(w, h, 0.0016, taper)
                places[:, 1] += (0.0007 if index == 1 else 0.0) + luck.normal(0.0, 0.00012)
                if lower:
                    places[:, 1] *= -1.0
                    faces = faces[:, ::-1]
                c, s = np.cos(turn), np.sin(turn)
                placed = np.column_stack([places[:, 0] * c + places[:, 2] * s, places[:, 1], places[:, 2] * c - places[:, 0] * s])
                placed = placed + [x, 0.0, -z]
                if sign < 0:
                    placed, faces = placed * [-1.0, 1.0, 1.0], faces[:, ::-1]
                parts.append((begin + placed * [size, 1.0, size], faces, False, lower))
        # Gums lie over the roots, with small points between the teeth.
        steps, rows = 97, 6
        turn = np.linspace(-0.040, 0.040, steps)
        x = np.sign(turn) * np.interp(np.abs(turn), long, aside)
        z = np.interp(np.abs(turn), long, deep)
        ends = 0.985e-3 * np.cumsum([0.0] + [it[0] for it in row])
        gap = np.abs(np.abs(turn)[:, None] - ends[None]).min(1)
        height = 1e-3 * np.interp(np.abs(turn), 0.5 * (ends[1:] + ends[:-1]), [it[1] for it in row])
        edge = height * 0.90 - 0.0016 * np.exp(-((gap / 0.0011) ** 2))
        gum = []
        for it in range(rows):
            t = it / (rows - 1)
            out = 0.0006 * np.sin(np.pi * min(t * 1.6, 1.0)) - 0.0004
            gum.append(np.column_stack([x * (1.0 + out * 30.0), (edge + 0.0075 * t) * (-1.0 if lower else 1.0), -z + out]))
        gum = np.concatenate(gum)
        faces = []
        for j in range(rows - 1):
            for i in range(steps - 1):
                a = j * steps + i
                faces += [[a, a + 1, a + steps + 1], [a, a + steps + 1, a + steps]]
        faces = np.array(faces)
        parts.append((begin + gum * [size, 1.0, size], faces[:, ::-1] if lower else faces, True, lower))
    return parts


def lashes(places, rim, ball, upper, count, long, seed):
    """Lashes along the rim of a lid: `rim` are its corners from the nose to the temple. Returns
    corners, normals and triangles, and for each corner where on the rim its lash grows: after
    which corner of that, how far on to the next one, and where that is."""
    luck = np.random.default_rng(seed)
    line = places[rim]
    far = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    share = np.sort((np.arange(count) + 0.5 + luck.uniform(-0.38, 0.38, count)) / count)
    share = 0.09 + 0.90 * share
    index = np.clip(np.searchsorted(far, share * far[-1], "right") - 1, 0, len(rim) - 2)
    t = (share * far[-1] - far[index]) / np.maximum(far[index + 1] - far[index], 1e-9)
    root = line[index] * (1 - t)[:, None] + line[index + 1] * t[:, None]
    out = root - ball.middle
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    side = line[np.minimum(index + 1, len(rim) - 1)] - line[index]
    side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
    up = np.array([0.0, 1.0 if upper else -1.0, 0.0])
    corners, ways, faces, grows = [], [], [], []
    steps = 4
    outward = np.sign(ball.middle[0]) * np.array([1.0, 0.0, 0.0])
    for it in range(count):
        # Longer and more to the side towards the temple.
        size = long * (0.55 + 0.45 * np.sin(np.pi * min(share[it] * 0.85 + 0.10, 1.0))) * luck.uniform(0.78, 1.12)
        lean = outward * (0.55 * share[it] - 0.12) + side[it] * luck.normal(0.0, 0.14)
        thick = (0.00021 if upper else 0.00013) * luck.uniform(0.8, 1.25)
        first = len(corners)
        for step in range(steps + 1):
            s = step / steps
            # First ahead and a little down, then in a bow upwards.
            at = root[it] + size * ((s - 0.22 * s * s) * 0.86 * out[it] + lean * s * 0.6 + up * (-0.10 * s + 0.62 * s * s))
            wide = thick * (1.0 - s) ** 0.8
            for sign in ((1.0, -1.0) if step < steps else (0.0,)):
                corners.append(at + sign * wide * side[it])
                ways.append(up * 0.8 + out[it] * 0.6)
                grows.append(it)
        for step in range(steps - 1):
            a = first + 2 * step
            faces += [[a, a + 1, a + 3], [a, a + 3, a + 2]]
        a = first + 2 * (steps - 1)
        faces += [[a, a + 1, a + 2]]
    corners, ways, faces = np.array(corners), np.array(ways), np.array(faces)
    a, b, c = (corners[faces[:, it]] for it in range(3))
    away = np.einsum("ij,ij->i", np.cross(b - a, c - a), ways[faces[:, 0]]) < 0.0
    faces[away] = faces[away][:, ::-1]
    return corners, ways / np.linalg.norm(ways, axis=1, keepdims=True), faces, index[grows], t[grows], root[grows]


def who(name):
    with open(os.path.join(HERE, "cast.json")) as file:
        return json.load(file)[name]


def fitted(cache, name):
    """The face of the base mesh, moulded onto the model of somebody, on the shared body."""
    person = who(name)
    kind = person["kind"]
    base = W.Base(person["sex"], kind["years"], kind["muscle"], kind["weight"])
    held = np.load(os.path.join(cache, "cast", f"{name}-model.npz"))
    if "marks" not in person:
        # Whoever is made of others has theirs beside the model.
        person["marks"] = json.loads(str(held["marks"]))
    scan = W.Scan(held, person, person["sex"])
    fit = W.Fit(base, scan)
    basis = Basis(cache, person["sex"])
    path = os.path.join(cache, "cast", f"{name}-fit.npz")
    if os.path.exists(path):
        held = np.load(path)
        fit.now, fit.everything, fit.calm = held["now"], held["everything"], fit.calmness()
    else:
        fit.mould(body=basis.places + kind.get("build", 0.0) * basis.heavier if scan.laid else None)
        np.savez(path, now=fit.now, everything=fit.everything)
    # Below the cut it goes on into the neck of the shared body, and disappears there.
    fit.region(basis, 2.0 * OVER)
    fit.stand(basis)
    fit.edges = np.unique(np.sort(np.concatenate([base.quads[:, [it, (it + 1) % 4]] for it in range(4)]), 1), axis=0)
    # Nobody looks further into a mouth than to its back, nor behind a lid.
    lids = np.concatenate([rings[1] for rings in base.eyes])
    far = np.minimum(W.distance(fit.now, fit.edges, base.mouth[1]) / 0.055, W.distance(fit.now, fit.edges, lids) / 0.006)
    fit.chosen &= ~(fit.inside & (far > 1.0))[base.quads].any(1)
    fit.skin = np.unique(base.quads[~fit.inside[base.quads].any(1)])
    return person, fit, basis


def mould(cache, name):
    """Works out where everything is, and writes down what cast_flat.py lays out flat."""
    person, fit, basis = fitted(cache, name)
    base, scan = fit.base, fit.scan
    sheet = Sheet(base.quads[fit.chosen])
    normals = normals_of(fit.now, fit.triangles)
    places = sheet.rounded(fit.now, normals)
    faces, of = sheet.triangles(places)
    # The finer places go onto the surface, too, but for those around eyes and lips.
    calm = sheet.spread(fit.calm)
    still = (calm < 0.9) | (sheet.spread(fit.inside.astype(float)) > 0.0)
    evener = Evener(faces, sheet.count)
    used = np.flatnonzero(~still)
    fixed = np.flatnonzero(still)
    for stiff in (0.25, 0.10, 0.05):
        places, off, _ = fit.closer(places, faces, used, evener, stiff, 0.003, np.ones(sheet.count), (fixed, places[fixed], np.ones(len(fixed))))
    kept = fit.beside(basis)
    many = int(kept.sum())
    hold, rest = F.used(scan.faces[kept], len(scan.places))
    beside = scan.places[hold]
    quads = base.quads[fit.chosen][of]
    neck = basis.own_neck & (basis.above < 0.055) & (basis.places[:, 1] < basis.places[W.CHIN, 1] - 0.012) | fit.nape
    kind = np.where(fit.inside[quads].any(1), 2, np.where(neck[quads].all(1), 1, 0))
    np.savez(
        os.path.join(cache, "cast", f"{name}-mould.npz"),
        sheet=places, faces=faces, kind=kind, rest=beside.astype(np.float32), rest_faces=rest.astype(np.int32),
        hair=scan.which[hold] >= 0, counts=person.get("made of", {}).get("hair", {}).get("triangles", []),
    )
    print(f"{name}: unit {scan.unit:.4f} m, {len(faces)} triangles in the face, {off:.2f} mm off, {many} beside it, {len(rest)} for the next step", flush=True)


def main():
    words = sys.argv[1:]
    cache, out, step, names = words[0], words[1], words[2], words[3:]
    os.makedirs(out, exist_ok=True)
    for name in names:
        if step == "mould":
            mould(cache, name)
        else:
            import cast_paint

            cast_paint.paint(cache, out, name)


if __name__ == "__main__":
    main()
