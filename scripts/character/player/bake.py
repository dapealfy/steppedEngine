"""The colours of the model as it came, from the full model, where they belong in the new picture of the skin.

    bake.py -- [PICTURE BAKED]

Reads cut.npz, colour.npy, rig.npz and layout.npz, writes baked.npy; or reads PICTURE.npy, another picture of
the same model with the same layout, and writes BAKED.npy.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

from places import WORK

t0 = time.time()
SIZE = 4096
source, baked = sys.argv[sys.argv.index('--') + 1:] or ('colour', 'baked')
R = np.load(WORK + '/rig.npz')
L = np.load(WORK + '/layout.npz')
F = np.load(WORK + '/cut.npz')
bpy.ops.wm.read_factory_settings(use_empty=True)
sc = bpy.context.scene
sc.render.engine = 'CYCLES'
sc.cycles.device = 'CPU'
sc.cycles.samples = 1


def mesh(V, T, uv, name):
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
    me.uv_layers.new(name='UVMap').uv.foreach_set('vector', np.asarray(uv, 'f').ravel())
    o = bpy.data.objects.new(name, me)
    sc.collection.objects.link(o)
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    me.materials.append(m)
    return (o, m.node_tree)


def picture(path, data):
    a = np.load(path)
    im = bpy.data.images.new(path[-8:], a.shape[1], a.shape[0], alpha=False, is_data=data)
    px = np.ones((*a.shape[:2], 4), 'f')
    px[..., :3] = a
    px[..., :3] /= 255.0
    im.pixels.foreach_set(px.ravel())
    im.update()
    return im


src, nt = mesh(F['V'], F['T'], F['uv'], 'full')
out = next((n for n in nt.nodes if n.type == 'OUTPUT_MATERIAL'))
x = nt.nodes.new('ShaderNodeTexImage')
x.image = picture(f'{WORK}/{source}.npy', True)
e = nt.nodes.new('ShaderNodeEmission')
nt.links.new(x.outputs[0], e.inputs[0])
nt.links.new(e.outputs[0], out.inputs[0])
use = L['part'] > 0
dst, dt = mesh(R['posed'], R['t'][use], L['uv'][use], 'skin')
im = bpy.data.images.new('to', SIZE, SIZE, alpha=False, is_data=True, float_buffer=False)
y = dt.nodes.new('ShaderNodeTexImage')
y.image = im
dt.nodes.active = y
y.select = True
print('ready', f'{time.time() - t0:.0f}s', flush=True)
src.select_set(True)
dst.select_set(True)
bpy.context.view_layer.objects.active = dst
sc.render.bake.use_selected_to_active = True
sc.render.bake.cage_extrusion = 0.0012
sc.render.bake.max_ray_distance = 0.004
kw = dict(margin=24, margin_type='EXTEND', uv_layer='UVMap')
bpy.ops.object.bake(type='EMIT', **kw)
px = np.empty(SIZE * SIZE * 4, 'f')
im.pixels.foreach_get(px)
a = (px.reshape(SIZE, SIZE, 4)[..., :3] * 255 + 0.5).astype('u1')
np.save(f'{WORK}/{baked}.npy', a)
print('baked', f'{time.time() - t0:.0f}s', a.reshape(-1, 3).mean(0))
