"""Hangs the blue shirt on him: one size too large, as cloth that falls from his shoulders over his body and
his shorts. The lining falls, and the outside with collar and pocket goes along with it.

    drape.py

Reads clothes/shirt/apart.npz, rig_wide.npz, old.npz and clothes/shorts/fit.npz, writes
clothes/shirt/hung.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import show
from places import WORK

t0 = time.time()
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))
# One unit of the model in metres, and where its middle comes to lie.
SIZE, AT = 0.86, np.array([0.0, -0.052, 1.108])
# The sleeves of the model stand out further than his arms hang: he puts it on with his arms lifted by so much.
LIFTED = np.radians(17)
A = np.load(f'{WORK}/clothes/shirt/apart.npz')
R = np.load(f'{WORK}/rig_wide.npz')
names = [str(x) for x in np.load(f'{WORK}/old.npz')['names']]
rest = dict(zip(names, R['rest'].astype('f8')))
bv, bt, W = R['v'].astype('f8'), R['t'], R['W'].astype('f8')
S = np.load(f'{WORK}/clothes/shorts/fit.npz')
v = A['v'] * SIZE + AT


def normals(p, t):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    return unit(np.stack([sum((np.bincount(t[:, a], f[:, c], len(p)) for a in range(3))) for c in range(3)], 1))


def edges(T):
    return np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)


def even(x, k, E):
    dg = np.maximum(np.bincount(E.ravel(), minlength=len(x)), 1)[:, None]
    for _ in range(k):
        x = 0.4 * x + 0.6 * np.stack(
            [np.bincount(E[:, 0], x[E[:, 1], c], len(x)) + np.bincount(E[:, 1], x[E[:, 0], c], len(x)) for c in range(x.shape[1])], 1
        ) / dg
    return x


def only(V, T, *more):
    ids = np.unique(T)
    place = np.full(len(V), -1)
    place[ids] = np.arange(len(ids))
    return (V[ids], place[T], *(m[ids] for m in more))


# What the shirt lies on: his skin, as far out as his shorts where he wears them. First he is thinner and
# has lifted arms.
near = (bv[bt][:, :, 2].min(1) > 0.60) & (bv[bt][:, :, 2].max(1) < 1.60)
hand = W[:, [i for i, x in enumerate(names) if 'Hand' in x]].sum(1)
near &= (hand[bt] < 0.5).all(1)
under, solid, share = only(bv, bt[near], W)
ways = unit(even(normals(under, solid), 8, edges(solid)))
shorts = BVHTree.FromPolygons(S['v'].tolist(), S['t'].tolist())
off = np.zeros(len(under))
arms = share[:, [i for i, x in enumerate(names) if 'Arm' in x or 'Hand' in x]].sum(1)
for i in np.nonzero((under[:, 2] < 1.02) & (arms < 0.1))[0]:
    p, w = Vector(under[i] - 0.02 * ways[i]), Vector(ways[i])
    gone = 0.0
    while True:
        hit = shorts.ray_cast(p, w, 0.10 - gone)
        if hit[0] is None:
            break
        gone += hit[3] + 1e-5
        off[i] = max(off[i], gone - 0.02)
        p = hit[0] + w * 1e-5
soft = even(off[:, None], 12, edges(solid))[:, 0]
off = even(np.maximum(off, soft)[:, None], 4, edges(solid))[:, 0]
print('his shorts make him wider by mm, 50/95/100 %', (np.percentile(off[(under[:, 2] < 0.95) & (arms < 0.1)], [50, 95, 100]) * 1000).round(1))
under = under + ways * off[:, None]


def body(lifted, thinner):
    out = under.copy()
    for side, sign in (('Left', 1), ('Right', -1)):
        a = share[:, [i for i, x in enumerate(names) if x.startswith(side) and ('Arm' in x or 'Hand' in x)]].sum(1)[:, None]
        c, s = np.cos(lifted), np.sin(lifted) * sign
        d = out - rest[side + 'Arm']
        turned = np.stack([d[:, 0] * c - d[:, 2] * s, d[:, 1], d[:, 0] * s + d[:, 2] * c], 1) + rest[side + 'Arm']
        out = out * (1 - a) + turned * a
    return out - thinner * even(normals(out, solid), 6, edges(solid))


STEPS = [(1, 1.0, 0.030), (16, 1.0, 0.0), (26, 0.75, 0.0), (36, 0.5, 0.0), (46, 0.25, 0.0), (56, 0.0, 0.0)]
END = int(os.environ.get('DRAPE_END', 150))
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.fps = 25
sc.frame_start, sc.frame_end = 1, END


def thing(name, V, T):
    me = bpy.data.meshes.new(name)
    me.from_pydata(V.tolist(), [], T.tolist())
    me.shade_smooth()
    o = bpy.data.objects.new(name, me)
    sc.collection.objects.link(o)
    return o


o = thing('body', body(0, 0), solid)
o.shape_key_add(name='rest')
for k, (frame, lifted, thinner) in enumerate(STEPS[:-1]):
    key = o.shape_key_add(name=str(frame))
    key.data.foreach_set('co', body(lifted * LIFTED, thinner).astype('f').ravel())
    for at, value in ((STEPS[k - 1][0] if k else frame, 0.0 if k else 1.0), (frame, 1.0), (STEPS[k + 1][0], 0.0)):
        key.value = value
        key.keyframe_insert('value', frame=at)
# straight from one place to the next
action = o.data.shape_keys.animation_data.action
curves = action.fcurves if hasattr(action, 'fcurves') else [c for l in action.layers for s in l.strips for b in s.channelbags for c in b.fcurves]
for c in curves:
    for it in c.keyframe_points:
        it.interpolation = 'LINEAR'
m = o.modifiers.new('c', 'COLLISION')
o.collision.thickness_outer = 0.002
o.collision.thickness_inner = 0.02
o.collision.cloth_friction = 12
o.collision.damping = 0.4
c = thing('shirt', v, A['t'])
# Collar, hems and the strip with the buttons are sewn of several layers and bend less.
E = edges(A['t'])
x, _, z = A['v'].T
firm = np.maximum(ramp(z - 0.55 * np.abs(x), 0.335, 0.375), ramp(-np.abs(x), -0.045, -0.025) * (A['v'][:, 1] < 0) * (z < 0.30) * 0.7)
rim, count = np.unique(np.sort(np.concatenate([A['t'][:, [0, 1]], A['t'][:, [1, 2]], A['t'][:, [2, 0]]]), 1), axis=0, return_counts=True)
rim = v[np.unique(rim[count == 1])]
far = np.concatenate([np.sqrt(((v[i:i + 1024, None] - rim[None]) ** 2).sum(2).min(1)) for i in range(0, len(v), 1024)])
firm = np.maximum(firm, 0.7 * (1 - ramp(far, 0.012, 0.022)))
firm = even(firm[:, None], 2, E)[:, 0]
group = c.vertex_groups.new(name='firm')
for k in np.unique((firm * 20).round()):
    group.add(np.nonzero((firm * 20).round() == k)[0].tolist(), float(k / 20), 'REPLACE')
m = c.modifiers.new('m', 'CLOTH')
q = m.settings
q.quality = 10
q.mass = 0.0003
q.air_damping = 0.4
q.tension_stiffness = q.compression_stiffness = 30
q.shear_stiffness = 6
q.bending_stiffness = float(os.environ.get('DRAPE_BEND', 0.15))
q.vertex_group_bending = 'firm'
q.bending_stiffness_max = 6.0
q.tension_damping = q.compression_damping = q.shear_damping = 4
q.bending_damping = 0.3
h = m.collision_settings
h.collision_quality = 3
h.distance_min = 0.0025
h.use_self_collision = True
h.self_distance_min = 0.0020
h.self_friction = 5
m.point_cache.frame_start, m.point_cache.frame_end = 1, END


def now():
    e = c.evaluated_get(bpy.context.evaluated_depsgraph_get())
    out = np.empty(len(v) * 3, 'f')
    e.data.vertices.foreach_get('co', out)
    return out.reshape(-1, 3).astype('f8')


was = v
for f in range(1, END + 1):
    sc.frame_set(f)
    if f % 10 == 0 or f == END:
        p = now()
        print('frame', f, 'moves mm a frame, mean/most', (np.linalg.norm(p - was, axis=1).mean() * 100).round(2), (np.linalg.norm(p - was, axis=1).max() * 100).round(1), 'height', p[:, 2].min().round(3), p[:, 2].max().round(3), f'{time.time() - t0:.0f}s', flush=True)
        was = p
p = now()
long = lambda x: np.linalg.norm(x[E[:, 0]] - x[E[:, 1]], axis=1)
print('sides longer than cut, 5/50/95 %', np.percentile(long(p) / long(v), [5, 50, 95]).round(3))
np.savez(f'{WORK}/clothes/shirt/hung.npz', v=p, v0=v, t=A['t'], size=SIZE, at=AT)
s = show.Studio()
s.mesh(bv, bt, (0.55, 0.42, 0.34))
s.mesh(S['v'], S['t'], (0.3, 0.3, 0.32))
s.mesh(p, A['t'], (0.45, 0.5, 0.58))
M = (0, 0, 1.18)
size = (800, 900)
s.shoot('hung', [('a', (0, -1, 0), M, 0.95, size), ('b', (0, 1, 0), M, 0.95, size), ('c', (1, 0, 0), M, 0.95, size), ('d', (0.7, 1, 0.3), M, 0.95, size), ('e', (-0.7, -1, 0.1), M, 0.95, size), ('f', (0, -1, 0.9), (0, 0, 1.4), 0.6, size)])
print(f'{time.time() - t0:.0f}s')
