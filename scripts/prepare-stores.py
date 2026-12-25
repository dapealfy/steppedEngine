"""Blender 5: blender -b -P scripts/prepare-stores.py -- /path/to/glbs
Source files and license in ASSETS.md. Blender axes here are right, inward, up.
"""
import struct
import sys
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

source = Path(sys.argv[-1])
dest = Path(__file__).resolve().parents[1] / "assets/town/stores"


def cut(mesh, axis, value):
    normal = Vector((0, 0, 0))
    normal[axis] = 1
    bmesh.ops.bisect_plane(mesh, geom=list(mesh.edges) + list(mesh.faces),
                           plane_co=normal * value, plane_no=normal, dist=0.00001)


def adapt(mesh, name):
    if name == "pump":
        for v in mesh.verts:
            x, y, z = v.co
            v.co = (x * 1.18, y * 1.18, (z + 0.95) * 1.18)
        return
    if name == "register":
        for v in mesh.verts:
            x, y, z = v.co
            v.co = (-x * 0.33, -y * 0.33, (z + 0.612) * 0.33)
        return
    if name == "shop":
        # Cut the glass double doors out of the facade. Preserve the lintel.
        for edge in [-0.137, 0.137]:
            cut(mesh, 0, edge)
        cut(mesh, 2, 0.075)
        cut(mesh, 2, -0.277)
        def remove(x, y, z):
            return abs(x) < 0.137 and y < -0.2 and -0.277 < z < 0.075
    elif name == "modern":
        # Preserve the four canopy columns. Extend their clear upper sections
        # to grade, removing the fused rails, forecourt slab and old pumps.
        cut(mesh, 2, 0.155)
        def remove(x, y, z):
            return z < 0.155
    else:
        # Separate the counter from the tiled base before sliding it sideways.
        cut(mesh, 2, -0.336)
        def remove(x, y, z):
            return False
    bmesh.ops.delete(mesh, geom=[f for f in mesh.faces if remove(*f.calc_center_median())], context='FACES')
    for v in mesh.verts:
        x, y, z = v.co
        if name == "shop":
            v.co = (x * 6.8, (y + 0.30) * 11.6, max(0.015, 0.09 + (z + 0.277) * 7.25))
        elif name == "interior":
            if z > -0.3361 and -0.2 < x < 0.56 and y < -0.35:
                x -= 0.61
                z = (z + 0.336) * 0.625 - 0.336
            v.co = (x * 5.65, 4.35 + y * 5.0, max(0.035, 0.115 + (z + 0.336) * 4.25))
        else:
            height = -0.05 if z < 0.1551 else (z + 0.31) * 7.0
            v.co = (x * 7.45, 7.0 + y * 6.7, height)
    bmesh.ops.triangulate(mesh, faces=list(mesh.faces))


def write_lod(file, obj, ratio):
    decimate = obj.modifiers.new("LOD", 'DECIMATE')
    decimate.ratio = ratio
    decimate.use_collapse_triangulate = True
    evaluated = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
    mesh = evaluated.to_mesh()
    corners, indices = {}, []
    for tri in mesh.loop_triangles:
        for i in tri.loops:
            loop = mesh.loops[i]
            x, y, z = mesh.vertices[loop.vertex_index].co
            nx, ny, nz = mesh.corner_normals[i].vector
            u, v = mesh.uv_layers.active.data[i].uv
            key = struct.pack("<8f", x, z, y, nx, nz, ny, u, 1 - v)
            indices.append(corners.setdefault(key, len(corners)))
    print(obj.name, ratio, len(corners), len(indices) // 3)
    file.write(struct.pack("<II", len(corners), len(indices)))
    file.write(b"".join(corners))
    file.write(struct.pack(f"<{len(indices)}H", *indices))
    evaluated.to_mesh_clear()
    obj.modifiers.remove(decimate)


for name in ("shop", "interior", "modern", "register", "pump"):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(source / (name + ".glb")))
    obj = next(o for o in bpy.context.scene.objects if o.type == 'MESH')
    mesh = bmesh.new()
    mesh.from_mesh(obj.data)
    adapt(mesh, name)
    mesh.to_mesh(obj.data)
    mesh.free()
    with (dest / (name + ".mesh")).open("wb") as file:
        levels = {
            "register": (0.18, 0.045, 0.01, 0.005),
            "pump": (0.55, 0.13, 0.04, 0.015),
            "modern": (1.0, 0.45, 0.20, 0.09),
        }
        for ratio in levels.get(name, (1.0, 0.30, 0.095, 0.025)):
            write_lod(file, obj, ratio)
