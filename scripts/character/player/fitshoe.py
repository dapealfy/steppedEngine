"""Puts the shoe where the old one was, below the foot. The other one is its mirror image.

Reads clothes/shoe/light.npz, old.npz and reference/kupang-original.glb, writes clothes/shoe/fit.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import glbread
from places import ROOT, WORK
from shoewarp import warp

t0 = time.time()
LONG = 0.308
Z = np.load(WORK + '/clothes/shoe/light.npz')
v, t, li = (Z['v'].astype('f8'), Z['t'], Z['lining'])
K = np.load(WORK + '/old.npz')
names = [str(x) for x in K['names']]
ix = {n: i for i, n in enumerate(names)}
pieces, _ = glbread.read(ROOT + '/assets/people/reference/kupang-original.glb')
rng = np.random.default_rng(1)


def spread(p, t, count=150000):
    """Places all over a surface, evenly."""
    A, B, C = (p[t[:, 0]], p[t[:, 1]], p[t[:, 2]])
    w = np.linalg.norm(np.cross(B - A, C - A), axis=1)
    i = rng.choice(len(t), count, p=w / w.sum())
    r = rng.random((count, 2))
    r = np.where(r.sum(1, keepdims=True) > 1, 1 - r, r)
    return A[i] + r[:, :1] * (B - A)[i] + r[:, 1:] * (C - A)[i]


o = np.concatenate(
    [
        spread(p['p'], p['t'], 80000) for p in pieces if p['kind'] in ('leather', 'rubber')
        and p['p'][:, 0].mean() > 0
    ]
)


def outline(q, k=20):
    """Left and right edge of the sole from the heel to the toes, along its own length."""
    q = q[q[:, 2] < q[:, 2].min() + 0.3 * np.ptp(q[:, 2])]
    y = (q[:, 1].max() - q[:, 1]) / np.ptp(q[:, 1])
    out = []
    for i in range(k):
        m = np.abs(y - (i + 0.5) / k) < 0.7 / k
        out.append((q[m, 0].min(), q[m, 0].max()))
    return np.array(out)


def axis(q):
    e = outline(q).mean(1)
    y0, y1 = (q[:, 1].max(), q[:, 1].min())
    L = y1 - y0
    a, b = (np.array([e[2], y0 + L * 0.125]), np.array([e[14], y0 + L * 0.725]))
    return (a, b)


def straight(q):
    a, b = axis(q)
    d = (b - a) / np.linalg.norm(b - a)
    g = np.arctan2(d[0], -d[1])
    c, s = (np.cos(-g), np.sin(-g))
    r = q.copy()
    r[:, 0] = c * (q[:, 0] - a[0]) - s * (q[:, 1] - a[1])
    r[:, 1] = s * (q[:, 0] - a[0]) + c * (q[:, 1] - a[1])
    return (r, g, a)


# the arch is on the inside: for his left foot that is toward his right
os_, og, oa = straight(o)
dense = spread(v, t)
ns, ng, na = straight(dense)
eo, en = (outline(os_) / np.ptp(os_[:, 1]), outline(ns) / np.ptp(ns[:, 1]))
hollow = lambda e: (e[3:5].mean() + e[12:14].mean()) / 2 - e[7:10].min()
right, left = (hollow(-en[:, 0]), hollow(en[:, 1]))
mirror = left > right
print(
    'turned out: old', np.degrees(og).round(1), 'new as made', np.degrees(ng).round(1), '| arch toward his right',
    right.round(3), 'toward his left', left.round(3)
)
c, s = (np.cos(-ng), np.sin(-ng))
dl = ns[:, 1].max()
ns = np.stack(
    [c * (v[:, 0] - na[0]) - s * (v[:, 1] - na[1]), s * (v[:, 0] - na[0]) + c * (v[:, 1] - na[1]), v[:, 2]], 1
)
if mirror:
    ns = ns * [-1, 1, 1]
    t = t[:, ::-1]
k = LONG / np.ptp(ns[:, 1])
ns = ns * k
heel = os_[:, 1].max()
ns[:, 1] += heel - 0.006 - ns[:, 1].max()
ns[:, 2] += o[:, 2].min() - ns[:, 2].min()
c, s = (np.cos(og), np.sin(og))
p = np.stack([c * ns[:, 0] - s * ns[:, 1] + oa[0], s * ns[:, 0] + c * ns[:, 1] + oa[1], ns[:, 2]], 1)
print(
    'mirrored' if mirror else 'as made', '| left shoe from', p.min(0).round(3), 'to', p.max(0).round(3), 'old one',
    o.min(0).round(3), o.max(0).round(3)
)
A = np.linalg.lstsq(np.concatenate([Z['v'], np.ones((len(v), 1))], 1), p, rcond=None)[0]
p = warp(p)
print('with room for his ankle: from', p.min(0).round(3), 'to', p.max(0).round(3))
out = {}
for side, sg in (('Left', 1), ('Right', -1)):
    q = p * [sg, 1, 1]
    T = t if sg > 0 else t[:, ::-1]
    f = np.cross(q[T[:, 1]] - q[T[:, 0]], q[T[:, 2]] - q[T[:, 0]])
    n = np.stack([sum((np.bincount(T[:, a], f[:, c_], len(q)) for a in range(3))) for c_ in range(3)], 1)
    n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
    share = np.clip((-0.125 - q[:, 1]) / 0.065, 0, 1)
    share = share * share * (3 - 2 * share)
    W = np.zeros((len(q), len(names)))
    W[:, ix[side + 'Foot']] = 1 - share
    W[:, ix[side + 'ToeBase']] = share
    out.update({f'{side}_v': q, f'{side}_t': T, f'{side}_n': n, f'{side}_W': W})
np.savez(WORK + '/clothes/shoe/fit.npz', flat=Z['v'], lining=li, mirror=mirror, place=A, **out)
print(f'{time.time() - t0:.0f}s')
