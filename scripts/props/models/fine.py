"""What the scripts beside this one build things with that look different at every point: worn wood, rust, wet
earth, cloth. shape.py is for what has a few plain paints.

Here every point has a colour of its own, how rough it is and how much of a metal. So a surface needs as many
points as its picture has pixels, one for each half of a millimetre or so, and whatever is a scratch, a crack
or a crumb can simply be there. Everything is in metres and in Blender's axes: z is up, the front looks along
-y. `Fine.save` writes the two files that bake.py takes: NAME.glb, which is only looked at, and NAME.low.glb,
which is drawn.
"""

import json
import os
import struct
import sys
import tempfile

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

DICE = np.random.default_rng(11)
WAYS = DICE.normal(size=(256, 3)).astype(np.float32)
WAYS /= np.linalg.norm(WAYS, axis=1)[:, None]
ORDER = DICE.permutation(256).astype(np.int32)
# So many steps from smooth to rough, and from no metal to all of it.
STEPS = 256


# ------------------------------------------------------------------------------------------------ patterns


def noise(at, size, seed=0):
    """Smooth hills and valleys between about -1 and 1, `size` metres across: one size, or one for each axis."""
    at = np.asarray(at, np.float32) / np.asarray(size, np.float32) + np.float32(seed * 17.31)
    cell = np.floor(at)
    inside = at - cell
    cell = cell.astype(np.int32)
    fade = inside * inside * inside * (inside * (inside * 6 - 15) + 10)
    total = np.zeros(at.shape[:-1], np.float32)
    for corner in range(8):
        step = np.array([corner >> 2 & 1, corner >> 1 & 1, corner & 1])
        number = 0
        for axis in range(3):
            number = ORDER[(number + cell[..., axis] + step[axis]) & 255]
        away = inside - step.astype(np.float32)
        share = np.prod(np.where(step, fade, 1 - fade), axis=-1)
        total += share * np.einsum("...i,...i", WAYS[number], away)
    return 1.6 * total


def clouds(at, size, octaves=5, seed=0, less=0.5):
    """Noise with smaller noise on it, and so on."""
    total, share, whole = 0.0, 1.0, 0.0
    for octave in range(octaves):
        total = total + share * noise(at, np.asarray(size) / 2.0**octave, seed + 3.7 * octave)
        whole += share * share
        share *= less
    return total / whole**0.5


def flat(u, v, w=0.0):
    """Places on a surface, for the patterns above."""
    u, v = np.broadcast_arrays(np.asarray(u, np.float32), np.asarray(v, np.float32))
    return np.stack([u, v, np.full_like(u, w)], -1)


def mixed(a, b, share):
    """From one colour or number to another."""
    a, b, share = (np.asarray(it, np.float32) for it in (a, b, share))
    if a.shape[-1:] == (3,) or b.shape[-1:] == (3,):
        share = share[..., None]
    return a + (b - a) * share


def lumps(u, v, size, seed=0):
    """Round lumps that lie side by side on a surface, from 0 between them to 1 on top, and a number for each."""
    u, v = np.asarray(u, np.float32) / size, np.asarray(v, np.float32) / size
    cell = np.floor(u).astype(np.int32), np.floor(v).astype(np.int32)
    nearest, own = np.full(u.shape, 9.0, np.float32), np.zeros(u.shape, np.int32)
    for i in (-1, 0, 1):
        for j in (-1, 0, 1):
            a, b = cell[0] + i, cell[1] + j
            number = ORDER[(ORDER[(ORDER[a & 255] + b) & 255] + seed) & 255]
            away = np.hypot(a + 0.5 + 0.9 * WAYS[number, 0] / 2 - u, b + 0.5 + 0.9 * WAYS[number, 1] / 2 - v)
            own = np.where(away < nearest, number, own)
            nearest = np.minimum(nearest, away)
    return np.sqrt(np.clip(1 - (nearest / 0.8) ** 2, 0, 1)), own / 255


def cells(at, size, seed=0):
    """Cells with straight borders, as creases in paper have them: about how far each place is from the nearest
    border, in sizes, and a number for its cell from 0 to 1."""
    at = np.asarray(at, np.float32) / np.asarray(size, np.float32)
    cell = np.floor(at).astype(np.int32)
    nearest, second, own = np.full(at.shape[:-1], 9.0, np.float32), np.full(at.shape[:-1], 9.0, np.float32), np.zeros(at.shape[:-1], np.int32)
    for step in np.ndindex(3, 3, 3):
        here = cell + (np.array(step) - 1)
        number = seed & 255
        for axis in range(3):
            number = ORDER[(number + here[..., axis]) & 255]
        away = np.linalg.norm(here + 0.5 + 0.42 * WAYS[number] - at, axis=-1)
        second = np.where(away < nearest, nearest, np.minimum(second, away))
        own = np.where(away < nearest, number, own)
        nearest = np.minimum(nearest, away)
    return (second - nearest) / 2, own / 255


# ------------------------------------------------------------------------------------------------ surfaces


