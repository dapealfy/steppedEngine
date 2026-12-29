"""How open every place is to the light, with everything in the way: at rest, and with each thing that his face
can do. Also where his skin is so thin that the sun shines through it.

Reads what whole.py puts together, writes shade.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import whole
from places import SHIRT, WORK
from whole import SHAPES, clothes, eyes, mouth, near, t, v

MM = 0.001
# With the same number of them each time, the grain is the same as well, and does not show in the differences.
SAMPLES = 128
# The least light that a fold of the shirt with sleeves gets.
FOLD = 0.45
t0 = time.time()
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'
sc.cycles.device = 'CPU'
sc.world = bpy.data.worlds.new('w')
sc.world.light_settings.distance = 0.45
sc.render.bake.target = 'VERTEX_COLORS'


def mesh(V, T, name):
    me = bpy.data.meshes.new(name)
    me.vertices.add(len(V))
    me.vertices.foreach_set('co', np.asarray(V, 'f').ravel())
    T = np.asarray(T, 'i4')
    me.loops.add(T.size)
    me.loops.foreach_set('vertex_index', T.ravel())
    me.polygons.add(len(T))
    me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype='i4'))
    me.update(calc_edges=True)
    me.shade_smooth()
    a = me.attributes.new('open', 'FLOAT_COLOR', 'POINT')
    me.attributes.active_color = a
    o = bpy.data.objects.new(name, me)
    sc.collection.objects.link(o)
    m = bpy.data.materials.new(name)
    me.materials.append(m)
    return o


def light_on(some, samples, away=()):
    """The light on some of the things while others are away."""
    sc.cycles.samples = samples
    for o in away:
        o.hide_render = True
    bpy.ops.object.select_all(action='DESELECT')
    for o in some:
        o.select_set(True)
    bpy.context.view_layer.objects.active = some[0]
    bpy.ops.object.bake(type='AO')
    for o in away:
        o.hide_render = False
    out = []
    for o in some:
        a = np.empty(len(o.data.vertices) * 4, 'f')
        o.data.attributes['open'].data.foreach_get('color', a)
        out.append(a.reshape(-1, 4)[:, 0])
    return out


def move(o, V):
    o.data.vertices.foreach_set('co', np.asarray(V, 'f').ravel())
    o.data.update()


# The face is a thing of its own, so that it can be lit again and again without the rest. At rest its lips are
# one, as they were before they were cut apart.
face = np.isin(t, near).any(1)
ids = np.unique(t[face])
place = np.full(len(v), -1)
place[ids] = np.arange(len(ids))
one = np.arange(len(v))
one[whole.M['lower']] = whole.M['upper']
body, head, closed = mesh(v, t[~face], 'body'), mesh(v[ids], place[t[face]], 'face'), mesh(v[ids], place[one[t[face]]], 'closed')
balls = [mesh(it[0], it[1], 'eye') for it in eyes]
insides = [mesh(it[1], it[2], it[0]) for it in mouth]
worn = [mesh(it['v'], it['t'], 'cloth') for it in clothes]


def of_skin(on_body, on_head):
    """The light on all of the skin from that on both of its parts."""
    out = on_body.copy()
    out[ids] = on_head
    out[whole.M['lower']] = out[whole.M['upper']]
    return out


out = {}
# a cloth that runs on inside its band is as light there as beside it, or it would darken that
bands = [o for c, o in zip(clothes, worn) if not c['name']]
light = light_on([body, closed, *worn], 48, [head, *insides])
cloth = [i for i, c in enumerate(clothes) if c['kind'] == 'skin' and c['name']]
for i, it in zip(cloth, light_on([worn[i] for i in cloth], 48, [head, *insides, *bands]) if cloth else ()):
    light[2 + i] = it
# clothes slide over the skin when he moves: what they cover at rest only loses a part of its light, and more
# of it in wide sleeves
bare = light_on([body, closed], 48, [head, *insides, *worn])
covered = np.clip(of_skin(*light[:2]) / np.maximum(of_skin(*bare), 0.01), 0, 1)
finer = light_on([closed], SAMPLES, [head, *insides, *worn])[0]
least = 0.62 if SHIRT == 'charcoal' else 0.4
out['skin'] = of_skin(bare[0], finer) * (least + (1 - least) * covered)
if SHIRT == 'blue':
    # A sleeve lies against his side as long as the arm hangs, and no light gets in between. That fold opens when the
    # arm goes up, and must not be black then. Inside the sleeve it stays dark.
    i = 2 + [c['name'] for c in clothes].index('shirt')
    outside = np.load(f'{WORK}/clothes/shirt/fit.npz')['lining'] < 0.5
    light[i] = np.where(outside, (light[i] ** 4 + FOLD**4 * (1 - light[i] ** 4)) ** 0.25, light[i])
for i, it in enumerate(light[2:]):
    out[f'cloth{i}'] = it
print('body and clothes', f'{time.time() - t0:.0f}s', flush=True)
some = [head, *balls, *insides]
rest = light_on(some, SAMPLES, [closed, *worn])
for i, it in enumerate(rest[1:]):
    out[f'other{i}'] = it
more = np.zeros((len(SHAPES), len(near)), 'f4')
others = [np.zeros((len(SHAPES), len(it)), 'f4') for it in rest[1:]]
for number, name in enumerate(SHAPES):
    if name in ('glide', 'round'):
        continue
    amounts = whole.alone(name)
    move(head, whole.with_face(amounts)[ids])
    for o, (_, p, _, ways) in zip(insides, mouth):
        move(o, p + np.tensordot([amounts.get(it, 0.0) for it in SHAPES], ways, 1))
    now = light_on(some, SAMPLES, [closed, *worn])
    more[number] = (now[0] - rest[0])[place[near]]
    for i, (after, before) in enumerate(zip(now[1:], rest[1:])):
        others[i][number] = after - before
    print(name, f'{time.time() - t0:.0f}s', flush=True)
out['more'] = more
for i, it in enumerate(others):
    out[f'other{i}_more'] = it

# How thick the skin is at ears and nostrils: light from behind gets through a few millimetres of it. His ears
# are twice as thick as real ones, and count as if they weren't.
drawn = whole.whole[whole.wpart > 0]
tree = BVHTree.FromPolygons(v.tolist(), drawn.tolist())
facing = np.cross(v[drawn[:, 1]] - v[drawn[:, 0]], v[drawn[:, 2]] - v[drawn[:, 0]])
normal = np.stack([sum(np.bincount(drawn[:, a], facing[:, c], len(v)) for a in range(3)) for c in range(3)], 1)
normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-12)
thin = np.zeros(len(v), 'f4')
ear = (np.abs(v[:, 0]) > 0.066) & (v[:, 2] > 1.56) & (v[:, 2] < 1.65) & (np.abs(v[:, 1] + 0.015) < 0.05)
nose = (np.abs(v[:, 0]) < 0.028) & (v[:, 2] > 1.583) & (v[:, 2] < 1.615) & (v[:, 1] < -0.115)
for i in np.nonzero((ear | nose) & np.isin(np.arange(len(v)), drawn))[0]:
    hit = tree.ray_cast(Vector(v[i] - normal[i] * 0.3 * MM), Vector(-normal[i]), 0.03)
    if hit[0] is not None:
        thin[i] = np.exp(-max(hit[3] / MM - 5.0, 0) / 7.0)
edges = np.concatenate([drawn[:, [0, 1]], drawn[:, [1, 2]], drawn[:, [2, 0]]])
for _ in range(3):
    total = np.bincount(edges[:, 0], thin[edges[:, 1]], len(v)) + np.bincount(edges[:, 1], thin[edges[:, 0]], len(v))
    count = np.bincount(edges.ravel(), minlength=len(v))
    thin = np.where(count > 0, 0.5 * thin + 0.5 * total / np.maximum(count, 1), 0)
out['thin'] = thin.astype('f4')
print('thin', np.percentile(thin[ear], [10, 50, 90]).round(2), np.percentile(thin[nose], [10, 50, 90]).round(2))
np.savez(WORK + '/shade.npz', **out)
print('done', f'{time.time() - t0:.0f}s')
