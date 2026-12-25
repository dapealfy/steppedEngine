"""Turns a character made in Blender into files that the game can prepare:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \\
        assets/people/kupang.blend -P scripts/character/export.py -- assets/people/reference/kupang-original.glb

This was how the player looked until 2026-12-23. The man who is in the game now comes from
player/make.py, which still takes the bones, the eyes, the beard and the brows from here. Whoever
writes this one to assets/people/kupang.glb puts the old player back into the game.

It leaves the .blend as it is. Pictures that are projected onto the skin are baked into
a single one, everything hidden below clothes is left out, and hairs become lines with a
thickness. How open every place is to the light is baked as well, into the colours of
the corners. How he moves comes from capture.py, which needs this first. After that
`cargo run --release --bin prepare-assets -- people` packs both for the app.
"""

import sys
import tempfile
from math import pi
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
import stature  # noqa: E402
from glb import Glb  # noqa: E402

SKIN_PIXELS = 2048
# Blender has z up, glTF y.
TURN = Matrix(((1, 0, 0, 0), (0, 0, 1, 0), (0, -1, 0, 0), (0, 0, 0, 1)))
# What the game calls what things are made of: a part of the name of the object,
# a part of the name of the material, and how it looks to other programs.
STUFF = [
    ("Body", "", "skin", (1, 1, 1), 0.55),
    ("Eye", "", "eye", (0.8, 0.8, 0.8), 0.1),
    ("Lids", "", "lash", (0.012, 0.009, 0.008), 0.6),
    ("crew", "", "jersey", (0.009, 0.010, 0.012), 0.83),
    ("shorts", "", "twill", (0.015, 0.016, 0.019), 0.75),
    ("Trainer", "porcelain", "leather", (0.82, 0.826, 0.831), 0.47),
    ("Trainer", "rubber", "rubber", (0.696, 0.716, 0.724), 0.69),
    ("Trainer", "mesh", "mesh", (0.63, 0.657, 0.685), 0.86),
    ("Trainer", "laces", "laces", (0.935, 0.932, 0.923), 0.75),
    ("Trainer", "seam", "seam", (0.35, 0.385, 0.40), 0.59),
]
HAIR = [("Curls", "curls"), ("fade", "fade"), ("Brows", "brows"), ("Groom", "beard")]
# Below the edges of the shirt there is skin this far in, for when it moves, and so far
# below the cloth, near an edge and further in, all in metres.
KEPT = 0.055
BELOW = (0.003, 0.008)


def say(*words):
    print("character:", *words, flush=True)


def values(items, name, width, kind="f"):
    out = np.empty(len(items) * width, kind)
    items.foreach_get(name, out)
    return out.reshape(-1, width) if width > 1 else out


def turned(points):
    """From Blender's directions to glTF's."""
    return np.stack([points[:, 0], points[:, 2], -points[:, 1]], axis=1).astype("f")


def bake_skin(body, to):
    """The colours of the skin, without any light, in the places of its first map."""
    scene = bpy.context.scene
    shown = [modifier.show_render for modifier in body.modifiers]
    for modifier in body.modifiers:
        modifier.show_render = modifier.show_viewport = False
    nodes = body.data.materials[0].node_tree.nodes
    image = bpy.data.images.new("skin", SKIN_PIXELS, SKIN_PIXELS, alpha=False)
    target = nodes.new("ShaderNodeTexImage")
    target.image = image
    for node in nodes:
        node.select = False
    target.select = True
    nodes.active = target
    bpy.ops.object.select_all(action="DESELECT")
    body.select_set(True)
    bpy.context.view_layer.objects.active = body
    scene.cycles.samples = 4
    # Wide margins, so that the coarser versions don't mix in what lies between.
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"COLOR"}, margin=40, margin_type="EXTEND", uv_layer="UVMap")
    pixels = np.empty(SKIN_PIXELS * SKIN_PIXELS * 4, "f")
    image.pixels.foreach_get(pixels)
    pixels = pixels.reshape(-1, 4)
    empty = pixels[:, :3].max(axis=1) < 1e-4
    pixels[empty, :3] = np.median(pixels[~empty, :3], axis=0)
    image.pixels.foreach_set(pixels.ravel())
    image.file_format = "PNG"
    image.filepath_raw = str(to)
    image.save()
    nodes.remove(target)
    for modifier, was in zip(body.modifiers, shown):
        modifier.show_render = modifier.show_viewport = was


