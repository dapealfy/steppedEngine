"""What makes one cut into another before it is written down: legs that end higher, legs that are wider, pockets that
stand off, and shirts whose front is open. Also finds room in a picture for cloth that is new.

Axes as in the game: y up, z ahead, x to his left. Lengths are in metres.
"""

import numpy as np
from mathutils.bvhtree import BVHTree

from wearer import ramp

import surface as F

MM = 0.001


def split(places, faces, high, some=None):
    """Cuts faces apart where a number at the corners passes zero. `high` is that number, and `some` which faces may be
    cut. Returns for each place that is new which two others it lies between and how far along, for each face which of
    the old ones it was, the shares that its corners have in the corners of that, and the faces. New places come after
    the old ones."""
    some = np.ones(len(faces), bool) if some is None else some
    # Nothing is cut so close to a corner that a sliver would be left.
    high = np.where(np.abs(high) < 1e-6, 1e-6, high)
    above = high[faces] > 0
    cut = some & above.any(1) & ~above.all(1)
    kept = np.flatnonzero(~cut)
    new, between = {}, []

    def middle(a, b):
        key = (min(a, b), max(a, b))
        if key not in new:
            new[key] = len(places) + len(between)
            between.append((key[0], key[1], high[key[0]] / (high[key[0]] - high[key[1]])))
        return new[key], high[a] / (high[a] - high[b])

    of, shares, more = list(kept), [np.eye(3)] * len(kept), faces[kept].tolist()
    for it in np.flatnonzero(cut):
        # The corner that is alone on its side comes first.
        alone = int(np.flatnonzero(above[it] == (above[it].sum() == 1))[0])
        order = [alone, (alone + 1) % 3, (alone + 2) % 3]
        a, b, c = faces[it][order]
        (ab, one), (ac, two) = middle(a, b), middle(a, c)
        own = np.eye(3)[order]
        at_ab, at_ac = own[0] + one * (own[1] - own[0]), own[0] + two * (own[2] - own[0])
        more += [[a, ab, ac], [ab, b, c], [ab, c, ac]]
        shares += [np.array([own[0], at_ab, at_ac]), np.array([at_ab, own[1], own[2]]), np.array([at_ab, own[2], at_ac])]
        of += [it] * 3
    return np.array(between).reshape(-1, 3), np.array(of), np.array(shares), np.array(more)


def longer(values, between):
    """Numbers at the corners, with those at the new places of `split`."""
    a, b, share = between[:, 0].astype(int), between[:, 1].astype(int), between[:, 2]
    share = share.reshape(-1, *[1] * (values.ndim - 1))
    return np.concatenate([values, values[a] + share * (values[b] - values[a])])


def widened(him, places, low, much, straight=0.0):
    """Trousers whose legs get wider towards a height, there by this share. `straight` takes the shape of the calves
    out of them."""
    sides = [(np.where(places[:, 0] >= 0, 1, 0) == it) for it in (0, 1)]
    now = places.copy()
    for own, side in zip(sides, ("Right", "Left")):
        hip, knee, foot = (him.bones.at(side + it) for it in ("UpLeg", "Leg", "Foot"))
        at = places[own]
        up = np.clip((at[:, 1] - knee[1]) / (hip[1] - knee[1]), 0, 1)[:, None]
        down = np.clip((knee[1] - at[:, 1]) / (knee[1] - foot[1]), 0, 1)[:, None]
        axis = np.where(at[:, [1]] > knee[1], knee + up * (hip - knee), knee + down * (foot - knee))
        out = (at - axis) * [1, 0, 1]
        share = ramp(-at[:, 1], -0.80, -low)[:, None]
        far = np.linalg.norm(out, axis=1, keepdims=True)
        round_ = np.maximum(far, straight) if straight else far
        now[own] += out / np.maximum(far, 1e-6) * ((far + share * (round_ - far)) * (1 + much * share) - far)
        # The legs stay on their own sides.
        sign = 1 if side == "Left" else -1
        now[own, 0] = sign * np.maximum(sign * now[own, 0], 4 * MM)
    return now


def pocketed(places, normals, pockets):
    """Pockets that stand off: each is a box from its lowest to its highest corner on his left side, how far it stands
    off, and in what way it faces."""
    now = places.copy()
    for low, high, off in pockets:
        aside = np.abs(places[:, 0])
        at = np.stack([aside, places[:, 1], places[:, 2]], 1)
        inside = np.min(np.minimum(at - low, np.array(high) - at)[:, 1:], 1)
        share = ramp(inside, -3 * MM, 5 * MM) * (aside > low[0])
        way = normals * [1, 0, 1]
        way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-6)
        now += off * share[:, None] * way
    return now


