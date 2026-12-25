"""Writes binary glTF, and reads the bones back out of it."""

import json
import struct

import numpy as np

from turns import mul, rot

KINDS = {1: "SCALAR", 2: "VEC2", 3: "VEC3", 4: "VEC4", 16: "MAT4"}
CODES = {"f": 5126, "I": 5125, "B": 5121, "H": 5123, "h": 5122}


class Glb:
    def __init__(self):
        self.bytes = bytearray()
        self.json = dict(asset=dict(version="2.0", generator="Terrain Studio"), scene=0)
        for name in ("scenes", "nodes", "meshes", "skins", "materials", "accessors", "bufferViews", "animations"):
            self.json[name] = []

    def view(self, data, target=None):
        self.bytes += b"\0" * (-len(self.bytes) % 4)
        view = dict(buffer=0, byteOffset=len(self.bytes), byteLength=len(data))
        if target:
            view["target"] = target
        self.bytes += data
        self.json["bufferViews"].append(view)
        return len(self.json["bufferViews"]) - 1

    def add(self, array, target=None, normalized=False):
        array = np.ascontiguousarray(array)
        width = 1 if array.ndim == 1 else array.shape[1]
        item = dict(
            bufferView=self.view(array.tobytes(), target),
            componentType=CODES[array.dtype.char],
            count=len(array),
            type=KINDS[width],
        )
        if normalized:
            item["normalized"] = True
        if array.dtype.char == "f":
            flat = array.reshape(len(array), -1)
            item["min"], item["max"] = flat.min(axis=0).tolist(), flat.max(axis=0).tolist()
        self.json["accessors"].append(item)
        return len(self.json["accessors"]) - 1

    def add_few(self, array):
        """Vectors that are zero nearly everywhere: only the others are written."""
        array = np.ascontiguousarray(array, "f4")
        # there has to be at least one
        those = np.nonzero(array.any(axis=1))[0] if array.any() else np.zeros(1, "i")
        item = dict(componentType=CODES["f"], count=len(array), type=KINDS[array.shape[1]])
        item["min"], item["max"] = array.min(axis=0).tolist(), array.max(axis=0).tolist()
        item["sparse"] = dict(
            count=len(those),
            indices=dict(bufferView=self.view(those.astype("I").tobytes()), componentType=CODES["I"]),
            values=dict(bufferView=self.view(array[those].tobytes())),
        )
        self.json["accessors"].append(item)
        return len(self.json["accessors"]) - 1

    def material(self, name, colour, roughness, picture=None):
        look = dict(baseColorFactor=[*colour, 1], metallicFactor=0, roughnessFactor=roughness)
        if picture is not None:
            look["baseColorTexture"] = dict(index=picture)
        self.json["materials"].append(dict(name=name, pbrMetallicRoughness=look, doubleSided=True))
        return len(self.json["materials"]) - 1

    def write(self, path):
        self.bytes += b"\0" * (-len(self.bytes) % 4)
        self.json["buffers"] = [dict(byteLength=len(self.bytes))]
        text = json.dumps({k: v for k, v in self.json.items() if v != []}, separators=(",", ":")).encode()
        text += b" " * (-len(text) % 4)
        whole = 12 + 8 + len(text) + 8 + len(self.bytes)
        with open(path, "wb") as file:
            file.write(struct.pack("<III", 0x46546C67, 2, whole))
            file.write(struct.pack("<II", len(text), 0x4E4F534A) + text)
            file.write(struct.pack("<II", len(self.bytes), 0x004E4942) + self.bytes)


class Skeleton:
    """The bones of a character from the file that the game reads: how they hang together,
    and where they are at rest."""

    def __init__(self, path):
        data = open(path, "rb").read()
        about = json.loads(data[20 : 20 + struct.unpack("<I", data[12:16])[0]])
        nodes, joints = about["nodes"], about["skins"][0]["joints"]
        above = {child: node for node in joints for child in nodes[node].get("children", [])}
        self.names = [nodes[it]["name"] for it in joints]
        self.index = {name: bone for bone, name in enumerate(self.names)}
        self.parents = [joints.index(above[it]) if it in above else -1 for it in joints]
        self.turns = np.array([nodes[it]["rotation"] for it in joints], "f8")
        self.places = np.array([nodes[it]["translation"] for it in joints], "f8")
        self.turn, self.place = np.zeros((len(joints), 4)), np.zeros((len(joints), 3))
        for bone, parent in enumerate(self.parents):
            if parent < 0:
                self.turn[bone], self.place[bone] = self.turns[bone], self.places[bone]
            else:
                self.turn[bone] = mul(self.turn[parent], self.turns[bone])
                self.place[bone] = self.place[parent] + rot(self.turn[parent], self.places[bone])

    def at(self, name):
        return self.place[self.index[name]]

    def way(self, start, end):
        """From one joint to another."""
        return self.at(end) - self.at(start)
