"""Photographs food, drinks and other things for the banners of the island:

    Blender -b -P scripts/products/render.py -- OUT [small] [name ...]

Everything is built here from scans (see fetch.py) and shapes, so none of the
pictures belongs to anybody else. They have no background. `small` makes quick
drafts."""

import math
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import bmesh
import bpy
from kit import *
from mathutils import Matrix, Vector, noise

GREEN_LEAF = lambda: ramp(soft((0.10, 0.30, 0.04), 0.4, 0.2, (0.3, 1.0, 0.1), 0.03), [(0.3, (0.07, 0.24, 0.02)), (0.7, (0.20, 0.44, 0.06))], scale=3)


# Parts that several pictures share

def citrus(kind="lime", radius=0.3, thick=0.06):
    return slice_of(kind, radius, thick)


def ice(count, reach, low, high, seed=1, size=0.2):
    dice = random.Random(seed)
    skin = clear_glass(white=0.22, edge=0.5, rough=0.06)
    made = []
    for _ in range(count):
        cube = box((size, size, size * 0.92), skin, 0.03 * size / 0.2)
        a, r = dice.uniform(0, TAU), reach * math.sqrt(dice.random())
        made.append(put(cube, (r * math.cos(a), r * math.sin(a), dice.uniform(low, high)), [dice.uniform(0, 1.5) for _ in range(3)]))
    return made


def straw(foot, head, colour=(0.05, 0.05, 0.06), radius=0.035, band=None):
    skin = paint("straw", colour, 0.35)
    if band:
        nodes, links = skin.node_tree.nodes, skin.node_tree.links
        place, wave, colours = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeTexWave"), nodes.new("ShaderNodeValToRGB")
        wave.inputs["Scale"].default_value = 3.2
        wave.bands_direction = "DIAGONAL"
        colours.color_ramp.interpolation = "CONSTANT"
        colours.color_ramp.elements[0].color, colours.color_ramp.elements[1].color = (*colour, 1), (*band, 1)
        colours.color_ramp.elements[1].position = 0.5
        links.new(place.outputs["Object"], wave.inputs[0])
        links.new(wave.outputs[0], colours.inputs[0])
        links.new(colours.outputs[0], shader_of(skin).inputs["Base Color"])
    return tube([foot, Vector(foot).lerp(Vector(head), 0.5), head], radius, skin)


def droplets(radius_at, low, high, count=260, seed=3, size=(0.004, 0.017)):
    """Water that settled on a cold glass."""
    dice = random.Random(seed)
    first = ball(1.0, clear_glass(edge=0.55), 2)
    first.location = (0, 0, -50)
    for _ in range(count):
        a, z = dice.uniform(0, TAU), dice.uniform(low, high)
        r, s = radius_at(z), dice.uniform(*size) * dice.uniform(0.6, 1.0)
        again(first, (r * math.cos(a), r * math.sin(a), z), (0, 0, a), (0.5 * s, s, 1.15 * s))


def mint(place, turn=0.0, size=0.26):
    skin = GREEN_LEAF()
    return under([put(leaf(size, 0.7 * size, skin, 0.5), (0, 0, 0), (0.5, 0, a)) for a in (0, 1.6, 3.3, 4.8)], place, (0, 0, turn))


def frangipani(place, turn=(0, 0, 0), size=0.32):
    """Five white petals that turn yellow towards their heart."""
    petals = []
    skin = soft((0.95, 0.93, 0.86), 0.45, 0.4, (1.0, 0.9, 0.6), 0.05)
    nodes, links = skin.node_tree.nodes, skin.node_tree.links
    uv, split, colours = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeSeparateXYZ"), nodes.new("ShaderNodeValToRGB")
    colours.color_ramp.elements[0].color, colours.color_ramp.elements[1].color = (0.98, 0.62, 0.04, 1), (0.96, 0.95, 0.90, 1)
    colours.color_ramp.elements[0].position, colours.color_ramp.elements[1].position = 0.12, 0.52
    links.new(uv.outputs["UV"], split.inputs[0])
    links.new(split.outputs["Y"], colours.inputs[0])
    links.new(colours.outputs[0], shader_of(skin).inputs["Base Color"])
    for index in range(5):
        petal = leaf(size, 0.72 * size, skin, -0.35, 0.10)
        petals.append(put(petal, (0, 0, 0.004 * index), (0.42, 0.22, TAU * index / 5)))
    return under(petals, place, turn)


def umbrella(place, turn, colour=(0.90, 0.10, 0.30), size=0.42):
    corners, faces = [(0, 0, 0)], []
    for step in range(32):
        a = TAU * step / 32
        corners.append((math.cos(a), math.sin(a), -0.42 + (0.04 if step % 4 else -0.03)))
    faces = [(0, 1 + step, 1 + (step + 1) % 32) for step in range(32)]
    cloth = paint("paper", colour, 0.7, Subsurface_Weight=0.3)
    ramp(cloth, [(0.35, colour), (0.6, tuple(min(1, c * 1.7 + 0.12) for c in colour))], scale=5)
    top = put(shape("umbrella", corners, faces, cloth, smooth=False), size=size)
    stick = tube([(0, 0, 0.02), (0, 0, -1.3 * size), (0, 0, -2.6 * size)], 0.012, paint("stick", (0.6, 0.42, 0.22), 0.7))
    return under([top, stick], place, turn)


def seeds_on(thing, count, seed, material, size=(0.024, 0.014, 0.007), low=0.5):
    """Seeds on whatever faces up."""
    dice = random.Random(seed)
    first = ball(1.0, material, 2)
    first.location = (0, 0, -50)
    bounds = [thing.matrix_world @ Vector(it) for it in thing.bound_box]
    x = (min(it.x for it in bounds), max(it.x for it in bounds))
    y = (min(it.y for it in bounds), max(it.y for it in bounds))
    graph = bpy.context.evaluated_depsgraph_get()
    placed, tries = 0, 0
    while placed < count and tries < 40 * count:
        tries += 1
        at = Vector((dice.uniform(*x), dice.uniform(*y), 20))
        hit, place, normal, _, what, _ = bpy.context.scene.ray_cast(graph, at, Vector((0, 0, -1)))
        if hit and what.name == thing.name and normal.z > low:
            turn = normal.to_track_quat("Z", "Y").to_euler()
            seed_ = again(first, place + normal * 0.3 * size[2], turn, size)
            seed_.rotation_euler.rotate_axis("Z", dice.uniform(0, TAU))
            placed += 1


def rice_mound(place, radius=0.45, high=0.42, count=2300, seed=5):
    dice = random.Random(seed)
    skin = soft((0.93, 0.92, 0.86), 0.42, 0.45, (1.0, 0.9, 0.8), 0.03)
    base = put(ball(1.0, skin, 4), place, size=(radius * 0.96, radius * 0.96, high * 0.96))
    grain = ball(1.0, skin, 2)
    grain.location = (0, 0, -50)
    for _ in range(count):
        a, u = dice.uniform(0, TAU), dice.random()
        r = math.sqrt(1 - u * u)
        out = Vector((r * math.cos(a), r * math.sin(a), u))
        at = Vector(place) + Vector((out.x * radius, out.y * radius, out.z * high)) * dice.uniform(0.97, 1.05)
        turn = [dice.uniform(0, TAU) for _ in range(3)]
        again(grain, at, turn, (0.013, 0.013, 0.036))
    return base


def egg_half(place, turn=(0, 0, 0), size=0.27):
    white = soft((0.95, 0.94, 0.90), 0.3, 0.5, (1, 0.9, 0.8), 0.05)
    steps = 24
    outside = [(size * math.cos(-math.pi / 2 + math.pi / 2 * t / steps), size * 0.9 * math.sin(-math.pi / 2 + math.pi / 2 * t / steps)) for t in range(steps + 1)]
    outside += [(size * 0.97, 0.012), (size * 0.6, 0.014), (0.0, 0.014)]
    shell = put(lathe(outside, white), size=(1, 1.28, 1))
    yolk = put(ball(size * 0.52, bumpy(soft((0.98, 0.50, 0.03), 0.4, 0.4, (1, 0.5, 0.1), 0.04), 30, 0.12), 4), (0, 0, 0.0), size=(1, 1.08, 0.16))
    return under([shell, yolk], place, turn)


def chunk(seed, size=0.2, skin=None, wildness=0.4, detail=4):
    thing = ball(1.0, skin, detail)
    shift = Vector((seed * 3.7, seed * 1.3, seed * 2.1))
    return roughen(thing, lambda at, out: at * size * (1 + wildness * wild(at + shift, 1.3) + 0.10 * wild(at + shift, 5)))


def meat(dark=(0.10, 0.035, 0.012), light=(0.36, 0.14, 0.045), gloss=0.5):
    skin = paint("meat", light, 0.42, Coat_Weight=gloss, Coat_Roughness=0.12, Subsurface_Weight=0.1, Subsurface_Scale=0.03)
    return bumpy(ramp(skin, [(0.35, dark), (0.52, light), (0.72, tuple(c * 1.5 for c in light))], scale=5), 14, 0.35)


def skewer(place, turn, seed=1, pieces=5, sauce=True):
    dice = random.Random(seed)
    skin = meat((0.07, 0.022, 0.008), (0.42, 0.17, 0.045), 0.8 if sauce else 0.3)
    parts = [tube([(0, -0.35, 0), (0, 0.5, 0), (0, 1.55, 0)], 0.018, paint("bamboo", (0.72, 0.52, 0.27), 0.6))]
    for index in range(pieces):
        part = chunk(seed * 10 + index, 0.155, skin, 0.35)
        parts.append(put(part, (dice.uniform(-0.02, 0.02), 0.22 + index * 0.245, dice.uniform(-0.01, 0.02)), (dice.uniform(0, 3), 0, dice.uniform(0, 3)), (1.1, 0.95, 0.8)))
    return under(parts, place, turn)


def chili(place, turn, length=0.5, colour=(0.72, 0.02, 0.01)):
    points = [(0, 0, 0), (0.03, length * 0.35, 0.03), (0.0, length * 0.7, 0.05), (-0.08, length, 0.02)]
    body = tube(points, 0.05, soft(colour, 0.18, 0.15, (1, 0.2, 0.1), 0.03, Coat_Weight=0.6))
    body.data.splines[0].points[0].radius = 0.8
    body.data.splines[0].points[3].radius = 0.1
    stalk = tube([(0, 0, 0), (0, -0.05, 0.01), (0.02, -0.13, 0.03)], 0.018, paint("stalk", (0.16, 0.34, 0.05), 0.5))
    return under([body, stalk], place, turn)


def sprinkle_all_over(thing, count, seed, colours, size=(0.050, 0.013, 0.013), low=0.25):
    for index, colour in enumerate(colours):
        seeds_on(thing, count // len(colours), seed + index, paint("sprinkle", colour, 0.35), size, low)


# The pictures

def smoothie():
    bowl = load("wooden_bowl_02")
    dice = random.Random(2)
    purple = ramp(soft((0.24, 0.035, 0.17), 0.3, 0.3, (1, 0.3, 0.6), 0.05, Coat_Weight=0.3), [(0.3, (0.16, 0.02, 0.12)), (0.7, (0.36, 0.07, 0.24))], scale=2.5)
    rings, steps, corners, faces = 40, 96, [(0, 0, 0)], []
    for ring in range(1, rings + 1):
        for step in range(steps):
            a, r = TAU * step / steps, 0.60 * ring / rings
            swirl = 0.018 * math.sin(r * 26 - a * 2) * min(1, r * 3)
            corners.append((r * math.cos(a), r * math.sin(a), swirl + 0.02 * wild(Vector((r * math.cos(a), r * math.sin(a), 0)), 3)))
    faces = [(0, 1 + s, 1 + (s + 1) % steps) for s in range(steps)]
    for ring in range(rings - 1):
        for s in range(steps):
            a, b = 1 + ring * steps + s, 1 + ring * steps + (s + 1) % steps
            faces.append((a, a + steps, b + steps, b))
    put(tidy(shape("smoothie", corners, faces, purple)), (0, 0, 0.60))
    top = 0.63
    for index in range(7):
        a = 2.5 + index * 0.21
        put(slice_of("banana", 0.125, 0.04), (0.40 * math.cos(a), 0.40 * math.sin(a), top + 0.03), (0.25, 0.32, a))
    for index in range(6):
        a = 4.1 + index * 0.26
        put(slice_of("kiwi", 0.145, 0.04), (0.38 * math.cos(a), 0.38 * math.sin(a), top + 0.035), (-0.3, 0.3, a))
    for index in range(6):
        a = -0.35 + index * 0.27
        berry = slice_of("strawberry", 0.125, 0.05)
        for corner in berry.data.vertices:
            corner.co.x *= 1.0 - 2.4 * corner.co.y
            corner.co.y *= 1.25
        put(berry, (0.40 * math.cos(a), 0.40 * math.sin(a), top + 0.05), (0.3, -0.25, a + 1.2))
    blue = ramp(paint("blueberry", (0.03, 0.04, 0.14), 0.55, Coat_Weight=0.2), [(0.35, (0.015, 0.02, 0.09)), (0.7, (0.12, 0.16, 0.34))], scale=4)
    for place in scattered(15, 4, 0.19, 0.095):
        berry = roughen(ball(0.062, blue, 3), lambda at, out: at - out * (0.018 * max(0, (at.z / 0.062 - 0.86) / 0.14)))
        put(berry, (place.x + 0.03, place.y - 0.03, top + dice.uniform(0.04, 0.07)), [dice.uniform(-0.7, 0.7) for _ in range(3)])
    red = soft((0.72, 0.03, 0.08), 0.28, 0.4, (1, 0.2, 0.2), 0.04, Coat_Weight=0.4)
    bead = ball(0.021, red, 2)
    bead.location = (0, 0, -50)
    for place in ((-0.02, 0.17), (0.13, 0.12), (-0.14, 0.06)):
        for index in range(70):
            z = 1 - 2 * (index + 0.5) / 70
            r, a = math.sqrt(1 - z * z), index * 2.39996
            again(bead, (place[0] + 0.062 * r * math.cos(a), place[1] + 0.062 * r * math.sin(a), top + 0.085 + 0.066 * z))
    oats = [ramp(paint("oat", c, 0.7), [(0.3, tuple(x * 0.6 for x in c)), (0.7, c)], scale=9) for c in ((0.62, 0.36, 0.12), (0.78, 0.55, 0.26), (0.36, 0.17, 0.06))]
    crumbs = [chunk(9 + index, 1.0, oats[index % 3], 0.5, 2) for index in range(6)]
    for crumb in crumbs:
        crumb.location = (0, 0, -50)
    for index in range(170):
        a, r = dice.uniform(1.25, 2.5), dice.gauss(0.43, 0.055)
        s = dice.uniform(0.018, 0.045)
        again(crumbs[index % 6], (r * math.cos(a), r * math.sin(a), top + dice.uniform(0.0, 0.06)), [dice.uniform(0, 3) for _ in range(3)], (s, s * 0.8, s * 0.55))
    flake = leaf(0.13, 0.035, soft((0.96, 0.95, 0.92), 0.5), 0.8, 0.5)
    flake.location = (0, 0, -50)
    for place in scattered(26, 8, 0.45, 0.05):
        again(flake, (place.x, place.y, top + dice.uniform(0.05, 0.12)), [dice.uniform(-0.6, 0.6), dice.uniform(-0.6, 0.6), dice.uniform(0, 6)])
    mint((0.06, 0.02, top + 0.12), 0.4, 0.17)
    for index, (x, y, a) in enumerate(((-0.95, -0.35, 0.4), (0.98, -0.30, 2.0))):
        put(leaf(0.5, 0.26, GREEN_LEAF(), 0.3), (x, y, 0.03), (0, 0, a))
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -4.3, 3.9), target=(0, 0, 0.36), lens=88)


