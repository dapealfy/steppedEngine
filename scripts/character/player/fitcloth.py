"""Pulls one of the garments from Tripo onto the body at rest. Its openings go where those of the old
clothes are, its broad shape goes to theirs, and what is finer than a hand stays as it is: the
folds. The shorts come first, since the shirt hangs over them.

    fitcloth.py -- shorts|shirt

Reads clothes/NAME/light.npz, dress.npz, rig_wide.npz and old.npz, writes clothes/NAME/fit.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from places import WORK

name = sys.argv[-1]
t0 = time.time()
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))
Z = np.load(f'{WORK}/clothes/{name}/light.npz')
v0, t, li = (Z['v'].astype('f8'), Z['t'], Z['lining'])
n = len(v0)
old = np.load(WORK + '/dress.npz')
k = next(
    (i for i in range(int(old['count'])) if str(old[f'{i}_kind']) == dict(shirt='jersey', shorts='twill')[name])
)
_, first, one = np.unique(
    np.round(old[f'{k}_v'] * 200000.0).astype('i8'), axis=0, return_index=True, return_inverse=True
)
q0 = old[f'{k}_v'][first]
T = one.ravel()[old[f'{k}_t']]
T = T[(T[:, 0] != T[:, 1]) & (T[:, 1] != T[:, 2]) & (T[:, 2] != T[:, 0])]
R = np.load(WORK + '/rig_wide.npz')
K = np.load(WORK + '/old.npz')
names = [str(x) for x in K['names']]
bv, bt, W = (R['v'].astype('f8'), R['t'], R['W'].astype('f8'))
arm = W[:, [i for i, x in enumerate(names) if 'Arm' in x or 'Hand' in x]].sum(1)
whole = BVHTree.FromPolygons(bv.tolist(), bt.tolist())


def normals(p, t):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    return unit(np.stack([sum((np.bincount(t[:, a], f[:, c], len(p)) for a in range(3))) for c in range(3)], 1))


def loops(edges):
    """Edges, or pairs of anything, that hang together."""
    ids, e = np.unique(edges, return_inverse=True)
    e = e.reshape(-1, 2)
    p = np.arange(len(ids))
    while True:
        m = np.minimum(p[e[:, 0]], p[e[:, 1]])
        q = p.copy()
        np.minimum.at(q, e[:, 0], m)
        np.minimum.at(q, e[:, 1], m)
        q = q[q]
        if (q == p).all():
            break
        p = q
    return [ids[p == i] for i in np.unique(p)]


e, c = np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0, return_counts=True)
old_rims = [q0[l] for l in loops(e[c == 1]) if len(l) > 12]
E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
if name == 'shirt':
    # the lining begins where the cloth turns inwards
    x, y, z = v0.T
    l = np.clip((z / z.max() * 40).astype(int), 0, 39)
    yc = np.array([(y[l == i].min() + y[l == i].max()) / 2 if (l == i).any() else 0 for i in range(40)])
    yc = np.convolve(np.pad(yc, 2, 'edge'), np.ones(5) / 5, 'valid')
    w = np.clip((z - 0.62) / 0.2, 0, 1)
    way = unit(np.stack([x * (1 - 0.75 * w), y - yc[l], np.maximum(z - 0.74, 0) * 1.2], 1))
    f = (way * normals(v0, t)).sum(1)
    q = v0[li > 0.5]
    far = np.concatenate([np.sqrt(((v0[i:i + 512, None] - q[None]) ** 2).sum(2).min(1)) for i in range(0, n, 512)])
    new_ = np.where(f < -0.2, 1.0, np.where(f > 0.3, 0.0, li))
    new_ = np.where(far < 0.03, new_, li)
    dg = np.maximum(np.bincount(E.ravel(), minlength=n), 1)
    k = 0.5 * new_ + 0.5 * (np.bincount(E[:, 0], new_[E[:, 1]], n) + np.bincount(E[:, 1], new_[E[:, 0]], n)) / dg
    print('lining: corners', int((li > 0.5).sum()), '->', int((k > 0.5).sum()))
    li = (k > 0.5).astype('f4')
a = li > 0.5
cross = a[E[:, 0]] != a[E[:, 1]]
mid = np.full(len(E), -1)
mid[cross] = np.arange(cross.sum())
key = {tuple(x): i for x, i in zip(E[cross].tolist(), range(cross.sum()))}
pairs = []
for tri in t[a[t].any(1) & (~a[t]).any(1)].tolist():
    h = [
        key[tuple(sorted(x))] for x in ((tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0]))
        if tuple(sorted(x)) in key
    ]
    pairs.append(h[:2])
points = (v0[E[cross][:, 0]] + v0[E[cross][:, 1]]) / 2
rims = [points[l] for l in loops(np.array(pairs)) if len(l) > 25]
scale = dict(shirt=0.62, shorts=0.43)[name]
low = dict(shirt=0.895, shorts=0.625)[name]
lift = lambda p: p * scale + np.array([0, -0.02, low])


def call(r):
    """Which opening it is."""
    m = (r.min(0) + r.max(0)) / 2
    w = np.ptp(r, 0)
    if name == 'shirt':
        return 'neck' if m[2] > 1.38 and abs(m[0]) < 0.05 else 'hem' if m[2] < 1.0 else 'armhole L' if m[0] > 0 else 'armhole R'
    return 'waist' if abs(m[0]) < 0.04 and m[2] > 0.85 else 'leg L' if m[0] > 0 else 'leg R'


def around(p, kind, m=None, count=28):
    """The rim as places at even turns around its middle."""
    m = (p.min(0) + p.max(0)) / 2 if m is None else m
    d = p - m
    g = np.arctan2(d[:, 1], d[:, 2]) if 'arm' in kind else np.arctan2(d[:, 0], -d[:, 1])
    o = np.argsort(g)
    g, p = (g[o], p[o])
    g = np.concatenate([g - 2 * np.pi, g, g + 2 * np.pi])
    p = np.concatenate([p] * 3)
    at = np.arange(count) * 2 * np.pi / count - np.pi
    w = np.exp(-0.5 * ((at[:, None] - g[None]) / 0.09) ** 2) + 1e-09
    return w @ p / w.sum(1, keepdims=True)


# How far below his armpit an armhole ends, and how far its edge stands off his skin, in metres. The old clothes
# were cut so deep there that one looked into a dark hole between his arm and his chest.
BELOW_ARM, AT_ARM = 0.028, 0.0045
trunk = BVHTree.FromPolygons(bv.tolist(), bt[(arm[bt] < 0.5).all(1)].tolist())


def armpit(s):
    """How high up the skin between his arm and his chest is, on his left (1) or his right side (-1)."""
    found = []
    for x in np.arange(0.13, 0.235, 0.003):
        for y in np.arange(-0.03, 0.05, 0.01):
            p = Vector((s * x, y, 1.20))
            inside = whole.ray_cast(p, Vector((0, -1, 0)), 0.5)
            if inside[0] is not None and inside[1].y > 0:
                continue
            hit = whole.ray_cast(p, Vector((0, 0, 1)), 0.25)
            if hit[0] is not None and hit[1].z < 0:
                found.append(hit[0].z)
    return np.percentile(found, 90)


def under_arm(edge, s):
    """An armhole that ends just below the armpit and lies against his chest and his back."""
    low, middle = edge[:, 2].min(), (edge[:, 2].min() + edge[:, 2].max()) / 2
    up = armpit(s) - BELOW_ARM
    print('   armpit at', np.round(up + BELOW_ARM, 3), ': the armhole ends at', np.round(up, 3), 'and not at', np.round(low, 3))
    out = edge.copy()
    lower = np.clip((middle - edge[:, 2]) / (middle - low), 0, 1)
    out[:, 2] = np.where(edge[:, 2] < middle, middle - lower * (middle - up), edge[:, 2])
    for i, p in enumerate(out):
        at, way, _, _ = trunk.find_nearest(Vector(p), 0.08)
        if at is not None:
            out[i] = p + ramp(lower[i], 0.0, 0.5) * (np.array(at) + AT_ARM * np.array(way) - p)
    return out


new = {call(lift(r)): r for r in sorted(rims, key=len)}
was = {call(r): r for r in sorted(old_rims, key=len)}
print(
    name, 'openings', {k: len(r) for k, r in new.items()}, '| old ones',
    {
        k: (len(r), ((r.min(0) + r.max(0)) / 2).round(3).tolist(), np.ptp(r, 0).round(3).tolist()) for k,
        r in was.items()
    }
)
P, Q = ([], [])
for kind, r in new.items():
    a_, b_ = (around(r, kind), around(was[kind], kind))
    if kind == 'hem':
        b_ = (b_ - b_.mean(0)) * [1.03, 1.03, 0.35] + b_.mean(0)
        b_[:, 2] += 0.893 - b_[:, 2].mean()
    if kind.startswith('leg'):
        b_ = (b_ - b_.mean(0)) * [1.1, 1.08, 0.5] + b_.mean(0)
        b_[:, 2] += 0.628 - b_[:, 2].mean()
    if 'arm' in kind:
        b_ = under_arm(b_, 1 if b_[:, 0].mean() > 0 else -1)
    if kind == 'neck':
        for i in range(len(b_)):
            g = i * 2 * np.pi / len(b_) - np.pi
            deg = abs(np.degrees(g))
            if deg > 95:
                z = np.interp(deg, [95, 120, 150, 180], [1.481, 1.487, 1.483, 1.479])
                w = (np.sin(g), -np.cos(g), 0.0)
                h = whole.ray_cast(Vector((0, 0, z)), Vector(w), 0.25)
                b_[i] = np.array(h[0]) + np.array(w) * 0.005
    P.append(a_)
    Q.append(b_)
P, Q = (np.concatenate(P), np.concatenate(Q))


def bend(P, Q, x, stiff=0.0001):
    """The smoothest way to move everything along with some places."""
    r = lambda a, b: np.sqrt(((a[:, None] - b[None]) ** 2).sum(2) + 1e-12)
    A = r(P, P)
    A[np.diag_indices(len(P))] += stiff * 0 - stiff
    L = np.concatenate([P, np.ones((len(P), 1))], 1)
    M = np.block([[A, L], [L.T, np.zeros((4, 4))]])
    s = np.linalg.solve(M, np.concatenate([Q, np.zeros((4, 3))]))
    return r(x, P) @ s[:len(P)] + np.concatenate([x, np.ones((len(x), 1))], 1) @ s[len(P):]


v = bend(P, Q, v0)
print(
    'openings laid, now from', v.min(0).round(3), 'to', v.max(0).round(3), 'rims off mm',
    (np.linalg.norm(bend(P, Q, P) - Q, axis=1).max() * 1000).round(1), f'{time.time() - t0:.0f}s'
)


# So far off his skin a shirt that clings lies around his waist, in metres.
CLINGS = 0.010
# The broad shape.
tree = BVHTree.FromPolygons(q0.tolist(), T.tolist())
tn = normals(q0, T)


def nearest(tree, q, far):
    at, no, di = (np.zeros((len(q), 3)), np.zeros((len(q), 3)), np.full(len(q), 9.0))
    fa = -np.ones(len(q), 'i8')
    for i, x in enumerate(q.tolist()):
        a, b, c, d = tree.find_nearest(x, far)
        if a is not None:
            at[i] = a
            no[i] = b
            fa[i] = c
            di[i] = d
    return (at, no, fa, di)


def even(x, k, w=None, by=0.6):
    """Evens numbers out over the cloth, and what nobody knows comes from around it."""
    w = np.ones(n) if w is None else w
    x = np.concatenate([x * w[:, None], w[:, None]], 1)
    dg = np.maximum(np.bincount(E.ravel(), minlength=n), 1)[:, None]
    for _ in range(k):
        x = (1 - by) * x + by * np.stack(
            [
                np.bincount(E[:, 0], x[E[:, 1], c], n) + np.bincount(E[:, 1], x[E[:, 0], c], n)
                for c in range(x.shape[1])
            ],
            1
        ) / dg
    return x[:, :-1] / np.maximum(x[:, -1:], 1e-09)


rim_now = bend(P, Q, v0)
outside = li < 0.3
wide = lambda p: 0.0 if name == 'shirt' else 0.004 + 0.009 * ramp(0.9 - p[:, 2], 0, 0.22)
start = v.copy()
for rounds in (60, 60, 40, 40, 28, 28, 20, 20, 16):
    vn = normals(v, t)
    at, no, fa, di = nearest(tree, v, 0.1)
    sn = unit(tn[T[np.maximum(fa, 0)]].mean(1))
    inward = np.clip(-(np.sign(v[:, 0]) * sn[:, 0]), 0, 1) if name == 'shorts' else 0.0
    goal = wide(v) * (1 - 0.8 * inward) if name == 'shorts' else 0.0
    d = sn * (((at - v) * sn).sum(1) + goal)[:, None]
    w = ((fa >= 0) & outside & ((vn * sn).sum(1) > 0.2)).astype('f8')
    d = even(d, rounds, w + 1e-06)
    v += 0.8 * d
print(
    'broad shape: off by mm, mean', (np.abs(((at - v) * sn).sum(1))[outside].mean() * 1000).round(1),
    'moved after the openings, most mm', (np.linalg.norm(v - start, axis=1).max() * 1000).round(0),
    f'{time.time() - t0:.0f}s'
)
if name == 'shirt':
    upper = BVHTree.FromPolygons(bv.tolist(), bt[(arm[bt] < 0.93).all(1)].tolist())
    un = normals(bv, bt)
    tu = bt[(arm[bt] < 0.93).all(1)]
    for rounds in (24, 24, 16, 16, 12):
        at, no, fa, di = nearest(upper, v, 0.1)
        sn = unit(un[tu[np.maximum(fa, 0)]].mean(1))
        high = ((v - at) * sn).sum(1)
        d = -sn * (np.clip(high - 0.0065, -0.02, 0.03) * ramp(v[:, 2], 1.385, 1.43) * (fa >= 0))[:, None]
        v += even(d, rounds)
    print(
        'on the shoulders: stands off mm',
        (np.percentile(high[(v[:, 2] > 1.43) & outside], [5, 50, 95]) * 1000).round(1)
    )
    # Knitted cloth clings: below his chest and his broad back it comes in towards his waist, or his trunk is as wide
    # there as above and looks like a barrel.
    waist = ramp(v[:, 2], 0.97, 1.07) * (1 - ramp(v[:, 2], 1.15, 1.28))
    for turn in range(3):
        at, no, fa, di = nearest(upper, v, 0.1)
        sn = unit(un[tu[np.maximum(fa, 0)]].mean(1))
        high = ((v - at) * sn).sum(1)
        if turn == 0:
            print('around the waist: stands off mm', (np.percentile(high[(waist > 0.9) & outside], [5, 50, 95]) * 1000).round(1))
        v += even(-sn * (np.clip(high - CLINGS, 0, 0.05) * 0.25 * waist * (fa >= 0))[:, None], 24)


# Off the skin.
keep = (arm[bt] < 0.5).all(1)
tk = bt[keep]
bn = normals(bv, bt)
body = BVHTree.FromPolygons(bv.tolist(), tk.tolist())
gap = np.where(li > 0.5, 0.0025, 0.0045) + (0 if name == 'shirt' else 0.001)
others = None
if name == 'shirt':
    import os
    f = f'{WORK}/clothes/shorts/fit.npz'
    # only what is close to the hem: the rest of the shorts below the shirt is left out
    if os.path.exists(f):
        o = np.load(f)
        f_ = o['t'][(o['lining'][o['t']] < 0.5).all(1) & (o['v'][o['t']][:, :, 2].max(1) < 0.985)]
        others = BVHTree.FromPolygons(o['v'].astype('f8').tolist(), f_.tolist())
more = np.zeros((n, 3))
for r in range(9):
    q = v + more
    at, no, fa, di = nearest(body, q, 0.12)
    f = tk[np.maximum(fa, 0)]
    w = 1 / np.maximum(np.linalg.norm(bv[f] - at[:, None], axis=2), 1e-05)
    sn = unit((bn[f] * w[..., None]).sum(1))
    high = ((q - at) * sn).sum(1)
    push = np.where(fa >= 0, np.maximum(gap - high, 0), 0)
    if r == 0:
        print('in the skin', int((high < 0).sum()), 'corners, deepest mm', (high.min() * 1000).round(1))
    more += sn * push[:, None]
    if others is not None:
        q = v + more
        i = np.nonzero(q[:, 2] < 0.975)[0]
        at, no, fa, di = nearest(others, q[i], 0.05)
        s = ((q[i] - at) * no).sum(1)
        s = np.where((fa >= 0) & (np.abs(s) > 0.5 * di), s, 9.0)
        more[i] += no * np.maximum(np.where(li[i] > 0.5, 0.002, 0.004) - s, 0)[:, None]
    if r < 7:
        more = np.where((np.linalg.norm(more, axis=1) > 0)[:, None], 0.35 * more, 0) + 0.65 * even(more, 3)
v += more


# The hems run evenly.
ring = E[cross]
for l in sorted((np.array(l) for l in loops(np.array(pairs)) if len(l) > 25), key=len):
    p = (v[ring[l, 0]] + v[ring[l, 1]]) / 2
    m = (p.min(0) + p.max(0)) / 2
    kind = call(lift((v0[ring[l, 0]] + v0[ring[l, 1]]) / 2))
    turn = (lambda d: np.arctan2(d[:, 1], d[:, 2])) if 'arm' in kind else lambda d: np.arctan2(d[:, 0], -d[:, 1])
    g = turn(p - m)
    size = np.linalg.norm(p - m, axis=1).mean()
    near = np.nonzero(np.sqrt(((v[:, None] - p[None]) ** 2).sum(2).min(1)) < 0.016)[0]
    far = np.sqrt(((v[near, None] - p[None]) ** 2).sum(2).min(1))
    q = turn(v[near] - m)
    gap = np.abs((q[:, None] - g[None] + np.pi) % (2 * np.pi) - np.pi)
    curve = lambda wide: (lambda w: w @ p / w.sum(1, keepdims=True))(
        np.exp(-0.5 * (gap ** 2 - gap.min(1, keepdims=True) ** 2) / (wide / size) ** 2)
    )
    d = curve(0.0085) - curve(0.0022)
    v[near] += d * (1 - ramp(far, 0.003, 0.016))[:, None]
    print('  ', kind, 'evened out by mm, most', (np.linalg.norm(d, axis=1).max() * 1000).round(1))
p = (v[ring[:, 0]] + v[ring[:, 1]]) / 2
i = np.nonzero(li > 0.5)[0]
d2 = ((v[i, None] - p[None]) ** 2).sum(2)
k = d2.argmin(1)
far = np.sqrt(d2.min(1))
vn = normals(v, t)
away = v[i] - p[k]
away -= vn[i] * (away * vn[i]).sum(1, keepdims=True)
v[i] += unit(away) * 0.0016 * (1 - ramp(far, 0.004, 0.012))[:, None]
# the lining stays behind the outside
i = np.nonzero(li > 0.5)[0]
Tout = t[(li[t] < 0.5).all(1)]
for turn in range(5):
    tree = BVHTree.FromPolygons(v.tolist(), Tout.tolist())
    on = normals(v, Tout)
    p = (v[ring[:, 0]] + v[ring[:, 1]]) / 2
    at, no, fa, di = nearest(tree, v[i], 0.03)
    sn = unit(on[Tout[np.maximum(fa, 0)]].mean(1))
    far = np.sqrt(((v[i, None] - p[None]) ** 2).sum(2).min(1))
    high = ((v[i] - at) * sn).sum(1)
    want = -0.0019 * ramp(far, 0.0, 0.004)
    d = np.zeros((n, 3))
    d[i] = -sn * np.where(fa >= 0, np.clip(high - want, 0, 0.012), 0)[:, None]
    if turn == 0:
        print('lining in front of the outside:', int((high > 0.0002).sum()), 'of', len(i), 'corners')
    s_ = even(d, 2)
    s_[li <= 0.5] = 0
    v += np.where((np.linalg.norm(s_, axis=1) > np.linalg.norm(d, axis=1))[:, None], s_, d)
print('   and now', int((high > 0.0002).sum()))
at, no, fa, di = nearest(body, v, 0.12)
f = tk[np.maximum(fa, 0)]
high = ((v - at) * unit(bn[f].mean(1))).sum(1)
print(
    'stands off mm: 5/50/95 %', (np.percentile(high[outside], [5, 50, 95]) * 1000).round(1), 'still in the skin',
    int((high < 0.001).sum()), f'{time.time() - t0:.0f}s'
)
if name == 'shirt':
    # the seam of a label shows as a dent in his back
    m = ((np.abs(v0[:, 0]) < 0.107) & (v0[:, 2] > 0.815) & (v0[:, 2] < 0.968) & (v0[:, 1] > 0.12) & (li <= 0.5)).astype('f8')[:, None]
    m = np.clip(even(m, 2) * 1.1, 0, 1)
    m[li > 0.5] = 0
    v = v * (1 - m) + even(v, 16) * m


# It follows the bones like the skin below it, a little more evenly.
vn = normals(v, t)
face = np.where(li[:, None] > 0.5, -vn, vn)
near = np.nonzero(
    (bv[:, 2] > 0.8) & (bv[:, 2] < 1.56) & (arm < 0.75) if name == 'shirt'
    else (bv[:, 2] < 1.15) & (bv[:, 2] > 0.45) & (arm < 0.05)
)[0]
pa, na, wa = (bv[near], bn[near], W[near])
w = np.zeros((n, W.shape[1]))
for s in range(0, n, 256):
    x, m = (v[s:s + 256], face[s:s + 256])
    d2 = ((x[:, None] - pa[None]) ** 2).sum(2).astype('f4')
    c = m @ na.T
    d2 = np.where(c > 0.1, d2, 9.0)
    lo = d2.min(1, keepdims=True)
    g = np.exp(-(d2 - lo) / (2 * 0.013 ** 2)) * np.clip((c - 0.1) / 0.4, 0, 1)
    w[s:s + 256] = g @ wa / np.maximum(g.sum(1, keepdims=True), 1e-09)
w = even(w, 14 if name == 'shirt' else 6)
if name == 'shirt':
    o = np.load(f'{WORK}/clothes/shorts/fit.npz')
    i = np.nonzero(v[:, 2] < 1.05)[0]
    d2 = ((v[i, None] - o['v'][None]) ** 2).sum(2)
    g = np.exp(-(d2 - d2.min(1, keepdims=True)) / (2 * 0.01 ** 2))
    share = (1 - ramp(v[i, 2], 0.955, 1.03))[:, None]
    w[i] = w[i] * (1 - share) + g @ o['W'] / g.sum(1, keepdims=True) * share
if name == 'shirt':
    # under the arm it stays with the chest when the arm goes up
    lift = [i for i, x in enumerate(names) if 'Arm' in x]
    a_ = w[:, lift].sum(1)
    keep = 0.22 + 0.78 * ramp(v[:, 2], 1.27, 1.4)
    print(
        'share of the arm in the cloth under it', a_[(v[:, 2] < 1.27) & (v[:, 2] > 1.18)].max().round(2), '->',
        (a_ * keep)[(v[:, 2] < 1.27) & (v[:, 2] > 1.18)].max().round(2)
    )
    rest_ = np.maximum(1 - a_, 0.08)
    w = np.where(
        np.isin(np.arange(w.shape[1]), lift)[None], w * keep[:, None], w * ((1 - a_ * keep) / rest_)[:, None]
    )
    w /= w.sum(1, keepdims=True)
fifth = -np.sort(-w, 1)[:, 4:5]
w = np.maximum(w - fifth, 0)
w /= np.maximum(w.sum(1, keepdims=True), 1e-09)
if name == 'shorts':
    t = t[v[t][:, :, 2].min(1) < 0.968]
    ids = np.unique(t)
    k = -np.ones(n, 'i4')
    k[ids] = np.arange(len(ids))
    t = k[t]
    v, vn, w, li, v0 = (v[ids], vn[ids], w[ids], li[ids], v0[ids])
    print('without what the shirt always covers:', len(t), 'triangles')
np.savez(f'{WORK}/clothes/{name}/fit.npz', v=v, t=t, n=vn, W=w, lining=li, flat=v0)
print('done', f'{time.time() - t0:.0f}s')
