"""Draws the things that are on the wheel in the game, assets/wheel/NAME.png:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python-exit-code 1 \\
        -P scripts/props/wheel.py -- assets/wheel [NAME...]

Without names it draws all of them. Each is seen straight from one side, without any perspective, and `ink.py` makes a
comic of that: flat tones with dark ink around them. The fish, the parcel and the weapons are the models of the game,
which `scripts/props/make.py build NAME` has left in assets/downloads/props. His fist, his hair and his shirt come from
himself. Everything else is built in here.
"""

import json
import math
import os
import struct
import sys
import tempfile

import bpy
import numpy as np
import OpenImageIO as oiio
from mathutils import Matrix, Quaternion, Vector

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.join(HERE, "models")]
from ink import FINE, drawn  # noqa: E402
from longgun import bent  # noqa: E402
from shape import Model, smooth, through  # noqa: E402

ROOT = os.path.join(HERE, "../..")
MODELS = os.path.join(ROOT, "assets/downloads/props")
PEOPLE = os.path.join(ROOT, "assets/people")
# How large a picture is at most, and how much of that is left free around a thing for its ink.
WIDE, HIGH = 448, 252
RIM = 14
SAMPLES = 24

BLACK = (62, 66, 92), 0.55, 0.0


# ------------------------------------------------------------------------------------------------ building


def rod():
    """A fishing rod, much thicker and shorter than a real one, or nobody would see it: with its reel, its rings, the
    line and a float."""
    model = Model({"foam": ((58, 58, 62), 0.9, 0.0), "cork": ((206, 160, 108), 0.8, 0.0), "black": BLACK, "steel": ((190, 194, 200), 0.25, 0.0), "blank": ((40, 96, 116), 0.28, 0.0),
                   "line": ((226, 236, 226), 0.4, 0.0), "red": ((214, 40, 30), 0.35, 0.0), "white": ((240, 238, 230), 0.4, 0.0)})
    # It bends down at its end, as if something had bitten.
    spine = lambda at: np.array([0.0, -at, 0.0]) + np.array([0, 0.05, -0.085]) * max(at - 0.20, 0) ** 2 / 0.10
    bar = lambda low, high, thick, paint, steps=6: model.pipe([spine(it) for it in np.linspace(low, high, steps)], np.linspace(*thick, steps), paint, around=20)
    bar(0.0, 0.010, (0.0115, 0.0130), "black", 3)
    bar(0.010, 0.110, (0.0118, 0.0105), "cork")
    bar(0.110, 0.180, (0.0095, 0.0095), "black")
    bar(0.180, 0.245, (0.0112, 0.0080), "cork")
    bar(0.245, 0.590, (0.0078, 0.0036), "blank", 24)
    rings = [(0.262, 0.0150), (0.350, 0.0115), (0.440, 0.0088), (0.520, 0.0068), (0.588, 0.0050)]
    eyes = []
    for at, size in rings:
        on, way = spine(at), spine(at + 0.005) - spine(at - 0.005)
        way /= np.linalg.norm(way)
        below = np.cross([1.0, 0, 0], way)
        below = below if below[2] < 0 else -below
        middle = on + below * (0.0055 + size)
        eyes.append(middle)
        model.pipe([middle + size * (math.cos(a) * np.array([1.0, 0, 0]) + math.sin(a) * below) for a in np.linspace(0, 2 * math.pi, 28, endpoint=False)], 0.0019, "steel", closed=True)
        bar(at - 0.006, at + 0.006, (0.0090 - 0.0120 * (at - 0.262), 0.0088 - 0.0120 * (at - 0.262)), "steel", 3)
    # The reel, with the line on its spool.
    at = np.array([0, -0.145, -0.047])
    model.pipe([(0, -0.145, -0.008), (0, -0.143, -0.026), tuple(at)], (0.0075, 0.0050, 0.0080), "black")
    along = (0, -1, 0)
    model.turned([(-0.036, 0.0), (-0.034, 0.012), (-0.022, 0.0215), (0.008, 0.0235), (0.018, 0.0215), (0.018, 0.0)], "black", at, along, 36)
    model.turned([(0.018, 0.0), (0.018, 0.0275), (0.022, 0.0280), (0.022, 0.0205)], "steel", at, along, 36)
    model.turned([(0.022, 0.0205), (0.042, 0.0205)], "line", at, along, 36)
    model.turned([(0.042, 0.0205), (0.042, 0.0255), (0.048, 0.0245), (0.053, 0.0140), (0.055, 0.0)], "steel", at, along, 36)
    model.pipe([(0, at[1], at[2]), (-0.036, at[1], at[2])], 0.0050, "black")
    model.pipe([(-0.036, at[1] - 0.004, at[2] - 0.004), (-0.036, at[1] + 0.020, at[2] - 0.030)], (0.0052, 0.0040), "steel")
    model.pipe([(-0.034, at[1] + 0.020, at[2] - 0.030), (-0.058, at[1] + 0.020, at[2] - 0.030), (-0.064, at[1] + 0.020, at[2] - 0.030)], (0.0065, 0.0095, 0.0040), "black", around=16)
    # The line runs from there through the rings, and hangs down from the last one.
    model.pipe([at + [0, -0.035, 0.022], *eyes, eyes[-1] + [0, -0.004, -0.030], eyes[-1] + [0, -0.004, -0.115]], 0.0013, "line", around=6)
    foot = eyes[-1] + [0, -0.004, -0.155]
    model.turned([(-0.022, 0.0), (-0.021, 0.006), (-0.012, 0.0165), (0.0, 0.0195)], "white", foot, (0, 0, 1), 32)
    model.turned([(0.0, 0.0195), (0.012, 0.0165), (0.021, 0.006), (0.024, 0.0030), (0.044, 0.0024), (0.045, 0.0)], "red", foot, (0, 0, 1), 32)
    model.pipe(bent([foot + [0, 0, -0.020], foot + [0, 0, -0.050], foot + [0, -0.004, -0.060], foot + [0, -0.012, -0.0615], foot + [0, -0.0165, -0.054], foot + [0, -0.0155, -0.047]]), 0.0011, "steel", around=8)
    return model, (90, 0, 34)


