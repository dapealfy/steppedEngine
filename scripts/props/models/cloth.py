"""Cloth for the models beside this one: flat pieces of it are cut out as triangles of one size, sewn together
and dropped onto something, and then made fine enough for a picture. What a point of a piece had for a place on
the flat pattern stays known, so that seams, stitches and zips can be drawn along its edges.
"""

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import delaunay_2d_cdt


def spaced(line, step, closed=True):
    """The same line with points that are evenly so far apart."""
    line = np.asarray(line, float)
    if closed:
        line = np.concatenate([line, line[:1]])
    way = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    count = max(int(round(way[-1] / step)), 3)
    at = np.linspace(0, way[-1], count + 1)[: count if closed else count + 1]
    return np.stack([np.interp(at, way, line[:, axis]) for axis in range(line.shape[1])], 1)


def curve(places, step):
    """A smooth line through some places, with points that are so far apart."""
    held = np.asarray(places, float)
    held = np.concatenate([[2 * held[0] - held[1]], held, [2 * held[-1] - held[-2]]])
    share = np.linspace(0, 1, 40, endpoint=False)[:, None]
    line = [0.5 * (2 * b + (c - a) * share + (2 * a - 5 * b + 4 * c - d) * share**2 + (3 * b - a - 3 * c + d) * share**3) for a, b, c, d in zip(held, held[1:], held[2:], held[3:])]
    return spaced(np.concatenate([*line, held[-2:-1]]), step, False)


def on_line(line, at, closed=True):
    """The places so far along a line."""
    line = np.concatenate([line, line[:1]]) if closed else np.asarray(line)
    way = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    at = np.asarray(at) % way[-1] if closed else at
    return np.stack([np.interp(at, way, line[:, axis]) for axis in range(line.shape[1])], -1)


def ribbon(line, lean, outline):
    """A band along a line. `lean` is how far it is turned around it, 0 where it lies flat, and `outline` its
    cross-section as pairs of across and up, for all points or for each. Both ends are closed."""
    line = np.asarray(line, float)
    way = np.gradient(line, axis=0)
    way /= np.linalg.norm(way, axis=1)[:, None]
    side = np.cross(way, [0, 0, 1.0])
    side /= np.maximum(np.linalg.norm(side, axis=1), 1e-9)[:, None]
    up = np.cross(side, way)
    c, s = (it(np.broadcast_to(lean, len(line)))[:, None] for it in (np.cos, np.sin))
    side, up = c * side + s * up, c * up - s * side
    outline = np.broadcast_to(outline, (len(line), *np.shape(outline)[-2:]))
    rows = line[:, None] + outline[..., :1] * side[:, None] + outline[..., 1:] * up[:, None]
    count = rows.shape[1]
    rows = np.concatenate([np.repeat(rows[:1].mean(1, keepdims=True), count, 1), rows, np.repeat(rows[-1:].mean(1, keepdims=True), count, 1)])
    i, j = np.meshgrid(np.arange(len(rows) - 1), np.arange(count), indexing="ij")
    a, b = i * count + j, i * count + (j + 1) % count
    points, faces = rows.reshape(-1, 3), np.stack([a, b, b + count, a, b + count, a + count], -1).reshape(-1, 3)
    return points, faces if volume(points, faces) > 0 else faces[:, ::-1]


def volume(points, faces):
    """More than nothing if the triangles of a closed body look outwards."""
    a, b, c = (points[faces[:, it]] for it in range(3))
    return (a * np.cross(b, c)).sum() / 6


def calmed(values, faces, times):
    """Every point takes the mean of its neighbours."""
    ends = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    ends = np.concatenate([ends, ends[:, ::-1]])
    near = np.maximum(np.bincount(ends[:, 0], minlength=len(values)), 1)[:, None]
    on = np.unique(faces)
    for _ in range(times):
        around = np.stack([np.bincount(ends[:, 0], values[ends[:, 1], axis], len(values)) for axis in range(values.shape[1])], 1) / near
        values = values.copy()
        values[on] = (values[on] + around[on]) / 2
    return values


