"""Works out how everything in his face moves: how far each corner goes when the lids close, the mouth
opens, its corners go up or down, the brows go up or together, and the lips are pushed forward.

Reads mouth.npz, old.npz and rig_wide.npz, writes face.npz.

Marks on his face are moved by hand, so many millimetres to the left, back and up, and all that lies
between them follows smoothly. The two lips are worked out apart from each other. Lids turn around
the ball of the eye instead.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from places import BODY, WORK
from marks import LIPS, eyeball

MM = 0.001
M = np.load(WORK + '/mouth.npz')
K = np.load(WORK + '/old.npz')
v, t, part, line = M['v'], M['t'], M['part'], M['line']
skin = t[part > 0]
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
smooth = lambda a, b, x: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))

# The balls of the eyes, as in write.py.
eyes = [(lambda it: (it[1], float(it[2])))(eyeball(K, side)) for side in 'LR']


def crossings(centre, radius, x):
    """Where the skin goes through the ball beside its middle: how high the lower and the upper lid end there,
    as angles around the ball."""
    d = v[around][:, :, 0] - centre[0] - x
    cut = around[(d > 0).any(1) & (d < 0).any(1)]
    ends = []
    for i, j in ((0, 1), (1, 2), (2, 0)):
        one, two = v[cut[:, i]], v[cut[:, j]]
        k = (centre[0] + x - one[:, 0]) / np.where(one[:, 0] == two[:, 0], 1, two[:, 0] - one[:, 0])
        ends.append(np.where(((k >= 0) & (k <= 1))[:, None], one + (two - one) * k[:, None], np.nan)[:, 1:])
    ends = np.stack(ends, 1) - centre[1:]
    pairs = np.sort(np.where(np.isnan(ends[:, :, 0]), 9, np.arange(3)), 1)[:, :2]
    ok = pairs[:, 1] < 9
    ends = np.take_along_axis(ends[ok], pairs[ok][:, :, None], 1)
    far, angle = np.hypot(ends[..., 0], ends[..., 1]), np.arctan2(ends[..., 1], -ends[..., 0])
    size = np.sqrt(max(radius ** 2 - x ** 2, 0))
    through = ((far[:, 0] > size) != (far[:, 1] > size)) & (ends[..., 0] < 0.002).all(1)
    k = (size - far[through, 0]) / (far[through, 1] - far[through, 0])
    found = angle[through, 0] + (angle[through, 1] - angle[through, 0]) * k
    return (found.min(), found.max()) if len(found) else (np.nan, np.nan)


ACROSS = np.arange(-16.0, 16.01, 0.5) * MM


def lines(centre, radius):
    """Where both lids end all along the eye. In its corners they meet."""
    found = np.array([crossings(centre, radius, x) for x in ACROSS])
    open_ = np.nonzero(found[:, 1] - found[:, 0] > 0.02)[0]
    first, last = open_[0], open_[-1]
    low, high = (np.interp(ACROSS, ACROSS[open_], found[open_, i]) for i in (0, 1))
    for end, beyond in ((first, ACROSS < ACROSS[first]), (last, ACROSS > ACROSS[last])):
        low[beyond] = high[beyond] = (low[end] + high[end]) / 2
    even = np.exp(-0.5 * ((ACROSS[:, None] - ACROSS) / (0.6 * MM)) ** 2)
    even /= even.sum(1, keepdims=True)
    return even @ low, even @ high


def around_ball(p, centre):
    """How far round a ball places lie, seen from the side, and how far away from its middle."""
    return np.arctan2(p[:, 2] - centre[2], -(p[:, 1] - centre[1])), np.hypot(p[:, 2] - centre[2], p[:, 1] - centre[1])


def seen(along, one, two, furthest, of=None):
    """Where a line along an axis meets his skin: the place that lies furthest out. Where it only meets his
    hair, which hangs over his forehead, it is that."""
    of = skin if of is None else of
    others = [i for i in range(3) if i != along]
    a, b, c = (v[of[:, i]][:, others] for i in range(3))
    area = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    ok = np.abs(area) > 1e-14
    k = np.where(ok, area, 1)
    second = ((one - a[:, 0]) * (c[:, 1] - a[:, 1]) - (two - a[:, 1]) * (c[:, 0] - a[:, 0])) / k
    third = ((b[:, 0] - a[:, 0]) * (two - a[:, 1]) - (b[:, 1] - a[:, 1]) * (one - a[:, 0])) / k
    hit = ok & (second >= 0) & (third >= 0) & (second + third <= 1)
    if not hit.any() and of is skin:
        return seen(along, one, two, furthest, t)
    at = v[of[:, 0], along] * (1 - second - third) + v[of[:, 1], along] * second + v[of[:, 2], along] * third
    place = np.empty(3)
    place[others] = one, two
    place[along] = (at[hit] * furthest).max() * furthest
    return place


def onto(x, z):
    """The place on his skin that one sees from the front there."""
    return seen(1, x, z, -1)


# Tripo's lower lid lies inside the ball of his right eye towards the temple, which came through below it.
# What lies behind the lid stays there, or both would fray where they meet.
if BODY == 'tripo':
    centre, radius = eyes[1]
    ids = np.unique(skin[np.linalg.norm(v[skin].mean(1) - centre, axis=1) < 0.045])
    x, y, z = (v[ids] - centre).T
    edge = np.interp(
        x, np.array([-15.5, -14.8, -14, -12, -10, -8, -4, 0]) * MM, -np.array([2.3, 2.6, 4.0, 5.0, 5.4, 5.4, 5.3, 5.3]) * MM
    )
    below = np.maximum(edge - z, 0)
    front = -np.sqrt(np.maximum(radius ** 2 - x ** 2 - z ** 2, 0)) - 1.0 * MM * (1 - np.exp(-below / (0.8 * MM)))
    over = 0.2 * MM
    lift = np.where((below > 0) & (z > -14 * MM) & (y < 0), over * np.logaddexp(0, np.clip((y - front) / over, -50, 50)), 0)
    lift *= smooth(4 * MM, 0, x) * smooth(-14 * MM, -11 * MM, z) * smooth(0, 0.4 * MM, below)
    raised = np.nonzero(lift > 0.01 * MM)[0]
    behind = [v[i, 1] - onto(v[i, 0], v[i, 2])[1] for i in ids[raised]]
    lift[raised] *= smooth(0.9 * MM, 0.4 * MM, np.array(behind))
    v[ids, 1] -= lift
    print('the lower lid of his right eye comes out by up to', (lift.max() / MM).round(1), 'mm')

near = np.nonzero((v[:, 2] > 1.44) & (v[:, 1] < 0.02))[0]
near = near[np.isin(near, skin)]
P = v[near]


def beside(y, z, side):
    """The same from his side."""
    return seen(0, y, z, side)


def spread(marks, moves, at, soft=9 * MM, loose=1e-6):
    """Moves at some places from those of the marks, as smooth as can be."""
    marks, moves = np.array(marks), np.array(moves)
    far = lambda a, b: np.sqrt(((a[:, None] - b[None]) ** 2).sum(2) + soft ** 2)
    count = len(marks)
    one = np.concatenate([np.ones((count, 1)), marks - marks.mean(0)], 1)
    whole = np.zeros((count + 4, count + 4))
    whole[:count, :count] = far(marks, marks) - np.eye(count) * loose
    whole[:count, count:], whole[count:, :count] = one, one.T
    found = np.linalg.solve(whole, np.concatenate([moves, np.zeros((4, 3))]))
    out = np.empty((len(at), 3))
    for i in range(0, len(at), 8192):
        some = at[i:i + 8192]
        out[i:i + 8192] = far(some, marks) @ found[:count] + np.concatenate(
            [np.ones((len(some), 1)), some - marks.mean(0)], 1
        ) @ found[count:]
    return out


# Marks that never move: the skull, the ears, the neck.
MIDDLE = -1.0 * MM
# All marks below were set on the face of Tripo's body. Meshy's has its lips, its eyes and its brows at other
# heights and a narrower mouth: there a mark lies as far between them, and as far beside the middle of the face.
FIRST = dict(middle=MIDDLE, lips=1.5618, eyes=1.6355, brows=1.655, mouth=0.03225, apart=0.0352)
ENDS = (-0.0325, 0.032)
if BODY == 'meshy':
    ENDS = tuple(M['corners'])
    OWN = dict(
        middle=(eyes[0][0][0] + eyes[1][0][0]) / 2, lips=LIPS, eyes=(eyes[0][0][2] + eyes[1][0][2]) / 2,
        brows=float(np.load(WORK + '/meshy.npz')['brows']), mouth=(ENDS[1] - ENDS[0]) / 2, apart=(eyes[0][0][0] - eyes[1][0][0]) / 2,
    )


def his(x, z):
    """Where a place of the first face lies in his: across, and how high."""
    if BODY != 'meshy':
        return x, z
    heights = [FIRST[it] for it in ('lips', 'eyes', 'brows')]
    wide = np.interp(z, heights[:2], [OWN['mouth'] / FIRST['mouth'], OWN['apart'] / FIRST['apart']])
    return OWN['middle'] + (x - FIRST['middle']) * wide, z + np.interp(z, heights, [OWN[it] - FIRST[it] for it in ('lips', 'eyes', 'brows')])


still = [onto(*his(x * MM + MIDDLE, z * MM)) for x, z in (
    (0, 1697), (26, 1697), (-26, 1697), (48, 1690), (-48, 1690), (62, 1668), (-62, 1668), (0, 1628), (0, 1612), (0, 1599),
)]
still += [beside(y * MM, his(0.0, z * MM)[1], s) for s in (-1, 1) for y, z in (
    (-70, 1650), (-55, 1625), (-45, 1600), (-42, 1575), (-20, 1545), (-30, 1520), (-45, 1490), (-20, 1490), (-55, 1470), (0, 1520),
)]
still += [onto(*his(x * MM, z * MM)) for x, z in ((0, 1475), (15, 1475), (-15, 1475))]
corner = [np.array([line[0][i], line[2][i], line[1][i]]) for i in (np.searchsorted(line[0], ENDS[0]), np.searchsorted(line[0], ENDS[1]))]

# How far the lips are from each other at each place between their corners.
HINGE = np.array([0.0, -0.036, his(0.0, 1.611)[1]])
WIDE = 0.235


def dropped(at, share):
    """How far something at the lower jaw goes when that turns down, and slides forward."""
    at = np.asarray(at, float)
    turn = WIDE * np.asarray(share, float)
    y, z = at[..., 1] - HINGE[1], at[..., 2] - HINGE[2]
    c, s = np.cos(turn), np.sin(turn)
    return np.stack([np.zeros_like(y), y * c - z * s - y - 5.0 * MM * np.asarray(share), y * s + z * c - z], -1)


def along_lips(lower, count=15):
    """Marks along the crease between the lips, and how far along each is, from -1 to 1."""
    s = np.sin(np.linspace(-1, 1, count) * np.pi / 2)
    x = corner[0][0] + (corner[1][0] - corner[0][0]) * (s + 1) / 2
    at = np.stack([x, np.interp(x, line[0], line[2]), np.interp(x, line[0], line[1])], 1)
    return at, s


CORNER = 0.37
# Beside so much of the way to their corners the lips stay together, however wide the mouth opens.
PARTS = 0.84


def opened():
    """The jaw goes down: the lower lip goes with it, the corners follow half the way."""
    shared, moves = list(still), [np.zeros(3)] * len(still)
    for x, z, share in (
        (0, 1535, 1.0), (16, 1535, 0.99), (30, 1533, 0.95), (45, 1545, 0.72), (28, 1547, 0.88), (39, 1551, 0.62), (48, 1557, 0.42),
        (47, 1570, 0.25), (37, 1571, 0.20), (30, 1577, 0.09), (37, 1582, 0.08), (50, 1592, 0.03), (30, 1605, 0.0), (14, 1602, 0.0),
    ):
        for way in (1, -1) if x else (1,):
            p = onto(*his(x * way * MM + MIDDLE, z * MM))
            shared.append(p)
            hollow = 1.8 * MM if x == 47 else 0
            moves.append(dropped(p, share) + [0, hollow, 0])
    for side in (-1, 1):
        for y, z, share in ((-60, 1545, 0.42), (-60, 1575, 0.10), (-75, 1528, 0.72)):
            p = beside(y * MM, his(0.0, z * MM)[1], side)
            shared.append(p)
            moves.append(dropped(p, share))
    # below the chin
    for y, x, share in ((-0.115, 0.0, 0.97), (-0.095, 0.0, 0.72), (-0.095, 0.025, 0.66), (-0.095, -0.025, 0.66)):
        z = v[near][(np.abs(P[:, 0] - x) < 0.004) & (np.abs(P[:, 1] - y) < 0.004) & (P[:, 2] < his(0.0, 1.53)[1])][:, 2].mean()
        shared.append(np.array([x, y, z]))
        moves.append(dropped(shared[-1], share))
    # beyond the corners of the mouth both lips are one
    for end, way in zip(corner, (-1, 1)):
        for far, share in ((3, 0.37), (7, 0.355), (12, 0.33)):
            shared.append(onto(end[0] + way * far * MM, end[2] - far * 0.12 * MM))
            moves.append(dropped(shared[-1], share) - [way * 3.0 * MM * (1 - far / 14), 0, 0])
    at, s = along_lips(False, 25)
    pull = -np.sign(s) * np.abs(s) ** 2 * 3.5 * MM
    both = []
    for lower in (False, True):
        gap = np.maximum(1 - (s / PARTS) ** 2, 0) ** 0.6
        share = CORNER + (1.03 - CORNER) * gap if lower else CORNER * (1 - gap) - 0.045 * gap
        moved = dropped(at, share)
        moved[:, 0] += pull
        if lower:
            # the lower lip turns out a little where it is free
            moved[:, 1] -= 1.2 * MM * gap
        marks, how = list(shared) + list(at), list(moves) + list(moved)
        if not lower:
            for x, z in ((0, 1580), (12, 1579), (-12, 1579)):
                marks.append(onto(*his(x * MM, z * MM)))
                how.append(np.array([0, 0, 0.4 * MM]))
        both.append(spread(marks, how, P, 7 * MM, 1e-4))
    return both


def lips_apart(both):
    """Puts together what was worked out for each lip. Beyond the corners of the mouth one goes over into the other."""
    height = P[:, 2] - np.interp(P[:, 0], line[0], line[1])
    beyond = np.maximum(np.maximum(corner[0][0] - P[:, 0], P[:, 0] - corner[1][0]), 0)
    beyond = np.maximum(beyond, np.maximum(P[:, 1] + 0.112, 0) * 0.6)
    lower = 1 - smooth(-1, 1, height / (1.6 * beyond + 1e-6))
    own = {int(it): 0.0 for it in M['upper']} | {int(it): 1.0 for it in M['lower'][1:-1]}
    place = np.full(len(v), -1)
    place[near] = np.arange(len(near))
    for it, share in own.items():
        lower[place[it]] = share
    return both[0] + (both[1] - both[0]) * lower[:, None]


def together(marks):
    """Moves of marks that both lips share: x and z of a mark, and how far it goes in millimetres. With a
    third number the mark lies at his side, and x counts from front to back."""
    places, moves = list(still), [np.zeros(3)] * len(still)
    for at, move in marks:
        places.append(at)
        moves.append(np.array(move, float) * MM)
    return spread(places, moves, P)


def pairs(*marks):
    """The same on both sides of his face."""
    out = []
    for x, z, move in marks:
        for side in ((1, -1) if x else (1,)):
            out.append((onto(*his(x * side * MM + MIDDLE, z * MM)), np.array(move, float) * [side, 1, 1]))
    return out


def lips(moves_middle, moves_corner, power=2.0, count=11):
    """Marks along the crease: how its middle and how its corners move."""
    at, s = along_lips(False, count)
    out = []
    for p, k in zip(at, s):
        share = abs(k) ** power
        move = np.array(moves_middle) * (1 - share) + np.array(moves_corner) * share
        out.append((p, move * [np.sign(k) if abs(k) > 1e-6 else 0, 1, 1]))
    return out


def smiled():
    """He smiles: the corners of his mouth go up, out and back, his cheeks rise below his eyes and stand out, and
    his lips part over his teeth, the upper one more than the lower one. In the corners they stay together."""
    shared = pairs(
        (0, 1533, (0, 0.2, 0.0)), (43, 1592, (2.6, -3.6, 7.0)), (32, 1600, (1.8, -2.2, 4.8)), (52, 1605, (1.0, -1.6, 4.4)),
        (29, 1584, (4.6, 1.8, 5.0)), (46, 1572, (5.4, 1.2, 6.6)), (50, 1552, (2.2, 0.4, 2.8)), (30, 1545, (2.0, 0.6, 1.2)),
        (35, 1617, (0.5, -1.2, 2.8)), (24, 1597, (1.4, 0.2, 1.2)), (58, 1628, (0.0, -0.4, 1.4)), (30, 1660, (0, 0, 0)),
        (50, 1652, (0, 0, -0.3)), (14, 1660, (0, 0, 0)),
    )
    # Along the crease both lips go the same way, and apart from each other where they are free: less far
    # towards the corners than in a mouth that opens, or one looks past his teeth into the dark there.
    _, s = along_lips(False, 15)
    gap = np.maximum(1 - (s / (0.88 * PARTS)) ** 2, 0) ** 0.6
    both = []
    for way, own in (
        (1, pairs((0, 1580, (0, 1.0, 1.8)), (14, 1576, (2.2, 1.8, 3.4)))),
        (-1, pairs((0, 1548, (0, 0.9, -0.9)), (15, 1549, (1.8, 1.2, -0.3)))),
    ):
        crease = [(p, m + way * np.array([0, 0.3, 3.2]) * free) for (p, m), free in zip(lips((0, 1.7, 0.8), (7.5, 6.0, 7.5), 1.6, 15), gap)]
        marks = crease + shared + own
        both.append(spread(list(still) + [at for at, _ in marks], [np.zeros(3)] * len(still) + [np.array(move, float) * MM for _, move in marks], P))
    return both


shapes = {}
shapes['open'] = lips_apart(opened())
shapes['smile'] = lips_apart(smiled())
shapes['sad'] = together(
    lips((0, -0.4, 1.3), (-0.6, 0.2, -4.6), 2.2) + pairs(
        (0, 1580, (0, 0, 0.5)), (0, 1548, (0, -0.8, 1.6)), (0, 1535, (0, -0.8, 1.8)), (15, 1535, (0, -0.6, 1.2)), (30, 1545, (0, 0, -1.8)),
        (43, 1592, (0, 0, -0.8)), (46, 1572, (0, 0, -1.6)), (29, 1584, (0.4, 0, -0.6)), (32, 1605, (0, 0, -0.3)),
        (14, 1652, (-1.4, -0.6, 3.6)), (17, 1662, (-1.0, 0, 3.2)), (0, 1655, (0, -0.5, 1.6)), (30, 1658, (0, 0, 1.4)), (52, 1652, (0, 0, -1.2)),
        (0, 1678, (0, 0, 1.6)), (20, 1680, (0, 0, 1.6)), (35, 1617, (0, 0, 0)),
    )
)
shapes['raise'] = together(
    lips((0, 0, 0), (0, 0, 0)) + pairs(
        (14, 1652, (0.4, 0.3, 5.6)), (30, 1658, (0.4, 0.5, 7.2)), (44, 1660, (0.4, 0.6, 7.2)), (55, 1650, (0.2, 0.4, 5.0)), (0, 1655, (0, 0.2, 3.6)),
        (0, 1678, (0, 0, 3.4)), (22, 1678, (0, 0, 3.8)), (44, 1678, (0, 0, 3.6)), (60, 1655, (0, 0, 2.2)), (0, 1690, (0, 0, 0.9)), (24, 1690, (0, 0, 0.9)),
        (35, 1617, (0, 0, 0)), (33, 1645, (0, 0.2, 2.2)), (24, 1605, (0, 0, 0)), (0, 1640, (0, 0, 0.8)),
    )
)
shapes['knit'] = together(
    lips((0, 0.3, 0.4), (0.6, 0.6, 0.3)) + pairs(
        (13, 1650, (-3.6, -1.2, -4.4)), (22, 1656, (-3.0, -0.6, -4.0)), (36, 1659, (-1.6, 0, -2.6)), (54, 1651, (-0.2, 0, 0.2)), (0, 1652, (0, -1.8, -2.6)),
        (0, 1678, (0, 0, -1.2)), (22, 1678, (-0.8, 0, -1.6)), (33, 1645, (-0.8, 0, -1.8)), (35, 1617, (0, -0.3, 1.4)), (24, 1599, (0.8, 0, 1.2)),
        (0, 1636, (0, -0.5, -0.8)), (43, 1592, (0, 0, 0.6)), (28, 1586, (0.4, 0, 1.0)),
    )
)
shapes['round'] = together(
    lips((0, -4.6, 0.0), (-7.0, -2.0, 0.0), 1.7) + pairs(
        (0, 1574, (0, -3.0, 0.6)), (0, 1549, (0, -2.8, -0.4)), (13, 1576, (-2.6, -2.2, 0.4)), (15, 1549, (-3.0, -2.2, 0.2)), (0, 1536, (0, -0.4, 0.6)),
        (43, 1575, (-3.0, 0.8, 0.0)), (30, 1586, (-1.6, 0.0, -0.6)), (32, 1545, (-2.6, 0.0, 0.4)), (45, 1592, (-0.4, 0.2, -0.3)),
        (16, 1587, (0, -0.4, -0.4)), (32, 1605, (0, 0, 0)), (45, 1555, (-1.4, 0.4, 0)),
    )
)



def folds():
    """How far each place in the upper half of his face stands out from the skin around it, or lies in a fold,
    and which way that is."""
    a, b, c = v[skin].transpose(1, 0, 2)
    flat = np.cross(b - a, c - a)
    add = lambda values: np.stack([sum(np.bincount(skin[:, k], values[:, i], len(v)) for k in range(3)) for i in range(3)], 1)
    normal, size = unit(add(flat))[near], add(np.linalg.norm(flat, axis=1)[:, None].repeat(3, 1))[near, 0]
    front = np.nonzero((P[:, 1] < -0.055) & (P[:, 2] > 1.595))[0]
    out = np.zeros(len(P))

    def around(values, wide):
        found = np.empty((len(front), values.shape[1]))
        for i in range(0, len(front), 256):
            far = ((P[front[i:i + 256], None] - P[None, front]) ** 2).sum(2)
            weight = size[front] * np.exp(-far / (2 * wide ** 2))
            found[i:i + 256] = weight @ values / weight.sum(1)[:, None]
        return found

    stands = ((P[front] - around(P[front], 5.5 * MM)) * normal[front]).sum(1)[:, None]
    out[front] = (stands - around(stands, 9 * MM))[:, 0]
    return out, normal


# The folds that he has in his forehead, between his brows and beside his eyes get deeper when the skin there
# is pushed together, and flatter when it is drawn out.
stands, normal = folds()
x, z = np.abs(P[:, 0] - his(MIDDLE, 1.6)[0]) / MM, P[:, 2] / MM
forehead = smooth(1662, 1670, z) * smooth(1705, 1697, z)
between = smooth(17, 11, x) * smooth(1637, 1644, z) * smooth(1678, 1668, z)
beside_eyes = smooth(43, 50, x) * smooth(68, 60, x) * smooth(1614, 1621, z) * smooth(1656, 1649, z)
for name, where in (
    ('raise', 0.85 * forehead * smooth(60, 46, x)), ('sad', 0.6 * forehead * smooth(36, 22, x)), ('smile', 1.1 * beside_eyes),
    ('knit', 0.9 * between - 0.4 * forehead * (1 - between)),
):
    shapes[name] += (np.clip(stands, -1.2 * MM, 1.2 * MM) * where)[:, None] * normal

# All that only moves with the face, and not the ears, the hair and the neck.
calm = smooth(1.702, 1.688, P[:, 2]) * smooth(-0.028, -0.052, P[:, 1])
neck = calm * smooth(1.462, 1.488, P[:, 2] + 0.35 * np.minimum(P[:, 1] + 0.07, 0))
for name in shapes:
    shapes[name] = shapes[name] * neck[:, None]


# The lids. Half of the way is worked out as well, as they go around the ball and not straight.
RISES = 0.14


def lid_ways(p, eye):
    """How far places near an eye turn around its ball when it is shut, and how much closer to it they come."""
    (centre, radius), (low, high) = eye[:2], eye[2]
    x = p[:, 0] - centre[0]
    angle, far = around_ball(p, centre)
    down, up = np.interp(x, ACROSS, low), np.interp(x, ACROSS, high)
    gap = np.maximum(up - down, 0)
    meet = down + RISES * gap
    above, below = np.maximum(angle - up, 0) * radius / MM, np.maximum(down - angle, 0) * radius / MM
    upper = angle > (up + down) / 2
    # The edge of the upper lid is stiff, and unrolls what lies in the fold above it.
    goes = np.where(upper, smooth(9.0, 0.8, above), 1 / (1 + (below / 2.6) ** 2) * smooth(10.0, 7.0, below))
    falls = -(1 - RISES) * (high - low).clip(0) - (0.5 + 0.6 * smooth(8 * MM, 13 * MM, np.abs(ACROSS))) * MM / radius
    evened = np.exp(-0.5 * ((ACROSS[:, None] - ACROSS) / (3.2 * MM)) ** 2)
    evened /= evened.sum(1, keepdims=True)

    def along(edge):
        """Further up the skin doesn't follow every bend of the edge, least of all at the corners of the eye."""
        there = np.interp(x, ACROSS, edge)
        return there + (np.interp(x, ACROSS, evened @ edge) - there) * smooth(0.4, 3.5, above)

    # Nor may it slide over what is below it.
    fall = np.maximum(along(falls), np.interp(x, ACROSS, falls) - 0.35 * above * MM / radius)
    turn = goes * np.where(upper, fall, meet - down)
    size = np.sqrt(np.maximum(radius ** 2 - x ** 2, 0))
    sinks = along(smooth(0, 0.2, high - low) * smooth(12 * MM, 4 * MM, np.abs(ACROSS)))
    closer = np.where(upper & (far > size), -0.58 * goes * np.minimum(far - size, 3 * MM) * sinks, 0)
    reach = smooth(26 * MM, 20 * MM, np.linalg.norm(p - centre, axis=1)) * (p[:, 1] < centre[1] + 6 * MM)
    return turn * reach, closer * reach


