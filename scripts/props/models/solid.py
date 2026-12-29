"""Bodies of metal and plastic that are cut and joined like in a workshop, for the scripts beside this one.

A body is nothing but a number for every point of a grid: how far that is outside of it, or below zero how far
inside. Two of them are joined, cut out of each other and rounded with a few sums, and `Space.surface` makes
triangles of what is left. In here x is aside, y back and z up, all in millimetres, because one thinks of
such parts in millimetres.
"""

import os
import sys

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import facing  # noqa: E402
from shape import FONTS, smooth, through  # noqa: E402


def bent(points, steps=6, closed=False):
    """A smooth line through some points."""
    points = np.asarray(points, float)
    if closed:
        points = np.concatenate([points[-3:], points, points[:3]])
    lines = [through(np.arange(len(points)), points[:, axis]) for axis in range(points.shape[1])]
    first, last = (3, len(points) - 3) if closed else (0, len(points) - 1)
    fine = np.linspace(first, last, steps * (last - first) + 1)
    line = np.stack([it(fine) for it in lines], 1)
    return line[:-1] if closed else line


def field(u, v, outline):
    """How far points of a plane are outside of an outline: `u` and `v` are the places along its two axes."""
    line = np.asarray(outline, np.float32)
    u, v = np.meshgrid(u, v, indexing="ij")
    nearest, inside = np.full(u.shape, 1e9, np.float32), np.zeros(u.shape, bool)
    for a, b in zip(line, np.roll(line, -1, 0)):
        way = b - a
        long = float(way @ way)
        if long == 0:
            continue
        x, y = u - a[0], v - a[1]
        share = np.clip((x * way[0] + y * way[1]) / long, 0, 1)
        nearest = np.minimum(nearest, (x - share * way[0]) ** 2 + (y - share * way[1]) ** 2)
        crosses = (a[1] > v) != (b[1] > v)
        if way[1]:
            inside ^= crosses & (x < (v - a[1]) * way[0] / way[1])
    return np.where(inside, -1, 1).astype(np.float32) * np.sqrt(nearest)


def both(a, b, soft=0.0):
    """What two bodies share, with an edge between them that is so round."""
    if not soft:
        return np.maximum(a, b)
    share = np.clip(0.5 - 0.5 * (b - a) / soft, 0, 1)
    return b + (a - b) * share + soft * share * (1 - share)


def either(a, b, soft=0.0):
    """Two bodies that grow into each other, with a corner between them that is so round."""
    if not soft:
        return np.minimum(a, b)
    share = np.clip(0.5 + 0.5 * (b - a) / soft, 0, 1)
    return b + (a - b) * share - soft * share * (1 - share)


def less(a, b, soft=0.0):
    """What is left of the first one without the second."""
    return both(a, -b, soft)


def ribs(at, pitch, wide, edge=0.25):
    """Grooves that come again and again: 1 in the middle of each, and 0 between them."""
    return smooth(0.5 * wide + edge, 0.5 * wide - edge, np.abs((at + 0.5 * pitch) % pitch - 0.5 * pitch))


def checks(a, b, pitch):
    """Small pyramids, as they are cut into a grip: 1 at the top of each, and 0 in the lines between them."""
    ridge = lambda it: 1 - 2 * np.abs((it / pitch) % 1 - 0.5)
    lines = np.minimum(1 - ridge(a + b), 1 - ridge(a - b))
    return np.clip(1.35 * lines, 0, 1)


