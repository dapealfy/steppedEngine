"""The helmet that RydeGo lends to whoever rides along: open at the face, with its dark visor pushed up.

It is made around a real head. Its own axes are those of the bone of the head in the game: x to its left,
z upwards here and y ahead there, so that `HELMET` in crates/play/src/ride/helmet.rs only has to know how
far below that bone it ends.
"""

import math
import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from shape import Model, begin, smooth, through  # noqa: E402

PAINTS = {
    "orange": ((236, 96, 20), 0.16, 0.0),
    "white": ((236, 234, 228), 0.18, 0.0),
    "black": ((16, 16, 18), 0.22, 0.0),
    "rubber": ((20, 20, 21), 0.72, 0.0),
    "cloth": ((34, 34, 37), 0.93, 0.0),
    "foam": ((52, 52, 56), 0.96, 0.0),
    "visor": ((22, 21, 24), 0.05, 0.0),
    "edge": ((44, 42, 46), 0.2, 0.0),
    "steel": ((176, 176, 178), 0.28, 1.0),
    "strap": ((18, 18, 20), 0.88, 0.0),
    "buckle": ((26, 26, 28), 0.35, 0.0),
}
# The middle of the shell above the bone of the head, and how far it reaches: to the sides, ahead, back, up.
MIDDLE, AHEAD = 0.118, 0.010
WIDE, FRONT, BACK, HIGH = 0.1285, 0.1505, 0.1470, 0.1460


def shell(turn, up, out=0.0):
    """The point of the shell so many radians to the left of the front, at a height above the bone, and so
    far outside of it."""
    turn, up = np.broadcast_arrays(np.asarray(turn, float), np.asarray(up, float))

    def on(turn, up):
        t = (up - MIDDLE) / HIGH
        # Round above the middle, and nearly straight walls below it that come in a little at the neck.
        thick = np.where(t > 0, np.maximum(1 - np.abs(t) ** 2.12, 0) ** (1 / 2.12), 1 - 0.20 * t * t + 0.05 * t**4)
        deep = np.where(np.cos(turn) > 0, FRONT, BACK)
        # A little squarer than an ellipse, as heads are.
        c, s = np.cos(turn), np.sin(turn)
        far = (np.abs(c / deep) ** 2.15 + np.abs(s / WIDE) ** 2.15) ** (-1 / 2.15)
        return np.stack([far * s * thick, -(AHEAD + far * c * thick), up], -1)

    at = on(turn, up)
    if np.any(np.asarray(out) != 0.0):
        d = 1e-4
        top = MIDDLE + HIGH - 2e-4
        side = on(turn + d, up) - on(turn - d, up)
        rise = on(turn, np.minimum(up + d, top)) - on(turn, np.minimum(up, top) - d)
        normal = np.cross(side, rise)
        length = np.linalg.norm(normal, axis=-1, keepdims=True)
        normal = np.where(length > 1e-14, normal / np.maximum(length, 1e-14), [0, 0, 1.0])
        at = at + normal * np.asarray(out, float)[..., None]
    return at


# How high its edge is at each angle from the front: above the brows, down in front of the ears, and up a
# little at the neck.
EDGE = through(
    [0, 14, 28, 40, 47, 52, 56.5, 61, 65, 69, 74, 82, 95, 112, 130, 150, 180],
    [0.1650, 0.1645, 0.1625, 0.1580, 0.1500, 0.1340, 0.1080, 0.0720, 0.0400, 0.0180, 0.0065, 0.0010, 0.0000, 0.0030, 0.0110, 0.0190, 0.0230],
)


def edge(turn):
    turn = np.abs((np.degrees(turn) + 180) % 360 - 180)
    return EDGE(turn)


def angles():
    """All around, closer together where the edge goes down in front of the ears."""
    half = np.concatenate([np.linspace(0, 40, 11), np.linspace(43, 78, 25), np.linspace(82, 180, 22)])
    half = np.radians(half)
    return np.concatenate([half, (2 * math.pi - half[1:-1])[::-1]])


