"""Reads the models of the people in the story and of what they wear, which Tripo made of two
million triangles each. Clothes become as coarse as all others are for fit.py and clothes.py. The
fine model stays beside that for its picture, which cast_cloth.py paints.

    Blender -b --factory-startup -P scripts/character/npcs/cast_thin.py -- CACHE bobby m-feather-shirt ...

writes `CACHE/cast/NAME-model.npz`, and for clothes `CACHE/outfits/NAME.npz`.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils.bvhtree import BVHTree

import models
import surface as F
from cast_flat import coarser
from match import normals_of

COUNT = 52_000
FILLED = ("m-feather-shirt",)
# What is made of a model that others wear in their own colours.
SAME = {"m-club-polo": "m-polo"}
# Tripo closed the openings of these with lids that bulge far into them: around which point each
# one lies, and how far away at most.
LIDS = {"m-watchman-shirt": (((0.0, 0.25, -0.01), 0.27), ((0.365, 0.04, 0.0), 0.13), ((-0.365, 0.04, 0.0), 0.13), ((0.0, -0.62, 0.0), 0.42))}


def no_filling(it):
    """Tripo has put something white into the open neck of a shirt. Skin shows there instead."""
    colour = F.Picture(it.picture).at(it.uv[it.faces].mean(1).astype(np.float32), np.ones(len(it.faces)))
    least, most = colour.min(1), colour.max(1)
    gone = (least > 0.30) & (least > 0.72 * most) & (it.places[it.faces].mean(1)[:, 2] > 0.0)
    # With whatever is pale along its edges.
    pale = (least > 0.10) & (least > 0.42 * most)
    own, first = F.welded(it.places)
    corners = own[it.faces]
    for _ in range(12):
        near = np.zeros(len(first), bool)
        near[corners[gone]] = True
        gone |= near[corners].any(1) & pale
    print(f"{int(gone.sum())} white triangles taken out")
    return F.used(it.faces[~gone], len(it.places))


def without_lids(places, faces, lids):
    """Clothes with their openings open. What is left of each lid beside its edge is the hem."""
    if not lids:
        return faces
    corners = places[faces]
    middles, ways = corners.mean(1), np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    ways /= np.maximum(np.linalg.norm(ways, axis=1, keepdims=True), 1e-15)
    lid = np.zeros(len(faces), bool)
    for middle, reach in lids:
        toward = np.array(middle) - middles
        far = np.linalg.norm(toward, axis=1)
        lid |= (far < reach) & (np.einsum("ij,ij->i", ways, toward) > 0.12 * far)
    cloth = BVHTree.FromPolygons(places.tolist(), faces[~lid].tolist())
    _, near = F.closest(cloth, middles[lid], 0.019)
    lid[lid] = near < 0
    return faces[~lid]


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    cache, names = words[0], words[1:]
    os.makedirs(os.path.join(cache, "cast"), exist_ok=True)
    for name in names:
        path = os.path.join(cache, "cast", f"{name}-model.npz")
        if name[1:2] != "-":
            # A head is only read here: it keeps all of its triangles.
            it = models.read(os.path.join(models.DOWNLOADS, "cast", f"{name}-head-1.glb"))
            np.savez(path, places=it.places.astype(np.float32), normals=it.normals.astype(np.float32), uv=it.uv, faces=it.faces.astype(np.int32), picture=it.picture)
            continue
        if not os.path.exists(path):
            it = models.read(os.path.join(models.DOWNLOADS, "outfits", f"{SAME.get(name, name)}.glb"))
            hold, faces = no_filling(it) if name in FILLED else (np.arange(len(it.places)), it.faces)
            np.savez(
                path, places=it.places[hold].astype(np.float32), normals=it.normals[hold].astype(np.float32), uv=it.uv[hold],
                faces=faces.astype(np.int32), picture=it.picture,
            )
        held = np.load(path)
        own, first = F.welded(held["places"])
        faces = own[held["faces"]]
        faces = faces[(faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 2] != faces[:, 0])]
        places = held["places"][first].astype(float)
        if len(faces) > COUNT:
            places, faces = coarser(places, faces, COUNT)
        faces = without_lids(places, faces, LIDS.get(name, ()))
        good = F.areas(places, faces) > 1e-9
        hold, faces = F.used(faces[good], len(places))
        places = places[hold]
        # Its own picture lies elsewhere now.
        np.savez(
            os.path.join(cache, "outfits", f"{name}.npz"), places=places.astype(np.float32), normals=normals_of(places, faces).astype(np.float32),
            uv=np.zeros((len(places), 2), np.float32), faces=faces.astype(np.int32), picture=np.zeros((4, 4, 3), np.uint8),
        )
        print(f"{name}: {len(held['faces'])} triangles, {len(faces)} left", flush=True)


if __name__ == "__main__":
    main()
