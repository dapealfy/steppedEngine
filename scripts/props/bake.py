"""Turns one model into a prop for the game, made by hand, free or by Tripo. make.py runs it inside of Blender:

    blender -b --factory-startup --python-exit-code 1 -P scripts/props/bake.py -- NAME MODEL.glb RECIPE OUT

RECIPE is what recipes/NAME.json says about it. It writes OUT/NAME.prop, a file of blocks as
crates/assets/src/pack.rs reads them, and prints one line `index: {...}` for NAME.json.

The fine model has up to two million triangles. What the game draws is made of a few thousand, in four
versions for different distances. A model made by hand has a second file beside it, MODEL.low.glb: that is the
finest version, just as it is, and the others are made of it. Each has a layout and pictures of its own, which are painted from the
fine model: its colour, how rough it is, how much of a metal it is, and which way it faces, in the axes
of the prop. So even the plainest version is lit as if every scratch were still there.

In here z is up and the front looks along -y, as everywhere in Blender. What it writes has y up and the
front along +z, as everywhere in the game.
"""

import json
import math
import os
import struct
import sys
import time

import bmesh
import bpy
import numpy as np
from mathutils import Matrix
from mathutils.bvhtree import BVHTree

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import aged  # noqa: E402
import boxes  # noqa: E402
import layout  # noqa: E402

START = b"terrain pack 1\n"
# How many triangles the coarser versions have, as shares of the finest, and how many pixels
# their pictures have along each side.
SHARES = (1.0, 0.28, 0.07, 0.02)
SIDES = (1, 4, 8, 16)
# How far the surface of a version may be off before a cast is worth a try, as a share of its size.
ENOUGH = (1.0, 0.004, 0.012, 0.03)
BEGAN = time.time()


def tell(what):
    print(f"  {time.time() - BEGAN:5.1f} s  {what}", flush=True)


def numbers(items, name, width, kind=np.float32):
    held = np.empty(len(items) * width, kind)
    items.foreach_get(name, held)
    return held.reshape(-1, width) if width > 1 else held


# ---------------------------------------------------------------- the fine model