class Space:
    """A part of the world, a few slices of it at a time."""

    def __init__(self, low, high, grain):
        self.low, self.grain = np.asarray(low, np.float32), grain
        self.axes = [np.arange(a, b + grain, grain, dtype=np.float32) for a, b in zip(low, high)]
        self.flats, self.slice(0, 1)

    # What does not change from left to right is only worked out once.
    flats = None

    def slice(self, start, end):
        self.x = self.axes[0][start:end, None, None]
        self.y, self.z = self.axes[1][None, :, None], self.axes[2][None, None, :]

    def side(self, outline):
        """An outline as one sees it from the side: pairs of how far back and how far up."""
        self.flats = self.flats if self.flats is not None else {}
        key = np.asarray(outline, np.float32).tobytes()
        if key not in self.flats:
            self.flats[key] = field(self.axes[1], self.axes[2], outline)[None]
        return self.flats[key]

    def front(self, outline):
        """One as it is seen from the front: how far aside and how far up."""
        return field(self.x[:, 0, 0], self.axes[2], outline)[:, None]

    def above(self, outline):
        """One as it is seen from above: how far aside and how far back."""
        return field(self.x[:, 0, 0], self.axes[1], outline)[:, :, None]

    def plate(self, outline, half, round=0.6, aside=0.0):
        """A plate of that outline, seen from the side, which is twice `half` thick and has round edges."""
        flat = outline if isinstance(outline, np.ndarray) and outline.ndim == 3 else self.side(outline)
        a, b = flat + round, np.abs(self.x - aside) - (half - round)
        return np.minimum(np.maximum(a, b), 0) + np.hypot(np.maximum(a, 0), np.maximum(b, 0)) - round

    def rod(self, thick, along="y", at=(0.0, 0.0), ends=(-1e3, 1e3), round=0.3):
        """A round rod along an axis: where it is on the two others, and from where to where it goes."""
        own, one, two = {"x": (self.x, self.y, self.z), "y": (self.y, self.x, self.z), "z": (self.z, self.x, self.y)}[along]
        a = np.hypot(one - at[0], two - at[1]) - thick + round
        b = np.abs(own - 0.5 * (ends[0] + ends[1])) - 0.5 * (ends[1] - ends[0]) + round
        return np.minimum(np.maximum(a, b), 0) + np.hypot(np.maximum(a, 0), np.maximum(b, 0)) - round

    def box(self, low, high, round=0.3):
        parts = [np.abs(it - 0.5 * (a + b)) - 0.5 * (b - a) + round for it, a, b in zip((self.x, self.y, self.z), low, high)]
        out = np.sqrt(sum(np.maximum(it, 0) ** 2 for it in parts))
        return np.minimum(np.maximum(np.maximum(parts[0], parts[1]), parts[2]), 0) + out - round

    def word(self, text, start, high, side, font="texgyreheros-bold.otf"):
        """Where letters are on the left (1) or the right side (-1): below zero inside of them. `start` is where the
        text begins, how far back and how far up, as one reads it."""
        self.flats = self.flats if self.flats is not None else {}
        key = (text, start, high, side)
        if key not in self.flats:
            self.flats[key] = letters(self.axes[1], self.axes[2], text, start, high, side, font)[None]
        return self.flats[key] if self.x[0, 0, 0] * side > -1 or self.x[-1, 0, 0] * side > -1 else np.float32(9.0)

    def surface(self, body):
        """The triangles of a body, which is a function of this space."""
        import openvdb

        held = np.empty([len(it) for it in self.axes], np.float32)
        most = 3 * self.grain
        for start in range(0, len(self.axes[0]), 12):
            self.slice(start, start + 12)
            held[start : start + 12] = np.clip(body(self), -most, most)
        grid = openvdb.FloatGrid(most)
        grid.copyFromArray(held)
        points, squares = grid.convertToQuads(isovalue=0.0)
        return points * self.grain + self.low, np.concatenate([squares[:, [0, 1, 2]], squares[:, [0, 2, 3]]]).astype(np.int64)


def letters(y, z, text, start, high, side, font):
    """How far points of a side are outside of some letters."""
    curve = bpy.data.curves.new("letters", "FONT")
    curve.body, curve.font, curve.size, curve.resolution_u = text, bpy.data.fonts.load(os.path.join(FONTS, font)), 1.0, 4
    curve.fill_mode = "NONE"
    thing = bpy.data.objects.new("letters", curve)
    bpy.context.collection.objects.link(thing)
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    at = np.array([it.co[:2] for it in mesh.vertices], np.float32)
    edges = np.array([it.vertices[:] for it in mesh.edges])
    bpy.data.objects.remove(thing)
    at *= high / at[:, 1].max()
    at = np.stack([start[0] + side * at[:, 0], start[1] + at[:, 1]], 1)
    u, v = np.meshgrid(y, z, indexing="ij")
    out = np.full(u.shape, 9.0, np.float32)
    low, top = at.min(0) - 2, at.max(0) + 2
    i, j = [slice(*np.searchsorted(axis, (a, b))) for axis, a, b in zip((y, z), low, top)]
    u, v = u[i, j], v[i, j]
    nearest, inside = np.full(u.shape, 81.0, np.float32), np.zeros(u.shape, bool)
    for a, b in at[edges]:
        way = b - a
        x, y = u - a[0], v - a[1]
        share = np.clip((x * way[0] + y * way[1]) / max(float(way @ way), 1e-9), 0, 1)
        nearest = np.minimum(nearest, (x - share * way[0]) ** 2 + (y - share * way[1]) ** 2)
        if way[1]:
            inside ^= ((a[1] > v) != (b[1] > v)) & (x < (v - a[1]) * way[0] / way[1])
    out[i, j] = np.where(inside, -1, 1) * np.sqrt(nearest)
    return out


def edges(points, faces, wide):
    """How much every point lies on an edge, above zero, or in a corner, below it, in millimetres: how far it is off
    from the mean of what is around it, up to about `wide` millimetres away."""
    out = facing(points, faces)
    pairs = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    grain = np.median(np.linalg.norm(points[pairs[:20000, 0]] - points[pairs[:20000, 1]], axis=1))
    pairs = np.concatenate([pairs, pairs[:, ::-1]])
    many = np.maximum(np.bincount(pairs[:, 0], minlength=len(points)), 1)
    calm = points.astype(np.float64)
    for _ in range(max(int((wide / grain) ** 2), 4)):
        around = np.stack([np.bincount(pairs[:, 0], calm[pairs[:, 1], axis], len(points)) for axis in range(3)], 1) / many[:, None]
        calm += 0.6 * (around - calm)
    return np.einsum("ij,ij->i", points - calm, out), out
