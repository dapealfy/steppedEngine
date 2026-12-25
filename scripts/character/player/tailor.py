"""Takes the blue shirt apart: its outside with collar and pocket, and its lining. Both are made anew of
triangles that are all about alike and are cut to the length he needs. The lining is a single layer
without anything on it; that is what hangs on him in drape.py, and the outside goes along with it.

    tailor.py

Reads clothes/shirt/mesh.npz, writes clothes/shirt/apart.npz. All measures are in the model's own unit:
the model is one high.
"""

import heapq
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.kdtree import KDTree

import show
from places import WORK

t0 = time.time()
# How long the sides of the triangles are.
LINING, OUTSIDE = 0.0125, 0.0088
# Where it is cut: the hem, and a place in the middle of the left sleeve's opening with the way out of it.
HEM = -0.331
SLEEVE, OUT = np.array([0.394, 0.0, 0.068]), np.array([0.52, 0.0, -0.854])
# Up to here it is buttoned.
CLOSED = 0.298
# Tripo's buttons are of all sizes and one sits beside the others. They are smoothed away; bands.py sews on new ones.
BUTTONS = [(0.009, 0.280), (0.003, 0.151), (0.001, 0.064), (-0.044, -0.021), (-0.002, -0.305), (-0.046, 0.368)]
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
Z = np.load(f'{WORK}/clothes/shirt/mesh.npz')
V, T = Z['V'].astype('f8'), Z['T']
# He looks along -y, and his left is at x.
V = np.stack([V[:, 1], -V[:, 0], V[:, 2]], 1)


def edges(T):
    return np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)


def even(x, k, E):
    n = len(x)
    x = x.reshape(n, -1)
    dg = np.maximum(np.bincount(E.ravel(), minlength=n), 1)
    for _ in range(k):
        x = 0.4 * x + 0.6 * np.stack(
            [np.bincount(E[:, 0], x[E[:, 1], c], n) + np.bincount(E[:, 1], x[E[:, 0], c], n) for c in range(x.shape[1])], 1
        ) / dg[:, None]
    return x


def together(m, E):
    """For each corner of `m` the first of those that hang together with it."""
    e = E[m[E[:, 0]] & m[E[:, 1]]]
    p = np.arange(len(m))
    while True:
        k = np.minimum(p[e[:, 0]], p[e[:, 1]])
        q = p.copy()
        np.minimum.at(q, e[:, 0], k)
        np.minimum.at(q, e[:, 1], k)
        q = q[q]
        if (q == p).all():
            return p
        p = q


def largest(m, E):
    p = together(m, E)
    return m & (p == np.bincount(p[m], minlength=len(m)).argmax())


def normals(p, t):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    return unit(np.stack([sum((np.bincount(t[:, a], f[:, c], len(p)) for a in range(3))) for c in range(3)], 1))


def only(V, T):
    """Without the corners that no triangle uses."""
    ids = np.unique(T)
    place = np.full(len(V), -1)
    place[ids] = np.arange(len(ids))
    return V[ids], place[T], ids


