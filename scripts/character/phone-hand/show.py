"""Pictures of the finished file in neutral daylight, to judge it by eye.

    Blender -b --factory-startup --python-exit-code 1 -P scripts/character/phone-hand/show.py -- FILE.glb OUT/name [VIEW,VIEW ...] [HIGH] [SAMPLES]
"""

import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector

# From where, how far away, at what, and how wide the view is from bottom to top in degrees. Axes of the file.
VIEWS = {
    "front": ((0.0, 0.0, 1.0), 0.33, (0.0, 0.0, 0.0), 45.0),
    # From where the game looks at it.
    "game": ((-0.131, 0.030, 0.330), 0.3563, (0.0, 0.0, 0.0), 40.0),
    "wide": ((0.0, 0.0, 1.0), 0.33, (0.0, 0.0, 0.0), 45.0),
    "left": ((-1.0, 0.0, 0.25), 0.36, (0.0, -0.02, 0.0), 32.0),
    "right": ((1.0, 0.0, 0.35), 0.36, (0.02, -0.03, 0.0), 32.0),
    "above": ((0.0, 1.0, 0.35), 0.36, (0.01, 0.0, 0.0), 28.0),
    "below": ((0.25, -1.0, 0.6), 0.36, (0.02, -0.03, 0.0), 30.0),
    "back": ((0.0, 0.0, -1.0), 0.40, (0.01, -0.03, 0.0), 40.0),
    "thumb": ((0.45, 0.05, 1.0), 0.20, (0.044, -0.008, 0.000), 26.0),
    "nail": ((0.80, 0.25, 0.75), 0.12, (0.046, 0.016, 0.004), 17.0),
    # The thumb as the game shows it, only nearer.
    "near": ((-0.131, 0.030, 0.330), 0.3563, (0.040, -0.010, 0.000), 14.0),
    # The base of the thumb, from there and from the right.
    "base": ((-0.131, 0.030, 0.330), 0.3563, (0.052, -0.052, -0.005), 9.0),
    "outside": ((0.9, 0.0, 0.7), 0.16, (0.055, -0.050, -0.010), 24.0),
    "tips": ((-0.35, 0.05, 1.0), 0.20, (-0.040, -0.020, -0.005), 30.0),
    "tip": ((-0.30, 0.0, 1.0), 0.12, (-0.043, 0.000, -0.002), 20.0),
    "palm": ((0.05, -0.25, 1.0), 0.22, (0.055, -0.085, -0.010), 30.0),
    "ball": ((0.05, -0.25, 1.0), 0.12, (0.056, -0.060, -0.005), 17.0),
    "face": ((0.0, 0.0, 1.0), 0.16, (0.0, 0.060, 0.0), 24.0),
    "lens": ((0.3, 0.4, -1.0), 0.20, (0.0, 0.045, -0.008), 34.0),
}


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    path, out = words[:2]
    views = words[2].split(",") if len(words) > 2 else ["front"]
    high = int(words[3]) if len(words) > 3 else 700
    samples = int(words[4]) if len(words) > 4 else 24
    keys = dict(it.split("=") for it in words[5:])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    scene = bpy.context.scene
    # The importer turns the axes of the file: x, y, z become x, -z, y.
    turned = lambda it: Vector((it[0], -it[2], it[1]))
    hand, body, glass = (bpy.data.objects[it] for it in ("hand", "phone", "glass"))
    for name, value in keys.items():
        hand.data.shape_keys.key_blocks[name].value = float(value)
    tree = hand.data.materials[0].node_tree
    skin = next(it for it in tree.nodes if it.type == "BSDF_PRINCIPLED")
    # A little light goes through skin, as it does in the game.
    skin.inputs["Subsurface Weight"].default_value = 0.10
    skin.inputs["Subsurface Radius"].default_value = (1.0, 0.35, 0.2)
    skin.inputs["Subsurface Scale"].default_value = 0.0025
    colours(body.data.materials[0], body.data)
    page(glass)
    world = bpy.data.worlds.new("sky")
    scene.world = world
    world.use_nodes = True
    sky = next(it for it in world.node_tree.nodes if it.type == "BACKGROUND")
    gradient(world.node_tree, sky)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy, sun.data.angle, sun.data.color = 2.6, np.radians(12.0), (1.0, 0.95, 0.88)
    sun.rotation_euler = turned((-0.45, 0.85, 0.75)).to_track_quat("Z", "Y").to_euler()
    scene.collection.objects.link(sun)
    eye = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
    scene.collection.objects.link(eye)
    scene.camera = eye
    eye.data.sensor_fit, eye.data.clip_start = "VERTICAL", 0.002
    scene.render.engine = "CYCLES"
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "CPU", samples, True
    scene.cycles.max_bounces, scene.cycles.transparent_max_bounces = 4, 4
    scene.view_settings.view_transform, scene.render.image_settings.file_format = "Standard", "PNG"
    scene.render.threads_mode, scene.render.threads = "FIXED", 6
    for name in views:
        way, far, middle, angle = VIEWS[name]
        way, middle = turned(way).normalized(), turned(middle)
        up = Vector((0, 0, 1)) if abs(way.z) < 0.9 else Vector((0, 1, 0)) * (1 if way.z > 0 else -1)
        side = up.cross(way).normalized()
        eye.rotation_euler = Matrix((side, way.cross(side), way)).transposed().to_euler()
        eye.location, eye.data.angle = middle + way * far, np.radians(angle)
        scene.render.resolution_y, scene.render.resolution_x = high, round(high * (1.6 if name == "wide" else 1.0))
        scene.render.filepath = f"{out}-{name}.png"
        bpy.ops.render.render(write_still=True)


