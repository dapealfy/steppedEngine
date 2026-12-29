"""Cuts the blue shirt to his measure. The model is a wide shirt whose shoulder seams would hang 8 cm down his arms,
and its body is 1.20 to 1.30 m around. Here it becomes the shirt that was bought for him: seams where his shoulders end,
sleeves around his upper arms, a chest that he fills, and from there it falls straight down over his shorts.

Around his trunk and around his arms lies a tape, as a tailor would lay it, at every height: it goes over hollows, and
from the place where he is broadest the shirt falls down and comes in only a little. Every place of the model goes to
the tape in the same direction and at the same height.

All places come in the model's own unit, as tailor.py leaves them, and go out in metres, around him at rest.
"""

import numpy as np

unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))

# How far from his middle the seams of the shoulders lie, in metres, and how wide the neck is against the model's.
SHOULDER, NECK = 0.203, 0.80
# How far down the upper arm a sleeve ends, from the joint of the shoulder to the elbow.
ENDS = 0.62
# Where the shirt is highest on him beside his neck, where its hem is, and the same places of the model.
TOP, LOW, MODEL_TOP, MODEL_LOW = 1.476, 0.892, 0.405, -0.331
# How far the tapes stand off his trunk and his arms, and how much they come in on a metre further down.
EASE, ROOM, TAPER, NARROWS = 0.007, 0.006, 0.05, 0.50
# Up to this height the shirt lies around his trunk; higher up it looks ahead and to his back, and every place keeps
# how far to his side it is. Over his shoulders it is no tape that holds it, but he himself.
AROUND, OVER = 1.36, 1.45
# The model: the line of the seam between body and sleeve, the middle of the sleeve at its end and the way out of it,
# and the middle of the sleeve where it begins.
SEAM = lambda p: np.abs(p[:, 0]) - 0.24 - 0.333 * (p[:, 2] - 0.11)
END, OUT = np.array([0.376, 0.079, 0.057]), unit(np.array([0.52, 0.0, -0.854]))
BEGIN = END - 0.18 * OUT
# Where its middle is from front to back at some heights, how broad its neck is, and how far out its seams lie.
MODEL_MIDDLE = ((-0.32, -0.004), (-0.10, 0.003), (0.0, 0.008), (0.08, 0.016), (0.16, 0.025), (0.24, 0.038), (0.32, 0.040))
MODEL_NECK, MODEL_SHOULDER = 0.10, 0.318
# The directions in which a tape is measured: 0 is ahead, and from there to his left.
TURNS = np.radians(np.arange(0, 360, 5.0))
WAYS = np.stack([np.sin(TURNS), -np.cos(TURNS)])


def neighbours(t):
    return np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)


def normals(p, t):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    return unit(np.stack([sum(np.bincount(t[:, a], f[:, c], len(p)) for a in range(3)) for c in range(3)], 1))


def sleeves(v, t):
    """How much each corner belongs to a sleeve: 0 on the body, 1 on the sleeve, and in between around the seam. Under
    the arm both lie so close together that only the way along the cloth tells them apart."""
    e = neighbours(t)
    # The lining faces him: seen from him, the side of the body looks outwards and the inside of a sleeve inwards.
    away = -normals(v, t)[:, 0] * np.sign(v[:, 0])
    wall = (np.abs(v[:, 0]) < 0.262) & (v[:, 2] < 0.105) & (away > 0)
    from_end = v * np.stack([np.sign(v[:, 0]), np.ones(len(v)), np.ones(len(v))], 1) - END
    beyond = from_end @ OUT
    beside = np.linalg.norm(from_end - beyond[:, None] * OUT, axis=1)
    sleeve = (SEAM(v) > 0) & ~wall & (beyond < 0.02) & (beside < 0.17)
    # Only what hangs together with the end of a sleeve.
    reached = sleeve & (beyond > -0.03)
    while True:
        more = np.zeros(len(v), bool)
        more[e[reached[e].any(1)].ravel()] = True
        more &= sleeve & ~reached
        if not more.any():
            break
        reached |= more
    # The way along the cloth to the seam, on either side of it.
    long = np.linalg.norm(v[e[:, 0]] - v[e[:, 1]], axis=1)
    far = np.full(len(v), 9.0)
    seam = e[reached[e[:, 0]] != reached[e[:, 1]]]
    far[seam.ravel()] = 0
    for _ in range(80):
        np.minimum.at(far, e[:, 0], far[e[:, 1]] + long)
        np.minimum.at(far, e[:, 1], far[e[:, 0]] + long)
    return ramp(np.where(reached, far, -far), -0.030, 0.060)


def taped(p):
    """How far away from the middle a tape around some places on a plane lies, in each of the directions."""
    if not len(p):
        return np.zeros(len(TURNS))
    high = (p @ WAYS).max(0)
    facing = np.cos(TURNS[:, None] - TURNS[None])
    return np.where(facing > 0.17, high / np.maximum(facing, 0.17), 9.0).min(1)