def weights_of(source, count, bones):
    """The four bones that move each corner most, and how much each of them does."""
    whole = np.zeros((count, len(bones)), "f")
    names = {group.index: bones.get(group.name) for group in source.vertex_groups}
    for vertex in source.data.vertices:
        for group in vertex.groups:
            bone = names.get(group.group)
            if bone is not None:
                whole[vertex.index, bone] += group.weight
    return whole


def evened(source, whole, ends):
    """Lets corners next to each other follow the bones alike: all of the cloth, and the
    skin around the armpits, which would break there otherwise."""
    if "crew" in source.name:
        where, rounds = np.ones(len(whole), "f"), 14
    elif source.name.startswith("Body"):
        places = values(source.data.vertices, "co", 3)
        joints = [start for name, start, _ in ends if name.split(":")[-1] in ("LeftArm", "RightArm")]
        # The armpit lies below the joint.
        away = np.min([np.linalg.norm(places - joint + np.array([0, 0, 0.06]), axis=1) for joint in joints], axis=0)
        where, rounds = np.clip((0.17 - away) / 0.05, 0, 1).astype("f"), 26
    else:
        return whole
    edges = values(source.data.edges, "vertices", 2, "i")
    edges = edges[(where[edges] > 0).any(axis=1)]
    here, index = np.unique(edges, return_inverse=True)
    a, b = index.reshape(-1, 2).T
    bones = np.nonzero(whole[here].any(axis=0))[0]
    part, share = whole[np.ix_(here, bones)], 0.5 * where[here, None]
    beside = np.maximum(np.bincount(np.concatenate([a, b]), minlength=len(here)), 1)[:, None]
    for _ in range(rounds):
        total = np.zeros_like(part)
        np.add.at(total, a, part[b])
        np.add.at(total, b, part[a])
        part += share * (total / beside - part)
    whole[np.ix_(here, bones)] = part
    return whole


def settled(whole):
    joints = np.argsort(-whole, axis=1)[:, :4]
    weights = np.take_along_axis(whole, joints, axis=1)
    weights /= np.maximum(weights.sum(axis=1, keepdims=True), 1e-9)
    joints[weights <= 0] = 0
    return joints.astype("u1"), weights.astype("f")


def bend_shoes(places, whole, bones, side):
    """Shoes that hang on the foot alone would tip over like wood. Ahead of the
    ball of the foot they follow the toes."""
    foot, toes = bones[f"mixamorig:{side}Foot"], bones[f"mixamorig:{side}ToeBase"]
    share = np.clip((-0.125 - places[:, 1]) / 0.065, 0, 1)
    share = share * share * (3 - 2 * share)
    whole[:, toes] += whole[:, foot] * share
    whole[:, foot] *= 1 - share


def edge_of(mesh):
    """The ends of all edges where cloth ends."""
    edges = values(mesh.edges, "vertices", 2, "i")
    faces = np.zeros(len(edges), "i")
    np.add.at(faces, values(mesh.loops, "edge_index", 1, "i"), 1)
    return edges[faces == 1]


def from_hem(ends, places):
    """Metres from every place to the closest edge of the cloth."""
    start, way = ends[:, 0], ends[:, 1] - ends[:, 0]
    long = np.maximum((way * way).sum(axis=1), 1e-12)
    away = np.full(len(places), 9.0, "f")
    for first in range(0, len(places), 512):
        off = places[first : first + 512, None] - start[None]
        along = np.clip((off * way[None]).sum(axis=2) / long, 0, 1)
        away[first : first + 512] = np.linalg.norm(off - along[:, :, None] * way[None], axis=2).min(axis=1)
    return away


def keep_skin(body, shirt):
    """The skin below a shirt is left out, but not close to its neck and its armholes."""
    ends = values(shirt.data.vertices, "co", 3)[edge_of(shirt.data)]
    away = from_hem(ends[ends[:, 0, 2] > 1.1], values(body.data.vertices, "co", 3))
    group = body.vertex_groups["Inside shirt"]
    group.remove([int(it) for it in np.nonzero(away < KEPT)[0]])


