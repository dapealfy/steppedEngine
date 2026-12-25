"""A lighter copy of Tripo's body to measure against, with what is what: 0 skin, 1 cloth, 2 hair.

    light.py -- full|cut

Reads full.npz or cut.npz, writes light.npz or light_cut.npz.
"""

import heapq
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

from places import WORK

t0 = time.time()
which = sys.argv[-1]
d = np.load(f'{WORK}/{which}.npz')
V, T, C = (d['V'], d['T'], d['C'].astype('f'))
bpy.ops.wm.read_factory_settings(use_empty=True)
me = bpy.data.meshes.new('t')
me.vertices.add(len(V))
me.vertices.foreach_set('co', V.ravel())
me.loops.add(T.size)
me.loops.foreach_set('vertex_index', T.ravel())
me.polygons.add(len(T))
me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype='i4'))
me.update(calc_edges=True)
a = me.color_attributes.new('col', 'FLOAT_COLOR', 'POINT')
c = np.ones((len(V), 4), 'f')
c[:, :3] = C
a.data.foreach_set('color', c.ravel())
o = bpy.data.objects.new('t', me)
bpy.context.scene.collection.objects.link(o)
m = o.modifiers.new('d', 'DECIMATE')
m.ratio = 180000 / len(T)
dg = bpy.context.evaluated_depsgraph_get()
e = o.evaluated_get(dg).to_mesh()
e.calc_loop_triangles()
v = np.empty(len(e.vertices) * 3, 'f')
e.vertices.foreach_get('co', v)
v = v.reshape(-1, 3)
n = np.empty(len(v) * 3, 'f')
e.vertices.foreach_get('normal', n)
n = n.reshape(-1, 3)
t = np.empty(len(e.loop_triangles) * 3, 'i4')
e.loop_triangles.foreach_get('vertices', t)
t = t.reshape(-1, 3)
col = np.empty(len(v) * 4, 'f')
e.color_attributes['col'].data.foreach_get('color', col)
col = col.reshape(-1, 4)[:, :3]
print('light', len(v), len(t), round(time.time() - t0, 1))
E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
lum = col @ np.array([0.3, 0.59, 0.11])
dark = lum < 100
lab = np.zeros(len(v), 'i4')
lab[dark & (v[:, 2] > 0.66) & (v[:, 2] < 1.06) & (np.abs(v[:, 0]) < 0.225)] = 1
# hair: what is dark and hangs together with the crown
par = np.where(dark & (v[:, 2] > 1.45), 1, 0)
seen = (v[:, 2] > 1.72) & (par > 0)
for _ in range(400):
    m0 = seen.copy()
    hit = seen[E[:, 0]] | seen[E[:, 1]]
    seen[E[hit].ravel()] = True
    seen &= par > 0
    if (seen == m0).all():
        break
lab[seen] = 2
adj = [[] for _ in v]
for a_, b_ in E:
    adj[a_].append(b_)
    adj[b_].append(a_)


def majority(l, r):
    for _ in range(r):
        s = np.zeros((len(l), 3))
        np.add.at(s, E[:, 0], np.eye(3)[l[E[:, 1]]])
        np.add.at(s, E[:, 1], np.eye(3)[l[E[:, 0]]])
        s[np.arange(len(l)), l] += 1.5
        l = s.argmax(1)
    return l


lab = majority(lab, 3)
print('labels', np.bincount(lab))


def tips(sign):
    m = np.nonzero(
        (v[:, 0] * sign > 0.2) & (v[:, 2] < 1.0) & (lab == 0) & (v[:, 2] > 0.6) & (np.abs(v[:, 0]) > 0.235)
    )[0]
    inside = np.zeros(len(v), bool)
    inside[m] = True
    start = m[v[m, 2] > 0.94]
    dist = np.full(len(v), np.inf)
    q = [(0.0, int(i)) for i in start]
    for i in start:
        dist[i] = 0
    heapq.heapify(q)
    while q:
        d0, i = heapq.heappop(q)
        if d0 > dist[i]:
            continue
        for j in adj[i]:
            if inside[j]:
                nd = d0 + float(np.linalg.norm(v[i] - v[j]))
                if nd < dist[j]:
                    dist[j] = nd
                    heapq.heappush(q, (nd, j))
    ok = np.isfinite(dist) & inside
    ids = np.nonzero(ok)[0]
    found = []
    for i in ids[np.argsort(-dist[ids])]:
        if all((np.linalg.norm(v[i] - v[j]) > 0.0145 for j in found)):
            near = ids[np.linalg.norm(v[ids] - v[i], axis=1) < 0.012]
            if dist[i] >= dist[near].max() - 1e-06:
                found.append(int(i))
        if len(found) >= 9:
            break
    return [(v[i].round(4).tolist(), round(float(dist[i]), 3)) for i in found]


for s in (1, -1):
    print('side', s)
    for it in tips(s):
        print('   ', it)
np.savez(WORK + '/' + dict(full='light.npz', cut='light_cut.npz')[which], v=v, n=n, t=t, col=col, lab=lab)
print(round(time.time() - t0, 1))
