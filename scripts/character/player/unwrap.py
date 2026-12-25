"""Lays the pieces of the skin flat and packs them into one picture; the face gets most of the room.

Reads rig.npz and charts.npz, writes layout.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

from places import WORK

t0 = time.time()
R = np.load(WORK + '/rig.npz')
Z = np.load(WORK + '/charts.npz')
v, t, lab = (R['posed'].astype('f8'), R['t'], R['lab'])
part, names, A = (Z['part'].copy(), [str(x) for x in Z['names']], Z['pair'])
area = np.linalg.norm(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), axis=1) / 2


def pieces(part):
    p = np.arange(len(t))
    a = A[part[A[:, 0]] == part[A[:, 1]]]
    while True:
        m = np.minimum(p[a[:, 0]], p[a[:, 1]])
        new = p.copy()
        np.minimum.at(new, a[:, 0], m)
        np.minimum.at(new, a[:, 1], m)
        new = new[new]
        if (new == p).all():
            return p
        p = new


for _ in range(3):
    ids, inv, cnt = np.unique(pieces(part), return_inverse=True, return_counts=True)
    for c in np.nonzero(cnt < 25)[0]:
        m = inv[A] == c
        x = A[m[:, 0] != m[:, 1]]
        o = np.where(inv[x[:, 0]] == c, x[:, 1], x[:, 0])
        if len(o):
            part[inv == c] = np.bincount(part[o]).argmax()
use = part > 0
T = t[use]
P = part[use]
ids = np.unique(T)
where = -np.ones(len(v), 'i4')
where[ids] = np.arange(len(ids))
T = where[T]
V = v[ids]
bpy.ops.wm.read_factory_settings(use_empty=True)
me = bpy.data.meshes.new('skin')
me.vertices.add(len(V))
me.vertices.foreach_set('co', V.astype('f').ravel())
me.loops.add(T.size)
me.loops.foreach_set('vertex_index', T.astype('i4').ravel())
me.polygons.add(len(T))
me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype='i4'))
me.update(calc_edges=True)
lay = me.uv_layers.new(name='UVMap')
ed = np.empty(len(me.loops), 'i4')
me.loops.foreach_get('edge_index', ed)
ed = ed.reshape(-1, 3)
lo = np.full(len(me.edges), 999)
hi = np.full(len(me.edges), -1)
np.minimum.at(lo, ed.ravel(), np.repeat(P, 3))
np.maximum.at(hi, ed.ravel(), np.repeat(P, 3))
seam = lo != hi
me.edges.foreach_set('use_seam', seam)
o = bpy.data.objects.new('skin', me)
bpy.context.scene.collection.objects.link(o)
bpy.context.view_layer.objects.active = o
o.select_set(True)
bpy.ops.object.mode_set(mode='EDIT')
bpy.ops.mesh.select_all(action='SELECT')
bpy.ops.uv.unwrap(method='ANGLE_BASED', fill_holes=True, correct_aspect=False, margin=0.001)
print('angle based', f'{time.time() - t0:.0f}s')
bpy.ops.uv.select_all(action='SELECT')
bpy.ops.uv.minimize_stretch(fill_holes=True, blend=0.0, iterations=60)
print('stretch', f'{time.time() - t0:.0f}s')
bpy.ops.object.mode_set(mode='OBJECT')
uv = np.empty(len(me.loops) * 2, 'f')
lay = me.uv_layers['UVMap']
lay.uv.foreach_get('vector', uv)
uv = uv.reshape(-1, 3, 2).astype('f8')
sa = (
    (uv[:, 1, 0] - uv[:, 0, 0]) * (uv[:, 2, 1] - uv[:, 0, 1])
    - (uv[:, 1, 1] - uv[:, 0, 1]) * (uv[:, 2, 0] - uv[:, 0, 0])
) / 2
ar = area[use]
fine = {
    'face': 2.35, 'ear L': 1.9, 'ear R': 1.9, 'ear L behind': 1.2, 'ear R behind': 1.2, 'hand back L': 1.55,
    'hand back R': 1.55, 'palm L': 1.3, 'palm R': 1.3, 'sole L': 0.7, 'sole R': 0.7, 'foot L': 1.1, 'foot R': 1.1,
    'boxers front': 0.95, 'boxers back': 0.95
}
for k in np.unique(P):
    m = P == k
    f = sa[m]
    a = ar[m]
    s = np.sqrt(a.sum() / np.abs(f).sum()) * fine.get(names[k], 1.0)
    uv[m] *= s
    r = np.abs(f) * s * s / np.maximum(a * fine.get(names[k], 1.0) ** 2, 1e-12)
    w = a / a.sum()
    turned_over = f * np.sign(f.sum()) < 0
    print(
        f'{names[k]:16s} {m.sum():6d} turned over {turned_over.sum():4d} '
        f'({a[turned_over].sum() / a.sum() * 100:.2f}%)  area against the mean: 5% '
        f'{np.interp(0.05, np.cumsum(w[np.argsort(r)]), np.sort(r)):.2f} 95% '
        f'{np.interp(0.95, np.cumsum(w[np.argsort(r)]), np.sort(r)):.2f}'
    )
lay.uv.foreach_set('vector', (uv * 0.2).astype('f').ravel())
bpy.ops.object.mode_set(mode='EDIT')
bpy.ops.mesh.select_all(action='SELECT')
bpy.ops.uv.select_all(action='SELECT')
bpy.ops.uv.pack_islands(
    rotate=True, rotate_method='ANY', scale=True, margin_method='FRACTION', margin=0.005, shape_method='CONCAVE'
)
print('packed', f'{time.time() - t0:.0f}s')
bpy.ops.object.mode_set(mode='OBJECT')
lay = me.uv_layers['UVMap']
uv = np.empty(len(me.loops) * 2, 'f')
lay.uv.foreach_get('vector', uv)
uv = uv.reshape(-1, 3, 2)
ua = np.abs(
    (uv[:, 1, 0] - uv[:, 0, 0]) * (uv[:, 2, 1] - uv[:, 0, 1])
    - (uv[:, 1, 1] - uv[:, 0, 1]) * (uv[:, 2, 0] - uv[:, 0, 0])
) / 2
print(
    'used', ua.sum().round(3), 'px per mm at 2048:',
    {names[k]: round(float(np.sqrt(ua[P == k].sum() / ar[P == k].sum()) * 2.048), 2) for k in np.unique(P)}
)
full = np.zeros((len(t), 3, 2), 'f')
full[use] = uv
np.savez(WORK + '/layout.npz', part=part, uv=full, names=np.array(names))
# a picture of the layout
im = np.ones((1024, 1024, 3), 'f') * 0.15
rng = np.random.default_rng(3)
pal = rng.random((len(names), 3)) * 0.75 + 0.2
for w in (
    (1, 0, 0), (0, 1, 0), (0, 0, 1), (0.5, 0.5, 0), (0, 0.5, 0.5), (0.5, 0, 0.5), (0.34, 0.33, 0.33),
    (0.67, 0.165, 0.165), (0.165, 0.67, 0.165), (0.165, 0.165, 0.67)
):
    c = (uv * np.array(w)[None, :, None]).sum(1)
    im[np.clip((c[:, 1] * 1024).astype(int), 0, 1023), np.clip((c[:, 0] * 1024).astype(int), 0, 1023)] = pal[P]
b = bpy.data.images.new('l', 1024, 1024)
px = np.ones((1024, 1024, 4), 'f')
px[..., :3] = im
b.pixels.foreach_set(px.ravel())
b.filepath_raw = WORK + '/look/layout.png'
b.file_format = 'PNG'
b.save()
print(f'{time.time() - t0:.0f}s')