def tuck_in(skin, cloth):
    """Lays the skin below the cloth deep enough for it not to come through."""
    mesh = cloth.source.data
    edge, faces = edge_of(mesh), [it.vertices[:] for it in mesh.polygons]

    def above(places, cloths):
        """For each place the closest one on the cloth, the way out there, and how far
        it is above it."""
        tree = BVHTree.FromPolygons([Vector(it) for it in cloths[: len(mesh.vertices)]], faces)
        found = [tree.find_nearest(Vector(it)) for it in places]
        at, out = np.array([it[0] for it in found], "f"), np.array([it[1] for it in found], "f")
        return at, out, ((places - at) * out).sum(axis=1)

    # What lies beside an edge, or on the other side of an armhole, is not below it.
    at, _, high = above(skin.model, cloth.model)
    far = np.linalg.norm(skin.model - at, axis=1)
    below = np.nonzero((high < 0.001) & (far < 0.04) & (from_hem(cloth.model[edge], at) > 1e-4))[0]
    at, out, high = above(skin.places[below], cloth.places)
    share = np.clip(from_hem(cloth.places[edge], at) / 0.025, 0, 1)
    more = np.maximum(high + BELOW[0] + (BELOW[1] - BELOW[0]) * share, 0)
    skin.places[below] -= out * more[:, None]
    skin.show()
    say(f"{len(below)} corners of the skin are below {cloth.source.name}, {(more > 0).sum()} went deeper")


class Part:
    """An object as it is in the end: at rest, with everything applied."""

    def __init__(self, source, bones, ends):
        self.source = source
        graph = bpy.context.evaluated_depsgraph_get()
        for modifier in source.modifiers:
            modifier.show_viewport = modifier.type != "ARMATURE"
            if modifier.type == "SOLIDIFY":
                # The inside of cloth is drawn as the back of its outside.
                modifier.use_rim_only = True
        # The number of the corner that each corner comes from.
        source.data.attributes.new("source", "INT", "POINT").data.foreach_set(
            "value", np.arange(len(source.data.vertices), dtype="i")
        )
        graph.update()
        self.mesh = bpy.data.meshes.new_from_object(source.evaluated_get(graph), preserve_all_data_layers=True, depsgraph=graph)
        self.object = bpy.data.objects.new("final " + source.name, self.mesh)
        bpy.context.scene.collection.objects.link(self.object)
        self.mesh.attributes.new("open", "FLOAT_COLOR", "POINT")
        self.mesh.attributes.active_color = self.mesh.attributes["open"]
        came = np.empty(len(self.mesh.vertices), "i")
        self.mesh.attributes["source"].data.foreach_get("value", came)
        self.places = values(self.mesh.vertices, "co", 3)
        whole = weights_of(source, len(source.data.vertices), bones)
        # Which bones each corner belongs to, and then which ones it shall follow.
        self.whole = whole[came]
        self.follows = evened(source, whole.copy(), ends)[came]
        self.light = None
        # Where everything was in the model, for finding the hems.
        self.model = self.places

    def show(self):
        """Lets Blender know where everything is now."""
        self.places = self.places.astype("f")
        self.mesh.vertices.foreach_set("co", self.places.ravel())
        if "custom_normal" in self.mesh.attributes:
            self.mesh.attributes.remove(self.mesh.attributes["custom_normal"])
        self.mesh.update()

    def reshape(self, ends, eyes):
        """Makes him more solid and calmer than the model is."""
        self.places = stature.broaden(self.places, self.whole, ends)
        if self.source.name.startswith(("Body", "Lids")):
            self.places = stature.calm_eyes(self.places, eyes)
        if "crew" in self.source.name:
            self.places = stature.drape(self.places)
        self.whole = self.follows
        stature.rest_shoulders(self.places, self.whole, ends)
        self.show()

    def opens(self):
        """How open each place is to the light, as it was baked last."""
        return values(self.mesh.attributes["open"].data, "color", 4)[:, 0]

    def corners(self):
        """Every corner of every triangle, joined where nothing differs."""
        mesh = self.mesh
        mesh.calc_loop_triangles()
        loops = values(mesh.loop_triangles, "loops", 3, "i").ravel()
        vertex = values(mesh.loops, "vertex_index", 1, "i")[loops]
        normals = values(mesh.corner_normals, "vector", 3)[loops]
        layer = mesh.uv_layers.get("UVMap")
        uvs = values(layer.uv, "vector", 2)[loops] if layer else np.zeros((len(loops), 2), "f")
        stuff = values(mesh.polygons, "material_index", 1, "i")[values(mesh.loop_triangles, "polygon_index", 1, "i")]
        key = np.concatenate(
            [vertex[:, None], np.round(normals * 200).astype("i"), np.round(uvs * 16384).astype("i")], axis=1
        )
        _, first, index = np.unique(key, axis=0, return_index=True, return_inverse=True)
        return vertex[first], normals[first], uvs[first], index.reshape(-1, 3), stuff


