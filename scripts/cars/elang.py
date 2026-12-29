"""Models the helicopter of the police, the Falkstad Elang, an invented one, and writes
assets/cars/elang/model.glb:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -P scripts/cars/elang.py

Its skin is one smooth surface, described by how far any place is from it: a body that is lofted
through cross sections, the housing of the engine, the boom, and a fin with a tunnel for the tail
rotor flow into each other. Windows, their rubber and the gaps around doors are cut out of that
along rounded outlines. Everything else is lofts and tubes. The colours of the police and what is
written on it come later, in crates/assets/src/garage/police.rs, which knows the materials here by
their names. Places are in metres: x to its left, y up from the ground and z ahead."""

import sys
from pathlib import Path

import bpy
import numpy as np

ROOT = Path(__file__).resolve().parent.parent.parent
OUT = ROOT / "assets/cars/elang/model.glb"

pieces = {}


def add(piece, material, places, normals, faces):
    """Adds triangles to a piece. Each of them faces to where its normals point."""
    places, normals, faces = np.asarray(places, float), np.asarray(normals, float), np.asarray(faces, int).reshape(-1, 3)
    a, b, c = (places[faces[:, it]] for it in range(3))
    across = np.cross(b - a, c - a)
    wrong = (across * normals[faces].sum(1)).sum(1) < 0
    faces[wrong] = faces[wrong][:, ::-1]
    known = pieces.setdefault((piece, material), [np.zeros((0, 3)), np.zeros((0, 3)), np.zeros((0, 3), int)])
    count = len(known[0])
    pieces[piece, material] = [np.vstack([known[0], places]), np.vstack([known[1], normals]), np.vstack([known[2], faces + count])]


# How far places are from a surface: less than zero within it.