def colours(material, mesh):
    """The importer leaves colours at corners alone; the phone has no others."""
    tree = material.node_tree
    look = next(it for it in tree.nodes if it.type == "BSDF_PRINCIPLED")
    node = tree.nodes.new("ShaderNodeVertexColor")
    node.layer_name = mesh.color_attributes[0].name
    tree.links.new(node.outputs[0], look.inputs["Base Color"])
    if "_ROUGHNESS" in mesh.attributes:
        rough = tree.nodes.new("ShaderNodeAttribute")
        rough.attribute_name = "_ROUGHNESS"
        tree.links.new(rough.outputs["Fac"], look.inputs["Roughness"])


def page(glass):
    """Something quiet on the glass, only for these pictures."""
    image = bpy.data.images.new("page", 60, 120)
    y, x = np.mgrid[0:120, 0:60] / [[[120.0]], [[60.0]]]
    pixels = np.ones((120, 60, 4), np.float32)
    pixels[..., :3] = np.stack([0.10 + 0.10 * y, 0.22 + 0.16 * y, 0.32 + 0.20 * y], 2)
    for row in range(4):
        for column in range(3):
            pixels[14 + 27 * row : 30 + 27 * row, 5 + 18 * column : 19 + 18 * column, :3] = np.array([[0.75, 0.78, 0.80], [0.80, 0.55, 0.30], [0.35, 0.62, 0.45]])[(row + column) % 3]
    image.pixels.foreach_set(pixels.ravel())
    tree = glass.data.materials[0].node_tree
    look = next(it for it in tree.nodes if it.type == "BSDF_PRINCIPLED")
    node = tree.nodes.new("ShaderNodeTexImage")
    node.image, node.interpolation = image, "Closest"
    tree.links.new(node.outputs[0], look.inputs["Emission Color"])
    look.inputs["Emission Strength"].default_value = 0.9


def gradient(tree, sky):
    """A sky that is brighter above, so that skin has something to shine with."""
    where, apart, ramp = tree.nodes.new("ShaderNodeTexCoord"), tree.nodes.new("ShaderNodeSeparateXYZ"), tree.nodes.new("ShaderNodeValToRGB")
    tree.links.new(where.outputs["Generated"], apart.inputs[0])
    shift = tree.nodes.new("ShaderNodeMapRange")
    shift.inputs[1].default_value, shift.inputs[2].default_value = -1.0, 1.0
    tree.links.new(apart.outputs["Z"], shift.inputs[0])
    tree.links.new(shift.outputs[0], ramp.inputs[0])
    points = ramp.color_ramp.elements
    points[0].position, points[0].color = 0.40, (0.20, 0.19, 0.17, 1.0)
    points[1].position, points[1].color = 0.95, (0.55, 0.68, 0.90, 1.0)
    middle = points.new(0.52)
    middle.color = (0.50, 0.54, 0.58, 1.0)
    tree.links.new(ramp.outputs[0], sky.inputs[0])
    sky.inputs[1].default_value = 0.85


if __name__ == "__main__":
    main()