def strands_of(source):
    """Hairs as lines: their places and radii, and where each of them begins."""
    if source.type == "CURVES":
        data = source.data
        points = values(data.attributes["position"].data, "vector", 3)
        radii = values(data.attributes["radius"].data, "value", 1)
        sizes = values(data.curves, "points_length", 1, "i")
        starts = np.concatenate([[0], np.cumsum(sizes)])
        return points, radii, starts
    # Each hair is a tube, corner after corner, with a lid at both ends.
    points = values(source.data.vertices, "co", 3)
    lids = []
    for face in source.data.polygons:
        low, high = min(face.vertices), max(face.vertices)
        if high - low == len(face.vertices) - 1:
            lids.append((low, len(face.vertices)))
    lids.sort()
    middles, radii, starts = [], [], [0]
    for (start, sides), (end, _) in zip(lids[::2], lids[1::2]):
        rings = points[start : end + sides].reshape(-1, sides, 3)
        middle = rings.mean(axis=1)
        middles.append(middle)
        radii.append(np.linalg.norm(rings - middle[:, None], axis=2).mean(axis=1))
        starts.append(starts[-1] + len(middle))
    return np.concatenate(middles), np.concatenate(radii), np.array(starts)


def depth_below(points, middle):
    """How much light reaches each place in a head of hair: less, the more of it
    lies further out in the same direction."""
    way = points - middle
    far = np.linalg.norm(way, axis=1)
    way /= far[:, None]
    round_, up = np.arctan2(way[:, 0], way[:, 1]), np.arcsin(np.clip(way[:, 2], -1, 1))
    a, b = (np.round(round_ / (2 * pi) * 72).astype("i") % 72), np.round((up + pi / 2) / pi * 36).astype("i")
    top = np.zeros((72, 37), "f")
    np.maximum.at(top, (a, b), far)
    # Neighbours count, too, so that single hairs don't matter.
    soft = np.maximum(top, (np.roll(top, 1, 0) + np.roll(top, -1, 0) + top) / 3)
    return np.clip(1 - (soft[a, b] - far) / 0.020, 0.12, 1.0).astype("f")


class Bones:
    """The bones at rest, each in the frame of its parent."""

    def __init__(self, rig):
        self.names = [bone.name for bone in rig.data.bones]
        self.parents = [self.names.index(bone.parent.name) if bone.parent else None for bone in rig.data.bones]
        # Broader shoulders carry the arms further out.
        self.rest = [TURN @ (Matrix.Translation((stature.aside(bone.name), 0, 0)) @ bone.matrix_local) for bone in rig.data.bones]

    def write(self, glb):
        for name, place, parent in zip(self.names, self.rest, self.parents):
            own = place if parent is None else self.rest[parent].inverted() @ place
            turn = own.to_quaternion()
            glb.json["nodes"].append(dict(name=name.split(":")[-1], translation=list(own.to_translation()), rotation=[turn.x, turn.y, turn.z, turn.w]))
        for index, parent in enumerate(self.parents):
            if parent is not None:
                glb.json["nodes"][parent].setdefault("children", []).append(index)


