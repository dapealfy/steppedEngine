"""Boxes of rounds for the screen on which one buys them: the lower half of a carton with the rounds standing in it,
its lid upright behind that with what is in it printed on it, and a few of them in front. Made of Blender's own shapes,
only for pictures (shop.py), and as large as life. The maker is an invented one.
"""

import math
import os

import bpy
from mathutils import Euler, Matrix, Vector

FONTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../crates/app/fonts")
MM = 0.001
# How many stand beside and behind each other, how far apart, the shape of one: how thick its case is, how long that
# and all of it are, how thick its rim is, and whether its bullet is bare lead. Then the colours of the carton and of
# its stripe, and what is printed on it.
BOXES = {
    "rounds38": ((5, 2), 13.4, (9.6, 29.3, 39.0, 11.0, True), (0.020, 0.045, 0.110), (0.62, 0.60, 0.52), ".38"),
    "rounds9": ((6, 5), 12.4, (9.9, 19.2, 29.6, 9.9, False), (0.012, 0.012, 0.014), (0.62, 0.090, 0.018), "9 MM"),
    "rounds45": ((4, 4), 14.9, (12.1, 22.8, 32.2, 12.1, False), (0.055, 0.062, 0.034), (0.66, 0.42, 0.070), ".45"),
    "shells12": ((4, 3), 23.4, None, (0.014, 0.014, 0.015), (0.78, 0.50, 0.040), "12"),
}
MAKER = "TOMBAK"


def material(name, colour, rough, metal=0.0, coat=0.0, grain=0.0):
    made = bpy.data.materials.get(name)
    if made:
        return made
    made = bpy.data.materials.new(name)
    made.use_nodes = True
    nodes, links = made.node_tree.nodes, made.node_tree.links
    shader = next(it for it in nodes if it.type == "BSDF_PRINCIPLED")
    shader.inputs["Base Color"].default_value = (*colour, 1)
    shader.inputs["Roughness"].default_value, shader.inputs["Metallic"].default_value = rough, metal
    shader.inputs["Coat Weight"].default_value = coat
    if grain:
        # Neither paper nor brass is quite even.
        place, noise, ramp = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeTexNoise"), nodes.new("ShaderNodeMapRange")
        noise.inputs["Scale"].default_value, noise.inputs["Detail"].default_value = 260.0, 5.0
        ramp.inputs["To Min"].default_value, ramp.inputs["To Max"].default_value = max(rough - grain, 0.05), rough + grain
        links.new(place.outputs["Object"], noise.inputs["Vector"])
        links.new(noise.outputs[0], ramp.inputs["Value"])
        links.new(ramp.outputs[0], shader.inputs["Roughness"])
    return made


def thing(name, points, faces, made, smooth=True):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata([Vector(it) * MM for it in points], [], faces)
    mesh.update()
    for it in made:
        mesh.materials.append(it)
    if smooth:
        mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    own = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(own)
    return own


def turned(name, rows, made, around=48, dented=None):
    """A body from rows of how thick it is so high up and which of the materials it has there."""
    points, faces, which = [], [], []
    for row, (thick, up, _) in enumerate(rows):
        for step in range(around):
            angle = math.tau * step / around
            by, down = dented(row, angle) if dented else (0.0, 0.0)
            points.append(((thick + by) * math.cos(angle), (thick + by) * math.sin(angle), up - down))
    for row in range(len(rows) - 1):
        for step in range(around):
            a, b = row * around + step, row * around + (step + 1) % around
            faces.append((a, b, b + around, a + around))
            which.append(rows[row][2])
    own = thing(name, points, faces, made)
    own.data.polygons.foreach_set("material_index", which)
    # Its edges stay sharp.
    own.data.set_sharp_from_angle(angle=math.radians(34))
    return own


