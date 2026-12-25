"""Makes hair, ears and caps of the people in the story coarse enough for the game, and lays them
and their faces out flat for their pictures.

    Blender -b --factory-startup -P scripts/character/npcs/cast_flat.py -- CACHE bobby udin ...

reads `CACHE/cast/NAME-mould.npz`, which cast_heads.py has written, and writes `NAME-flat.npz`.
"""

import os
import sys
import time
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import surface as F
from match import normals_of

# Pixels of the picture, and so many triangles for all but the face.
SIZE = (2048, 1024)
REST = 21_000
# Pieces of hair with fewer triangles are left out where hair has a number of its own.
CRUMB = 60
# What faces each of these ways makes up a piece of the picture.
WAYS = ((0, 0, 1), (0, 0, -1), (1, 0, 0), (-1, 0, 0), (0, 1, 0.2))


def coarser(places, faces, count):
    """The same surface with so many triangles."""
    mesh = bpy.data.meshes.new("rest")
    mesh.vertices.add(len(places))
    mesh.vertices.foreach_set("co", places.astype(np.float32).ravel())
    mesh.loops.add(len(faces) * 3)
    mesh.loops.foreach_set("vertex_index", faces.astype(np.int32).ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(0, len(faces) * 3, 3, dtype=np.int32))
    mesh.update(calc_edges=True)
    thing = bpy.data.objects.new("rest", mesh)
    bpy.context.scene.collection.objects.link(thing)
    fewer = thing.modifiers.new("fewer", "DECIMATE")
    fewer.ratio = count / len(faces)
    fewer.use_collapse_triangulate = True
    done = thing.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    done.calc_loop_triangles()
    at = np.empty(len(done.vertices) * 3, np.float32)
    done.vertices.foreach_get("co", at)
    corners = np.empty(len(done.loop_triangles) * 3, np.int32)
    done.loop_triangles.foreach_get("vertices", corners)
    bpy.data.objects.remove(thing)
    bpy.data.meshes.remove(mesh)
    return at.reshape(-1, 3).astype(float), corners.reshape(-1, 3)