def mask():
    """The mask over his mouth and nose: pleated cloth with a loop for each ear."""
    model = Model({"cloth": ((112, 126, 150), 0.92, 0.0), "seam": ((158, 170, 192), 0.9, 0.0), "loop": ((214, 220, 230), 0.85, 0.0)})
    across, up = np.linspace(-1, 1, 70), np.linspace(-1, 1, 90)
    u, v = np.meshgrid(across, up)
    # Three folds that lie on each other, and open towards its middle.
    folds = sum(0.0042 * smooth(it - 0.05, it, v) * smooth(it + 0.34, it + 0.02, v) for it in (-0.62, -0.22, 0.18))
    nose = 0.012 * np.exp(-((u / 0.22) ** 2)) * smooth(0.1, 1.0, v)
    turn = 1.12 * u
    far = 0.082 + 0.012 * (1 - v * v) * (1 - 0.7 * u * u)
    x, y = far * np.sin(turn), -far * np.cos(turn) - (nose + folds) * (1 - 0.5 * u * u)
    z = 0.046 * v * (1 - 0.10 * u * u) + 0.006 * (1 - u * u) * smooth(0.2, 1, v) - 0.004 * u * u
    points = np.stack([x, y, z], -1)
    model.sheet(points, "cloth")
    model.sheet(points * [0.985, 0.985, 0.985], "cloth", flip=True)
    model.pipe(points[-1] + [0, -0.0006, 0], 0.0021, "seam", around=8)
    model.pipe(points[0] + [0, -0.0006, 0], 0.0021, "seam", around=8)
    for side in (0, -1):
        model.pipe(points[:, side], 0.0023, "seam", around=8)
        top, foot, out = points[-3, side], points[2, side], np.sign(points[0, side, 0])
        loop = bent([top, top + [0.017 * out, 0.012, 0.003], top + [0.032 * out, 0.024, -0.011], (top + foot) / 2 + [0.037 * out, 0.030, 0], foot + [0.032 * out, 0.024, 0.011], foot + [0.017 * out, 0.012, -0.002], foot])
        model.pipe(loop, 0.0017, "loop", around=8)
    return model, (0, 2, 0)