def half_buns():
    whole = load("hamburger_buns", "_01")
    thing = mesh_of(whole)
    bpy.context.view_layer.update()
    crumb = bumpy(soft((0.90, 0.72, 0.44), 0.8, 0.3, (1, 0.7, 0.4), 0.04), 26, 0.5, kind="ShaderNodeTexVoronoi")
    halves = []
    for upper in (False, True):
        work = bmesh.new()
        work.from_mesh(thing.data)
        work.transform(thing.matrix_world)
        cut = bmesh.ops.bisect_plane(work, geom=work.verts[:] + work.edges[:] + work.faces[:], plane_co=(0, 0, 0.27), plane_no=(0, 0, 1), clear_inner=upper, clear_outer=not upper)
        rim = [it for it in cut["geom_cut"] if isinstance(it, bmesh.types.BMEdge)]
        filled = bmesh.ops.triangle_fill(work, edges=rim, use_beauty=True)
        for it in filled["geom"]:
            if isinstance(it, bmesh.types.BMFace):
                it.material_index = 1
        bmesh.ops.translate(work, verts=work.verts, vec=(0, 0, -0.27 if upper else 0))
        mesh = bpy.data.meshes.new("bun")
        work.to_mesh(mesh)
        work.free()
        mesh.materials.append(thing.data.materials[0])
        mesh.materials.append(crumb)
        halves.append(link(bpy.data.objects.new("bun", mesh)))
    for it in [whole, *whole.children_recursive]:
        bpy.data.objects.remove(it, do_unlink=True)
    # Baked a little longer than the scan.
    skin = halves[0].data.materials[0]
    nodes, links = skin.node_tree.nodes, skin.node_tree.links
    shader = shader_of(skin)
    source = shader.inputs["Base Color"].links[0].from_socket
    tint = nodes.new("ShaderNodeMix")
    tint.data_type, tint.blend_type = "RGBA", "MULTIPLY"
    tint.inputs[0].default_value = 0.85
    slots = [it for it in tint.inputs if it.type == "RGBA"]
    links.new(source, slots[0])
    slots[1].default_value = (1.0, 0.62, 0.30, 1)
    links.new([it for it in tint.outputs if it.type == "RGBA"][0], shader.inputs["Base Color"])
    shader.inputs["Coat Weight"].default_value = 0.35
    shader.inputs["Coat Roughness"].default_value = 0.25
    return halves


def lettuce(z, seed=1, reach=0.68):
    rings, steps, corners, faces = 16, 160, [], []
    for ring in range(rings + 1):
        for step in range(steps):
            a, t = TAU * step / steps, ring / rings
            place = Vector((math.cos(a), math.sin(a), 0))
            r = 0.30 + (reach - 0.30) * t + 0.05 * t * wild(place + Vector((seed, 0, 0)), 2.2)
            ruffle = t * t * (0.075 * math.sin(a * 15 + 3 * wild(place, 1.5) + seed) + 0.05 * wild(place * 3 + Vector((0, seed, 0)), 2))
            corners.append((r * math.cos(a), r * math.sin(a), ruffle - 0.10 * t * t))
    for ring in range(rings):
        for step in range(steps):
            a, b = ring * steps + step, ring * steps + (step + 1) % steps
            faces.append((a, b, b + steps, a + steps))
    skin = ramp(soft((0.25, 0.48, 0.06), 0.32, 0.35, (0.5, 1, 0.2), 0.04, Coat_Weight=0.25), [(0.3, (0.16, 0.40, 0.03)), (0.7, (0.46, 0.68, 0.16))], scale=3)
    return put(shape("lettuce", corners, faces, bumpy(skin, 9, 0.25)), (0, 0, z))


def patty(z, thick=0.17, radius=0.56, seed=0):
    rows = [(0.0, 0.0), (radius * 0.6, 0.0), (radius * 0.92, 0.012), (radius, 0.05), (radius, thick - 0.05), (radius * 0.94, thick - 0.012), (radius * 0.6, thick), (0.0, thick)]
    fine = []
    for (r0, z0), (r1, z1) in zip(rows, rows[1:]):
        fine += [(r0 + (r1 - r0) * t / 7, z0 + (z1 - z0) * t / 7) for t in range(7)]
    fine.append(rows[-1])
    thing = lathe(fine, meat((0.055, 0.020, 0.010), (0.23, 0.092, 0.036), 0.6), 160)
    shift = Vector((seed * 5, 0, 0))
    roughen(thing, lambda at, out: at + out * (0.035 * wild(at + shift, 7) + 0.018 * wild(at + shift, 18)))
    return put(thing, (0, 0, z))


def cheese(z, turn=0.4, half=0.60, seat=0.55):
    count, corners, faces = 36, [], []
    for row in range(count + 1):
        for column in range(count + 1):
            x, y = (column / count * 2 - 1) * half, (row / count * 2 - 1) * half
            r = math.hypot(x, y)
            over = max(0.0, r - seat)
            pull = (seat + over * 0.35) / r if over else 1.0
            corners.append((x * pull, y * pull, -1.15 * over ** 1.1))
    for row in range(count):
        for column in range(count):
            a = row * (count + 1) + column
            faces.append((a, a + 1, a + count + 2, a + count + 1))
    skin = soft((0.97, 0.48, 0.03), 0.28, 0.45, (1, 0.6, 0.1), 0.05, Coat_Weight=0.35)
    thing = put(shape("cheese", corners, faces, skin), (0, 0, z), (0, 0, turn))
    thick = thing.modifiers.new("thick", "SOLIDIFY")
    thick.thickness = 0.028
    return thing


def burger():
    lower, upper = half_buns()
    put(lower, size=(1.06, 1.06, 1.0))
    lettuce(0.33, 2)
    for a in (0.3, 2.4, 4.5):
        put(slice_of("tomato", 0.27, 0.06), (0.24 * math.cos(a), 0.24 * math.sin(a), 0.37), (0.03, 0.02, a))
    patty(0.40, seed=1)
    cheese(0.585, 0.35)
    patty(0.60, seed=2)
    cheese(0.785, 0.95)
    pickle = slice_of("cucumber", 0.16, 0.04)
    for index, a in enumerate((-1.9, -0.9, 0.4, 1.7, 2.9)):
        again(pickle, (0.33 * math.cos(a), 0.33 * math.sin(a), 0.82), (0.05, 0.05, a))
    onion = soft((0.55, 0.16, 0.38), 0.25, 0.5, (1, 0.5, 0.8), 0.04)
    for a in (-1.4, 0.2, 2.2):
        ring = [(0.24 * math.cos(t), 0.24 * math.sin(t), 0.0) for t in [TAU * s / 16 for s in range(16)]]
        put(tube(ring, 0.022, onion, closed=True), (0.20 * math.cos(a), 0.20 * math.sin(a), 0.87), (0.05, 0.03, a))
    sauce = soft((0.82, 0.20, 0.06), 0.2, 0.25, Coat_Weight=0.5)
    for index, a in enumerate((-1.75, -1.15, -0.5, -2.3)):
        long = (0.16, 0.09, 0.13, 0.10)[index]
        r = 0.575
        tube([(0.40 * math.cos(a), 0.40 * math.sin(a), 0.86), (r * math.cos(a), r * math.sin(a), 0.86), (1.05 * r * math.cos(a), 1.05 * r * math.sin(a), 0.86 - long)], 0.034, sauce)
    lettuce(0.915, 5, 0.66)
    put(upper, (0, 0, 0.93), (0.03, -0.03, 1.0), (1.10, 1.10, 1.12))
    bpy.context.view_layer.update()
    seeds_on(upper, 90, 3, soft((0.93, 0.82, 0.58), 0.45, 0.3), low=0.55)
    shadow_floor()
    usual_lights()
    return dict(eye=(0.5, -5.2, 1.5), target=(0, 0, 0.66), lens=95)


def iced(stops, beans=None, straw_colour=(0.04, 0.04, 0.045)):
    outer = lambda z: 0.34 + 0.075 * z / 1.5
    wall = [(0.0, 0.0), (outer(0) - 0.03, 0.0), (outer(0), 0.03)] + [(outer(z), z) for z in (0.3, 0.6, 0.9, 1.2, 1.48)] + [(outer(1.5) - 0.012, 1.5), (outer(1.5) - 0.026, 1.48)] + [(outer(z) - 0.026, z) for z in (1.2, 0.9, 0.6, 0.3, 0.12)] + [(0.30, 0.10), (0.0, 0.10)]
    lathe(wall, clear_glass())
    drink = soft((0.5, 0.3, 0.15), 0.08, 0.10, (1, 0.6, 0.3), 0.03)
    ramp(drink, stops, by="height", scale=3.2, detail=8, twist=0.75, low=0.1, high=1.25)
    lathe([(0.0, 0.105), (0.297, 0.105)] + [(outer(z) - 0.0275, z) for z in (0.13, 0.4, 0.8, 1.2)] + [(outer(1.22) - 0.03, 1.215), (0.0, 1.21)], drink)
    ice(8, 0.20, 1.14, 1.44, 6, 0.25)
    straw((0.1, 0.05, 0.3), (0.32, 0.15, 2.15), straw_colour, 0.042)
    droplets(lambda z: outer(z) + 0.002, 0.12, 1.15, 330)
    if beans:
        beans()
    shadow_floor()
    usual_lights(rim=650)
    lamp((0.0, 4.0, 1.2), (0, 0, 0.8), 260, 2.0, (1.0, 0.82, 0.6))
    return dict(eye=(0.2, -6.0, 2.1), target=(0.05, 0, 0.98), lens=78, size=(640, 896))


def coffee_beans(count, middle, spread, seed=4):
    dice = random.Random(seed)
    bean = roughen(ball(1.0, bumpy(paint("bean", (0.055, 0.020, 0.009), 0.3, Coat_Weight=0.4), 8, 0.2), 4), lambda at, out: Vector((at.x, at.y, max(at.z, -0.35) - 0.55 * math.exp(-((at.x + 0.12 * math.sin(at.y * 3)) / 0.10) ** 2) * (at.z > 0))))
    bean.location = (0, 0, -50)
    for place in scattered(count, seed, 1.0, 0.17):
        again(bean, (middle[0] + place.x * spread[0], middle[1] + place.y * spread[1], 0.04 + 0.03 * dice.random()), (dice.uniform(-0.3, 0.3), dice.uniform(-0.3, 0.3), dice.uniform(0, 6)), (0.062, 0.085, 0.052))


def iced_coffee():
    return iced([(0.05, (0.93, 0.80, 0.62)), (0.32, (0.72, 0.42, 0.20)), (0.52, (0.24, 0.085, 0.022)), (0.80, (0.045, 0.012, 0.004))], lambda: coffee_beans(26, (0.0, -0.62), (0.62, 0.20)))


def matcha():
    def leaves():
        for x, y, a in ((-0.50, -0.42, 0.9), (0.52, -0.40, -0.7), (0.30, -0.66, -1.5)):
            put(leaf(0.46, 0.22, GREEN_LEAF(), 0.3), (x, y, 0.03), (0, 0, a))
        powder = bumpy(paint("powder", (0.24, 0.42, 0.05), 0.95), 40, 0.6)
        put(roughen(ball(0.26, powder, 5), lambda at, out: at + out * 0.05 * wild(at, 8)), (-0.18, -0.72, 0.0), size=(1.2, 0.7, 0.45))

    return iced([(0.05, (0.95, 0.92, 0.82)), (0.36, (0.74, 0.80, 0.44)), (0.55, (0.24, 0.42, 0.04)), (0.85, (0.08, 0.22, 0.012))], leaves, (0.93, 0.90, 0.80))


def boba():
    outer = lambda z: 0.31 + 0.12 * z / 1.45
    lathe([(0.0, 0.0), (outer(0), 0.0)] + [(outer(z), z) for z in (0.02, 0.5, 1.0, 1.45)] + [(outer(1.45) + 0.025, 1.46), (outer(1.45) + 0.025, 1.50), (outer(1.45), 1.51)], clear_glass(edge=0.35))
    lathe([(outer(1.45) + 0.02, 1.50), (0.40, 1.62), (0.30, 1.74), (0.16, 1.80), (0.07, 1.81)], clear_glass(edge=0.4))
    tea = ramp(soft((0.75, 0.48, 0.26), 0.15, 0.2, (1, 0.6, 0.3), 0.05), [(0.10, (0.20, 0.07, 0.015)), (0.32, (0.48, 0.21, 0.065)), (0.62, (0.70, 0.40, 0.18)), (0.95, (0.88, 0.68, 0.44))], by="height", scale=2.0, detail=8, twist=0.6, low=0.0, high=1.4)
    lathe([(0.0, 0.02), (outer(0.02) - 0.03, 0.02), (outer(1.36) - 0.03, 1.36), (0.0, 1.37)], tea)
    pearl = ball(0.062, paint("pearl", (0.018, 0.008, 0.005), 0.12, Coat_Weight=0.8), 3)
    pearl.location = (0, 0, -50)
    dice = random.Random(3)
    for index in range(150):
        z = 0.07 + 0.42 * (index / 150) ** 1.2
        a = index * 2.39996 + dice.uniform(-0.2, 0.2)
        again(pearl, ((outer(z) - 0.040) * math.cos(a), (outer(z) - 0.040) * math.sin(a), z))
    foam = bumpy(soft((0.96, 0.91, 0.82), 0.6, 0.5), 22, 0.3)
    put(roughen(ball(0.36, foam, 5), lambda at, out: at + out * 0.03 * wild(at, 7)), (0, 0, 1.38), size=(1, 1, 0.42))
    straw((0.05, 0.03, 0.2), (0.20, 0.08, 2.45), (0.95, 0.28, 0.45), 0.072)
    droplets(lambda z: outer(z) + 0.002, 0.1, 1.3, 160)
    shadow_floor()
    usual_lights()
    return dict(eye=(0.2, -7.0, 2.0), target=(0.05, 0, 1.18), lens=84, size=(576, 896))


def scoop(place, colour, seed, light=None, radius=0.36):
    skin = ramp(soft(colour, 0.42, 0.45, (1, 0.7, 0.5), 0.05), [(0.3, tuple(c * 0.82 for c in colour)), (0.65, light or tuple(min(1, c * 1.12) for c in colour))], scale=3.5)
    shift = Vector((seed * 4.1, seed * 2.3, 0))

    def change(at, out):
        drawn = wild(Vector((at.x * 1.2, at.y * 1.2, at.z * 7)) + shift, 1.6)
        rough = 0.045 * drawn + 0.02 * wild(at + shift, 13)
        t = max(0.0, 1 - abs(at.z / radius + 0.62) / 0.26)
        skirt = 0.10 * t * (0.8 + 0.8 * wild(at + shift, 5))
        flat = Vector((at.x, at.y, 0)).normalized() if t else Vector()
        return at + out * rough + flat * skirt

    return put(roughen(ball(radius, bumpy(skin, 26, 0.18), 6), change), place)


def gelato():
    steps, rows, corners, faces = 160, 120, [], []
    for row in range(rows + 1):
        z = 1.35 * row / rows
        for step in range(steps):
            a = TAU * step / steps
            r = 0.03 + 0.33 * z / 1.35
            u, v = a * 5 + z * 9, a * 5 - z * 9
            ridge = max(abs(math.cos(u)) ** 14, abs(math.cos(v)) ** 14)
            corners.append(((r + 0.018 * ridge) * math.cos(a), (r + 0.018 * ridge) * math.sin(a), z))
    for row in range(rows):
        for step in range(steps):
            a, b = row * steps + step, row * steps + (step + 1) % steps
            faces.append((a, b, b + steps, a + steps))
    wafer = bumpy(ramp(soft((0.80, 0.47, 0.17), 0.6, 0.15, (1, 0.6, 0.2), 0.03), [(0.3, (0.60, 0.30, 0.09)), (0.7, (0.88, 0.57, 0.24))], scale=5), 40, 0.12)
    parts = [shape("cone", corners, faces, wafer)]
    parts.append(scoop((-0.21, -0.02, 1.52), (0.95, 0.46, 0.55), 1, (0.99, 0.72, 0.76)))
    parts.append(scoop((0.22, 0.02, 1.52), (0.52, 0.68, 0.28), 2, (0.74, 0.84, 0.48)))
    parts.append(scoop((0.0, 0.0, 1.98), (0.97, 0.89, 0.70), 3))
    chocolate = paint("chocolate", (0.075, 0.024, 0.010), 0.16, Coat_Weight=0.6)

    def pour(at, out):
        a = math.atan2(at.y, at.x)
        edge = 0.10 + 0.13 * math.sin(a * 5) + 0.07 * math.sin(a * 3 + 1)
        lift = 0.026 if at.z / 0.375 > edge else -0.10
        return at + out * lift

    parts.append(put(roughen(ball(0.375, chocolate, 6), pour), (0, 0, 1.995)))
    for x, turn in ((0.20, 0.35), (0.29, 0.5)):
        stick = box((0.10, 0.05, 0.95), wafer, 0.012)
        parts.append(put(stick, (x, 0.12, 2.40), (0.1, turn, 0.3)))
    cherry = ball(0.115, soft((0.60, 0.01, 0.02), 0.12, 0.3, (1, 0.1, 0.1), 0.05, Coat_Weight=0.8), 4)
    parts.append(put(cherry, (-0.05, -0.02, 2.45)))
    parts.append(tube([(-0.05, -0.02, 2.55), (-0.08, 0.0, 2.72), (-0.20, 0.02, 2.86)], 0.012, paint("stalk", (0.20, 0.26, 0.06), 0.6)))
    under(parts, turn=(0.0, 0.0, 0.0))
    usual_lights()
    return dict(eye=(0.3, -7.0, 2.4), target=(0.03, 0, 1.42), lens=86, size=(576, 896))