def export_body(rig, to):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    # Only what belongs to the character, not the studio it stands in.
    things = [it for it in scene.objects if it.parent == rig and not it.hide_render and it.type in ("MESH", "CURVES")]
    for it in scene.objects:
        if it not in things:
            it.hide_render = True
    bpy.context.view_layer.update()
    bones = {bone.name: index for index, bone in enumerate(rig.data.bones)}
    body = next(it for it in things if it.name.startswith("Body"))
    for key in body.data.shape_keys.key_blocks[1:]:
        key.value = 1.0

    folder = Path(tempfile.mkdtemp())
    bake_skin(body, folder / "skin.png")
    say("skin baked")

    glb = Glb()
    picture = glb.view((folder / "skin.png").read_bytes())
    glb.json["images"] = [dict(name="skin", mimeType="image/png", bufferView=picture)]
    glb.json["textures"] = [dict(source=0)]

    # How much of the sky each corner sees, with everything else in the way.
    solid = [it for it in things if any(word in it.name for word, *_ in STUFF)]
    keep_skin(body, next(it for it in solid if "crew" in it.name))
    ends = [(bone.name, np.array(bone.head_local), np.array(bone.tail_local)) for bone in rig.data.bones]
    parts = [Part(it, bones, ends) for it in solid]
    eyes = [(it.model.min(axis=0) + it.model.max(axis=0)) / 2 for it in parts if it.source.name.startswith("Eye")]
    for part in parts:
        part.reshape(ends, eyes)
    skin = next(part for part in parts if part.source == body)
    for part in parts:
        if "crew" in part.source.name or "shorts" in part.source.name:
            tuck_in(skin, part)
    for it in solid:
        it.hide_render = True
    bpy.ops.object.select_all(action="DESELECT")
    for part in parts:
        part.object.select_set(True)
    bpy.context.view_layer.objects.active = parts[0].object
    scene.render.bake.target = "VERTEX_COLORS"
    scene.cycles.samples = 48
    if scene.world is None:
        scene.world = bpy.data.worlds.new("world")
    scene.world.light_settings.distance = 0.45
    bpy.ops.object.bake(type="AO")
    # Clothes slide over the skin when he moves. What they cover at rest must not stay
    # black where it comes out, so they only take a part of its light away.
    covered = skin.opens()
    for part in parts:
        part.object.hide_render = part is not skin and not part.source.name.startswith("Eye")
    bpy.ops.object.select_all(action="DESELECT")
    skin.object.select_set(True)
    bpy.context.view_layer.objects.active = skin.object
    bpy.ops.object.bake(type="AO")
    bare = skin.opens()
    skin.light = bare * (0.62 + 0.38 * np.clip(covered / np.maximum(bare, 0.01), 0, 1))
    say("light baked")

    primitives = []
    looks = {}
    total = 0
    for part in parts:
        name = part.source.name
        vertex, normals, uvs, triangles, stuff = part.corners()
        if "Trainer" in name:
            bend_shoes(part.places, part.whole, bones, "Left" if name.endswith("L") else "Right")
        joints, weights = settled(part.whole)
        opens = part.opens() if part.light is None else part.light
        if "crew" in name or "shorts" in name:
            # Cloth has no pictures: instead, how far it is to the hem, in metres.
            ends = values(part.source.data.vertices, "co", 3)[edge_of(part.source.data)]
            uvs = np.stack([from_hem(ends, part.model), np.zeros(len(part.places))], axis=1)[vertex]
        elif name.startswith("Eye"):
            # Where it is on the front of the eye, from the middle of the pupil.
            low, high = part.places.min(axis=0), part.places.max(axis=0)
            middle, half = (low + high) / 2, (high - low).max() / 2
            uvs = 0.5 + 0.5 * ((part.places - middle) / half)[:, [0, 2]][vertex]
            front = ((part.places[:, 1] - middle[1]) < 0.004)[vertex]
            keep = front[triangles].any(axis=1)
            triangles, stuff = triangles[keep], stuff[keep]
        else:
            uvs = np.stack([uvs[:, 0], 1 - uvs[:, 1]], axis=1)
        names = [material.name for material in part.source.data.materials]
        groups = {}
        for index in np.unique(stuff):
            for word, inside, *look in STUFF:
                if word in name and inside in names[index]:
                    groups.setdefault(tuple(look), []).append(triangles[stuff == index])
                    break
            else:
                raise SystemExit(f"nobody knows what {names[index]} on {name} is made of")
        for (kind, colour, rough), faces in groups.items():
            faces = np.concatenate(faces)
            used, index = np.unique(faces, return_inverse=True)
            from_ = vertex[used]
            if kind not in looks:
                looks[kind] = glb.material(kind, colour, rough, 0 if kind == "skin" else None)
            shade = np.ones((len(used), 4), "f")
            shade[:, :3] = opens[from_][:, None]
            normal = turned(normals[used])
            normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
            attributes = dict(
                POSITION=glb.add(turned(part.places[from_]), 34962),
                NORMAL=glb.add(normal, 34962),
                TEXCOORD_0=glb.add(uvs[used].astype("f"), 34962),
                COLOR_0=glb.add(shade, 34962),
                JOINTS_0=glb.add(joints[from_], 34962),
                WEIGHTS_0=glb.add(weights[from_], 34962),
            )
            indices = glb.add(index.astype("I").ravel(), 34963)
            primitives.append(dict(attributes=attributes, indices=indices, material=looks[kind], mode=4))
            total += len(faces)
            say(f"{name} as {kind}: {len(faces)} triangles, {len(used)} corners")

    middle = np.array(rig.data.bones["mixamorig:Head"].head_local) + np.array([0, -0.01, 0.09])
    for word, kind in HAIR:
        source = next(it for it in things if word in it.name and it not in solid)
        points, radii, starts = strands_of(source)
        opens = depth_below(points, middle) if kind == "curls" else np.full(len(points), 0.85, "f")
        along = np.concatenate([np.linspace(0, 1, b - a) for a, b in zip(starts, starts[1:])])
        last = np.zeros(len(points), bool)
        last[starts[1:] - 1] = True
        first = np.nonzero(~last)[0]
        tangents = np.empty_like(points)
        for a, b in zip(starts, starts[1:]):
            tangents[a:b] = np.gradient(points[a:b], axis=0)
        tangents /= np.maximum(np.linalg.norm(tangents, axis=1, keepdims=True), 1e-9)
        joints = np.zeros((len(points), 4), "u1")
        joints[:, 0] = bones["mixamorig:Head"]
        shade = np.ones((len(points), 4), "f")
        shade[:, :3] = opens[:, None]
        attributes = dict(
            POSITION=glb.add(turned(points), 34962),
            # The way each hair goes, and its radius in millimetres.
            NORMAL=glb.add(turned(tangents), 34962),
            TEXCOORD_0=glb.add(np.stack([radii * 1000, along], axis=1).astype("f"), 34962),
            COLOR_0=glb.add(shade, 34962),
            JOINTS_0=glb.add(joints, 34962),
            WEIGHTS_0=glb.add(np.tile(np.array([1, 0, 0, 0], "f"), (len(points), 1)), 34962),
        )
        indices = glb.add(np.stack([first, first + 1], axis=1).astype("I").ravel(), 34963)
        material = glb.material(kind, (0.014, 0.011, 0.011), 0.5)
        primitives.append(dict(attributes=attributes, indices=indices, material=material, mode=1))
        say(f"{source.name} as {kind}: {len(starts) - 1} hairs, {len(points)} points, {radii.mean() * 1000:.2f} mm")

    frame = Bones(rig)
    frame.write(glb)
    inverse = [[value for row in place.inverted().transposed() for value in row] for place in frame.rest]
    joints = list(range(len(inverse)))
    glb.json["skins"].append(dict(joints=joints, inverseBindMatrices=glb.add(np.array(inverse, "f")), skeleton=0))
    glb.json["meshes"].append(dict(name=to.stem, primitives=primitives))
    glb.json["nodes"].append(dict(name=to.stem, mesh=0, skin=0))
    glb.json["scenes"].append(dict(nodes=[0, len(inverse)]))
    glb.write(to)
    say(f"{total} triangles in {to} ({to.stat().st_size / 1e6:.1f} MB)")


def main():
    to = sys.argv[-1]
    rig = next(it for it in bpy.context.scene.objects if it.type == "ARMATURE")
    rig.data.pose_position = "REST"
    export_body(rig, Path(to).resolve())


if __name__ == "__main__":
    main()