def meal():
    """What people order: a thin white bag with a knot, and a cup beside it."""
    model = Model({"bag": ((238, 240, 238), 0.32, 0.0), "cup": ((214, 60, 40), 0.35, 0.0), "lid": ((244, 244, 240), 0.3, 0.0), "straw": ((250, 170, 50), 0.4, 0.0)})
    high = np.array([0.0, 0.006, 0.030, 0.070, 0.115, 0.150, 0.176, 0.192, 0.202, 0.212, 0.224])
    wide = np.array([0.070, 0.082, 0.091, 0.095, 0.088, 0.070, 0.044, 0.020, 0.0135, 0.017, 0.026])
    fine = np.linspace(0, 0.224, 90)
    half, turn = through(high, wide)(fine), np.linspace(0, 2 * math.pi, 180, endpoint=False)
    across, up = np.meshgrid(turn, fine)
    crease = 0.018 + 0.085 * smooth(0.075, 0.190, up)
    fold = 1 + crease * (np.sin(9 * across + 0.8 * np.sin(20 * up)) + 0.55 * np.sin(17 * across + 1.3 + 14 * up) + 0.3 * np.sin(4 * across + 30 * up))
    square = (np.abs(np.cos(across)) ** 4 + np.abs(np.sin(across)) ** 4) ** (-0.25 * smooth(0.17, 0.05, up))
    far = half[:, None] * fold * square
    model.sheet(np.stack([far * np.cos(across), 0.72 * far * np.sin(across), up], -1), "bag", rings=True, caps=("bag", None))
    for side in (-1, 1):
        ear = bent([(side * 0.004, 0, 0.200), (side * 0.022, -0.004, 0.226), (side * 0.046, -0.002, 0.244), (side * 0.060, 0.002, 0.236)], 6)
        rows = [[at + [0, w * 0.4, w] for w in np.linspace(-s, s, 8)] for at, s in zip(ear, np.linspace(0.007, 0.019, len(ear)))]
        model.sheet(rows, "bag")
        model.sheet(np.array(rows) + [0, 0.0006, 0], "bag", flip=True)
    model.turned([(0, 0.0), (0, 0.026), (0.112, 0.036)], "cup", (0.128, -0.030, 0.0), (0, 0, 1), 48)
    model.turned([(0.110, 0.0385), (0.118, 0.0385), (0.119, 0.034), (0.126, 0.031), (0.126, 0.0)], "lid", (0.128, -0.030, 0.0), (0, 0, 1), 48)
    model.pipe([(0.128, -0.030, 0.120), (0.136, -0.028, 0.186), (0.156, -0.028, 0.200)], 0.0035, "straw", around=14)
    return model, (0, 5, 0)


# ------------------------------------------------------------------------------------------------ from the game


def read(path):
    """A model of the game as one object."""
    before = set(bpy.data.objects)
    bpy.ops.import_scene.gltf(filepath=path)
    things = [it for it in bpy.data.objects if it not in before]
    shapes = [it for it in things if it.type == "MESH" and it.name != "Icosphere"]
    for it in shapes:
        it.matrix_world, it.parent, mesh = it.matrix_world.copy(), None, it.data
        mesh.transform(it.matrix_world)
        it.matrix_world = Matrix()
        for modifier in list(it.modifiers):
            it.modifiers.remove(modifier)
    for it in things:
        if it not in shapes:
            bpy.data.objects.remove(it)
    return shapes