def net(rows, across, closed=False):
    """The triangles of a net of points, which count along its rows. Seen from outside, points go to the right
    and rows go up. If it is closed, the last point of a row is beside its first one."""
    i, j = np.meshgrid(np.arange(rows - 1), np.arange(across if closed else across - 1), indexing="ij")
    a, b = i * across + j, i * across + (j + 1) % across
    return np.stack([a, b, b + across, a, b + across, a + across], -1).reshape(-1, 3)


def facing(points, faces):
    """Which way a surface looks at each of its points."""
    a, b, c = (points[faces[:, it]] for it in range(3))
    way = np.cross(b - a, c - a)
    corners = faces.T.ravel()
    out = np.stack([np.bincount(corners, np.tile(way[:, axis], 3), len(points)) for axis in range(3)], 1)
    return out / np.maximum(np.linalg.norm(out, axis=1), 1e-20)[:, None]


def along(line, closed=False):
    """For each point of a line which way it goes, and two ways across it that turn as little as possible."""
    line = np.asarray(line, float)
    way = np.roll(line, -1, 0) - np.roll(line, 1, 0) if closed else np.gradient(line, axis=0)
    way /= np.linalg.norm(way, axis=1)[:, None]
    side = np.cross(way[0], [0, 0, 1.0] if abs(way[0][2]) < 0.9 else [1.0, 0, 0])
    sides = []
    for on in way:
        side = side - on * side.dot(on)
        side = side / np.linalg.norm(side)
        sides.append(side)
    sides = np.array(sides)
    return way, sides, np.cross(way, sides)


def pipe(line, thick, around=12, closed=False):
    """The points of a pipe along a line, row by row, of one thickness or one for each point, and its triangles.
    Its ends are drawn together unless it is closed."""
    line = np.asarray(line, float)
    thick = np.broadcast_to(np.asarray(thick, float), len(line))
    _, side, other = along(line, closed)
    turn = np.linspace(0, 2 * np.pi, around, endpoint=False)
    ring = np.cos(turn)[None, :, None] * side[:, None] + np.sin(turn)[None, :, None] * other[:, None]
    rows = line[:, None] + thick[:, None, None] * ring
    if closed:
        rows = np.concatenate([rows, rows[:1]])
    else:
        rows = np.concatenate([np.repeat(line[:1, None], around, 1), rows, np.repeat(line[-1:, None], around, 1)])
    return rows.reshape(-1, 3), net(len(rows), around, True)


def grown(distance, low, high, grain):
    """The surface of a body: `distance` tells for any points how far they are outside of it, or below zero how
    far inside. Bodies that grow into each other are nothing but two such numbers mixed: see `joined`."""
    import openvdb

    low, high = np.asarray(low, float), np.asarray(high, float)
    axes = [np.arange(a, b + grain, grain, dtype=np.float32) for a, b in zip(low, high)]
    held = np.empty([len(it) for it in axes], np.float32)
    for start in range(0, len(axes[0]), 16):
        some = np.meshgrid(axes[0][start : start + 16], axes[1], axes[2], indexing="ij")
        held[start : start + 16] = np.clip(distance(*some), -3 * grain, 3 * grain)
    body = openvdb.FloatGrid(3 * grain)
    body.copyFromArray(held)
    points, squares = body.convertToQuads(isovalue=0.0)
    return points * grain + low, np.concatenate([squares[:, [0, 1, 2]], squares[:, [0, 2, 3]]]).astype(np.int64)


def joined(a, b, soft):
    """Two distances that become one body, with a round corner between them."""
    share = np.clip(0.5 + 0.5 * (b - a) / soft, 0, 1)
    return b + (a - b) * share - soft * share * (1 - share)


def fewer(points, faces, wanted):
    """The same surface with about so many triangles."""
    if len(faces) <= wanted:
        return points, faces
    mesh = bpy.data.meshes.new("fewer")
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co", np.asarray(points, np.float32).ravel())
    mesh.loops.add(len(faces) * 3)
    mesh.loops.foreach_set("vertex_index", np.asarray(faces, np.int32).ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(0, len(faces) * 3, 3, np.int32))
    mesh.update(calc_edges=True)
    thing = bpy.data.objects.new("fewer", mesh)
    bpy.context.collection.objects.link(thing)
    modifier = thing.modifiers.new("fewer", "DECIMATE")
    modifier.ratio, modifier.use_collapse_triangulate = wanted / len(faces), True
    plain = thing.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    plain.calc_loop_triangles()
    left, corners = np.empty(len(plain.vertices) * 3, np.float32), np.empty(len(plain.loop_triangles) * 3, np.int32)
    plain.vertices.foreach_get("co", left)
    plain.loop_triangles.foreach_get("vertices", corners)
    bpy.data.objects.remove(thing)
    bpy.data.meshes.remove(mesh)
    return left.reshape(-1, 3).astype(float), corners.reshape(-1, 3).astype(np.int64)


# ------------------------------------------------------------------------------------------------ the files


