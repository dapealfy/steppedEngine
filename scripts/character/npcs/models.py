"""Reads the models that Tripo made, as plain lists of numbers.

Blender's importer unpacks them. Places come out as the game has them: y up, z ahead,
x to the left of whoever wears or is it, in the model's own unit (one is its height).
"""

import os
import sys

import numpy as np

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
DOWNLOADS = os.path.join(ROOT, "assets/downloads/npcs")

PEOPLE = [f"{origin}-{sex}-{hair}" for sex in "mf" for origin in ("eastasian", "southasian", "european", "african", "southeastasian") for hair in ("short", "medium", "long")]


class Model:
    """A surface with its picture. `uv` counts from the top left corner."""

    def __init__(self, places, normals, uv, faces, picture):
        self.places, self.normals, self.uv, self.faces, self.picture = places, normals, uv, faces, picture


def read(path):
    """One GLB file. Blender must be running."""
    import bpy

    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing)
    for group in (bpy.data.meshes, bpy.data.materials, bpy.data.images):
        for thing in list(group):
            group.remove(thing)
    bpy.ops.import_scene.gltf(filepath=path)
    thing = next(it for it in bpy.data.objects if it.type == "MESH")
    mesh = thing.data
    count = len(mesh.vertices)
    places = np.empty(count * 3, np.float32)
    mesh.vertices.foreach_get("co", places)
    places = places.reshape(-1, 3)
    turn = np.array(thing.matrix_world)
    places = places @ turn[:3, :3].T + turn[:3, 3]
    corners = np.empty(len(mesh.loops), np.int32)
    mesh.loops.foreach_get("vertex_index", corners)
    normals = np.empty(len(mesh.loops) * 3, np.float32)
    mesh.corner_normals.foreach_get("vector", normals)
    normals = normals.reshape(-1, 3) @ turn[:3, :3].T
    own = np.zeros((count, 3))
    np.add.at(own, corners, normals)
    uvs = np.empty(len(mesh.loops) * 2, np.float32)
    mesh.uv_layers[0].uv.foreach_get("vector", uvs)
    uv = np.zeros((count, 2), np.float32)
    uv[corners] = uvs.reshape(-1, 2)
    faces = corners.reshape(-1, 3)
    # Blender has z up. The model looked along x, which is where the game has z.
    turned = lambda it: np.stack([it[:, 1], it[:, 2], it[:, 0]], 1)
    own /= np.maximum(np.linalg.norm(own, axis=1, keepdims=True), 1e-9)
    image = next(iter(bpy.data.images))
    wide, high = image.size
    pixels = np.empty(wide * high * 4, np.float32)
    image.pixels.foreach_get(pixels)
    picture = np.clip(pixels.reshape(high, wide, 4)[::-1, :, :3] * 255.0 + 0.5, 0, 255).astype(np.uint8)
    return Model(turned(places), turned(own), np.stack([uv[:, 0], 1.0 - uv[:, 1]], 1), faces, picture)


def known(kind, name, cache):
    """The same, from a file in `cache` if it has been read before."""
    path = os.path.join(cache, f"{name}.npz")
    if not os.path.exists(path):
        os.makedirs(cache, exist_ok=True)
        it = read(os.path.join(DOWNLOADS, kind, f"{name}.glb"))
        np.savez(path, places=it.places.astype(np.float32), normals=it.normals.astype(np.float32), uv=it.uv, faces=it.faces.astype(np.int32), picture=it.picture)
    held = np.load(path)
    return Model(*(held[it] for it in ("places", "normals", "uv", "faces", "picture")))


if __name__ == "__main__":
    words = sys.argv[sys.argv.index("--") + 1 :]
    cache, part, parts = words[0], int(words[1]), int(words[2])
    files = [("people", it) for it in PEOPLE]
    files += [("outfits", it[:-4]) for it in sorted(os.listdir(os.path.join(DOWNLOADS, "outfits"))) if it.endswith(".glb")]
    for kind, name in files[part::parts]:
        it = known(kind, name, os.path.join(cache, kind))
        low, high = it.places.min(0), it.places.max(0)
        print(f"{name}: {len(it.places)} places, {len(it.faces)} faces, from {low.round(3)} to {high.round(3)}, picture {it.picture.shape}", flush=True)