def main():
    out = begin()
    model = Model(PAINTS)
    turns = angles()
    rim = edge(turns)
    top = MIDDLE + HIGH

    def up(share):
        """From the edge to the crown, evenly along the bend."""
        low = np.arcsin(np.clip((rim - MIDDLE) / HIGH, -0.999, 1))
        return MIDDLE + HIGH * np.sin(low + (math.pi / 2 - low) * share)

    # The shell, and inside of it the lining, which gets thick behind the edge.
    model.sheet([shell(turns, up(it)) for it in np.linspace(0, 1, 26)], "orange", rings=True)
    ahead = np.abs((np.degrees(turns) + 180) % 360 - 180)
    rows = []
    for share in np.concatenate([[0, 0.02, 0.05, 0.09, 0.14], np.linspace(0.2, 1, 16)]):
        # Pads against the cheeks and above the brows.
        cheek = 0.013 * np.exp(-(((ahead - 78) / 26) ** 2)) * smooth(0, 0.10, share) * (1 - smooth(0.25, 0.5, share))
        brow = 0.011 * smooth(48, 30, ahead) * smooth(0, 0.10, share) * (1 - smooth(0.2, 0.45, share))
        thick = 0.0035 + 0.0245 * smooth(0, 0.11, share) ** 0.7 + cheek + brow
        # The same shape, only smaller, so that it closes at the top.
        at = shell(turns, up(share)) - [0, -AHEAD, MIDDLE]
        less = 1 - thick / np.maximum(np.hypot(at[:, 0], at[:, 1]), 0.5 * WIDE)
        at[:, 0], at[:, 1] = at[:, 0] * less, at[:, 1] * less
        at[:, 2] = np.where(at[:, 2] > 0, at[:, 2] * (1 - thick / HIGH), at[:, 2])
        rows.append(at + [0, -AHEAD, MIDDLE])
    model.sheet(rows[:13], "cloth", rings=True, flip=True)
    model.sheet(rows[12:], "foam", rings=True, flip=True)
    # Rubber all around the edge.
    model.pipe(shell(turns, rim, 0.0002) + [0, 0, -0.0005], 0.0052, "rubber", around=10, closed=True)

    # A stripe over the crown, with a thin line on both sides of it, and the name on both sides.
    def stripe(from_, to, paint, over):
        rows = []
        for x in np.linspace(from_, to, max(int((to - from_) / 0.004), 1) + 1):
            line = []
            for a in np.linspace(-1, 1, 81):
                # From the brow over the crown to the neck.
                back = a > 0
                low = float(edge(math.pi if back else 0.0)) + 0.002
                high = MIDDLE + HIGH * math.sin(math.asin(np.clip((low - MIDDLE) / HIGH, -1, 1)) + (math.pi / 2 - math.asin(np.clip((low - MIDDLE) / HIGH, -1, 1))) * (1 - abs(a)))
                deep = BACK if back else FRONT
                t = (high - MIDDLE) / HIGH
                thick = max(1 - abs(t) ** 2.12, 0) ** (1 / 2.12) if t > 0 else 1 - 0.20 * t * t + 0.05 * t**4
                y = deep * thick * (1 if back else -1)
                line.append((x, y, high))
            rows.append(line)
        # Onto the shell: along its own normal, by the height that belongs to each place.
        rows = np.array(rows)
        flat = rows.reshape(-1, 3)
        turn = np.arctan2(flat[:, 0], -flat[:, 1])
        # So far from the axis as the place is, the shell has this height.
        c, s = np.cos(turn), np.sin(turn)
        far = (np.abs(c / np.where(c > 0, FRONT, BACK)) ** 2.15 + np.abs(s / WIDE) ** 2.15) ** (-1 / 2.15)
        share = np.clip(np.hypot(flat[:, 0], flat[:, 1]) / far, 0, 1)
        high = np.where(flat[:, 2] >= MIDDLE, MIDDLE + HIGH * (1 - share**2.12) ** (1 / 2.12), flat[:, 2])
        model.sheet(shell(turn, high, over).reshape(rows.shape), paint, only_seen=True, flip=True)

    stripe(-0.0265, 0.0265, "black", 0.00025)
    stripe(-0.0215, 0.0215, "white", 0.00045)
    for side in (1, -1):
        # The text begins at the front on its left side, and at the back on its right one.
        begins = math.radians(74 if side > 0 else -136)
        radius = 0.142

        def onto(flat):
            return shell(begins + flat[:, 0] / radius, 0.098 + flat[:, 1], 0.00045)

        model.letters(onto, "RydeGo", 0.030, "white", slant=0.18, finest=0.004, only_seen=True)

        def under(flat):
            return shell(begins + flat[:, 0] / radius, 0.086 + flat[:, 1], 0.00045)

        points = np.array([[[x, y] for x in np.linspace(0.0, 0.148, 40)] for y in (0.0, 0.0035)])
        model.sheet([under(it) for it in points], "white", only_seen=True)

    # The visor hangs on two bolts beside the temples, and is pushed up above the brow.
    bolt = np.array([0.0, -0.030, 0.150])
    tilt = math.radians(76)
    outer, inner = [], []
    reach = np.radians(np.linspace(-84, 84, 49))
    narrow = smooth(38, 82, np.abs(np.degrees(reach)))
    for share in np.linspace(0, 1, 15):
        low = 0.036 + (0.137 - 0.036) * narrow
        high = 0.166 + (0.163 - 0.166) * narrow
        height = low + (high - low) * share
        bulge = 0.004 * np.sin(math.pi * share) * (1 - narrow)
        for rows, less in ((outer, 0.0), (inner, 0.0024)):
            x = (0.1400 - less + bulge) * np.sin(reach)
            y = -(0.006 + (0.1610 - less + bulge) * np.cos(reach))
            at = np.stack([x, y, height], 1) - bolt
            c, s = math.cos(tilt), math.sin(tilt)
            # What was ahead goes up.
            rows.append(np.stack([at[:, 0], at[:, 1] * c + at[:, 2] * s, -at[:, 1] * s + at[:, 2] * c], 1) + bolt)
    model.sheet(outer, "visor")
    model.sheet(inner, "visor", flip=True)
    frame = np.concatenate([(np.array(outer) + inner)[0] / 2, (np.array(outer) + inner)[1:-1, -1] / 2, (np.array(outer) + inner)[-1, ::-1] / 2, (np.array(outer) + inner)[1:-1, 0][::-1] / 2])
    model.pipe(frame, 0.0017, "edge", around=6, closed=True)
    # A lip along its lower edge, to pull it down with a finger.
    model.pipe(np.array(outer)[0, 21:28] * [1, 1.0, 1], 0.0032, "edge", around=8)
    for side in (1, -1):
        at = np.array([side * 0.1290, bolt[1], bolt[2]])
        disc = [(0.0, 0.0001), (0.0, 0.0195), (0.0065, 0.0195), (0.0095, 0.0180), (0.0105, 0.0150), (0.0105, 0.0085), (0.0085, 0.0075), (0.0085, 0.0)]
        model.turned([(it - 0.004, r) for it, r in disc], lambda i, j: "steel" if i >= 5 else "black", at, along=(side, 0, 0), around=28)

    # The strap: from both sides under the chin, with a buckle on its left.
    line = through([-1.0, -0.62, -0.3, 0.0, 0.3, 0.62, 1.0], [0, 1, 2, 3, 4, 5, 6])
    spots = np.array([[-0.0985, -0.018, 0.030], [-0.0830, -0.040, 0.004], [-0.0500, -0.060, -0.0215], [0.0, -0.068, -0.0320], [0.0500, -0.060, -0.0215], [0.0830, -0.040, 0.004], [0.0985, -0.018, 0.030]])
    steps = np.linspace(-1, 1, 41)
    middle = np.stack([through(np.arange(7), spots[:, axis])(line(steps)) for axis in range(3)], 1)
    way = np.gradient(middle, axis=0)
    way /= np.linalg.norm(way, axis=1)[:, None]
    # It lies flat against the jaw: its width goes ahead and back.
    ahead = np.array([0, -1.0, 0]) - way * (way @ np.array([0, -1.0, 0]))[:, None]
    ahead /= np.linalg.norm(ahead, axis=1)[:, None]
    down = np.cross(way, ahead)
    down *= np.sign(down[:, 2].sum()) * -1 or 1
    half, thick = 0.0095, 0.0011
    ring = [(-half, -thick), (0, -thick), (half, -thick), (half, thick), (0, thick), (-half, thick)]
    model.sheet([middle[i] + np.array([a * ahead[i] + b * down[i] for a, b in ring]) for i in range(len(steps))], "strap", rings=True)
    spot = 31
    axes = np.stack([way[spot], ahead[spot], down[spot]])
    model.block([-0.017, -0.0135, -0.0022], [0.017, 0.0135, 0.0058], "buckle", turn=lambda it: middle[spot] + it @ axes, edge=0.0022)
    model.block([-0.006, -0.0075, 0.0050], [0.006, 0.0075, 0.0072], "orange", turn=lambda it: middle[spot] + it @ axes, edge=0.001)
    model.save(out)


main()
