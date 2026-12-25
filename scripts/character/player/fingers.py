"""The middle line of every finger from its tip on, on the old body and on Tripo's: rings that lie equally
far from the tip over the skin. Between two fingers the web shows how long they are.

Reads old.npz and light.npz, writes fingers.npz.
"""

import heapq
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from places import WORK

K = np.load(WORK + '/old.npz')
L = np.load(WORK + '/light.npz')
V, T = (K['body_v'].astype('f8'), K['body_t'])
names = [str(x) for x in K['names']]
ix = {n: i for i, n in enumerate(names)}
J = K['heads'].astype('f8')
tail = K['tails'].astype('f8')
W = K['body_w'].astype('f8')
W /= np.maximum(W.sum(1, keepdims=True), 1e-09)
tv, tt = (L['v'].astype('f8'), L['t'])
goals = {
    'LeftHandMiddle': (0.2768, -0.0382, 0.7288), 'LeftHandRing': (0.2776, -0.0178, 0.7365),
    'LeftHandIndex': (0.2769, -0.0732, 0.7325), 'LeftHandPinky': (0.28, 0.0125, 0.7544),
    'LeftHandThumb': (0.2561, -0.0829, 0.7942), 'RightHandMiddle': (-0.2767, -0.0422, 0.7269),
    'RightHandRing': (-0.2794, -0.0177, 0.7354), 'RightHandIndex': (-0.278, -0.0722, 0.7318),
    'RightHandPinky': (-0.2799, 0.0119, 0.7543), 'RightHandThumb': (-0.2576, -0.0787, 0.7933)
}


def links(V, T, keep):
    # neighbours, also across the two triangles at an edge so that the way is nearly straight
    _, same = np.unique(np.round(V * 1000000.0).astype('i8'), axis=0, return_inverse=True)
    same = same.ravel()
    t = same[T]
    t = t[keep[t].all(1)] if keep is not None else t
    return (same, t)


def way(V, T, start, far):
    near = np.linalg.norm(V - V[start], axis=1) < far
    ids = np.nonzero(near)[0]
    where = -np.ones(len(V), 'i8')
    where[ids] = np.arange(len(ids))
    t = where[T]
    t = t[(t >= 0).all(1)]
    P = V[ids]
    e = {}
    nb = [set() for _ in ids]
    for a, b, c in t.tolist():
        nb[a] |= {b, c}
        nb[b] |= {a, c}
        nb[c] |= {a, b}
        for (x, y), z in (((a, b), c), ((b, c), a), ((c, a), b)):
            k = (min(x, y), max(x, y))
            e.setdefault(k, []).append(z)
    for (x, y), z in e.items():
        if len(z) == 2:
            nb[z[0]].add(z[1])
            nb[z[1]].add(z[0])
    d = np.full(len(ids), np.inf)
    s = where[start]
    d[s] = 0
    q = [(0.0, s)]
    while q:
        w, i = heapq.heappop(q)
        if w > d[i]:
            continue
        for j in nb[i]:
            n = w + np.linalg.norm(P[i] - P[j])
            if n < d[j]:
                d[j] = n
                heapq.heappush(q, (n, j))
    return (ids, P, d)