def only(thing, keeps, cut=None):
    """Leaves only those faces of a thing for which `keeps` says so: from the name of their material and their middle.
    `cut` is a place and the way from there in which everything goes."""
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(thing.data)
    names = [it.name.split(".")[0] + (it.name[-4:] if "." in it.name else "") for it in thing.material_slots]
    bmesh.ops.delete(bm, geom=[it for it in bm.faces if not keeps(names[it.material_index], it.calc_center_median())], context="FACES")
    if cut:
        bmesh.ops.bisect_plane(bm, geom=[*bm.verts, *bm.edges, *bm.faces], plane_co=cut[0], plane_no=cut[1], clear_outer=True)
    bm.to_mesh(thing.data)
    bm.free()


def dressed(thing):
    """Gives a part of him the colours that his pictures say."""
    for slot in thing.material_slots:
        nodes, links = slot.material.node_tree.nodes, slot.material.node_tree.links
        shader = next(it for it in nodes if it.type == "BSDF_PRINCIPLED")
        if slot.material.name.startswith("eye"):
            continue
        # What the points of his body say in colours is not how they look, but how they hang and shine.
        for link in list(shader.inputs["Base Color"].links):
            links.remove(link)
        for picture in (it for it in nodes if it.type == "TEX_IMAGE"):
            links.new(picture.outputs[0], shader.inputs["Base Color"])
        shader.inputs["Roughness"].default_value = 0.62


def himself(keeps, cut=None, file="kupang-shirt.glb"):
    thing = max(read(os.path.join(PEOPLE, file)), key=lambda it: len(it.data.vertices))
    only(thing, keeps, cut)
    dressed(thing)
    return thing


def strands(names, colour, thick=0.00042, file="kupang-shirt.glb"):
    """What grows on his head: its strands are lines of points in the file, one after the other."""
    with open(os.path.join(PEOPLE, file), "rb") as held:
        _, _, _, long, _ = struct.unpack("<5I", held.read(20))
        about = json.loads(held.read(long))
        data = held.read()[8:]

    def numbers(which, kind, width):
        entry = about["accessors"][which]
        view = about["bufferViews"][entry["bufferView"]]
        begins = view.get("byteOffset", 0) + entry.get("byteOffset", 0)
        return np.frombuffer(data, kind, entry["count"] * width, begins).reshape(-1, width)

    for part in about["meshes"][0]["primitives"]:
        if about["materials"][part["material"]]["name"] not in names or part.get("mode", 4) != 1:
            continue
        at = numbers(part["attributes"]["POSITION"], "<f4", 3)[:, [0, 2, 1]] * [1, -1, 1]
        kind = {5123: "<u2", 5125: "<u4"}[about["accessors"][part["indices"]]["componentType"]]
        pairs = numbers(part["indices"], kind, 1).reshape(-1, 2).astype(np.int64)
        begins = np.concatenate([[0], np.nonzero(pairs[1:, 0] != pairs[:-1, 1])[0] + 1, [len(pairs)]])
        lines = [np.append(pairs[a:b, 0], pairs[b - 1, 1]) for a, b in zip(begins, begins[1:])]
        curves = bpy.data.hair_curves.new("strands")
        curves.add_curves([len(it) for it in lines])
        curves.points.foreach_set("position", at[np.concatenate(lines)].astype(np.float32).ravel())
        radius = np.concatenate([thick * np.sqrt(np.linspace(1, 0.05, len(it))) for it in lines])
        curves.points.foreach_set("radius", radius.astype(np.float32))
        material = bpy.data.materials.new("strands")
        shader = material.node_tree.nodes.new("ShaderNodeBsdfPrincipled")
        shader.inputs["Base Color"].default_value = (*colour, 1)
        material.node_tree.links.new(shader.outputs[0], next(it for it in material.node_tree.nodes if it.type == "OUTPUT_MATERIAL").inputs[0])
        curves.materials.append(material)
        thing = bpy.data.objects.new("strands", curves)
        bpy.context.collection.objects.link(thing)


