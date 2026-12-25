"""Lays the old body onto Tripo's with one affine move for each bone, so that every bone finds its place
in him. The fingers follow their middle lines.

Reads old.npz, light.npz and fingers.npz, writes laid.npz.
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
V, W, T = (K['body_v'].astype('f8'), K['body_w'].astype('f8'), K['body_t'])
W = W / np.maximum(W.sum(1, keepdims=True), 1e-09)
names = [str(n) for n in K['names']]
par = K['parents']
J = K['heads'].astype('f8')
tail = K['tails'].astype('f8')
B = len(names)
ix = {n: i for i, n in enumerate(names)}
tv, tn, tt, lab = (L['v'].astype('f8'), L['n'], L['t'], L['lab'])
hairy = (lab[tt] == 2).any(1)
solid = tt[~hairy]
tree = BVHTree.FromPolygons([Vector(p) for p in tv], solid.tolist())
fn = np.cross(tv[solid[:, 1]] - tv[solid[:, 0]], tv[solid[:, 2]] - tv[solid[:, 0]])
fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-12)


def normals(P):
    f = np.cross(P[T[:, 1]] - P[T[:, 0]], P[T[:, 2]] - P[T[:, 0]])
    n = np.zeros_like(P)
    for k in range(3):
        for c in range(3):
            n[:, c] += np.bincount(T[:, k], f[:, c], len(P))
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def closest(P, N, ids, far, least=0.35):
    at = np.zeros((len(ids), 3))
    ok = np.zeros(len(ids), bool)
    for k, i in enumerate(ids):
        p, _, f, dist = tree.find_nearest(P[i], far)
        if p is not None and fn[f] @ N[i] > least:
            at[k] = p
            ok[k] = True
    return (at, ok)


tips = {
    'LeftHandMiddle3': (0.2768, -0.0382, 0.7288), 'LeftHandRing3': (0.2776, -0.0178, 0.7365),
    'LeftHandIndex3': (0.2769, -0.0732, 0.7325), 'LeftHandPinky3': (0.28, 0.0125, 0.7544),
    'LeftHandThumb3': (0.2561, -0.0829, 0.7942), 'RightHandMiddle3': (-0.2767, -0.0422, 0.7269),
    'RightHandRing3': (-0.2794, -0.0177, 0.7354), 'RightHandIndex3': (-0.278, -0.0722, 0.7318),
    'RightHandPinky3': (-0.2799, 0.0119, 0.7543), 'RightHandThumb3': (-0.2576, -0.0787, 0.7933)
}
mark, goal, mb = ([], [], [])
for n, p in tips.items():
    b = ix[n]
    m = np.nonzero(W[:, b] > 0.5)[0]
    way = tail[b] - J[b]
    mark.append(m[np.argmax((V[m] - J[b]) @ way)])
    goal.append(p)
    mb.append(b)
tipc, tipg = (np.array(mark), np.array(goal))
F = np.load(WORK + '/fingers.npz')
# (row over all bones, where to, whose mass)
guides = []
# every corner is written relative to the joint of each bone: [v-j, 1]
Phi = (W[:, :, None] * np.concatenate([V[:, None, :] - J[None], np.ones((len(V), B, 1))], 2)).reshape(len(V), -1)
finger = np.array([any((f in n for f in ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky'))) for n in names])
infinger = W[:, finger].sum(1) > 0.5
hand = np.array(['Hand' in n for n in names])
inhand = W[:, hand].sum(1) > 0.5
crown = (V[:, 2] > 1.655) | (V[:, 2] > 1.6) & (V[:, 1] > 0.03)
pool = np.nonzero(~crown)[0]
rng = np.random.default_rng(1)
X = np.zeros((4 * B, 3))
for b in range(B):
    X[4 * b:4 * b + 3] = np.eye(3)
    X[4 * b + 3] = J[b] + [0, 0.05, 0]
# how far its skin lies from the joint, squared
reach = np.array(
    [
        max((W[:, b] ** 2 * ((V - J[b]) ** 2).sum(1)).sum() / max((W[:, b] ** 2).sum(), 1e-09), 0.01 ** 2) / 3
        for b in range(B)
    ]
)


def polar(M):
    U, s, Vt = np.linalg.svd(M)
    D = np.eye(3)
    D[2, 2] = np.sign(np.linalg.det(U @ Vt))
    return (U @ D @ Vt, s)


def solve(ids, targets, lr, lj, ln, lm, lf):
    P = Phi[ids]
    A = P.T @ P
    R = P.T @ targets
    mass = np.maximum((W[ids] ** 2).sum(0), 25.0)
    for row, to, b in guides:
        A += lm * mass[b] * np.outer(row, row)
        R += lm * mass[b] * np.outer(row, to)
    for b in range(B):
        Q, s = polar(X[4 * b:4 * b + 3].T)
        want = (Q * np.clip(s.mean(), 0.85, 1.15)).T
        stiff = lr * mass[b] * reach[b]
        for k in range(3):
            A[4 * b + k, 4 * b + k] += stiff
            R[4 * b + k] += stiff * want[k]
        p = par[b]
        if p >= 0:
            row = np.zeros(4 * B)
            row[4 * b + 3] = 1
            row[4 * p:4 * p + 4] -= [*J[b] - J[p], 1]
            A += lj * mass[b] * np.outer(row, row)
            alike = (lf if finger[b] else ln) * mass[b] * reach[b]
            for k in range(3):
                i, j = (4 * b + k, 4 * p + k)
                A[i, i] += alike
                A[j, j] += alike
                A[i, j] -= alike
                A[j, i] -= alike
        A[4 * b + 3, 4 * b + 3] += 1e-09
    return np.linalg.solve(A, R)


def at_line(s, c, x):
    return np.array([np.interp(x, s, c[:, k]) for k in range(3)])


def guide():
    """Points on the middle line of each finger; its length follows from the knuckle, which goes with the palm."""
    guides.clear()
    sizes = {}
    for f in sorted({n[:-1] for n in tips}, key=lambda f: 'Thumb' in f):
        b1, b2, b3 = (ix[f + k] for k in '123')
        h = par[b1]
        s = F[f + '_so']
        co, cn = (F[f + '_co'], F[f + '_cn'])
        good = ~np.isnan(cn[:, 0])
        good0 = ~np.isnan(co[:, 0])
        Hx = X[4 * h:4 * h + 4]
        knuckle = (J[b1] - J[h]) @ Hx[:3] + Hx[3]
        s2 = s[np.nanargmin(np.linalg.norm(co - J[b2], axis=1))]
        s3 = s[np.nanargmin(np.linalg.norm(co - J[b3], axis=1))]
        r = float(F[f + '_ratio'])
        sizes[f] = r
        end = {'Pinky': 0.046, 'Thumb': 0.046}.get(f[-5:], 0.07)
        i = tipc[list(tips).index(f + '3')]
        for x in np.arange(0.006, end, 0.004):
            c = at_line(s[good0], co[good0], x)
            ring = np.nonzero(np.linalg.norm(V - c, axis=1) < 0.012)[0]
            ring = ring[W[ring][:, [b1, b2, b3]].sum(1) > 0.6]
            w = W[ring].mean(0)
            keep = np.zeros(B)
            keep[[b1, b2, b3]] = w[[b1, b2, b3]]
            w = keep / keep.sum()
            row = (w[:, None] * np.concatenate([c - J, np.ones((B, 1))], 1)).ravel()
            guides.append((row, at_line(s[good], cn[good], x * r), [b1, b2, b3][int(np.argmax(w[[b1, b2, b3]]))]))
    print('lengths of the fingers against the old ones', {k: round(float(v), 3) for k, v in sizes.items()})


def report(tag, P):
    N = normals(P)
    ids = pool[::9]
    at, ok = closest(P, N, ids, 0.05)
    off = np.linalg.norm(at[ok] - P[ids][ok], axis=1) * 1000
    h = inhand[ids][ok]
    f = infinger[ids][ok]
    e = np.array([np.linalg.norm(row @ X - to) for row, to, _ in guides] or [0]) * 1000
    print(
        f'{tag}: matched {ok.mean():.2f}, mm median {np.median(off):.2f} 90% {np.percentile(off, 90):.2f}; hands '
        f'{np.median(off[h]):.2f} {np.percentile(off[h], 90):.2f}; fingers {np.median(off[f]):.2f} '
        f'{np.percentile(off[f], 90):.2f} matched {ok[infinger[ids]].mean():.2f}; middle lines median '
        f'{np.median(e):.1f} worst {e.max():.1f}',
        f'{time.time() - t0:.0f}s'
    )


report('start', Phi @ X)
# far, near rotation, joints, neighbours alike, tips, fingers alike, do the fingers look for skin
sched = [(0.06, 0.5, 20, 0.3, 0, 0.3, 0)] * 6 + [(0.03, 0.4, 20, 0.1, 0, 0.1, 0)] * 8 + [(0.03, 0.3, 20, 0.03, 0.3, 0.05, 0)] * 10 + [
    (0.012, 0.2, 10, 0.02, 0.2, 0.03, 1)
] * 12 + [(0.01, 0.08, 5, 0.01, 0.1, 0.02, 1)] * 14 + [
    (0.01, 0.03, 3, 0.005, 0.04, 0.01, 1)
] * 12
for step, (far, lr, lj, ln, lm, lf, feel) in enumerate(sched):
    if step == 14:
        guide()
    P = Phi @ X
    N = normals(P)
    h = pool[inhand[pool] & (feel or ~infinger[pool])] if feel else pool[inhand[pool] & ~infinger[pool]]
    r = pool[~inhand[pool]]
    ids = np.concatenate([rng.choice(h, min(6000, len(h)), False), rng.choice(r, 7000, False)])
    at, ok = closest(P, N, ids, far)
    ids, at = (ids[ok], at[ok])
    off = at - P[ids]
    n = N[ids]
    along = n * (off * n).sum(1, keepdims=True)
    target = P[ids] + along + 0.35 * (off - along)
    X = solve(ids, target, lr, lj, ln, lm, lf)
    if step in (5, 13, 23, 35, 49, 61):
        report(f'bones {step + 1}', Phi @ X)
P = Phi @ X
np.savez(WORK + '/laid.npz', X=X, P=P, guides=np.array([g[1] for g in guides]))
s = show.Studio()
s.mesh(tv, tt, (0.62, 0.62, 0.62))
s.mesh(P, T, (0.85, 0.25, 0.2))
s.shoot('reg', ['front', 'left', 'handLf', 'handLo', 'handLb', 'handLi', 'face34', 'headside', 'feet'])
s = show.Studio()
o = s.mesh(tv, tt, (0.62, 0.62, 0.62))
b = o.active_material.node_tree.nodes
[setattr(x.inputs['Alpha'], 'default_value', 0.45) for x in b if x.type == 'BSDF_PRINCIPLED']
o.active_material.surface_render_method = 'BLENDED'
bead = np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0], [0, 0, -1]], 'f8')
bt = np.array([[0, 1, 2], [1, 3, 2], [3, 4, 2], [4, 0, 2], [1, 0, 5], [3, 1, 5], [4, 3, 5], [0, 4, 5]])
at = [X[4 * b + 3] for b in range(B)]
s.mesh(
    np.concatenate([p + bead * 0.0028 for p in at]), np.concatenate([bt + 6 * k for k in range(B)]),
    (0.9, 0.05, 0.03), smooth=False
)
s.shoot('joints', ['front', 'left', 'handLf', 'handLo', 'handLb', 'handLi', 'feet'])
print('done', round(time.time() - t0, 1))
