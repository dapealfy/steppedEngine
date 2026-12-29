"""Makes of the blue shirt that lies on him what he wears: its outside goes to where the lining has
gone, its hems are turned inside, and every place learns which bones it goes along with.

    wear.py

Reads clothes/shirt/apart.npz and hung.npz, rig_wide.npz, old.npz and clothes/shorts/fit.npz, writes
clothes/shirt/fit.npz.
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
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))
# Tripo's cloth is so thick, and this much is left of it. How far a hem is turned inside.
THICK, LEFT, HEM = 0.0056, 0.0014, 0.022
# Where its sleeve and its side meet under his left arm.
UNDER = (0.190, 0.0, 1.235)


def normals(p, t):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    return unit(np.stack([sum((np.bincount(t[:, a], f[:, c], len(p)) for a in range(3))) for c in range(3)], 1))


def edges(T):
    return np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)


def even(x, k, E, by=0.6):
    dg = np.maximum(np.bincount(E.ravel(), minlength=len(x)), 1)[:, None]
    for _ in range(k):
        x = (1 - by) * x + by * np.stack(
            [np.bincount(E[:, 0], x[E[:, 1], c], len(x)) + np.bincount(E[:, 1], x[E[:, 0], c], len(x)) for c in range(x.shape[1])], 1
        ) / dg
    return x


A = np.load(f'{WORK}/clothes/shirt/apart.npz')
H = np.load(f'{WORK}/clothes/shirt/hung.npz')
flat, t = A['V'], A['T']
v0, v1, lt = H['v0'], H['v'], H['t']
was = flat * H['size'] + H['at']

# How each place of the lining has turned on its way.
def frames(p):
    e = unit(p[lt[:, 1]] - p[lt[:, 0]])
    n = unit(np.cross(e, p[lt[:, 2]] - p[lt[:, 0]]))
    return np.stack([e, np.cross(n, e), n], 2)


def turns(m):
    """The turns closest to some matrices."""
    u, _, w = np.linalg.svd(m)
    u[:, :, 2] *= np.sign(np.linalg.det(u @ w))[:, None]
    return u @ w


T = np.einsum('nij,nkj->nik', frames(v1), frames(v0)).reshape(-1, 9)
size = np.linalg.norm(np.cross(v0[lt[:, 1]] - v0[lt[:, 0]], v0[lt[:, 2]] - v0[lt[:, 0]]), axis=1)
R = np.stack([sum(np.bincount(lt[:, a], T[:, c] * size, len(v0)) for a in range(3)) for c in range(9)], 1)
R /= sum(np.bincount(lt[:, a], size, len(v0)) for a in range(3))[:, None]
LE = edges(lt)
fine, broad = even(R, 2, LE), even(R, 30, LE)
n0 = unit(even(normals(v0, lt), 3, LE))
tree = BVHTree.FromPolygons(v0.tolist(), lt.tolist())
face, at = np.zeros(len(was), int), np.zeros_like(was)
for i, p in enumerate(was.tolist()):
    a, _, k, _ = tree.find_nearest(p)
    face[i], at[i] = k, a
c = lt[face]
area = lambda a, b, c: np.linalg.norm(np.cross(b - a, c - a), axis=1)
share = np.stack([area(at, v0[c[:, 1]], v0[c[:, 2]]), area(at, v0[c[:, 0]], v0[c[:, 2]]), area(at, v0[c[:, 0]], v0[c[:, 1]])], 1)
share /= share.sum(1, keepdims=True)
first = share
mix_of = lambda x, c, share: (x[c] * share[..., None]).sum(1)
mix = lambda x: mix_of(x, c, first)
away = was - at
# the lining faces him
out = -unit(mix(n0))
high = (away * out).sum(1)
print('outside above the lining, mm: 5/25/50/75/95/100 %', (np.percentile(high, [5, 25, 50, 75, 95, 100]) * 1000).round(1))
# What is thicker than cloth keeps standing out: collar, pocket and the strip with the buttons.
less = np.where(high < THICK, high * LEFT / THICK, high - THICK + LEFT)
away += out * (less - high)[:, None]
far = ramp(np.linalg.norm(away, axis=1), 0.003, 0.014)[:, None]
turn = turns((mix(fine) * (1 - far) + mix(broad) * far).reshape(-1, 3, 3))
v = mix(v1) + np.einsum('nij,nj->ni', turn, away)
E = edges(t)
v = even(v, 1, E, 0.35)

# The hems are turned inside.
e = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1)
u, one, count = np.unique(e, axis=0, return_inverse=True, return_counts=True)
rim = u[count == 1]
label = np.arange(len(v))
while True:
    m = np.minimum(label[rim[:, 0]], label[rim[:, 1]])
    q = label.copy()
    np.minimum.at(q, rim[:, 0], m)
    np.minimum.at(q, rim[:, 1], m)
    q = q[q]
    if (q == label).all():
        break
    label = q
kind = np.zeros(len(v), int)
for k in np.unique(label[rim[:, 0]]):
    ids = np.unique(rim[label[rim[:, 0]] == k])
    p = v[ids]
    m = (p.min(0) + p.max(0)) / 2
    which = 1 if m[2] < 1.0 else 2 if abs(m[0]) > 0.12 else 0
    print('  rim', ['neck', 'hem', 'sleeve'][which], len(ids), 'corners, middle', m.round(3), 'wide', np.ptp(p, 0).round(3))
    kind[ids] = which
rim = rim[(kind[rim] > 0).all(1)]
# How far away the hems are along the cloth: a sleeve ends close to his side, which has no hem there.
far = np.full(len(v), 9.0)
far[np.unique(rim)] = 0
long = np.linalg.norm(v[E[:, 0]] - v[E[:, 1]], axis=1)
for _ in range(16):
    np.minimum.at(far, E[:, 0], far[E[:, 1]] + long)
    np.minimum.at(far, E[:, 1], far[E[:, 0]] + long)
folded = np.nonzero((far[t] < HEM).all(1))[0]
inner = t[folded]
own = np.unique(inner)
place = np.full(len(v), -1)
place[own] = np.arange(len(own)) + len(v)
n = normals(v, t)
low = v[own] - n[own] * (0.0011 + 0.0013 * ramp(far[own], 0, 0.006))[:, None]
# along the rim, from the outside to the inside
way = {}
for k, it in enumerate(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]).tolist()):
    way[tuple(it)] = (3 * (k % len(t)) + k // len(t), 3 * (k % len(t)) + (k // len(t) + 1) % 3)
strip, there = [], []
for a, b in rim.tolist():
    if (a, b) not in way:
        a, b = b, a
    if place[a] < 0 or place[b] < 0:
        continue
    strip += [[b, a, place[a]], [b, place[a], place[b]]]
    x, y = way[a, b]
    there += [[y, x, x], [y, x, y]]
# What is turned inside has the same places in the picture as the outside: which corner of which triangle.
like = np.concatenate([np.arange(3 * len(t)).reshape(-1, 3), folded[:, None] * 3 + [2, 1, 0], np.array(there)])


# The pieces that it is sewn of, as far as they have places of their own in the picture.
def piece_of(p, high):
    x, y, z = np.abs(p[:, 0]), p[:, 1], p[:, 2]
    out = np.where(y > np.where(z > 0.2, 0.05, 0.0), 3, np.where(p[:, 0] > -0.021, 2, 1))
    out[(x - 0.24 > 0.333 * (z - 0.11)) & ((z > 0.10) | (x > 0.27))] = 4
    out[(out == 4) & (p[:, 0] < 0)] = 5
    out[(z > 0.24) & (x < 0.19) & (high > 0.0032)] = 6
    return out


piece = piece_of(flat[t].mean(1), less[t].mean(1))
e = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1)
order = np.lexsort((e[:, 1], e[:, 0]))
f = np.tile(np.arange(len(t)), 3)[order]
k = np.nonzero((e[order][1:] == e[order][:-1]).all(1))[0]
beside = np.stack([f[k], f[k + 1]], 1)
for turn in range(6):
    # what is alone goes to whatever lies around it
    label = np.arange(len(t))
    a = beside[piece[beside[:, 0]] == piece[beside[:, 1]]]
    while True:
        m = np.minimum(label[a[:, 0]], label[a[:, 1]])
        q = label.copy()
        np.minimum.at(q, a[:, 0], m)
        np.minimum.at(q, a[:, 1], m)
        q = q[q]
        if (q == label).all():
            break
        label = q
    ids, inv, many = np.unique(label, return_inverse=True, return_counts=True)
    biggest = {p: max(np.nonzero(piece[ids] == p)[0], key=lambda i: many[i]) for p in np.unique(piece)}
    alone = np.array([i != biggest[piece[ids[i]]] for i in range(len(ids))])
    if not alone.any():
        break
    for i in np.nonzero(alone)[0]:
        m = inv[beside] == i
        x = beside[m[:, 0] != m[:, 1]]
        o = np.where(inv[x[:, 0]] == i, x[:, 1], x[:, 0])
        if len(o):
            piece[inv == i] = np.bincount(piece[o]).argmax()
print('pieces', np.bincount(piece)[1:])
count = len(v)
v = np.concatenate([v, low])
lining = np.zeros(len(v), 'f4')
lining[count:] = 1
# the collar goes on over its edge and down inside
within = ((less < 0.0006) & (flat[:, 2] > 0.2) & (np.abs(flat[:, 0]) < 0.19)).astype('f8')
lining[:count] = even(within[:, None], 4, E)[:, 0] > 0.5
t = np.concatenate([t, place[inner][:, ::-1], np.array(strip)])
flat, less = np.concatenate([flat, flat[own]]), np.concatenate([less, less[own]])
piece = np.concatenate([piece, piece[folded], piece[np.array(there)[:, 0] // 3]])

# It follows the bones like the skin below it, but much more evenly. All its layers lie on the lining and go
# along with it, so that none of them can come through another one. And his neck turns inside the collar.
Z = np.load(f'{WORK}/rig_wide.npz')
names = [str(x) for x in np.load(f'{WORK}/old.npz')['names']]
bv, bt, W = Z['v'].astype('f8'), Z['t'], Z['W'].astype('f8')
bn = normals(bv, bt)
hand = W[:, [i for i, x in enumerate(names) if 'Hand' in x]].sum(1)
near = np.nonzero((bv[:, 2] > 0.8) & (bv[:, 2] < 1.53) & (hand < 0.05))[0]
W = W[near]
neck = [i for i, x in enumerate(names) if x in ('Neck', 'Head', 'Jaw')]
W[:, names.index('Spine2')] += W[:, neck].sum(1)
W[:, neck] = 0
o, on = v1, -normals(v1, lt)
w = np.zeros((len(o), W.shape[1]))
for s in range(0, len(o), 256):
    x, m = o[s:s + 256], on[s:s + 256]
    d2 = ((x[:, None] - bv[near][None]) ** 2).sum(2)
    c = m @ bn[near].T
    d2 = np.where(c > 0.0, d2, 9.0)
    lo = np.sqrt(d2.min(1, keepdims=True))
    g = np.exp(-((np.sqrt(d2) - lo) ** 2) / (2 * 0.012**2)) * np.clip(c / 0.5, 0, 1)
    w[s:s + 256] = g @ W / np.maximum(g.sum(1, keepdims=True), 1e-9)
w = even(w, 12, LE)
S = np.load(f'{WORK}/clothes/shorts/fit.npz')
i = np.nonzero(o[:, 2] < 1.15)[0]
g = np.zeros((len(i), W.shape[1]))
for s in range(0, len(i), 512):
    d = np.sqrt(((o[i[s:s + 512], None] - S['v'][None]) ** 2).sum(2))
    k = np.exp(-((d - d.min(1, keepdims=True)) ** 2) / (2 * 0.02**2))
    g[s:s + 512] = k @ S['W'] / k.sum(1, keepdims=True)
share = (1 - ramp(o[i, 2], 0.99, 1.12))[:, None]
w[i] = w[i] * (1 - share) + g * share
under = even(w, 7, LE)
# Under his arms the cloth goes over from the trunk to the arm as slowly as his skin does, or it tears there when an
# arm goes up.
pit = 1 - ramp(np.linalg.norm((o - [0, 0, UNDER[2]]) * [1, 0.6, 1] - np.sign(o[:, :1]) * [UNDER[0], 0, 0], axis=1), 0.05, 0.10)[:, None]
for _ in range(90):
    under += pit * (even(under, 1, LE) - under)
c = lt[face]
w = mix_of(under, c, first)
# around the collar whatever is close to each other goes the same way
o = v[:count]
i = np.nonzero((o[:, 2] > 1.31) & (np.abs(o[:, 0]) < 0.20))[0]
k = np.nonzero(v1[:, 2] > 1.24)[0]
share = (ramp(o[i, 2], 1.31, 1.37) * (1 - ramp(np.abs(o[i, 0]), 0.13, 0.20)))[:, None]
for s in range(0, len(i), 512):
    d2 = ((o[i[s:s + 512], None] - v1[k][None]) ** 2).sum(2)
    g = np.exp(-(d2 - d2.min(1, keepdims=True)) / (2 * 0.014**2))
    w[i[s:s + 512]] += share[s:s + 512] * (g @ under[k] / g.sum(1, keepdims=True) - w[i[s:s + 512]])
w = even(w, 4, E)
w = np.concatenate([w, w[own]])
w = np.maximum(w - (-np.sort(-w, 1)[:, 4:5]), 0)
w /= w.sum(1, keepdims=True)
n = normals(v, t)
print('corners', len(v), 'triangles', len(t), 'of them turned inside', len(inner) + len(strip), f'{time.time() - t0:.0f}s')
np.savez(f'{WORK}/clothes/shirt/fit.npz', v=v, n=n, t=t.astype('i4'), W=w.astype('f4'), lining=lining, flat=flat, high=less, piece=piece, like=like)
s = show.Studio()
s.mesh(bv, bt, (0.55, 0.42, 0.34))
s.mesh(S['v'], S['t'], (0.3, 0.3, 0.32))
s.mesh(v, t, (0.36, 0.46, 0.60))
M, size = (0, 0, 1.18), (900, 1000)
s.shoot('worn', [('a', (0, -1, 0), M, 0.95, size), ('b', (0, 1, 0), M, 0.95, size), ('c', (1, 0, 0), M, 0.95, size), ('d', (0.7, 1, 0.3), M, 0.95, size), ('e', (-0.7, -1, 0.1), M, 0.95, size), ('f', (0, -1, 0.9), (0, 0, 1.4), 0.6, size), ('g', (0.3, -1, 0.2), (0.02, 0, 1.36), 0.42, size), ('h', (0.4, -1, -0.5), (0.0, 0, 0.95), 0.6, size)])
print(f'{time.time() - t0:.0f}s')
