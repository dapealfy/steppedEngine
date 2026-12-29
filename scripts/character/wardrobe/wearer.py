"""His body with nothing on, as the scripts of his clothes need it, and how a garment is written down for the
game. player/make.py --shirt none makes the body.

Axes as in the game: y up, z ahead, x to his left. Lengths are in metres.
"""

import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.dirname(HERE), os.path.join(os.path.dirname(HERE), "npcs")]

import bpy
import numpy as np
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

import match as M
from glb import Glb, Skeleton

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
FOLDER = os.path.join(ROOT, "assets", "people", "wardrobe")
KINDS = {5126: "<f4", 5125: "<u4", 5123: "<u2", 5121: "u1"}
WIDE = dict(SCALAR=1, VEC2=2, VEC3=3, VEC4=4, MAT4=16)


def read(path):
    """The pieces of a file: for each what it is made of, and its numbers by their names."""
    data = open(path, "rb").read()
    long = struct.unpack("<I", data[12:16])[0]
    about, data = json.loads(data[20 : 20 + long]), data[28 + long :]

    def numbers(index):
        it = about["accessors"][index]
        view = about["bufferViews"][it["bufferView"]]
        wide = WIDE[it["type"]]
        start = view.get("byteOffset", 0) + it.get("byteOffset", 0)
        return np.frombuffer(data, KINDS[it["componentType"]], it["count"] * wide, start).reshape(-1, wide)

    pieces = []
    for one in about["meshes"][0]["primitives"]:
        held = {name: numbers(it) for name, it in one["attributes"].items()}
        held["indices"] = numbers(one["indices"]).reshape(-1, 3) if one.get("mode", 4) == 4 else None
        pieces.append((about["materials"][one["material"]]["name"], held))
    return pieces


def dense(joints, weights, bones):
    """How much of each corner every bone holds."""
    whole = np.zeros((len(joints), bones))
    np.add.at(whole, (np.arange(len(joints))[:, None], joints), weights)
    return whole / np.maximum(whole.sum(1, keepdims=True), 1e-9)


def few(weights):
    """The four bones that count most at each corner, and how much each of them does."""
    joints = np.argsort(-weights, 1)[:, :4]
    held = np.take_along_axis(weights, joints, 1)
    held /= np.maximum(held.sum(1, keepdims=True), 1e-9)
    joints[held <= 0] = 0
    return joints.astype("u1"), held.astype("f4")


class Surface:
    """Something that cloth lies on. `near` is what fit.py of the people in the streets asks for."""

    def __init__(self, places, triangles):
        self.places, self.triangles = np.asarray(places, float), np.asarray(triangles)
        self.normals = M.normals_of(self.places, self.triangles)
        self.tree = BVHTree.FromPolygons(self.places.tolist(), self.triangles.tolist())

    def near(self, places, far):
        """The closest place on it to each, or how it was where there is none; which triangle that is, or -1; and
        which way it faces there."""
        found, index = np.array(places, float), np.full(len(places), -1)
        for it, place in enumerate(found.tolist()):
            hit = self.tree.find_nearest(place, far)
            if hit[2] is not None:
                found[it], index[it] = hit[0], hit[2]
        side = np.zeros_like(found)
        ok = index >= 0
        corners = self.triangles[index[ok]]
        share = M.weights_in(found[ok], *(self.places[corners[:, it]] for it in range(3)))
        way = (share[..., None] * self.normals[corners]).sum(1)
        side[ok] = way / np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)
        return found, index, side

    def closest(self, places, far):
        """The same in the order in which match.py wants it."""
        found, index, side = self.near(places, far)
        return found, side, index


class Body(Surface):
    def __init__(self):
        path = os.path.join(FOLDER, "kupang.glb")
        self.bones = Skeleton(path)
        # The skin comes first; what else is called so are his lips.
        held = next(held for name, held in read(path) if name == "skin")
        # One place for all corners that lie there. The game knows a place by exactly these numbers.
        self.exact, first, own = np.unique(held["POSITION"], axis=0, return_index=True, return_inverse=True)
        triangles = own.reshape(-1)[held["indices"]]
        triangles = triangles[(triangles[:, 0] != triangles[:, 1]) & (triangles[:, 1] != triangles[:, 2]) & (triangles[:, 2] != triangles[:, 0])]
        super().__init__(self.exact, triangles)
        self.weights = dense(held["JOINTS_0"][first], held["WEIGHTS_0"][first], len(self.bones.names))
        self.open = held["COLOR_0"][first, 0]

    def held_by(self, *parts):
        """How much of each place the bones have whose names hold one of these."""
        return self.weights[:, [it for it, name in enumerate(self.bones.names) if any(part in name for part in parts)]].sum(1)


def png(pixels):
    """A picture of cloth as a file, from its rows from the bottom up. Its alpha says that this is no skin."""
    high, wide = pixels.shape[:2]
    pixels[..., 3] = 0
    image = bpy.data.images.new("cloth", wide, high, alpha=True)
    image.alpha_mode = "CHANNEL_PACKED"
    image.pixels.foreach_set(pixels.astype("f4").ravel())
    image.file_format = "PNG"
    image.filepath_raw = os.path.join(bpy.app.tempdir, "cloth.png")
    image.save()
    return open(image.filepath_raw, "rb").read()