def around_by(p, eye, turn, closer):
    angle, far = around_ball(p, eye[0])
    out = p.copy()
    out[:, 1] = eye[0][1] - (far + closer) * np.cos(angle + turn)
    out[:, 2] = eye[0][2] + (far + closer) * np.sin(angle + turn)
    return out - p


for i, (centre, radius) in enumerate(eyes):
    around = skin[np.linalg.norm(v[skin].mean(1) - centre, axis=1) < 0.045]
    eyes[i] = (centre, radius, lines(centre, radius))
    low, high = eyes[i][2]
    print('LR'[i], 'eye open by up to', ((high - low).max() * radius / MM).round(1), 'mm')
shapes['shut'], shapes['glide'] = np.zeros((2, len(P), 3))
for eye in eyes:
    turn, closer = lid_ways(P, eye)
    half, whole = around_by(P, eye, turn / 2, closer / 2), around_by(P, eye, turn, closer)
    shapes['shut'] += 4 * half - whole
    shapes['glide'] += 2 * whole - 4 * half

# Whatever else moves close to the eyes goes around their balls, or these would come through the lids.
for name in ('smile', 'sad', 'raise', 'knit'):
    for centre, radius, _ in eyes:
        angle, far = around_ball(P, centre)
        close = smooth(1.55 * radius, 1.15 * radius, np.linalg.norm(P - centre, axis=1)) * (P[:, 1] < centre[1])
        move = shapes[name]
        out = move[:, 2] * np.sin(angle) - move[:, 1] * np.cos(angle)
        turn = (move[:, 2] * np.cos(angle) + move[:, 1] * np.sin(angle)) / far
        round_ = around_by(P, (centre,), turn, np.where(far > radius * 0.9, np.maximum(out, 0) * 0.6, 0))
        move[:, 1:] += (round_[:, 1:] - move[:, 1:]) * close[:, None]
        # Towards the temple and the nose it would come closer to the middle as well.
        before, after = (np.linalg.norm(at - centre, axis=1) for at in (P, P + move))
        kept = smooth(1.55 * radius, 1.15 * radius, before) * smooth(radius - MM, radius, before)
        kept *= smooth(8 * MM, 3 * MM, P[:, 1] - centre[1]) * (np.maximum(before / after, 1) - 1)
        move += (P + move - centre) * kept[:, None]


