"""The outside of a garment, with a strip of its lining at every opening, thinned out and facing -y.

    thincloth.py -- shirt|shorts|shoe

Reads clothes/NAME/mesh.npz, writes light.npz and full.npz beside it.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import show
from places import WORK

name = sys.argv[-1]
t0 = time.time()
want = dict(shirt=15000, shorts=15000, shoe=9000)[name]
strip = dict(shirt=0.022, shorts=0.026, shoe=0.13)[name]
Z = np.load(f'{WORK}/clothes/{name}/mesh.npz')
V, T, uv, piece = (Z['V'].astype('f8'), Z['T'], Z['uv'], Z['piece'])
V = np.stack([V[:, 1], -V[:, 0], V[:, 2]], 1)
big = np.bincount(piece).argmax()
keep = piece[T[:, 0]] == big
T, uv = (T[keep], uv[keep])
n = len(V)
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
E = np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)
dg = np.maximum(np.bincount(E.ravel(), minlength=n), 1)
el = np.linalg.norm(V[E[:, 0]] - V[E[:, 1]], axis=1)


def even(x, k):
    x = x.reshape(n, -1)
    for _ in range(k):
        x = 0.4 * x + 0.6 * np.stack(
            [
                np.bincount(E[:, 0], x[E[:, 1], c], n) + np.bincount(E[:, 1], x[E[:, 0], c], n)
                for c in range(x.shape[1])
            ],
            1
        ) / dg[:, None]
    return x


fn = np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]])
vn = unit(np.stack([sum((np.bincount(T[:, a], fn[:, c], n) for a in range(3))) for c in range(3)], 1))


# How much of the sky each place sees.
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'
sc.cycles.device = 'CPU'
sc.cycles.samples = 24
sc.world = bpy.data.worlds.new('w')
sc.world.light_settings.distance = 3.0


def mesh(V, T, nm):
    me = bpy.data.meshes.new(nm)
    me.vertices.add(len(V))
    me.vertices.foreach_set('co', np.asarray(V, 'f').ravel())
    T = np.asarray(T, 'i4')
    me.loops.add(T.size)
    me.loops.foreach_set('vertex_index', T.ravel())
    me.polygons.add(len(T))
    me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype='i4'))
    me.update(calc_edges=True)
    me.shade_smooth()
    o = bpy.data.objects.new(nm, me)
    sc.collection.objects.link(o)
    return o


o = mesh(V, T, 'full')
a = o.data.attributes.new('open', 'FLOAT_COLOR', 'POINT')
o.data.attributes.active_color = a
o.data.materials.append(bpy.data.materials.new('m'))
o.select_set(True)
bpy.context.view_layer.objects.active = o
sc.render.bake.target = 'VERTEX_COLORS'
bpy.ops.object.bake(type='AO')
q = np.empty(n * 4, 'f')
o.data.attributes['open'].data.foreach_get('color', q)
sky = q.reshape(-1, 4)[:, 0]
print(name, 'sky seen', f'{time.time() - t0:.0f}s', np.percentile(sky, [5, 25, 50, 75, 95]).round(2), flush=True)


# Outside or lining.
soft = unit(even(vn, 6))
x, y, z = V.T
if name == 'shoe':
    out = even(sky, 8)[:, 0] > 0.13
else:
    lev = np.clip((z / z.max() * 60).astype(int), 0, 59)
    if name == 'shorts':
        # below the crotch each leg has its own middle
        mid = np.zeros((60, 2, 2))
        for l in range(60):
            for s in (0, 1):
                m = (lev == l) & ((x > 0) == bool(s))
                mid[l, s] = [(x[m].min() + x[m].max()) / 2, (y[m].min() + y[m].max()) / 2] if m.any() else (0, 0)
        gap = np.array([np.abs(x[lev == l]).min() for l in range(60)])
        crotch = np.nonzero(gap > 0.012)[0]
        crotch = crotch[crotch < 45].max(initial=0)
        print('crotch at level', crotch)
        s = (x > 0).astype(int)
        w = np.clip((lev - crotch) / 14.0, 0, 1)
        q = np.stack([mid[lev, s, 0] * (1 - w) + np.clip(x, -0.22, 0.22) * 0.75 * w, mid[lev, s, 1]], 1)
        way = np.stack([x - q[:, 0], y - q[:, 1], 0 * z], 1)
    else:
        top = 0.62
        yc = np.array([(y[lev == l].min() + y[lev == l].max()) / 2 for l in range(60)])
        w = np.clip((z - top) / 0.2, 0, 1)
        way = np.stack([x * (1 - 0.75 * w), y - yc[lev], np.maximum(z - top - 0.12, 0) * 1.2], 1)
    out = (unit(way) * soft).sum(1) + (even(sky, 4)[:, 0] - 0.42) * 1.1 > 0


def parts(m):
    e = E[m[E[:, 0]] & m[E[:, 1]]]
    p = np.arange(n)
    while True:
        k = np.minimum(p[e[:, 0]], p[e[:, 1]])
        q = p.copy()
        np.minimum.at(q, e[:, 0], k)
        np.minimum.at(q, e[:, 1], k)
        q = q[q]
        if (q == p).all():
            return p
        p = q


used = np.zeros(n, bool)
used[T.ravel()] = True
# islands belong to what is around them
for flag in (True, False, True):
    m = (out == flag) & used
    p = parts(m)
    c = np.bincount(p[m], minlength=n)
    small = m & (c[p] < c.max() * 0.25)
    out[small] = not flag
    print('outside' if flag else 'lining', 'main part', c.max(), 'islands turned', small.sum())


# The strip of lining.
d = np.where(out, 0.0, 9.0)
for _ in range(200):
    e = d.copy()
    np.minimum.at(e, E[:, 0], d[E[:, 1]] + el)
    np.minimum.at(e, E[:, 1], d[E[:, 0]] + el)
    if np.abs(e - d)[np.minimum(e, d) < strip * 1.2].max(initial=0) < 1e-07:
        break
    d = e
d = even(np.minimum(d, strip * 2), 4)[:, 0]
near = d < strip
for flag in (False, True):
    m = (near == flag) & used
    p = parts(m)
    c = np.bincount(p[m], minlength=n)
    small = m & (c[p] < c.max() * (0.12 if not flag else 0.02))
    near[small] = not flag
    print('crumbs', 'left out' if not flag else 'kept', '->', int(small.sum()))
kt = near[T].all(1)
print(
    'kept', kt.sum(), 'of', len(T), 'triangles; outside', out[T].all(1).sum(), f'{time.time() - t0:.0f}s',
    flush=True
)


# Thinner.
T2 = T[kt]
ids = np.unique(T2)
w = -np.ones(n, 'i4')
w[ids] = np.arange(len(ids))
T2 = w[T2]
o2 = mesh(V[ids], T2, 'cut')
g = o2.data.attributes.new('lining', 'FLOAT', 'POINT')
g.data.foreach_set('value', (~out[ids]).astype('f'))
m = o2.modifiers.new('d', 'DECIMATE')
m.ratio = want / len(T2)
m.use_collapse_triangulate = True
dgp = bpy.context.evaluated_depsgraph_get()
me = bpy.data.meshes.new_from_object(o2.evaluated_get(dgp), preserve_all_data_layers=True, depsgraph=dgp)
me.calc_loop_triangles()
v = np.empty(len(me.vertices) * 3, 'f')
me.vertices.foreach_get('co', v)
v = v.reshape(-1, 3)
t = np.empty(len(me.loop_triangles) * 3, 'i4')
me.loop_triangles.foreach_get('vertices', t)
t = t.reshape(-1, 3)
li = np.empty(len(v), 'f')
me.attributes['lining'].data.foreach_get('value', li)
ids = np.unique(t)
w = -np.ones(len(v), 'i4')
w[ids] = np.arange(len(ids))
v, li, t = (v[ids], li[ids], w[t])
u, c = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0, return_counts=True)
print(
    'light', len(v), 'corners', len(t), 'triangles; open edges', (c == 1).sum(), 'shared by 3+', (c > 2).sum(),
    f'{time.time() - t0:.0f}s', flush=True
)
np.savez(f'{WORK}/clothes/{name}/light.npz', v=v, t=t, lining=li)
np.savez(f'{WORK}/clothes/{name}/full.npz', V=V.astype('f4'), T=T, uv=uv, out=out)
C = tuple((v.min(0) + v.max(0)) / 2)
h = np.ptp(v, 0).max() * 1.08
s = show.Studio()
s.mesh(v, t, np.where(li[:, None] > 0.5, [[0.7, 0.12, 0.05]], [[0.45, 0.47, 0.5]]))
s.shoot(
    name + '_l',
    [
        ('a', (0.25, -1, 0), C, h, (560, 560)), ('b', (-0.25, 1, 0.1), C, h, (560, 560)),
        ('c', (0.4, -0.5, 1), C, h, (560, 560)), ('d', (0.3, -0.3, -1), C, h, (560, 560))
    ]
)
print(f'{time.time() - t0:.0f}s')
