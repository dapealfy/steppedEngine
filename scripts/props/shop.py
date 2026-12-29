"""Pictures of the weapons for the screen on which one buys them, assets/shop/NAME.png:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python-exit-code 1 \\
        -P scripts/props/shop.py -- assets/shop [NAME...] [wide=1800] [grain=0.2] [samples=160]

Each one lies in a dark studio with a long soft light above it, seen from its right side, and nothing but it is in the
picture. The pistols and the grenade are built by models/guns.py, finer than for the game. The long gun and its grip are
the models that `scripts/props/make.py build longgun longgunpump` has left in assets/downloads/props. The boxes of rounds are built by
models/ammo.py.
"""

import math
import os
import sys

import bpy
import numpy as np
from mathutils import Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.join(HERE, "models")]
import ammo  # noqa: E402
import guns  # noqa: E402

LONG_GUN = [os.path.join(HERE, "../../assets/downloads/props", it) for it in ("longgun.glb", "longgunpump.glb")]
# For each its picture's height as a share of its width, how far the muzzle turns away from whoever looks at it, how
# far it points up, and how far the eye is above it, in degrees.
VIEWS = {"cakar": (0.74, -20, 5, 7), "badak": (0.68, -20, 5, 7), "kancil": (0.72, -20, 5, 7), "nanas": (1.25, 128, -9, 10), "longgun": (0.34, -16, 4, 6)}
VIEWS |= {"rounds38": (0.74, 24, 0, 23), "rounds9": (0.82, 24, 0, 24), "rounds45": (0.86, 24, 0, 27), "shells12": (0.86, 24, 0, 29)}


def linear(it):
    it = np.clip(np.asarray(it, np.float32) / 255, 0, 1)
    return np.where(it <= 0.04045, it / 12.92, ((it + 0.055) / 1.055) ** 2.4)


def material():
    """Its colours, how rough it is and how much of a metal come from its points."""
    made = bpy.data.materials.new("weapon")
    nodes, links = made.node_tree.nodes, made.node_tree.links
    shader = next(it for it in nodes if it.type == "BSDF_PRINCIPLED")
    look, colour = nodes.new("ShaderNodeAttribute"), nodes.new("ShaderNodeAttribute")
    look.attribute_name, colour.attribute_name = "look", "colour"
    apart = nodes.new("ShaderNodeSeparateXYZ")
    links.new(look.outputs["Vector"], apart.inputs[0])
    links.new(colour.outputs["Color"], shader.inputs["Base Color"])
    links.new(apart.outputs[0], shader.inputs["Roughness"])
    links.new(apart.outputs[1], shader.inputs["Metallic"])
    # Metal that was milled, and plastic that was cast, are never quite smooth.
    place, grain, bump = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeTexNoise"), nodes.new("ShaderNodeBump")
    grain.inputs["Scale"].default_value, grain.inputs["Detail"].default_value = 2600.0, 3.0
    bump.inputs["Strength"].default_value, bump.inputs["Distance"].default_value = 0.10, 0.0001
    links.new(place.outputs["Object"], grain.inputs["Vector"])
    links.new(grain.outputs[0], bump.inputs["Height"])
    links.new(bump.outputs[0], shader.inputs["Normal"])
    return made


def built(name, grain, made):
    build = {"cakar": guns.cakar, "badak": guns.badak, "kancil": guns.kancil, "nanas": guns.nanas}[name]
    for index, (points, faces, colour, rough, metal) in enumerate(build("all", grain).seen):
        mesh = bpy.data.meshes.new(f"{name} {index}")
        mesh.vertices.add(len(points))
        mesh.vertices.foreach_set("co", np.asarray(points, np.float32).ravel())
        mesh.loops.add(len(faces) * 3)
        mesh.loops.foreach_set("vertex_index", np.asarray(faces, np.int32).ravel())
        mesh.polygons.add(len(faces))
        mesh.polygons.foreach_set("loop_start", np.arange(0, len(faces) * 3, 3, np.int32))
        mesh.update(calc_edges=True)
        mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
        shade = mesh.attributes.new("colour", "FLOAT_COLOR", "POINT")
        shade.data.foreach_set("color", np.column_stack([linear(colour), np.ones(len(points))]).astype(np.float32).ravel())
        look = mesh.attributes.new("look", "FLOAT_VECTOR", "POINT")
        look.data.foreach_set("vector", np.column_stack([rough, metal, np.zeros(len(points))]).astype(np.float32).ravel())
        mesh.materials.append(made)
        thing = bpy.data.objects.new(mesh.name, mesh)
        bpy.context.collection.objects.link(thing)


