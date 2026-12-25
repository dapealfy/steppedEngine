"""Pictures a model as it came, from all sides, before any work goes into it:

    blender -b --factory-startup --python-exit-code 1 -P scripts/props/look.py -- SHEET.png MODEL.glb [TURN]

Three rows of three: around it at the height of a person, from above, from below, and what its
surface is like without any picture. TURN is the turn about the upright axis in degrees that
brings its front to +z, as in recipes.json; the first picture then looks at its front.
"""

import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

WIDE, HIGH = 560, 420


def scene_with(path, turn):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    things = [it for it in bpy.data.objects if it.type == "MESH"]
    corners = [it.matrix_world @ Vector(place) for it in things for place in it.bound_box]
    low = Vector([min(it[axis] for it in corners) for axis in range(3)])
    high = Vector([max(it[axis] for it in corners) for axis in range(3)])
    root = bpy.data.objects.new("root", None)
    bpy.context.collection.objects.link(root)
    for it in things:
        it.parent = root
    root.rotation_euler.z = math.radians(turn)
    triangles = sum(len(it.data.loop_triangles) or len(it.data.polygons) for it in things)
    print(f"{os.path.basename(path)}: {triangles} triangles, {tuple(round(it, 3) for it in high - low)} wide, deep and high, x y z in Blender")
    return things, root, (low + high) / 2, high - low


def lights():
    world = bpy.data.worlds.new("sky")
    bpy.context.scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.55, 0.68, 0.85, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.8
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.2
    sun.data.angle = 0.02
    sun.rotation_euler = (math.radians(48), 0, math.radians(35))
    bpy.context.collection.objects.link(sun)


def main():
    sheet, path = sys.argv[sys.argv.index("--") + 1 :][:2]
    turn = float((sys.argv[sys.argv.index("--") + 1 :] + ["0"])[2])
    things, root, middle, size = scene_with(path, turn)
    lights()
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_EEVEE"
    scene.eevee.taa_render_samples = 16
    scene.render.resolution_x, scene.render.resolution_y = WIDE, HIGH
    scene.view_settings.view_transform = "AgX"
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.lens = 60
    bpy.context.collection.objects.link(camera)
    scene.camera = camera
    around = root.rotation_euler.to_matrix() @ middle
    reach = size.length * 1.02
    camera.data.clip_end = reach * 10
    # In Blender the front looks along -y once a glTF model's +z is turned there.
    views = [(0, 8), (45, 14), (90, 8), (180, 8), (225, 14), (315, 30), (20, 65), (30, -35)]
    pictures = []
    flat = bpy.data.materials.new("plain")
    flat.use_nodes = True
    flat.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.5, 0.5, 0.5, 1)
    for index, (side, up) in enumerate([*views, (45, 14)]):
        if index == len(views):
            for it in things:
                it.data.materials.clear()
                it.data.materials.append(flat)
        a, b = math.radians(side), math.radians(up)
        way = Vector((math.sin(a) * math.cos(b), -math.cos(a) * math.cos(b), math.sin(b)))
        camera.location = around + way * reach * 1.75
        camera.rotation_euler = (-way).to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = os.path.join(bpy.app.tempdir, f"{index}.png")
        bpy.ops.render.render(write_still=True)
        image = bpy.data.images.load(scene.render.filepath)
        pixels = np.empty(WIDE * HIGH * 4, np.float32)
        image.pixels.foreach_get(pixels)
        pictures.append(pixels.reshape(HIGH, WIDE, 4))
    rows = [np.concatenate(pictures[at : at + 3], 1) for at in (6, 3, 0)]
    whole = np.concatenate(rows, 0)
    out = bpy.data.images.new("sheet", WIDE * 3, HIGH * 3)
    out.pixels.foreach_set(whole.reshape(-1))
    out.filepath_raw, out.file_format = os.path.abspath(sheet), "PNG"
    out.save()


main()
