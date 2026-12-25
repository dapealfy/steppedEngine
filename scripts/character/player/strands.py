"""Real hairs along the curls that Tripo modelled: a hair runs where the surface bends least.

Reads cut.npz, rig.npz, daylight.npy, charts.npz and layout.npz, writes strands.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from hairline import SHIFT, along_hairs, edge, soft as between
from places import WORK

t0 = time.time()
F = np.load(WORK + '/cut.npz')
V, T, C = (F['V'].astype('f8'), F['T'], F['C'].astype('f4'))
near = V[T].mean(1)[:, 2] > 1.53
T = T[near]
ids = np.unique(T)
w = np.zeros(len(V), 'i4')
w[ids] = np.arange(len(ids))
v, t, col = (V[ids], w[T], C[ids])
n = len(v)
fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
area = np.linalg.norm(fn, axis=1) / 2
N = np.stack([sum((np.bincount(t[:, k], fn[:, c], n) for k in range(3))) for c in range(3)], 1)
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
N = unit(N)
E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
deg = np.maximum(np.bincount(E.ravel(), minlength=n), 1)


def soft(X, rounds):
    for _ in range(rounds):
        X = 0.35 * X + 0.65 * np.stack(
            [
                np.bincount(E[:, 0], X[E[:, 1], c], n) + np.bincount(E[:, 1], X[E[:, 0], c], n)
                for c in range(X.shape[1])
            ],
            1
        ) / deg[:, None]
    return X


Ns = unit(soft(N, 2))
d = Ns[E[:, 0]] - Ns[E[:, 1]]
l = np.maximum(np.linalg.norm(v[E[:, 0]] - v[E[:, 1]], axis=1), 0.0003)
d = d / l[:, None]
pair = ((0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2))
M = np.stack(
    [np.bincount(E[:, 0], d[:, a] * d[:, b], n) + np.bincount(E[:, 1], d[:, a] * d[:, b], n) for a, b in pair], 1
) / deg[:, None]
M = np.minimum(1, 200000.0 / np.maximum(M[:, :3].sum(1), 1e-09))[:, None] * M
M = soft(M, 7)


def basis(N):
    a = np.where(np.abs(N[:, 2:]) < 0.9, np.array([[0, 0, 1.0]]), np.array([[1.0, 0, 0]]))
    x = unit(np.cross(a, N))
    return (x, np.cross(N, x))


Nf = unit(soft(N, 6))
X, Y = basis(Nf)


def quad(M, a, b):
    return M[:, 0] * a[:, 0] * b[:, 0] + M[:, 1] * a[:, 1] * b[:, 1] + M[:, 2] * a[:, 2] * b[:, 2] + M[:, 3] * (
        a[:, 0] * b[:, 1] + a[:, 1] * b[:, 0]
    ) + M[:, 4] * (a[:, 0] * b[:, 2] + a[:, 2] * b[:, 0]) + M[:, 5] * (a[:, 1] * b[:, 2] + a[:, 2] * b[:, 1])


def least(M, sign=1):
    xx, yy, xy = (quad(M, X, X), quad(M, Y, Y), quad(M, X, Y))
    a = 0.5 * np.arctan2(2 * xy, xx - yy) + (np.pi / 2 if sign > 0 else 0)
    sure = np.hypot(xx - yy, 2 * xy) / np.maximum(xx + yy, 1e-09)
    return (np.cos(a)[:, None] * X + np.sin(a)[:, None] * Y, sure)


D, sure = least(M)
# neighbours agree: the field as tensors, weighed by how sure it is
Q = np.stack([D[:, a] * D[:, b] for a, b in pair], 1) * (sure ** 1.5 + 0.02)[:, None]
Q = soft(Q, 9)
D, _ = least(Q, -1)
print('field', f'{time.time() - t0:.0f}s, sure', np.percentile(sure, [10, 50, 90]).round(2), flush=True)
lum = col @ np.array([0.3, 0.59, 0.11], 'f4')
lum = soft(lum[:, None], 2)[:, 0]
c = v[t].mean(1)
hair = (lum[t].mean(1) < 104) & (c[:, 2] > 1.545) & ((c[:, 1] > -0.06) | (c[:, 2] > 1.688)) & ~(
    (c[:, 1] < -0.045) & (c[:, 2] < 1.686) & (np.abs(c[:, 0]) < 0.06)
)
tree = BVHTree.FromPolygons([Vector(p) for p in v], t.tolist())
L = np.load(WORK + '/rig.npz')
lt = BVHTree.FromPolygons([Vector(p) for p in L['posed']], L['t'].tolist())
op = np.load(WORK + '/daylight.npy')
print(
    'hair triangles', hair.sum(), 'cm2', (area[hair].sum() * 10000.0).round(), f'{time.time() - t0:.0f}s',
    flush=True
)
rng = np.random.default_rng(11)
fc = unit(fn)
crown = np.array([0, 0.03, 1.7])


def openness(p):
    q, _, f, _ = lt.find_nearest(Vector(p))
    return float(op[L['t'][f]].mean()) if (L['lab'][L['t'][f]] == 2).sum() >= 2 else -1.0


def trace(p, f, way, steps, step, turn):
    out = []
    d = way
    for k in range(steps):
        g = p + d * step
        q, m, fq, far = tree.find_nearest(Vector(g))
        if q is None or far > step * 0.75:
            break
        q = np.array(q)
        m = np.array(m)
        tt = D[t[fq]]
        s = np.sign(tt @ d)
        s[s == 0] = 1
        e = (tt * s[:, None]).mean(0)
        e = e - m * (e @ m)
        e /= max(np.linalg.norm(e), 1e-09)
        keep = d - m * (d @ m)
        keep /= max(np.linalg.norm(keep), 1e-09)
        if m @ np.array(f) < -0.1:
            break
        a = 0.45 if e @ keep > 0.6 else 0.12
        d = keep * (1 - a) + e * a + np.cross(m, keep) * turn
        d /= np.linalg.norm(d)
        f = m
        p = q
        out.append((q, m, fq))
    return out


pts, nrm, starts, kinds, rads, opn = ([], [], [0], [], [], [])


def grow(count, short):
    zc = 1.679
    i = np.nonzero(hair & ((c[:, 2] < zc + 0.004) & (fc[:, 2] < 0.75) if short else c[:, 2] > zc - 0.012))[0]
    pick = rng.choice(i, count * 3, p=area[i] / area[i].sum())
    made = 0
    for f in pick:
        if made >= count:
            break
        b = rng.dirichlet((1, 1, 1))
        p = b @ v[t[f]]
        o = openness(p + fc[f] * 0.001)
        if o < 0 or (o < (0.1 if short else 0.16) and rng.random() < 0.85):
            continue
        way = D[t[f]]
        way = (way * np.where(way @ way[0] < 0, -1, 1)[:, None]).mean(0)
        way /= max(np.linalg.norm(way), 1e-09)
        down = np.array([0, 0, -1.0]) - fc[f][2] * -1 * fc[f]
        if short:
            if way @ down < 0:
                way = -way
            fall = unit(down)
            way = unit(way * 0.55 + fall * 0.45)
            L_ = rng.uniform(0.007, 0.014)
            step = 0.0022
            n1, n2 = (1, int(round(L_ / step)))
        else:
            if way @ (p - crown) + 0.4 * (way @ np.array([0, 0, -1.0])) * 0.05 < 0:
                way = -way
            L_ = rng.uniform(0.028, 0.06)
            step = 0.003
            n2 = int(round(L_ * 0.6 / step))
            n1 = int(round(L_ * 0.4 / step))
        turn = rng.normal(0, 0.035)
        back = trace(p, fc[f], -way, n1, step, -turn)
        ahead = trace(p, fc[f], way, n2, step, turn)
        chain = back[::-1] + [(p, fc[f], f)] + ahead
        if len(chain) < (4 if short else 6):
            continue
        q = np.array([x[0] for x in chain])
        m = unit(np.array([x[1] for x in chain]))
        m = unit(m + np.roll(m, 1, 0) * 0.5 + np.roll(m, -1, 0) * 0.5) if len(m) > 3 else m
        s = np.linspace(0, 1, len(q))
        amp = abs(rng.normal(0.45, 0.3)) + (0.0 if rng.random() > 0.06 else rng.uniform(0.6, 2.2))
        lift = -0.25 + (0.25 + 0.35 + amp) * np.sin(
            np.pi * np.minimum(s * 1.15, 1) * 0.62
        ) / 0.93 if short else -0.35 + (0.35 + 0.3 + amp) * np.sin(np.pi * np.clip(s * 0.98 + 0.01, 0, 1)) ** 0.6
        q = q + m * lift[:, None] * 0.001
        for _ in range(2):
            q[1:-1] = 0.5 * q[1:-1] + 0.25 * (q[:-2] + q[2:])
        pts.append(q)
        starts.append(starts[-1] + len(q))
        kinds.append(1 if short else 0)
        rads.append(np.full(len(q), (rng.uniform(0.1, 0.17) if short else rng.uniform(0.24, 0.42)) * 0.001))
        opn.append(np.full(len(q), o))
        made += 1
    print('short' if short else 'curls', made, 'hairs', f'{time.time() - t0:.0f}s', flush=True)


grow(5000, False)
grow(4600, True)
# short ones over the edge of the hair, so that it ends as hair does


def rim(count):
    B = np.load(WORK + '/charts.npz')['pair']
    part = np.load(WORK + '/layout.npz')['part']
    LT, LV, names_ = (L['t'], L['posed'].astype('f8'), [str(x) for x in np.load(WORK + '/layout.npz')['names']])
    a, b = (part[B[:, 0]], part[B[:, 1]])
    h1 = (a == 0) & (b > 0)
    h2 = (b == 0) & (a > 0)
    hf = np.concatenate([B[h1, 0], B[h2, 1]])
    sf = np.concatenate([B[h1, 1], B[h2, 0]])
    noear = np.array([not names_[k].startswith('ear') for k in part[sf]])
    hf, sf = (hf[noear], sf[noear])
    ch, cs = (LV[LT[hf]].mean(1), LV[LT[sf]].mean(1))
    made = 0
    for i in rng.integers(0, len(hf), count):
        r_ = rng.random()
        p = ch[i] * (1 - r_) + cs[i] * r_
        q, m, f, _ = tree.find_nearest(Vector(p))
        p = np.array(q)
        m = np.array(m)
        out = cs[i] - ch[i]
        out = unit(out - m * (out @ m))
        down = unit(np.array([0, 0, -1.0]) + m * m[2])
        front = p[1] < -0.045
        way = unit(out * (0.55 if front else 0.75) + down * (0.35 if front else 0.75) + rng.normal(0, 0.3, 3))
        way = unit(way - m * (way @ m))
        steps = int(rng.integers(3, 6))
        chain = [(p, m, f)] + trace(p, m, way, steps, 0.0017, rng.normal(0, 0.06))
        if len(chain) < 3:
            continue
        q = np.array([x[0] for x in chain])
        mm = unit(np.array([x[1] for x in chain]))
        s = np.linspace(0, 1, len(q))
        q = q + mm * ((-0.15 + s * rng.uniform(0.3, 1.3)) * 0.001)[:, None]
        pts.append(q)
        starts.append(starts[-1] + len(q))
        kinds.append(1)
        rads.append(np.full(len(q), rng.uniform(0.07, 0.13) * 0.001))
        opn.append(np.full(len(q), 0.8))
        made += 1
    print('rim', made, 'hairs of', len(hf), 'edges', f'{time.time() - t0:.0f}s', flush=True)


rim(2600)


def sparse(count):
    """Short ones in front of his ears, fewer and fewer beyond the line where the hair ends."""
    rng = np.random.default_rng(5)
    v_, t_ = (L['posed'].astype('f8'), L['t'])
    deep, share = edge(v_ - SHIFT, t_, np.load(WORK + '/layout.npz')['part'] == 0)
    share *= 1 - between(1.655, 1.668, v_[:, 2])
    n_ = np.cross(v_[t_[:, 1]] - v_[t_[:, 0]], v_[t_[:, 2]] - v_[t_[:, 0]])
    near = np.nonzero((share[t_].min(1) > 0) & (np.abs(deep[t_].mean(1)) < 0.03))[0]
    pick = near[rng.choice(len(near), count * 40, p=(it := np.linalg.norm(n_[near], axis=1)) / it.sum())]
    b = rng.dirichlet((1, 1, 1), len(pick))[..., None]
    roots, far = ((v_[t_[pick]] * b).sum(1), -(deep[t_[pick]] * b[..., 0]).sum(1))
    often = between(-0.008, 0.001, far) * (1 - between(0.001, 0.012, far)) * (share[t_[pick]] * b[..., 0]).sum(1)
    down = along_hairs(np.eye(3))[:, 2]
    made = 0
    for i in np.nonzero(rng.random(len(pick)) < often)[0]:
        if made >= count:
            break
        q, m, f, _ = tree.find_nearest(Vector(roots[i]))
        p, m = (np.array(q), np.array(m))
        if m @ unit(n_[pick[i]]) < 0.7:
            continue
        way = unit(-down + rng.normal(0, 0.24, 3))
        short = 1 - 0.55 * between(0, 0.011, far[i])
        chain = [(p, m, f)] + trace(p, m, unit(way - m * (way @ m)), 4, rng.uniform(0.0009, 0.0017) * short, rng.normal(0, 0.05))
        if len(chain) < 4:
            continue
        q = np.array([x[0] for x in chain])
        up = (-0.15 + np.linspace(0, 1, len(q)) * rng.uniform(0.25, 0.9)) * 0.001
        pts.append(q + unit(np.array([x[1] for x in chain])) * up[:, None])
        starts.append(starts[-1] + len(q))
        kinds.append(1)
        rads.append(np.full(len(q), rng.uniform(0.06, 0.11) * 0.001 * short))
        opn.append(np.full(len(q), 0.85))
        made += 1
    print('sparse', made, 'hairs', f'{time.time() - t0:.0f}s', flush=True)


sparse(560)
p = np.concatenate(pts)
st = np.array(starts)
k = np.array(kinds)
np.savez(
    WORK + '/strands.npz', p=p - SHIFT, s=st, kind=k, r=np.concatenate(rads),
    open=np.concatenate(opn)
)
ln = [np.linalg.norm(np.diff(a, axis=0), axis=1).sum() * 1000 for a in pts]
ln = np.array(ln)
for a in (0, 1):
    print(
        'length mm', np.percentile(ln[k == a], [10, 50, 90]).round(1), 'points',
        np.diff(st)[k == a].mean().round(1), 'open',
        np.percentile([o[0] for o, kk in zip(opn, k) if kk == a], [10, 50, 90]).round(2)
    )