def smooth_least(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b + (a - b) * h - k * h * (1 - h)


def smooth_most(a, b, k):
    return -smooth_least(-a, -b, k)


def curve(places, values, order=None):
    """A smooth curve through values that never swings beyond them."""
    x, y = np.asarray(places, float), np.asarray(values, float)
    h, d = np.diff(x), np.diff(y) / np.diff(x)
    m = np.zeros_like(y)
    same = d[1:] * d[:-1] > 0
    w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
    m[1:-1][same] = ((w1 + w2) / (w1 / np.where(d[:-1] == 0, 1, d[:-1]) + w2 / np.where(d[1:] == 0, 1, d[1:])))[same]
    m[0], m[-1] = d[0], d[-1]

    def at(t):
        t = np.clip(t, x[0], x[-1])
        i = np.clip(np.searchsorted(x, t) - 1, 0, len(h) - 1)
        s = (t - x[i]) / h[i]
        return ((1 + 2 * s) * (1 - s) ** 2 * y[i] + s * (1 - s) ** 2 * h[i] * m[i] + s * s * (3 - 2 * s) * y[i + 1] + s * s * (s - 1) * h[i] * m[i + 1])

    return at


def loft(stations, tip):
    """A body through cross sections: for each z its top, its lower side, half its width, how
    high its widest place is as a share of its height, and how square it is. Its nose is at `tip`."""
    stations = np.array(sorted(stations, key=lambda it: -it[0]))
    along = np.sqrt(np.maximum(tip - stations[:, 0], 0))
    top, low, wide, belt, square = (curve(along, stations[:, it]) for it in range(1, 6))

    def far(p):
        t = np.sqrt(np.maximum(tip - p[:, 2], 0))
        upper, under, half, n = top(t), low(t), np.maximum(wide(t), 1e-3), square(t)
        middle = under + (upper - under) * belt(t)
        high = np.maximum(np.where(p[:, 1] > middle, upper - middle, middle - under), 1e-3)
        share = ((np.abs(p[:, 0]) / half) ** n + (np.abs(p[:, 1] - middle) / high) ** n) ** (1 / n)
        far = (share - 1) * np.minimum(half, high)
        return np.where(p[:, 2] > tip, np.maximum(far, p[:, 2] - tip), far)

    return far


NOSE = 2.95
BODY = [
    # z, top, low, half width, belt, squareness
    (2.95, 1.00, 0.97, 0.005, 0.5, 2.0),
    (2.88, 1.165, 0.835, 0.215, 0.48, 2.1),
    (2.72, 1.315, 0.735, 0.375, 0.46, 2.2),
    (2.45, 1.505, 0.655, 0.525, 0.44, 2.3),
    (2.10, 1.720, 0.600, 0.650, 0.43, 2.4),
    (1.75, 1.895, 0.570, 0.735, 0.43, 2.5),
    (1.35, 2.020, 0.553, 0.795, 0.43, 2.6),
    (0.90, 2.090, 0.548, 0.830, 0.43, 2.7),
    (0.30, 2.115, 0.548, 0.840, 0.43, 2.75),
    (-0.35, 2.110, 0.560, 0.820, 0.44, 2.7),
    (-0.90, 2.095, 0.630, 0.750, 0.47, 2.55),
    (-1.45, 2.075, 0.820, 0.620, 0.50, 2.4),
    (-2.00, 2.055, 1.065, 0.475, 0.50, 2.25),
    (-2.55, 2.045, 1.255, 0.360, 0.50, 2.1),
    (-3.20, 2.040, 1.390, 0.290, 0.50, 2.0),
    (-4.20, 2.045, 1.520, 0.235, 0.50, 2.0),
    (-5.20, 2.055, 1.625, 0.190, 0.50, 2.0),
    (-6.10, 2.060, 1.710, 0.150, 0.50, 2.0),
]
HOUSING = [
    (0.92, 2.08, 2.04, 0.01, 0.5, 2.2),
    (0.78, 2.235, 1.9, 0.220, 0.3, 2.3),
    (0.45, 2.405, 1.8, 0.345, 0.3, 2.4),
    (0.00, 2.525, 1.8, 0.425, 0.3, 2.5),
    (-0.60, 2.565, 1.8, 0.455, 0.3, 2.6),
    (-1.20, 2.535, 1.8, 0.440, 0.3, 2.6),
    (-1.80, 2.440, 1.8, 0.385, 0.3, 2.5),
    (-2.35, 2.310, 1.8, 0.300, 0.3, 2.4),
    (-2.90, 2.170, 1.85, 0.200, 0.3, 2.2),
    (-3.35, 2.050, 1.95, 0.060, 0.3, 2.0),
]
# The middle of the tunnel around the tail rotor, as z and y, and how large that is.
TUNNEL, HOLE = np.array([-6.02, 1.88]), 0.50


def polygon(q, corners, round_by):
    """How far places on a plane are from an outline with round corners."""
    v = np.asarray(corners, float)
    least, sign = np.full(len(q), 1e9), np.ones(len(q))
    for a, b in zip(v, np.roll(v, 1, 0)):
        e, w = b - a, q - a
        t = np.clip((w @ e) / (e @ e), 0, 1)
        off = w - t[:, None] * e
        least = np.minimum(least, (off * off).sum(1))
        c1, c2, c3 = q[:, 1] >= a[1], q[:, 1] < b[1], e[0] * w[:, 1] > e[1] * w[:, 0]
        sign = np.where((c1 & c2 & c3) | (~c1 & ~c2 & ~c3), -sign, sign)
    return sign * np.sqrt(least) - round_by


def fin(p):
    q = p[:, [2, 1]]
    off = q - TUNNEL
    around = np.hypot(off[:, 0], off[:, 1])
    upper = polygon(q, [(-5.66, 2.20), (-6.42, 3.06), (-6.84, 3.06), (-6.62, 2.05), (-6.3, 1.9)], 0.05)
    lower = polygon(q, [(-5.75, 1.55), (-6.22, 1.08), (-6.58, 1.08), (-6.60, 1.80)], 0.05)
    outline = smooth_least(smooth_least(around - 0.69, upper, 0.16), lower, 0.14)
    # Thick around the tunnel, and thin at its ends.
    near = np.clip((1.02 - around) / 0.46, 0, 1)
    thick = 0.050 + 0.115 * near * near * (3 - 2 * near)
    edge = 0.15
    side = np.sqrt(np.maximum(1 + outline / edge, 0) ** 2 + (p[:, 0] / thick) ** 2) - 1
    return smooth_most(side * np.minimum(edge, thick), HOLE - around, 0.045)


body, housing = loft(BODY, NOSE), loft(HOUSING, 0.92)


def skin(p):
    # The boom ends in the fin, ahead of its tunnel.
    whole = np.maximum(smooth_least(body(p), housing(p), 0.10), TUNNEL[0] + HOLE - 0.02 - p[:, 2])
    return np.where(p[:, 2] < -4.6, smooth_least(whole, fin(p), 0.09), whole)


def slope(far, p, by=2e-3):
    return np.stack([(far(p + by * axis) - far(p - by * axis)) / (2 * by) for axis in np.eye(3)], 1)


def onto(far, p, times=5):
    for _ in range(times):
        g = slope(far, p)
        p = p - np.clip(far(p) / np.maximum((g * g).sum(1), 1e-3), -0.03, 0.03)[:, None] * g
    return p


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def surface(far, low, high, step):
    """The surface where that is zero, as places and triangles."""
    axes = [np.arange(a, b + step, step) for a, b in zip(low, high)]
    shape = tuple(len(it) for it in axes)
    grid = np.stack(np.meshgrid(*axes, indexing="ij"), -1).reshape(-1, 3)
    value = np.concatenate([far(it) for it in np.array_split(grid, max(1, len(grid) // 400_000))]).reshape(shape)
    inside = value < 0
    corners = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    cut = lambda a, c: a[tuple(slice(o, n - 1 + o) for o, n in zip(c, shape))]
    count = sum(cut(inside, c).astype(int) for c in corners)
    cells = (count > 0) & (count < 8)
    where = np.argwhere(cells)
    number = np.full(cells.shape, -1)
    number[cells] = np.arange(len(where))
    total, hits = np.zeros((len(where), 3)), np.zeros(len(where))
    for a in corners:
        for axis in range(3):
            if a[axis]:
                continue
            b = tuple(1 if it == axis else a[it] for it in range(3))
            va, vb = (value[tuple((where + np.array(c)).T)] for c in (a, b))
            crosses = (va < 0) != (vb < 0)
            t = np.where(crosses, va / np.where(crosses, va - vb, 1), 0)
            spot = where + np.array(a) + t[:, None] * np.eye(3)[axis]
            total[crosses] += spot[crosses]
            hits += crosses
    places = np.asarray(low) + total / hits[:, None] * step
    faces = []
    for axis in range(3):
        one, two = (axis + 1) % 3, (axis + 2) % 3
        a = inside[tuple(slice(0, n - 1) if it == axis else slice(1, n - 1) for it, n in enumerate(shape))]
        b = inside[tuple(slice(1, n) if it == axis else slice(1, n - 1) for it, n in enumerate(shape))]
        edges = np.argwhere(a != b)
        edges[:, one] += 1
        edges[:, two] += 1
        def cell(i, j):
            at = edges.copy()
            at[:, one] -= i
            at[:, two] -= j
            return number[tuple(at.T)]
        q = np.stack([cell(1, 1), cell(0, 1), cell(0, 0), cell(1, 0)], 1)
        faces += [q[:, [0, 1, 2]], q[:, [0, 2, 3]]]
    return onto(far, places), np.concatenate(faces)


def divide(places, faces, value):
    """Cuts triangles along the line where a value of each place is zero."""
    value = np.where(np.abs(value) < 1e-5, 1e-5, value)
    sign = value > 0
    known, new, extra = {}, [], []
    mixed = sign[faces].any(1) & ~sign[faces].all(1)

    def between(a, b):
        key = (min(a, b), max(a, b))
        if key not in known:
            t = value[a] / (value[a] - value[b])
            known[key] = len(places) + len(extra)
            extra.append(places[a] + (places[b] - places[a]) * t)
        return known[key]

    for face in faces[mixed]:
        lone = [it for it in range(3) if sign[face[it]] != sign[face[(it + 1) % 3]] and sign[face[it]] != sign[face[(it + 2) % 3]]][0]
        a, b, c = face[lone], face[(lone + 1) % 3], face[(lone + 2) % 3]
        ab, ac = between(a, b), between(a, c)
        new += [(a, ab, ac), (ab, b, c), (ab, c, ac)]
    faces = np.concatenate([faces[~mixed], np.array(new, int).reshape(-1, 3)])
    return (np.vstack([places, extra]) if extra else places), faces


def rounded(q, corners, by):
    """An outline whose corners are round within it."""
    middle = np.mean(corners, 0)
    inner = [middle + (np.asarray(it) - middle) * (1 - by / np.maximum(np.linalg.norm(np.asarray(it) - middle), 1e-6) * 1.25) for it in corners]
    return polygon(q, inner, by)


def side(p):
    return p[:, [2, 1]]


def front_window(p):
    return np.maximum(rounded(side(p), [(0.43, 1.17), (1.93, 1.075), (1.40, 1.86), (1.20, 1.945), (0.43, 1.965)], 0.075), 0.25 - np.abs(p[:, 0]))


def rear_window(p):
    return np.maximum(rounded(side(p), [(0.27, 1.17), (0.27, 1.965), (-0.42, 1.950), (-0.72, 1.80), (-0.76, 1.24)], 0.075), 0.25 - np.abs(p[:, 0]))


def screen(p):
    """Both halves of the glass ahead: ahead of the pillar beside the doors, and above the nose."""
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    way = unit(np.array([1.93 - 1.40, 1.075 - 1.86]))
    pillar = 0.115 - ((z - 1.93) * -way[1] + (y - 1.075) * way[0])
    sill = 1.205 + 0.075 * (2.6 - z) - y
    roof = (1.285 - z) * 0.8 + (y - 2.03) * 0.3
    far = smooth_most(smooth_most(pillar, sill, 0.10), roof, 0.10)
    return smooth_most(far, 0.032 - x, 0.05)


def chin(p):
    x = np.abs(p[:, 0])
    q = np.stack([x, p[:, 1]], 1)
    return np.maximum(rounded(q, [(0.085, 0.80), (0.085, 1.02), (0.40, 1.03), (0.47, 0.90), (0.36, 0.765)], 0.05), 2.05 - p[:, 2])


def front_door(p):
    return np.where(np.abs(p[:, 0]) > 0.25, rounded(side(p), [(0.35, 0.68), (1.60, 0.72), (2.10, 0.98), (2.02, 1.12), (1.44, 1.93), (1.22, 2.03), (0.35, 2.045)], 0.06), 1.0)


def rear_door(p):
    return np.where(np.abs(p[:, 0]) > 0.25, rounded(side(p), [(0.345, 0.68), (0.345, 2.045), (-0.46, 2.03), (-0.82, 1.86), (-0.86, 0.86), (-0.72, 0.69)], 0.06), 1.0)


def gaps(p):
    """How far it is to the edge of a door."""
    return np.minimum(np.abs(front_door(p)), np.abs(rear_door(p))) - 0.0045


def box(q, middle, half, by):
    d = np.abs(q - np.asarray(middle)) - np.asarray(half) + by
    return np.minimum(d.max(1), 0) + np.hypot(np.maximum(d[:, 0], 0), np.maximum(d[:, 1], 0)) - by


def handles(p):
    q = side(p)
    far = np.minimum(box(q, (0.56, 1.045), (0.085, 0.022), 0.02), box(q, (0.14, 1.045), (0.085, 0.022), 0.02))
    return np.where(np.abs(p[:, 0]) > 0.4, far, 1.0)


def grilles(p):
    """Where the engine takes its air, and where it lets out what is warm."""
    q = side(p)
    intake = rounded(q, [(0.36, 2.215), (0.30, 2.36), (-0.22, 2.40), (-0.22, 2.215)], 0.04)
    slats = np.minimum.reduce([box(q, (-1.42 + 0.025 * it, 2.20 + 0.052 * it), (0.30 - 0.02 * it, 0.0155), 0.012) for it in range(4)])
    return np.where((np.abs(p[:, 0]) > 0.10) & (p[:, 1] > 2.12), np.minimum(intake, slats), 1.0)


WINDOWS = [("glass", front_window), ("glass", screen), ("glass", chin), ("film", rear_window)]


def windows(p):
    return np.minimum.reduce([it(p) for _, it in WINDOWS])


def share_out(places, faces, normals_of, piece, classes):
    """Hands every triangle to the first material whose outline it lies in."""
    middle = places[faces].mean(1)
    left = np.ones(len(faces), bool)
    for material, inside in classes:
        own = left & (inside(middle) if inside else True)
        left &= ~own
        used, index = np.unique(faces[own], return_inverse=True)
        if material and len(used):
            add(piece, material, places[used], normals_of(places[used]), index.reshape(-1, 3))


def shell():
    step = 0.028
    low, high = np.array([-0.952, 0.42, -7.0]), np.array([0.95, 3.16, 3.02])
    places, faces = surface(skin, low, high, step)
    print("skin", len(faces))
    normals = lambda p: unit(slope(skin, p))
    frame = 0.021
    # The gaps are narrower than any triangle, which are cut along their middle first.
    cuts = [windows, lambda p: windows(p) - frame, front_door, rear_door, gaps, handles, grilles]
    outer = places, faces
    for value in cuts:
        outer = divide(*outer, value(outer[0]))
        outer = onto(skin, outer[0], 2), outer[1]
    lofts = [(material, lambda p, it=it: it(p) < 0) for material, it in WINDOWS]
    tunnel = lambda p: (np.hypot(p[:, 2] - TUNNEL[0], p[:, 1] - TUNNEL[1]) < HOLE + 0.012) & (np.abs(p[:, 0]) < 0.13)
    share_out(*outer, normals, "Skin", lofts + [
        ("rubber", lambda p: windows(p) < frame),
        ("gap", lambda p: gaps(p) < 0),
        ("grip", lambda p: handles(p) < 0),
        ("grille", lambda p: grilles(p) < 0),
        ("tunnel", tunnel),
        ("paint", None),
    ])
    # What one sees of it from within, a little behind it.
    deep = 0.035
    inner = lambda p: body(p) + deep
    cabin = surface(inner, np.array([-0.93, 0.5, -1.05]), np.array([0.93, 2.2, 2.98]), 0.05)
    cabin = divide(*cabin, windows(cabin[0]))
    cabin = divide(*cabin, cabin[0][:, 2] + 0.92)
    share_out(*cabin, lambda p: -unit(slope(inner, p)), "Lining", [
        (None, lambda p: (windows(p) < 0) | (p[:, 2] < -0.92)),
        ("lining", None),
    ])


def tube(piece, material, path, radius, sides=10, ends=True, bend=0.0):
    """A tube along places, thinner or thicker along the way if there are several radii."""
    path = np.asarray(path, float)
    if bend:
        for _ in range(4):
            cut = [path[0]]
            for a, b in zip(path, path[1:]):
                cut += [a + (b - a) * 0.25, a + (b - a) * 0.75]
            path = np.array(cut + [path[-1]])
    radius = np.broadcast_to(radius, len(path)) if np.ndim(radius) == 0 else np.interp(np.linspace(0, 1, len(path)), np.linspace(0, 1, len(radius)), radius)
    along = unit(np.gradient(path, axis=0))
    right = unit(np.cross(along[0], [0.31, 0.95, 0.07] if abs(along[0][1]) < 0.9 else [1, 0, 0]))
    rings, normals = [], []
    turns = np.linspace(0, 2 * np.pi, sides, endpoint=False)
    for at, way, r in zip(path, along, radius):
        right = unit(right - way * (right @ way))
        up = np.cross(way, right)
        out = np.cos(turns)[:, None] * right + np.sin(turns)[:, None] * up
        rings.append(at + out * r)
        normals.append(out)
    faces = []
    for ring in range(len(path) - 1):
        for it in range(sides):
            a, b = ring * sides + it, ring * sides + (it + 1) % sides
            faces += [(a, b, b + sides), (a, b + sides, a + sides)]
    add(piece, material, np.concatenate(rings), np.concatenate(normals), faces)
    if ends:
        for ring, way in ((0, -along[0]), (-1, along[-1])):
            add(piece, material, rings[ring], np.tile(way, (sides, 1)), [(0, it, it + 1) for it in range(1, sides - 1)])


def foil(piece, material, sections, points=9, square=False):
    """A wing through sections: the middle of each, half its chord, half its thickness, and which
    way its nose and its upper side point."""
    t = np.linspace(0, np.pi, points)
    # Round ahead, and sharp behind.
    x = np.cos(t)
    y = np.sin(t) * (0.42 + 0.58 * np.clip(0.5 + 0.5 * x, 0, 1) ** 0.55)
    outline = np.concatenate([np.stack([x, y], 1), np.stack([x, -y], 1)[-2:0:-1]])
    rings = []
    for middle, chord, thick, nose, up in sections:
        nose, up = unit(np.asarray(nose, float)), unit(np.asarray(up, float))
        rings.append(np.asarray(middle, float) + outline[:, :1] * chord * nose + outline[:, 1:] * thick * up)
    rings = np.array(rings)
    count = len(outline)
    along = np.gradient(rings, axis=0)
    around = np.roll(rings, -1, 1) - np.roll(rings, 1, 1)
    normals = unit(np.cross(along, around))
    outward = rings - rings.mean(1, keepdims=True)
    normals *= np.where((normals * outward).sum(-1, keepdims=True) < 0, -1, 1)
    faces = []
    for ring in range(len(rings) - 1):
        for it in range(count):
            a, b = ring * count + it, ring * count + (it + 1) % count
            faces += [(a, b, b + count), (a, b + count, a + count)]
    add(piece, material, rings.reshape(-1, 3), normals.reshape(-1, 3), faces)
    for ring, inward in ((0, 1), (-1, -2)):
        way = unit(rings[ring].mean(0) - rings[inward].mean(0))
        add(piece, material, rings[ring], np.tile(way, (count, 1)), [(0, it, it + 1) for it in range(1, count - 1)])


def blob(piece, material, far, low, high, step, cut=None):
    places, faces = surface(far, np.asarray(low, float), np.asarray(high, float), step)
    if cut:
        places, faces = divide(places, faces, cut[1](places))
        share_out(places, faces, lambda p: unit(slope(far, p)), piece, [(cut[0], lambda p: cut[1](p) < 0), (material, None)])
    else:
        add(piece, material, places, unit(slope(far, places)), faces)


def capsule(p, a, b, r, r2=None):
    a, b = np.asarray(a, float), np.asarray(b, float)
    t = np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
    return np.linalg.norm(p - a - t[:, None] * (b - a), axis=1) - (r + (0 if r2 is None else (r2 - r) * t))


def brick(p, middle, half, by):
    d = np.abs(p - np.asarray(middle)) - np.asarray(half) + by
    return np.minimum(d.max(1), 0) + np.linalg.norm(np.maximum(d, 0), axis=1) - by


def cockpit():
    for x in (-0.36, 0.36):
        # Leaning back a little, with their feet at the pedals and a hand at the stick.
        mirror = np.sign(x)
        def pilot(p, x=x, mirror=mirror):
            q = p - np.array([x, 0, 0])
            far = capsule(q, (0, 1.06, 0.60), (0, 1.40, 0.55), 0.150, 0.165)
            far = smooth_least(far, capsule(q, (-0.17, 1.455, 0.55), (0.17, 1.455, 0.55), 0.075), 0.08)
            far = smooth_least(far, capsule(q, (0, 1.50, 0.56), (0, 1.60, 0.58), 0.060), 0.05)
            for s in (-1, 1):
                far = smooth_least(far, capsule(q, (0.09 * s, 0.98, 0.66), (0.13 * s, 1.04, 1.13), 0.088, 0.066), 0.05)
                far = smooth_least(far, capsule(q, (0.13 * s, 1.04, 1.13), (0.12 * s, 0.70, 1.44), 0.062, 0.050), 0.04)
                far = smooth_least(far, capsule(q, (0.12 * s, 0.68, 1.44), (0.12 * s, 0.72, 1.62), 0.045), 0.03)
                far = smooth_least(far, capsule(q, (0.21 * s, 1.44, 0.56), (0.27 * s, 1.19, 0.68), 0.057, 0.048), 0.05)
                hand = (0.04 * s, 1.17, 0.98) if s * mirror < 0 else (0.25 * s, 1.03, 0.93)
                far = smooth_least(far, capsule(q, (0.27 * s, 1.19, 0.68), hand, 0.046, 0.040), 0.04)
            return far
        blob("Pilots", "uniform", pilot, (x - 0.42, 0.58, 0.32), (x + 0.42, 1.68, 1.74), 0.034)
        middle = np.array([x, 1.705, 0.600])
        def helmet(p, middle=middle):
            q = (p - middle) / np.array([0.118, 0.140, 0.146])
            r = np.linalg.norm(q, axis=1)
            shell = (r - 1) * 0.12
            ears = np.minimum(capsule(p, middle + [0.105, -0.035, 0.0], middle + [0.122, -0.035, 0.0], 0.045), capsule(p, middle - [0.105, 0.035, 0.0], middle - [0.122, 0.035, 0.0], 0.045))
            return smooth_least(shell, ears, 0.02)
        visor = lambda p, middle=middle: polygon((p - middle)[:, [2, 1]], [(0.045, 0.055), (0.30, 0.040), (0.30, -0.115), (0.075, -0.085)], 0.008)
        blob("Pilots", "helmet", helmet, middle - 0.2, middle + 0.2, 0.024, ("visor", visor))
        seat = lambda p, x=x: np.minimum(np.minimum(
            brick(p, (x, 0.890, 0.70), (0.225, 0.070, 0.25), 0.05),
            brick((p - np.array([x, 1.22, 0.385])) @ np.array([[1, 0, 0], [0, 0.985, -0.17], [0, 0.17, 0.985]]), (0, 0, 0), (0.215, 0.37, 0.060), 0.05)),
            brick(p, (x, 1.70, 0.33), (0.125, 0.095, 0.05), 0.04))
        blob("Seats", "seat", seat, (x - 0.28, 0.76, 0.18), (x + 0.28, 1.86, 1.02), 0.04)
        tube("Seats", "dark", [(x, 0.62, 0.98), (x, 0.95, 1.00), (x, 1.20, 0.985)], 0.014, 8, bend=1)
    bench = lambda p: np.minimum(brick(p, (0, 0.88, -0.40), (0.62, 0.080, 0.25), 0.05), brick(p, (0, 1.28, -0.70), (0.60, 0.36, 0.070), 0.05))
    blob("Seats", "seat", bench, (-0.7, 0.72, -0.85), (0.7, 1.72, -0.08), 0.05)
    panel = lambda p: smooth_least(
        smooth_most(brick(p, (0, 1.10, 1.88), (0.47, 0.150, 0.16), 0.07), -(p[:, 2] - 1.70) - 0.5 * (p[:, 1] - 1.10), 0.03),
        brick(p, (0, 0.86, 1.72), (0.13, 0.26, 0.22), 0.05), 0.08)
    screens = lambda p: np.where(p[:, 2] < 1.80, np.minimum.reduce([box(p[:, [0, 1]], (x, 1.105), (0.088, 0.072), 0.012) for x in (-0.32, -0.11, 0.11, 0.32)]), 1.0)
    blob("Seats", "dark", panel, (-0.55, 0.55, 1.44), (0.55, 1.32, 2.10), 0.03, ("screen", screens))
    # The floor, and the wall behind the bench.
    z = np.linspace(-0.94, 2.62, 24)
    half = np.array([max(np.interp(0, *zip(*sorted((float(body(np.array([[x, 0.665, at]]))[0]) + 0.045, x) for x in np.linspace(0, 0.9, 60)))), 0.0) for at in z])
    places = np.concatenate([np.stack([s * half, np.full(24, 0.665), z], 1) for s in (-1, 1)])
    add("Lining", "floor", places, np.tile([0, 1, 0], (48, 1)), [t for it in range(23) for t in ((it, it + 1, it + 25), (it, it + 25, it + 24))])
    turns = np.linspace(0, 2 * np.pi, 48, endpoint=False)
    ring = []
    for turn in turns:
        way = np.array([np.cos(turn), np.sin(turn), 0])
        far = np.linspace(0.05, 1.2, 240)
        values = body(np.array([0, 1.35, -0.91]) + far[:, None] * way) + 0.030
        ring.append(np.array([0, 1.35, -0.91]) + way * far[np.argmax(values > 0)])
    add("Lining", "lining", ring, np.tile([0, 0, 1], (48, 1)), [(0, it, it + 1) for it in range(1, 47)])


MAST = np.array([0.0, 0.0, -0.10])
TOP, RADIUS = 3.02, 5.05


def rotors():
    # What stands still: the mast in its cover, and the plate that tilts the blades.
    tube("Skin", "metal", [MAST + [0, 2.40, 0], MAST + [0, 2.99, 0]], 0.052, 14)
    tube("Skin", "dark", [MAST + [0, 2.42, 0], MAST + [0, 2.60, 0], MAST + [0, 2.66, 0]], [0.21, 0.135, 0.10], 18)
    tube("Skin", "metal", [MAST + [0, 2.715, 0], MAST + [0, 2.755, 0]], 0.150, 18)
    for turn in range(4):
        way = np.array([np.cos(np.pi * (0.25 + 0.5 * turn)), 0, np.sin(np.pi * (0.25 + 0.5 * turn))])
        tube("Skin", "metal", [MAST + way * 0.135 + [0, 2.75, 0], MAST + way * 0.185 + [0, 2.985, 0]], 0.010, 6)
    # The hub with a cap, and four blades, which hang down a little.
    tube("Rotor", "dark", [MAST + [0, TOP - 0.055, 0], MAST + [0, TOP + 0.050, 0], MAST + [0, TOP + 0.085, 0]], [0.155, 0.150, 0.075], 20)
    for turn in range(4):
        angle = np.pi * (0.25 + 0.5 * turn) + 0.12
        out = np.array([np.cos(angle), 0, np.sin(angle)])
        nose = np.array([out[2], 0, -out[0]])
        hang = lambda r: 0.05 * (r / RADIUS) - 0.21 * max(r / RADIUS - 0.1, 0) ** 2
        at = lambda r, ahead=0.0: MAST + out * r + nose * ahead + np.array([0, TOP + hang(r), 0])
        tube("Rotor", "metal", [at(0.10), at(0.44)], [0.055, 0.050], 10)
        tube("Rotor", "dark", [at(0.40), at(0.52), at(0.74)], [0.072, 0.078, 0.050], 10)
        lift = lambda r: unit(np.array([0, 1, 0]) + nose * (0.10 - 0.09 * r / RADIUS))
        near = [(0.62, 0.050, 0.030), (0.78, 0.085, 0.029), (0.98, 0.140, 0.023)]
        far = [(r, 0.145, 0.0185) for r in np.linspace(1.3, 4.42, 8)]
        tip = [(4.42, 0.145, 0.0185), (4.74, 0.145, 0.0175), (4.90, 0.128, 0.015), (4.99, 0.094, 0.011), (RADIUS, 0.045, 0.006)]
        section = lambda r, chord, thick: (at(r, -0.04 + (chord - 0.145) * 0.8 if r > 4.8 else -0.04), chord, thick, nose, lift(r))
        foil("Rotor", "blade", [section(*it) for it in near + far])
        foil("Rotor", "tips", [section(*it) for it in tip])
    # The fan in the fin: ten blades around a hub, which three struts hold.
    middle = np.array([0.0, TUNNEL[1], TUNNEL[0]])
    tube("Tail rotor", "metal", [middle - [0.055, 0, 0], middle + [0.040, 0, 0], middle + [0.075, 0, 0]], [0.125, 0.120, 0.055], 18)
    for turn in range(10):
        angle = 2 * np.pi * turn / 10
        out, round_ = np.array([0, np.sin(angle), np.cos(angle)]), np.array([0, np.cos(angle), -np.sin(angle)])
        sections = [(middle + out * r, chord, thick, unit(round_ + np.array([lean, 0, 0])), unit(np.array([1, 0, 0]) - round_ * lean))
                    for r, chord, thick, lean in ((0.10, 0.034, 0.013, 0.65), (0.22, 0.048, 0.010, 0.55), (0.36, 0.050, 0.008, 0.42), (0.482, 0.046, 0.006, 0.32))]
        foil("Tail rotor", "fan", sections, 6)
    tube("Skin", "dark", [middle + [-0.13, 0, 0], middle + [-0.062, 0, 0]], [0.085, 0.120], 16)
    for turn in range(3):
        angle = 2 * np.pi * (turn / 3 + 0.08)
        out = np.array([0, np.sin(angle), np.cos(angle)])
        tube("Skin", "dark", [middle + [-0.095, 0, 0], middle + out * (HOLE + 0.03) + [-0.095, 0, 0]], 0.018, 8, ends=False)
    # Where a turning rotor is only a blur: rings around it, whose texture coordinates say where
    # on the disc a place is.
    for piece, at, right, up, radius, cone in (
        ("Disc", MAST + [0, TOP + 0.02, 0], np.array([1, 0, 0]), np.array([0, 0, 1]), RADIUS + 0.02, 0.24),
        ("Tail disc", middle + [0.01, 0, 0], np.array([0, 0, 1]), np.array([0, 1, 0]), 0.485, 0.0),
    ):
        way = np.cross(up, right)
        sides, shares = 64, (0.0, 0.25, 0.55, 0.80, 1.0)
        turns = np.linspace(0, 2 * np.pi, sides, endpoint=False)
        spots = [at + right * np.cos(t) * s * radius + up * np.sin(t) * s * radius + np.array([0, 1, 0]) * cone * s * s for s in shares[1:] for t in turns]
        faces = [(0, 1 + it, 1 + (it + 1) % sides) for it in range(sides)]
        for ring in range(len(shares) - 2):
            for it in range(sides):
                a, b = 1 + ring * sides + it, 1 + ring * sides + (it + 1) % sides
                faces += [(a, b, b + sides), (a, b + sides, a + sides)]
        add(piece, "whirl", [at] + spots, np.tile(way if way[1] >= 0 and way[0] >= 0 else -way, (1 + len(spots), 1)), faces)


def outside():
    for s in (-1, 1):
        # A skid that curves up ahead, and the two bars that hold both.
        x = 1.02
        tube("Skin", "skid", [(s * x, 0.052, -1.42), (s * x, 0.050, -1.2), (s * x, 0.050, 0.4), (s * x, 0.050, 1.72), (s * x, 0.075, 2.05), (s * x, 0.270, 2.34)], 0.045, 12, bend=1)
        for z in (-0.52, 1.18):
            tube("Skin", "skid", [(s * x, 0.055, z), (s * (x - 0.03), 0.20, z), (s * 0.80, 0.50, z), (s * 0.42, 0.615, z), (0, 0.63, z)], [0.036, 0.036, 0.038, 0.042, 0.044], 12, ends=False, bend=1)
            tube("Skin", "dark", [(s * x, 0.050, z - 0.075), (s * x, 0.050, z + 0.075)], 0.058, 12)
        # A step below the doors.
        tube("Skin", "dark", [(s * 1.0, 0.33, 0.22), (s * 1.0, 0.33, 0.98)], 0.018, 8)
        for z in (0.28, 0.92):
            tube("Skin", "dark", [(s * 1.0, 0.33, z), (s * 0.72, 0.60, z)], 0.013, 8)
        # The stabiliser, with a small fin at its end.
        up = np.array([0, 1, 0])
        ahead = np.array([0, 0, 1])
        foil("Skin", "paint", [((s * w, 1.86 + 0.02 * w, -4.70 - 0.07 * w), chord, thick, ahead, up) for w, chord, thick in ((0.05, 0.225, 0.030), (0.45, 0.215, 0.027), (0.85, 0.203, 0.024), (1.24, 0.192, 0.021))], 11)
        aside = np.array([s, 0, 0])
        foil("Skin", "paint", [((s * (1.245 + lean), y, z), chord, thick, ahead, aside) for y, z, chord, thick, lean in (
            (1.50, -4.93, 0.115, 0.010, -0.02), (1.56, -4.89, 0.155, 0.016, -0.01), (1.76, -4.80, 0.215, 0.021, 0.0), (1.90, -4.79, 0.225, 0.022, 0.0), (2.10, -4.86, 0.200, 0.020, 0.0), (2.30, -4.98, 0.155, 0.016, 0.01), (2.36, -5.02, 0.110, 0.010, 0.015))], 11)
    # The exhaust, bent up and back.
    tube("Skin", "exhaust", [(0, 2.36, -1.62), (0, 2.44, -1.98), (0, 2.51, -2.24), (0, 2.60, -2.46)], [0.150, 0.146, 0.138, 0.140], 18, ends=False)
    tube("Skin", "soot", [(0, 2.57, -2.38), (0, 2.45, -2.02)], [0.128, 0.120], 18)
    # Blades that cut wires, above and below its nose.
    foil("Skin", "dark", [((0, y, z), chord, 0.008, (0, 0.25, 1), (1, 0, 0)) for y, z, chord in ((2.02, 1.18, 0.085), (2.17, 1.12, 0.06), (2.31, 1.07, 0.028))], 6)
    foil("Skin", "dark", [((0, y, z), chord, 0.008, (0, -0.25, 1), (1, 0, 0)) for y, z, chord in ((0.60, 1.98, 0.085), (0.45, 1.92, 0.06), (0.32, 1.87, 0.028))], 6)
    # Aerials.
    for at, up, high in (((0, 2.02, -3.35), 1, 0.30), ((0, 1.46, -3.55), -1, 0.24)):
        at = np.array(at)
        foil("Skin", "dark", [(at + [0, up * high * h, -0.35 * high * h], chord * high, 0.010, (0, 0, 1), (1, 0, 0)) for h, chord in ((-0.1, 0.30), (0.6, 0.22), (1.0, 0.13))], 6)
    # The probe at its nose that feels how fast it is.
    tube("Skin", "metal", [(0.20, 0.80, 2.74), (0.20, 0.785, 3.02)], 0.010, 8)
    # Below the nose: a search light that looks ahead and down, and a ball with cameras.
    way = unit(np.array([0, -0.66, 0.75]))
    lamp = np.array([0.31, 0.445, 1.62])
    tube("Skin", "dark", [lamp + [0, 0.17, -0.02], lamp], 0.045, 10)
    tube("Skin", "dark", [lamp - way * 0.150, lamp - way * 0.115, lamp + way * 0.02, lamp + way * 0.125, lamp + way * 0.140], [0.075, 0.118, 0.137, 0.140, 0.147], 22)
    tube("Search light", "lens", [lamp + way * 0.138, lamp + way * 0.146], 0.127, 22)
    eye = np.array([-0.31, 0.420, 1.62])
    tube("Skin", "dark", [eye + [0, 0.20, 0], eye + [0, 0.09, 0]], [0.080, 0.095], 16)
    ball = lambda p: np.linalg.norm(p - eye, axis=1) - 0.130
    lens = lambda p: np.minimum(box((p - eye)[:, [0, 1]], (0.045, -0.025), (0.042, 0.042), 0.04), box((p - eye)[:, [0, 1]], (-0.055, -0.015), (0.026, 0.026), 0.024)) + np.where(p[:, 2] < eye[2], 1.0, 0.0)
    blob("Skin", "dark", ball, eye - 0.17, eye + 0.17, 0.026, ("screen", lens))


def export():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    materials = {}
    total = 0
    for (piece, material), (places, normals, faces) in pieces.items():
        if material not in materials:
            materials[material] = bpy.data.materials.new(material)
            materials[material].use_nodes = True
        mesh = bpy.data.meshes.new(f"{piece}.{material}")
        # Blender's z points up. The exporter turns that into y again.
        turned = lambda v: np.stack([v[:, 0], -v[:, 2], v[:, 1]], 1)
        mesh.from_pydata(turned(places).tolist(), [], faces.tolist())
        mesh.materials.append(materials[material])
        mesh.shade_smooth()
        mesh.normals_split_custom_set_from_vertices(turned(normals).tolist())
        thing = bpy.data.objects.new(f"{piece}.{material}", mesh)
        bpy.context.scene.collection.objects.link(thing)
        total += len(faces)
        print(f"{piece:14} {material:10} {len(faces):6} triangles")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(OUT), export_format="GLB", export_yup=True, export_normals=True, export_texcoords=False, export_animations=False)
    print(total, "triangles,", OUT.stat().st_size, "bytes")


shell()
cockpit()
rotors()
outside()
if "--no-export" not in sys.argv:
    export()