def cocktails():
    def glass(x, y, stops, seed, fruit):
        parts_before = set(bpy.data.objects)
        bowl = [(0.0, 0.0), (0.30, 0.0), (0.31, 0.02), (0.06, 0.06), (0.05, 0.16), (0.10, 0.22), (0.25, 0.40), (0.29, 0.62), (0.24, 0.90), (0.23, 1.05), (0.30, 1.38)]
        inner = [(0.283, 1.38), (0.212, 1.05), (0.222, 0.90), (0.272, 0.62), (0.232, 0.41), (0.09, 0.25), (0.0, 0.23)]
        lathe(bowl + inner, clear_glass(), 96)
        drink = soft((1, 1, 1), 0.05, 0.15, (1, 0.6, 0.4), 0.05, Coat_Weight=0.5)
        glowing(ramp(drink, stops, by="height", scale=2.4, twist=0.35, low=0.25, high=1.2), 0.16)
        lathe([(0.0, 0.235), (0.088, 0.255), (0.230, 0.415), (0.2705, 0.62), (0.2205, 0.90), (0.2105, 1.05), (0.245, 1.2), (0.0, 1.2)], drink)
        ice(5, 0.13, 1.02, 1.30, seed, 0.19)
        put(citrus(fruit, 0.24, 0.045), (0.27, -0.06, 1.42), (1.45, 0.15, 0.5))
        straw((-0.05, 0.02, 0.4), (-0.30, 0.10, 2.0), (0.95, 0.93, 0.90), 0.034, (0.88, 0.10, 0.20))
        umbrella((-0.02, 0.10, 1.86), (0.25, 0.55, 0.0), (0.92, 0.12, 0.36) if seed % 2 else (0.10, 0.55, 0.75), 0.34)
        mint((-0.08, -0.12, 1.32), 0.8, 0.20)
        cherry = ball(0.075, soft((0.60, 0.01, 0.02), 0.1, 0.3, Coat_Weight=0.8), 4)
        put(cherry, (0.08, -0.16, 1.32))
        new = [it for it in everything_since(parts_before) if it.parent is None]
        under(new, (x, y, 0))

    glass(-0.42, 0.0, [(0.05, (0.70, 0.005, 0.02)), (0.40, (0.96, 0.15, 0.005)), (0.85, (1.0, 0.60, 0.04))], 1, "orange")
    glass(0.46, 0.25, [(0.05, (0.005, 0.10, 0.50)), (0.45, (0.01, 0.45, 0.62)), (0.90, (0.35, 0.85, 0.55))], 2, "lime")
    frangipani((0.10, -0.62, 0.08), (0.15, 0.1, 0.4), 0.36)
    frangipani((-0.95, -0.35, 0.06), (0.1, -0.1, 1.4), 0.30)
    shadow_floor()
    usual_lights(rim=700)
    lamp((0, 4.2, 1.6), (0, 0, 0.8), 520, 3.0, (1.0, 0.72, 0.55))
    return dict(eye=(0.2, -6.6, 2.2), target=(-0.05, 0, 0.98), lens=78, size=(768, 896))


def coconut():
    green = ramp(paint("husk", (0.20, 0.42, 0.05), 0.38, Coat_Weight=0.25), [(0.25, (0.10, 0.27, 0.03)), (0.55, (0.26, 0.50, 0.07)), (0.80, (0.50, 0.62, 0.16))], scale=1.6, detail=10)
    rows = [(0.0, 0.0), (0.30, 0.02)]
    for step in range(3, 27):
        a = -math.pi / 2 + math.pi * step / 34
        rows.append((0.66 * math.cos(a) ** 0.92, 0.62 + 0.62 * math.sin(a)))
    top = rows[-1]
    husk = lathe(rows, bumpy(green, 5, 0.10), 160)
    roughen(husk, lambda at, out: at + Vector((at.x, at.y, 0)) * 0.035 * math.cos(3 * math.atan2(at.y, at.x)) + out * 0.012 * wild(at, 3))
    fibre = bumpy(ramp(soft((0.88, 0.80, 0.60), 0.8, 0.2), [(0.3, (0.74, 0.62, 0.40)), (0.7, (0.95, 0.90, 0.76))], scale=14), 40, 0.5)
    z = top[1]
    lathe([(top[0] * 1.02, z), (top[0] * 0.8, z + 0.015), (0.31, z - 0.01), (0.305, z - 0.03)], fibre, 120)
    lathe([(0.31, z - 0.012), (0.285, z - 0.012), (0.285, z - 0.05)], paint("shell", (0.16, 0.08, 0.035), 0.6), 96)
    lathe([(0.286, z - 0.014), (0.235, z - 0.02), (0.232, z - 0.16)], soft((0.97, 0.96, 0.93), 0.3, 0.5, (1, 0.95, 0.9), 0.06), 96)
    lathe([(0.234, z - 0.10), (0.0, z - 0.10)], paint("water", (0.88, 0.93, 0.88), 0.03, Transmission_Weight=0.5, IOR=1.33), 64)
    straw((0.02, 0.05, 0.75), (-0.42, 0.18, 2.05), (0.96, 0.94, 0.90), 0.04, (0.92, 0.16, 0.24))
    frangipani((0.34, -0.22, z + 0.05), (0.5, 0.25, 0.2), 0.42)
    umbrella((0.20, 0.20, 1.92), (0.15, 0.45, 0.3), (0.95, 0.60, 0.08), 0.44)
    put(citrus("lime", 0.24, 0.05), (0.62, -0.62, 0.24), (1.35, 0.0, 0.45))
    put(leaf(1.5, 0.52, GREEN_LEAF(), 0.15, 0.12), (-0.5, -0.45, 0.02), (0, 0, 1.25))
    put(leaf(1.4, 0.48, GREEN_LEAF(), 0.15, 0.12), (0.4, -0.2, 0.02), (0, 0, -1.6))
    shadow_floor()
    usual_lights()
    return dict(eye=(0.0, -6.0, 3.1), target=(0, 0, 0.92), lens=84, size=(768, 896))


def nasi_campur():
    put(load("carved_wooden_plate"), size=1.02)
    banana_leaf = bumpy(ramp(soft((0.13, 0.34, 0.05), 0.35, 0.2, (0.4, 1, 0.2), 0.03, Coat_Weight=0.2), [(0.3, (0.09, 0.27, 0.03)), (0.7, (0.22, 0.45, 0.09))], scale=2), 22, 0.2, kind="ShaderNodeTexWave")
    lathe([(1.02, 0.30), (0.95, 0.245), (0.6, 0.22), (0.0, 0.215)], banana_leaf, 128)
    base = 0.22
    rice_mound((0.02, 0.10, base), 0.44, 0.44)
    dice = random.Random(8)
    for index in range(3):
        skewer((-0.55 + 0.21 * index, -0.98 + 0.03 * index, base + 0.14 + 0.02 * index), (0.10, 0, 0.42 - 0.10 * index), index + 1, 5)
    egg_half((0.56, -0.38, base + 0.25), (0.15, 0.25, 0.5), 0.23)
    egg_half((0.78, 0.02, base + 0.25), (0.05, 0.30, 0.9), 0.22)
    for index in range(4):
        put(slice_of("cucumber", 0.17, 0.045), (0.64 - 0.05 * index, 0.42 + 0.07 * index, base + 0.10 + 0.05 * index), (0.45, 0.25, 0.4))
    put(slice_of("tomato", 0.19, 0.05), (0.32, 0.66, base + 0.13), (0.4, 0.0, 0.2))
    put(slice_of("tomato", 0.19, 0.05), (0.12, 0.70, base + 0.15), (0.4, 0.1, 0.1))
    sambal = bumpy(ramp(soft((0.62, 0.05, 0.012), 0.22, 0.2, (1, 0.2, 0.1), 0.03, Coat_Weight=0.6), [(0.3, (0.38, 0.02, 0.006)), (0.7, (0.86, 0.16, 0.03))], scale=8), 18, 0.6)
    put(roughen(ball(0.21, sambal, 5), lambda at, out: at + out * 0.06 * wild(at, 9)), (0.30, -0.58, base + 0.04), size=(1.1, 0.9, 0.5))
    greens = [soft(c, 0.35, 0.25) for c in ((0.20, 0.42, 0.06), (0.36, 0.55, 0.12), (0.92, 0.88, 0.74), (0.70, 0.32, 0.08))]
    for index in range(120):
        a, r = dice.uniform(0, TAU), 0.25 * math.sqrt(dice.random())
        x, y, z = -0.62 + r * math.cos(a), 0.28 + r * math.sin(a), base + 0.03 + 0.20 * (1 - (r / 0.25) ** 2) * dice.random()
        t = dice.uniform(0, TAU)
        long = dice.uniform(0.05, 0.10)
        tube([(x, y, z), (x + long * math.cos(t), y + long * math.sin(t), z + dice.uniform(0.0, 0.04)), (x + 2 * long * math.cos(t + 0.5), y + 2 * long * math.sin(t + 0.5), z)], 0.013, greens[dice.choice((0, 0, 1, 2, 3))])
    nut = ball(1.0, bumpy(paint("nut", (0.60, 0.33, 0.12), 0.45), 10, 0.2), 3)
    nut.location = (0, 0, -50)
    for place in scattered(24, 5, 0.2, 0.05):
        again(nut, (-0.18 + place.x, 0.66 + 0.7 * place.y, base + 0.07 + 0.03 * dice.random()), [dice.uniform(0, 3) for _ in range(3)], (0.035, 0.035, 0.055))
    shallot = paint("shallot", (0.42, 0.16, 0.035), 0.5)
    for index in range(46):
        a, r = dice.uniform(0, TAU), 0.17 * math.sqrt(dice.random())
        x, y = 0.02 + r * math.cos(a), 0.10 + r * math.sin(a)
        curl = [(x + 0.035 * math.cos(t), y + 0.035 * math.sin(t), base + 0.44 - 0.5 * r * r + 0.015 * t) for t in (0, 0.9, 1.8, 2.7, 3.4)]
        tube(curl, 0.007, shallot)
    chili((0.40, -0.80, base + 0.12), (0, 0, -0.8), 0.42)
    cracker = ramp(soft((0.93, 0.80, 0.55), 0.55, 0.3), [(0.3, (0.86, 0.66, 0.38)), (0.7, (0.98, 0.90, 0.70))], scale=5)
    chip = lathe([(0.0, 0.0), (0.12, 0.0), (0.24, 0.0), (0.36, 0.0), (0.42, 0.0)], bumpy(cracker, 12, 0.7, kind="ShaderNodeTexVoronoi"), 64)
    roughen(chip, lambda at, out: at + Vector((0, 0, 0.11 * wild(at, 3.0) + 0.02 * wild(at, 14))) + Vector((at.x, at.y, 0)) * 0.12 * wild(at, 2))
    chip.modifiers.new("thick", "SOLIDIFY").thickness = 0.02
    put(chip, (-0.20, 0.86, base + 0.38), (1.1, 0.1, 0.2))
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -4.7, 4.3), target=(0.02, -0.06, 0.30), lens=72)


def satay():
    leaf_skin = bumpy(ramp(soft((0.13, 0.34, 0.05), 0.35, 0.2, (0.4, 1, 0.2), 0.03, Coat_Weight=0.25), [(0.3, (0.08, 0.25, 0.03)), (0.7, (0.22, 0.45, 0.09))], scale=2), 14, 0.25, kind="ShaderNodeTexWave")
    put(leaf(3.6, 1.7, leaf_skin, 0.04, 0.02), (1.75, -0.35, 0.02), (0, 0, 1.45))
    for index in range(6):
        skewer((-0.95 + 0.34 * index, -0.75 + 0.04 * (index % 2), 0.16 + 0.10 * (index % 2)), (0.02, 0, 0.10 - 0.04 * index), index + 3, 5)
    peanut = bumpy(ramp(soft((0.45, 0.20, 0.05), 0.2, 0.15, Coat_Weight=0.8), [(0.3, (0.26, 0.09, 0.02)), (0.7, (0.62, 0.32, 0.10))], scale=7), 16, 0.4)
    strew(chunk(3, 1.0, paint("nut", (0.72, 0.46, 0.20), 0.6), 0.5, 2), 260, 5, (-1.1, 0.95), (-0.55, 0.60), (0.012, 0.026), 0.20)
    strew(ball(1.0, soft((0.30, 0.55, 0.12), 0.4), 1), 90, 6, (-1.1, 0.95), (-0.55, 0.60), (0.010, 0.018), 0.20)
    put(load("wooden_bowl_02"), (0.72, 1.12, 0.0), (0, 0, 0.6), 0.78)
    put(roughen(ball(0.42, peanut, 5), lambda at, out: at + out * 0.03 * wild(at, 6)), (0.72, 1.12, 0.42), size=(1, 1, 0.28))
    put(citrus("lime", 0.24, 0.07), (1.12, -0.78, 0.22), (1.15, 0.1, -0.35))
    chili((0.72, -1.0, 0.08), (0, 0, 0.9), 0.5)
    onion = soft((0.60, 0.20, 0.42), 0.25, 0.5, (1, 0.5, 0.8), 0.04)
    for x, y in ((-1.15, -0.72), (-1.28, -0.52), (-1.02, -0.90)):
        tube([(x + 0.12 * math.cos(t), y + 0.12 * math.sin(t), 0.07) for t in [TAU * s / 14 for s in range(14)]], 0.018, onion, closed=True)
    shadow_floor()
    usual_lights()
    return dict(eye=(0.0, -5.4, 3.9), target=(0, 0.12, 0.2), lens=64, size=(896, 768))


def donut(place, turn, glaze, seed, colours):
    dough = bumpy(ramp(soft((0.78, 0.45, 0.17), 0.6, 0.2, (1, 0.6, 0.2), 0.04), [(0.3, (0.62, 0.31, 0.09)), (0.7, (0.88, 0.58, 0.27))], scale=4), 22, 0.15)
    big, small, steps, sides = 0.42, 0.235, 120, 48

    def ring(grow, material, cover):
        corners, faces = [], []
        for step in range(steps):
            a = TAU * step / steps
            for side in range(sides):
                b = TAU * side / sides
                r = small + grow
                if cover is not None:
                    edge = -0.10 + 0.13 * math.sin(a * 6 + seed) + 0.09 * math.sin(a * 11 + 2 * seed)
                    r += 0.0 if math.sin(b) > edge else -0.05
                pale = 0.0 if cover is not None else -0.008 * math.exp(-(math.sin(b) / 0.12) ** 2)
                x = big + (r + pale) * math.cos(b)
                corners.append((x * math.cos(a), x * math.sin(a), 0.82 * (r + pale) * math.sin(b)))
        for step in range(steps):
            for side in range(sides):
                i, j = (step + 1) % steps, (side + 1) % sides
                faces.append((step * sides + side, i * sides + side, i * sides + j, step * sides + j))
        thing = shape("donut", corners, faces, material)
        shift = Vector((seed, seed, 0))
        return roughen(thing, lambda at, out: at + out * 0.022 * wild(at + shift, 2.4))

    base = ring(0.0, dough, None)
    icing = ring(0.018, soft(glaze, 0.14, 0.3, (1, 0.6, 0.6), 0.03, Coat_Weight=0.7), True)
    bpy.context.view_layer.update()
    before = set(bpy.data.objects)
    if colours:
        sprinkle_all_over(icing, 110, seed, colours)
    extra = [it for it in everything_since(before) if it.location.z > -40]
    return under([base, icing, *extra], place, turn)


def donuts():
    party = [(0.95, 0.15, 0.30), (0.98, 0.80, 0.10), (0.15, 0.55, 0.90), (0.98, 0.98, 0.95), (0.20, 0.75, 0.35)]
    donut((0, 0, 0.21), (0, 0, 0), (0.10, 0.030, 0.012), 3, party)
    donut((0.04, 0.02, 0.60), (0.03, 0.02, 0.8), (0.96, 0.93, 0.86), 5, [(0.25, 0.10, 0.04), (0.45, 0.20, 0.08)])
    donut((-0.02, 0.0, 0.98), (-0.02, 0.05, 1.9), (0.94, 0.30, 0.46), 7, party)
    donut((0.86, -0.42, 0.62), (1.22, 0.1, 0.55), (0.42, 0.74, 0.62), 9, [(0.98, 0.98, 0.95), (0.95, 0.30, 0.50)])
    shadow_floor()
    usual_lights()
    return dict(eye=(0.0, -5.6, 2.7), target=(0.30, 0, 0.62), lens=70)


LIFTED = True