def round_of(shape):
    """A round of a pistol that stands on its rim."""
    thick, case, tall, rim, lead = shape
    brass = material("brass", (0.80, 0.53, 0.185), 0.20, 1.0, grain=0.07)
    bullet = material("lead", (0.33, 0.33, 0.35), 0.46, 0.75, grain=0.08) if lead else material("copper", (0.70, 0.315, 0.165), 0.24, 1.0, grain=0.06)
    primer = material("primer", (0.74, 0.66, 0.50), 0.28, 1.0)
    r, own = thick / 2, (thick - 0.75) / 2
    rows = [(0.01, 0.35, 2), (2.2, 0.35, 2), (2.35, 0.0, 0), (rim / 2 - 0.3, 0.0, 0), (rim / 2, 0.3, 0), (rim / 2, 1.2, 0)]
    rows += [(r * (0.98 if rim > thick else 0.84), 1.6, 0), (r * (0.98 if rim > thick else 0.84), 2.5, 0), (r, 3.4, 0), (r * 0.985, case, 0), (own + 0.02, case, 1)]
    high = tall - case
    rows += [(own * math.sqrt(max(1 - (step / 16) ** (2.3 if lead else 2.0), 0.0)) + 0.01, case + high * step / 16, 1) for step in range(1, 17)]
    return turned("round", rows, [brass, bullet, primer])


def shell():
    """A shell for a shotgun, which stands on its rim."""
    brass = material("brass", (0.80, 0.53, 0.185), 0.20, 1.0, grain=0.07)
    hull = material("hull", (0.36, 0.010, 0.012), 0.30, 0.0, coat=0.25)
    primer = material("primer", (0.74, 0.66, 0.50), 0.28, 1.0)
    rows = [(0.01, 0.35, 2), (3.0, 0.35, 2), (3.2, 0.0, 0), (10.9, 0.0, 0), (11.2, 0.4, 0), (11.2, 1.4, 0), (10.45, 1.9, 0), (10.4, 15.2, 0), (10.1, 15.5, 1)]
    rows += [(10.1, 17.0, 1), (10.1, 55.0, 1), (10.05, 57.2, 1), (9.3, 58.4, 1), (8.0, 58.3, 1), (6.4, 57.3, 1), (4.2, 56.2, 1), (2.0, 55.6, 1), (0.2, 55.4, 1)]

    def dented(row, angle):
        up = rows[row][1]
        # Fine ribs along its sides, and six folds that shut it.
        if row in (9, 10):
            return 0.12 * math.cos(48 * angle), 0.0
        if row >= 13:
            return 0.0, 1.15 * (0.5 + 0.5 * math.cos(6 * angle)) ** 3 * min(1.0, (17 - row) / 2 if row < 17 else 0.0) if up < 58.35 else 0.0
        return 0.0, 0.0

    return turned("shell", rows, [brass, hull, primer], 192, dented)