class Round:
    """The trunk as a table: how far from its middle the cloth of a shirt lies at each height and to each side."""

    def __init__(self, him, places, faces):
        self.heights = np.arange(0.84, 1.56, 0.005)
        self.sides = np.radians(np.arange(-180, 181, 3.0))
        trunk = him.places[(him.held_by("Arm", "Hand", "Head") < 0.3) & (np.abs(him.places[:, 0]) < 0.12)]
        middle = []
        for y in self.heights:
            own = trunk[np.abs(trunk[:, 1] - y) < 0.012, 2]
            middle.append(0.5 * (own.min() + own.max()) if len(own) else np.nan)
        middle = np.array(middle)
        middle = np.interp(self.heights, self.heights[~np.isnan(middle)], middle[~np.isnan(middle)])
        self.middle = np.convolve(np.pad(middle, 8, "edge"), np.ones(17) / 17, "valid")
        tree = BVHTree.FromPolygons(places.tolist(), faces.tolist())
        self.far = np.full((len(self.heights), len(self.sides)), np.nan)
        for row, (y, z) in enumerate(zip(self.heights, self.middle)):
            for column, side in enumerate(self.sides):
                way = np.array([np.sin(side), 0, np.cos(side)])
                hit = tree.ray_cast((np.array([0, y, z]) + 0.6 * way).tolist(), (-way).tolist(), 0.6)
                if hit[0] is not None:
                    self.far[row, column] = 0.6 - hit[3]
        # Above and below the shirt it goes on as it ends.
        for column in range(len(self.sides)):
            there = ~np.isnan(self.far[:, column])
            if there.any():
                self.far[:, column] = np.interp(self.heights, self.heights[there], self.far[there, column])
        self.far = np.where(np.isnan(self.far), np.nanmedian(self.far, 1, keepdims=True), self.far)

    def evened(self, table, times=2):
        for _ in range(times):
            table = (np.roll(table, 1, 1) + 2 * table + np.roll(table, -1, 1)) / 4
            padded = np.pad(table, ((1, 1), (0, 0)), "edge")
            table = (padded[:-2] + 2 * padded[1:-1] + padded[2:]) / 4
        return table

    def around(self, places):
        """The side on which each place lies, in radians from straight ahead, and how far out."""
        z = places[:, 2] - np.interp(places[:, 1], self.heights, self.middle)
        return np.arctan2(places[:, 0], z), np.hypot(places[:, 0], z)

    def at(self, side, far, y):
        z = np.interp(y, self.heights, self.middle)
        return np.stack([far * np.sin(side), y, z + far * np.cos(side)], 1)

    def look(self, table, y, side):
        row = np.clip((y - self.heights[0]) / 0.005, 0, len(self.heights) - 1.001)
        column = np.clip((side - self.sides[0]) / (self.sides[1] - self.sides[0]), 0, len(self.sides) - 1.001)
        i, j = row.astype(int), column.astype(int)
        u, v = row - i, column - j
        top = table[i, j] * (1 - v) + table[i, j + 1] * v
        return top * (1 - u) + (table[i + 1, j] * (1 - v) + table[i + 1, j + 1] * v) * u


def opened(him, places, faces, outer, sleeve, wide):
    """Opens a shirt at its front. `wide` says how many metres lie between its two edges at which heights. Returns what
    `split` does, the shirt before and after with new places at its end, the faces, and which places are its edges."""
    trunk = Round(him, places, faces[(outer[faces].mean(1) > 0.5) & (sleeve[faces].mean(1) < 0.5)])
    side, far = trunk.around(places)
    ahead = (np.abs(side[faces]) < 1.2).all(1) & (sleeve[faces].mean(1) < 0.5)
    between, of, shares, new = split(places, faces, places[:, 0], ahead)
    before = longer(places, between)
    # What lies on the cut belongs to both sides, so each gets a place of its own.
    count = len(places)
    right = before[new][:, :, 0].sum(1) < 0
    twin = len(before) + np.arange(len(between))
    new = np.where((new >= count) & right[:, None], twin[np.maximum(new - count, 0)], new)
    before = np.concatenate([before, before[count:]])
    held = np.concatenate([longer(sleeve, between), longer(sleeve, between)[count:]])
    edge = np.arange(len(before)) >= count
    left = np.zeros(len(before), bool)
    left[np.unique(new[~right])] = True
    side, far = trunk.around(before)
    side = np.where(edge, np.where(left, 1e-4, -1e-4), side)
    y = before[:, 1]
    table = trunk.evened(trunk.far)
    # Below his chest an open front hangs straight down instead of lying on him.
    hangs = np.maximum.accumulate(np.where(trunk.heights[:, None] < 1.32, table, 0)[::-1], 0)[::-1]
    hangs = trunk.evened(np.maximum(hangs, table), 4)
    # How far round each half goes at its edge, and up to where it still moves: less at the shoulders.
    opening = np.interp(y, [it[0] for it in wide], [it[1] for it in wide]) / 2
    starts = np.arcsin(np.clip(opening / np.maximum(trunk.look(table, y, np.zeros(len(y))), 0.05), 0, 0.95))
    reach = np.interp(y, [0.9, 1.25, 1.38, 1.46], np.radians([110, 100, 85, 120]))
    reach = np.maximum(reach, starts + 0.3)
    inside = np.clip(np.abs(side) / reach, 0, 1)
    # Close to the edge the cloth keeps its width, and further round it gives way.
    moves = starts * (1 - inside) ** 1.5 * (1 - ramp(held, 0.15, 0.6))
    now_side = np.sign(side) * (np.abs(side) + moves)
    near = 1 - ramp(np.abs(now_side) - starts, 0.05, 0.9)
    off = trunk.look(hangs, y, now_side) - trunk.look(table, y, now_side)
    # It stands off from what is worn below it, most at the edge itself, and falls in soft folds.
    waves = 3.5 * MM * np.sin(9.5 * now_side + 2.2 * np.sin(5 * y) + np.sign(side) * 1.1) * ramp(-y, -1.25, -0.95)
    lift = near * (0.75 * off + 7 * MM + waves) + 7 * MM * np.exp(-((np.abs(now_side) - starts) / 0.12) ** 2)
    lift *= (1 - ramp(held, 0.15, 0.6)) * np.interp(y, [1.40, 1.50], [1.0, 0.35])
    now_far = far - trunk.look(table, y, side) + trunk.look(table, y, now_side) + lift
    now = trunk.at(now_side, now_far, y)
    still = (moves == 0) & (np.abs(lift) < 1e-6)
    now[still] = before[still]
    return (between, of, shares), before, now, new, edge