def pizza():
    base = bumpy(ramp(soft((0.80, 0.50, 0.20), 0.65, 0.15), [(0.30, (0.13, 0.045, 0.012)), (0.42, (0.52, 0.25, 0.07)), (0.58, (0.80, 0.50, 0.19)), (0.80, (0.93, 0.72, 0.42))], scale=4.5), 20, 0.25)
    top = bumpy(ramp(soft((0.96, 0.74, 0.26), 0.25, 0.35, (1, 0.6, 0.2), 0.04, Coat_Weight=0.4), [(0.34, (0.58, 0.05, 0.012)), (0.44, (0.80, 0.24, 0.04)), (0.52, (0.95, 0.66, 0.20)), (0.66, (0.98, 0.86, 0.56))], scale=3.4, detail=9), 9, 0.45)
    meat_skin = ramp(soft((0.62, 0.08, 0.03), 0.3, 0.2, Coat_Weight=0.5), [(0.35, (0.42, 0.03, 0.015)), (0.6, (0.72, 0.13, 0.05)), (0.8, (0.86, 0.36, 0.20))], scale=12)

    def wedge(start, stop, seed):
        steps, rows, corners, faces, marks = 60, 36, [], [], []
        for row in range(rows + 1):
            r = 1.22 * row / rows
            for step in range(steps + 1):
                a = start + (stop - start) * step / steps
                crust = math.exp(-((r - 1.12) / 0.085) ** 2)
                at = Vector((r * math.cos(a), r * math.sin(a), 0))
                corners.append((at.x, at.y, 0.07 + 0.15 * crust + 0.02 * wild(at, 5) + 0.035 * crust * wild(at, 3) - (0.20 if row == rows else 0)))
        for row in range(rows):
            for step in range(steps):
                a = row * (steps + 1) + step
                faces.append((a, a + 1, a + steps + 2, a + steps + 1))
                marks.append(1 if row < rows * 0.83 else 0)
        thing = shape("pizza", corners, faces, base)
        thing.data.materials.append(top)
        for face, mark in zip(thing.data.polygons, marks):
            face.material_index = mark
        parts = [thing]
        dice = random.Random(seed)
        count = 2 if stop - start < 1.2 else 11
        placed = []
        for _ in range(400):
            if len(placed) >= count:
                break
            a, r = dice.uniform(start + 0.18, stop - 0.18), dice.uniform(0.35, 0.86)
            at = Vector((r * math.cos(a), r * math.sin(a)))
            if all((at - other).length > 0.31 for other in placed):
                placed.append(at)
                disc = lathe([(0.0, 0.0), (0.10, 0.0), (0.135, 0.012), (0.145, 0.03), (0.135, 0.022), (0.10, 0.016), (0.0, 0.014)], bumpy(meat_skin, 14, 0.25), 40)
                parts.append(put(disc, (at.x, at.y, 0.085), (dice.uniform(-0.1, 0.1), dice.uniform(-0.1, 0.1), 0)))
        for _ in range(max(1, count // 3)):
            a, r = dice.uniform(start + 0.15, stop - 0.15), dice.uniform(0.3, 0.85)
            parts.append(put(leaf(0.24, 0.16, GREEN_LEAF(), 0.5), (r * math.cos(a), r * math.sin(a), 0.13), (0.1, 0.1, dice.uniform(0, 6))))
        return parts

    gap = TAU / 8
    under(wedge(-math.pi / 2 + gap / 2, 1.5 * math.pi - gap / 2, 2), (0, 0, 0.02))
    under(wedge(-math.pi / 2 - gap / 2, -math.pi / 2 + gap / 2, 5), *(((0.0, -0.46, 0.52), (-0.10, 0.0, 0.0)) if LIFTED else ((0, 0, 0.02),)))
    string = soft((0.98, 0.86, 0.50), 0.25, 0.5, (1, 0.7, 0.3), 0.04)
    dice = random.Random(6)
    for index in range(12 if LIFTED else 0):
        side = -1 if index % 2 else 1
        r = dice.uniform(0.25, 0.95)
        a = -math.pi / 2 + side * gap / 2
        x, y = r * math.cos(a), r * math.sin(a)
        low, high = Vector((x + side * 0.02, y, 0.08)), Vector((x - side * 0.03, y - 0.46, 0.57 + 0.09 * r))
        tube([low, low.lerp(high, 0.5) - Vector((0, 0, 0.10)), high], dice.uniform(0.006, 0.018), string)
    lathe([(0.0, 0.0), (1.42, 0.0), (1.45, 0.02), (1.42, 0.05), (0.0, 0.05)], bumpy(ramp(paint("wood", (0.40, 0.22, 0.10), 0.55), [(0.3, (0.27, 0.13, 0.05)), (0.7, (0.52, 0.31, 0.15))], scale=2), 9, 0.2), 128).location.z = -0.04
    shadow_floor(-0.04)
    usual_lights()
    return dict(eye=(0.9, -4.6, 5.0), target=(0, -0.16, 0.10), lens=72)


def fried_chicken():
    crisp = ramp(soft((0.72, 0.34, 0.08), 0.42, 0.2, (1, 0.5, 0.15), 0.04, Coat_Weight=0.35, Coat_Roughness=0.3), [(0.25, (0.33, 0.11, 0.018)), (0.5, (0.72, 0.33, 0.07)), (0.78, (0.92, 0.58, 0.20))], scale=6, detail=9)
    skin = bumpy(crisp, 24, 0.5, kind="ShaderNodeTexVoronoi")

    def drumstick(place, turn, seed, size=1.0):
        rows = [(0.0, -0.05), (0.06, -0.03), (0.075, 0.10), (0.095, 0.25), (0.20, 0.45), (0.29, 0.68), (0.30, 0.86), (0.22, 1.02), (0.0, 1.08)]
        fine = []
        for (r0, z0), (r1, z1) in zip(rows, rows[1:]):
            fine += [(r0 + (r1 - r0) * t / 10, z0 + (z1 - z0) * t / 10) for t in range(10)]
        fine.append(rows[-1])
        thing = lathe(fine, skin, 140)
        shift = Vector((seed * 3.1, seed, 0))

        def crust(at, out):
            thick = min(1.0, max(0.0, (at.z - 0.16) / 0.15))
            flakes = max(0.0, 0.45 - noise.voronoi((at + shift) * 7)[0][0])
            return at + out * thick * (0.05 * wild(at + shift, 6) + 0.13 * flakes + 0.03 * wild(at + shift, 17))

        roughen(thing, crust)
        bone = put(ball(0.085, soft((0.92, 0.86, 0.74), 0.5), 3), (0, 0, -0.05), size=(1.25, 0.95, 0.8))
        return under([thing, bone], place, turn, size)

    def piece(place, turn, seed, size):
        thing = ball(1.0, skin, 6)
        shift = Vector((seed * 2.7, seed * 1.9, 0))

        def crust(at, out):
            flakes = max(0.0, 0.45 - noise.voronoi((at + shift) * 3)[0][0])
            return at + out * (0.35 * wild(at + shift, 1.1) + 0.16 * flakes + 0.07 * wild(at + shift, 5))

        return put(roughen(thing, crust), place, turn, size)

    paper = paint("paper", (1, 1, 1), 0.55)
    nodes, links = paper.node_tree.nodes, paper.node_tree.links
    uv, wave, colours = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeTexGradient"), nodes.new("ShaderNodeValToRGB")
    wave.gradient_type = "RADIAL"
    many, part = nodes.new("ShaderNodeMath"), nodes.new("ShaderNodeMath")
    many.operation, many.inputs[1].default_value = "MULTIPLY", 14.0
    part.operation = "FRACT"
    colours.color_ramp.interpolation = "CONSTANT"
    colours.color_ramp.elements[0].color, colours.color_ramp.elements[1].color = (0.98, 0.52, 0.02, 1), (0.98, 0.94, 0.84, 1)
    colours.color_ramp.elements[1].position = 0.5
    for one, other in ((uv.outputs["Object"], wave.inputs[0]), (wave.outputs[0], many.inputs[0]), (many.outputs[0], part.inputs[0]), (part.outputs[0], colours.inputs[0]), (colours.outputs[0], shader_of(paper).inputs["Base Color"])):
        links.new(one, other)
    lathe([(0.0, 0.0), (0.50, 0.0), (0.51, 0.01), (0.70, 1.02), (0.725, 1.03), (0.725, 1.07), (0.69, 1.07), (0.68, 1.02), (0.60, 0.6), (0.0, 0.6)], paper, 160)
    for a, lean, rise, seed in ((-1.9, 0.35, 1.86, 1), (-0.9, 0.45, 1.72, 2), (0.6, 0.40, 1.95, 3), (2.3, 0.42, 1.92, 7)):
        foot = Vector((0.55 * math.cos(a), 0.55 * math.sin(a), rise))
        drumstick(foot, facing((-lean * math.cos(a), -lean * math.sin(a), -1)), seed, 0.95)
    for index, (x, y, z, s) in enumerate(((-0.38, -0.32, 1.08, 0.31), (0.36, -0.36, 1.10, 0.32), (0.0, -0.45, 1.16, 0.28), (0.42, 0.15, 1.14, 0.30), (-0.42, 0.18, 1.18, 0.31), (0.02, 0.05, 1.36, 0.34))):
        piece((x, y, z), (index, 0.4 * index, index * 1.3), index + 10, (s, s * 0.88, s * 0.82))
    drumstick((-1.22, -0.62, 0.24), facing((0.94, 0.25, 0.06)), 5, 0.92)
    piece((0.92, -0.42, 0.24), (0, 0, 0.4), 21, (0.34, 0.27, 0.23))
    chili((0.60, -0.92, 0.07), (0, 0, -0.5), 0.5)
    for x, y, a in ((-0.52, -0.98, 0.9), (1.28, -0.62, -0.9)):
        put(leaf(0.42, 0.28, GREEN_LEAF(), 0.5), (x, y, 0.05), (0, 0, a))
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -7.0, 2.7), target=(-0.05, 0, 0.92), lens=76, size=(768, 832))


def bakso():
    china = paint("china", (0.93, 0.92, 0.89), 0.12, Coat_Weight=0.6)
    lathe([(0.0, 0.0), (0.36, 0.0), (0.36, 0.08), (0.40, 0.10), (0.70, 0.32), (0.88, 0.62), (0.92, 0.72), (0.90, 0.73), (0.86, 0.62), (0.68, 0.36), (0.40, 0.16), (0.0, 0.14)], china, 128)
    lathe([(0.921, 0.70), (0.926, 0.722), (0.90, 0.735), (0.885, 0.70)], paint("rim", (0.68, 0.03, 0.03), 0.2), 128)
    broth = ramp(paint("broth", (0.62, 0.30, 0.07), 0.04, Transmission_Weight=0.45, IOR=1.34, Coat_Weight=0.5), [(0.35, (0.55, 0.24, 0.05)), (0.7, (0.80, 0.48, 0.14))], scale=3)
    lathe([(0.0, 0.60), (0.4, 0.60), (0.852, 0.60)], broth, 128)
    noodle = soft((0.93, 0.76, 0.36), 0.25, 0.4, (1, 0.7, 0.3), 0.03, Coat_Weight=0.3)
    dice = random.Random(3)
    for index in range(70):
        cx, cy = -0.28 + dice.gauss(0, 0.09), -0.10 + dice.gauss(0, 0.09)
        r, start, lift = dice.uniform(0.12, 0.36), dice.uniform(0, TAU), dice.uniform(0.0, 0.10)
        points = []
        for step in range(12):
            a = start + step * 0.42
            points.append((cx + r * math.cos(a) * (1 - 0.02 * step), cy + r * math.sin(a), 0.60 + lift * math.sin(step / 11 * math.pi) + dice.uniform(-0.008, 0.012)))
        tube(points, 0.017, noodle)
    beef = bumpy(ramp(soft((0.42, 0.29, 0.21), 0.35, 0.3, (1, 0.5, 0.4), 0.03, Coat_Weight=0.5), [(0.3, (0.31, 0.20, 0.14)), (0.7, (0.52, 0.38, 0.29))], scale=6), 16, 0.2)
    for index, (x, y, s) in enumerate(((0.28, -0.30, 0.20), (0.52, -0.02, 0.18), (0.22, 0.10, 0.19), (0.46, 0.34, 0.17), (0.02, 0.42, 0.18))):
        put(roughen(ball(s, beef, 5), lambda at, out: at + out * 0.018 * wild(at + Vector((index * 3, 0, 0)), 6)), (x, y, 0.62))
    egg_half((-0.36, 0.40, 0.70), (0.25, -0.15, 0.6), 0.21)
    onion = soft((0.30, 0.55, 0.12), 0.3, 0.4, (0.5, 1, 0.3), 0.03)
    for place in scattered(34, 6, 0.72, 0.09):
        r = dice.uniform(0.022, 0.036)
        tube([(place.x + r * math.cos(t), place.y + r * math.sin(t), 0.625 + 0.06 * (abs(place.x + 0.28) < 0.3)) for t in [TAU * s / 8 for s in range(8)]], 0.008, onion, closed=True)
    for x, y, a in ((-0.62, -0.10, 0.4), (-0.55, 0.12, 1.3), (-0.02, -0.55, -0.6)):
        put(leaf(0.34, 0.24, GREEN_LEAF(), 0.4), (x, y, 0.64), (0.1, 0.1, a))
    red = soft((0.75, 0.03, 0.015), 0.2, 0.2, Coat_Weight=0.5)
    for x, y in ((0.02, -0.18), (0.10, -0.10), (0.62, 0.20), (0.36, -0.56)):
        tube([(x + 0.04 * math.cos(t), y + 0.04 * math.sin(t), 0.64) for t in [TAU * s / 8 for s in range(8)]], 0.014, red, closed=True)
    wood = bumpy(paint("sticks", (0.24, 0.11, 0.05), 0.4), 6, 0.1)
    for shift in (0.0, 0.11):
        tube([(0.35 + shift, -0.95, 0.74), (0.75 + shift, 0.0, 0.76), (1.12 + shift, 0.95, 0.80)], 0.03, wood)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -4.6, 3.6), target=(0.02, 0, 0.42), lens=78)


def latte():
    china = paint("china", (0.95, 0.94, 0.91), 0.12, Coat_Weight=0.6)
    lathe([(0.0, 0.0), (0.42, 0.0), (0.45, 0.02), (0.78, 0.10), (0.80, 0.12), (0.77, 0.125), (0.42, 0.05), (0.0, 0.045)], china, 128)
    lathe([(0.0, 0.05), (0.26, 0.05), (0.28, 0.08), (0.42, 0.28), (0.50, 0.52), (0.52, 0.62), (0.505, 0.635), (0.485, 0.60), (0.40, 0.30), (0.26, 0.12), (0.0, 0.11)], china, 128)
    handle = [(0.47, 0.0, 0.52), (0.62, 0.0, 0.55), (0.70, 0.0, 0.43), (0.62, 0.0, 0.29), (0.42, 0.0, 0.27)]
    put(tube(handle, 0.042, china), turn=(0, 0, -0.5))
    art = slice_of("latte", 0.488, 0.02, Coat_Weight=0.35, Subsurface_Weight=0.2)
    put(art, (0, 0, 0.585), (0, 0, 0.35))
    bread = load("croissant")
    put(bread, (-0.95, -0.62, 0.0), (0, 0, 0.35), 0.62)
    coffee_beans(22, (0.98, -0.55), (0.42, 0.26), 9)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -4.9, 4.1), target=(-0.08, -0.18, 0.25), lens=68, size=(896, 768))


def fruit():
    def place(name, at, turn=(0, 0, 0), size=1.0, only=None):
        return put(load(name, only), at, turn, size)

    place("bananas", (-0.15, 0.55, 0.05), (0.2, 0, 1.4), 0.85, "bunch")
    place("food_pomegranate_01", (0.72, 0.15, 0.0), (0.1, 0.1, 0.4), 0.92)
    place("food_apple_01", (-0.78, 0.0, 0.0), (0, 0, 1.0), 0.95)
    place("lemon", (0.12, -0.05, 0.05), (1.45, 0, 0.7), 0.85)
    place("food_lime_01", (-0.30, -0.55, 0.0), (0.2, 0.1, 0), 0.85)
    place("food_kiwi_01", (0.58, -0.62, 0.05), (1.4, 0, 1.1), 0.72)
    place("food_avocado_01", (1.32, -0.32, 0.05), (1.35, 0, 0.5), 0.72)
    place("food_lychee_01", (-0.98, -0.62, 0.0), (0.2, 0, 0), 0.9)
    place("food_lychee_01", (-1.28, -0.38, 0.0), (0.1, 0.4, 2), 0.86)
    put(citrus("orange", 0.36, 0.08), (0.12, -0.98, 0.34), (1.30, 0, 0.12))
    put(slice_of("kiwi", 0.27, 0.07), (0.86, -0.98, 0.25), (1.30, 0, -0.25))
    put(citrus("lime", 0.25, 0.07), (-0.62, -1.02, 0.24), (1.30, 0, 0.35))
    for x, y, a in ((-1.5, -0.2, 1.1), (1.62, 0.1, -1.0), (0.3, 1.0, 0.1)):
        put(leaf(0.85, 0.42, GREEN_LEAF(), 0.3), (x, y, 0.05), (0.2, 0, a))
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -6.4, 2.7), target=(0.05, -0.1, 0.62), lens=56, size=(960, 768))