def path(V, T, a, z, far=0.13):
    """The shortest way over the skin between two tips, and how far along it the web lies: its highest place."""
    mid = np.argmin(np.linalg.norm(V - (V[a] + V[z]) / 2, axis=1))
    near = np.linalg.norm(V - V[a], axis=1) < far
    ids = np.nonzero(near)[0]
    where = -np.ones(len(V), 'i8')
    where[ids] = np.arange(len(ids))
    t = where[T]
    t = t[(t >= 0).all(1)]
    P = V[ids]
    nb = [set() for _ in ids]
    for x, y, w in t.tolist():
        nb[x] |= {y, w}
        nb[y] |= {x, w}
        nb[w] |= {x, y}
    d = np.full(len(ids), np.inf)
    back = -np.ones(len(ids), 'i8')
    s, e = (where[a], where[z])
    d[s] = 0
    q = [(0.0, s)]
    while q:
        w, i = heapq.heappop(q)
        if i == e:
            break
        if w > d[i]:
            continue
        for j in nb[i]:
            n = w + np.linalg.norm(P[i] - P[j])
            if n < d[j]:
                d[j] = n
                back[j] = i
                heapq.heappush(q, (n, j))
    way = [e]
    while way[-1] != s:
        way.append(back[way[-1]])
    way = np.array(way)
    top = way[np.argmax(P[way][:, 2])]
    return (d[top], d[e] - d[top], P[top])


def line(V, T, start, far=0.1, step=0.002):
    ids, P, d = way(V, T, start, far)
    s = np.arange(0.004, 0.09, step)
    mid = []
    wide = []
    for a in s:
        r = P[np.abs(d - a) < step]
        if len(r) < 5:
            mid.append([np.nan] * 3)
            wide.append(np.nan)
            continue
        # the middle between the outermost corners, whatever their number on each side
        c = r.mean(0)
        for _ in range(3):
            u = r - c
            l = np.linalg.norm(u, axis=1)
            w = 1 / np.maximum(l, 0.0001)
            c = 0.5 * (r.max(0) + r.min(0)) * 0.5 + 0.5 * r.mean(0)
        mid.append(c)
        wide.append(np.linalg.norm(r - c, axis=1).max())
    return (s, np.array(mid), np.array(wide))


def best(V, T, start):
    near = np.nonzero(np.linalg.norm(V - V[start], axis=1) < 0.007)[0]
    near = near[::max(1, len(near) // 10)]
    score = []
    for s in near:
        ids, P, d = way(V, T, s, 0.045)
        w = []
        for a in (0.012, 0.018, 0.024):
            r = P[np.abs(d - a) < 0.0015]
            w.append(np.linalg.norm(r - r.mean(0), axis=1).max())
        score.append(np.mean(w))
    return near[int(np.argmin(score))]


out = {}
tip_of = {}
for f, g in goals.items():
    b3 = ix[f + '3']
    m = np.nonzero(W[:, b3] > 0.5)[0]
    tip = best(V, T, m[np.argmax((V[m] - J[b3]) @ (tail[b3] - J[b3]))])
    new = best(tv, tt, np.argmin(np.linalg.norm(tv - g, axis=1)))
    tip_of[f] = (tip, new)
    so, co, wo = line(V, T, tip)
    sn, cn, wn = line(tv, tt, new)
    out[f + '_so'] = so
    out[f + '_co'] = co
    out[f + '_cn'] = cn
    out[f + '_tip'] = np.array([tip, new])
for side in ('Left', 'Right'):
    row = [side + 'Hand' + k for k in ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky')]
    ratio = {f: [] for f in row}
    for a, z in zip(row[:-1], row[1:]):
        o = path(V, T, tip_of[a][0], tip_of[z][0])
        n = path(tv, tt, tip_of[a][1], tip_of[z][1])
        print(
            f'{a:16s}-{z[len(side) + 4:]:7s} web at old {o[0] * 1000:.0f} {o[1] * 1000:.0f} new {n[0] * 1000:.0f} '
            f'{n[1] * 1000:.0f} mm from the tips; there',
            np.round(o[2], 3), np.round(n[2], 3)
        )
        if 'Thumb' not in a:
            ratio[a].append(n[0] / o[0])
            ratio[z].append(n[1] / o[1])
        else:
            ratio[a].append(n[0] / o[0])
    for f in row:
        out[f + '_ratio'] = np.array(np.mean(ratio[f]))
        print('   ', f, 'is', round(float(np.mean(ratio[f])), 3), 'times as long')
np.savez(WORK + '/fingers.npz', **out)
