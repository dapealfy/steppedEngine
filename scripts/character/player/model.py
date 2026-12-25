"""The body from Tripo as plain arrays: corners at the same place joined, facing -y like a character in
Blender, 1.78 m tall, with a colour for each corner.

Reads assets/downloads/tripo/player-body.glb, writes full.npz and colour.npy.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

from places import ROOT, WORK

t0 = time.time()
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=ROOT + '/assets/downloads/tripo/player-body.glb')
o = next((o for o in bpy.data.objects if o.type == 'MESH'))
bpy.ops.object.select_all(action='DESELECT')
o.select_set(True)
bpy.context.view_layer.objects.active = o
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
im = next((i for i in bpy.data.images if i.name.endswith('basecolor')))
a = np.empty(im.size[0] * im.size[1] * 4, 'f')
im.pixels.foreach_get(a)
np.save(WORK + '/colour.npy', (a.reshape(im.size[1], im.size[0], 4)[..., :3] * 255 + 0.5).astype('u1'))
me = o.data
co = np.empty(len(me.vertices) * 3, 'f')
me.vertices.foreach_get('co', co)
co = co.reshape(-1, 3)
lv = np.empty(len(me.loops), 'i')
me.loops.foreach_get('vertex_index', lv)
tri = lv.reshape(-1, 3)
uv = np.empty(len(me.loops) * 2, 'f')
me.uv_layers.active.uv.foreach_get('vector', uv)
uv = uv.reshape(-1, 3, 2)
key = np.round(co * 2000000.0).astype('i8')
k = key[:, 0] + (1 << 21) << 44 | key[:, 1] + (1 << 21) << 22 | key[:, 2] + (1 << 21)
_, first, inv = np.unique(k, return_index=True, return_inverse=True)
V = co[first]
T = inv[tri]
bad = (T[:, 0] == T[:, 1]) | (T[:, 1] == T[:, 2]) | (T[:, 2] == T[:, 0])
T, uv = (T[~bad], uv[~bad])
print('welded', len(co), '->', len(V), 'tris', len(tri), '->', len(T), round(time.time() - t0, 1))
# It faces +x: turned by -90 degrees it faces -y.
V = np.stack([V[:, 1], -V[:, 0], V[:, 2]], 1)
scale = 1.78 / V[:, 2].max()
V = V * scale
V[:, 2] -= V[:, 2].min()
print('scale', scale, V.min(0), V.max(0))
tex = np.load(WORK + '/colour.npy', mmap_mode='r')
H, W = tex.shape[:2]
px = np.clip((uv[..., 0] * W).astype('i'), 0, W - 1)
py = np.clip((uv[..., 1] * H).astype('i'), 0, H - 1)
c = np.asarray(tex[py.ravel(), px.ravel()], 'f').reshape(-1, 3)
cnt = np.bincount(T.ravel(), minlength=len(V))
C = np.stack([np.bincount(T.ravel(), c[:, i], len(V)) for i in range(3)], 1) / np.maximum(cnt, 1)[:, None]
# pieces that hang together
par = np.arange(len(V))
E = np.concatenate([T[:, [0, 1]], T[:, [1, 2]]])
for _ in range(60):
    m = np.minimum(par[E[:, 0]], par[E[:, 1]])
    new = par.copy()
    np.minimum.at(new, E[:, 0], m)
    np.minimum.at(new, E[:, 1], m)
    new = new[new]
    if (new == par).all():
        break
    par = new
ids, n = np.unique(par, return_counts=True)
order = np.argsort(-n)
print('pieces', len(ids), n[order[:12]])
for i in order[:8]:
    p = V[par == ids[i]]
    print('  ', n[i], p.min(0).round(3), p.max(0).round(3))
np.savez(
    WORK + '/full.npz', V=V.astype('f'), T=T.astype('i4'), uv=uv.astype('f'), C=C.astype('u1'),
    piece=par.astype('i4'), scale=scale
)
print('done', round(time.time() - t0, 1))