def juices():
    outer = lambda z: 0.27 + 0.05 * z / 1.3
    wall = [(0.0, 0.0), (0.25, 0.0), (outer(0), 0.03)] + [(outer(z), z) for z in (0.4, 0.8, 1.28)] + [(outer(1.3) - 0.012, 1.3), (outer(1.3) - 0.024, 1.28)] + [(outer(z) - 0.024, z) for z in (0.8, 0.4, 0.1)] + [(0.22, 0.08), (0.0, 0.08)]

    def glass(x, y, colours, slice_, seed):
        before = set(bpy.data.objects)
        lathe(wall, clear_glass())
        juice = ramp(soft(colours[0], 0.1, 0.5, (1, 0.6, 0.4), 0.1), [(0.3, colours[0]), (0.7, colours[1])], scale=2.5)
        lathe([(0.0, 0.085), (0.22, 0.085), (outer(0.12) - 0.0255, 0.12), (outer(1.1) - 0.0255, 1.1), (0.0, 1.105)], juice)
        droplets(lambda z: outer(z) + 0.002, 0.1, 1.05, 130, seed)
        put(slice_of(slice_, 0.22, 0.045), (0.30, -0.05, 1.33), (1.45, 0.2, 0.4))
        straw((0, 0, 0.3), (-0.26, 0.08, 1.95), (0.96, 0.95, 0.92), 0.034, colours[1])
        mint((-0.06, -0.10, 1.12), seed, 0.18)
        under([it for it in everything_since(before) if it.parent is None and it.location.z > -40], (x, y, 0))

    glass(-0.78, 0.05, ((0.80, 0.05, 0.07), (0.95, 0.20, 0.16)), "strawberry", 1)
    glass(0.0, -0.18, ((0.96, 0.44, 0.02), (1.0, 0.66, 0.12)), "orange", 2)
    glass(0.78, 0.05, ((0.30, 0.52, 0.06), (0.52, 0.72, 0.18)), "kiwi", 3)
    put(citrus("orange", 0.30, 0.09), (-0.42, -0.62, 0.05), (0.05, 0.05, 0))
    put(slice_of("kiwi", 0.22, 0.08), (0.50, -0.68, 0.05), (0.05, 0, 0))
    put(load("food_lime_01"), (1.18, -0.42, 0), size=0.7)
    put(load("food_apple_01"), (-1.22, -0.36, 0), size=0.68)
    shadow_floor()
    usual_lights()
    lamp((0, 4.0, 1.5), (0, 0, 0.7), 300, 3.0)
    return dict(eye=(0, -6.6, 2.2), target=(0, 0, 0.88), lens=66, size=(896, 832))


def cake():
    put(load("strawberry_chocolate_cake"), (0, 0, 0.52))
    china = paint("stand", (0.95, 0.94, 0.92), 0.12, Coat_Weight=0.6)
    lathe([(0.0, 0.0), (0.62, 0.0), (0.60, 0.05), (0.18, 0.10), (0.12, 0.25), (0.16, 0.42), (0.5, 0.46), (1.46, 0.48), (1.50, 0.50), (1.46, 0.52), (0.0, 0.52)], china, 128)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -5.8, 3.0), target=(0, 0, 0.52), lens=58)


def croissants():
    put(load("wooden_cutting_board"), size=(0.72, 0.72, 0.72))
    base = 0.30
    for x, y, z, a, tilt in ((-0.72, 0.10, 0.0, 0.25, 0), (0.72, 0.18, 0.0, -0.2, 0), (0.0, -0.28, 0.0, 0.05, 0), (-0.38, 0.08, 0.50, 0.5, 0.1), (0.42, 0.02, 0.50, -0.35, -0.1), (0.02, 0.0, 0.92, 0.12, 0.0)):
        put(load("croissant"), (x, y, base + z), (tilt, 0, a), 0.72)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -5.8, 2.9), target=(0, 0, 0.62), lens=60, size=(896, 768))


def spa():
    stone = bumpy(ramp(paint("stone", (0.05, 0.05, 0.055), 0.35, Coat_Weight=0.4), [(0.3, (0.028, 0.029, 0.032)), (0.7, (0.10, 0.10, 0.11))], scale=6), 40, 0.08)
    z = 0.0
    for index, (wide, tall) in enumerate(((0.62, 0.17), (0.52, 0.15), (0.42, 0.14), (0.30, 0.11))):
        z += tall
        put(roughen(ball(1.0, stone, 5), lambda at, out: at * (1 + 0.05 * wild(at + Vector((index * 2, 0, 0)), 1.2))), (0.35 + 0.03 * math.sin(index * 2.4), 0.02 * index, z), (0, 0, index), (wide, wide * 0.86, tall))
        z += tall * 0.93
    frangipani((0.35, 0.0, z + 0.02), (0.05, 0, 0.3), 0.40)
    frangipani((-0.30, -0.78, 0.05), (0.1, 0.05, 0.9), 0.38)
    frangipani((1.05, -0.62, 0.05), (0.1, -0.1, 2.0), 0.36)
    wax = soft((0.95, 0.88, 0.74), 0.4, 0.8, (1, 0.6, 0.3), 0.15)
    lathe([(0.0, 0.0), (0.27, 0.0), (0.28, 0.02), (0.28, 0.72), (0.26, 0.74), (0.18, 0.70), (0.0, 0.69)], wax).location = (-0.80, 0.25, 0)
    flame = lathe([(0.0, 0.0), (0.045, 0.05), (0.06, 0.12), (0.04, 0.22), (0.012, 0.33), (0.0, 0.36)], paint("flame", (1, 0.5, 0.1), 0.5, Emission_Color=(1.0, 0.52, 0.14), Emission_Strength=14.0))
    flame.location = (-0.80, 0.25, 0.76)
    towel = bumpy(soft((0.90, 0.86, 0.78), 0.95, 0.2), 60, 0.8)
    for index, (x, y, z_) in enumerate(((-0.1, 0.95, 0.24), (0.62, 1.0, 0.24), (0.26, 0.96, 0.62))):
        roll = [(0.24 * (1 - 0.035 * s) * math.cos(s * 0.42), 0.24 * (1 - 0.035 * s) * math.sin(s * 0.42)) for s in range(26)]
        corners, faces = [], []
        for end in (-0.85, 0.85):
            corners += [(end, r, h) for r, h in roll]
        faces = [(s, s + 1, 26 + s + 1, 26 + s) for s in range(25)]
        thing = put(shape("towel", corners, faces, towel), (x - 0.1, y, z_), (0, 0, 1.57 if False else 0.1), (0.8, 1, 1))
        thing.modifiers.new("thick", "SOLIDIFY").thickness = 0.045
    for x, y, a in ((-1.1, -0.55, 0.9), (1.35, -0.2, -0.8)):
        put(leaf(1.0, 0.46, GREEN_LEAF(), 0.25), (x, y, 0.04), (0, 0, a))
    shadow_floor()
    usual_lights(key=260, rim=300)
    lamp((-0.8, -0.2, 1.35), (0, 0, 0.6), 24, 0.2, (1.0, 0.55, 0.22))
    return dict(eye=(0.1, -5.8, 2.3), target=(0.08, 0, 0.60), lens=64, size=(896, 768))


def surfboards():
    def board(x, lean, colours, long=3.1, wide=0.72):
        rows, columns, corners, faces = 60, 16, [], []
        for row in range(rows + 1):
            t = row / rows
            half = 0.5 * wide * (math.sin(math.pi * (0.03 + 0.94 * t ** 0.9)) ** 0.55)
            for column in range(columns * 2):
                a = TAU * column / (columns * 2)
                corners.append((half * math.cos(a), 0.055 * math.sin(a) + 0.20 * (t - 0.4) ** 2 * (t > 0.4), long * t))
        for row in range(rows):
            for column in range(columns * 2):
                a, b = row * columns * 2 + column, row * columns * 2 + (column + 1) % (columns * 2)
                faces.append((a, b, b + columns * 2, a + columns * 2))
        skin = paint("board", colours[0], 0.12, Coat_Weight=0.8)
        ramp(skin, [(0.0, colours[0]), (0.40, colours[0]), (0.42, colours[1]), (0.58, colours[1]), (0.60, colours[2]), (0.72, colours[2]), (0.74, colours[0])], by="height", twist=0.0, low=0, high=long)
        for node in skin.node_tree.nodes:
            if node.type == "VALTORGB":
                node.color_ramp.interpolation = "CONSTANT"
        line = tube([(0, -0.062, 0.05), (0, -0.062, 1.5), (0, 0.02, 3.0)], 0.007, paint("line", (0.15, 0.08, 0.04), 0.4))
        return under([shape("board", corners, faces, skin), line], (x, 0, -0.1), (0.06, lean, 0.0))

    cream = (0.94, 0.90, 0.80)
    board(-0.95, -0.12, (cream, (0.90, 0.26, 0.16), (0.98, 0.66, 0.16)))
    board(0.0, 0.02, ((0.05, 0.46, 0.56), cream, (0.96, 0.72, 0.20)), 3.35)
    board(0.95, 0.13, ((0.98, 0.74, 0.18), (0.06, 0.34, 0.50), cream))
    usual_lights()
    return dict(eye=(0, -9.5, 1.9), target=(0, 0, 1.55), lens=86, size=(768, 896))


def gym():
    iron = bumpy(paint("iron", (0.045, 0.045, 0.05), 0.42, Coat_Weight=0.25), 70, 0.12)
    bell = roughen(ball(0.52, iron, 6), lambda at, out: Vector((at.x, at.y, max(at.z, -0.44))))
    ring = tube([(-0.30, 0, 0.38), (-0.36, 0, 0.72), (-0.22, 0, 0.98), (0.0, 0, 1.04), (0.22, 0, 0.98), (0.36, 0, 0.72), (0.30, 0, 0.38)], 0.085, iron)
    band = lathe([(0.525, -0.10), (0.532, -0.05), (0.532, 0.05), (0.525, 0.10)], paint("band", (0.85, 0.05, 0.04), 0.35))
    under([bell, ring, band], (-0.42, 0.25, 0.45), (0, 0, 0.25))
    chrome = paint("chrome", (0.75, 0.76, 0.78), 0.14, Metallic=1.0)
    rubber = bumpy(paint("rubber", (0.022, 0.022, 0.025), 0.5), 60, 0.1)

    def dumbbell(place, turn):
        parts = [tube([(-0.42, 0, 0), (0, 0, 0), (0.42, 0, 0)], 0.062, bumpy(chrome, 60, 0.2, kind="ShaderNodeTexWave"))]
        for side in (-1, 1):
            head = lathe([(0.0, 0.0), (0.27, 0.0), (0.31, 0.04), (0.31, 0.34), (0.27, 0.38), (0.0, 0.38)], rubber, 6)
            for face in head.data.polygons:
                face.use_smooth = False
            parts.append(put(head, (side * 0.40, 0, 0), (0, side * math.pi / 2, 0)))
            cap = lathe([(0.0, 0.0), (0.15, 0.0), (0.15, 0.015), (0.0, 0.018)], chrome, 48)
            parts.append(put(cap, (side * 0.785, 0, 0), (0, side * math.pi / 2, 0)))
        return under(parts, place, turn)

    dumbbell((0.55, -0.45, 0.27), (0, 0, 0.35))
    dumbbell((0.85, 0.55, 0.27), (0, 0, -0.5))
    shadow_floor()
    lamp((-3.4, -1.2, 3.0), (0, 0, 0.5), 460, 1.6, (1.0, 0.95, 0.9))
    lamp((3.4, 2.4, 2.6), (0, 0, 0.5), 900, 1.4, (1.0, 0.22, 0.12))
    lamp((-2.0, 3.4, 2.2), (0, 0, 0.5), 420, 1.4, (0.5, 0.7, 1.0))
    return dict(eye=(0.1, -6.0, 1.9), target=(0.16, 0, 0.62), lens=66, size=(896, 768), light=0.35)


def summer():
    straw_skin = bumpy(ramp(paint("straw", (0.80, 0.60, 0.32), 0.7), [(0.35, (0.64, 0.44, 0.20)), (0.7, (0.92, 0.76, 0.48))], scale=8), 34, 0.55, kind="ShaderNodeTexWave")
    rows = [(1.18, 0.10), (1.20, 0.07), (1.0, 0.02), (0.75, 0.0), (0.58, 0.04), (0.555, 0.12), (0.53, 0.34), (0.47, 0.50), (0.34, 0.58), (0.0, 0.60)]
    fine = []
    for (r0, z0), (r1, z1) in zip(rows, rows[1:]):
        fine += [(r0 + (r1 - r0) * t / 6, z0 + (z1 - z0) * t / 6) for t in range(6)]
    fine.append(rows[-1])
    hat = lathe(fine, straw_skin, 160)
    roughen(hat, lambda at, out: at + Vector((0, 0, 0.05 * math.sin(2 * math.atan2(at.y, at.x)) * max(0, (math.hypot(at.x, at.y) - 0.55)))))
    hat.modifiers.new("thick", "SOLIDIFY").thickness = 0.02
    band = lathe([(0.572, 0.06), (0.566, 0.13), (0.553, 0.21), (0.545, 0.21)], paint("ribbon", (0.05, 0.10, 0.25), 0.6), 128)
    under([hat, band], (0.18, 0.22, 0.02), (0.10, -0.04, 0.3))
    glasses = load("round_spectacles")
    put(glasses, (-0.55, -1.12, 0.02), (0, 0, 0.35), 0.72)
    skin = bumpy(ramp(paint("star", (0.90, 0.42, 0.20), 0.8), [(0.3, (0.80, 0.30, 0.12)), (0.7, (0.96, 0.60, 0.36))], scale=8), 40, 0.7)
    outline = []
    for step in range(100):
        a = TAU * step / 100
        r = 0.10 + 0.24 * abs(math.cos(2.5 * a)) ** 1.6
        outline.append((r * math.cos(a), r * math.sin(a)))
    put(slab(outline, 0.12, skin, 0.05), (1.22, -0.86, 0.08), (-math.pi / 2 + 0.15, 0, 0.4))
    frangipani((0.42, -1.12, 0.05), (0.1, 0, 0.5), 0.38)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -6.0, 2.9), target=(0.10, -0.15, 0.25), lens=68, size=(896, 640))


def phone():
    rim = paint("rim", (0.30, 0.31, 0.34), 0.2, Metallic=1.0)

    def one(place, turn, colours):
        body = slab(round_outline(0.80, 1.64, 0.13), 0.09, rim, 0.03)
        glow = paint("screen", (0, 0, 0), 0.05, Emission_Strength=1.15)
        ramp(glow, [(0.15, colours[0]), (0.5, colours[1]), (0.85, colours[2])], by="height", scale=1.3, twist=0.9, low=-0.75, high=0.75, slot="Emission Color")
        screen = put(slab(round_outline(0.75, 1.59, 0.105), 0.006, glow, 0.002), (0, -0.0445, 0))
        icons = []
        dice = random.Random(int(place[0] * 10))
        for row in range(5):
            for column in range(4):
                if row > 3 and column > 2:
                    continue
                colour = dice.choice(((0.95, 0.25, 0.22), (0.20, 0.62, 0.95), (0.25, 0.78, 0.35), (0.98, 0.72, 0.12), (0.95, 0.95, 0.96), (0.56, 0.32, 0.90)))
                tile = slab(round_outline(0.118, 0.118, 0.028, 5), 0.006, paint("icon", (0, 0, 0), 0.4, Emission_Color=colour, Emission_Strength=1.1), 0.002)
                icons.append(put(tile, (-0.24 + 0.16 * column, -0.049, 0.42 - 0.19 * row)))
        return under([body, screen, *icons], place, turn)

    one((-0.30, 0.0, 0.95), (-0.10, 0.16, 0.42), ((0.10, 0.05, 0.40), (0.85, 0.15, 0.50), (1.0, 0.55, 0.20)))
    one((0.42, 0.28, 0.88), (-0.06, -0.14, -0.35), ((0.0, 0.20, 0.40), (0.05, 0.60, 0.70), (0.60, 0.90, 0.60)))
    usual_lights()
    return dict(eye=(0, -7.0, 1.3), target=(0.05, 0, 0.92), lens=92, size=(768, 768))