def tray(wide, deep, high, board, paper):
    """The half of a carton that is open at its top, with walls as thick as board is."""
    thick = 0.9
    points, faces = [], []
    for w, d, low in ((wide, deep, 0.0), (wide - 2 * thick, deep - 2 * thick, thick)):
        for up in (low, high):
            points += [(x * w / 2, y * d / 2, up) for x, y in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
    side = lambda a, b: [(a + it, a + (it + 1) % 4, b + (it + 1) % 4, b + it) for it in range(4)]
    faces = [(3, 2, 1, 0)] + side(0, 4) + side(4, 12) + side(12, 8) + [(8, 9, 10, 11)]
    own = thing("tray", points, faces, [board, paper], smooth=False)
    own.data.polygons.foreach_set("material_index", [0] * 5 + [1] * 9)
    soft = own.modifiers.new("edges", "BEVEL")
    # Where the print has worn off along the edges one sees the paper.
    soft.width, soft.segments, soft.limit_method, soft.angle_limit, soft.material = 0.30 * MM, 3, "ANGLE", math.radians(40), 1
    return own


def words(text, font, high, made, at, parent, align="CENTER"):
    curve = bpy.data.curves.new("words", "FONT")
    curve.body, curve.font = text, bpy.data.fonts.load(os.path.join(FONTS, font), check_existing=True)
    curve.align_x, curve.align_y, curve.size = align, "CENTER", high * MM * 1.42
    curve.extrude = 0.00001
    own = bpy.data.objects.new("words", curve)
    own.data.materials.append(made)
    bpy.context.collection.objects.link(own)
    own.parent, own.matrix_local = parent, at
    return own


def plate(wide, high, made, at, parent):
    own = thing("stripe", [(-wide / 2, -high / 2, 0), (wide / 2, -high / 2, 0), (wide / 2, high / 2, 0), (-wide / 2, high / 2, 0)], [(0, 1, 2, 3)], [made], smooth=False)
    own.parent, own.matrix_local = parent, at
    return own


def box(name):
    (across, back), pitch, shape, colour, ink, large = BOXES[name]
    board, paper = material("board", colour, 0.42, coat=0.12, grain=0.06), material("paper", (0.40, 0.33, 0.25), 0.85, grain=0.05)
    stripe, white = material("stripe", ink, 0.40, coat=0.12, grain=0.05), material("print", (0.80, 0.79, 0.75), 0.45)
    dark = material("dark print", colour, 0.45)
    first = round_of(shape) if shape else shell()
    tall, thick = (shape[2], shape[0]) if shape else (58.4, 21.6)
    wide, deep = across * pitch + 4.0, back * pitch + 4.0
    lower = tray(wide, deep, 0.60 * tall, board, paper)
    copies = [first]
    for index in range(1, across * back + 3):
        own = first.copy()
        bpy.context.collection.objects.link(own)
        copies.append(own)
    for index, own in enumerate(copies[: across * back]):
        x, y = (index % across - (across - 1) / 2) * pitch, (index // across - (back - 1) / 2) * pitch
        own.location, own.rotation_euler = Vector((x, y, 1.0)) * MM, (0, 0, 1.7 * index)
    # What is printed on the front of the lower half.
    front = lambda x, up: Matrix.Translation(Vector((x, -deep / 2 - 0.06, up)) * MM) @ Euler((math.pi / 2, 0, 0)).to_matrix().to_4x4()
    band = 0.60 * tall
    plate(wide - 0.8, 0.16 * band, stripe, front(0, 0.16 * band), lower)
    words(MAKER, "Anton-Regular.ttf", 0.34 * band, white, front(-wide / 2 + 0.16 * band, 0.60 * band), lower, "LEFT")
    words(large if shape else f"{large} GAUGE", "Anton-Regular.ttf", 0.30 * band, stripe, front(wide / 2 - 0.16 * band, 0.60 * band), lower, "RIGHT")
    # The lid stands behind it on one of its edges, on a short one if one saw nothing of it otherwise, and leans back a
    # little. Its closed side looks to the front, with its print upside down in its own frame.
    broad, high = (wide, deep) if deep > 1.6 * tall else (deep, wide)
    lid = tray(broad + 1.6, high + 1.6, 0.46 * tall, board, paper)
    lid.location, lid.rotation_euler = Vector((0, deep / 2 + 3.5, (high + 1.6) / 2)) * MM, (math.radians(-90 - 9), 0, 0)
    face = lambda up: Matrix.Translation(Vector((0, -up, -0.06)) * MM) @ Euler((math.pi, 0, 0)).to_matrix().to_4x4()
    # As high as it wants to be, unless that is too wide.
    fits = lambda text, share: min(share * high, 1.22 * broad / max(len(it) for it in text.split("\n")))
    plate(broad + 0.8, 0.140 * high, stripe, face(0.385 * high), lid)
    words(MAKER, "Anton-Regular.ttf", fits(MAKER, 0.090), dark, face(0.385 * high), lid)
    # Below that the rounds stand in front of it.
    words(large, "Anton-Regular.ttf", fits(large, 0.36), white, face(0.105 * high), lid)
    # Three have been taken out of it.
    lies = [(-0.34, 0.62, 62), (0.02, 0.86, 100), (0.36, 0.60, 128)]
    for own, (x, before, turn) in zip(copies[across * back :], lies):
        own.rotation_euler = Euler((0, math.pi / 2, math.radians(turn - 90)))
        own.location = Vector((x * wide, -deep / 2 - before * tall - (0.0 if shape else 6.0), thick / 2)) * MM
