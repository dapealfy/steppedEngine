"""How open every place of the body is to the light, with everything in the way, and so where it folds.

Reads rig.npz and old.npz, writes daylight.npy.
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
K = np.load(WORK + '/old.npz')
v, t = (R['v'].astype('f8'), R['t'])
shift = np.array([0.002, 0.057, 0.0])


# Eyes: his old ones, behind Tripo's lids.
EYE = np.array([0.0352, -0.0415, 1.6355])
eyes = []
for side, s in (('L', 1), ('R', -1)):
    ev = K[f'eye{side}_v'].astype('f8')
    c = (ev.min(0) + ev.max(0)) / 2
    at = EYE * [s, 1, 1] - shift
    eyes.append((ev - c + at, K[f'eye{side}_t'], at, (ev.max(0) - ev.min(0)).max() / 2))


# How open every place is to the light, with everything in the way.
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'
sc.cycles.device = 'CPU'
sc.cycles.samples = 48
sc.world = bpy.data.worlds.new('w')
sc.world.light_settings.distance = 0.45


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
    o.select_set(True)
    return o


obs = [mesh(v, t, 'body')] + [mesh(e[0], e[1], 'eye') for e in eyes]
bpy.context.view_layer.objects.active = obs[0]
sc.render.bake.target = 'VERTEX_COLORS'
bpy.ops.object.bake(type='AO')


def opens(o):
    a = np.empty(len(o.data.vertices) * 4, 'f')
    o.data.attributes['open'].data.foreach_get('color', a)
    return a.reshape(-1, 4)[:, 0]


light = [opens(o) for o in obs]
np.save(WORK + '/daylight.npy', light[0])