def plants():
    put(load("potted_plant_01"), (0.0, 0.0, 0.0), (0, 0, 0.5), 0.16)
    big = GREEN_LEAF()
    pot = bumpy(ramp(paint("clay", (0.62, 0.27, 0.13), 0.8), [(0.3, (0.52, 0.21, 0.09)), (0.7, (0.72, 0.36, 0.19))], scale=4), 30, 0.12)
    for x, y, s, count in ((-0.95, 0.15, 1.0, 11), (0.95, 0.10, 1.15, 13)):
        lathe([(0.0, 0.0), (0.26 * s, 0.0), (0.36 * s, 0.50 * s), (0.40 * s, 0.50 * s), (0.41 * s, 0.62 * s), (0.36 * s, 0.62 * s), (0.33 * s, 0.54 * s), (0.0, 0.52 * s)], pot, 64).location = (x, y, 0)
        dice = random.Random(int(s * 100))
        for index in range(count):
            a = index * 2.4
            tilt, long = dice.uniform(0.3, 1.05), dice.uniform(0.8, 1.15) * s
            head = Vector((math.sin(tilt) * math.cos(a), math.sin(tilt) * math.sin(a), math.cos(tilt))) * 0.62 * long
            foot = Vector((x, y, 0.52 * s))
            tube([foot, foot + head * 0.55 + Vector((0, 0, 0.08)), foot + head], 0.016 * s, paint("stalk", (0.18, 0.36, 0.07), 0.5))
            put(leaf(0.72 * long, 0.50 * long, big, 0.7, 0.18), foot + head, (0.15, 0.0, a - math.pi / 2))
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -7.6, 2.6), target=(0, 0, 0.88), lens=74, size=(896, 896))


def tea():
    put(load("tea_set_01"), (0, 0, 0), (0, 0, 0), 0.30)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -5.8, 3.0), target=(0, 0, 0.2), lens=74)


def sushi():
    put(load("wooden_cutting_board"), size=(0.66, 0.80, 0.5))
    base = 0.205
    dice = random.Random(12)
    white = soft((0.95, 0.94, 0.90), 0.35, 0.45, (1.0, 0.9, 0.8), 0.03, Coat_Weight=0.2)
    grain = ball(1.0, white, 2)
    grain.location = (0, 0, -50)

    def grains(middle, reach, count, only_top=False):
        for _ in range(count):
            a, u = dice.uniform(0, TAU), dice.uniform(0.2 if only_top else -0.2, 1)
            r = math.sqrt(max(0, 1 - u * u)) if not only_top else math.sqrt(dice.random())
            up = u * reach[2] if not only_top else reach[2]
            again(grain, (middle[0] + r * math.cos(a) * reach[0], middle[1] + r * math.sin(a) * reach[1], middle[2] + up), [dice.uniform(0, TAU) for _ in range(3)], (0.017, 0.017, 0.040))

    def striped(dark, light, scale):
        skin = soft(dark, 0.2, 0.4, (1, 0.4, 0.2), 0.05, Coat_Weight=0.6)
        nodes, links = skin.node_tree.nodes, skin.node_tree.links
        place, wave, colours = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeTexWave"), nodes.new("ShaderNodeValToRGB")
        wave.inputs["Scale"].default_value, wave.inputs["Distortion"].default_value = scale, 2.0
        wave.bands_direction = "DIAGONAL"
        colours.color_ramp.elements[0].color, colours.color_ramp.elements[1].color = (*light, 1), (*dark, 1)
        colours.color_ramp.elements[0].position, colours.color_ramp.elements[1].position = 0.05, 0.30
        links.new(place.outputs["Object"], wave.inputs[0])
        links.new(wave.outputs[0], colours.inputs[0])
        links.new(colours.outputs[0], shader_of(skin).inputs["Base Color"])
        return skin

    salmon, tuna = striped((0.95, 0.30, 0.08), (0.99, 0.72, 0.50), 4.0), striped((0.62, 0.03, 0.04), (0.78, 0.16, 0.14), 3.0)
    egg = bumpy(soft((0.97, 0.74, 0.18), 0.4, 0.4), 14, 0.15)
    nori = bumpy(paint("nori", (0.012, 0.028, 0.014), 0.45, Coat_Weight=0.2), 40, 0.4)

    def nigiri(x, y, turn, topping):
        core = put(ball(1.0, white, 4), (0, 0, 0.13), size=(0.145, 0.29, 0.14))
        parts_before = set(bpy.data.objects)
        grains((0, 0, 0.13), (0.15, 0.30, 0.14), 330)
        rows, columns, corners, faces = 24, 10, [], []
        for row in range(rows + 1):
            v = row / rows * 2 - 1
            for column in range(columns + 1):
                u = column / columns * 2 - 1
                half = 0.175 * (1 - 0.25 * abs(v) ** 3)
                corners.append((u * half, v * 0.37, 0.30 - 0.10 * v * v - 0.055 * u * u - 0.03 * (v > 0.8) + 0.008 * wild(Vector((u, v, x)), 3)))
        for row in range(rows):
            for column in range(columns):
                a = row * (columns + 1) + column
                faces.append((a, a + 1, a + columns + 2, a + columns + 1))
        top = shape("fish", corners, faces, topping)
        thick = top.modifiers.new("thick", "SOLIDIFY")
        thick.thickness = 0.055 if topping is not egg else 0.10
        parts = [core, top, *[it for it in everything_since(parts_before) if it is not top]]
        if topping is egg:
            strip = lathe([(0.205, -0.05), (0.21, 0.0), (0.205, 0.05)], nori, 40)
            parts.append(put(strip, (0, 0, 0.16), (math.pi / 2, 0, 0), (0.92, 0.90, 1)))
        under(parts, (x, y, base), (0, 0, turn))

    for index, topping in enumerate((salmon, tuna, egg, salmon)):
        nigiri(-1.02 + 0.46 * index, 0.24, -0.25, topping)

    def maki(x, y, z, turn=(0, 0, 0), kind=0):
        before = set(bpy.data.objects)
        lathe([(0.0, 0.0), (0.205, 0.0), (0.21, 0.01), (0.21, 0.27), (0.20, 0.275)], nori, 56)
        lathe([(0.20, 0.262), (0.0, 0.266)], white, 40)
        grains((0, 0, 0), (0.185, 0.185, 0.270), 170, True)
        for (dx, dy, wide, colour) in (((0.02, 0.03, 0.085, (0.96, 0.32, 0.09)), (-0.055, -0.035, 0.05, (0.52, 0.70, 0.18)), (0.06, -0.05, 0.042, (0.85, 0.90, 0.62))) if kind == 0 else ((0.0, 0.0, 0.10, (0.66, 0.03, 0.05)),)):
            put(box((wide * 1.7, wide * 1.5, 0.05), soft(colour, 0.25, 0.4, Coat_Weight=0.4), 0.018), (dx, dy, 0.275), (0, 0, dx * 20))
        parts = [it for it in everything_since(before) if it.parent is None]
        under(parts, (x, y, z), turn)

    for index in range(4):
        maki(-0.92 + 0.44 * index, -0.40, base, (0, 0, index), index % 2)
    maki(0.98, -0.34, base + 0.20, (1.25, 0, 0.5), 0)
    green = bumpy(soft((0.42, 0.62, 0.14), 0.7, 0.2), 16, 0.5)
    put(roughen(ball(0.13, green, 4), lambda at, out: at + out * 0.05 * wild(at, 8)), (0.92, 0.42, base + 0.03), size=(1.1, 0.9, 0.8))
    pink = soft((0.95, 0.55, 0.50), 0.25, 0.6, (1, 0.5, 0.4), 0.06, Coat_Weight=0.4)
    for index in range(7):
        put(leaf(0.26, 0.20, pink, 0.9, 0.5), (1.14 + dice.uniform(-0.07, 0.07), 0.28 + dice.uniform(-0.06, 0.06), base + 0.03 + 0.02 * index), (dice.uniform(-0.4, 0.4), dice.uniform(-0.4, 0.4), index * 0.9))
    lacquer = paint("sticks", (0.55, 0.02, 0.02), 0.15, Coat_Weight=0.8)
    for shift in (0.0, 0.09):
        tube([(-1.30, -0.86 - shift, base + 0.05), (0.0, -0.80 - shift, base + 0.05), (1.25, -0.72 - shift, base + 0.06)], 0.026, lacquer)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -5.6, 3.6), target=(0, -0.10, 0.22), lens=64, size=(896, 704))


def pancakes():
    china = paint("china", (0.93, 0.93, 0.92), 0.12, Coat_Weight=0.6)
    lathe([(0.0, 0.0), (0.55, 0.0), (0.62, 0.03), (1.02, 0.12), (1.05, 0.14), (1.02, 0.145), (0.62, 0.06), (0.0, 0.05)], china, 128)
    golden = bumpy(ramp(soft((0.80, 0.42, 0.12), 0.55, 0.25, (1, 0.6, 0.2), 0.05), [(0.30, (0.44, 0.17, 0.035)), (0.55, (0.72, 0.35, 0.08)), (0.75, (0.88, 0.56, 0.20))], scale=3.4, detail=9), 14, 0.15)
    pale = bumpy(soft((0.95, 0.78, 0.46), 0.7, 0.4, (1, 0.7, 0.4), 0.06), 30, 0.3)
    dice = random.Random(4)
    z = 0.06
    for index in range(6):
        radius, thick = 0.60 + dice.uniform(-0.02, 0.025), 0.135
        rows = [(0.0, 0.0), (radius * 0.86, 0.0), (radius * 0.96, 0.02), (radius, thick * 0.5), (radius * 0.96, thick - 0.02), (radius * 0.86, thick), (0.0, thick)]
        fine = []
        for (r0, z0), (r1, z1) in zip(rows, rows[1:]):
            fine += [(r0 + (r1 - r0) * t / 8, z0 + (z1 - z0) * t / 8) for t in range(8)]
        fine.append(rows[-1])
        cake_ = lathe(fine, golden, 128)
        cake_.data.materials.append(pale)
        for face in cake_.data.polygons:
            if abs(face.normal.z) < 0.55:
                face.material_index = 1
        shift = Vector((index * 3.3, 0, 0))
        roughen(cake_, lambda at, out: at + Vector((at.x, at.y, 0)) * 0.05 * wild(at + shift, 1.4) + out * 0.01 * wild(at + shift, 7))
        put(cake_, (dice.uniform(-0.03, 0.03), dice.uniform(-0.03, 0.03), z))
        z += thick * 0.96
    syrup = paint("syrup", (0.30, 0.085, 0.010), 0.05, Transmission_Weight=0.35, IOR=1.45, Coat_Weight=0.8)
    glowing(syrup, 0.12)
    steps, rings, corners, faces = 180, 46, [(0, 0, 0.022)], []
    for ring in range(1, rings + 1):
        for step in range(steps):
            a = TAU * step / steps
            drip = max(0.0, 0.10 + 0.24 * math.sin(a * 4 + 1.2) + 0.20 * math.sin(a * 7 + 0.4) + 0.12 * math.sin(a * 11))
            inside = 0.56 + 0.05 * math.sin(a * 5)
            long = (inside if drip < 0.05 else 0.60) + drip
            s = long * ring / rings
            over = max(0.0, s - 0.575)
            r = min(s, 0.575) + 0.045 * (1 - math.exp(-over * 30)) * (over > 0)
            fat = 0.022 * (1 - (ring / rings) ** 8)
            corners.append(((r + 0.5 * fat * (over > 0)) * math.cos(a), (r + 0.5 * fat * (over > 0)) * math.sin(a), fat * (over == 0) - 0.96 * over))
    faces = [(0, 1 + s, 1 + (s + 1) % steps) for s in range(steps)]
    for ring in range(rings - 1):
        for s in range(steps):
            a, b = 1 + ring * steps + s, 1 + ring * steps + (s + 1) % steps
            faces.append((a, a + steps, b + steps, b))
    thing = put(shape("syrup", corners, faces, syrup), (0, 0, z + 0.004))
    thing.modifiers.new("thick", "SOLIDIFY").thickness = -0.02
    butter = put(box((0.24, 0.24, 0.11), soft((0.99, 0.86, 0.40), 0.3, 0.6, (1, 0.8, 0.3), 0.08, Coat_Weight=0.3), 0.025), (0.12, -0.08, z + 0.075), (0.04, 0.05, 0.6))
    for index, a in enumerate((2.0, 2.7, 3.4)):
        berry = slice_of("strawberry", 0.16, 0.10)
        for corner in berry.data.vertices:
            corner.co.x *= 1.0 - 1.9 * corner.co.y
            corner.co.y *= 1.25
        put(berry, (0.27 * math.cos(a), 0.27 * math.sin(a), z + 0.13), (0.9, 0.0, a - 1.2))
    blue = ramp(paint("blueberry", (0.03, 0.04, 0.14), 0.55, Coat_Weight=0.2), [(0.35, (0.015, 0.02, 0.09)), (0.7, (0.12, 0.16, 0.34))], scale=4)
    for x, y, h in ((-0.06, -0.24, 0.07), (0.05, 0.20, 0.07), (-0.20, -0.12, 0.08), (0.30, 0.14, 0.07), (0.62, -0.62, 0.17), (0.76, -0.50, 0.17), (-0.74, -0.50, 0.17)):
        berry = roughen(ball(0.072, blue, 3), lambda at, out: at - out * (0.02 * max(0, (at.z / 0.072 - 0.86) / 0.14)))
        put(berry, (x, y, (z if h < 0.1 else 0) + h), [dice.uniform(-0.6, 0.6) for _ in range(3)])
    mint((-0.02, 0.06, z + 0.16), 0.5, 0.20)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -5.6, 2.7), target=(0, 0, 0.50), lens=68)


def beer():
    def mug(place, turn, seed):
        before = set(bpy.data.objects)
        outer = lambda z: 0.40 - 0.03 * math.sin(math.pi * z / 1.2)
        thick = clear_glass(edge=0.38)
        lathe([(0.0, 0.0), (0.42, 0.0), (0.43, 0.04), (0.40, 0.10)] + [(outer(z), z) for z in (0.3, 0.6, 0.9, 1.2)] + [(0.385, 1.215), (0.365, 1.20)] + [(outer(z) - 0.035, z) for z in (0.9, 0.6, 0.3, 0.14)] + [(0.0, 0.12)], thick, 64)
        gold = glowing(ramp(soft((0.95, 0.52, 0.05), 0.08, 0.5, (1, 0.6, 0.1), 0.12), [(0.1, (0.80, 0.33, 0.015)), (0.8, (1.0, 0.68, 0.10))], by="height", scale=2, twist=0.2, low=0.1, high=1.1), 0.35)
        lathe([(0.0, 0.125), (0.33, 0.125)] + [(outer(z) - 0.038, z) for z in (0.3, 0.6, 0.9, 1.05)] + [(0.0, 1.05)], gold, 80)
        bubble = ball(1.0, clear_glass(white=0.5), 1)
        bubble.location = (0, 0, -50)
        dice = random.Random(seed)
        for _ in range(170):
            a, z, s = dice.uniform(0, TAU), dice.uniform(0.2, 1.0), dice.uniform(0.005, 0.013)
            again(bubble, ((outer(z) - 0.036) * math.cos(a), (outer(z) - 0.036) * math.sin(a), z), size=(s, s, s))
        foam = bumpy(soft((0.99, 0.97, 0.90), 0.75, 0.6, (1, 0.9, 0.7), 0.06), 34, 0.5, kind="ShaderNodeTexVoronoi")

        def froth(at, out):
            a = math.atan2(at.y, at.x)
            low = at.z < 0
            over = max(0.0, math.sin(a * 3 + seed) * 0.6 + math.sin(a * 5 + 2 * seed) * 0.4)
            flat = Vector((at.x, at.y, 0))
            return at + out * 0.03 * wild(at + Vector((seed, 0, 0)), 5) + flat * 0.06 * over + Vector((0, 0, -0.55 * over * (0.4 if at.z > 0 else 1.0) * (flat.length > 0.34))) * (1 if low else 0.6)

        put(roughen(ball(0.405, foam, 6), froth), (0, 0, 1.19), size=(1, 1, 0.52))
        handle = tube([(0.37, 0, 0.28), (0.62, 0, 0.26), (0.74, 0, 0.50), (0.74, 0, 0.80), (0.60, 0, 1.00), (0.36, 0, 0.98)], 0.062, thick)
        droplets(lambda z: outer(z) + 0.002, 0.15, 1.0, 130, seed)
        under([it for it in everything_since(before) if it.parent is None and it.location.z > -40], place, turn)

    mug((-0.52, 0.0, 0.0), (0, 0.10, 3.3), 1)
    mug((0.52, -0.05, 0.0), (0, 0.0, -0.15), 2)
    nut = ball(1.0, bumpy(paint("nut", (0.66, 0.40, 0.17), 0.5), 10, 0.2), 3)
    nut.location = (0, 0, -50)
    dice = random.Random(2)
    for place in scattered(26, 7, 0.42, 0.10):
        again(nut, (place.x * 1.8, -0.86 + 0.5 * place.y, 0.05), [dice.uniform(0, 3) for _ in range(3)], (0.045, 0.045, 0.072))
    shadow_floor()
    usual_lights()
    lamp((0, 4.0, 1.4), (0, 0, 0.7), 380, 3.0, (1.0, 0.75, 0.45))
    return dict(eye=(0, -7.2, 2.0), target=(0, 0, 0.78), lens=72, size=(896, 768))