def beside(points, border):
    """For each point how far it is from a closed line, and how far along that the nearest place is."""
    start, end = border, np.roll(border, -1, 0)
    way = end - start
    long = np.linalg.norm(way, axis=1)
    before = np.concatenate([[0], np.cumsum(long)[:-1]])
    away, along = np.empty(len(points)), np.empty(len(points))
    for some in np.array_split(np.arange(len(points)), len(points) // 20000 + 1):
        to = points[some, None] - start
        share = np.clip((to * way).sum(-1) / np.maximum(long, 1e-12) ** 2, 0, 1)
        far = np.linalg.norm(to - share[..., None] * way, axis=-1)
        best = far.argmin(1)
        here = np.arange(len(some))
        away[some], along[some] = far[here, best], before[best] + share[here, best] * long[best]
    return away, along


def inside(points, border):
    """Whether points lie within a closed line."""
    x, y = points[:, 0, None], points[:, 1, None]
    (a, b), (c, d) = border.T, np.roll(border, -1, 0).T
    crosses = ((b > y) != (d > y)) & (x < (c - a) * (y - b) / np.where(d == b, 1e-12, d - b) + a)
    return crosses.sum(1) % 2 == 1


def cut_out(border, step, lines=(), seed=1):
    """A flat piece of cloth: its points, those of its border and of any closed `lines` on it first, and its
    triangles, which turn left."""
    fixed = [border, *lines]
    dice = np.random.default_rng(seed)
    low, high = border.min(0), border.max(0)
    rows = np.arange(low[1], high[1], step * 0.866)
    grid = [np.stack([np.arange(low[0], high[0], step) + step * 0.5 * (n % 2), np.full(len(np.arange(low[0], high[0], step)), y)], 1) for n, y in enumerate(rows)]
    grid = np.concatenate(grid)
    grid = grid + dice.uniform(-0.16, 0.16, grid.shape) * step
    keep = inside(grid, border)
    for line in fixed:
        keep &= beside(grid, line)[0] > 0.62 * step
    points = np.concatenate([*fixed, grid[keep]])
    edges, first = [], 0
    for line in fixed:
        edges += [(first + it, first + (it + 1) % len(line)) for it in range(len(line))]
        first += len(line)
    _, _, faces, own, _, _ = delaunay_2d_cdt([Vector(it) for it in points.tolist()], edges, [], 0, 1e-7)
    own = np.array([it[0] for it in own])
    faces = own[np.array(faces)]
    a, b, c = (points[faces[:, it]] for it in range(3))
    area = np.cross(b - a, c - a)
    faces = np.where((area > 0)[:, None], faces, faces[:, ::-1])
    good = inside((a + b + c) / 3, border) & (np.abs(area) > 1e-10)
    return points, faces[good]


def where_on(flat, points, faces):
    """For places on a flat piece the triangle of each, and its three shares."""
    tree = BVHTree.FromPolygons(np.pad(points, ((0, 0), (0, 1))).tolist(), faces.tolist(), all_triangles=True)
    found = np.array([tree.find_nearest(Vector((*it, 0.0)))[2] for it in flat.tolist()])
    a, b, c = (points[faces[found, it]] for it in range(3))
    whole = np.cross(b - a, c - a)
    v, w = np.cross(flat - a, c - a) / whole, np.cross(b - a, flat - a) / whole
    shares = np.clip(np.stack([1 - v - w, v, w], 1), 0, 1)
    return faces[found], shares / shares.sum(1, keepdims=True)


def thing_of(name, points, faces):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(np.asarray(points, float).tolist(), [], np.asarray(faces).tolist())
    thing = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(thing)
    return thing


def solid(points, faces, thick=0.002, friction=12.0):
    """Something that cloth falls onto."""
    thing = thing_of("solid", points, faces)
    thing.modifiers.new("solid", "COLLISION")
    thing.collision.thickness_outer, thing.collision.thickness_inner = thick, 0.004
    thing.collision.cloth_friction, thing.collision.use_culling = friction, True
    return thing


def weigh(thing, name, weights):
    group = thing.vertex_groups.new(name=name)
    steps = np.round(np.clip(weights, 0, 1) * 20).astype(int)
    for step in range(1, 21):
        some = np.flatnonzero(steps == step)
        if len(some):
            group.add(some.tolist(), step / 20, "REPLACE")
    return name


def fallen(points, faces, frames, rest=None, pins=None, seams=None, stiff=None, less=0.0, more=0.0, bend=(4.0, 60.0), mass=0.004, squeeze=0.0, apart=0.0022, steps=9):
    """Lets cloth fall, for so many frames of a 24th of a second, onto whatever is `solid`. `rest` is the shape in
    which it has no folds, if that isn't the one it begins with. Where `pins` is 1 it stays where it is, where
    `seams` is 1 it is gathered by a share of `less`, everywhere else by `more`, and `stiff` goes from the first
    to the second number of `bend`. At first something may `squeeze` the air out of it."""
    thing = thing_of("cloth", points, faces)
    cloth = thing.modifiers.new("cloth", "CLOTH")
    how = cloth.settings
    if rest is not None:
        thing.shape_key_add(name="now")
        key = thing.shape_key_add(name="rest")
        key.data.foreach_set("co", np.asarray(rest, np.float32).ravel())
        key.value = 0.0
        how.rest_shape_key = key
    how.quality, how.mass, how.air_damping = steps, mass, 1.0
    how.tension_stiffness = how.compression_stiffness = 60.0
    how.shear_stiffness = 25.0
    how.tension_damping = how.compression_damping = how.shear_damping = 5.0
    how.bending_model, how.bending_damping = "ANGULAR", 0.05
    how.bending_stiffness, how.bending_stiffness_max = bend
    if stiff is not None:
        how.vertex_group_bending = weigh(thing, "stiff", stiff)
    if pins is not None:
        how.vertex_group_mass = weigh(thing, "pins", pins)
    how.shrink_min = more
    if seams is not None:
        how.vertex_group_shrink, how.shrink_max = weigh(thing, "seams", seams), less
    if squeeze:
        how.use_pressure = True
        for frame, force in ((1, 0), (6, -squeeze), (frames // 2, -squeeze), (frames * 2 // 3, 0)):
            how.uniform_pressure_force = force
            how.keyframe_insert("uniform_pressure_force", frame=frame)
    meets = cloth.collision_settings
    meets.collision_quality, meets.distance_min, meets.friction = 4, 0.001, 8.0
    meets.use_self_collision, meets.self_distance_min, meets.self_friction = True, apart, 6.0
    scene = bpy.context.scene
    cloth.point_cache.frame_start, cloth.point_cache.frame_end = 1, frames + 1
    scene.frame_start, scene.frame_end = 1, frames + 1
    before = None
    for frame in range(1, frames + 2):
        scene.frame_set(frame)
        if frame in (2, frames // 2, frames, frames + 1):
            now = places(thing)
            if before is not None:
                print(f"  frame {frame}: moves {1000 * np.linalg.norm(now - before, axis=1).max() / max(frame - last, 1):.2f} mm a frame", flush=True)
            before, last = now, frame
    return before


def places(thing):
    """Where the points of something are at this moment."""
    mesh = thing.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    held = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", held)
    return held.reshape(-1, 3).astype(float)


def split(points, faces, values, which=None):
    """The same surface with four triangles for each one, and rounder. Its border stays a line of its own, so
    that two pieces which share it still fit together. `values` are more numbers for each point, which only lie
    in the middle of their neighbours'. `which` says which triangles are worth it, or all."""
    rest = None
    if which is not None:
        rest, faces = faces[~which], faces[which]
    count = len(points)
    edges = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
    key, first, own, uses = np.unique(edges[:, 0] * count + edges[:, 1], return_index=True, return_inverse=True, return_counts=True)
    own, ends = own.reshape(-1), edges[first]
    border = uses == 1
    opposite = np.concatenate([faces[:, 2], faces[:, 0], faces[:, 1]])
    total = lambda index, what, size: np.stack([np.bincount(index, what[:, axis], size) for axis in range(what.shape[1])], 1)
    across = total(own, points[opposite], len(key))
    middle = (points[ends[:, 0]] + points[ends[:, 1]]) / 2
    fresh = np.where(border[:, None], middle, 0.75 * middle + 0.125 * across)
    moved = points
    if which is None:
        near = np.bincount(ends.ravel(), minlength=count)
        around = total(ends[:, 0], points[ends[:, 1]], count) + total(ends[:, 1], points[ends[:, 0]], count)
        share = np.where(near == 3, 3 / 16, 3 / (8 * np.maximum(near, 1)))
        moved = (1 - near * share)[:, None] * points + share[:, None] * around
        line = ends[border]
        on = np.zeros(count, bool)
        on[line.ravel()] = True
        along = total(line[:, 0], points[line[:, 1]], count) + total(line[:, 1], points[line[:, 0]], count)
        moved = np.where(on[:, None], 0.75 * points + 0.125 * along, moved)
        moved = np.where((near == 0)[:, None], points, moved)
    a, b, c = faces.T
    ab, bc, ca = (count + it for it in own.reshape(3, -1))
    new = np.concatenate([np.stack(it, 1) for it in ((a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca))])
    if rest is not None:
        new = np.concatenate([new, rest])
    return np.concatenate([moved, fresh]), new, np.concatenate([values, (values[ends[:, 0]] + values[ends[:, 1]]) / 2])