def reached(eye, x, angle):
    """Where a line from the middle of a ball outwards, beside it by `x`, goes through the skin in front of it."""
    centre, radius = eye[:2]
    a, b, c = (np.stack(around_ball(v[around[:, i]], centre) + (v[around[:, i], 0] - centre[0],), 1) for i in range(3))
    # Around the ball the skin is as good as flat in these terms: angle, distance and place across.
    area = (b[:, 0] - a[:, 0]) * (c[:, 2] - a[:, 2]) - (b[:, 2] - a[:, 2]) * (c[:, 0] - a[:, 0])
    k = np.where(np.abs(area) > 1e-12, area, np.inf)
    second = ((angle - a[:, 0]) * (c[:, 2] - a[:, 2]) - (x - a[:, 2]) * (c[:, 0] - a[:, 0])) / k
    third = ((b[:, 0] - a[:, 0]) * (x - a[:, 2]) - (b[:, 2] - a[:, 2]) * (angle - a[:, 0])) / k
    hit = np.isfinite(k) & (second >= 0) & (third >= 0) & (second + third <= 1)
    far = (a[:, 1] + (b[:, 1] - a[:, 1]) * second + (c[:, 1] - a[:, 1]) * third)[hit]
    far = far[far > np.sqrt(radius ** 2 - x ** 2) - 0.3 * MM]
    return far.min() if len(far) else np.sqrt(radius ** 2 - x ** 2) + 0.8 * MM