# So many ways light comes from, as much from each as a flat surface gets.
AROUND = 64


def light(places, normals, trees, far=0.45):
    """How open each place is to the light, from 0 to 1, with `trees` in the way."""
    number = np.arange(AROUND) + 0.5
    out, turn = np.sqrt(number / AROUND), number * np.pi * (1 + 5**0.5)
    ways = np.stack([out * np.cos(turn), out * np.sin(turn), np.sqrt(1 - out**2)], 1)
    aside = np.where(np.abs(normals[:, [0]]) < 0.7, [[1.0, 0.0, 0.0]], [[0.0, 1.0, 0.0]])
    first = np.cross(normals, aside)
    first /= np.maximum(np.linalg.norm(first, axis=1, keepdims=True), 1e-12)
    second = np.cross(normals, first)
    open_ = np.zeros(len(places))
    starts = places + 0.0007 * normals
    for it, start in enumerate(starts.tolist()):
        there = ways @ np.stack([first[it], second[it], normals[it]])
        open_[it] = sum(all(tree.ray_cast(start, way, far)[0] is None for tree in trees) for way in there.tolist())
    return open_ / AROUND


def write(name, bones, pieces, under, picture=None):
    """A garment as the game reads it. Each of `pieces` is what it is made of, with its places, normals, places in
    the picture, how open it is to the light, the weights of all bones and the triangles. `under` is what it does to
    the skin below: the exact places, how far each goes, how much of the light it keeps, which are left out, and the
    weights of all bones there."""
    g = Glb()
    look = None
    if picture is not None:
        g.json["images"] = [dict(name=name, mimeType="image/png", bufferView=g.view(picture))]
        g.json["textures"] = [dict(source=0)]
        look = 0
    primitives = []
    for kind, places, normals, uv, open_, weights, triangles in pieces:
        joints, held = few(weights)
        shade = np.zeros((len(places), 4), "f4")
        shade[:, 0], shade[:, 3] = open_, 1
        at = dict(
            POSITION=g.add(places.astype("f4"), 34962), NORMAL=g.add(normals.astype("f4"), 34962), TEXCOORD_0=g.add(uv.astype("f4"), 34962),
            COLOR_0=g.add(shade, 34962), JOINTS_0=g.add(joints, 34962), WEIGHTS_0=g.add(held, 34962),
        )
        material = g.material(kind, (1, 1, 1), 0.6, look)
        primitives.append(dict(attributes=at, indices=g.add(triangles.astype("I").ravel(), 34963), material=material, mode=4))
    exact, goes, keeps, gone, weights = under
    joints, held = few(weights)
    shade = np.zeros((len(exact), 4), "f4")
    shade[:, 0], shade[:, 1], shade[:, 3] = keeps, gone, 1
    at = dict(POSITION=g.add(exact.astype("f4")), NORMAL=g.add(goes.astype("f4")), COLOR_0=g.add(shade), JOINTS_0=g.add(joints), WEIGHTS_0=g.add(held))
    primitives.append(dict(attributes=at, material=g.material("under", (1, 0, 0), 1), mode=0))
    for bone, own in enumerate(bones.names):
        g.json["nodes"].append(dict(name=own, translation=bones.places[bone].tolist(), rotation=bones.turns[bone].tolist()))
    for bone, parent in enumerate(bones.parents):
        if parent >= 0:
            g.json["nodes"][parent].setdefault("children", []).append(bone)
    count = len(bones.names)
    back = np.zeros((count, 4, 4), "f4")
    for bone, (turn, place) in enumerate(zip(bones.turn, bones.place)):
        x, y, z, w = turn
        way = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)]])
        back[bone, :3, :3], back[bone, 3, :3], back[bone, 3, 3] = way, -way.T @ place, 1
    g.json["skins"].append(dict(joints=list(range(count)), inverseBindMatrices=g.add(back.reshape(-1, 16)), skeleton=0))
    g.json["meshes"].append(dict(name=name, primitives=primitives))
    g.json["nodes"].append(dict(name=name, mesh=0, skin=0))
    g.json["scenes"].append(dict(nodes=[0, count]))
    path = os.path.join(FOLDER, f"{name}.glb")
    g.write(path)
    count, moved = sum(len(it[-1]) for it in pieces), int((np.abs(goes).sum(1) > 0).sum())
    print(f"{name}: {count} triangles, leaves out {int(gone.sum())} places of the skin and moves {moved}, {os.path.getsize(path) / 1e6:.1f} MB")


def closest(places, others):
    """How far the closest of some other places is from each, and which one that is."""
    tree = KDTree(len(others))
    for index, place in enumerate(others.tolist()):
        tree.insert(place, index)
    tree.balance()
    found = [tree.find(place) for place in places.tolist()]
    return np.array([it[2] for it in found], float), np.array([it[1] for it in found], int)


def ramp(value, low, high):
    share = np.clip((value - low) / (high - low), 0, 1)
    return share * share * (3 - 2 * share)
