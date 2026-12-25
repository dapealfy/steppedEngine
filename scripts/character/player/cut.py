"""Parts the fingers, which Tripo let grow together by threads, on the full model, and closes the holes.

Reads full.npz and hands.npz, writes cut.npz.
"""

import heapq
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from places import WORK

t0 = time.time()
d = dict(np.load(WORK + '/full.npz'))
V, T, uv = (d['V'].astype('f8'), d['T'], d['uv'])
H = np.load(WORK + '/hands.npz')


def floods(V, T, region, tips):
    """Which tip each corner is nearest to over the skin."""
    t = T[region]
    ids = np.unique(t)
    where = -np.ones(len(V), 'i8')
    where[ids] = np.arange(len(ids))
    t = where[t]
    P = V[ids]
    e = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
    w = np.linalg.norm(P[e[:, 0]] - P[e[:, 1]], axis=1)
    order = np.argsort(np.concatenate([e[:, 0], e[:, 1]]), kind='stable')
    to = np.concatenate([e[:, 1], e[:, 0]])[order]
    ww = np.concatenate([w, w])[order]
    start = np.searchsorted(np.concatenate([e[:, 0], e[:, 1]])[order], np.arange(len(ids) + 1))
    to, ww, start = (to.tolist(), ww.tolist(), start.tolist())
    D = [1000000000.0] * len(ids)
    lab = [-1] * len(ids)
    q = []
    for k, p in enumerate(tips):
        i = int(np.argmin(np.linalg.norm(P - p, axis=1)))
        D[i] = 0.0
        lab[i] = k
        q.append((0.0, i))
    heapq.heapify(q)
    while q:
        x, i = heapq.heappop(q)
        if x > D[i]:
            continue
        for a in range(start[i], start[i + 1]):
            j = to[a]
            n = x + ww[a]
            if n < D[j]:
                D[j] = n
                lab[j] = lab[i]
                heapq.heappush(q, (n, j))
    return (ids, np.array(lab), np.array(D))


gone = np.zeros(len(T), bool)
C = V[T].mean(1)
whose = -np.ones(len(V), 'i4')
for side, sx in (('Left', 1), ('Right', -1)):
    region = (C[:, 0] * sx > 0.245) & (C[:, 2] < 0.835) & (C[:, 2] > 0.7)
    names = [f'{side}Hand{f}Tip' for f in ('Index', 'Middle', 'Ring', 'Pinky')]
    for turn in range(6):
        live = region & ~gone
        ids, lab, D = floods(V, T, live, [H[n] for n in names])
        full = -np.ones(len(V), 'i4')
        full[ids] = lab
        l = full[T[live]]
        mixed = (l.max(1) != l.min(1)) & (l.min(1) >= 0) & (C[live][:, 2] < 0.8085)
        idx = np.nonzero(live)[0][mixed]
        print(
            side, 'round', turn, 'triangles that join two fingers', len(idx), 'at z',
            np.round(C[idx][:, 2].min(), 4) if len(idx) else '', np.round(C[idx][:, 2].max(), 4) if len(idx) else ''
        )
        if not len(idx):
            whose[ids] = lab + (0 if sx > 0 else 10)
            break
        near = np.zeros(len(V), bool)
        spots = V[np.unique(T[idx])]
        cand = np.unique(T[live])
        for i in range(0, len(spots), 200):
            near[cand] |= (np.linalg.norm(V[cand][:, None] - spots[None, i:i + 200], axis=2) < 0.0006).any(1)
        gone |= live & near[T].any(1)
print('taken out', gone.sum(), f'{time.time() - t0:.0f}s')
keep = T[~gone]
kuv = uv[~gone]
# edges with one side only, joined to loops
E = np.concatenate([keep[:, [0, 1]], keep[:, [1, 2]], keep[:, [2, 0]]])
key = np.sort(E, 1)
k = key[:, 0].astype('i8') * len(V) + key[:, 1]
u, inv, cnt = np.unique(k, return_inverse=True, return_counts=True)
rim = E[cnt[inv] == 1]
box = (np.abs(V[rim[:, 0], 0]) > 0.245) & (V[rim[:, 0], 2] < 0.83) & (V[rim[:, 0], 2] > 0.7)
print('open edges in all', len(rim), 'at the fingers', box.sum())
rim = rim[box]
nxt = {}
# the other way round, to face outwards
for a, b in rim.tolist():
    nxt.setdefault(b, []).append(a)
loops = []
while nxt:
    s = next(iter(nxt))
    loop = [s]
    cur = s
    while True:
        o = nxt.get(cur)
        if not o:
            break
        n = o.pop()
        if not o:
            del nxt[cur]
        if n == s:
            break
        loop.append(n)
        cur = n
        if len(loop) > 5000:
            break
    loops.append(loop)
print('holes', [len(l) for l in loops])
parted, quads = ([], [])
for l in loops:
    w = whose[l]
    turns = [i for i in range(len(l)) if w[i] != w[i - 1]]
    if len(turns) == 2:
        i, j = turns
        one = l[i:j]
        two = l[j:] + l[:i]
        parted += [one, two]
        quads += [[one[-1], two[0], two[-1]], [one[-1], two[-1], one[0]]]
        print('  a hole along two fingers, parted into', len(one), len(two))
    else:
        parted.append(l)
        print('  a hole on', sorted(set(w.tolist())), len(turns))
loops = parted
byc = {}
for f, tr in enumerate(keep):
    pass
first = np.full(len(V), -1)
first[keep.ravel()] = np.arange(keep.size)
newV, newT, newuv = ([V], [keep], [kuv])
n = len(V)
soft = []
for l in loops:
    if len(l) < 3:
        continue
    c = V[l].mean(0)
    newV.append(c[None])
    m = n
    n += 1
    uvc = kuv.reshape(-1, 2)[first[l[0]]]
    tr = [[a, b, m] for a, b in zip(l, l[1:] + l[:1])]
    newT.append(np.array(tr, 'i4'))
    newuv.append(np.tile(uvc, (len(tr), 3, 1)).astype('f'))
    soft.append((l, m))
if quads:
    newT.append(np.array(quads, 'i4'))
    newuv.append(np.stack([np.tile(kuv.reshape(-1, 2)[first[q[0]]], (3, 1)) for q in quads]).astype('f'))
V = np.concatenate(newV)
T = np.concatenate(newT)
uv = np.concatenate(newuv)
# smooth the stubs
E = np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)
seeds = np.array([i for l, m in soft for i in l + [m]])
ring = np.zeros(len(V), bool)
ring[seeds] = True
for _ in range(6):
    hit = ring[E[:, 0]] | ring[E[:, 1]]
    ring[E[hit].ravel()] = True
e = E[ring[E[:, 0]] | ring[E[:, 1]]]
mv = np.nonzero(ring)[0]
for _ in range(60):
    s = np.zeros((len(V), 3))
    c = np.zeros(len(V))
    for a, b in ((0, 1), (1, 0)):
        for k in range(3):
            s[:, k] += np.bincount(e[:, a], V[e[:, b], k], len(V))
        c += np.bincount(e[:, a], minlength=len(V))
    V[mv] += 0.6 * (s[mv] / np.maximum(c[mv], 1)[:, None] - V[mv])
Cc = np.concatenate([d['C'], np.stack([d['C'][l].mean(0) for l, m in soft]).astype('u1')]) if soft else d['C']
np.savez(WORK + '/cut.npz', V=V.astype('f'), T=T.astype('i4'), uv=uv.astype('f'), C=Cc, scale=d['scale'])
print('corners', len(V), 'triangles', len(T), f'{time.time() - t0:.0f}s')
