"""Cuts his lips apart where they meet, and builds what one sees between them: the insides of the lips,
two rows of teeth in their gums, the tongue, and a dark hollow behind. At rest all of it is hidden.

Reads lids.npz, rig_wide.npz and layout.npz, writes mouth.npz: the skin after the cut, and the parts
of the mouth one after the other.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from marks import LIPS
from places import BODY, WORK

MM = 0.001
# Where the lips of Tripo's body end to both sides, and how far behind their crease the teeth begin.
CORNERS = (-32.5 * MM, 32.0 * MM)
BEHIND = 3.0 * MM
# Half as wide as the rows of teeth reach, and how far back.
ARCH = np.array([28.0, 42.0]) * MM
# The teeth from the middle outwards: how wide each is and how much of it shows above the gum.
UPPER = ((8.6, 10.2), (6.7, 8.9), (7.7, 10.0), (7.0, 8.4), (6.8, 7.6), (10.0, 7.0))
LOWER = ((5.4, 8.6), (5.9, 8.9), (6.8, 10.2), (7.0, 8.6), (7.1, 7.8), (10.6, 7.0))
# How high their edges are at rest: the upper ones hide the upper ends of the lower ones.
EDGES = (LIPS - 1.5 * MM, LIPS - 0.2 * MM)
OVERLAP = 2.4 * MM

R = np.load(WORK + '/rig_wide.npz')
L = np.load(WORK + '/layout.npz')
H = np.load(WORK + '/lids.npz')
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


def cut_by(v, t, x):
    """The places where the plane at x cuts the triangles, as pairs of y and z."""
    d = v[:, 0] - x
    s = d[t] > 0
    t = t[s.any(1) & ~s.all(1)]
    ends = []
    for a, b in ((0, 1), (1, 2), (2, 0)):
        i, j = t[:, a], t[:, b]
        cut = (d[i] > 0) != (d[j] > 0)
        k = d[i] / np.where(cut, d[i] - d[j], 1)
        ends.append((v[i] + (v[j] - v[i]) * k[:, None])[cut][:, 1:])
    return np.concatenate(ends)


def crease(v, t):
    """How high the lips meet from corner to corner: the bottom of the crease between them, followed from
    the middle to both sides."""
    middle = v[t]
    near = (middle[:, :, 1].max(1) < -0.09) & (np.abs(middle[:, :, 2].mean(1) - LIPS - 0.2 * MM) < 0.02)
    near &= np.abs(middle[:, :, 0]).max(1) < 0.05
    t = t[near]
    xs, zs, ys = [], [], []
    for way in (-1, 1):
        z = LIPS
        for x in np.arange(0, 0.0365, 0.0005) * way:
            line = cut_by(v, t, x)
            line = line[np.abs(line[:, 1] - z) < 0.0012]
            deep = line[:, 0].max()
            to = line[line[:, 0] > deep - 0.0002][:, 1].mean()
            z += np.clip(to - z, -0.0003, 0.0003)
            xs.append(x), zs.append(to), ys.append(deep)
    order = np.argsort(xs)
    xs, zs, ys = (np.array(it)[order] for it in (xs, zs, ys))
    near = np.exp(-0.5 * ((xs[:, None] - xs) / 0.0016) ** 2)
    near /= near.sum(1, keepdims=True)
    return xs, near @ zs, near @ ys


def ends(v, t, line):
    """Where his lips end to both sides: there the crease between them is not half as deep as in the middle."""
    xs, zs, ys = line
    middle = v[t]
    t = t[(middle[:, :, 1].max(1) < -0.09) & (np.abs(middle[:, :, 2].mean(1) - LIPS) < 0.02) & (np.abs(middle[:, :, 0]).max(1) < 0.05)]
    deep = []
    for x, z, y in zip(xs, zs, ys):
        cut = cut_by(v, t, x)
        above, below = (cut[(way * (cut[:, 1] - z) > 1 * MM) & (way * (cut[:, 1] - z) < 7 * MM)][:, 0].min() for way in (1, -1))
        deep.append(y - (above + below) / 2)
    deep = np.array(deep)
    shallow = deep < 0.45 * deep[np.abs(xs) < 3 * MM].mean()
    return xs[(xs < 0) & shallow].max(), xs[(xs > 0) & shallow].min()


def apart(v, t, uv, more, line):
    """Cuts the triangles along the crease. All its corners but the first and the last become two, one for
    each lip. `more` are numbers of the corners that get values there as well."""
    xs, zs, _ = line
    above = v[:, 2] - np.interp(v[:, 0], xs, zs)
    above[np.abs(above) < 1e-7] = 1e-7
    lips = (np.abs(v[:, 0]) < 0.037) & (v[:, 1] < -0.10) & (np.abs(above) < 0.006)
    crosses = (lips[t]).all(1) & (above[t] > 0).any(1) & (above[t] < 0).any(1)
    edges = np.concatenate([t[crosses][:, [a, b]] for a, b in ((0, 1), (1, 2), (2, 0))])
    edges = np.unique(np.sort(edges[(above[edges[:, 0]] > 0) != (above[edges[:, 1]] > 0)], axis=1), axis=0)
    k = above[edges[:, 0]] / (above[edges[:, 0]] - above[edges[:, 1]])
    at = v[edges[:, 0]] + (v[edges[:, 1]] - v[edges[:, 0]]) * k[:, None]
    inside = (at[:, 0] > CORNERS[0]) & (at[:, 0] < CORNERS[1])
    edges, k, at = edges[inside], k[inside], at[inside]
    order = np.argsort(at[:, 0])
    edges, k, at = edges[order], k[order], at[order]
    count, first = len(edges), len(v)
    # the upper lip gets the first copy, the lower one the second; both ends stay whole
    upper = first + np.arange(count)
    lower = first + count + np.arange(count)
    lower[[0, -1]] = upper[[0, -1]]
    known = {(a, b): i for i, (a, b) in enumerate(edges.tolist())}
    mixed = lambda it: it[edges[:, 0]] + (it[edges[:, 1]] - it[edges[:, 0]]) * k.reshape((-1,) + (1,) * (it.ndim - 1))
    twice = lambda it: np.concatenate([it, mixed(it), mixed(it)])
    out_t, out_uv, out_from = [], [], []
    touched = np.zeros(len(t), bool)
    for i in np.nonzero(lips[t].any(1))[0]:
        own = t[i].tolist()
        cuts = [known.get((min(a, b), max(a, b))) for a, b in ((own[0], own[1]), (own[1], own[2]), (own[2], own[0]))]
        if all(it is None for it in cuts):
            continue
        touched[i] = True
        # the corners around the triangle, with those of the cut between them
        ring = []
        for a in range(3):
            ring.append((own[a], uv[i, a], above[own[a]] > 0, False))
            if cuts[a] is not None:
                b, c = (a + 1) % 3, cuts[a]
                share = k[c] if edges[c, 0] == own[a] else 1 - k[c]
                ring.append((c, uv[i, a] + (uv[i, b] - uv[i, a]) * share, None, True))
        for side in (True, False):
            part = [it for it in ring if it[2] is None or it[2] == side]
            if sum(it is not None for it in cuts) == 1:
                # at an end of the cut the triangle only gets a corner more
                if side:
                    continue
                start = next(j for j, it in enumerate(ring) if it[3])
                part = ring[start:] + ring[:start]
            copy = upper if side else lower
            corner = [(copy[it[0]] if it[3] else it[0], it[1]) for it in part]
            for j in range(1, len(corner) - 1):
                three = (corner[0], corner[j], corner[j + 1])
                out_t.append([it[0] for it in three])
                out_uv.append([it[1] for it in three])
                out_from.append(i)
    whole = np.nonzero(~touched)[0]
    came = np.concatenate([whole, np.array(out_from, int)])
    t2 = np.concatenate([t[whole], np.array(out_t)])
    uv2 = np.concatenate([uv[whole], np.array(out_uv)]).astype(uv.dtype)
    print('lips cut at', count, 'places,', int(touched.sum()), 'triangles became', len(out_t))
    return twice(v), t2, uv2, came, [twice(it) for it in more], upper, lower


# The skin with its lips apart.
v, t, part = H['v'].astype('f8'), R['t'], L['part']
line = crease(v, t[part > 0])
if BODY == 'meshy':
    CORNERS = ends(v, t[part > 0], line)
    print('his lips end at mm', np.round(np.array(CORNERS) / MM, 1))
v2, t2, uv2, came, (W, colour), upper, lower = apart(v, t, L['uv'], (H['W'], R['col'].astype('f4')), line)
out = dict(
    v=v2, t=t2, uv=uv2, part=part[came], shown=H['shown'][came], W=W.astype('f4'), col=colour, upper=upper, lower=lower,
    line=np.stack(line), corners=np.array(CORNERS)
)


def lying(rows):
    """The triangles between rows of corners that have equally many."""
    rows, count = rows
    i = np.arange((rows - 1) * count).reshape(rows - 1, count)[:, :-1].ravel()
    return np.concatenate([np.stack([i, i + 1, i + count], 1), np.stack([i + 1, i + count + 1, i + count], 1)])


def along_arch(s, front):
    """The place so far along the row of teeth from its middle, the way it goes there, and the way out."""
    turn = np.linspace(-1.45, 1.45, 2001)
    x, y = ARCH[0] * np.sin(turn), front + ARCH[1] * (1 - np.cos(turn))
    far = np.concatenate([[0], np.cumsum(np.hypot(np.diff(x), np.diff(y)))])
    far -= far[1000]
    at = np.stack([np.interp(s, far, x), np.interp(s, far, y)], -1)
    way = unit(np.stack([np.gradient(x, far), np.gradient(y, far)], 1))
    way = np.stack([np.interp(s, far, way[:, 0]), np.interp(s, far, way[:, 1])], -1)
    return at, way, np.stack([way[..., 1], -way[..., 0]], -1)


def tooth(s, wide, tall, front, edge, up, number):
    """One tooth: rounded at its sides, narrower at the gum, and thin at its edge."""
    around, high = 11, 9
    a = np.linspace(0, np.pi, around)
    h = np.concatenate([np.linspace(0, 0.9, high - 2), [0.98, 1.0]])
    a, h = np.meshgrid(a, h)
    bent = lambda c, p: np.sign(c) * np.abs(c) ** p
    cutter = number < 3
    half = 0.5 * wide * (0.80 + 0.20 * np.sin(np.minimum(h / 0.75, 1) * np.pi / 2))
    # the outer corner of the edge is the rounder one, and a canine comes to a point
    aside = -bent(np.cos(a), 0.62)
    corner = np.where(aside > 0, 0.09, 0.05) * np.abs(aside) ** 5 + (0.16 * np.abs(aside) ** 1.5 if number == 2 else 0)
    deep = (3.2 if cutter else 5.5) * MM
    thin = 1 - (0.55 if cutter else 0.12) * h ** 2
    out = np.sin(a) ** 0.55 * deep * thin
    lean = -1.1 * MM * np.maximum(h - 0.35, 0) ** 1.6 + 0.35 * MM * np.sin(np.clip(h, 0, 1) * np.pi)
    last = np.ones_like(h)
    last[-1] = 0.35
    side = aside * half * np.where(h == 1, 0.93, 1.0)
    at, way, facing = along_arch(np.full_like(h, s), front)
    flat = at + way * side[..., None] + facing * (out * last - deep + lean)[..., None]
    z = edge + up * (tall * (1 - h) + corner * tall * h ** 3)
    p = np.concatenate([flat, z[..., None]], -1)
    return p.reshape(-1, 3), lying((high, around))[:, ::-up]


def row(sizes, front, edge, up):
    """All teeth of one jaw."""
    places, faces, first = [], [], 0
    for way in (-1, 1):
        s = 0.0
        for number, (wide, tall) in enumerate(sizes):
            wide, tall = wide * MM, tall * MM
            # his canines stand a little forward, and nobody has teeth that are all of a height
            shift = (0.0, 0.5, -0.2, 0.3, 0.4, 0.5)[number] * MM
            p, f = tooth(way * (s + wide / 2), wide * 0.985, tall, front + shift * 0.6, edge + up * shift, up, number)
            places.append(p), faces.append(f + first)
            first += len(p)
            s += wide
    return np.concatenate(places), np.concatenate(faces), s


def gum(sizes, front, edge, up, reach):
    """The gum that the teeth stand in: it reaches further down between them."""
    s = np.linspace(-reach, reach, 141)
    neck, at = np.zeros_like(s), 0.0
    for wide, tall in sizes:
        inside = (np.abs(s) >= at) & (np.abs(s) <= at + wide * MM)
        near = np.abs((np.abs(s[inside]) - at) / (wide * MM) * 2 - 1)
        neck[inside] = tall * MM - 0.9 * MM - 2.2 * MM * near ** 2.5
        at += wide * MM
    rings = []
    # his skin lies deep between the lower lip and the chin, and the lower gum stays behind that
    outs = (-1.3, 0.1, 0.5, 0.9, 0.2, -4.0) if up > 0 else (-1.3, 0.0, 0.2, -1.0, -4.5, -9.0)
    for high, out in zip((0.0, 0.5, 1.6, 4.0, 8.0, 11.0), outs):
        flat, _, facing = along_arch(s, front)
        rings.append(np.column_stack([flat + facing * out * MM, edge + up * (neck + high * MM)]))
    return np.concatenate(rings), lying((len(rings), len(s)))[:, ::up]


def lip(ids, up):
    """The inside of a lip: from the crease it goes back a little, and up or down in front of the teeth.
    Towards the corners of the mouth it goes back into the cheek."""
    edge = v2[ids]
    s = np.abs(2 * (edge[:, 0] - edge[0, 0]) / (edge[-1, 0] - edge[0, 0]) - 1)
    back = np.clip((s - 0.55) / 0.45, 0, 1)[:, None] ** 1.5
    rings = [edge]
    depths = (0.9, 1.3, 1.4, 1.2, 3.0) if up > 0 else (0.9, 1.6, 2.4, 3.6, 6.5)
    cheeks = ((0.0, 1.0, 0.3), (0.3, 3.0, 1.2), (0.8, 7.0, 3.0), (1.8, 14.0, 6.0), (6.0, 30.0, 12.0))
    for y, z, (inward, y2, z2) in zip(depths, (0.5, 2.2, 5.0, 9.0, 13.0), cheeks):
        front = np.array([0.0, y, z * up])
        # in the corners both insides meet, and close the cheek between them
        apart = z2 * up * (1 - s ** 6)
        cheek = np.column_stack([-np.sign(edge[:, 0]) * inward, np.full(len(edge), y2), apart])
        rings.append(edge + (front * (1 - back) + cheek * back) * MM)
    # on the outside of the ring the skin of the lip goes on
    deep = np.repeat(np.array([0.0, 0.2, 0.5, 0.8, 1.0, 1.0]), len(edge))
    return np.concatenate(rings), lying((len(rings), len(edge)))[:, ::-up], deep


def tongue():
    """A broad hump that lies behind the lower teeth, with a groove along its middle."""
    a, b = np.meshgrid(np.linspace(0, 1, 15), np.linspace(-1, 1, 17), indexing='ij')
    half = 18.5 * MM * np.sqrt(np.clip(1 - (1 - np.minimum(a / 0.42, 1)) ** 2.2, 0.0, 1)) + 0.4 * MM
    y = front_low + (5.0 + 48.0 * a) * MM
    top = EDGES[1] - 7.0 * MM + 5.6 * MM * np.sin(np.clip(a * 1.15, 0, 1) * np.pi * 0.62)
    z = top - 7.5 * MM * np.abs(b) ** 2.6 - 1.1 * MM * np.exp(-(b / 0.14) ** 2) * np.minimum(a * 3, 1)
    z -= 5.0 * MM * (1 - np.minimum(a / 0.16, 1)) ** 2
    p = np.stack([b * half, y, z], -1).reshape(-1, 3)
    return p, lying((15, 17))


def hollow():
    """The dark behind all that: the palate, the throat and the floor below the tongue."""
    a, b = np.meshgrid(np.linspace(0.0, np.pi, 17), np.linspace(-1, 1, 25), indexing='ij')
    b = b * 0.5 * np.pi
    middle = np.array([0.0, front_up + 22.0 * MM, LIPS - 1.3 * MM])
    size = np.array([32.5, 40.0, 19.0]) * MM
    high = np.cos(a)
    # it stays outside of the teeth all the way up and down
    flat = np.sin(a) ** 0.4
    p = middle + np.stack([flat * np.sin(b), flat * np.cos(b), high], -1) * size
    # in front of its middle it goes straight on up to the gums
    return p.reshape(-1, 3), lying((17, 25))


front_up = np.interp(0.0, line[0], line[2]) + BEHIND
front_low = front_up + OVERLAP
parts = []
up_v, up_t, reach = row(UPPER, front_up, EDGES[0], 1)
low_v, low_t, low_reach = row(LOWER, front_low, EDGES[1], -1)
parts.append(('teeth', 0.0, up_v, up_t, np.zeros(len(up_v))))
parts.append(('teeth', 1.0, low_v, low_t, np.zeros(len(low_v))))
p, f = gum(UPPER, front_up, EDGES[0], 1, reach)
parts.append(('gum', 0.0, p, f, np.zeros(len(p))))
p, f = gum(LOWER, front_low, EDGES[1], -1, low_reach)
parts.append(('gum', 1.0, p, f, np.zeros(len(p))))
p, f = tongue()
parts.append(('tongue', 0.9, p, f, np.zeros(len(p))))
p, f = hollow()
low = np.clip((LIPS - 1.3 * MM - p[:, 2]) / 0.019 * 0.5 + 0.5, 0, 1)
parts.append(('hollow', -1.0, p, f, low))
for ids, up in ((upper, 1), (lower, -1)):
    p, f, deep = lip(ids, up)
    parts.append((('upper lip', 'lower lip')[up < 0], -2.0, p, f, deep))
for i, (name, jaw, p, f, own) in enumerate(parts):
    print(name, len(p), 'corners', len(f), 'triangles')
    out[f'part{i}_v'], out[f'part{i}_t'], out[f'part{i}_own'] = p, f.astype('i4'), own
out['parts'] = np.array([it[0] for it in parts])
out['jaw'] = np.array([it[1] for it in parts])
np.savez(WORK + '/mouth.npz', **out)