def hands():
    """His right hand as a fist, with its thumb up and his arm to the right."""
    bpy.ops.import_scene.gltf(filepath=os.path.join(PEOPLE, "kupang-shirt.glb"))
    rig = next(it for it in bpy.data.objects if it.type == "ARMATURE")
    rig.animation_data_clear()
    place = lambda bone: rig.data.bones["RightHand" + bone].matrix_local.translation.copy()

    def bends(bone, by):
        rest, posed = rig.data.bones["RightHand" + bone].matrix_local.to_quaternion(), rig.pose.bones["RightHand" + bone]
        posed.rotation_mode, posed.rotation_quaternion = "QUATERNION", rest.inverted() @ by @ rest

    # Towards the tips of the fingers, towards the thumb, and out of the palm.
    wrist = place("")
    fingers = (place("Middle1") - wrist).normalized()
    across = (place("Thumb1") - wrist) - fingers * (place("Thumb1") - wrist).dot(fingers)
    across.normalize()
    out = across.cross(fingers)
    for finger, more in (("Index", 0.92), ("Middle", 0.97), ("Ring", 1.0), ("Pinky", 1.02)):
        for joint, angle in enumerate((1.42, 1.72, 1.00)):
            bends(f"{finger}{joint + 1}", Quaternion(fingers.cross(out), more * angle))
    # His thumb lies over them.
    points = (place("Thumb2") - place("Thumb1")).normalized()
    bends("Thumb1", points.rotation_difference((0.60 * fingers - 0.05 * across + 0.80 * out).normalized()))
    for joint, angle in (("Thumb2", 0.62), ("Thumb3", 0.70)):
        bends(joint, Quaternion(points.cross(fingers - across).normalized(), angle))
    seen = bpy.context.evaluated_depsgraph_get()
    body = max((it for it in bpy.data.objects if it.type == "MESH"), key=lambda it: len(it.data.vertices))
    fist = bpy.data.objects.new("fist", bpy.data.meshes.new_from_object(body.evaluated_get(seen), depsgraph=seen))
    fist.data.transform(body.matrix_world)
    turn = rig.matrix_world.to_3x3()
    arm = rig.matrix_world @ (wrist - 0.088 * fingers)
    for it in [it for it in bpy.data.objects if it is not fist and it.name != fist.name]:
        bpy.data.objects.remove(it)
    bpy.context.collection.objects.link(fist)
    only(fist, lambda name, at: name == "skin" and at.x < -0.24, (arm, -(turn @ fingers)))
    dressed(fist)
    fist.data.transform(Matrix((-(turn @ fingers), -(turn @ out), turn @ across)).to_4x4())
    return None, (0, 14, -12)


def clothes():
    himself(lambda name, at: name in ("skin.005", "skin.006"))
    return None, (0, 0, 0)


def hair():
    """His head in the colour that he dyes his hair, seen from behind."""
    thing = himself(lambda name, at: at.z > 1.47, ((0, 0, 1.515), (0, 0, -1)))
    # Below his curls it is as red as they are, only darker.
    number, below = next((index, it.material) for index, it in enumerate(thing.material_slots) if it.name == "hair")
    next(it for it in below.node_tree.nodes if it.type == "BSDF_PRINCIPLED").inputs["Base Color"].default_value = (0.30, 0.075, 0.020, 1)
    inwards = {it for face in thing.data.polygons if face.material_index == number for it in face.vertices}
    out = [thing.data.vertices[it].normal.copy() for it in inwards]
    for it, way in zip(inwards, out):
        thing.data.vertices[it].co -= 0.005 * way
    strands(("curls", "fade"), (0.62, 0.17, 0.045))
    strands(("brows", "beard"), (0.03, 0.022, 0.02))
    return None, (-112, 4, 0)


