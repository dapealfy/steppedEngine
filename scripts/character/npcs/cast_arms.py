"""Takes an arm of the player's character, whose fingers have bones of their own, over to the
skeletons that all others share, for the people of the story.

    Blender -b --factory-startup -P scripts/character/npcs/cast_arms.py -- CACHE

reads assets/people/kupang.glb and writes `CACHE/cast/arm.npz`: the left arm from below the shoulder
to the tips of the fingers, as it lies at rest on him, laid out flat for a picture. The right one is
its mirror image. cast_hands.py makes everybody's own arms from it.
"""

import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import surface as F

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
SIZE = (2048, 1024)
# Where the arm begins, on the way from the shoulder to the elbow.
BEGINS = 0.20
KINDS = {5126: "<f4", 5123: "<u2", 5125: "<u4", 5121: "u1"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


class Glb:
    """A file as glTF packs it, whose lists lie one after the other."""

    def __init__(self, path):
        with open(path, "rb") as file:
            data = file.read()
        length = struct.unpack("<I", data[12:16])[0]
        self.about, self.data = json.loads(data[20 : 20 + length]), data[28 + length :]

    def bytes(self, view):
        view = self.about["bufferViews"][view]
        at = view.get("byteOffset", 0)
        return self.data[at : at + view["byteLength"]]

    def list(self, index):
        it = self.about["accessors"][index]
        kind, wide = KINDS[it["componentType"]], WIDE[it["type"]]
        return np.frombuffer(self.bytes(it["bufferView"]), kind, it["count"] * wide, it.get("byteOffset", 0)).reshape(-1, wide)


def picture(data, folder):
    """The pixels of a picture that lies in a file, from its top left corner."""
    path = os.path.join(folder, "skin.png")
    with open(path, "wb") as file:
        file.write(data)
    image = bpy.data.images.load(path)
    wide, high = image.size
    pixels = np.empty(wide * high * 4, np.float32)
    image.pixels.foreach_get(pixels)
    os.remove(path)
    return np.clip(pixels.reshape(high, wide, 4)[::-1, :, :3] * 255.0 + 0.5, 0, 255).astype(np.uint8)


def main():
    cache = sys.argv[sys.argv.index("--") + 1]
    his = Glb(os.path.join(ROOT, "assets", "people", "kupang.glb"))
    skin, first = his.about["skins"][0], his.about["meshes"][0]["primitives"][0]
    names = [his.about["nodes"][it]["name"] for it in skin["joints"]]
    back = his.list(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float)
    joints = np.linalg.inv(back)[:, :3, 3]
    own = {name: his.list(it) for name, it in first["attributes"].items()}
    faces = his.list(first["indices"]).reshape(-1, 3).astype(int)
    # Along the seams of his picture each place comes twice.
    weld, once = F.welded(own["POSITION"], 1e-6)
    places = own["POSITION"][once].astype(float)
    weights = np.zeros((len(places), len(names)))
    for turn in range(4):
        np.add.at(weights, (np.arange(len(places)), own["JOINTS_0"][once, turn]), own["WEIGHTS_0"][once, turn])
    at = lambda name: joints[names.index(name)]
    arm = [it for it, name in enumerate(names) if name.startswith("Left") and ("Arm" in name or "Hand" in name)]
    along = at("LeftForeArm") - at("LeftArm")
    far = (places - at("LeftArm")) @ along / (along @ along)
    mine = (weights[:, arm].sum(1) > 0.5) & (far > BEGINS)
    kept = mine[weld[faces]].all(1)
    piece = F.together(weld[faces[kept]], len(places))
    largest = np.bincount(piece[weld[faces[kept]][:, 0]]).argmax()
    kept[np.flatnonzero(kept)[piece[weld[faces[kept]][:, 0]] != largest]] = False
    hold, tris = F.used(weld[faces[kept]], len(places))
    normals = np.zeros_like(places)
    np.add.at(normals, weld, own["NORMAL"].astype(float))
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
    rest = places[hold]
    hand = weights[hold][:, [it for it in arm if "Hand" in names[it]]].sum(1)
    # One sees the hand from close by, and what a sleeve covers hardly ever.
    larger = np.interp(hand[tris].mean(1), [0.0, 1.0], [1.0, 1.75]) * np.interp(far[hold][tris].mean(1), [0.45, 0.8], [0.55, 1.0])
    uv, pieces = F.flattened(rest, tris, SIZE, larger=larger, ways=((1, 0, 0), (-1, 0, 0)), least=200, smooth=30, gap=4.0, even=True)
    old = own["TEXCOORD_0"][faces[kept]].astype(np.float32)
    np.savez(
        os.path.join(cache, "cast", "arm.npz"), places=rest, faces=tris, normals=normals[hold], weights=weights[hold][:, arm], uv=uv, old=old,
        names=np.array([names[it] for it in arm]), joints=joints[arm], picture=picture(his.bytes(his.about["images"][0]["bufferView"]), cache),
        openness=own["COLOR_0"][once[hold], 0].astype(np.float32),
    )
    filled = F.areas(uv.reshape(-1, 2), np.arange(len(tris) * 3).reshape(-1, 3)).sum()
    print(f"an arm of {len(tris)} triangles in {pieces.max() + 1} pieces, which fill {filled:.2f} of its picture", flush=True)


if __name__ == "__main__":
    main()