def apart(places, faces):
    """The same surface, but where it only touches itself, in a corner or along an edge, each side has corners of
    its own: with more than two faces at an edge nothing around it could get coarser."""
    # The corners of all faces, joined across the edges that two of them share.
    slots = np.arange(3 * len(faces)).reshape(-1, 3)
    from_, to = np.concatenate([slots[:, [0, 1]], slots[:, [1, 2]], slots[:, [2, 0]]]).T
    corner = faces.ravel()
    turned = corner[from_] > corner[to]
    low, high = np.where(turned, to, from_), np.where(turned, from_, to)
    key = corner[low].astype(np.int64) * len(places) + corner[high]
    order = np.argsort(key, kind="stable")
    key, low, high = key[order], low[order], high[order]
    begin = np.flatnonzero(np.concatenate([[True], key[1:] != key[:-1]]))
    many = np.diff(np.concatenate([begin, [len(key)]]))
    pairs = [begin[many == 2][:, None] + [0, 1]]
    # Four of them belong together two by two: those that have the inside between them.
    four = begin[many == 4][:, None] + np.arange(4)
    if len(four):
        a, b = low[four], high[four]
        third = 3 * (a // 3) + 3 - a % 3 - b % 3
        ahead = places[corner[b]] - places[corner[a]]
        ahead = ahead / np.linalg.norm(ahead, axis=2, keepdims=True)
        aside = places[corner[third]] - places[corner[a]]
        aside = aside - (aside * ahead).sum(2, keepdims=True) * ahead
        x = aside[:, :1] / np.linalg.norm(aside[:, :1], axis=2, keepdims=True)
        turn = np.arctan2((aside * np.cross(ahead, x)).sum(2), (aside * x).sum(2)) % (2.0 * np.pi)
        around = np.argsort(turn, 1)
        four = np.take_along_axis(four, around, 1)
        # Whether a face lies before the inside, going around the edge.
        before = np.take_along_axis((a % 3 + 1) % 3 != b % 3, around, 1)
        four = np.where(before[:, :1], four, np.roll(four, -1, 1))
        pairs += [four[:, :2], four[:, 2:]]
    pairs = np.concatenate(pairs)
    joined = np.concatenate([low[pairs], high[pairs]])
    label = F.together(joined[:, [0, 1, 1]], len(corner))
    kept, own = np.unique(label, return_inverse=True)
    places, faces = places[corner[kept]], own.reshape(-1, 3)
    # Nobody sees crumbs, but each of them would need triangles and a place in the picture.
    piece = F.together(faces, len(places))[faces[:, 0]]
    hold, faces = F.used(faces[np.bincount(piece)[piece] >= CRUMB], len(places))
    return places[hold], faces


def once(path, places, faces, count):
    """The same, but only if it was not done for this surface before: it takes long."""
    key = f"{zlib.crc32(places.tobytes())} {zlib.crc32(faces.tobytes())} {count}"
    if os.path.exists(path):
        held = np.load(path)
        if str(held["key"]) == key:
            return held["places"], held["faces"]
    places, faces = coarser(places, faces, count)
    np.savez(path, places=places, faces=faces, key=key)
    return places, faces


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    cache, names = words[0], words[1:]
    for name in names:
        began = time.perf_counter()
        held = np.load(os.path.join(cache, "cast", f"{name}-mould.npz"))
        sheet, faces, kind = held["sheet"], held["faces"], held["kind"]
        # Along the seams of its picture each place comes twice. Thinned like that, slits would open there.
        weld, first = F.welded(held["rest"], 1e-6)
        rest, tris = held["rest"][first], weld[held["rest_faces"]]
        tris = tris[(tris != np.roll(tris, 1, 1)).all(1)]
        counts = held["counts"] if "counts" in held else []
        if len(counts):
            # Hair of many fine points would use up what the skin beside it needs.
            hair, pieces = held["hair"][first][tris].all(1), []
            for index, chosen in enumerate((~hair, hair)):
                hold, own = F.used(tris[chosen], len(rest))
                pieces.append(once(os.path.join(cache, "cast", f"{name}-rest-{index}.npz"), *apart(rest[hold], own), int(counts[index])))
                print(f"{name}: {len(own)} triangles of {('skin', 'hair')[index]} became {len(pieces[-1][1])}", flush=True)
            rest = np.concatenate([it[0] for it in pieces])
            tris = np.concatenate([pieces[0][1], pieces[1][1] + len(pieces[0][0])])
        else:
            rest, tris = once(os.path.join(cache, "cast", f"{name}-rest.npz"), rest, tris, REST)
        print(f"{name}: thinned after {time.perf_counter() - began:.0f} s", flush=True)
        good = F.areas(rest, tris) > 1e-11
        hold, tris = F.used(tris[good], len(rest))
        rest = rest[hold]
        # What lies inside of the mouth and behind the lids gets pieces of its own.
        hidden = kind == 2
        own, inner = F.used(faces[hidden], len(sheet))
        places = np.concatenate([sheet, sheet[own], rest])
        whole = np.concatenate([faces[~hidden], inner + len(sheet), tris + len(sheet) + len(own)])
        part = np.concatenate([kind[~hidden], np.full(len(inner), 2), np.full(len(tris), 3)])
        # The face is painted the largest, and what nobody sees hardly at all.
        larger = np.choose(part, [1.9, 1.05, 0.55, 0.95])
        uv, piece = F.flattened(places, whole, SIZE, larger=larger, ways=WAYS, set_apart=part == 0, least=90, smooth=24, gap=3.0, even=True)
        np.savez(
            os.path.join(cache, "cast", f"{name}-flat.npz"), places=places, faces=whole, part=part, uv=uv, piece=piece,
            of=np.concatenate([np.arange(len(sheet)), own, np.full(len(rest), -1)]), normals=normals_of(places, whole),
        )
        filled = F.areas(uv.reshape(-1, 2), np.arange(len(whole) * 3).reshape(-1, 3))
        print(f"{name}: {len(tris)} triangles beside {(~hidden).sum()} of the face, {piece.max() + 1} pieces fill {filled.sum():.2f}, the face {filled[part == 0].sum():.2f}", flush=True)


if __name__ == "__main__":
    main()