class Tapes:
    """The tapes at all heights, or all along an arm. `comes_in` is by how much one may be narrower than the one before,
    for every metre between the two: the cloth falls from whatever stands out above."""

    def __init__(self, rings, at, off, comes_in):
        self.at, step = np.array(at), abs(at[1] - at[0])
        rows = []
        for ring in rings:
            own = taped(ring) + off
            rows.append(own if not rows else np.maximum(own, rows[-1] - comes_in * step))
        rows = np.array(rows)
        rows = (np.roll(rows, 1, 1) + rows + np.roll(rows, -1, 1)) / 3
        for _ in range(2):
            rows[1:-1] = (rows[:-2] + 2 * rows[1:-1] + rows[2:]) / 4
        self.rows = rows

    def between(self, at):
        """The two rows around a height, and how far it is to the second one."""
        i = np.clip((at - self.at[0]) / (self.at[1] - self.at[0]), 0, len(self.at) - 1.001)
        return i.astype(int), i - i.astype(int)

    def far(self, at, turn):
        """How far out a tape is at a height, in a direction."""
        a, s = self.between(at)
        j = turn % (2 * np.pi) / TURNS[1]
        b, u = j.astype(int) % len(TURNS), j - j.astype(int)
        row = lambda k: self.rows[k, b] * (1 - u) + self.rows[k, (b + 1) % len(TURNS)] * u
        return row(a) * (1 - s) + row(a + 1) * s

    def ahead(self, at, x, front):
        """How far ahead or back a tape is at a height, so far to one side of the middle."""
        a, s = self.between(at)
        out = np.zeros(len(x))
        turn = np.where(TURNS > np.pi, TURNS - 2 * np.pi, TURNS)
        half = np.flatnonzero(np.abs(turn) <= np.pi / 2 + 1e-6) if front else np.flatnonzero(np.abs(turn) >= np.pi / 2 - 1e-6)
        for k in np.unique(a):
            own = a == k
            for row, share in ((k, 1 - s[own]), (k + 1, s[own])):
                p = (self.rows[row] * WAYS)[:, half]
                order = np.argsort(p[0])
                out[own] += share * np.interp(x[own], p[0][order], p[1][order])
        return out


def to_measure(v, share, middle, trunk, arm, shoulder, elbow):
    """Where every place of the shirt lies on him, in metres. `share` is what `sleeves` says, `middle(z)` where the
    middle of his trunk is from front to back at a height, `trunk(z)` all places of his trunk and his shorts at a height,
    `arm(s)` those of his left arm so far along it, and `shoulder` and `elbow` are the joints of that arm."""
    side = np.sign(v[:, 0]) + (v[:, 0] == 0)
    p = v * np.stack([side, np.ones(len(v)), np.ones(len(v))], 1)
    x, y, z = p.T
    up = LOW + (z - MODEL_LOW) * (TOP - LOW) / (MODEL_TOP - MODEL_LOW)
    # From the neck to the seam of the shoulder it gets as broad as he is.
    x = np.where(x < MODEL_NECK, x * NECK, MODEL_NECK * NECK + (x - MODEL_NECK) * (SHOULDER - MODEL_NECK * NECK) / (MODEL_SHOULDER - MODEL_NECK))
    y = 0.78 * (y - np.interp(z, *np.array(MODEL_MIDDLE).T))
    heights = np.arange(1.46, 0.85, -0.01)
    centre = middle(1.2)
    # Both sides of him alike.
    tapes = Tapes([np.concatenate([it, it * [-1, 1]]) - [0, centre] for it in (trunk(h)[:, :2] for h in heights)], heights, EASE, TAPER)
    turn = np.arctan2(x, -(y + middle(up) - centre))
    around = np.stack([np.sin(turn), -np.cos(turn)], 1) * tapes.far(up, turn)[:, None]
    looks = np.stack([x, np.where(y < 0, tapes.ahead(up, x, True), tapes.ahead(up, x, False))], 1)
    share_ = ramp(up, AROUND - 0.04, AROUND + 0.04) * (1 - ramp(x, 0.15, 0.20))
    around += (looks - around) * share_[:, None]
    free = np.stack([x, y + middle(up) - centre], 1)
    around += (free - around) * ramp(up, OVER - 0.05, OVER + 0.03)[:, None]
    body = np.stack([around[:, 0], around[:, 1] + centre, up], 1)
    # The sleeve: so far along his arm as it is along the model's, and in the same direction from the middle.
    way = unit(elbow - shoulder)
    one = unit(np.cross([0, 1.0, 0], way))
    two = np.cross(way, one)
    along = np.arange(-0.02, 0.20, 0.008)
    tapes = Tapes([(arm(h) - shoulder) @ np.stack([one, two], 1) for h in along], along, ROOM, NARROWS)
    out = 1 + (p - END) @ OUT / ((END - BEGIN) @ OUT)
    first = np.array([MODEL_NECK * NECK + (BEGIN[0] - MODEL_NECK) * (SHOULDER - MODEL_NECK * NECK) / (MODEL_SHOULDER - MODEL_NECK), 0.0, LOW + (BEGIN[2] - MODEL_LOW) * (TOP - LOW) / (MODEL_TOP - MODEL_LOW)])
    begins = (first - shoulder) @ way
    s = begins + (ENDS * np.linalg.norm(elbow - shoulder) - begins) * out
    d = p - BEGIN - (END - BEGIN) * out[:, None]
    # The rings of the model's sleeve turn with it from its way to that of his arm.
    aside, back = unit(np.cross([0, 1.0, 0], OUT)), np.array([0, 1.0, 0])
    turn = np.arctan2(d @ aside, -(d @ np.cross(OUT, aside)))
    ring = np.stack([np.sin(turn), -np.cos(turn)], 1) * tapes.far(s, turn)[:, None]
    sleeve = shoulder + s[:, None] * way + ring[:, :1] * one + ring[:, 1:] * two
    both = body + (sleeve - body) * share[:, None]
    return both * np.stack([side, np.ones(len(v)), np.ones(len(v))], 1)
