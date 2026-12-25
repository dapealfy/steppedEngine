"""What the scripts beside this one build their models with, by hand, inside of Blender: surfaces through
rows of points, turned bodies, pipes, letters, and a palette of paints.

Everything is in metres and in Blender's axes: z is up, and the front looks along -y. Every script writes
two files, as bake.py takes them: NAME.glb with every line and letter on it, which is only looked at, and
NAME.low.glb, which is drawn. What is only painted on, as thin as a sheet, goes into the first one alone.
"""

import math
import os
import sys

import bmesh
import bpy
import numpy as np

FONTS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../crates/app/fonts")


def smooth(low, high, it):
    """From 0 to 1 while `it` goes from `low` to `high`, softly at both ends."""
    it = np.clip((np.asarray(it, float) - low) / (high - low), 0, 1)
    return it * it * (3 - 2 * it)


def through(places, values):
    """A smooth line through some values that never swings over them, as a function."""
    x, y = np.asarray(places, float), np.asarray(values, float)
    step = np.diff(x)
    slope = np.diff(y) / step
    inner = np.zeros(len(x))
    same = slope[1:] * slope[:-1] > 0
    one, two = 2 * step[1:] + step[:-1], step[1:] + 2 * step[:-1]
    with np.errstate(divide="ignore", invalid="ignore"):
        inner[1:-1] = np.where(same, (one + two) / (one / slope[:-1] + two / slope[1:]), 0)
    inner[0], inner[-1] = slope[0], slope[-1]

    def at(it):
        it = np.clip(np.asarray(it, float), x[0], x[-1])
        index = np.clip(np.searchsorted(x, it, "right") - 1, 0, len(step) - 1)
        t, h = (it - x[index]) / step[index], step[index]
        a, b, c, d = 2 * t**3 - 3 * t**2 + 1, t**3 - 2 * t**2 + t, 3 * t**2 - 2 * t**3, t**3 - t**2
        return a * y[index] + b * h * inner[index] + c * y[index + 1] + d * h * inner[index + 1]

    return at