def lashes(eye, temple, luck):
    """The lashes of an eye, from where the lids bend away from it, and how they move: with their lid around the
    ball, and otherwise as the skin that they stand on. `temple` is the side on which that is."""
    centre, radius, (low, high) = eye
    wide = ACROSS[np.nonzero(high - low > 0.10)[0]]
    for upper, count, longest, thick in ((True, 84, 6.8, 0.058), (False, 46, 3.4, 0.042)):
        where = (np.arange(count) + 0.5 + luck.uniform(-0.3, 0.3, count)) / count
        x = wide[0] + (wide[-1] - wide[0]) * where
        angle = np.interp(x, ACROSS, high if upper else low) + (0.4 if upper else -0.7) * MM / radius
        out = where if temple > 0 else 1 - where
        length = longest * MM * (0.55 + 0.45 * np.sin(np.pi * (0.12 + 0.72 * out))) * luck.uniform(0.8, 1.1, count)
        way = np.stack([0.55 * (x / x.max()) + luck.normal(0, 0.07, count), -np.cos(angle), np.sin(angle)], 1)
        way = unit(way + [0, 0, 0.0 if upper else -0.45] + luck.normal(0, 0.05, (count, 3)))
        bend = np.array([0, 0, 0.26 if upper else -0.06])
        root = np.array([[centre[0] + i, centre[1] - far * np.cos(a), centre[2] + far * np.sin(a)] for i, a, far in (
            (i, a, reached(eye, i, a) - 0.1 * MM) for i, a in zip(x, angle)
        )])
        tip = root + length[:, None] * (way + bend)
        # They cling together in twos and threes.
        group = np.cumsum(luck.random(count) < 0.42)
        together_ = np.stack([np.bincount(group, tip[:, i]) / np.maximum(np.bincount(group), 1) for i in range(3)], 1)[group]
        for i in range(count):
            s = np.linspace(0, 1, 5)[:, None]
            p = root[i] + length[i] * (s * way[i] + s ** 2 * bend) + s ** 2 * 0.45 * (together_[i] - tip[i])
            turn = lid_ways(root[i:i + 1], eye)[0]
            half, whole = around_by(p, eye, turn / 2, 0), around_by(p, eye, turn, 0)
            close = np.argmin(np.linalg.norm(P - root[i], axis=1))
            moves = {it: np.repeat(shapes[it][close][None], len(p), 0) for it in shapes}
            moves['shut'], moves['glide'] = 4 * half - whole, 2 * whole - 4 * half
            yield p, np.full(len(p), thick * MM), moves


