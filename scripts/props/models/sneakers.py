"""Pairs of canvas sneakers for the shops: the shoe that Rafael wears, and the same one mirrored beside it. The name of
the file says which colour their canvas has.

    blender -b --factory-startup -P scripts/props/models/sneakers.py -- sneakersblack.glb
"""

import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix

SHOE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../assets/downloads/meshy/player-shoe.glb")
LONG = 0.285
APART = 0.062
# From 0 to 255. The rubber and the laces stay as they are.
CANVAS = {"sneakersblack": (46, 46, 50), "sneakersnavy": (44, 62, 106), "sneakersolive": (112, 114, 76)}

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=SHOE)
left = next(it for it in bpy.data.objects if it.type == "MESH")
mesh = left.data
mesh.transform(left.matrix_world)
left.parent = None
left.matrix_world = Matrix.Identity(4)
low, high = [min(v.co[i] for v in mesh.vertices) for i in range(3)], [max(v.co[i] for v in mesh.vertices) for i in range(3)]
middle = [0.5 * (a + b) for a, b in zip(low, high)]
scale = LONG / (high[0] - low[0])
# It lies along x, and its tip shall point to whoever stands in front of it, which is -y.
mesh.transform(Matrix.Rotation(math.pi / 2, 4, "Z") @ Matrix.Scale(scale, 4) @ Matrix.Translation((-middle[0], -middle[1], -low[2])))

right = left.copy()
right.data = mesh.copy()
bpy.context.collection.objects.link(right)
right.data.transform(Matrix.Scale(-1, 4, (1, 0, 0)))
right.data.flip_normals()
left.data.transform(Matrix.Translation((APART, 0, 0)) @ Matrix.Rotation(0.05, 4, "Z"))
right.data.transform(Matrix.Translation((-APART, 0.004, 0)) @ Matrix.Rotation(-0.03, 4, "Z"))

canvas = CANVAS.get(os.path.splitext(os.path.basename(sys.argv[-1]))[0])
if canvas:
    nodes = mesh.materials[0].node_tree
    painted = nodes.nodes["Principled BSDF"].inputs["Base Color"].links[0].from_node
    while painted.type != "TEX_IMAGE":
        painted = next(it for it in painted.inputs if it.links).links[0].from_node
    picture = painted.image
    pixels = np.empty(4 * picture.size[0] * picture.size[1], np.float32)
    picture.pixels.foreach_get(pixels)
    colour = pixels.reshape(-1, 4)[:, :3]
    bright = colour.max(1)
    grey = np.clip((0.22 - (bright - colour.min(1)) / np.maximum(bright, 1e-3)) / 0.10, 0, 1) * np.clip((bright - 0.30) / 0.2, 0, 1)
    colour += grey[:, None] * (np.array(canvas, np.float32) / 255 * (bright / 0.86)[:, None] - colour)
    picture.pixels.foreach_set(pixels)
    picture.pack()

bpy.ops.object.select_all(action="DESELECT")
for it in (left, right):
    it.select_set(True)
bpy.context.view_layer.objects.active = left
bpy.ops.object.join()
bpy.ops.export_scene.gltf(filepath=sys.argv[sys.argv.index("--") + 1], use_selection=True, export_yup=True, export_image_format="JPEG")
