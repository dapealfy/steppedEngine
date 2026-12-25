"""The body as the game shows it from close by: Tripo's, thinned region by region. The face and the
hands keep most. This takes two minutes.

Reads cut.npz and light_cut.npz, writes thin.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils.kdtree import KDTree

from places import WORK

t0 = time.time()
d = np.load(WORK + '/cut.npz')
V, T, C = (d['V'], d['T'], d['C'].astype('f'))
old = np.load(WORK + '/light_cut.npz')
used = np.zeros(len(V), bool)
used[T.ravel()] = True
# what each corner is: from the labels that the lighter mesh had
tree = KDTree(len(old['v']))
[tree.insert(p, i) for i, p in enumerate(old['v'].tolist())]
tree.balance()
lab = np.array([old['lab'][tree.find(p)[1]] for p in V.tolist()])
print('labels', np.bincount(lab), f'{time.time() - t0:.0f}s', flush=True)
x, y, z = (np.abs(V[:, 0]), V[:, 1], V[:, 2])
hair = lab == 2
ear = ~hair & (x > 0.06) & (z > 1.565) & (z < 1.69) & (y > -0.012) & (y < 0.08)
eyes = (np.abs(x - 0.036) < 0.024) & (np.abs(z - 1.638) < 0.016) & (y < -0.02)
nose = (x < 0.024) & (z > 1.58) & (z < 1.64) & (y < -0.055)
mouth = (x < 0.034) & (z > 1.553) & (z < 1.585) & (y < -0.04)
core = ~hair & (ear | eyes | nose | mouth)
face = ~hair & ~core & (z > 1.5) & (y < 0.05)
hand = (x > 0.235) & (z < 0.93)
foot = z < 0.105
body = ~(hair | core | face | hand | foot)
region = np.select([core, face, hand, foot, hair, body], [0, 1, 2, 3, 4, 5])
tr = region[T]
count = lambda r: int((tr == r).all(1).sum())
print({n: count(i) for i, n in enumerate(('core', 'face', 'hand', 'foot', 'hair', 'body'))})
bpy.ops.wm.read_factory_settings(use_empty=True)
me = bpy.data.meshes.new('t')
me.vertices.add(len(V))
me.vertices.foreach_set('co', V.astype('f').ravel())
me.loops.add(T.size)
me.loops.foreach_set('vertex_index', T.astype('i4').ravel())
me.polygons.add(len(T))
me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype='i4'))
me.update(calc_edges=True)
a = me.color_attributes.new('col', 'FLOAT_COLOR', 'POINT')
c = np.ones((len(V), 4), 'f')
c[:, :3] = C
a.data.foreach_set('color', c.ravel())
o = bpy.data.objects.new('t', me)
bpy.context.scene.collection.objects.link(o)
bpy.context.view_layer.objects.active = o
g = me.attributes.new('region', 'INT', 'POINT')
g.data.foreach_set('value', region.astype('i4'))


def groups():
    r = np.empty(len(o.data.vertices), 'i4')
    o.data.attributes['region'].data.foreach_get('value', r)
    return r


total = len(T)
for r, name, want in (
    (5, 'body', 62000), (4, 'hair', 72000), (3, 'foot', 18000), (2, 'hand', 30000), (1, 'face', 11000)
):
    have = count(r) if r == 5 else None
    reg = groups()
    fv = np.empty(len(o.data.polygons) * 3, 'i4')
    o.data.loops.foreach_get('vertex_index', fv)
    have = int((reg[fv.reshape(-1, 3)] == r).all(1).sum())
    vg = o.vertex_groups.new(name=name)
    vg.add(np.nonzero(reg == r)[0].tolist(), 1.0, 'REPLACE')
    m = o.modifiers.new(name, 'DECIMATE')
    m.vertex_group = name
    m.vertex_group_factor = 1e-07
    m.ratio = (len(o.data.polygons) - have + want) / len(o.data.polygons)
    dg = bpy.context.evaluated_depsgraph_get()
    new = bpy.data.meshes.new_from_object(o.evaluated_get(dg), preserve_all_data_layers=True, depsgraph=dg)
    o.modifiers.clear()
    o.vertex_groups.clear()
    o.data = new
    print(name, have, '->', want, 'all', len(new.polygons), f'{time.time() - t0:.0f}s', flush=True)
e = o.data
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
# only what is used, and labels anew from the closest corner of the full mesh
ids = np.unique(t)
w = -np.ones(len(v), 'i4')
w[ids] = np.arange(len(ids))
v, n, col, t = (v[ids], n[ids], col[ids], w[t])
lb = np.array([old['lab'][tree.find(p)[1]] for p in v.tolist()])
E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
for _ in range(3):
    s = np.zeros((len(lb), 3))
    np.add.at(s, E[:, 0], np.eye(3)[lb[E[:, 1]]])
    np.add.at(s, E[:, 1], np.eye(3)[lb[E[:, 0]]])
    s[np.arange(len(lb)), lb] += 1.5
    lb = s.argmax(1)
print('light', len(v), len(t), 'labels', np.bincount(lb), f'{time.time() - t0:.0f}s')
np.savez(WORK + '/thin.npz', v=v, n=n, t=t, col=col, lab=lb)