def light(place, size, power, colour, at=(0, 0, 0)):
    """A soft light of that size in metres, which shines at a place."""
    lamp = bpy.data.lights.new("light", "AREA")
    lamp.shape, lamp.size, lamp.size_y, lamp.energy, lamp.color = "RECTANGLE", *size, power, colour
    thing = bpy.data.objects.new("light", lamp)
    thing.location = place
    thing.rotation_euler = (Vector(at) - Vector(place)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.collection.objects.link(thing)


def trimmed(path):
    """Without the empty edges that a picture has."""
    image = bpy.data.images.load(path)
    wide, high = image.size
    points = np.empty(wide * high * 4, np.float32)
    image.pixels.foreach_get(points)
    points = points.reshape(high, wide, 4)
    rows, columns = np.where(points[..., 3].max(1) > 0.01)[0], np.where(points[..., 3].max(0) > 0.01)[0]
    points = points[rows[0] : rows[-1] + 1, columns[0] : columns[-1] + 1]
    less = bpy.data.images.new("trimmed", points.shape[1], points.shape[0], alpha=True)
    less.pixels.foreach_set(points.ravel())
    less.filepath_raw, less.file_format = path, "PNG"
    less.save()


def picture(name, folder, wide, grain, samples):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if name == "longgun":
        for file in LONG_GUN:
            bpy.ops.import_scene.gltf(filepath=file)
    elif name in ammo.BOXES:
        ammo.box(name)
        bpy.context.view_layer.update()
    else:
        built(name, grain, material())
    things = [it for it in bpy.data.objects if it.type == "MESH"]
    root = bpy.data.objects.new("root", None)
    bpy.context.collection.objects.link(root)
    share, away, up, above = VIEWS[name]
    corners = np.concatenate([np.array([it.matrix_world @ Vector(place) for place in it.bound_box]) for it in things])
    # What belongs to another part goes along with that.
    things = [it for it in things if it.parent is None]
    for it in things:
        it.parent = root
    low, high = corners.min(0), corners.max(0)
    size = float(np.linalg.norm(high - low))
    middle = (low + high) / 2
    for it in things:
        it.location -= Vector(middle)
    # The muzzle looks along -y. It turns to the right of the picture, whose eye looks along +y.
    root.rotation_euler = (0, math.radians(-up), math.radians(90 + away))
    if name == "nanas":
        root.rotation_euler = (0, math.radians(up), math.radians(away))
    if name in ammo.BOXES:
        root.rotation_euler = (0, 0, math.radians(away))
    unit = size
    # A long light above and behind it, which runs along its edges, a softer one from the front and above, and a little cold
    # one from below on the other side.
    light((0.1 * unit, 0.55 * unit, 1.25 * unit), (2.6 * unit, 0.34 * unit), 70.0 * unit * unit, (1.0, 0.985, 0.96))
    light((-0.75 * unit, -1.35 * unit, 1.05 * unit), (1.1 * unit, 0.8 * unit), 24.0 * unit * unit, (1.0, 0.97, 0.93))
    light((1.5 * unit, -0.75 * unit, 0.10 * unit), (0.5 * unit, 1.1 * unit), 13.0 * unit * unit, (0.80, 0.88, 1.0))
    light((-1.6 * unit, 0.4 * unit, 0.1 * unit), (0.4 * unit, 1.0 * unit), 12.0 * unit * unit, (0.86, 0.92, 1.0))
    world = bpy.data.worlds.new("dark")
    bpy.context.scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.022, 0.024, 0.030, 1)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    bpy.context.collection.objects.link(camera)
    camera.data.lens = 120
    far = 120 / 36 * size * 1.10
    tilt = math.radians(above)
    camera.location = (0, -far * math.cos(tilt), far * math.sin(tilt))
    camera.rotation_euler = (math.pi / 2 - tilt, 0, 0)
    camera.data.clip_start = 0.01
    scene = bpy.context.scene
    scene.camera = camera
    scene.render.engine = "CYCLES"
    scene.cycles.samples, scene.cycles.use_denoising = samples, True
    scene.cycles.max_bounces, scene.cycles.device = 5, "CPU"
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = wide, int(wide * share)
    if share > 1:
        camera.data.sensor_fit = "VERTICAL"
        scene.render.resolution_x, scene.render.resolution_y = int(wide / share), wide
        camera.data.sensor_height = 36
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.render.image_settings.file_format, scene.render.image_settings.color_mode = "PNG", "RGBA"
    scene.render.image_settings.compression = 90
    scene.render.filepath = os.path.abspath(os.path.join(folder, f"{name}.png"))
    bpy.ops.render.render(write_still=True)
    if name in ammo.BOXES:
        trimmed(scene.render.filepath)
    print(f"  {name}: {sum(len(it.data.polygons) for it in things)} triangles", flush=True)


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    numbers = {"wide": 1800, "grain": 0.2, "samples": 160}
    for word in [it for it in words if "=" in it]:
        key, value = word.split("=")
        numbers[key] = float(value)
    folder, *names = [it for it in words if "=" not in it]
    os.makedirs(folder, exist_ok=True)
    for name in names or VIEWS:
        picture(name, folder, int(numbers["wide"]), numbers["grain"], int(numbers["samples"]))


main()
