"""The old character, from whom the new one takes over the bones, the eyes, the beard and the brows, and
whose body shows where everything belongs: his bare body at rest as export.py shapes it, with its
weights, and the picture of his skin.

Reads assets/people/kupang.blend and reference/kupang-original.glb, writes old.npz and old_skin.png.
"""

import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]

import bpy
import numpy as np

import export as ex
import stature
from places import ROOT, WORK

bpy.ops.wm.open_mainfile(filepath=ROOT + '/assets/people/kupang.blend')
rig = next((o for o in bpy.data.objects if o.type == 'ARMATURE'))
rig.data.pose_position = 'REST'
things = [o for o in bpy.data.objects if o.parent == rig and o.type in ('MESH', 'CURVES')]
body = next((o for o in things if o.name.startswith('Body')))
for k in body.data.shape_keys.key_blocks[1:]:
    k.value = 1.0
for m in body.modifiers:
    if m.type == 'MASK':
        m.show_viewport = False
bones = {b.name: i for i, b in enumerate(rig.data.bones)}
ends = [(b.name, np.array(b.head_local), np.array(b.tail_local)) for b in rig.data.bones]


def part(o):
    return ex.Part(o, bones, ends)


masks = [m for m in body.modifiers if m.type == 'MASK']
# Part() switches every modifier but the armature on, so the masks have to go from this copy in memory.
for m in masks:
    body.modifiers.remove(m)
eyes_o = [o for o in things if o.name.startswith('Eye')]
pe = [part(o) for o in eyes_o]
eyes = [(p.model.min(0) + p.model.max(0)) / 2 for p in pe]
out = {}


def keep(name, p):
    p.reshape(ends, eyes)
    me = p.mesh
    me.calc_loop_triangles()
    tri = ex.values(me.loop_triangles, 'loops', 3, 'i')
    lv = ex.values(me.loops, 'vertex_index', 1, 'i')
    out[name + '_v'] = p.places.astype('f')
    out[name + '_w'] = p.whole.astype('f')
    out[name + '_t'] = lv[tri]
    layer = me.uv_layers.get('UVMap')
    if layer:
        out[name + '_uv'] = ex.values(layer.uv, 'vector', 2)[tri]
    print(name, p.places.shape, tri.shape, p.places.min(0), p.places.max(0))


keep('body', part(body))
for o, p in zip(eyes_o, pe):
    keep('eye' + o.name[4], p)
keep('lids', part(next((o for o in things if o.name.startswith('Lids')))))
base = next((o for o in things if o.name.startswith('Base layer')))
base.hide_viewport = False
base.hide_render = False
keep('base', part(base))
for w, k in ex.HAIR:
    s = next((o for o in things if w in o.name))
    pts, rad, starts = ex.strands_of(s)
    out[k + '_p'], out[k + '_r'], out[k + '_s'] = (pts, rad, starts)
    print(k, len(starts) - 1, 'hairs', pts.min(0), pts.max(0))
fr = ex.Bones(rig)
out['rest'] = np.array([[list(r) for r in m] for m in fr.rest])
out['parents'] = np.array([-1 if p is None else p for p in fr.parents])
out['names'] = np.array([n.split(':')[-1] for n in fr.names])
out['heads'] = np.array([e[1] + np.array([stature.aside(e[0]), 0, 0]) for e in ends])
out['tails'] = np.array([e[2] + np.array([stature.aside(e[0]), 0, 0]) for e in ends])
out['eyes'] = np.array(eyes)
np.savez(WORK + '/old.npz', **out)
# the picture of his skin, as it lies in his file
data = open(ROOT + '/assets/people/reference/kupang-original.glb', 'rb').read()
n = struct.unpack('<I', data[12:16])[0]
j = json.loads(data[20:20 + n])
view = j['bufferViews'][j['images'][0]['bufferView']]
begin = 20 + n + 8 + view.get('byteOffset', 0)
open(WORK + '/old_skin.png', 'wb').write(data[begin:begin + view['byteLength']])