def swims(name):
    def fish():
        read(os.path.join(MODELS, f"{name}.glb"))
        return None, (-90, 90, 0)

    return fish


def arm(*parts):
    """A weapon, of which some parts are models of their own because they move."""

    def whole():
        for name in parts:
            read(os.path.join(MODELS, f"{name}.glb"))
        return None, (90, 0, 0)

    return whole


def parcel():
    read(os.path.join(MODELS, "parcel.glb"))
    return None, (32, 26, 0)


# Who builds a thing, and how it is drawn.
FISH = dict(soft=5.0, root=True, flats=7, form=9.0, marks=0.6)
GUN = dict(brush=7, lift=1.12)
YELLOW, RED, SILVER = (0.96, 0.84, 0.46), (0.98, 0.55, 0.28), (0.90, 0.92, 0.95)
THINGS = {
    "kancil": (arm("kancil", "kancildrum"), dict(GUN, streaks=((330, 34, 0.18), (150, 22, 0.10)))),
    "cakar": (arm("cakar", "cakarslide", "cakarclip"), dict(GUN, lift=1.9, streaks=((330, 34, 0.18), (150, 22, 0.10)))),
    "badak": (arm("badak", "badakslide", "badakclip"), dict(GUN, streaks=((330, 34, 0.18), (150, 22, 0.10)))),
    "mask": (mask, dict(form=6.0, lift=1.10)),
    "rod": (rod, dict(brush=7, ink=20)),
    "mackerel": (swims("mackerel"), dict(FISH, eye=(46.2, 127.3, 8.6, YELLOW))),
    "snapper": (swims("snapper"), dict(FISH, soft=8.0, flats=5, eye=(71.8, 108.4, 10.0, RED))),
    "skipjack": (swims("skipjack"), dict(FISH, eye=(47.5, 129.1, 7.4, SILVER))),
    "trevally": (swims("trevally"), dict(FISH, eye=(54.7, 112.8, 9.6, YELLOW))),
    "tilapia": (swims("tilapia"), dict(FISH, soft=8.0, lift=1.12, eye=(69.8, 102.2, 10.2, YELLOW))),
    "carp": (swims("carp"), dict(FISH, soft=8.0, eye=(51.5, 122.3, 6.8, YELLOW))),
    "catfish": (swims("catfish"), dict(FISH, lift=1.5, eye=(47.0, 116.7, 5.4, YELLOW))),
    "meal": (meal, dict(brush=7)),
    "parcel": (parcel, dict(brush=7)),
    "hands": (hands, dict(form=4.0, brush=7, lift=1.16, rich=1.2, dark=(0.86, 0.56, 0.66))),
    "clothes": (clothes, dict(form=5.0, brush=7, marks=0.35)),
    "hair": (hair, dict(lit=True, edges=(0.16, 0.34, 0.56), tones=(0.34, 0.62, 0.92, 1.24), brush=5, lines=0.6)),
    "longgun": (arm("longgun", "longgunpump"), dict(GUN, streaks=((330, 30, 0.14),))),
    "nanas": (arm("nanas", "nanaspin"), dict(GUN, lift=1.3)),
}


# ------------------------------------------------------------------------------------------------ the picture


def reaches(things, way):
    """The lowest and the highest place of them on each axis, once they are turned that way."""
    points = []
    for it in things:
        curves = it.type == "CURVES"
        held, what = (it.data.points, "position") if curves else (it.data.vertices, "co")
        at = np.empty(len(held) * 3, np.float32)
        held.foreach_get(what, at)
        used = np.full(len(held), curves)
        if not curves:
            corners = np.empty(len(it.data.loops), np.int32)
            it.data.loops.foreach_get("vertex_index", corners)
            used[corners] = True
        points.append(at.reshape(-1, 3)[used])
    points = np.concatenate(points) @ np.array(way.to_3x3()).T
    return points.min(0), points.max(0)