def read(path):
    """The model as one object."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    things = [it for it in bpy.data.objects if it.type == "MESH" and it not in before]
    bpy.ops.object.select_all(action="DESELECT")
    for it in things:
        it.select_set(True)
    bpy.context.view_layer.objects.active = things[0]
    if len(things) > 1:
        bpy.ops.object.join()
    thing = bpy.context.view_layer.objects.active
    thing.data.transform(thing.matrix_world)
    thing.parent = None
    thing.matrix_world = Matrix()
    return thing


def without(thing, names):
    """Takes away what is made of these materials. An importer may have put a number behind their names."""
    mesh = thing.data
    gone = {index for index, it in enumerate(mesh.materials) if it and it.name.split(".")[0] in names}
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.delete(bm, geom=[it for it in bm.faces if it.material_index in gone], context="FACES")
    bm.to_mesh(mesh)
    bm.free()


def wiped(name, area, source, turned=None):
    """Covers an area of a picture with another one of the same picture, softly at its edges. Rows count from above,
    in pixels of a picture that has 1024 of them."""
    image = next(it for it in bpy.data.images if it.name.startswith(name))
    wide, high = image.size
    held = np.empty(wide * high * 4, np.float32)
    image.pixels.foreach_get(held)
    pixels = held.reshape(high, wide, 4)[::-1].copy()
    left, top, right, bottom = (round(it * wide / 1024) for it in area)
    x, y = (round(it * wide / 1024) for it in source)
    patch = pixels[y : y + bottom - top, x : x + right - left].copy()
    if turned:
        patch = patch[::-1, ::-1]
    edge = lambda count: np.clip(np.minimum(np.arange(count), np.arange(count)[::-1]) / 4 + 0.2, 0, 1)
    share = np.minimum(edge(bottom - top)[:, None], edge(right - left)[None])[..., None]
    pixels[top:bottom, left:right] += share * (patch - pixels[top:bottom, left:right])
    image.pixels.foreach_set(pixels[::-1].ravel())
    # Cycles reads what is packed, and else the file.
    image.pack()


def placed(thing, recipe):
    """Turns it upright and to the front, and gives it its real size."""
    if recipe.get("made") == "by hand":
        return
    mesh = thing.data
    turn = Matrix.Rotation(math.radians(recipe.get("turn", 0)), 4, "Z")
    for axis, degrees in recipe.get("tilt", []):
        turn = turn @ Matrix.Rotation(math.radians(degrees), 4, axis.upper())
    mesh.transform(turn)
    at = numbers(mesh.vertices, "co", 3)
    low, high = at.min(0), at.max(0)
    axis, metres = next((axis, recipe[key]) for axis, key in enumerate(("wide", "long", "high")) if key in recipe)
    scale = metres / (high[axis] - low[axis])
    middle = (low + high) / 2
    at = (at - [middle[0], middle[1], low[2]]) * scale
    for axis, start, end, more in recipe.get("stretch", []):
        # What lies between two places gets longer, what lies beyond them moves out, and the middle stays.
        column = "xyz".index(axis)
        share = lambda it: np.clip((it - start) / (end - start), 0, 1)
        at[:, column] += (share(at[:, column]) - share(0.0)) * more
    mesh.vertices.foreach_set("co", at.astype(np.float32).ravel())
    mesh.update()


def grounded(things, below, stays):
    """Puts the middle of its foot into the origin, or what is so high above its foot: the water a boat floats in.
    All things move like the first one. What `stays` already has the origin that it needs."""
    at = numbers(things[0].data.vertices, "co", 3)
    if stays:
        return at
    low, high = at.min(0), at.max(0)
    shift = np.array([(low[0] + high[0]) / 2, (low[1] + high[1]) / 2, low[2] + below], np.float32)
    for thing in things:
        moved = numbers(thing.data.vertices, "co", 3) - shift
        thing.data.vertices.foreach_set("co", moved.ravel())
        thing.data.update()
    tell(f"its foot was at {shift.round(4)}")
    return at - shift


def cut(thing, blocks):
    """Takes away whatever has its middle in one of these boxes: a strap that would hang in the air."""
    mesh = thing.data
    at = numbers(mesh.vertices, "co", 3)
    corners = numbers(mesh.loops, "vertex_index", 1, np.int32).reshape(-1, 3)
    middle = at[corners].mean(1)
    gone = np.zeros(len(corners), bool)
    for low, high in blocks:
        gone |= ((middle > low) & (middle < high)).all(1)
    mesh.polygons.foreach_set("select", gone)
    mesh.vertices.foreach_set("select", np.zeros(len(at), bool))
    mesh.edges.foreach_set("select", np.zeros(len(mesh.edges), bool))
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_mode(type="FACE")
    bpy.ops.mesh.delete(type="FACE")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.delete_loose()
    bpy.ops.object.mode_set(mode="OBJECT")
    tell(f"cut {gone.sum()} triangles away")


# ---------------------------------------------------------------- plainer versions


def object_of(name, at, faces):
    mesh = bpy.data.meshes.new(name)
    mesh.vertices.add(len(at))
    mesh.vertices.foreach_set("co", np.asarray(at, np.float32).ravel())
    mesh.loops.add(len(faces) * 3)
    mesh.loops.foreach_set("vertex_index", np.asarray(faces, np.int32).ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(0, len(faces) * 3, 3, np.int32))
    mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
    mesh.update(calc_edges=True)
    mesh.validate()
    thing = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(thing)
    return thing


def arrays(thing):
    mesh = thing.data
    mesh.calc_loop_triangles()
    return numbers(mesh.vertices, "co", 3), numbers(mesh.loop_triangles, "vertices", 3, np.int32)


def welded(at, faces, apart):
    """Corners that lie at the same place become one, and what is left without a surface goes."""
    place = np.round((at - at.min(0)) / apart).astype(np.int64)
    span = place.max(0) + 1
    _, first, own = np.unique((place[:, 0] * span[1] + place[:, 1]) * span[2] + place[:, 2], return_index=True, return_inverse=True)
    faces = own.reshape(-1)[faces]
    faces = faces[(faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 2] != faces[:, 0])]
    return at[first], faces


def pieces(faces, count):
    """A number for each corner that all that hang together share."""
    label = np.arange(count)
    edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    while True:
        lower = np.minimum(label[edges[:, 0]], label[edges[:, 1]])
        new = label.copy()
        np.minimum.at(new, edges[:, 0], lower)
        np.minimum.at(new, edges[:, 1], lower)
        new = new[new]
        if (new == label).all():
            return label
        label = new


def without_crumbs(at, faces, least):
    """Leaves out loose pieces that are smaller than so many metres."""
    label = pieces(faces, len(at))
    low, high = np.full((len(at), 3), np.inf), np.full((len(at), 3), -np.inf)
    np.minimum.at(low, label, at)
    np.maximum.at(high, label, at)
    large = np.linalg.norm(np.maximum(high - low, 0), axis=1) >= least
    return faces[large[label[faces[:, 0]]]]


def fewer(thing, wanted):
    """The same object with about so many triangles."""
    now = len(thing.data.polygons)
    if now <= wanted:
        return
    modifier = thing.modifiers.new("fewer", "DECIMATE")
    modifier.ratio = wanted / now
    modifier.use_collapse_triangulate = True
    bpy.ops.object.select_all(action="DESELECT")
    thing.select_set(True)
    bpy.context.view_layer.objects.active = thing
    bpy.ops.object.modifier_apply(modifier=modifier.name)


def open_sky(thing, metres, samples):
    """How much of what is around it every corner sees, without itself being in the way, from 0 to 1."""
    scene = bpy.context.scene
    scene.world.light_settings.distance = metres
    scene.cycles.samples = samples
    scene.render.bake.use_selected_to_active = False
    mesh = thing.data
    for it in list(mesh.color_attributes):
        mesh.color_attributes.remove(it)
    held = mesh.color_attributes.new("open", "FLOAT_COLOR", "POINT")
    mesh.color_attributes.active_color = held
    bpy.ops.object.select_all(action="DESELECT")
    thing.select_set(True)
    bpy.context.view_layer.objects.active = thing
    for it in bpy.data.objects:
        it.hide_render = it != thing
    bpy.ops.object.bake(type="AO", target="VERTEX_COLORS")
    for it in bpy.data.objects:
        it.hide_render = False
    return numbers(mesh.color_attributes["open"].data, "color", 4)[:, 0]


def without_insides(thing, metres):
    """Takes away what nobody can see from outside: walls behind walls."""
    sees = open_sky(thing, metres, 24)
    at, faces = arrays(thing)
    hidden = (sees[faces] < 0.004).all(1)
    if hidden.sum() < 0.01 * len(faces):
        return thing
    left = object_of(thing.name, at, faces[~hidden])
    tell(f"nobody sees {hidden.sum()} of {len(faces)} triangles")
    bpy.data.objects.remove(thing)
    bpy.ops.object.select_all(action="DESELECT")
    left.select_set(True)
    bpy.context.view_layer.objects.active = left
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.mesh.delete_loose()
    bpy.ops.object.mode_set(mode="OBJECT")
    return left


def cast(shape, grain, name):
    """The same shape without all holes, gaps and handles that are smaller than a grain."""
    thing = object_of(name, *shape)
    bpy.ops.object.select_all(action="DESELECT")
    thing.select_set(True)
    bpy.context.view_layer.objects.active = thing
    modifier = thing.modifiers.new("cast", "REMESH")
    modifier.mode, modifier.voxel_size = "VOXEL", grain
    bpy.ops.object.modifier_apply(modifier=modifier.name)
    shape = arrays(thing)
    bpy.data.objects.remove(thing)
    return object_of(name, *shape)


class Likeness:
    """Tells how far a version is off from what one sees of the model."""

    def __init__(self, shape):
        self.dice = np.random.default_rng(2)
        self.points, self.tree = scattered(*shape, 4000, self.dice).tolist(), tree_of(shape)

    def off(self, thing):
        """Both ways, so that neither what is missing nor what is too much gets lost, and nearly all of it."""
        shape = arrays(thing)
        own = scattered(*shape, 1500, self.dice).tolist()
        away = lambda tree, points: np.quantile([tree.find_nearest(it)[3] for it in points], 0.97)
        return float(max(away(tree_of(shape), self.points), away(self.tree, own)))


def tree_of(shape):
    at, faces = shape
    return BVHTree.FromPolygons(at.tolist(), faces.tolist(), all_triangles=True)


def plainer(last, closed, like, index, goal, size, grain):
    """The next version, made of the one before, how far it is off, and the grain of its cast."""
    at, faces = arrays(last)
    name = f"version {index}"
    best = object_of(name, at, without_crumbs(at, faces, (0.0, 0.02, 0.06, 0.15)[index] * size))
    fewer(best, goal)
    off, used = like.off(best), None
    worth = lambda thing, off: off * max(len(thing.data.polygons) / goal, 1) ** 0.5
    # Small holes and handles can't get any simpler, and use up the triangles. A cast has none, but it loses
    # what is thin.
    while grain < size / 20 and (len(best.data.polygons) > 1.3 * goal or off > ENOUGH[index] * size):
        other = cast(closed, grain, name)
        fewer(other, goal)
        found = like.off(other) if len(other.data.polygons) else math.inf
        better = worth(other, found) < worth(best, off)
        if better:
            best, other, off, used = other, best, found, grain
            tell(f"version {index} is a cast with grains of {1000 * grain:.0f} mm")
        bpy.data.objects.remove(other)
        if used and not better:
            # From here on it only gets worse.
            break
        grain *= 1.7
    return best, off, used


def versions(fine, at, recipe, size):
    """Four of them, the finest first, and how far each of them is off."""
    shares, least = recipe.get("shares", SHARES), recipe.get("least", 200)
    corners = numbers(fine.data.loops, "vertex_index", 1, np.int32).reshape(-1, 3)
    at, faces = welded(at, corners, 1e-5 * size)
    first = object_of("version 0", at, faces)
    wanted = recipe.get("triangles", 12000)
    fewer(first, 4 * wanted)
    at, faces = arrays(first)
    closed = at, without_crumbs(at, faces, 0.004 * size)
    bpy.data.objects.remove(first)
    tell(f"made simpler, with {len(closed[1])} triangles")
    first = without_insides(object_of("version 0", *closed), 0.5 * size)
    like = Likeness(arrays(first))
    fewer(first, wanted)
    made, offs, grain = [first], [like.off(first)], size / 256
    for index, share in enumerate(shares[1:], 1):
        thing, off, used = plainer(made[-1], closed, like, index, max(int(wanted * share), least), size, grain)
        grain = used or grain
        made.append(thing)
        offs.append(off)
    tell("versions with " + ", ".join(str(len(it.data.polygons)) for it in made) + " triangles")
    tell("off by " + ", ".join(f"{1000 * it:.1f}" for it in offs) + " mm")
    return made, offs


def scattered(at, faces, count, dice):
    """Points spread evenly over a surface."""
    a, b, c = (at[faces[:, it]] for it in range(3))
    area = np.linalg.norm(np.cross(b - a, c - a), axis=1)
    chosen = dice.choice(len(faces), count, p=area / area.sum())
    u, v = dice.random((2, count, 1))
    over = u + v > 1
    u, v = np.where(over, 1 - u, u), np.where(over, 1 - v, v)
    return a[chosen] + u * (b - a)[chosen] + v * (c - a)[chosen]


# ---------------------------------------------------------------- pictures


def laid_out(thing, side, sees, floats):
    """Gives a version a layout for a picture with so many pixels along each side, if it fits. Dark corners and
    what is below the water get fewer of them."""
    at, faces = arrays(thing)
    little = sees[faces].max(1) < 0.12
    if floats:
        little |= at[faces][:, :, 2].max(1) < 0
    places = layout.laid_out(at, faces, side, np.where(little, 0.4, 1.0))
    if places is None:
        return False
    uv = np.zeros((len(thing.data.loops), 2), np.float32)
    uv[numbers(thing.data.loop_triangles, "loops", 3, np.int32).ravel()] = places.reshape(-1, 2)
    thing.data.uv_layers.new(name="own").uv.foreach_set("vector", uv.ravel())
    return True


def painter(fine):
    """A material on the fine model that shines with whatever is asked for."""
    old = fine.data.materials[0]
    nodes = old.node_tree.nodes
    shader = next(it for it in nodes if it.type == "BSDF_PRINCIPLED")
    links = old.node_tree.links
    glow = nodes.new("ShaderNodeEmission")
    out = next(it for it in nodes if it.type == "OUTPUT_MATERIAL")
    both = nodes.new("ShaderNodeCombineColor")
    for name, slot in (("Roughness", 0), ("Metallic", 1)):
        entry = shader.inputs[name]
        if entry.is_linked:
            links.new(entry.links[0].from_socket, both.inputs[slot])
        else:
            both.inputs[slot].default_value = entry.default_value
    colour = shader.inputs["Base Color"]
    # Where a point is, as shares of a box around everything, and how much of what is around it is open.
    low, size = box_of(fine)
    where = nodes.new("ShaderNodeVectorMath")
    where.operation = "MULTIPLY_ADD"
    links.new(nodes.new("ShaderNodeNewGeometry").outputs["Position"], where.inputs[0])
    where.inputs[1].default_value = 1 / size
    where.inputs[2].default_value = -low / size
    hollow = nodes.new("ShaderNodeAmbientOcclusion")
    hollow.samples = 16
    hollow.inputs["Distance"].default_value = 0.07 * float(size.max())

    def show(what):
        if what == "normal":
            links.new(shader.outputs[0], out.inputs[0])
            return
        links.new(glow.outputs[0], out.inputs[0])
        if what == "place":
            links.new(where.outputs[0], glow.inputs[0])
        elif what == "hollow":
            links.new(hollow.outputs["AO"], glow.inputs[0])
        elif what == "colour" and colour.is_linked:
            links.new(colour.links[0].from_socket, glow.inputs[0])
        elif what == "colour":
            glow.inputs[0].default_value = colour.default_value
        else:
            links.new(both.outputs[0], glow.inputs[0])

    return show


def box_of(thing):
    """The low corner of a box around it, and how large that is."""
    at = numbers(thing.data.vertices, "co", 3)
    return at.min(0), np.maximum(at.max(0) - at.min(0), 1e-3)


def part_of(thing):
    """A copy of a version with a material of its own, and the node of that which takes a picture."""
    copy = thing.copy()
    copy.data = thing.data.copy()
    bpy.context.collection.objects.link(copy)
    material = bpy.data.materials.new("picture")
    node = material.node_tree.nodes.new("ShaderNodeTexImage")
    material.node_tree.nodes.active = node
    copy.data.materials.clear()
    copy.data.materials.append(material)
    return copy, node


def painted(fine, made, away, sides, samples, ages):
    """Paints the pictures of all versions at once: for each of them colour, surface and normal, as rows
    of numbers from 0 to 1 that begin at the bottom. For what `ages` also where every point is, in metres and in the
    axes of the game, and how open it is there."""
    # One object with everything, whose parts paint into pictures of their own.
    copies, nodes = zip(*map(part_of, made))
    # Rays begin a little above the surface, further away where a version is off by more.
    away = np.concatenate([np.full(len(it.data.vertices), far) for it, far in zip(made, away)])
    bpy.ops.object.select_all(action="DESELECT")
    for it in copies:
        it.select_set(True)
    bpy.context.view_layer.objects.active = copies[0]
    bpy.ops.object.join()
    whole = bpy.context.view_layer.objects.active
    cage = whole.copy()
    cage.data = whole.data.copy()
    bpy.context.collection.objects.link(cage)
    at = numbers(whole.data.vertices, "co", 3)
    normals = numbers(whole.data.vertex_normals, "vector", 3)
    cage.data.vertices.foreach_set("co", (at + normals * away[:, None]).astype(np.float32).ravel())
    cage.data.update()
    cage.hide_render = True
    for it in made:
        it.hide_render = True

    scene = bpy.context.scene
    bake = scene.render.bake
    bake.use_selected_to_active = True
    bake.use_cage = True
    bake.cage_object = cage
    bake.max_ray_distance = 0.0
    bake.margin = 8
    bake.margin_type = "EXTEND"
    bake.normal_space = "OBJECT"
    # The game's x, y and z.
    bake.normal_r, bake.normal_g, bake.normal_b = "POS_X", "POS_Z", "NEG_Y"
    scene.cycles.samples = samples
    show = painter(fine)
    results = {}
    more = (("place", "EMIT"), ("hollow", "EMIT")) if ages else ()
    for what, kind in (("colour", "EMIT"), ("surface", "EMIT"), ("normal", "NORMAL"), *more):
        show(what)
        images = []
        for index, (node, side) in enumerate(zip(nodes, sides)):
            image = bpy.data.images.new(f"{what} {index}", side, side, alpha=False, float_buffer=True)
            image.colorspace_settings.name = "Non-Color"
            node.image = image
            images.append(image)
        bpy.ops.object.select_all(action="DESELECT")
        fine.select_set(True)
        whole.select_set(True)
        bpy.context.view_layer.objects.active = whole
        bpy.ops.object.bake(type=kind)
        results[what] = [numbers_of(it) for it in images]
        for it in images:
            bpy.data.images.remove(it)
        tell(f"painted {what}")
    if ages:
        low, size = box_of(fine)
        results["place"] = [(it * size + low)[:, :, [0, 2, 1]] * [1, 1, -1] for it in results["place"]]
    bpy.data.objects.remove(whole)
    bpy.data.objects.remove(cage)
    for it in made:
        it.hide_render = False
    return results


def numbers_of(image):
    wide, high = image.size
    held = np.empty(wide * high * 4, np.float32)
    image.pixels.foreach_get(held)
    return held.reshape(high, wide, 4)[:, :, :3]


# ---------------------------------------------------------------- the file


def encoded(pixels, kind, quality=92):
    """Bytes of a picture file, from rows of bytes that begin at the bottom."""
    high, wide = pixels.shape[:2]
    grey = pixels.ndim == 2
    image = bpy.data.images.new("encoded", wide, high, alpha=False)
    # The bytes are written down as they are.
    image.colorspace_settings.name = "Non-Color"
    full = np.ones((high, wide, 4), np.float32)
    full[:, :, :3] = (pixels[:, :, None] if grey else pixels) / 255.0
    image.pixels.foreach_set(full.ravel())
    path = os.path.join(bpy.app.tempdir, "encoded")
    image.filepath_raw, image.file_format = path, kind
    settings = bpy.context.scene.render.image_settings
    settings.file_format, settings.quality = kind, quality
    settings.color_mode = "BW" if grey else "RGB"
    image.save_render(path, scene=bpy.context.scene)
    bpy.data.images.remove(image)
    with open(path, "rb") as file:
        return file.read()


def srgb(light):
    light = np.clip(light, 0, 1)
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * light ** (1 / 2.4) - 0.055)


def dyed(colour, old, new):
    """Everything of the hue that `old` has gets that of `new`, as light or as dark as it was against that."""
    hue = lambda it: np.arctan2(math.sqrt(3) * (it[..., 1] - it[..., 2]), 2 * it[..., 0] - it[..., 1] - it[..., 2])
    old, new = (np.where(it <= 0.04045, it / 12.92, ((it + 0.055) / 1.055) ** 2.4) for it in (old, new))
    away = np.abs((hue(colour) - hue(old) + math.pi) % (2 * math.pi) - math.pi)
    full = 1 - colour.min(-1) / np.maximum(colour.max(-1), 1e-4)
    share = (np.clip(1.6 - away / 0.3, 0, 1) * np.clip((full - 0.35) / 0.25, 0, 1))[..., None]
    light = np.array([0.2126, 0.7152, 0.0722], np.float32)
    return colour * (1 - share) + share * new * (colour @ light / (old @ light))[..., None]


def filled(picture, painted):
    """Everything between the pieces gets the colour of what lies next to it. Or else their edges would go
    dark from afar, where a pixel covers more than one."""
    if painted.all() or len(picture) == 1:
        return picture
    together = lambda it: it[0::2, 0::2] + it[1::2, 0::2] + it[0::2, 1::2] + it[1::2, 1::2]
    some = together(painted.astype(np.float32))
    smaller = filled(together(picture * painted[..., None]) / np.maximum(some, 1)[..., None], some > 0)
    return np.where(painted[..., None], picture, smaller.repeat(2, 0).repeat(2, 1))


def finished(results, index, recipe):
    """The pictures of a version as bytes: the colour, and one below the other the three parts of the normal,
    how rough it is, and how much of a metal."""
    # Nothing faces nowhere, so that is where nothing was painted.
    painted = results["normal"][index].sum(-1) > 0.3
    colour, surface, normal = (filled(results[it][index], painted) for it in ("colour", "surface", "normal"))
    if "colour" in recipe:
        # A colour of our own instead of Tripo's, from dark to bright.
        grey = colour @ np.array([0.2126, 0.7152, 0.0722], np.float32)
        middle = max(float(np.median(grey)), 1e-3)
        target = np.array(recipe["colour"], np.float32)
        colour = target * np.clip(grey / middle, 0.35, 1.5)[:, :, None]
    if "stone" in recipe:
        place, hollow = (filled(results[it][index], painted) for it in ("place", "hollow"))
        faces = normal * 2 - 1
        faces /= np.maximum(np.linalg.norm(faces, axis=-1, keepdims=True), 1e-3)
        colour = aged.stone(colour, place.astype(np.float32), faces, hollow[:, :, 0], recipe["stone"])
        surface = np.stack([0.86 + 0.1 * surface[:, :, 0], np.zeros_like(painted, np.float32)], -1)
    if "dye" in recipe:
        colour = dyed(colour, *(np.array(it, np.float32) / 255 for it in recipe["dye"]))
    colour = srgb(colour * recipe.get("bright", 1.0))
    rough, metal = surface[:, :, 0], surface[:, :, 1]
    low, high = recipe.get("rough", [0.0, 1.0])
    rough = low + (high - low) * rough
    if "metal" in recipe:
        metal = np.full_like(metal, recipe["metal"])
    byte = lambda it: (np.clip(it, 0, 1) * 255 + 0.5).astype(np.uint8)
    planes = np.concatenate([metal, rough, normal[:, :, 2], normal[:, :, 1], normal[:, :, 0]], 0)
    return byte(colour), byte(planes)


def mesh_of(thing, sees):
    """Corners and triangles for the game. Corners are split where the layout is."""
    mesh = thing.data
    mesh.calc_loop_triangles()
    loops = numbers(mesh.loop_triangles, "loops", 3, np.int32).ravel()
    corners = numbers(mesh.loops, "vertex_index", 1, np.int32)[loops]
    at = numbers(mesh.vertices, "co", 3)[corners]
    faces = numbers(mesh.vertex_normals, "vector", 3)[corners]
    uv = numbers(mesh.uv_layers["own"].uv, "vector", 2)[loops]
    turned = lambda it: np.stack([it[:, 0], it[:, 2], -it[:, 1]], 1)
    row = np.concatenate([turned(at), turned(faces), np.stack([uv[:, 0], 1 - uv[:, 1]], 1), sees[corners][:, None]], 1).astype("<f4")
    rows, own = np.unique(row, axis=0, return_inverse=True)
    return rows, own.reshape(-1).astype("<u4")


def beside_each_other(order):
    """Where each of the goods on a board stands, how it is turned, and which row it is in, counted from the front.
    `order` has how many there are side by side, behind each other and on top of each other, how far it is from one to
    the next in these three ways, how far each may be off its place and how many degrees it may be turned, and which
    of them somebody has taken away already."""
    across, deep, up = order["count"]
    wide, long, high = order["apart"]
    dice = np.random.default_rng(order.get("seed", 5)).uniform(-1, 1, (up, deep, across, 3))
    gone = {tuple(it) for it in order.get("gone", [])}
    for level, back, one in np.ndindex(up, deep, across):
        if (one, back, level) in gone:
            continue
        aside, along, turn = dice[level, back, one] * [order.get("loose", 0.002), order.get("loose", 0.002), math.radians(order.get("turn", 2.0))]
        place = [(one - (across - 1) / 2) * wide + aside, level * high, ((deep - 1) / 2 - back) * long + along]
        yield np.array(place), turn, back


def in_rows(rows, indices, order, version):
    """The same thing as often as `order` says. All of them share one picture. The further back one stands, the less
    light it gets, and from afar only the first two rows are there, and in the end only the first."""
    all_rows, all_indices = [], []
    for place, turn, back in beside_each_other(order):
        if back > (9, 9, 1, 0)[version]:
            continue
        cos, sin = math.cos(turn), math.sin(turn)
        spin = np.array([[cos, 0, -sin], [0, 1, 0], [sin, 0, cos]])
        copy = rows.astype(np.float64).copy()
        copy[:, :3] = copy[:, :3] @ spin + place
        copy[:, 3:6] = copy[:, 3:6] @ spin
        copy[:, 8] *= (1.0, 0.62, 0.42, 0.32)[min(back, 3)]
        all_indices.append(indices + sum(map(len, all_rows)))
        all_rows.append(copy)
    return np.concatenate(all_rows).astype("<f4"), np.concatenate(all_indices).astype("<u4")


def texel(rows, indices, side):
    """How many metres a pixel of its picture covers."""
    a, b, c = (rows[indices[it::3]] for it in range(3))
    real = np.linalg.norm(np.cross((b - a)[:, :3], (c - a)[:, :3]), axis=1).sum()
    (u, v), (s, t) = (b - a)[:, 6:8].T, (c - a)[:, 6:8].T
    return math.sqrt(real / max(np.abs(u * t - v * s).sum(), 1e-9)) / side


def write(path, about, blocks):
    """As `PackWriter` does it."""
    with open(path + ".part", "wb") as file:
        file.write(START)
        at, places = len(START), []
        for it in blocks:
            file.write(it)
            places.append([at, len(it)])
            at += len(it)
        index = json.dumps({"about": about, "blocks": places}).encode()
        file.write(index + struct.pack("<Q", len(index)))
    os.replace(path + ".part", path)


def lid(at, height, wide):
    """What closes an open boat so that no sea is drawn inside of it: the outline of its hull so high above
    the water, as pairs of places from its stern to its bow. Outriggers further out do not count."""
    near = (np.abs(at[:, 2] - height) < 0.03) & (np.abs(at[:, 0]) < wide)
    hull = at[near]
    steps = np.linspace(hull[:, 1].min(), hull[:, 1].max(), 33)
    pairs = []
    for from_, to in zip(steps, steps[1:]):
        some = hull[(hull[:, 1] >= from_) & (hull[:, 1] <= to)]
        if len(some) > 1:
            pairs.append([float(some[:, 0].min()) + 0.02, float(some[:, 0].max()) - 0.02, float(-(from_ + to) / 2)])
    return {"height": height, "pairs": pairs[::-1]}


def main():
    name, path, recipe, out = sys.argv[sys.argv.index("--") + 1 :][:4]
    recipe = json.loads(recipe)
    print(name, flush=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    fine = read(path)
    own = read(path[:-4] + ".low.glb") if recipe.get("made") == "by hand" else None
    if "without" in recipe:
        without(fine, recipe["without"])
    for it in recipe.get("wipe", []):
        wiped(*it)
    placed(fine, recipe)
    if "cut" in recipe:
        cut(fine, recipe["cut"])
    at = grounded([it for it in (fine, own) if it], recipe.get("water", recipe.get("sink", 0.0)), "stays" in recipe)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.view_settings.view_transform = "Standard"
    scene.world = bpy.data.worlds.new("empty")
    low, high = at.min(0), at.max(0)
    size = float(np.linalg.norm(high - low))
    tell(f"{len(fine.data.polygons)} triangles, {(high - low).round(3)} m wide, long and high")

    dice = np.random.default_rng(1)
    corners = numbers(fine.data.loops, "vertex_index", 1, np.int32).reshape(-1, 3)
    points = scattered(at, corners, 300000, dice)
    if own:
        made, offs = versions(own, numbers(own.data.vertices, "co", 3), recipe, size)
        bpy.data.objects.remove(own)
    else:
        made, offs = versions(fine, at, recipe, size)
    light = [np.clip(open_sky(it, 0.5 * size, 48), 0, 1) for it in made]
    tell("seen how dark it is where")
    sides = [max(recipe.get("side", 1024) // it, 64) for it in SIDES]
    for index, (thing, sees) in enumerate(zip(made, light)):
        while not laid_out(thing, sides[index], sees, "water" in recipe):
            sides[index] *= 2
    tell("laid out")
    away = [max(2.5 * off, 0.0015 * size, recipe.get("beside", 0.0)) for off in offs]
    results = painted(fine, made, away, sides, 4, "stone" in recipe)

    blocks, levels = [], []
    for index, (thing, off, side, sees) in enumerate(zip(made, offs, sides, light)):
        rows, indices = mesh_of(thing, sees)
        colour, planes = finished(results, index, recipe)
        level = {"off": round(off, 5), "texel": round(texel(rows, indices, side), 5)}
        if "rows" in recipe:
            rows, indices = in_rows(rows, indices, recipe["rows"], index)
        level = {"triangles": len(indices) // 3, **level}
        levels.append({**level, "side": side, "first": len(blocks)})
        blocks += [rows.tobytes(), indices.tobytes(), encoded(colour, "JPEG", 92), encoded(planes, "JPEG", 88)]
    game = lambda it: [round(float(v), 3) for v in (it[0], it[2], -it[1])]
    a, b = game(low), game(high)
    if "rows" in recipe:
        places = np.array([it[0] for it in beside_each_other(recipe["rows"])])
        a, b = ([round(float(v), 3) for v in it] for it in (np.minimum(a, b) + places.min(0), np.maximum(a, b) + places.max(0)))
    index = {
        "low": [min(p, q) for p, q in zip(a, b)],
        "high": [max(p, q) for p, q in zip(a, b)],
        "firm": recipe.get("solid") or boxes.around(np.stack([points[:, 0], points[:, 2], -points[:, 1]], 1), recipe.get("boxes", 3)),
    }
    if "water" in recipe:
        index["floats"] = True
    if "lid" in recipe:
        index["lid"] = lid(at, *recipe["lid"])
    tell("a pixel covers " + ", ".join(f"{1000 * it['texel']:.1f}" for it in levels) + " mm")
    os.makedirs(out, exist_ok=True)
    write(os.path.join(out, f"{name}.prop"), {**index, "levels": levels}, blocks)
    tell(f"wrote {name}.prop with {sum(len(it) for it in blocks) / 1e6:.1f} MB")
    print("index: " + json.dumps(index), flush=True)


main()