def popsicles():
    wood = bumpy(paint("stick", (0.84, 0.64, 0.38), 0.65), 12, 0.15)

    def pop(place, turn, low, high, slices, seed):
        before = set(bpy.data.objects)
        skin = glowing(ramp(soft(low, 0.18, 0.6, (1, 0.6, 0.5), 0.12, Coat_Weight=0.5), [(0.2, low), (0.75, high)], by="height", scale=3, twist=0.3, low=-0.6, high=0.6), 0.10)
        slab(round_outline(0.60, 1.16, 0.07, 16, 0.29), 0.22, skin, 0.075)
        for name, x, z, r in slices:
            put(slice_of(name, r, 0.03), (x, -0.106, z), (math.pi / 2, seed + x * 9, 0))
        put(box((0.13, 0.05, 0.60), wood, 0.022), (0, 0, -0.80))
        under([it for it in everything_since(before) if it.parent is None], place, turn)

    pop((-0.72, 0.05, 1.12), (-0.12, -0.20, 0.0), (0.95, 0.12, 0.22), (1.0, 0.45, 0.42), (("strawberry", -0.10, 0.22, 0.13), ("strawberry", 0.12, -0.02, 0.12), ("strawberry", -0.08, -0.28, 0.12)), 1)
    pop((0.0, -0.10, 1.22), (-0.12, 0.02, 0.0), (1.0, 0.60, 0.05), (1.0, 0.86, 0.30), (("orange", 0.02, 0.18, 0.21), ("orange", -0.03, -0.27, 0.20)), 2)
    pop((0.72, 0.05, 1.12), (-0.12, 0.22, 0.0), (0.20, 0.62, 0.42), (0.68, 0.92, 0.62), (("kiwi", 0.03, 0.20, 0.19), ("kiwi", -0.05, -0.24, 0.18)), 3)
    usual_lights()
    return dict(eye=(0, -7.2, 1.5), target=(0, 0, 0.98), lens=80, size=(896, 832))


def skincare():
    stand = soft((0.96, 0.72, 0.58), 0.7, 0.2)
    lathe([(0.0, 0.0), (0.98, 0.0), (1.0, 0.02), (1.0, 0.20), (0.98, 0.22), (0.0, 0.22)], stand, 160)
    lathe([(0.0, 0.0), (0.50, 0.0), (0.52, 0.02), (0.52, 0.46), (0.50, 0.48), (0.0, 0.48)], stand, 128).location = (0.44, 0.30, 0.0)
    amber = paint("amber", (0.42, 0.13, 0.02), 0.06, Transmission_Weight=0.3, IOR=1.45, Coat_Weight=0.8)
    glowing(amber, 0.10)
    white, gold = paint("cap", (0.95, 0.94, 0.91), 0.25, Coat_Weight=0.3), paint("gold", (0.92, 0.62, 0.28), 0.2, Metallic=1.0)
    label = paint("label", (0.97, 0.94, 0.88), 0.6)
    ink = paint("ink", (0.10, 0.08, 0.07), 0.6)

    def bottle(x, y, z, r, tall):
        lathe([(0.0, 0.0), (r - 0.02, 0.0), (r, 0.03), (r, tall - 0.06), (r * 0.82, tall), (r * 0.42, tall + 0.03), (r * 0.42, tall + 0.10), (0.0, tall + 0.10)], amber, 96).location = (x, y, z)
        lathe([(r + 0.003, tall * 0.18), (r + 0.004, tall * 0.70)], label, 96).location = (x, y, z)
        for index, high in enumerate((0.56, 0.48, 0.40, 0.34)):
            lathe([(r + 0.006, tall * high), (r + 0.006, tall * high + (0.030 if index == 0 else 0.010))], ink, 96).location = (x, y, z)
        lathe([(r * 0.50, tall + 0.06), (r * 0.50, tall + 0.20), (r * 0.2, tall + 0.21), (r * 0.16, tall + 0.36), (0.0, tall + 0.36)], gold, 64).location = (x, y, z)
        put(box((r * 1.35, 0.10, 0.06), gold, 0.025), (x - r * 0.45, y, z + tall + 0.38))

    bottle(-0.42, 0.05, 0.22, 0.24, 0.92)
    lathe([(0.0, 0.0), (0.27, 0.0), (0.28, 0.03), (0.28, 0.24), (0.0, 0.24)], paint("jar", (0.97, 0.90, 0.84), 0.12, Coat_Weight=0.8), 96).location = (0.20, -0.52, 0.22)
    cream = soft((0.99, 0.96, 0.92), 0.25, 0.6, (1, 0.9, 0.8), 0.08)
    put(roughen(ball(0.255, cream, 5), lambda at, out: at + Vector((0, 0, 0.09 * math.sin(6 * math.hypot(at.x, at.y) * 4 + 2 * math.atan2(at.y, at.x))))), (0.20, -0.52, 0.47), size=(1, 1, 0.30))
    put(lathe([(0.0, 0.0), (0.285, 0.0), (0.29, 0.02), (0.29, 0.10), (0.27, 0.12), (0.0, 0.12)], gold, 96), (0.62, -0.62, 0.36), (1.15, 0.0, 0.5))
    lathe([(0.0, 0.0), (0.13, 0.0), (0.14, 0.02), (0.14, 0.20), (0.0, 0.20)], gold, 64).location = (0.50, 0.30, 0.48)
    tube_ = put(roughen(lathe([(0.15, 0.0)] + [(0.15 + 0.05 * t, 0.9 * t) for t in [s / 14 for s in range(15)]], paint("tube", (0.98, 0.62, 0.45), 0.3, Coat_Weight=0.5), 64), lambda at, out: Vector((at.x * (1 + 0.25 * at.z), at.y * max(0.05, 1 - 1.05 * at.z), at.z))), (0.50, 0.30, 0.68))
    lathe([(0.0, 0.0), (0.01, 0.0)], gold, 12)
    put(citrus("orange", 0.27, 0.06), (-0.70, -0.52, 0.47), (1.25, 0, -0.35))
    frangipani((-0.05, -0.88, 0.27), (0.35, 0, 0.4), 0.30)
    for x, y, z, a, s in ((-0.95, 0.35, 0.22, 0.9, 1.15), (-0.82, 0.55, 0.22, 0.3, 1.3), (0.98, 0.45, 0.2, -0.8, 1.2)):
        put(leaf(s, 0.42, GREEN_LEAF(), 0.3), (x, y, z), (0.95, 0, a))
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -6.6, 2.1), target=(0, 0, 0.72), lens=70, size=(768, 832))


def disco():
    rows, columns, corners, faces = 26, 52, [], []
    for row in range(rows):
        for column in range(columns):
            tiles = []
            for dr, dc in ((0.06, 0.06), (0.06, 0.94), (0.94, 0.94), (0.94, 0.06)):
                b, a = math.pi * (row + dr) / rows - math.pi / 2, TAU * (column + dc) / columns
                tiles.append((math.cos(b) * math.cos(a), math.cos(b) * math.sin(a), math.sin(b)))
            start = len(corners)
            corners += tiles
            faces.append((start, start + 1, start + 2, start + 3))
    mirror = paint("mirror", (0.96, 0.96, 0.98), 0.04, Metallic=1.0)
    thing = shape("disco", corners, faces, mirror, smooth=False)
    dice = random.Random(3)
    for face in thing.data.polygons:
        tilt = Vector([dice.gauss(0, 0.012) for _ in range(3)])
        for index in face.vertices:
            thing.data.vertices[index].co += tilt * thing.data.vertices[index].co.dot(tilt) * 30
    ball(0.985, paint("grout", (0.05, 0.05, 0.06), 0.6), 5)
    lathe([(0.0, 0.98), (0.12, 0.98), (0.12, 1.08), (0.03, 1.10), (0.03, 1.2), (0.0, 1.2)], paint("chrome", (0.8, 0.8, 0.82), 0.15, Metallic=1.0), 32)
    lamp((-3.5, -2.5, 2.0), (0, 0, 0), 900, 1.2, (1.0, 0.15, 0.55))
    lamp((3.5, -2.0, 1.0), (0, 0, 0), 900, 1.2, (0.15, 0.45, 1.0))
    lamp((0.5, -3.0, 4.0), (0, 0, 0), 700, 0.8, (1.0, 0.85, 0.6))
    lamp((0.0, -2.0, -4.0), (0, 0, 0), 500, 1.5, (0.7, 0.1, 1.0))
    return dict(eye=(0, -8, 0.6), target=(0, 0, 0.08), lens=112, light=1.3, party=True)


def microphone():
    chrome, body = paint("chrome", (0.85, 0.80, 0.68), 0.12, Metallic=1.0), paint("body", (0.02, 0.02, 0.024), 0.35, Coat_Weight=0.3)
    grille = lathe([(0.36 * math.cos(b), 0.39 * math.sin(b)) for b in [-math.pi / 2 + math.pi * s / 34 for s in range(35)]], paint("steel", (0.80, 0.80, 0.84), 0.18, Metallic=1.0), 64)
    wires = grille.modifiers.new("wires", "WIREFRAME")
    wires.thickness = 0.016
    head = under([grille, put(ball(0.335, paint("inside", (0.03, 0.03, 0.035), 0.8), 4), size=(1, 1, 1.08))], (0, 0, 1.95), (0.0, 0.0, 0.0))
    ring = lathe([(0.355, 1.93), (0.385, 1.94), (0.385, 2.0), (0.355, 2.01)], chrome, 96)
    neck = lathe([(0.0, 1.55), (0.24, 1.55), (0.28, 1.66), (0.30, 1.72), (0.26, 1.74)], chrome, 96)
    grip = lathe([(0.0, 0.0), (0.13, 0.0), (0.145, 0.03), (0.20, 1.1), (0.23, 1.5), (0.235, 1.56), (0.0, 1.56)], body, 96)
    switch = put(box((0.07, 0.04, 0.16), chrome, 0.015), (0, -0.205, 1.12))
    under([head, ring, neck, grip, switch], (-0.55, 0, 0.2), (0.0, 0.48, 0.0))
    lamp((-3.4, -2.6, 3.0), (0, 0, 1), 520, 1.4, (1.0, 0.85, 0.65))
    lamp((3.4, 1.8, 2.0), (0, 0, 1), 900, 1.2, (1.0, 0.20, 0.45))
    lamp((-2.4, 3.0, 1.2), (0, 0, 1), 700, 1.2, (0.25, 0.45, 1.0))
    return dict(eye=(0, -8, 1.6), target=(0.05, 0, 1.28), lens=88, light=0.6, party=True)


def wine():
    put(load("wine_bottles_01", "bordeaux"), (-0.42, 0.10, 0.0), (0, 0, 0), 0.62)
    before = set(bpy.data.objects)
    lathe([(0.0, 0.0), (0.32, 0.0), (0.325, 0.012), (0.05, 0.05), (0.03, 0.12), (0.028, 0.70), (0.07, 0.78), (0.26, 0.98), (0.335, 1.22), (0.30, 1.58), (0.27, 1.72), (0.262, 1.72), (0.292, 1.57), (0.327, 1.22), (0.25, 0.985), (0.06, 0.79), (0.0, 0.775)], clear_glass(edge=0.33), 96)
    red = glowing(paint("red", (0.22, 0.004, 0.018), 0.05, Coat_Weight=0.8), 0.30)
    lathe([(0.0, 0.780), (0.058, 0.794), (0.248, 0.988), (0.324, 1.21), (0.0, 1.215)], red, 96)
    under([it for it in everything_since(before) if it.parent is None], (0.42, -0.25, 0), size=0.92)
    cheese_ = bumpy(soft((0.98, 0.78, 0.32), 0.5, 0.5, (1, 0.7, 0.2), 0.08), 5, 0.3, kind="ShaderNodeTexVoronoi")
    wedge = shape("wedge", [(0, 0, 0), (0.75, -0.25, 0), (0.75, 0.25, 0), (0, 0, 0.32), (0.75, -0.25, 0.32), (0.75, 0.25, 0.32)], [(0, 2, 1), (3, 4, 5), (0, 1, 4, 3), (1, 2, 5, 4), (2, 0, 3, 5)], cheese_, smooth=False)
    put(wedge, (-0.55, -0.80, 0.0), (0, 0, 0.35), 0.8)
    grape = ball(0.085, soft((0.20, 0.02, 0.10), 0.25, 0.5, (0.8, 0.2, 0.5), 0.05, Coat_Weight=0.3), 4)
    grape.location = (0, 0, -50)
    dice = random.Random(6)
    for index in range(26):
        a, r = dice.uniform(0, TAU), 0.26 * math.sqrt(dice.random())
        again(grape, (0.92 + r * math.cos(a), -0.72 + 0.7 * r * math.sin(a), 0.08 + max(0, 0.22 - r) * dice.uniform(0.2, 1.2)))
    shadow_floor()
    usual_lights()
    lamp((0, 4.0, 1.4), (0, 0, 0.7), 260, 3.0, (1.0, 0.75, 0.45))
    return dict(eye=(0, -7.4, 2.2), target=(0.05, 0, 0.92), lens=74, size=(768, 896))


def camera():
    put(load("Camera_01"), (0, 0, 0), (0, 0, 0.35), 1.0)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -6.2, 2.4), target=(0, -0.1, 0.38), lens=72, size=(896, 768))


def noodles():
    put(load("tea_set_01", "plate_large_circular_03"), (0, 0, 0), size=0.92)
    skin = soft((0.86, 0.50, 0.14), 0.22, 0.35, (1, 0.6, 0.2), 0.03, Coat_Weight=0.45)
    ramp(skin, [(0.3, (0.62, 0.28, 0.06)), (0.7, (0.93, 0.62, 0.22))], scale=5)
    dice = random.Random(3)
    for index in range(150):
        cx, cy = dice.gauss(0, 0.20), dice.gauss(0, 0.20)
        r, start = dice.uniform(0.14, 0.44), dice.uniform(0, TAU)
        points = []
        for step in range(12):
            a = start + step * 0.44
            x, y = cx + r * math.cos(a), cy + r * math.sin(a)
            far = math.hypot(x, y)
            if far > 0.80:
                x, y = x * 0.80 / far, y * 0.80 / far
            high = 0.36 * max(0, 1 - (min(far, 0.84) / 0.84) ** 2)
            points.append((x, y, 0.12 + high * dice.uniform(0.35, 1.0)))
        tube(points, 0.026, skin)
    white = soft((0.97, 0.96, 0.92), 0.3, 0.5, (1, 0.9, 0.8), 0.05, Coat_Weight=0.3)
    ramp(white, [(0.30, (0.80, 0.52, 0.22)), (0.38, (0.96, 0.93, 0.85)), (0.7, (0.98, 0.97, 0.94))], scale=2.6)
    egg = lathe([(0.0, 0.03), (0.15, 0.035), (0.28, 0.02), (0.36, 0.0), (0.38, -0.02)], white, 96)
    roughen(egg, lambda at, out: at + Vector((at.x, at.y, 0)) * 0.28 * wild(at, 2.4) + Vector((0, 0, 0.05 * wild(at, 4) - 0.35 * max(0, math.hypot(at.x, at.y) - 0.2) ** 2)))
    egg.modifiers.new("thick", "SOLIDIFY").thickness = 0.02
    put(egg, (0.05, -0.05, 0.50), (0.10, 0.03, 0))
    put(ball(0.145, soft((1.0, 0.52, 0.02), 0.12, 0.5, (1, 0.5, 0.1), 0.06, Coat_Weight=0.7), 4), (0.03, -0.06, 0.535), size=(1, 1, 0.62))
    for index in range(4):
        put(slice_of("cucumber", 0.17, 0.045), (0.62 - 0.02 * index, 0.18 + 0.10 * index, 0.20 + 0.04 * index), (0.5, 0.35, 0.4))
    for index in range(3):
        put(slice_of("tomato", 0.16, 0.045), (-0.62 + 0.05 * index, 0.22 + 0.10 * index, 0.22 + 0.04 * index), (0.5, -0.35, 0.2))
    chili((-0.55, -0.45, 0.25), (0.1, 0, -0.9), 0.42)
    onion = soft((0.30, 0.55, 0.12), 0.3, 0.4, (0.5, 1, 0.3), 0.03)
    for place in scattered(30, 6, 0.62, 0.10):
        r = dice.uniform(0.024, 0.04)
        z = 0.16 + 0.36 * max(0, 1 - (place.length / 0.84) ** 2)
        tube([(place.x + r * math.cos(t), place.y + r * math.sin(t), z) for t in [TAU * s / 8 for s in range(8)]], 0.010, onion, closed=True)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -5.0, 3.9), target=(0, 0, 0.22), lens=104)


