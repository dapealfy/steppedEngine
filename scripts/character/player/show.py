"""Quick pictures of arrays that face -y, in metres, to check a step by eye. Only with PLAYER_LOOK=1 in the
environment: then they go to the folder `look` in the work folder.
"""

import os
import sys
from math import radians

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Vector

from places import WORK

VIEWS = {
    'front': ((0, -1, 0), (0, 0, 0.89), 1.86, (520, 960)), 'back': ((0, 1, 0), (0, 0, 0.89), 1.86, (520, 960)),
    'left': ((1, 0, 0), (0, 0, 0.89), 1.86, (520, 960)), 'q1': ((0.8, -1, 0.1), (0, 0, 0.89), 1.86, (520, 960)),
    'q2': ((-0.8, 1, 0.1), (0, 0, 0.89), 1.86, (520, 960)),
    'face': ((0, -1, 0), (0, -0.03, 1.63), 0.36, (800, 800)),
    'face34': ((0.9, -1, 0.05), (0, -0.03, 1.63), 0.36, (800, 800)),
    'eyes': ((0, -1, 0), (0, -0.1, 1.635), 0.12, (1000, 500)),
    'eye34': ((1, -1, 0.05), (0.033, -0.1, 1.635), 0.07, (800, 800)),
    'headside': ((1, 0, 0), (0, -0.0, 1.63), 0.36, (800, 800)),
    'headback': ((0.3, 1, 0.3), (0, 0, 1.63), 0.36, (800, 800)),
    'handLf': ((0, -1, 0), (0.31, -0.05, 0.83), 0.28, (700, 700)),
    'handLo': ((1, 0, 0), (0.31, -0.05, 0.83), 0.28, (700, 700)),
    'handLb': ((0, 1, 0), (0.31, -0.05, 0.83), 0.28, (700, 700)),
    'handLu': ((0.01, 0, -1), (0.31, -0.05, 0.83), 0.28, (700, 700)),
    'handLi': ((-1, 0, 0), (0.31, -0.05, 0.83), 0.28, (700, 700)),
    'feet': ((0, -1, 0.7), (0, -0.04, 0.07), 0.6, (1000, 600)),
    'footside': ((1, 0, 0), (0.14, -0.06, 0.07), 0.4, (1000, 600)),
    'torso': ((0.35, -1, 0), (0, 0, 1.24), 0.66, (800, 800)), 'hips': ((0.3, -1, 0), (0, 0, 0.85), 0.6, (800, 800)),
    'hipsback': ((0.3, 1, 0), (0, 0, 0.85), 0.6, (800, 800)),
    'armpit': ((0.5, -1, -0.4), (0.15, 0, 1.3), 0.4, (800, 800)),
    'knee': ((0.3, -1, 0), (0.12, 0, 0.55), 0.4, (700, 700)),
    'elbow': ((0.8, -1, 0), (0.27, 0, 1.15), 0.35, (700, 700))
}


class Studio:

    def __init__(s, samples=8, flat=False):
        bpy.ops.wm.read_factory_settings(use_empty=True)
        s.sc = sc = bpy.context.scene
        w = bpy.data.worlds.new('w')
        sc.world = w
        w.use_nodes = True
        bg = next((n for n in w.node_tree.nodes if n.type == 'BACKGROUND'))
        bg.inputs[0].default_value = (1, 1, 1, 1)
        bg.inputs[1].default_value = 1.0 if flat else 0.5
        for e, r in () if flat else ((2.4, (radians(50), 0, radians(-30))), (1.0, (radians(60), 0, radians(140)))):
            l = bpy.data.objects.new('s', bpy.data.lights.new('s', 'SUN'))
            l.data.energy = e
            l.rotation_euler = r
            sc.collection.objects.link(l)
        s.cam = bpy.data.objects.new('c', bpy.data.cameras.new('c'))
        sc.collection.objects.link(s.cam)
        sc.camera = s.cam
        s.cam.data.type = 'ORTHO'
        s.cam.data.clip_start = 0.001
        sc.render.engine = 'BLENDER_EEVEE'
        sc.view_settings.view_transform = 'Standard'
        sc.eevee.taa_render_samples = samples
        s.objects = []

    def mesh(s, V, T, colour=None, smooth=True, name='m', image=None, uv=None, wire=False):
        me = bpy.data.meshes.new(name)
        me.vertices.add(len(V))
        me.vertices.foreach_set('co', np.asarray(V, 'f').ravel())
        T = np.asarray(T, 'i4')
        me.loops.add(T.size)
        me.loops.foreach_set('vertex_index', T.ravel())
        me.polygons.add(len(T))
        me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype='i4'))
        me.update(calc_edges=True)
        if smooth:
            me.shade_smooth()
        m = bpy.data.materials.new(name)
        m.use_nodes = True
        nt = m.node_tree
        b = next((n for n in nt.nodes if n.type == 'BSDF_PRINCIPLED'))
        b.inputs['Roughness'].default_value = 0.6
        if image is not None:
            l = me.uv_layers.new(name='uv')
            l.uv.foreach_set('vector', np.asarray(uv, 'f').ravel())
            n = nt.nodes.new('ShaderNodeTexImage')
            n.image = image
            nt.links.new(n.outputs[0], b.inputs['Base Color'])
        elif colour is not None and np.ndim(colour) == 2:
            a = me.color_attributes.new('col', 'FLOAT_COLOR', 'POINT')
            c = np.ones((len(V), 4), 'f')
            c[:, :3] = colour
            a.data.foreach_set('color', c.ravel())
            n = nt.nodes.new('ShaderNodeVertexColor')
            n.layer_name = 'col'
            nt.links.new(n.outputs[0], b.inputs['Base Color'])
        else:
            b.inputs['Base Color'].default_value = (*(colour if colour is not None else (0.55, 0.55, 0.55)), 1)
        me.materials.append(m)
        o = bpy.data.objects.new(name, me)
        s.sc.collection.objects.link(o)
        s.objects.append(o)
        return o

    def shoot(s, prefix, views):
        if not os.environ.get('PLAYER_LOOK'):
            return
        for v in views:
            d, mid, h, size = VIEWS[v] if isinstance(v, str) else v[1:]
            d = Vector(d).normalized()
            mid = Vector(mid)
            s.cam.location = mid + d * 3
            s.cam.rotation_euler = (-d).to_track_quat('-Z', 'Y').to_euler()
            s.cam.data.ortho_scale = h * max(1, size[0] / size[1])
            s.sc.render.resolution_x, s.sc.render.resolution_y = size
            s.sc.render.filepath = f'{WORK}/look/{prefix}_{(v if isinstance(v, str) else v[0])}.png'
            bpy.ops.render.render(write_still=True)


def linear(c):
    c = np.asarray(c, 'f') / 255
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
