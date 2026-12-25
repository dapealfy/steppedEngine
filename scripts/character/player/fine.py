"""After register.py: moves every corner of the old body onto Tripo's skin, with all neighbours moving
nearly alike. This is how colours, hairs and clothes find their place on the new body.

Reads old.npz, light.npz and laid.npz, writes laid_fine.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import show
from places import WORK

t0 = time.time()
K = np.load(WORK + '/old.npz')
L = np.load(WORK + '/light.npz')
R = np.load(WORK + '/laid.npz')
V, T = (K['body_v'].astype('f8'), K['body_t'])
P = R['P'].astype('f8')
n = len(V)
names = [str(x) for x in K['names']]
W = K['body_w'].astype('f8')
W /= np.maximum(W.sum(1, keepdims=True), 1e-09)
tv, tt, lab = (L['v'].astype('f8'), L['t'], L['lab'])
solid = tt[~(lab[tt] == 2).any(1)]
tree = BVHTree.FromPolygons([Vector(p) for p in tv], solid.tolist())
fn = np.cross(tv[solid[:, 1]] - tv[solid[:, 0]], tv[solid[:, 2]] - tv[solid[:, 0]])
fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-12)
# corners at the same place are one
_, first, same = np.unique(np.round(V * 1000000.0).astype('i8'), axis=0, return_index=True, return_inverse=True)
same = same.ravel()
m = len(first)
E = np.sort(np.concatenate([same[T[:, [0, 1]]], same[T[:, [1, 2]]], same[T[:, [2, 0]]]]), 1)
E = np.unique(E[E[:, 0] != E[:, 1]], axis=0)
print('corners', n, 'welded', m, 'edges', len(E), 'triangles', len(T))
v0 = V[first]
p = P[first]
t = same[T]
el = np.linalg.norm(v0[E[:, 0]] - v0[E[:, 1]], axis=1)
ew = 1 / np.maximum(el / np.median(el), 0.1)
ew = np.minimum(ew, 6)


def normals(p):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    o = np.zeros_like(p)
    for k in range(3):
        for c in range(3):
            o[:, c] += np.bincount(t[:, k], f[:, c], m)
    return o / np.maximum(np.linalg.norm(o, axis=1, keepdims=True), 1e-12)


def lap(d, w):
    g = w[:, None] * (d[E[:, 0]] - d[E[:, 1]])
    o = np.empty_like(d)
    for c in range(d.shape[1]):
        o[:, c] = np.bincount(E[:, 0], g[:, c], m) - np.bincount(E[:, 1], g[:, c], m)
    return o


def solve(c, target, stiff, d, rounds):
    diag = c + stiff * (np.bincount(E[:, 0], ew, m) + np.bincount(E[:, 1], ew, m)) + 1e-09
    f = lambda x: c[:, None] * x + stiff * lap(x, ew) + 1e-09 * x
    r = c[:, None] * target - f(d)
    z = r / diag[:, None]
    q = z.copy()
    rz = (r * z).sum()
    for k in range(rounds):
        aq = f(q)
        a = rz / max((q * aq).sum(), 1e-30)
        d = d + a * q
        r -= a * aq
        z = r / diag[:, None]
        new = (r * z).sum()
        if new < 1e-14:
            break
        q = z + new / rz * q
        rz = new
    return d


crown = (v0[:, 2] > 1.655) | (v0[:, 2] > 1.6) & (v0[:, 1] > 0.03)


def find(p, N, far, least):
    at = p.copy()
    ok = np.zeros(m)
    fnn = fn
    for i in np.nonzero(~crown)[0]:
        q, _, f, dist = tree.find_nearest(p[i], far)
        if q is not None:
            c = fnn[f] @ N[i]
            if c > least:
                at[i] = q
                ok[i] = (c - least) / (1 - least)
    return (at, ok)


hand = W[:, ['Hand' in x for x in names]].sum(1)[first] > 0.5
base = p.copy()
d = np.zeros_like(p)
sched = [
    (0.03, 0.45, 300)
] * 4 + [(0.02, 0.5, 100)] * 4 + [(0.015, 0.5, 30)] * 4 + [(0.01, 0.5, 8)] * 5 + [(0.008, 0.5, 2)] * 5
for k, (far, least, stiff) in enumerate(sched):
    q = base + d
    N = normals(q)
    at, ok = find(q, N, far, least)
    off = at - q
    along = N * (off * N).sum(1, keepdims=True)
    d = solve(ok, at - base - 0.6 * (off - along), stiff, d, 150 if stiff > 20 else 60)
    if k in (0, 3, 7, 11, 16, 21):
        q = base + d
        N = normals(q)
        at, ok = find(q, N, 0.03, 0.3)
        e = np.linalg.norm(at - q, axis=1) * 1000
        g = ok > 0
        print(
            f'round {k + 1}: matched {g[~crown].mean():.3f}; mm median {np.median(e[g]):.2f} 90% '
            f'{np.percentile(e[g], 90):.2f} 99% {np.percentile(e[g], 99):.2f}; hands median '
            f'{np.median(e[g & hand]):.2f} 90% {np.percentile(e[g & hand], 90):.2f} matched {g[hand].mean():.3f}  '
            f'{time.time() - t0:.0f}s'
        )
q = base + d
np.savez(WORK + '/laid_fine.npz', P=q[same], same=same, first=first, ok=ok[same])
s = show.Studio()
s.mesh(tv, tt, (0.62, 0.62, 0.62))
s.mesh(q, t, (0.85, 0.25, 0.2))
s.shoot('fine', ['front', 'left', 'handLf', 'handLo', 'handLb', 'handLi', 'face34', 'face', 'feet'])
s = show.Studio()
s.mesh(q, t, (0.75, 0.55, 0.45))
s.shoot('wrap', ['front', 'left', 'handLf', 'handLo', 'handLb', 'handLi', 'face34', 'face', 'feet'])
print('done', round(time.time() - t0, 1))
