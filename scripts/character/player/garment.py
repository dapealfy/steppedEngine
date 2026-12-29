"""One of the garments from a model generator as plain arrays: corners at the same place joined, and its
colours. Whatever made it, it leaves here as Tripo's did: as large as 1 along its longest side, a shirt
and shorts facing +x, a shoe with its toe towards +x.

    garment.py -- shirt|shorts|shoe

Reads assets/downloads/CLOTHES/player-NAME.glb (see places.py), or for the blue shirt one of those that
the people in the streets wear, writes clothes/NAME/mesh.npz and colour.npy.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import show
from places import CLOTHES, ROOT, SHIRT, WORK

name = sys.argv[-1]
t0 = time.time()
os.makedirs(f'{WORK}/clothes/{name}', exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
file = 'npcs/outfits/m-batik-shirt.glb' if (name, SHIRT) == ('shirt', 'blue') else f'{CLOTHES}/player-{name}.glb'
bpy.ops.import_scene.gltf(filepath=f'{ROOT}/assets/downloads/{file}')
o = [o for o in bpy.data.objects if o.type == 'MESH']
print(name, len(o), 'objects', [len(x.data.polygons) for x in o])
o = o[0]
bpy.context.view_layer.objects.active = o
o.select_set(True)
bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
me = o.data
me.calc_loop_triangles()
co = np.empty(len(me.vertices) * 3, 'f')
me.vertices.foreach_get('co', co)
co = co.reshape(-1, 3)
if CLOTHES != 'tripo' and file.startswith(CLOTHES):
    # Others face -y, as glTF wants it, and are as large as they like.
    if name != 'shoe':
        co = np.stack([-co[:, 1], co[:, 0], co[:, 2]], 1)
    co = (co - [*((co.min(0) + co.max(0)) / 2)[:2], co[:, 2].min()]) / np.ptp(co, 0).max()
    if name == 'shoe':
        # Its toe is the low end. That goes towards +x, by half a turn and not as in a mirror: it stays a
        # shoe for the same foot.
        ends = [np.percentile(co[m, 2], 95) for m in (co[:, 0] < -0.3, co[:, 0] > 0.3)]
        if ends[0] < ends[1]:
            co = co * [-1, -1, 1]
        print('toe at', '-x, turned round' if ends[0] < ends[1] else '+x', 'ends as high as', np.round(ends, 3))
lt = np.empty(len(me.loop_triangles) * 3, 'i4')
me.loop_triangles.foreach_get('loops', lt)
lv = np.empty(len(me.loops), 'i4')
me.loops.foreach_get('vertex_index', lv)
tri = lv[lt].reshape(-1, 3)
uv = np.empty(len(me.loops) * 2, 'f')
me.uv_layers.active.uv.foreach_get('vector', uv)
uv = uv.reshape(-1, 2)[lt].reshape(-1, 3, 2)
size = np.ptp(co, 0)
_, first, inv = np.unique(
    np.round((co - co.min(0)) / size.max() * 200000.0).astype('i8'), axis=0, return_index=True, return_inverse=True
)
inv = inv.ravel()
V = co[first]
T = inv[tri]
bad = (T[:, 0] == T[:, 1]) | (T[:, 1] == T[:, 2]) | (T[:, 2] == T[:, 0])
T, uv = (T[~bad], uv[~bad])
print(
    'corners', len(co), '->', len(V), 'triangles', len(T), 'size', size.round(3), 'from', V.min(0).round(3),
    f'{time.time() - t0:.0f}s'
)
# The picture of its colours: the one that its material shows, where it has several.
shown = [
    link.from_node.image for m in me.materials if m and m.use_nodes for n in m.node_tree.nodes if n.type == 'BSDF_PRINCIPLED'
    for link in n.inputs['Base Color'].links if getattr(link.from_node, 'image', None)
]
i = next(iter(shown), None) or next((i for i in bpy.data.images if i.size[0]))
a = np.empty(i.size[0] * i.size[1] * 4, 'f')
i.pixels.foreach_get(a)
a = a.reshape(i.size[1], i.size[0], 4)
col = (a[..., :3] * 255 + 0.5).astype('u1')
np.save(f'{WORK}/clothes/{name}/colour.npy', col)
e = np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1)
u, n = np.unique(e, axis=0, return_counts=True)
print('open edges', (n == 1).sum(), 'shared by 3+', (n > 2).sum())
p = np.arange(len(V))
while True:
    m = np.minimum(p[u[:, 0]], p[u[:, 1]])
    q = p.copy()
    np.minimum.at(q, u[:, 0], m)
    np.minimum.at(q, u[:, 1], m)
    q = q[q]
    if (q == p).all():
        break
    p = q
ids, cnt = np.unique(p, return_counts=True)
print('pieces', len(ids), np.sort(cnt)[::-1][:8])
np.savez(f'{WORK}/clothes/{name}/mesh.npz', V=V, T=T.astype('i4'), uv=uv, piece=p)
C = (V.min(0) + V.max(0)) / 2
h = size.max() * 1.08
s = show.Studio()
H, W = col.shape[:2]
px = col[
    np.clip((uv[..., 1] * H).astype(int), 0, H - 1), np.clip((uv[..., 0] * W).astype(int), 0, W - 1)
].astype('f')
k = np.maximum(np.bincount(T.ravel(), minlength=len(V)), 1)
vc = np.stack([np.bincount(T.ravel(), px[..., c].ravel(), len(V)) for c in range(3)], 1) / k[:, None]
s.mesh(V, T, show.linear(vc))
s.shoot(
    name,
    [
        ('a', (0, -1, 0), tuple(C), h, (560, 560)), ('b', (1, 0, 0), tuple(C), h, (560, 560)),
        ('c', (0, 1, 0), tuple(C), h, (560, 560)), ('d', (0.4, -0.5, 1), tuple(C), h, (560, 560)),
        ('e', (0.3, -0.3, -1), tuple(C), h, (560, 560))
    ]
)
print(f'{time.time() - t0:.0f}s')