class Room:
    """What is still free in a square picture whose sides are 1 long."""

    CELLS = 256

    def __init__(self, uv):
        n = self.CELLS
        self.taken = np.zeros((n, n), bool)
        low = np.floor(uv.min(1) * n).astype(int) - 1
        high = np.ceil(uv.max(1) * n).astype(int) + 1
        for (x, y), (right, top), three in zip(np.maximum(low, 0), np.minimum(high, n), uv):
            if (right - x) * (top - y) < 60:
                self.taken[y:top, x:right] = True
                continue
            # The box around a large face is mostly free.
            cx, cy = np.meshgrid((np.arange(x, right) + 0.5) / n, (np.arange(y, top) + 0.5) / n)
            a, b, c = three
            cross = lambda p, q: (q[0] - p[0]) * (cy - p[1]) - (q[1] - p[1]) * (cx - p[0])
            turn = np.sign((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) or 1
            reach = 1.6 / n * np.array([np.hypot(*(b - a)), np.hypot(*(c - b)), np.hypot(*(a - c))])
            self.taken[y:top, x:right] |= (turn * cross(a, b) > -reach[0]) & (turn * cross(b, c) > -reach[1]) & (turn * cross(c, a) > -reach[2])

    def take(self, wide, high):
        """A free rectangle that large, by its lowest corner, or nothing."""
        n = self.CELLS
        w, h = int(np.ceil(wide * n)) + 1, int(np.ceil(high * n)) + 1
        if w > n or h > n:
            return None
        sums = np.pad(self.taken.astype(int).cumsum(0).cumsum(1), ((1, 0), (1, 0)))
        filled = sums[h:, w:] - sums[:-h, w:] - sums[h:, :-w] + sums[:-h, :-w]
        free = np.argwhere(filled == 0)
        if not len(free):
            return None
        y, x = free[(free[:, 0] + free[:, 1]).argmin()]
        self.taken[y : y + h, x : x + w] = True
        return np.array([(x + 0.5) / n, (y + 0.5) / n])


def laid(places, faces, uv, dense):
    """Room in a picture for faces that have none: every piece of them lies flat there, as large as the rest if that
    fits. `dense` is how much of the picture a metre fills."""
    room = Room(uv)
    own = F.together(faces, len(places))[faces[:, 0]]
    result = np.zeros((len(faces), 3, 2))
    charts = []
    for piece in np.unique(own):
        some = np.flatnonzero(own == piece)
        corners = places[faces[some]]
        way = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]).sum(0)
        # A crumb may face nowhere at all.
        way = way / np.linalg.norm(way) if np.linalg.norm(way) > 1e-12 else np.array([0.0, 0.0, 1.0])
        aside = np.cross([0.0, 1.0, 0.0] if abs(way[1]) < 0.9 else [0.0, 0.0, 1.0], way)
        aside /= np.linalg.norm(aside)
        flat = np.stack([corners @ aside, corners @ np.cross(way, aside)], 2)
        charts.append((some, flat - flat.reshape(-1, 2).min(0)))
    for some, flat in sorted(charts, key=lambda it: -np.prod(it[1].reshape(-1, 2).max(0))):
        much = dense
        while (at := room.take(*(much * flat.reshape(-1, 2).max(0)))) is None:
            much *= 0.88
        result[some] = at + much * flat
    return result