def barber():
    chrome = paint("chrome", (0.85, 0.85, 0.87), 0.10, Metallic=1.0)
    striped = paint("stripes", (1, 1, 1), 0.25, Coat_Weight=1.0)
    nodes, links = striped.node_tree.nodes, striped.node_tree.links
    place, turn, split, sum_, many, part, colours = (nodes.new(it) for it in ("ShaderNodeTexCoord", "ShaderNodeTexGradient", "ShaderNodeSeparateXYZ", "ShaderNodeMath", "ShaderNodeMath", "ShaderNodeMath", "ShaderNodeValToRGB"))
    turn.gradient_type = "RADIAL"
    sum_.operation, many.operation, part.operation = "MULTIPLY_ADD", "MULTIPLY", "FRACT"
    sum_.inputs[1].default_value, many.inputs[1].default_value = 0.75, 2.0
    stops = colours.color_ramp.elements
    colours.color_ramp.interpolation = "CONSTANT"
    while len(stops) < 4:
        stops.new(0.5)
    for stop, (at, colour) in zip(stops, ((0.0, (0.85, 0.02, 0.03)), (0.25, (0.98, 0.97, 0.94)), (0.5, (0.02, 0.10, 0.45)), (0.75, (0.98, 0.97, 0.94)))):
        stop.position, stop.color = at, (*colour, 1)
    for one, other in ((place.outputs["Object"], turn.inputs[0]), (place.outputs["Object"], split.inputs[0]), (split.outputs["Z"], sum_.inputs[0]), (turn.outputs[0], sum_.inputs[2]), (sum_.outputs[0], many.inputs[0]), (many.outputs[0], part.inputs[0]), (part.outputs[0], colours.inputs[0]), (colours.outputs[0], shader_of(striped).inputs["Base Color"])):
        links.new(one, other)
    glowing(striped, 0.25)
    parts = [lathe([(0.27, 0.0), (0.27, 1.6)], striped, 96)]
    for z, flip in ((0.0, -1), (1.6, 1)):
        rows = [(0.0, 0.0), (0.33, 0.0), (0.35, 0.04), (0.35, 0.16), (0.30, 0.20), (0.24, 0.32), (0.12, 0.40), (0.0, 0.42)]
        cap = lathe(rows, chrome, 96)
        parts.append(put(cap, (0, 0, z), (0 if flip > 0 else math.pi, 0, 0)))
    parts.append(put(ball(0.13, chrome, 5), (0, 0, 2.10)))
    under(parts, (0, 0, 0.5), (0, 0.0, 0))
    usual_lights()
    return dict(eye=(0, -8, 1.9), target=(0, 0, 1.35), lens=86, size=(512, 896))


def pool():
    red, white = paint("red", (0.92, 0.08, 0.10), 0.18, Coat_Weight=0.8), paint("white", (0.97, 0.96, 0.93), 0.18, Coat_Weight=0.8)
    corners, faces, marks = [], [], []
    steps, sides = 96, 40
    for step in range(steps):
        a = TAU * step / steps
        for side in range(sides):
            b = TAU * side / sides
            r = 0.72 + (0.29 + 0.006 * math.cos(24 * a)) * math.cos(b)
            corners.append((r * math.cos(a), r * math.sin(a), 0.29 * math.sin(b)))
    for step in range(steps):
        for side in range(sides):
            i, j = (step + 1) % steps, (side + 1) % sides
            faces.append((step * sides + side, i * sides + side, i * sides + j, step * sides + j))
            marks.append(step * 8 // steps % 2)
    ring = shape("ring", corners, faces, red)
    ring.data.materials.append(white)
    for face, mark in zip(ring.data.polygons, marks):
        face.material_index = mark
    put(ring, (-0.28, 0.35, 1.0), (1.30, 0.0, 0.2))
    beach = ball(0.55, None, 5)
    for colour in ((0.95, 0.10, 0.12), (0.98, 0.96, 0.92), (0.98, 0.76, 0.05), (0.98, 0.96, 0.92), (0.05, 0.45, 0.85), (0.98, 0.96, 0.92)):
        beach.data.materials.append(paint("panel", colour, 0.2, Coat_Weight=0.8))
    for face in beach.data.polygons:
        a = math.atan2(face.center.y, face.center.x) / TAU % 1
        face.material_index = 1 if face.center.z > 0.51 else int(a * 6) % 6
    put(beach, (0.80, -0.35, 0.55), (0.5, 0.45, 0.3))
    glasses = load("round_spectacles")
    put(glasses, (-0.55, -0.75, 0.02), (0, 0, 0.3), 0.5)
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -6.8, 2.0), target=(0.10, 0, 0.88), lens=70, size=(896, 832))


def toast():
    put(load("tea_set_01", "plate_large_square_01"), (0, 0, 0), (0, 0, 0.0), 0.86)
    crumb = bumpy(ramp(soft((0.86, 0.62, 0.34), 0.8, 0.3), [(0.3, (0.55, 0.28, 0.10)), (0.65, (0.90, 0.68, 0.40))], scale=5), 26, 0.6, kind="ShaderNodeTexVoronoi")
    crust = ramp(soft((0.45, 0.20, 0.06), 0.7, 0.15), [(0.3, (0.26, 0.10, 0.03)), (0.7, (0.55, 0.28, 0.10))], scale=4)
    green = bumpy(ramp(soft((0.52, 0.66, 0.16), 0.35, 0.4, (0.6, 1, 0.3), 0.05, Coat_Weight=0.4), [(0.3, (0.36, 0.52, 0.08)), (0.7, (0.72, 0.80, 0.34))], scale=5), 12, 0.6)

    def bread_slice(place, turn, seed):
        before = set(bpy.data.objects)
        steps, corners = 72, []
        outline = []
        for step in range(steps):
            a = TAU * step / steps
            r = 0.52 * (1 + 0.10 * math.cos(2 * a) + 0.05 * math.cos(3 * a + 1))
            outline.append((r * math.cos(a) * 1.15, r * math.sin(a) * 0.86))
        rows = ((0.0, 0.0), (0.97, 0.0), (1.0, 0.03), (1.0, 0.17), (0.97, 0.20), (0.0, 0.20))
        for scale, z in rows:
            corners += [(x * scale, y * scale, z) for x, y in outline]
        faces, marks = [], []
        for row in range(len(rows) - 1):
            for step in range(steps):
                a, b = row * steps + step, row * steps + (step + 1) % steps
                faces.append((a, b, b + steps, a + steps))
                marks.append(0 if row in (0, 4) else 1)
        bread = shape("bread", corners, faces, crumb)
        bread.data.materials.append(crust)
        for face, mark in zip(bread.data.polygons, marks):
            face.material_index = mark
        mash = ball(1.0, green, 6)
        shift = Vector((seed, seed, 0))
        put(roughen(mash, lambda at, out: at + out * (0.10 * wild(at + shift, 4) + 0.10 * wild(at + shift, 1.5))), (0, 0, 0.20), size=(0.54, 0.40, 0.12))
        egg = put(roughen(ball(0.25, soft((0.98, 0.97, 0.94), 0.25, 0.6, (1, 0.9, 0.8), 0.06, Coat_Weight=0.4), 5), lambda at, out: at + out * 0.05 * wild(at + shift, 4)), (-0.10, 0.02, 0.37), size=(1.0, 0.9, 0.62))
        yolk = soft((1.0, 0.50, 0.02), 0.08, 0.4, (1, 0.5, 0.1), 0.06, Coat_Weight=0.8)
        put(roughen(ball(0.12, yolk, 4), lambda at, out: at + out * 0.02 * wild(at, 9)), (-0.10, -0.03, 0.475), size=(1, 1, 0.55))
        tube([(-0.08, -0.08, 0.50), (-0.02, -0.20, 0.42), (0.02, -0.30, 0.34), (0.03, -0.38, 0.26)], 0.035, yolk)
        for x, y in ((0.30, 0.10), (0.36, -0.10), (0.24, -0.22)):
            put(slice_of("tomato", 0.115, 0.05), (x, y, 0.35), (0.35, 0.25, x * 9))
        strew(ball(1.0, paint("pepper", (0.05, 0.03, 0.02), 0.7), 1), 110, seed, (-0.45, 0.45), (-0.32, 0.32), (0.005, 0.010), 0.22)
        strew(ball(1.0, paint("flake", (0.75, 0.06, 0.02), 0.4), 1), 60, seed + 9, (-0.45, 0.45), (-0.32, 0.32), (0.006, 0.012), 0.22)
        return under([it for it in everything_since(before) if it.parent is None and it.location.z > -40], place, turn)

    first = bread_slice((40, 40, 0), (0, 0, 0.35), 2)
    bread_slice((0.36, -0.30, 0.14), (0.06, 0, 0.25), 5)
    first.location = (-0.30, 0.22, 0.10)
    mint((0.82, 0.55, 0.16), 0.3, 0.34)
    put(citrus("lime", 0.20, 0.06), (-0.78, -0.52, 0.27), (1.2, 0, 0.3))
    shadow_floor()
    usual_lights()
    return dict(eye=(0, -5.2, 3.9), target=(0, 0, 0.20), lens=80)


def foil(colour, rough=0.12):
    return paint("foil", colour, rough, Metallic=1.0, Coat_Weight=0.5)


def balloon(text, colour, font="Poppins-ExtraBold", spacing=1.02):
    thing = letters(text, foil(colour), font, 1.6, 0.05, 0.15, spacing)
    bpy.context.view_layer.update()
    wide, tall = thing.dimensions.x, thing.dimensions.y
    thing.location.z = 0.0
    usual_lights()
    lamp((0, -5, 1.0), (0, 0, 0.6), 200, 4.0)
    lamp((0, -2.5, 5.0), (0, 0, 0.6), 420, 4.0)
    lamp((-5, -3, 0.5), (0, 0, 0.6), 300, 3.0)
    lamp((5, -3, 0.5), (0, 0, 0.6), 300, 3.0)
    return dict(eye=(0, -9.0, 1.0), target=(0, 0, 0.5 * tall), lens=36 * 9.0 / (wide * 1.12), size=(1024, int(1024 * (tall * 1.3) / (wide * 1.12)) // 2 * 2), light=1.3)


def fifty():
    return balloon("50%", (1.0, 0.66, 0.22))


def sale():
    return balloon("SALE", (0.95, 0.06, 0.10))


def from_above(build, reach, middle=(0, 0)):
    """The same dish seen from right above, `reach` to each side of its middle,
    for round signs."""
    how = build()
    for thing in list(bpy.data.objects):
        if thing.name.startswith("floor"):
            bpy.data.objects.remove(thing, do_unlink=True)
    how.pop("size", None)
    return {**how, "eye": (middle[0], middle[1] - 0.02, 16.0), "target": (*middle, 0.0), "lens": 36 * 16.0 / (2 * reach), "size": (640, 640), "stop": 40.0}


def smoothie_top():
    return from_above(smoothie, 0.80)


def nasi_top():
    return from_above(nasi_campur, 1.45)


def bakso_top():
    return from_above(bakso, 0.96)


def latte_top():
    return from_above(latte, 0.84)


def pizza_top():
    global LIFTED
    LIFTED = False
    how = from_above(pizza, 1.47)
    LIFTED = True
    return how


def donut_top():
    party = [(0.95, 0.15, 0.30), (0.98, 0.80, 0.10), (0.15, 0.55, 0.90), (0.98, 0.98, 0.95), (0.20, 0.75, 0.35)]
    donut((0, 0, 0), (0, 0, 0), (0.94, 0.26, 0.44), 7, party)
    usual_lights()
    return dict(eye=(0, -0.02, 16.0), target=(0, 0, 0), lens=36 * 16.0 / 1.40, size=(640, 640), stop=40.0)


def egg_top():
    iron = bumpy(paint("pan", (0.03, 0.03, 0.033), 0.42, Coat_Weight=0.2), 60, 0.10)
    lathe([(0.0, 0.0), (0.72, 0.0), (0.80, 0.06), (0.90, 0.24), (0.93, 0.24), (0.95, 0.20)], iron, 160)
    white = soft((0.97, 0.96, 0.92), 0.25, 0.5, (1, 0.9, 0.8), 0.05, Coat_Weight=0.4)
    for x, y, seed in ((-0.24, 0.12, 0), (0.28, -0.16, 5)):
        egg = lathe([(0.0, 0.05), (0.15, 0.05), (0.28, 0.035), (0.40, 0.015), (0.44, 0.0)], white, 128)
        roughen(egg, lambda at, out: at + Vector((at.x, at.y, 0)) * 0.34 * wild(at + Vector((seed, 0, 0)), 2.2))
        put(egg, (x, y, 0.02))
        put(ball(0.17, soft((1.0, 0.50, 0.01), 0.10, 0.5, (1, 0.5, 0.1), 0.06, Coat_Weight=0.8), 5), (x + 0.02, y, 0.06), size=(1, 1, 0.6))
    strew(ball(1.0, paint("pepper", (0.05, 0.03, 0.02), 0.7), 1), 160, 3, (-0.7, 0.7), (-0.6, 0.6), (0.005, 0.011), 0.03)
    for x, y, a in ((-0.38, -0.48, 0.5), (0.46, 0.44, 2.4)):
        put(leaf(0.24, 0.16, GREEN_LEAF(), 0.4), (x, y, 0.05), (0, 0, a))
    usual_lights()
    return dict(eye=(0, -0.02, 16.0), target=(0, 0, 0), lens=36 * 16.0 / 1.94, size=(640, 640), stop=40.0)


def sushi_top():
    rice = soft((0.95, 0.94, 0.90), 0.35, 0.45, (1.0, 0.9, 0.8), 0.03, Coat_Weight=0.2)
    nori = bumpy(paint("nori", (0.012, 0.028, 0.014), 0.45, Coat_Weight=0.2), 40, 0.4)
    lathe([(0.0, 0.0), (0.98, 0.0), (0.98, 0.5), (0.92, 0.52), (0.90, 0.45)], nori, 160)
    lathe([(0.92, 0.44), (0.0, 0.44)], rice, 96)
    grain = ball(1.0, rice, 3)
    grain.location = (0, 0, -50)
    dice = random.Random(2)
    for _ in range(1500):
        a, r = dice.uniform(0, TAU), 0.90 * math.sqrt(dice.random())
        again(grain, (r * math.cos(a), r * math.sin(a), 0.46 + 0.05 * dice.random()), [dice.uniform(0, TAU) for _ in range(3)], (0.036, 0.036, 0.085))
    for x, y, wide, tall, turn, colour in ((-0.02, 0.17, 0.56, 0.36, 0.2, (0.96, 0.32, 0.09)), (-0.24, -0.20, 0.34, 0.34, 0.7, (0.52, 0.70, 0.18)), (0.23, -0.21, 0.36, 0.34, -0.2, (0.62, 0.03, 0.04))):
        put(box((wide, tall, 0.4), soft(colour, 0.22, 0.4, Coat_Weight=0.5), 0.07), (x, y, 0.40), (0, 0, turn))
    usual_lights()
    return dict(eye=(0, -0.02, 16.0), target=(0, 0, 0), lens=36 * 16.0 / 1.99, size=(640, 640), stop=40.0)


SHOTS = [smoothie, burger, iced_coffee, matcha, boba, gelato, cocktails, coconut, nasi_campur, satay, donuts, pizza, fried_chicken, bakso, noodles, sushi, pancakes, toast, latte, fruit, juices, beer, wine, popsicles, cake, croissants, spa, skincare, surfboards, pool, gym, summer, camera, phone, plants, disco, microphone, barber, fifty, sale, smoothie_top, nasi_top, bakso_top, latte_top, pizza_top, donut_top, egg_top, sushi_top]


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    out, words = Path(words[0]), words[1:]
    draft = "small" in words
    wanted = [it for it in words if it != "small"]
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    open_studio()
    for shot in SHOTS:
        if wanted and shot.__name__ not in wanted:
            continue
        clear()
        try:
            how = shot()
            light_up(how.pop("light", 0.75), 0.6, party=how.pop("party", False))
            size = how.pop("size", (768, 768))
            samples = 96
            if draft:
                size, samples = tuple(int(it * 0.42) // 2 * 2 for it in size), 20
            shoot(out / f"{shot.__name__}.png", size=size, samples=samples, **how)
            print("PHOTOGRAPHED", shot.__name__, flush=True)
        except Exception as problem:
            import traceback
            traceback.print_exc()
            print("FAILED", shot.__name__, problem, flush=True)


main()
