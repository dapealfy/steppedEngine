"""Writes the hand, the phone and its glass into one binary glTF."""

import json
import os
import struct

import numpy as np

KINDS = {1: "SCALAR", 2: "VEC2", 3: "VEC3", 4: "VEC4"}
CODES = {"f": 5126, "I": 5125, "B": 5121, "H": 5123}


class File:
    def __init__(self):
        self.bytes = bytearray()
        self.json = dict(asset=dict(version="2.0", generator="scripts/character/phone-hand"), scene=0, scenes=[dict(nodes=[])])
        for name in ("nodes", "meshes", "materials", "textures", "images", "samplers", "accessors", "bufferViews"):
            self.json[name] = []

    def view(self, data, target=None):
        self.bytes += b"\0" * (-len(self.bytes) % 4)
        view = dict(buffer=0, byteOffset=len(self.bytes), byteLength=len(data))
        if target:
            view["target"] = target
        self.bytes += data
        self.json["bufferViews"].append(view)
        return len(self.json["bufferViews"]) - 1

    def list(self, values, kind, target=34962, normalized=False):
        values = np.ascontiguousarray(values, kind)
        item = dict(
            bufferView=self.view(values.tobytes(), target), componentType=CODES[values.dtype.char], count=len(values),
            type=KINDS[1 if values.ndim == 1 else values.shape[1]],
        )
        if normalized:
            item["normalized"] = True
        if values.dtype.char == "f":
            flat = values.reshape(len(values), -1)
            item["min"], item["max"] = flat.min(0).tolist(), flat.max(0).tolist()
        self.json["accessors"].append(item)
        return len(self.json["accessors"]) - 1

    def few(self, values):
        """Vectors that are zero nearly everywhere: only the others are written."""
        values = np.ascontiguousarray(values, "f4")
        those = np.flatnonzero((values != 0.0).any(1))
        if not len(those):
            those = np.zeros(1, int)
        item = dict(componentType=CODES["f"], count=len(values), type="VEC3", min=values.min(0).tolist(), max=values.max(0).tolist())
        item["sparse"] = dict(
            count=len(those), indices=dict(bufferView=self.view(those.astype("<u4").tobytes()), componentType=CODES["I"]),
            values=dict(bufferView=self.view(values[those].tobytes())),
        )
        self.json["accessors"].append(item)
        return len(self.json["accessors"]) - 1

    def picture(self, path):
        with open(path, "rb") as file:
            data = file.read()
        kind = "image/png" if data[:4] == b"\x89PNG" else "image/jpeg"
        if not self.json["samplers"]:
            self.json["samplers"].append(dict(magFilter=9729, minFilter=9987, wrapS=33071, wrapT=33071))
        self.json["images"].append(dict(bufferView=self.view(data), mimeType=kind, name=os.path.splitext(os.path.basename(path))[0]))
        self.json["textures"].append(dict(source=len(self.json["images"]) - 1, sampler=0))
        return len(self.json["textures"]) - 1

    def mesh(self, name, lists, triangles, material, targets=None):
        """`lists` are the numbers of each corner under the names that glTF has for them, `targets` the
        moves of the corners and of their normals under the names of the shapes."""
        attributes = {}
        for key, values in lists.items():
            if key == "COLOR_0":
                attributes[key] = self.list(np.clip(np.round(np.asarray(values) * 255.0), 0, 255), "u1", normalized=True)
            else:
                attributes[key] = self.list(values, "f4")
        primitive = dict(attributes=attributes, indices=self.list(np.asarray(triangles).reshape(-1), "<u4", 34963), material=material, mode=4)
        item = dict(name=name, primitives=[primitive])
        if targets:
            primitive["targets"] = [dict(POSITION=self.few(moves), NORMAL=self.few(turns)) for moves, turns in targets.values()]
            item["weights"] = [0.0] * len(targets)
            item["extras"] = dict(targetNames=list(targets))
        self.json["meshes"].append(item)
        self.json["nodes"].append(dict(name=name, mesh=len(self.json["meshes"]) - 1))
        self.json["scenes"][0]["nodes"].append(len(self.json["nodes"]) - 1)

    def material(self, name, **look):
        self.json["materials"].append(dict(name=name, **look))
        return len(self.json["materials"]) - 1

    def write(self, path):
        """Under another name first, so that nobody ever reads half a file."""
        self.bytes += b"\0" * (-len(self.bytes) % 4)
        self.json["buffers"] = [dict(byteLength=len(self.bytes))]
        text = json.dumps({key: it for key, it in self.json.items() if it != []}, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        with open(path + ".part", "wb") as file:
            file.write(struct.pack("<III", 0x46546C67, 2, 28 + len(text) + len(self.bytes)))
            file.write(struct.pack("<II", len(text), 0x4E4F534A) + text)
            file.write(struct.pack("<II", len(self.bytes), 0x004E4942) + self.bytes)
        os.replace(path + ".part", path)


def tangents(places, normals, uv, triangles):
    """For each corner the way along the surface in which u grows, and the side on which v shrinks: green
    in a picture of bumps points up in the picture, as OpenGL has it."""
    a, b, c = (places[triangles[:, it]] for it in range(3))
    p, q, r = (uv[triangles[:, it]] for it in range(3))
    d1, d2, e1, e2 = q - p, r - p, b - a, c - a
    whole = d1[:, 0] * d2[:, 1] - d1[:, 1] * d2[:, 0]
    whole = np.where(np.abs(whole) < 1e-14, 1e-14, whole)[:, None]
    along = (e1 * d2[:, 1:] - e2 * d1[:, 1:]) / whole
    up = -(e2 * d1[:, :1] - e1 * d2[:, :1]) / whole
    unit = lambda it: it / np.maximum(np.linalg.norm(it, axis=-1, keepdims=True), 1e-12)
    along, up = unit(along), unit(up)
    total, above = np.zeros_like(places), np.zeros_like(places)
    for it in range(3):
        x, y, z = (places[triangles[:, (it + k) % 3]] for k in range(3))
        angle = np.arccos(np.clip((unit(y - x) * unit(z - x)).sum(1), -1.0, 1.0))[:, None]
        for axis in range(3):
            total[:, axis] += np.bincount(triangles[:, it], (along * angle)[:, axis], len(places))
            above[:, axis] += np.bincount(triangles[:, it], (up * angle)[:, axis], len(places))
    total = unit(total - normals * (total * normals).sum(1, keepdims=True))
    side = np.where((np.cross(normals, total) * above).sum(1) < 0.0, -1.0, 1.0)
    return np.concatenate([total, side[:, None]], 1)
