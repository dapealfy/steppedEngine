"""The colours of a garment from Tripo, and how deep its seams and folds are, looked up on the full model
for every pixel of the flat pieces of the light one.

    clothbake.py -- shirt|shorts

Reads clothes/NAME/full.npz, colour.npy and fit.npz, and clothlay.npz, writes clothes/NAME/pixels.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from places import WORK

name = sys.argv[-1]
t0 = time.time()
N = 4096
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
lin = lambda c: np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
full = np.load(f'{WORK}/clothes/{name}/full.npz')
V, T, fuv = (full['V'].astype('f8'), full['T'], full['uv'].astype('f8'))
col = lin(np.load(f'{WORK}/clothes/{name}/colour.npy') / 255.0).astype('f4')
F = np.load(f'{WORK}/clothes/{name}/fit.npz')
v, t = (F['flat'].astype('f8'), F['t'])
lay = np.load(WORK + '/clothlay.npz')
uv = lay[name + '_uv']
n = len(V)


def normals(p, t):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    return unit(np.stack([sum((np.bincount(t[:, a], f[:, c], len(p)) for a in range(3))) for c in range(3)], 1))


def sample(uv):
    h, w = col.shape[:2]
    x, y = (uv[..., 0] * w - 0.5, uv[..., 1] * h - 0.5)
    x0, y0 = (np.floor(x).astype(int), np.floor(y).astype(int))
    fx, fy = ((x - x0)[..., None], (y - y0)[..., None])
    g = lambda a, b: col[np.clip(b, 0, h - 1), np.clip(a, 0, w - 1)]
    return (g(x0, y0) * (1 - fx) + g(x0 + 1, y0) * fx) * (1 - fy) + (
        g(x0, y0 + 1) * (1 - fx) + g(x0 + 1, y0 + 1) * fx
    ) * fy


# How deep every place lies between the folds around it.
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'
sc.cycles.device = 'CPU'
sc.cycles.samples = 20
sc.world = bpy.data.worlds.new('w')
sc.world.light_settings.distance = 0.035
me = bpy.data.meshes.new('f')
me.vertices.add(n)
me.vertices.foreach_set('co', V.astype('f').ravel())
me.loops.add(T.size)
me.loops.foreach_set('vertex_index', T.astype('i4').ravel())
me.polygons.add(len(T))
me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype='i4'))
me.update(calc_edges=True)
me.shade_smooth()
o = bpy.data.objects.new('f', me)
sc.collection.objects.link(o)
a = me.attributes.new('open', 'FLOAT_COLOR', 'POINT')
me.attributes.active_color = a
me.materials.append(bpy.data.materials.new('m'))
o.select_set(True)
bpy.context.view_layer.objects.active = o
sc.render.bake.target = 'VERTEX_COLORS'
bpy.ops.object.bake(type='AO')
q = np.empty(n * 4, 'f')
me.attributes['open'].data.foreach_get('color', q)
deep = q.reshape(-1, 4)[:, 0]
E = np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)
dg = np.maximum(np.bincount(E.ravel(), minlength=n), 1)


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


# only what is narrower than a finger: where the lining touches the outside there are dark patches
deep = even(deep, 2)[:, 0]
deep = np.clip(deep / np.maximum(even(deep, 30)[:, 0], 0.05), 0, 1.15)
corner = sample(fuv)
vc = np.stack(
    [np.bincount(T.ravel(), corner[..., c].ravel(), n) for c in range(3)], 1
) / np.maximum(np.bincount(T.ravel(), minlength=n), 1)[:, None]
lum = vc @ np.array([0.2126, 0.7152, 0.0722])
broad = even(np.log(np.maximum(lum, 0.0001)), 140)[:, 0]
print(
    name, 'depth', np.percentile(deep, [2, 10, 50, 90]).round(2), 'brightness of large patches',
    np.exp(np.percentile(broad, [5, 50, 95])).round(4), f'{time.time() - t0:.0f}s', flush=True
)


# Every pixel of the flat pieces.
who = np.full((N, N), -1, 'i4')
bary = np.zeros((N, N, 2), 'f4')
p = uv * N - 0.5
for i, q in enumerate(p):
    x0, y0 = np.maximum(np.floor(q.min(0) - 0.7), 0).astype(int)
    x1, y1 = np.minimum(np.ceil(q.max(0) + 0.7), N - 1).astype(int)
    X, Y = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
    a, b, c = q
    d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
    if abs(d) < 1e-09:
        continue
    s = ((X - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (Y - a[1])) / d
    r = ((b[0] - a[0]) * (Y - a[1]) - (X - a[0]) * (b[1] - a[1])) / d
    tol = 0.6 / max(np.sqrt(abs(d)), 0.7)
    m = (s >= -tol) & (r >= -tol) & (s + r <= 1 + tol)
    inside = (s >= -1e-06) & (r >= -1e-06) & (s + r <= 1 + 1e-06)
    y, x = (Y[m], X[m])
    put = inside[m] | (who[y, x] < 0)
    y, x = (y[put], x[put])
    who[y, x] = i
    bary[y, x, 0] = np.clip(s[m][put], 0, 1)
    bary[y, x, 1] = np.clip(r[m][put], 0, 1)
Y, X = np.nonzero(who >= 0)
f = who[Y, X]
b = bary[Y, X].astype('f8')
over = np.maximum(b.sum(1), 1)
b /= over[:, None]
w = np.stack([1 - b.sum(1), b[:, 0], b[:, 1]], 1)
vn = normals(v, t)
P = (v[t[f]] * w[..., None]).sum(1)
D = unit((vn[t[f]] * w[..., None]).sum(1))
print('pixels', len(f), f'{time.time() - t0:.0f}s', flush=True)
tree = BVHTree.FromPolygons(V.tolist(), T.tolist())
hit = np.empty(len(f), 'i8')
at = np.empty((len(f), 3))
R = 0.012
ray = tree.ray_cast
near = tree.find_nearest
miss = 0
for i, (q, d) in enumerate(zip(P.tolist(), D.tolist())):
    d = Vector(d)
    q = Vector(q)
    best = None
    h = ray(q + d * R, -d, 2 * R)
    if h[0] is not None and h[1].dot(d) > 0.2:
        best = h
    if best is None:
        best = near(q)
        miss += 1
    at[i] = best[0]
    hit[i] = best[2]
print('looked up, by the nearest place instead', round(miss / len(f), 4), f'{time.time() - t0:.0f}s', flush=True)
A, B, C = (V[T[hit, 0]], V[T[hit, 1]], V[T[hit, 2]])
n_ = np.cross(B - A, C - A)
aa = np.maximum((n_ * n_).sum(1), 1e-30)
w1 = (np.cross(at - A, C - A) * n_).sum(1) / aa
w2 = (np.cross(B - A, at - A) * n_).sum(1) / aa
w = np.clip(np.stack([1 - w1 - w2, w1, w2], 1), 0, 1)
w /= w.sum(1, keepdims=True)
c = sample((fuv[hit] * w[..., None]).sum(1))
l = c @ np.array([0.2126, 0.7152, 0.0722])
fine = np.exp(np.log(np.maximum(l, 0.0001)) - (broad[T[hit]] * w).sum(1))
dp = (deep[T[hit]] * w).sum(1)
np.savez(
    f'{WORK}/clothes/{name}/pixels.npz', Y=Y.astype('i2'), X=X.astype('i2'), colour=c.astype('f4'),
    fine=fine.astype('f4'), deep=dp.astype('f4')
)
print('fine detail 1/10/50/90/99 %', np.percentile(fine, [1, 10, 50, 90, 99]).round(2), f'{time.time() - t0:.0f}s')