def look(way):
    """What is to be seen of all that is there, turned that way: see `ink.drawn`."""
    things = [it for it in bpy.data.objects if it.type in ("MESH", "CURVES")]
    low, high = reaches(things, way)
    for it in things:
        it.matrix_world = Matrix.Translation(-Vector((low + high) / 2)) @ way
    # What shines like a metal has no colour of its own.
    for node in (node for material in bpy.data.materials for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED"):
        for link in list(node.inputs["Metallic"].links):
            node.id_data.links.remove(link)
        node.inputs["Metallic"].default_value = 0.0
    size = high - low
    metres = float(max(size[0] / (WIDE - 2 * RIM), size[2] / (HIGH - 2 * RIM)))
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device, scene.cycles.samples, scene.cycles.use_denoising = "CPU", SAMPLES, False
    scene.render.film_transparent = True
    scene.render.resolution_x, scene.render.resolution_y = FINE * WIDE, FINE * HIGH
    layer = scene.view_layers[0]
    layer.use_pass_normal = layer.use_pass_z = layer.use_pass_diffuse_color = layer.use_pass_ambient_occlusion = True
    scene.world = bpy.data.worlds.new("room")
    scene.world.light_settings.distance = 0.35 * float(size.max())
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy, sun.data.angle = 3.0, 0.3
    sun.rotation_euler = Vector((0.5, 0.62, -0.62)).to_track_quat("-Z", "Y").to_euler()
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type, camera.data.ortho_scale = "ORTHO", WIDE * metres
    camera.location, camera.rotation_euler = (0, -10, 0), (math.radians(90), 0, 0)
    for it in (sun, camera):
        bpy.context.collection.objects.link(it)
    scene.camera = camera
    with tempfile.TemporaryDirectory() as folder:
        scene.render.filepath = os.path.join(folder, "seen.exr")
        scene.render.image_settings.media_type = "MULTI_LAYER_IMAGE"
        scene.render.image_settings.file_format = "OPEN_EXR_MULTILAYER"
        bpy.ops.render.render(write_still=True)
        file, parts = oiio.ImageInput.open(scene.render.filepath), {}
        while file.seek_subimage(len(parts), 0):
            about = file.spec()
            parts[about.channelnames[0].split(".")[1]] = file.read_image(len(parts), 0, 0, about.nchannels, "float")
        file.close()
    colours = parts["Combined"]
    return {"alpha": colours[..., 3], "lit": colours[..., :3], "colour": parts["Diffuse Color"][..., :3], "normal": parts["Normal"],
            "open": parts["Ambient Occlusion"][..., 0], "depth": parts["Depth"][..., 0], "metres": metres / FINE}


def main():
    out, *names = sys.argv[sys.argv.index("--") + 1 :]
    os.makedirs(out, exist_ok=True)
    for name in names or THINGS:
        bpy.ops.wm.read_factory_settings(use_empty=True)
        build, how = THINGS[name]
        model, (side, up, tilt) = build()
        if model:
            model.thing(name, model.material(), model.parts, 34)
        seen = look(Matrix.Rotation(math.radians(-tilt), 4, "Y") @ Matrix.Rotation(math.radians(up), 4, "X") @ Matrix.Rotation(math.radians(side), 4, "Z"))
        picture = drawn(seen, **how)
        # Without what is empty around it, and with its first row at the bottom, as Blender has it.
        rows, columns = (np.flatnonzero((picture[..., 3] > 0.02).any(axis)) for axis in (1, 0))
        picture = picture[rows[0] : rows[-1] + 1, columns[0] : columns[-1] + 1][::-1]
        image = bpy.data.images.new(name, picture.shape[1], picture.shape[0], alpha=True)
        image.pixels.foreach_set(picture.astype(np.float32).ravel())
        image.filepath_raw, image.file_format = os.path.join(os.path.abspath(out), f"{name}.png"), "PNG"
        image.save()
        print(f"  {name}: {picture.shape[1]} x {picture.shape[0]}", flush=True)


main()