class Model:
    """`palette` has for each name of a paint its colour from 0 to 255, how rough it is, and how much of a metal."""

    def __init__(self, palette):
        self.palette, self.names = palette, list(palette)
        self.parts = []

    def part(self, points, faces, paint, only_seen=False, mirrored=False):
        """Any faces between points. `paint` is a name, or one for each face. What is `only_seen` is not in the
        model that is drawn. `mirrored` adds the same on the other side."""
        points = np.asarray(points, float).reshape(-1, 3)
        faces = [list(it) for it in faces]
        paints = [paint] * len(faces) if isinstance(paint, str) else list(paint)
        self.parts.append((points, faces, paints, only_seen))
        if mirrored:
            self.parts.append((points * [-1, 1, 1], [it[::-1] for it in faces], paints, only_seen))

    def sheet(self, points, paint, rings=False, caps=(None, None), flip=False, **more):
        """A surface through rows of points. Rows may be closed to rings, and the first and the last one
        may be covered with a paint. Seen from outside, points go to the right and rows go up."""
        points = np.asarray(points, float)
        rows, across = points.shape[:2]
        number = lambda i, j: i * across + j % across
        faces, paints = [], []
        for i in range(rows - 1):
            for j in range(across if rings else across - 1):
                face = [number(i, j), number(i, j + 1), number(i + 1, j + 1), number(i + 1, j)]
                faces.append(face[::-1] if flip else face)
                paints.append(paint if isinstance(paint, str) else paint(i, j))
        flat = points.reshape(-1, 3)
        for row, cap in ((0, caps[0]), (rows - 1, caps[1])):
            if cap:
                ring = [number(row, j) for j in range(across)]
                middle = len(flat)
                flat = np.concatenate([flat, points[row].mean(0)[None]])
                for j in range(across):
                    face = [middle, ring[(j + 1) % across], ring[j]]
                    faces.append(face[::-1] if (row > 0) != flip else face)
                    paints.append(cap)
        self.part(flat, faces, paints, **more)

    def turned(self, profile, paint, place, along=(0, 1, 0), around=48, squeeze=None, **more):
        """A body turned on a lathe: pairs of how far along its axis, and how thick. From its front to its
        end the surface is to the outside of the line."""
        along = np.asarray(along, float) / np.linalg.norm(along)
        aside = np.cross(along, [0, 0, 1.0])
        aside = aside / np.linalg.norm(aside) if np.linalg.norm(aside) > 1e-6 else np.array([1.0, 0, 0])
        up = np.cross(aside, along)
        turn = np.linspace(0, 2 * math.pi, around, endpoint=False)
        ring = np.cos(turn)[:, None] * aside + np.sin(turn)[:, None] * up
        if squeeze:
            ring = np.array([squeeze(it) for it in ring])
        rows = [np.asarray(place) + at * along + thick * ring for at, thick in profile]
        self.sheet(rows, paint, rings=True, flip=True, **more)

    def pipe(self, line, thick, paint, around=12, closed=False, caps=True, **more):
        """A pipe along a line of points, of one thickness or one for each."""
        line = np.asarray(line, float)
        thick = np.broadcast_to(np.asarray(thick, float), len(line))
        if closed:
            way = np.roll(line, -1, 0) - np.roll(line, 1, 0)
        else:
            way = np.gradient(line, axis=0)
        way /= np.linalg.norm(way, axis=1)[:, None]
        # A frame that turns as little as possible from one point to the next.
        side = np.cross(way[0], [0, 0, 1.0] if abs(way[0][2]) < 0.9 else [1.0, 0, 0])
        rows, turn = [], np.linspace(0, 2 * math.pi, around, endpoint=False)
        for at, on, radius in zip(line, way, thick):
            side = side - on * side.dot(on)
            side /= np.linalg.norm(side)
            other = np.cross(on, side)
            rows.append(at + radius * (np.cos(turn)[:, None] * side + np.sin(turn)[:, None] * other))
        if closed:
            rows.append(rows[0])
        ends = (None, None) if closed or not caps else ((paint,) * 2 if isinstance(paint, str) else (None, None))
        self.sheet(rows, paint, rings=True, caps=ends, **more)

    def block(self, low, high, paint, turn=None, edge=0.0, **more):
        """A box, with edges that are cut off so far. `turn` moves its points."""
        bm = bmesh.new()
        bmesh.ops.create_cube(bm, size=1.0)
        low, high = np.asarray(low, float), np.asarray(high, float)
        for it in bm.verts:
            it.co = (low + high) / 2 + np.array(it.co) * (high - low)
        if edge:
            bmesh.ops.bevel(bm, geom=list(bm.edges), offset=edge, segments=2, affect="EDGES", profile=0.6)
        bm.verts.index_update()
        points = np.array([it.co[:] for it in bm.verts])
        faces = [[it.index for it in face.verts] for face in bm.faces]
        bm.free()
        self.part(turn(points) if turn else points, faces, paint, **more)

    def outline(self, onto, middle, half, paint, corner=8.0, wide=None, rows=6, around=40, **more):
        """A field with round corners that lies on a surface: `onto` turns pairs of places into points. With
        `wide` only its edge, so wide."""
        turn = np.linspace(0, 2 * math.pi, around, endpoint=False) + math.pi / around
        cos, sin = np.cos(turn), np.sin(turn)
        # Further out towards the corners, the more square it is.
        far = (np.abs(cos) ** corner + np.abs(sin) ** corner) ** (-1 / corner)
        ring = np.stack([cos * far, sin * far], 1)
        middle, half = np.asarray(middle, float), np.asarray(half, float)
        if wide:
            rings = [middle + ring * (half - wide), middle + ring * half]
        else:
            rings = [middle + ring * half * share for share in np.linspace(0.02, 1, rows)]
        self.sheet([onto(it) for it in rings], paint, rings=True, caps=(None if wide else paint, None), **more)

    def letters(self, onto, text, high, paint, font="texgyreheros-bold.otf", slant=0.0, finest=0.02, space=1.0, **more):
        """Letters so high that lie on a surface. They begin at nothing and go on to the right."""
        curve = bpy.data.curves.new("letters", "FONT")
        curve.body, curve.font = text, bpy.data.fonts.load(os.path.join(FONTS, font))
        curve.size, curve.shear, curve.resolution_u, curve.space_character = 1.0, slant, 6, space
        thing = bpy.data.objects.new("letters", curve)
        bpy.context.collection.objects.link(thing)
        mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        bm = bmesh.new()
        bm.from_mesh(mesh)
        top = max(it.co.y for it in bm.verts)
        for it in bm.verts:
            it.co = it.co * (high / top)
        # Small enough to follow a round surface.
        for _ in range(12):
            bmesh.ops.triangulate(bm, faces=list(bm.faces))
            long = [it for it in bm.edges if it.calc_length() > finest]
            if not long:
                break
            bmesh.ops.subdivide_edges(bm, edges=long, cuts=1)
        bmesh.ops.triangulate(bm, faces=list(bm.faces))
        bm.normal_update()
        bm.verts.index_update()
        flat = np.array([it.co[:2] for it in bm.verts])
        faces = [[it.index for it in (face.verts if face.normal.z >= 0 else reversed(face.verts))] for face in bm.faces]
        bm.free()
        bpy.data.objects.remove(thing)
        self.part(onto(flat), faces, paint, **more)
        return flat[:, 0].max()

    # ------------------------------------------------------------------------------------------------ the files

    def material(self):
        """One material for everything: every paint is a small square of two pictures."""
        cell, count = 8, len(self.names)
        colour, surface = np.ones((cell, cell * count, 4), np.float32), np.ones((cell, cell * count, 4), np.float32)
        for index, name in enumerate(self.names):
            shade, rough, metal = self.palette[name]
            part = slice(cell * index, cell * (index + 1))
            colour[:, part, :3] = np.array(shade, np.float32) / 255
            surface[:, part, :3] = (0.0, rough, metal)
        material = bpy.data.materials.new("paints")
        nodes, links = material.node_tree.nodes, material.node_tree.links
        shader = next(it for it in nodes if it.type == "BSDF_PRINCIPLED")

        def picture(name, pixels, space):
            image = bpy.data.images.new(name, pixels.shape[1], pixels.shape[0])
            image.colorspace_settings.name = space
            image.pixels.foreach_set(pixels.ravel())
            image.filepath_raw, image.file_format = os.path.join(bpy.app.tempdir, name + ".png"), "PNG"
            image.save()
            node = nodes.new("ShaderNodeTexImage")
            node.image, node.interpolation = image, "Closest"
            return node

        links.new(picture("colour", colour, "sRGB").outputs[0], shader.inputs["Base Color"])
        apart = nodes.new("ShaderNodeSeparateColor")
        links.new(picture("surface", surface, "Non-Color").outputs[0], apart.inputs[0])
        links.new(apart.outputs[1], shader.inputs["Roughness"])
        links.new(apart.outputs[2], shader.inputs["Metallic"])
        return material

    def thing(self, name, material, parts, crease):
        points, faces, paints, count = [], [], [], 0
        for at, some, paint, _ in parts:
            points.append(at)
            faces += [[count + it for it in face] for face in some]
            paints += [self.names.index(it) for it in paint]
            count += len(at)
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(np.concatenate(points).tolist(), [], faces)
        mesh.polygons.foreach_set("material_index", paints)
        bm = bmesh.new()
        bm.from_mesh(mesh)
        # Points of the same part that lie at the same place become one, such as those at a pole.
        bmesh.ops.remove_doubles(bm, verts=list(bm.verts), dist=1e-6)
        bmesh.ops.dissolve_degenerate(bm, edges=list(bm.edges), dist=1e-6)
        bmesh.ops.triangulate(bm, faces=list(bm.faces))
        bm.to_mesh(mesh)
        bm.free()
        mesh.polygons.foreach_set("use_smooth", np.ones(len(mesh.polygons), bool))
        mesh.set_sharp_from_angle(angle=math.radians(crease))
        paint = np.empty(len(mesh.polygons), np.int32)
        mesh.polygons.foreach_get("material_index", paint)
        uv = mesh.uv_layers.new(name="paint")
        at = np.stack([(np.repeat(paint, 3) + 0.5) / len(self.names), np.full(len(paint) * 3, 0.5)], 1)
        uv.uv.foreach_set("vector", at.astype(np.float32).ravel())
        mesh.polygons.foreach_set("material_index", np.zeros(len(paint), np.int32))
        mesh.materials.append(material)
        thing = bpy.data.objects.new(name, mesh)
        bpy.context.collection.objects.link(thing)
        return thing

    def save(self, path, crease=38):
        """Writes both files, and prints what they measure."""
        material = self.material()
        for ending, parts in ((".glb", self.parts), (".low.glb", [it for it in self.parts if not it[3]])):
            thing = self.thing("model", material, parts, crease)
            bpy.ops.object.select_all(action="DESELECT")
            thing.select_set(True)
            file = os.path.splitext(path)[0] + ending
            bpy.ops.export_scene.gltf(filepath=file, export_format="GLB", use_selection=True, export_yup=True, export_apply=False)
            at = np.concatenate([it[0] for it in parts])
            print(f"  {os.path.basename(file)}: {len(thing.data.polygons)} triangles, from {at.min(0).round(4)} to {at.max(0).round(4)}", flush=True)
            bpy.data.objects.remove(thing)


def begin():
    """An empty scene, and where the model shall go."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    return sys.argv[sys.argv.index("--") + 1]