# Where he is wet: the lips where they meet, and the edges of the lids along the balls of the eyes.
from_line = np.min([np.linalg.norm(v[near] - it, axis=1) for it in np.stack([line[0], line[2], line[1]], 1)[4:-4:3]], axis=0)
wet = np.zeros(len(v))
wet[near] = np.exp(-(from_line / (3.0 * MM)) ** 2)
for centre, radius, (low, high) in eyes:
    x = P[:, 0] - centre[0]
    angle, far = around_ball(P, centre)
    size = np.sqrt(np.maximum(radius ** 2 - x ** 2, 0))
    beside_ball = np.exp(-((far - size) / (0.5 * MM)) ** 2) * (np.abs(x) < 15 * MM) * (P[:, 1] < centre[1])
    wet[near] = np.maximum(wet[near], beside_ball * smooth(2.0 * MM, 0, np.abs(angle - np.interp(x, ACROSS, low)) * radius))


def of_lip(lower):
    """How the corners of the cut move, from one end to the other."""
    place = np.full(len(v), -1)
    place[near] = np.arange(len(near))
    return place[M['lower' if lower else 'upper']]


def parts():
    """The inside of the mouth: what hangs on the skull stays, what hangs on the jaw goes down with it, and
    the lips take their insides with them."""
    for i, (name, jaw) in enumerate(zip(M['parts'], M['jaw'])):
        p, own = M[f'part{i}_v'], M[f'part{i}_own'][:, None]
        moves = {it: np.zeros_like(p) for it in shapes}
        if 'lip' in str(name):
            lower = 'lower' in str(name)
            rows = len(p) // len(M['upper'])
            x = v[M['upper'], 0]
            far = np.tile(np.abs(2 * (x - x[0]) / (x[-1] - x[0]) - 1), rows)
            cheek = np.clip((far - 0.55) / 0.45, 0, 1) ** 1.5
            share = float(lower) * (1 - cheek) + CORNER * cheek
            for it in shapes:
                edge = np.tile(shapes[it][of_lip(lower)], (rows, 1))
                bone = dropped(p, share) if it == 'open' else 0
                moves[it] = edge + (bone - edge) * own * (0.85 if it == 'open' else 0.6)
        else:
            moves['open'] = dropped(p, own[:, 0] if jaw < 0 else np.full(len(p), jaw))
        yield i, moves