def thing(V, T):
    """A mesh in a scene of its own."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    me = bpy.data.meshes.new('shirt')
    me.from_pydata(V.tolist(), [], T.tolist())
    me.shade_smooth()
    o = bpy.data.objects.new('shirt', me)
    bpy.context.scene.collection.objects.link(o)
    bpy.context.view_layer.objects.active = o
    o.select_set(True)
    return o


def changed(o):
    """The mesh with its modifiers applied, as arrays."""
    me = o.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    me.calc_loop_triangles()
    v = np.empty(len(me.vertices) * 3, 'f')
    me.vertices.foreach_get('co', v)
    t = np.empty(len(me.loop_triangles) * 3, 'i4')
    me.loop_triangles.foreach_get('vertices', t)
    return v.reshape(-1, 3).astype('f8'), t.reshape(-1, 3)


def sky_seen(V, T, samples=48):
    """How much of the sky each corner sees."""
    o = thing(V, T)
    me, sc = o.data, bpy.context.scene
    sc.render.engine = 'CYCLES'
    sc.cycles.device = 'CPU'
    sc.cycles.samples = samples
    sc.world = bpy.data.worlds.new('w')
    sc.world.light_settings.distance = 3.0
    me.attributes.active_color = me.attributes.new('open', 'FLOAT_COLOR', 'POINT')
    me.materials.append(bpy.data.materials.new('m'))
    sc.render.bake.target = 'VERTEX_COLORS'
    bpy.ops.object.bake(type='AO')
    q = np.empty(len(V) * 4, 'f')
    me.attributes['open'].data.foreach_get('color', q)
    return q.reshape(-1, 4)[:, 0]


def lining_of(V, T):
    """Which corners belong to the lining. What is dark for certain and what is light for certain spreads
    until both meet, and they meet where the cloth is bent most: at its rims."""
    E = edges(T)
    n = len(V)
    sky = even(sky_seen(V, T), 3, E)[:, 0]
    N = unit(even(normals(V, T), 1, E))
    d = V[E[:, 0]] - V[E[:, 1]]
    c = ((N[E[:, 0]] - N[E[:, 1]]) * d).sum(1) / np.maximum((d**2).sum(1), 1e-12)
    bent = np.zeros(n)
    np.maximum.at(bent, E[:, 0], c)
    np.maximum.at(bent, E[:, 1], c)
    bent = np.maximum(even(bent, 2, E)[:, 0], 0)
    start = np.concatenate([[0], np.cumsum(np.bincount(E.ravel(), minlength=n))])
    order = np.argsort(np.concatenate([E[:, 0], E[:, 1]]), kind='stable')
    near = np.concatenate([E[:, 1], E[:, 0]])[order].tolist()
    start, height = start.tolist(), bent.tolist()
    dark, light = largest(sky < 0.25, E), largest(sky > 0.8, E)
    print('certain: lining', int(dark.sum()), 'outside', int(light.sum()), 'of', n, 'bent at the light 50/95 %', np.percentile(bent[light], [50, 95]).round(0))
    side = np.full(n, -1)
    side[dark], side[light] = 1, 0
    heap = [(height[k], int(k), int(side[k])) for k in np.nonzero(side >= 0)[0]]
    side[:] = -1
    side = side.tolist()
    heapq.heapify(heap)
    while heap:
        h, k, s = heapq.heappop(heap)
        if side[k] >= 0:
            continue
        side[k] = s
        for j in near[start[k]:start[k + 1]]:
            if side[j] < 0:
                heapq.heappush(heap, (max(h, height[j]), j, s))
    return np.array(side) == 1, sky


def cut(V, T, closed=None):
    """Shortens the hem and the sleeves, and closes the small holes. Below the height `closed` both halves
    of the front become one."""
    bm = bmesh.new()
    corners = [bm.verts.new(p) for p in V.tolist()]
    for a, b, c in T.tolist():
        bm.faces.new((corners[a], corners[b], corners[c]))
    all_of = lambda faces: list({v for f in faces for v in f.verts}) + list({e for f in faces for e in f.edges}) + list(faces)
    bmesh.ops.bisect_plane(bm, geom=all_of(bm.faces), plane_co=(0, 0, HEM), plane_no=(0, 0, -1), clear_outer=True)
    for sign in (1, -1):
        sleeve = [f for f in bm.faces if all(v.co.x * sign > 0.272 for v in f.verts)]
        bmesh.ops.bisect_plane(bm, geom=all_of(sleeve), plane_co=(SLEEVE[0] * sign, 0, SLEEVE[2]), plane_no=(OUT[0] * sign, 0, OUT[2]), clear_outer=True)
    bmesh.ops.holes_fill(bm, edges=[e for e in bm.edges if e.is_boundary], sides=90)
    if closed is not None:
        # down along one half and up along the other
        follow = {e.link_loops[0].link_loop_next.vert: e.link_loops[0].vert for e in bm.edges if e.is_boundary}
        low = min((v for v in follow if v.co.z > 0.2 and v.co.y < 0 and abs(v.co.x) < 0.1), key=lambda v: v.co.z)
        back = {b: a for a, b in follow.items()}
        gap = [low]
        while follow[gap[-1]].co.z < closed:
            gap.append(follow[gap[-1]])
        while back[gap[0]].co.z < closed:
            gap.insert(0, back[gap[0]])
        bm.faces.new(gap)
        places = [Vector(v.co) for v in gap]
    bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3])
    bm.verts.index_update()
    v = np.array([it.co[:] for it in bm.verts])
    t = np.array([[c.index for c in f.verts] for f in bm.faces])
    bm.free()
    E = edges(t)
    if closed is not None:
        # and the cloth lies flat there
        far = np.min([np.linalg.norm(v - np.array(p), axis=1) for p in places], 0)
        share = np.clip(1.6 - far / 0.02, 0, 1)[:, None]
        print('closed at the front from', round(min(p.z for p in places), 3), 'to', closed)
        for _ in range(60):
            v = v + share * (even(v, 1, E) - v)
    v, t, _ = only(v, t[largest(np.ones(len(v), bool), E)[t[:, 0]]])
    return v, t


def without_teeth(V, T, rounds):
    """Takes away what goes up and down from corner to corner, and nothing wider."""
    E = edges(T)
    rim, count = np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0, return_counts=True)
    free = np.ones((len(V), 1))
    free[np.unique(rim[count == 1])] = 0
    dg = np.maximum(np.bincount(E.ravel(), minlength=len(V)), 1)[:, None]
    mean = lambda x: np.stack([np.bincount(E[:, 0], x[E[:, 1], c], len(x)) + np.bincount(E[:, 1], x[E[:, 0], c], len(x)) for c in range(3)], 1) / dg
    for _ in range(rounds):
        V = V + 0.5 * free * (mean(V) - V)
        V = V - 0.53 * free * (mean(V) - V)
    return V


def evenly(V, T, side, rounds):
    """The same surface made of triangles whose sides are all about as long."""
    bm = bmesh.new()
    V, T, _ = only(V, T)
    corners = [bm.verts.new(p) for p in V.tolist()]
    for a, b, c in T.tolist():
        try:
            bm.faces.new((corners[a], corners[b], corners[c]))
        except ValueError:
            pass
    bm.normal_update()
    tree = BVHTree.FromPolygons(V.tolist(), T.tolist())
    for turn in range(rounds):
        long = [e for e in bm.edges if e.calc_length() > 1.35 * side]
        bmesh.ops.subdivide_edges(bm, edges=long, cuts=1)
        bmesh.ops.triangulate(bm, faces=[f for f in bm.faces if len(f.verts) > 3], quad_method='BEAUTY', ngon_method='BEAUTY')
        taken, short = set(), []
        for e in sorted((e for e in bm.edges if e.calc_length() < 0.72 * side), key=lambda e: e.calc_length()):
            a, b = e.verts
            if a.is_boundary != b.is_boundary or (a.is_boundary and not e.is_boundary):
                continue
            around = {v for it in (a, b) for f in it.link_faces for v in f.verts}
            if around & taken or len({x.other_vert(a) for x in a.link_edges} & {x.other_vert(b) for x in b.link_edges}) > 2:
                continue
            taken |= around
            short.append(e)
        bmesh.ops.collapse(bm, edges=short, uvs=False)
        bmesh.ops.beautify_fill(bm, faces=bm.faces[:], edges=[e for e in bm.edges if not e.is_boundary], method='ANGLE')
        bm.normal_update()
        for _ in range(2):
            moved = []
            for v in bm.verts:
                near = [e.other_vert(v) for e in v.link_edges if e.is_boundary or not v.is_boundary]
                if not near:
                    continue
                middle = sum((it.co for it in near), Vector()) / len(near)
                step = middle - v.co
                if not v.is_boundary:
                    step -= v.normal * step.dot(v.normal)
                moved.append((v, v.co + 0.5 * step))
            for v, to in moved:
                if v.is_boundary:
                    v.co = to
                    continue
                on = tree.find_nearest(to, 0.03)
                v.co = on[0] if on[0] is not None and on[1].dot(v.normal) > 0 else to
            bm.normal_update()
    lengths = np.array([e.calc_length() for e in bm.edges])
    print('   even', len(bm.verts), 'corners; sides 5/50/95 %', (np.percentile(lengths, [5, 50, 95]) / side).round(2), f'{time.time() - t0:.0f}s', flush=True)
    bm.verts.index_update()
    v = np.array([it.co[:] for it in bm.verts])
    t = np.array([[c.index for c in f.verts] for f in bm.faces])
    bm.free()
    return v, t


def fewer(V, T, count):
    o = thing(V, T)
    m = o.modifiers.new('m', 'DECIMATE')
    m.ratio = min(1.0, count / len(T))
    m.use_collapse_triangulate = True
    return changed(o)


# Where the shirt is buttoned there are hidden layers. As a solid made of small cubes it has none.
o = thing(V, T)
m = o.modifiers.new('m', 'REMESH')
m.mode = 'VOXEL'
m.voxel_size = 0.0040
m.adaptivity = 0
V, T = changed(o)
E = edges(T)
keep = largest(np.ones(len(V), bool), E)
V, T, _ = only(V, T[keep[T[:, 0]]])
V = even(V, 2, edges(T))
print('as a solid', len(V), 'corners', f'{time.time() - t0:.0f}s')
inside, sky = lining_of(V, T)
print('taken apart: lining', int(inside.sum()), 'outside', int((~inside).sum()), f'{time.time() - t0:.0f}s')
np.savez(f'{WORK}/clothes/shirt/solid.npz', V=V.astype('f4'), T=T.astype('i4'), inside=inside, sky=sky.astype('f4'))
V = V.copy()
E = edges(T)
for x, z in BUTTONS:
    m = (np.hypot(V[:, 0] - x, V[:, 2] - z) < 0.023) & (V[:, 1] < 0) & ~inside
    e = E[m[E[:, 0]] | m[E[:, 1]]]
    dg = np.bincount(e.ravel(), minlength=len(V))
    for _ in range(400):
        mean = np.stack([np.bincount(e[:, 0], V[e[:, 1], c], len(V)) + np.bincount(e[:, 1], V[e[:, 0], c], len(V)) for c in range(3)], 1)
        V[m] = mean[m] / dg[m, None]
# The outside goes on over the edge of the collar and a little way down inside it.
rim = (~inside) & (np.bincount(E[:, 0], inside[E[:, 1]], len(V)) + np.bincount(E[:, 1], inside[E[:, 0]], len(V)) > 0)
rim &= (V[:, 2] > 0.23) & (np.abs(V[:, 0]) < 0.17)
tree = KDTree(int(rim.sum()))
for k, p in enumerate(V[rim].tolist()):
    tree.insert(p, k)
tree.balance()
near = inside & (V[:, 2] > 0.20) & (np.abs(V[:, 0]) < 0.2)
near[near] = [tree.find(p)[2] < 0.042 for p in V[near].tolist()]
outside = ~inside | near
v, t = evenly(*fewer(*cut(*only(V, T[inside[T].all(1)])[:2], closed=CLOSED), 40000), LINING, 7)
u, tu = evenly(*fewer(*cut(*only(V, T[outside[T].all(1)])[:2]), 90000), OUTSIDE, 7)
u = without_teeth(u, tu, 8)
for name, a in (('lining', t), ('outside', tu)):
    _, c = np.unique(np.sort(np.concatenate([a[:, [0, 1]], a[:, [1, 2]], a[:, [2, 0]]]), 1), axis=0, return_counts=True)
    print(name, len(a), 'triangles; open edges', (c == 1).sum(), 'shared by 3+', (c > 2).sum())
np.savez(f'{WORK}/clothes/shirt/apart.npz', V=u, T=tu, v=v, t=t)
C = (0, 0, 0)
views = [('a', (0, -1, 0), C, 1.05, (900, 900)), ('b', (0, 1, 0), C, 1.05, (900, 900)), ('c', (0.2, -0.3, -1), C, 1.05, (900, 900)), ('d', (0, -0.6, 1), (0, 0, 0.3), 0.6, (900, 900))]
for name, part in (('lining', (v, t)), ('outside', (u, tu))):
    s = show.Studio()
    s.mesh(*part, (0.45, 0.5, 0.58), smooth=name == 'outside')
    s.shoot(name, views)
print(f'{time.time() - t0:.0f}s')
