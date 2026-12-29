"""Makes a garment of fit.py that has a million faces as light as the others. Such a model is crumpled on its inside, and
some of it faces the wrong way, so a new skin is drawn around it, of which only the outside stays.

    Blender -b --factory-startup --python-exit-code 1 -P scripts/character/npcs/thin.py -- CACHE m-rider-jacket 26000

CACHE/fitted/NAME.npz gets about so many faces, and CACHE/NAME-dense.npz keeps what was there. Lengths are in shares of
how tall he is, as in fit.py.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh
import bpy
import numpy as np
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

import match as M
import surface as F
from basis import Basis
from fit import Skin

# How large the cells are in which cloth is looked for, and from how much of it in and around a cell on the new skin
# goes around it. That is so many cells away from the cloth.
CELL, LEVEL, AWAY = 0.0017, 0.15, 1.5
# So many ways out are tried from each face, so far. Where fewer of them than this share are open it is inside.
RAYS, FAR, OPEN = 10, 0.35, 0.3


def filled(places):
    """How much cloth is in and around each cell, and where the first cell is."""
    low = places.min(0) - 5 * CELL
    at = ((places - low) / CELL).astype(int)
    cloth = np.zeros(at.max(0) + 6, "f4")
    cloth[tuple(at.T)] = 1
    for _ in range(3):
        for axis in range(3):
            cloth = np.moveaxis(cloth, axis, 0)
            cloth[1:-1] = (cloth[:-2] + cloth[1:-1] + cloth[2:]) / 3
            cloth = np.moveaxis(cloth, 0, axis)
    return cloth, low + 0.5 * CELL


def around(cloth):
    """The skin around all that has more cloth than LEVEL, facing away from it: a place between each eight cells that it
    passes, in cells, and two faces for each pair of cells that it separates."""
    inside, size = cloth > LEVEL, np.array(cloth.shape)
    code = lambda it: np.ravel_multi_index(it.T, size)
    squares, crossed = [], []
    for axis in range(3):
        one = [slice(None)] * 3
        here, there = list(one), list(one)
        here[axis], there[axis] = slice(None, -1), slice(1, None)
        here, there = tuple(here), tuple(there)
        apart = inside[here] != inside[there]
        at, first, second = np.argwhere(apart), cloth[here][apart], cloth[there][apart]
        point = at.astype(float)
        point[:, axis] += (LEVEL - first) / (second - first)
        b, c = np.eye(3, dtype=int)[(axis + 1) % 3], np.eye(3, dtype=int)[(axis + 2) % 3]
        square = np.stack([code(at - b - c), code(at - c), code(at), code(at - b)], 1)
        squares.append(np.where((first > LEVEL)[:, None], square, square[:, ::-1]))
        crossed.append(np.repeat(point, 4, 0))
    squares, crossed = np.concatenate(squares), np.concatenate(crossed)
    # Each place is in the middle of all points where the skin passes between its cells.
    _, own, count = np.unique(squares.ravel(), return_inverse=True, return_counts=True)
    own = own.reshape(-1)
    places = np.stack([np.bincount(own, crossed[:, it]) for it in range(3)], 1) / count[:, None]
    squares = own.reshape(-1, 4)
    return places, np.concatenate([squares[:, [0, 1, 2]], squares[:, [0, 2, 3]]])


def lit(places, faces, body):
    """The share of all ways from each face that lead out of the garment, past his body."""
    trees = [BVHTree.FromPolygons(*(it.tolist() for it in one)) for one in ((places, faces), body)]
    middle, corners = places[faces].mean(1), places[faces]
    normals = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
    normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-12)
    index = np.arange(RAYS) + 0.5
    high, turn = np.sqrt(1 - index / RAYS), np.pi * (1 + 5**0.5) * index
    ways = np.stack([np.sqrt(1 - high**2) * np.cos(turn), np.sqrt(1 - high**2) * np.sin(turn), high], 1)
    aside = np.where(np.abs(normals[:, [0]]) < 0.7, [[1.0, 0.0, 0.0]], [[0.0, 1.0, 0.0]])
    first = np.cross(normals, aside)
    first /= np.maximum(np.linalg.norm(first, axis=1, keepdims=True), 1e-12)
    second = np.cross(normals, first)
    light = np.zeros(len(faces))
    for it, start in enumerate((middle + 0.0006 * normals).tolist()):
        there = (ways @ np.stack([first[it], second[it], normals[it]])).tolist()
        light[it] = sum(all(tree.ray_cast(start, way, FAR)[0] is None for tree in trees) for way in there) / RAYS
    # A face is as light as those around it.
    many = np.maximum(np.bincount(faces.ravel(), minlength=len(places)), 1)
    for _ in range(6):
        light = (np.bincount(faces.ravel(), np.repeat(light, 3), len(places)) / many)[faces].mean(1)
    return light


def outside(faces, light, count):
    """Which faces are the outside: the largest piece that light reaches, with what is dark in the middle of it."""
    seen = light > OPEN
    for kind in (False, True):
        some = np.flatnonzero(seen == kind)
        piece = F.together(faces[some], count)[faces[some, 0]]
        seen[some[piece != np.bincount(piece).argmax()]] = not kind
    return seen


def trimmed(places, faces, rounds=80):
    """The same with even edges, on which nothing hangs. What lies beside them goes along."""
    edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    code = lambda a, b: a * len(places) + b
    edges = edges[~np.isin(code(edges[:, 0], edges[:, 1]), code(edges[:, 1], edges[:, 0]))]
    ahead, behind = np.arange(len(places)), np.arange(len(places))
    ahead[edges[:, 0]], behind[edges[:, 1]] = edges[:, 1], edges[:, 0]
    rim, now = np.unique(edges), places.copy()
    for _ in range(rounds):
        now[rim] = 0.5 * now[rim] + 0.25 * (now[ahead[rim]] + now[behind[rim]])
    goes = now - places
    for _ in range(rounds // 8):
        goes = F.softened(goes, faces, 8)
        goes[rim] = (now - places)[rim]
    return places + goes


def tidied(thing, least):
    """Without crumbs of fewer places than `least` that hang on nothing, without the smallest faces of edges that have
    more than two, and with small holes closed."""
    net = bmesh.new()
    net.from_mesh(thing.data)
    many = {face for edge in net.edges if len(edge.link_faces) > 2 for face in sorted(edge.link_faces, key=lambda it: it.calc_area())[:-2]}
    bmesh.ops.delete(net, geom=list(many), context="FACES")
    left, crumbs = set(net.verts), []
    while left:
        whole = [left.pop()]
        for place in whole:
            near = {it for edge in place.link_edges for it in edge.verts} & left
            left -= near
            whole.extend(near)
        if len(whole) < least:
            crumbs += whole
    bmesh.ops.delete(net, geom=crumbs, context="VERTS")
    bmesh.ops.holes_fill(net, edges=[it for it in net.edges if it.is_boundary], sides=24)
    bmesh.ops.triangulate(net, faces=net.faces[:])
    net.to_mesh(thing.data)
    net.free()


def nearest(places, others):
    tree = KDTree(len(others))
    for index, place in enumerate(others.tolist()):
        tree.insert(place, index)
    tree.balance()
    return np.array([tree.find(place)[1] for place in places.tolist()])


def main():
    cache, name, count = sys.argv[sys.argv.index("--") + 1 :]
    path, keep = os.path.join(cache, "fitted", f"{name}.npz"), os.path.join(cache, f"{name}-dense.npz")
    if not os.path.exists(keep):
        os.rename(path, keep)
    held, body = dict(np.load(keep)), Skin(Basis(cache, "male" if name[0] == "m" else "female"))
    middle = held["places"][held["faces"]].mean(1)
    cloth, low = filled(np.concatenate([held["places"], middle]).astype(float))
    places, faces = around(cloth)
    places = low + CELL * places
    kept = outside(faces, lit(places, faces, (body.places, body.triangles)), len(places))
    print(f"{name}: {len(held['faces'])} faces, {len(faces)} of the skin around them, {int(kept.sum())} of those outside", flush=True)
    used, faces = F.used(faces[kept], len(places))
    places = F.softened(trimmed(places[used], faces), faces, 4)
    places -= AWAY * CELL * M.normals_of(places, faces)

    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(places.tolist(), [], faces.tolist())
    thing = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.objects.active = thing
    tidied(thing, 400)
    fewer = thing.modifiers.new("fewer", "DECIMATE")
    fewer.ratio, fewer.use_collapse_triangulate = min(int(count) / len(thing.data.polygons), 1), True
    bpy.ops.object.modifier_apply(modifier="fewer")
    tidied(thing, 60)
    mesh = thing.data
    mesh.calc_loop_triangles()
    now, tris = np.empty(len(mesh.vertices) * 3), np.empty(len(mesh.loop_triangles) * 3, np.int32)
    mesh.vertices.foreach_get("co", now)
    mesh.loop_triangles.foreach_get("vertices", tris)
    now, tris = now.reshape(-1, 3), tris.reshape(-1, 3)
    source = held["source"][3 * nearest(now[tris].mean(1), middle[::3])]
    np.savez(path, places=now.astype(held["places"].dtype), faces=tris.astype(held["faces"].dtype), outer=np.ones(len(now)), high=held["high"], source=source, floor=held["floor"])
    print(f"{name}: {len(tris)} faces are left")


if __name__ == "__main__":
    main()