class Fine:
    """What a model is made of. Colours are numbers from 0 to 255, as one sees them."""

    def __init__(self):
        self.seen, self.drawn = [], []

    def add(self, points, faces, colour, rough, metal=0.0, drawn=None):
        """Colour, roughness and metal are one for all points or one for each. `drawn` is what the game draws of
        it: other points and triangles that lie in the same place, so many triangles, or False for nothing,
        because it is as good as painted on."""
        points = np.asarray(points, float).reshape(-1, 3)
        count = len(points)
        colour = np.broadcast_to(np.asarray(colour, np.float32).reshape(-1, 3), (count, 3))
        rough, metal = (np.broadcast_to(np.asarray(it, np.float32).reshape(-1), count) for it in (rough, metal))
        self.seen.append((points, np.asarray(faces), colour, rough, metal))
        if drawn is None:
            self.drawn.append((points, np.asarray(faces)))
        elif isinstance(drawn, int) and drawn:
            self.drawn.append(fewer(points, faces, drawn))
        elif drawn:
            self.drawn.append((np.asarray(drawn[0], float).reshape(-1, 3), np.asarray(drawn[1])))

    def save(self, path):
        """Writes both files, and prints what they measure."""
        for ending, parts in ((".glb", self.seen), (".low.glb", self.drawn)):
            points = np.concatenate([it[0] for it in parts])
            starts = np.cumsum([0] + [len(it[0]) for it in parts])
            faces = np.concatenate([it[1] + start for it, start in zip(parts, starts)])
            more = [np.concatenate([it[at] for it in parts]) for at in (2, 3, 4)] if ending == ".glb" else []
            file = os.path.splitext(path)[0] + ending
            write(file, points, faces, *more)
            print(f"  {os.path.basename(file)}: {len(faces)} triangles, from {points.min(0).round(4)} to {points.max(0).round(4)}", flush=True)


def chart():
    """A picture with every roughness from left to right, and every share of metal from top to bottom. A point
    has its place in it where its own two numbers are."""
    numbers = np.linspace(0, 1, STEPS, dtype=np.float32)
    pixels = np.ones((STEPS, STEPS, 4), np.float32)
    # Pictures begin at the bottom in Blender.
    pixels[:, :, 0], pixels[:, :, 1], pixels[:, :, 2] = 0, numbers[None, :], numbers[::-1, None]
    image = bpy.data.images.new("chart", STEPS, STEPS)
    image.colorspace_settings.name = "Non-Color"
    image.pixels.foreach_set(pixels.ravel())
    path = os.path.join(tempfile.mkdtemp(), "chart.png")
    image.filepath_raw, image.file_format = path, "PNG"
    image.save()
    with open(path, "rb") as file:
        return file.read()


def write(path, points, faces, colour=None, rough=None, metal=None):
    """A GLB file with one mesh."""
    game = lambda it: np.stack([it[:, 0], it[:, 2], -it[:, 1]], 1)
    blocks, views, entries, attributes = [], [], [], {}

    def block(data):
        data += b"\0" * (-len(data) % 4)
        views.append({"buffer": 0, "byteOffset": sum(map(len, blocks)), "byteLength": len(data)})
        blocks.append(data)
        return len(views) - 1

    def entry(name, numbers, kind="<f4", of=5126):
        numbers = np.ascontiguousarray(numbers, kind)
        shape = {1: "SCALAR", 2: "VEC2", 3: "VEC3"}[1 if numbers.ndim == 1 else numbers.shape[1]]
        about = {"bufferView": block(numbers.tobytes()), "componentType": of, "count": len(numbers), "type": shape}
        if name == "POSITION":
            about |= {"min": numbers.min(0).tolist(), "max": numbers.max(0).tolist()}
        entries.append(about)
        attributes[name] = len(entries) - 1

    entry("POSITION", game(points))
    entry("NORMAL", game(facing(points, faces)))
    part, model = {"attributes": attributes}, {}
    if colour is not None:
        share = np.clip(colour, 0, 255) / 255
        entry("COLOR_0", np.where(share <= 0.04045, share / 12.92, ((share + 0.055) / 1.055) ** 2.4))
        entry("TEXCOORD_0", (np.clip(np.stack([rough, metal], 1), 0, 1) * (STEPS - 1) + 0.5) / STEPS)
        part["material"] = 0
        look = {"pbrMetallicRoughness": {"metallicRoughnessTexture": {"index": 0}}, "doubleSided": True}
        model = {"materials": [look], "textures": [{"source": 0}], "images": [{"bufferView": block(chart()), "mimeType": "image/png"}]}
    entry("indices", faces.ravel(), "<u4", 5125)
    part["indices"] = attributes.pop("indices")
    model |= {
        "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"mesh": 0}], "meshes": [{"primitives": [part]}],
        "accessors": entries, "bufferViews": views, "buffers": [{"byteLength": sum(map(len, blocks))}],
    }
    words = json.dumps(model).encode()
    words += b" " * (-len(words) % 4)
    whole = 12 + 8 + len(words) + 8 + sum(map(len, blocks))
    with open(path, "wb") as file:
        file.write(struct.pack("<4sII", b"glTF", 2, whole) + struct.pack("<I4s", len(words), b"JSON") + words)
        file.write(struct.pack("<I4s", sum(map(len, blocks)), b"BIN\0"))
        for it in blocks:
            file.write(it)