SHAPES = ('shut', 'glide', 'open', 'smile', 'sad', 'raise', 'knit', 'round')
shapes = {it: shapes[it] for it in SHAPES}
out = dict(v=v, near=near, names=np.array(SHAPES), moves=np.stack(list(shapes.values())).astype('f4'), wet=wet.astype('f4'))
for i, moves in parts():
    out[f'part{i}_moves'] = np.stack([moves[it] for it in shapes]).astype('f4')
luck = np.random.default_rng(5)
found = []
for eye, temple in zip(eyes, (1, -1)):
    around = skin[np.linalg.norm(v[skin].mean(1) - eye[0], axis=1) < 0.045]
    found += lashes(eye, temple, luck)
out['lash_p'], out['lash_r'] = np.concatenate([it[0] for it in found]), np.concatenate([it[1] for it in found])
out['lash_s'] = np.cumsum([0] + [len(it[0]) for it in found])
out['lash_moves'] = np.stack([np.concatenate([it[2][name] for it in found]) for name in SHAPES]).astype('f4')
for side, (centre, radius, (low, high)) in zip('LR', eyes):
    out[side + '_eye'] = np.array([*centre, radius])
    out[side + '_lines'] = np.stack([ACROSS, low, high])
np.savez(WORK + '/face.npz', **out)
print({k: np.round(np.abs(a).max(0) / MM, 1).tolist() for k, a in shapes.items()})
