"""Clothes, cut after the body that wears them and then left to hang: Blender works
out how the cloth falls, which gives it folds where real clothes have them.

Places are as in body.py: y up, z ahead, x to the left of the person.
"""

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree
from mathutils.interpolate import poly_3d_calc

from body import BONES, RANGES, smooth


def to_blender(places):
    places = np.asarray(places, float)
    return np.stack([places[:, 0], -places[:, 2], places[:, 1]], 1)


def from_blender(places):
    places = np.asarray(places, float)
    return np.stack([places[:, 0], places[:, 2], -places[:, 1]], 1)


class Cloth:
    """A surface with a number for each of its faces that says what it is made of."""

    def __init__(self, places, faces, stuff=None):
        self.places = np.asarray(places, float)
        self.faces = [list(map(int, face)) for face in faces]
        self.stuff = np.zeros(len(self.faces), int) if stuff is None else np.asarray(stuff, int)
        # Edges that are sewn, each as a loop of vertices.
        self.hems = []

    def copy(self):
        return Cloth(self.places.copy(), [face[:] for face in self.faces], self.stuff.copy())

    def tidy(self):
        """Without the vertices that no face needs."""
        used = np.unique(np.concatenate([np.array(face) for face in self.faces])) if self.faces else np.zeros(0, int)
        turned = -np.ones(len(self.places), int)
        turned[used] = np.arange(len(used))
        self.places = self.places[used]
        self.faces = [[int(turned[it]) for it in face] for face in self.faces]
        return self

    def middles(self):
        return np.array([self.places[face].mean(0) for face in self.faces])

    def keep(self, chosen):
        self.faces = [face for face, yes in zip(self.faces, chosen) if yes]
        self.stuff = self.stuff[np.asarray(chosen, bool)]
        return self.tidy()

    def cut(self, value):
        """Keeps what lies where `value`, one number for each vertex, is above zero, and
        cuts the faces in between along the line where it is zero."""
        places = list(self.places)
        known = {}

        def middle(a, b):
            key = (min(a, b), max(a, b))
            if key not in known:
                share = value[a] / (value[a] - value[b])
                known[key] = len(places)
                places.append(self.places[a] + share * (self.places[b] - self.places[a]))
            return known[key]

        faces, stuff = [], []
        for face, kind in zip(self.faces, self.stuff):
            inside = [value[it] > 0.0 for it in face]
            if all(inside):
                faces.append(face)
                stuff.append(kind)
            elif any(inside):
                part = []
                for index, here in enumerate(face):
                    there = face[(index + 1) % len(face)]
                    if value[here] > 0.0:
                        part.append(here)
                    if (value[here] > 0.0) != (value[there] > 0.0):
                        part.append(middle(here, there))
                if len(part) > 2:
                    faces.append(part)
                    stuff.append(kind)
        self.places, self.faces, self.stuff = np.array(places), faces, np.array(stuff, int)
        return self.tidy()

    def edges(self):
        pairs = np.array([(f[i], f[(i + 1) % len(f)]) for f in self.faces for i in range(len(f))])
        return np.unique(np.sort(pairs, 1), axis=0)

    def rims(self):
        """Its open edges, each as a loop of vertices in order."""
        count = {}
        for face in self.faces:
            for index, a in enumerate(face):
                b = face[(index + 1) % len(face)]
                count[(a, b)] = count.get((a, b), 0) + 1
        follow = {}
        for a, b in count:
            if (b, a) not in count:
                follow.setdefault(a, []).append(b)
        loops = []
        while follow:
            start = next(iter(follow))
            loop, at = [start], follow[start].pop()
            if not follow[start]:
                del follow[start]
            while at != start and at in follow:
                loop.append(at)
                after = follow[at].pop()
                if not follow[at]:
                    del follow[at]
                at = after
            loops.append(loop)
        return sorted(loops, key=len, reverse=True)

    def normals(self):
        result = np.zeros_like(self.places)
        for face in self.faces:
            p = self.places[face]
            # Newell's way works for faces with any number of corners.
            q = np.roll(p, -1, 0)
            n = np.array([
                ((p[:, 1] - q[:, 1]) * (p[:, 2] + q[:, 2])).sum(),
                ((p[:, 2] - q[:, 2]) * (p[:, 0] + q[:, 0])).sum(),
                ((p[:, 0] - q[:, 0]) * (p[:, 1] + q[:, 1])).sum(),
            ])
            result[face] += n
        return result / np.maximum(np.linalg.norm(result, axis=1, keepdims=True), 1e-12)

    def soften(self, rounds, share=0.5, much=None, hold_rims=True):
        """Evens the surface out. `much` may say where."""
        edges = self.edges()
        edges = np.concatenate([edges, edges[:, ::-1]])
        degree = np.maximum(np.bincount(edges[:, 0], minlength=len(self.places)), 1)[:, None]
        much = np.ones(len(self.places)) if much is None else np.asarray(much, float).copy()
        if hold_rims:
            for loop in self.rims():
                much[loop] = 0.0
        for _ in range(rounds):
            mean = np.zeros_like(self.places)
            np.add.at(mean, edges[:, 0], self.places[edges[:, 1]])
            self.places += (mean / degree - self.places) * (share * much[:, None])
        return self

    def soften_rims(self, rounds, share=0.5):
        for loop in self.rims():
            for _ in range(rounds):
                at = self.places[loop]
                self.places[loop] = at + share * (0.5 * (np.roll(at, 1, 0) + np.roll(at, -1, 0)) - at)
        return self

    def finer(self, rounds=1):
        """Each face in four, rounded off."""
        mesh = self.mesh("finer")
        thing = bpy.data.objects.new("finer", mesh)
        bpy.context.scene.collection.objects.link(thing)
        change = thing.modifiers.new("finer", "SUBSURF")
        change.levels = rounds
        change.boundary_smooth = "ALL"
        result = Cloth.of(thing)
        bpy.data.objects.remove(thing)
        bpy.data.meshes.remove(mesh)
        return result

    def mesh(self, name):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(to_blender(self.places).tolist(), [], self.faces)
        kinds = mesh.attributes.new("stuff", "INT", "FACE")
        kinds.data.foreach_set("value", self.stuff.astype(np.int32))
        mesh.polygons.foreach_set("use_smooth", np.ones(len(self.faces), bool))
        mesh.update()
        return mesh

    @staticmethod
    def of(thing):
        """What a thing in the scene looks like with everything that changes it."""
        seen = thing.evaluated_get(bpy.context.evaluated_depsgraph_get())
        mesh = seen.to_mesh()
        places = np.empty(len(mesh.vertices) * 3)
        mesh.vertices.foreach_get("co", places)
        faces = [list(it.vertices) for it in mesh.polygons]
        stuff = np.zeros(len(faces), np.int32)
        if "stuff" in mesh.attributes:
            mesh.attributes["stuff"].data.foreach_get("value", stuff)
        result = Cloth(from_blender(places.reshape(-1, 3)), faces, stuff)
        seen.to_mesh_clear()
        return result

    def tree(self):
        return BVHTree.FromPolygons([Vector(it) for it in self.places], self.faces)

    def join(self, other):
        """Both as one, side by side."""
        first = len(self.places)
        self.places = np.concatenate([self.places, other.places])
        self.faces += [[it + first for it in face] for face in other.faces]
        self.stuff = np.concatenate([self.stuff, other.stuff])
        return self

    def rows(self, loop, rings, stuff=0):
        """Goes on from an open edge with rows of faces. Each of the rings has a place
        for every vertex of the edge."""
        last = list(loop)
        for ring in rings:
            first = len(self.places)
            self.places = np.concatenate([self.places, ring])
            new = list(range(first, first + len(loop)))
            count = len(loop)
            for index in range(count):
                after = (index + 1) % count
                self.faces.append([last[after], last[index], new[index], new[after]])
            self.stuff = np.concatenate([self.stuff, np.full(count, stuff)])
            last = new
        return last


def off(cloth, trees, room, edges=True, most=0.06):
    """Moves every vertex that is closer than `room` to one of the things below it, or
    even inside, out of there, but not further than `most`. `room` may be a number for
    each vertex. Without `edges`, those beyond the open edge of a thing stay."""
    room = np.broadcast_to(room, len(cloth.places))
    for tree in trees:
        for index, place in enumerate(cloth.places):
            at = Vector(place)
            found, normal, _, away = tree.find_nearest(at, 0.08)
            if found is None:
                continue
            side = (at - found).dot(normal)
            if not edges and away > 0.001 and abs(side) < 0.8 * away:
                continue
            if side < room[index] and away < most:
                cloth.places[index] = np.array(found + normal * room[index])
    return cloth


def slices(places, faces, height):
    """Where a level plane cuts a surface, as points."""
    points = []
    y = places[:, 1]
    for face in faces:
        for index, a in enumerate(face):
            b = face[(index + 1) % len(face)]
            if (y[a] - height) * (y[b] - height) < 0.0:
                share = (height - y[a]) / (y[b] - y[a])
                points.append(places[a] + share * (places[b] - places[a]))
    return np.array(points)


def outline(points, middle, angles, hug=1.0):
    """How far from a middle the outline of some points is, seen under each angle, as if
    a band were stretched around them. With less `hug` it follows hollows."""
    flat = points[:, [0, 2]] - middle
    # A band around points touches them: the largest of all lines that lean on them.
    tests = np.linspace(-np.pi, np.pi, 180, endpoint=False)
    support = (flat @ np.stack([np.sin(tests), np.cos(tests)])).max(0)
    lean = np.cos(angles[:, None] - tests[None, :])
    band = np.where(lean > 0.05, support[None, :] / np.maximum(lean, 0.05), 1e9).min(1)
    if hug >= 1.0:
        return band
    own = np.arctan2(flat[:, 0], flat[:, 1])
    far = np.linalg.norm(flat, axis=1)
    apart = np.abs((own[None, :] - angles[:, None] + np.pi) % (2 * np.pi) - np.pi)
    close = np.where(apart < 0.12, far[None, :], 0.0).max(1)
    close = np.where(close > 0.0, close, band)
    return hug * band + (1.0 - hug) * close


class Tailor:
    """Knows the measures of somebody and cuts clothes for them."""

    def __init__(self, body, woman):
        self.body, self.woman = body, woman
        base = body.base
        first, _ = RANGES["tights"]
        faces, _ = base.faces_of("tights")
        self.tights = Cloth(body.of("tights"), [[it - first for it in face] for face in faces])
        faces, _ = base.faces_of("body")
        self.skin = Cloth(body.of("body"), faces)
        self.at = {name: ends[0] for name, ends in body.joints.items()}
        weights = {name: base.weights[:, index] for index, name in enumerate(base.names)}
        arms = sum(much for name, much in weights.items() if "Arm" in name or "Hand" in name)
        arms = arms[: len(self.skin.places)]
        self.torso_faces = [face for face in faces if arms[face].mean() < 0.35]
        self.scale = body.top() / 1.75
        # Some heights that all clothes are measured by.
        self.neck = self.at["Neck"][1]
        self.armpit = self.at["LeftArm"][1] - 0.115 * self.scale
        self.hips = self.at["LeftUpLeg"][1]
        between = np.abs(self.skin.places[:, 0]) < 0.004
        low = self.skin.places[between & (self.skin.places[:, 1] > 0.3)]
        self.crotch = low[:, 1].min()
        self.knee = self.at["LeftLeg"][1]
        self.waist = self.hips + 0.105 * self.scale

    def follows(self, places):
        """How much places on or near the body follow each bone: as the closest skin does."""
        if not hasattr(self, "under"):
            self.under = self.tights.tree()
            first, last = RANGES["tights"]
            self.under_weights = self.body.skin_weights()[first : last + 1]
        result = np.zeros((len(places), self.under_weights.shape[1]))
        for index, place in enumerate(places):
            found, _, face, _ = self.under.find_nearest(Vector(place))
            corners = self.tights.faces[face]
            shares = poly_3d_calc([Vector(self.tights.places[it]) for it in corners], found)
            result[index] = np.asarray(shares) @ self.under_weights[corners]
        return result

    def arms(self, places):
        """How much places follow an arm and not the chest beside it."""
        chosen = [index for index, (name, _) in enumerate(BONES) if any(it in name for it in ("Arm", "Hand", "Fingers", "Tips"))]
        return self.follows(places)[:, chosen].sum(1)

    def ring(self, height, angles, ease, hug=1.0):
        points = slices(self.skin.places, self.torso_faces, height)
        middle = np.array([0.0, 0.5 * (points[:, 2].min() + points[:, 2].max())])
        far = outline(points, middle, angles, hug) + ease
        return np.stack([middle[0] + far * np.sin(angles), np.full(len(angles), height), middle[1] + far * np.cos(angles)], 1)

    def along_arm(self, places):
        """How far down the upper arm each place is, from 0 at the shoulder to 1 at the
        elbow, and how far from its middle, for the arm on its own side."""
        best = None
        for side in ("Left", "Right"):
            shoulder, elbow = self.at[side + "Arm"], self.at[side + "ForeArm"]
            way = elbow - shoulder
            share = (places - shoulder) @ way / (way @ way)
            away = np.linalg.norm(places - shoulder - np.outer(np.clip(share, 0.0, 1.4), way), axis=1)
            mine = places[:, 0] * (1.0 if side == "Left" else -1.0) > 0.0
            if best is None:
                best = [np.where(mine, share, -9.0), np.where(mine, away, 9.0)]
            else:
                best = [np.where(mine, share, best[0]), np.where(mine, away, best[1])]
        return best

    def top(self, sleeve=0.6, hem=None, ease=0.022, hem_ease=0.03, sleeve_ease=0.02, neck=(0.010, -0.040), hug=1.0, wide=0.0, fine=1):
        """A shirt without its collar. `sleeve` is how far down the upper arm it goes,
        `neck` how high its opening lies behind and in front, from the root of the neck."""
        s = self.scale
        hem = self.crotch - 0.015 * s if hem is None else hem
        cloth = self.tights.copy()
        # Above the armpits it is cut from the shape of the body, below them it is a tube.
        level = self.armpit - 0.028 * s
        places = cloth.places
        arm = self.arms(places) > 0.5
        share, _ = self.along_arm(places)
        value = np.where(arm, sleeve - share, places[:, 1] - level)
        cloth.cut(value)
        places = cloth.places
        root = self.at["Neck"]
        behind, before = neck
        tilt = (before - behind) * s / (0.135 * s)
        middle = root[2] - 0.01 * s
        dip = np.maximum(places[:, 2] - middle, 0.0)
        line = root[1] + behind * s + tilt * (places[:, 2] - (middle - 0.055 * s))
        reach = np.abs(places[:, 0]) - wide * s
        near = (np.abs(places[:, 0]) < 0.115 * s + wide * s) & (places[:, 1] > self.armpit)
        value = np.where(near, line - places[:, 1] + np.maximum(reach - 0.05 * s, 0.0) * 0.55, 1.0)
        del dip
        cloth.cut(value)
        # Only the largest piece is the shirt.
        cloth = largest(cloth)
        for _ in range(3):
            cloth.soften_rims(1)
        cloth = cloth.finer(fine)
        out = cloth.normals()
        places = cloth.places
        arm = smooth(0.25, 0.75, self.arms(places))
        share, _ = self.along_arm(places)
        down = smooth(self.neck - 0.02 * s, level, places[:, 1])
        room = 0.005 + arm * sleeve_ease * smooth(0.05, sleeve, share) + (1.0 - arm) * ease * down
        cloth.places = places + out * room[:, None]
        cloth.soften(6, 0.5)
        inside = [it for it in cloth.rims() if abs(cloth.places[it][:, 0].mean()) < 0.03 * s]
        loop = min(inside, key=lambda it: cloth.places[it][:, 1].mean())
        ring = cloth.places[loop]
        middle = np.array([0.0, 0.5 * (ring[:, 2].min() + ring[:, 2].max())])
        angles = np.arctan2(ring[:, 0] - middle[0], ring[:, 2] - middle[1])
        step = 0.017 * s
        rows = max(int(round((ring[:, 1].mean() - hem) / step)), 1)
        rings = []
        start = ring[:, 1].mean()
        widest = None
        for row in range(1, rows + 1):
            height = start + (hem - start) * row / rows
            t = row / rows
            level_ring = self.ring(height, angles, ease + (hem_ease - ease) * t, hug)
            far = np.linalg.norm(level_ring[:, [0, 2]] - middle, axis=1)
            # Cloth hangs down from the widest place above it.
            if widest is not None and hug >= 1.0:
                far = np.maximum(far, widest - 0.0015 * s)
            widest = far
            join = smooth(0.0, 0.35, t)
            own = np.linalg.norm(ring[:, [0, 2]] - middle, axis=1)
            far = own + (np.maximum(far, own * (1.0 - join)) - own) * join if t < 0.35 else far
            rings.append(np.stack([middle[0] + far * np.sin(angles), np.full(len(angles), height), middle[1] + far * np.cos(angles)], 1))
        cloth.rows(loop, rings)
        return cloth

    def legs(self, hem, ease=(0.003, 0.009, 0.013), wide=0.062, start=None, waist=None, fine=1):
        """Trousers or shorts down to a height. `ease` is the room at the belt, at the
        hips and at the knees, `wide` the radius of a leg at its end. From `start` on each
        leg is a tube that hangs down from there."""
        s = self.scale
        waist = self.waist if waist is None else waist
        long = hem < self.knee - 0.1 * s
        start = start or (self.knee - 0.03 * s if long else self.crotch - 0.035 * s)
        cloth = self.tights.copy()
        cloth.cut(np.where(self.arms(cloth.places) > 0.5, -1.0, waist - cloth.places[:, 1]))
        cloth = largest(cloth)
        cloth.cut(cloth.places[:, 1] - start)
        cloth = cloth.finer(fine)
        out = cloth.normals()
        y = cloth.places[:, 1]
        belt, hips, knees = ease
        room = np.interp(-y, [-waist, -(self.hips - 0.02 * s), -self.knee], [belt, hips, knees])
        side = np.sign(cloth.places[:, 0])
        cloth.places += out * room[:, None]
        cloth.soften(4, 0.5)
        # Both legs stay on their own side.
        wrong = (y < self.crotch - 0.005) & (cloth.places[:, 0] * side < 0.004)
        cloth.places[wrong, 0] = 0.004 * side[wrong]
        for loop in [it for it in cloth.rims() if cloth.places[it][:, 1].mean() < self.crotch]:
            ring = cloth.places[loop]
            top = ring[:, 1].mean()
            middle = 0.5 * (ring.min(0) + ring.max(0))[[0, 2]]
            angles = np.arctan2(ring[:, 0] - middle[0], ring[:, 2] - middle[1])
            own = np.linalg.norm(ring[:, [0, 2]] - middle, axis=1)
            rows = max(int(round((top - hem) / (0.016 * s))), 1)
            mine = [face for face in self.torso_faces if self.skin.places[face][:, 0].mean() * middle[0] > 0.0]
            rings = []
            for row in range(1, rows + 1):
                t = row / rows
                height = ring[:, 1] + (hem - ring[:, 1]) * t
                at = max(top + (hem - top) * t, 0.105 * s)
                points = slices(self.skin.places, mine, at)
                here = 0.5 * (points.min(0) + points.max(0))[[0, 2]]
                here = middle + (here - middle) * smooth(0.0, 0.25, t)
                leg = outline(points, here, angles) + 0.006
                far = np.maximum(own + (wide * s - own) * (t if long else smooth(0.0, 1.0, t)), leg)
                x = here[0] + far * np.sin(angles)
                x = np.where(x * middle[0] < 0.004 * abs(middle[0]), np.sign(middle[0]) * 0.004, x)
                rings.append(np.stack([x, height, here[1] + far * np.cos(angles)], 1))
            cloth.rows(loop, rings)
        return cloth


    def dress(self, hem, flare=0.05, ease=0.007, neck=(-0.060, -0.115), wide=0.068, straps=0.104, gather=None, sleeve=None, fine=1):
        """A dress down to a height. `neck` says how low it is cut behind and in front,
        `straps` how far from the middle its shoulders end, and `flare` how much wider
        its hem is than the hips, in metres of radius. Below `gather` it swings free."""
        s = self.scale
        gather = gather or self.waist + 0.035 * s
        cloth = self.tights.copy()
        places = cloth.places
        arm = self.arms(places)
        share, _ = self.along_arm(places)
        value = places[:, 1] - gather
        if sleeve is None:
            # The hole for the arm: an egg around the shoulder.
            root = self.at["LeftArm"]
            side = np.abs(places[:, 0])
            up = np.clip((places[:, 1] - self.armpit) / (root[1] + 0.03 * s - self.armpit), 0.0, 1.0)
            line = root[0] - 0.004 * s + (straps * s + 0.026 * s - root[0]) * smooth(0.0, 0.85, up)
            hole = np.where(places[:, 1] > self.armpit - 0.03 * s, line - side, 1.0)
            value = np.where(arm > 0.5, np.minimum(hole, -0.004), np.minimum(value, hole))
        else:
            value = np.where(arm > 0.5, sleeve - share, value)
        cloth.cut(value)
        cloth = largest(cloth)
        places = cloth.places
        root = self.at["Neck"]
        behind, before = neck
        front = smooth(root[2] - 0.03 * s, root[2] + 0.02 * s, places[:, 2])
        low = root[1] + (behind + (before - behind) * front) * s
        # Round below, and straight up to the shoulders.
        across = np.abs(places[:, 0]) / (wide * s)
        line = low + np.where(across < 1.0, (1.0 - np.sqrt(np.clip(1.0 - across**2, 0.0, 1.0))) * 0.35 * wide * s, 0.35 * wide * s + (across - 1.0) * 0.9 * s)
        cloth.cut(np.where(places[:, 1] > self.armpit - 0.05 * s, line - places[:, 1], 1.0))
        cloth = largest(cloth)
        for _ in range(4):
            cloth.soften_rims(1)
        cloth = cloth.finer(fine)
        cloth.places += cloth.normals() * ease
        cloth.soften(4, 0.5)
        inside = [it for it in cloth.rims() if abs(cloth.places[it][:, 0].mean()) < 0.03 * s]
        loop = min(inside, key=lambda it: cloth.places[it][:, 1].mean())
        ring = cloth.places[loop]
        start = ring[:, 1].mean()
        middle = np.array([0.0, 0.5 * (ring[:, 2].min() + ring[:, 2].max())])
        angles = np.arctan2(ring[:, 0], ring[:, 2] - middle[1])
        own = np.linalg.norm(ring[:, [0, 2]] - middle, axis=1)
        rows = max(int(round((start - hem) / (0.017 * s))), 1)
        rings, widest = [], own
        for row in range(1, rows + 1):
            t = row / rows
            height = start + (hem - start) * t
            points = slices(self.skin.places, self.torso_faces, max(height, 0.12 * s))
            far = outline(points, middle, angles) + ease
            join = smooth(0.0, 0.12 / (start - hem), t)
            widest = np.maximum(own + (far - own) * join, widest)
            free = widest + flare * t
            rings.append(np.stack([free * np.sin(angles), np.full(len(angles), height), middle[1] + free * np.cos(angles)], 1))
        cloth.rows(loop, rings)
        return cloth


def largest(cloth):
    """The largest of the pieces that hang together."""
    parent = list(range(len(cloth.places)))

    def find(it):
        while parent[it] != it:
            parent[it] = parent[parent[it]]
            it = parent[it]
        return it

    for face in cloth.faces:
        for other in face[1:]:
            parent[find(other)] = find(face[0])
    owner = np.array([find(face[0]) for face in cloth.faces])
    names, counts = np.unique(owner, return_counts=True)
    return cloth.keep(owner == names[counts.argmax()])


def drape(cloth, below, frames=40, pins=None, mass=0.05, stretch=18.0, fold=0.4, shrink=0.0, friction=8.0, apart=0.003, own=False, quality=7):
    """Lets cloth hang over what is below it, and returns how it then lies. `pins` says
    for each vertex how firmly it stays where it is."""
    scene = bpy.context.scene
    things = []
    for index, it in enumerate(below):
        thing = bpy.data.objects.new(f"below {index}", it.mesh("below"))
        scene.collection.objects.link(thing)
        thing.modifiers.new("firm", "COLLISION")
        thing.collision.thickness_outer = 0.0035
        thing.collision.thickness_inner = 0.02
        thing.collision.cloth_friction = friction
        thing.collision.damping = 0.6
        things.append(thing)
    thing = bpy.data.objects.new("cloth", cloth.mesh("cloth"))
    scene.collection.objects.link(thing)
    if pins is not None:
        group = thing.vertex_groups.new(name="pins")
        for index in np.nonzero(np.asarray(pins) > 0.0)[0]:
            group.add([int(index)], float(pins[index]), "REPLACE")
    hang = thing.modifiers.new("hang", "CLOTH")
    how = hang.settings
    how.quality = quality
    how.mass = mass
    how.tension_stiffness = how.compression_stiffness = stretch
    how.shear_stiffness = 0.4 * stretch
    how.bending_stiffness = fold
    how.tension_damping = how.compression_damping = 8.0
    how.shear_damping = 8.0
    how.bending_damping = 0.6
    how.air_damping = 1.5
    how.shrink_min = shrink
    if pins is not None:
        how.vertex_group_mass = "pins"
        how.pin_stiffness = 1.0
    touch = hang.collision_settings
    touch.collision_quality = 4
    touch.distance_min = apart
    touch.use_self_collision = own
    touch.self_distance_min = 0.003
    hang.point_cache.frame_start = 1
    hang.point_cache.frame_end = frames
    scene.frame_start, scene.frame_end = 1, frames
    for frame in range(1, frames + 1):
        scene.frame_set(frame)
    result = Cloth.of(thing)
    result.stuff = cloth.stuff.copy()
    scene.frame_set(1)
    for it in [thing, *things]:
        mesh = it.data
        bpy.data.objects.remove(it)
        bpy.data.meshes.remove(mesh)
    return result


def ribbon(line, out, wide, thick, stuff=0, ends=True):
    """A flat band along a line of places. `out` is where its outer side faces."""
    line, out = np.asarray(line, float), np.asarray(out, float)
    ahead = np.gradient(line, axis=0)
    ahead /= np.maximum(np.linalg.norm(ahead, axis=1, keepdims=True), 1e-9)
    out = out - ahead * (out * ahead).sum(1, keepdims=True)
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9)
    across = np.cross(ahead, out)
    wide = np.broadcast_to(wide, len(line))[:, None]
    corners = [line - across * wide / 2, line - across * wide / 2 + out * thick, line + across * wide / 2 + out * thick, line + across * wide / 2]
    places = np.stack(corners, 1).reshape(-1, 3)
    faces = []
    for row in range(len(line) - 1):
        for side in range(3):
            a = row * 4 + side
            faces.append([a, a + 4, a + 5, a + 1])
    if ends:
        last = (len(line) - 1) * 4
        faces += [[0, 1, 2, 3], [last + 3, last + 2, last + 1, last]]
    return Cloth(places, faces, np.full(len(faces), stuff))


class Shoemaker:
    """Makes shoes around the feet of somebody. Their soles lift the whole person, so
    everything here lies below y = 0 and up to the ankles."""

    def __init__(self, tailor):
        self.tailor = tailor
        body = tailor.body
        self.feet = []
        for side in ("Left", "Right"):
            ankle, toes = body.joints[side + "Foot"][0], body.joints[side + "ToeBase"][0]
            ahead = toes - ankle
            ahead[1] = 0.0
            ahead /= np.linalg.norm(ahead)
            # To the left of where the foot points.
            left = np.array([ahead[2], 0.0, -ahead[0]])
            sign = 1.0 if side == "Left" else -1.0
            skin = tailor.skin.places
            near = (skin[:, 0] * sign > 0.0) & (skin[:, 1] < 0.17 * tailor.scale)
            own = skin[near] - ankle * [1, 0, 1]
            points = np.stack([own @ ahead, own @ left, own[:, 1]], 1)
            self.feet.append((ankle * [1, 0, 1], ahead, left, sign, points))

    def world(self, foot, points):
        ankle, ahead, left, _, _ = foot
        points = np.asarray(points, float)
        return ankle + np.outer(points[:, 0], ahead) + np.outer(points[:, 1], left) + np.outer(points[:, 2], [0, 1, 0])

    def print_of(self, foot, room, count=44):
        """The outline of a sole, from above."""
        points = foot[4]
        low = points[points[:, 2] < 0.05 * self.tailor.scale]
        length = low[:, 0].max() - low[:, 0].min()
        middle = low[:, 0].min() + length * 0.5
        turns = np.linspace(-np.pi, np.pi, count, endpoint=False)
        outer = []
        for share in np.linspace(0.0, 1.0, 25):
            at = low[:, 0].min() + length * share
            near = low[np.abs(low[:, 0] - at) < 0.012]
            if len(near) > 2:
                outer.append((at, near[:, 1].min(), near[:, 1].max()))
        outer = np.array(outer)
        for column in (1, 2):
            for _ in range(3):
                outer[1:-1, column] = 0.25 * outer[:-2, column] + 0.5 * outer[1:-1, column] + 0.25 * outer[2:, column]
        # Around the foot: along one side to the toes and back along the other.
        at = middle + 0.5 * (length + 2 * room) * np.cos(turns)
        inside = np.clip(at, outer[0, 0], outer[-1, 0])
        right = np.interp(inside, outer[:, 0], outer[:, 1]) - room
        left = np.interp(inside, outer[:, 0], outer[:, 2]) + room
        round_off = np.abs(np.sin(turns)) ** 0.45
        centre = 0.5 * (left + right)
        across = np.where(turns > 0.0, centre + (left - centre) * round_off, centre + (right - centre) * round_off)
        return np.stack([at, across], 1)

    def sole(self, foot, room, thick, stuff, lift=0.012, sink=0.0, shape=None):
        """A slab below the foot, whose tip bends up a little."""
        shape = self.print_of(foot, room) if shape is None else shape
        count = len(shape)
        far = shape[:, 0].max()
        rise = lift * smooth(far - 0.09, far + 0.01, shape[:, 0]) ** 1.5
        rings = []
        for height, grow in ((-thick, -0.006), (-thick + 0.004, 0.0), (sink - 0.002, 0.0), (sink, -0.004)):
            middle = shape.mean(0)
            ring = middle + (shape - middle) * (1.0 + grow / 0.05)
            rings.append(self.world(foot, np.column_stack([ring, height + rise])))
        places = np.concatenate(rings)
        faces = [[r * count + i, r * count + (i + 1) % count, (r + 1) * count + (i + 1) % count, (r + 1) * count + i] for r in range(3) for i in range(count)]
        # Its upper and lower side.
        for ring, turn in ((0, True), (3, False)):
            own = [ring * count + i for i in range(count)]
            for index in range(count // 2 - 1):
                face = [own[index], own[index + 1], own[count - 2 - index], own[count - 1 - index]]
                faces.append(face[::-1] if turn else face)
        return Cloth(places, faces, np.full(len(faces), stuff))

    def trainers(self, stuff, thick=0.024, high=0.0):
        """`stuff` are the numbers of the upper, the sole and the laces."""
        s = self.tailor.scale
        made = None
        for foot in self.feet:
            points = foot[4]
            low = points[points[:, 2] < 0.05 * s]
            heel, tip = low[:, 0].min() - 0.007, low[:, 0].max() + 0.010
            long = tip - heel
            stations = heel + long * np.concatenate([[0.0, 0.012, 0.045, 0.1], np.linspace(0.16, 0.9, 15), [0.945, 0.975, 0.993, 1.0]])
            around = np.linspace(-np.pi / 2, 1.5 * np.pi, 22, endpoint=False)
            tests = np.linspace(-np.pi, np.pi, 90, endpoint=False)
            directions = np.stack([np.cos(tests), np.sin(tests)])

            def collar(at):
                """How high the shoe reaches at the heel, the ankle and the tongue."""
                return ((0.072 + high) + 0.024 * smooth(0.012, 0.07, at) + 0.014 * smooth(-0.02, -0.055, at)) * s

            rows = []
            for at in stations:
                inside = np.clip(at, heel + 0.016, tip - 0.018)
                near = points[(np.abs(points[:, 0] - inside) < 0.013) & (points[:, 2] < 0.15 * s)]
                flat = near[near[:, 2] < collar(at) + 0.03][:, 1:]
                middle = np.array([0.5 * (flat[:, 0].min() + flat[:, 0].max()), 0.42 * min(flat[:, 1].max(), collar(at))])
                support = ((flat - middle) @ directions).max(0)
                lean = np.cos(around[:, None] - tests[None, :])
                far = np.where(lean > 0.08, support[None, :] / np.maximum(lean, 0.08), 9.0).min(1) + 0.0055
                # Its ends are round.
                end = min((at - heel) / 0.022, (tip - at) / 0.034, 1.0)
                far = far * np.sqrt(max(1.0 - (1.0 - end) ** 2, 0.0)) if end < 1.0 else far
                ring = middle + np.stack([far * np.cos(around), far * np.sin(around)], 1)
                ring[:, 1] = np.maximum(ring[:, 1], 0.001)
                rows.append(np.column_stack([np.full(len(around), at), ring]))
            rows = np.array(rows)
            for _ in range(2):
                rows[1:-1] = 0.25 * rows[:-2] + 0.5 * rows[1:-1] + 0.25 * rows[2:]
            count = len(around)
            faces, kinds = [], []
            for row in range(len(rows) - 1):
                for index in range(count):
                    after = (index + 1) % count
                    faces.append([row * count + index, row * count + after, (row + 1) * count + after, (row + 1) * count + index])
                    at = 0.5 * (rows[row, 0, 0] + rows[row + 1, 0, 0])
                    laces = np.sin(around[index] + np.pi / count) > 0.9 and 0.075 * s < at < 0.150 * s
                    kinds.append(stuff[2] if laces else stuff[0])
            flat = rows.reshape(-1, 3)
            shoe = Cloth(flat, faces, kinds)
            shoe.cut(collar(flat[:, 0]) - flat[:, 2])
            for _ in range(2):
                shoe.soften_rims(1)
            shoe.places = self.world(foot, shoe.places)
            # The sole goes around the shoe where that is widest.
            wide = rows[:, (rows[:, :, 2] < 0.034).any(0)]
            turns = np.linspace(-np.pi, np.pi, 40, endpoint=False)
            middle = np.array([heel + 0.5 * long, rows[:, :, 1].mean()])
            at = middle[0] + 0.5 * (long + 0.006) * np.cos(turns)
            right = np.interp(at, stations, wide[:, :, 1].min(1)) - 0.003
            left = np.interp(at, stations, wide[:, :, 1].max(1)) + 0.003
            shape = np.stack([at, np.where(turns > 0.0, left, right)], 1)
            shoe.join(self.sole(foot, 0.0, thick, stuff[1], sink=0.009, shape=shape))
            made = shoe if made is None else made.join(shoe)
        return made, thick

    def sandals(self, stuff, thick=0.016, kind="thong"):
        """Soles with straps. `stuff` are the numbers of the straps and the sole."""
        made = None
        for foot in self.feet:
            points = foot[4]
            s = self.tailor.scale
            low = points[points[:, 2] < 0.05 * s]
            tip, sign = low[:, 0].max(), foot[3]
            sandal = self.sole(foot, 0.006, thick, stuff[1], lift=0.004)

            def over(at, share):
                """On top of the foot: `share` goes from its right edge to its left."""
                near = points[(np.abs(points[:, 0] - at) < 0.011) & (points[:, 2] < 0.12 * s)]
                right, left = near[:, 1].min(), near[:, 1].max()
                side = right + (left - right) * share
                close = near[np.abs(near[:, 1] - side) < 0.012]
                return np.array([at, side, close[:, 2].max() if len(close) else 0.02])

            lines = []
            # Counted from the inner edge of the foot, where the big toe is.
            inner = (lambda share: share) if sign < 0 else (lambda share: 1.0 - share)
            if kind == "thong":
                toe = over(tip - 0.036 * s, inner(0.66 if sign < 0 else 0.66))
                for edge in (0.02, 0.98):
                    ends = [over(tip - 0.036 * s + (0.045 - 0.115 * t - 0.045) * s, inner(0.69) + (edge - inner(0.69)) * t**0.8) for t in np.linspace(0.0, 1.0, 9)]
                    ends[-1][2] = 0.004
                    lines.append(np.array(ends))
                del toe
            else:
                for back in (0.058, 0.082):
                    line = [over(tip - back * s, share) for share in np.linspace(0.02, 0.98, 11)]
                    line[0][2] = line[-1][2] = 0.002
                    lines.append(np.array(line))
            for line in lines:
                for _ in range(2):
                    line[1:-1] = 0.25 * line[:-2] + 0.5 * line[1:-1] + 0.25 * line[2:]
                line[:, 2] += 0.0035
                place = self.world(foot, line)
                sandal.join(ribbon(place, np.tile([0.0, 1.0, 0.0], (len(place), 1)) + 0.4 * (place - place.mean(0)) / 0.05, 0.011, 0.003, stuff[0]))
            made = sandal if made is None else made.join(sandal)
        return made, thick


def cap(tailor, stuff, room=0.009, back=False):
    """A baseball cap. `stuff` are the numbers of the crown and of its peak."""
    s = tailor.scale
    skin = tailor.skin
    top = skin.places[:, 1].max()
    brow = top - 0.094
    head = [face for face in skin.faces if skin.places[face][:, 1].min() > brow - 0.06]
    turns = np.linspace(-np.pi, np.pi, 40, endpoint=False)
    points = slices(skin.places, head, brow + 0.012)
    # Without the ears.
    middle = np.array([0.0, 0.5 * (points[:, 2].min() + points[:, 2].max())])
    points = points[np.abs(points[:, 0]) < 0.084]
    band = outline(points, middle, turns) + room
    rows, places = 11, []
    high = top + 0.017 - brow
    for row in range(rows):
        t = row / (rows - 1)
        rise = np.sin(t * np.pi / 2) ** 0.92
        far = band * (np.cos(t * np.pi / 2) ** 0.62 if row < rows - 1 else 0.0)
        # The front stands up straighter than the back.
        front = 0.012 * np.clip(np.cos(turns), 0.0, 1.0) ** 2 * np.sin(t * np.pi) ** 1.2
        tilt = -0.016 * (1.0 - np.cos(turns)) * 0.5 * (1.0 - t)
        places.append(np.stack([far * np.sin(turns), brow + high * rise + tilt, middle[1] + far * np.cos(turns) + front], 1))
    count = len(turns)
    faces = [[r * count + i, r * count + (i + 1) % count, (r + 1) * count + (i + 1) % count, (r + 1) * count + i] for r in range(rows - 1) for i in range(count)]
    crown = Cloth(np.concatenate(places), faces, np.full(len(faces), stuff[0]))
    # The peak bends down on both sides.
    across = np.linspace(-1.0, 1.0, 15)
    edge = np.radians(63.0) * across
    near = np.interp(edge, turns, band)
    start = np.stack([near * np.sin(edge), np.full(15, brow + 0.002), middle[1] + near * np.cos(edge)], 1)
    rings = []
    for depth in np.linspace(0.0, 1.0, 5):
        long = 0.071 * (1.0 - np.abs(across) ** 2.6)
        out = start + np.stack([0.10 * start[:, 0] * depth, -0.010 * depth**1.3 - 0.030 * across**2 * depth**0.6 * (0.35 + 0.65 * depth), long * depth], 1)
        rings.append(out)
    upper = np.concatenate(rings)
    lower = upper - [0.0, 0.003, 0.0]
    faces = [[r * 15 + i, r * 15 + i + 1, (r + 1) * 15 + i + 1, (r + 1) * 15 + i] for r in range(4) for i in range(14)]
    peak = Cloth(upper, [face[::-1] for face in faces], np.full(len(faces), stuff[1]))
    peak.join(Cloth(lower, faces, np.full(len(faces), stuff[1])))
    rim = [4 * 15 + i for i in range(15)]
    sides = [[rim[i], rim[i + 1], rim[i + 1] + 75, rim[i] + 75] for i in range(14)]
    peak.faces += sides
    peak.stuff = np.concatenate([peak.stuff, np.full(len(sides), stuff[1])])
    crown.join(peak)
    if back:
        turn = np.array([-1.0, 1.0, -1.0])
        crown.places = (crown.places - [0, 0, middle[1]]) * turn + [0, 0, middle[1]]
    return crown


def fold(cloth, deep=0.014, thick=0.0025, only=None):
    """Turns the open edges in, so that the cloth looks as thick as it is."""
    normals = cloth.normals()
    for loop in cloth.rims():
        if only is not None and not only(cloth.places[loop].mean(0)):
            continue
        cloth.hems.append(list(loop))
        # Away from the edge and into the cloth: against the way it goes on.
        inside = np.zeros((len(loop), 3))
        place = {it: index for index, it in enumerate(loop)}
        for face in cloth.faces:
            own = [it for it in face if it in place]
            if own and len(own) < len(face):
                rest = cloth.places[[it for it in face if it not in place]].mean(0)
                for it in own:
                    inside[place[it]] += rest - cloth.places[it]
        inside /= np.maximum(np.linalg.norm(inside, axis=1, keepdims=True), 1e-9)
        edge, out = cloth.places[loop], normals[loop]
        kind = cloth.stuff[0]
        cloth.rows(loop, [edge - out * thick, edge - out * (thick + 0.0008) + inside * deep], kind)
    return cloth


def neck_loop(cloth):
    inside = [it for it in cloth.rims() if abs(cloth.places[it][:, 0].mean()) < 0.03]
    return max(inside, key=lambda it: cloth.places[it][:, 1].mean())


def around_neck(cloth, loop):
    """For every place of the opening: the way out from the neck, and under which angle
    it lies, from 0 in front to pi behind."""
    ring = cloth.places[loop]
    middle = 0.5 * (ring.min(0) + ring.max(0))
    way = ring - middle
    way[:, 1] = 0.0
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    return way, np.abs(np.arctan2(way[:, 0], way[:, 2]))


def binding(cloth, stuff, high=0.015):
    """The ribbed band around the neck of a T-shirt."""
    loop = neck_loop(cloth)
    way, _ = around_neck(cloth, loop)
    ring = cloth.places[loop]
    up = np.array([0.0, 1.0, 0.0])
    rings = [ring + way * 0.0012 + up * 0.002, ring - way * 0.0030 + up * high * 0.6, ring - way * 0.0070 + up * high, ring - way * 0.0088 + up * high * 0.8]
    cloth.rows(loop, rings, stuff)
    return cloth


def smooth_ring(ring, terms=4):
    """The opening of a neck without all its small bumps, the same on both sides: a
    function of the angle, 0 in front, that gives places on it."""
    middle = 0.5 * (ring.min(0) + ring.max(0))
    turn = np.arctan2(ring[:, 0], ring[:, 2] - middle[2])
    far = np.hypot(ring[:, 0], ring[:, 2] - middle[2])
    waves = lambda at: np.stack([np.cos(k * at) for k in range(terms)], 1)
    level = np.linalg.lstsq(waves(turn), far, rcond=None)[0]
    high = np.linalg.lstsq(waves(turn), ring[:, 1], rcond=None)[0]

    def at(turn):
        away = waves(turn) @ level
        return np.stack([away * np.sin(turn), waves(turn) @ high, middle[2] + away * np.cos(turn)], 1)

    return at


def collar(cloth, stuff, scale=1.0):
    """The collar of a shirt, which stands up and folds over. In front it is open, and
    its two points lie on the chest."""
    at = smooth_ring(cloth.places[neck_loop(cloth)])
    columns = 72
    first = 0.20
    turn = np.linspace(first, 2 * np.pi - first, columns)
    front = np.minimum(turn, 2 * np.pi - turn)
    left = np.where(turn < np.pi, 1.0, -1.0)
    stand = np.interp(front, [0.2, 0.7, 1.6, np.pi], [0.017, 0.026, 0.030, 0.032]) * scale
    fall = np.interp(front, [0.2, 0.45, 0.9, 1.6, np.pi], [0.062, 0.058, 0.047, 0.043, 0.042]) * scale
    point = smooth(1.0, 0.2, front)
    up = np.array([0.0, 1.0, 0.0])
    rows = []
    # Up inside, over the fold, and down outside: outwards, up, and how far it has fallen.
    for out, high, down in ((-0.003, -0.10, 0.0), (-0.002, 0.45, 0.0), (0.0, 0.90, 0.0), (0.003, 1.05, 0.0), (0.0070, 0.98, 0.0), (0.0105, 0.80, 0.12), (0.0150, 0.60, 0.40), (0.0195, 0.45, 0.70), (0.0225, 0.35, 1.0)):
        # The front edges slant away from the middle.
        ring = at(turn + left * point * 0.42 * down)
        middle = np.array([0.0, 0.0, ring[:, 2].mean()])
        way = (ring - middle) * [1.0, 0.0, 1.0]
        way /= np.linalg.norm(way, axis=1, keepdims=True)
        # On the chest it lies further ahead the lower it gets.
        ahead = np.array([0.0, 0.0, 1.0]) * (0.36 * (fall * down) * point)[:, None]
        rows.append(ring + way * (out * scale) + up * (stand * min(high, 1.05) if down == 0.0 else stand * 0.98 - fall * down)[:, None] + ahead)
    places = np.concatenate(rows)
    faces = [[r * columns + i, r * columns + i + 1, (r + 1) * columns + i + 1, (r + 1) * columns + i] for r in range(len(rows) - 1) for i in range(columns - 1)]
    piece = Cloth(places, faces, np.full(len(faces), stuff))
    outside = np.arange(len(places)) >= 5 * columns
    below = cloth.tree()
    # It lies on the shirt, and nowhere in it.
    for _ in range(5):
        room = np.where(outside, 0.0075, -1.0)
        off(piece, [below], room)
        piece.soften(1, 0.35, outside.astype(float), hold_rims=True)
    off(piece, [below], np.where(outside, 0.0060, -1.0))
    cloth.join(piece)
    return cloth


def lined(cloth, tree, room, rounds=9):
    """Lifts cloth off what is below it as a whole where any of it is too close, so that
    it stays even: thick cloth with a lining shows nothing of what it covers."""
    edges = cloth.edges()
    edges = np.concatenate([edges, edges[:, ::-1]])
    degree = np.maximum(np.bincount(edges[:, 0], minlength=len(cloth.places)), 1)
    for _ in range(4):
        need = np.zeros(len(cloth.places))
        for index, place in enumerate(cloth.places):
            at = Vector(place)
            found, normal, _, _ = tree.find_nearest(at, 0.08)
            if found is not None:
                need[index] = max(room - (at - found).dot(normal), 0.0)
        if need.max() < 1e-4:
            break
        for _ in range(rounds):
            most = need.copy()
            np.maximum.at(most, edges[:, 0], need[edges[:, 1]])
            need = most
        for _ in range(rounds):
            mean = np.zeros(len(need))
            np.add.at(mean, edges[:, 0], need[edges[:, 1]])
            need = 0.5 * need + 0.5 * mean / degree
        cloth.places += cloth.normals() * need[:, None]
    return cloth


def swimwear(tailor, stuff):
    """A plain two-piece for the beach, cut from the skin and evened out over it. Returns
    it, and for every vertex of the skin how far below it that lies."""
    s, skin = tailor.scale, tailor.skin
    y, z = skin.places[:, 1], skin.places[:, 2]
    torso = tailor.arms(skin.places) < 0.4
    level = torso & (np.abs(y - tailor.hips) < 0.02)
    middle = 0.5 * (z[level].min() + z[level].max())
    side = np.abs(skin.places[:, 0])
    chest = torso & (y > tailor.waist + 0.08 * s) & (y < tailor.armpit + 0.03 * s) & (side > 0.035 * s) & (side < 0.13 * s)
    peak = skin.places[chest][skin.places[chest][:, 2].argmax()]

    def brief(places):
        """From the hips down to a line around each leg, lower behind."""
        side, y, z = np.abs(places[:, 0]), places[:, 1], places[:, 2]
        behind = smooth(middle + 0.02, middle - 0.03, z)
        along = np.clip((side - 0.030 * s) / (0.135 * s), 0.0, 1.0)
        rise = tailor.hips + 0.062 * s - (tailor.crotch - 0.012 * s)
        leg = tailor.crotch - 0.012 * s + rise * (along**1.05 * (1.0 - behind) + along**2.3 * behind)
        top = tailor.hips + 0.078 * s - 0.012 * s * smooth(0.10, 0.0, side) * (1.0 - behind)
        value = np.minimum(top - y, (y - leg) * 0.8)
        return np.where(tailor.arms(places) < 0.4, value, -0.01)

    def band(places):
        """Covers all of the chest, and goes around the back as a broad strap."""
        side, y, z = np.abs(places[:, 0]), places[:, 1], places[:, 2]
        front = smooth(middle, middle + 0.05, z)
        upper = peak[1] + (0.030 + 0.034 * np.exp(-(((side - abs(peak[0])) / (0.040 * s)) ** 2))) * s * front + 0.004 * s * (1.0 - front)
        lower = peak[1] - (0.064 * front + 0.034 * (1.0 - front)) * s
        return np.where(tailor.arms(places) < 0.3, np.minimum(upper - y, y - lower), -0.01)

    made = None
    tree = skin.tree()
    near = [face for face in tailor.torso_faces if tailor.crotch - 0.08 * s < y[face].mean() < tailor.neck]
    fine = Cloth(skin.places.copy(), [face[:] for face in near]).tidy().finer(1)
    for value, rounds in ((brief, 24), (band, 60)):
        piece = largest(Cloth(fine.places.copy(), [f[:] for f in fine.faces]).cut(value(fine.places)))
        piece.soften_rims(6)
        # Even, but always above the skin.
        piece.soften(rounds, 0.6)
        lined(piece, tree, 0.0045)
        piece.soften(6, 0.5)
        lined(piece, tree, 0.0036)
        piece.stuff[:] = stuff
        made = piece if made is None else made.join(piece)
    # Two straps from the top over the shoulders to the band behind.
    root = tailor.at["Neck"]
    for sign in (1.0, -1.0):
        x = np.array([abs(peak[0]) * 1.02, 0.104 * s, 0.072 * s]) * sign
        front, behind = peak[1] + 0.058 * s, peak[1] - 0.004 * s
        line, outs = [], []
        for t in np.linspace(0.0, 1.0, 34):
            # Around the shoulder on half an ellipse, and from there onto the skin.
            turn = np.pi * t
            across = np.interp(t, [0.0, 0.5, 1.0], x)
            high = root[1] - 0.030 * s
            base = front + (behind - front) * t
            at = np.array([across, base + (high - base) * np.sin(turn), root[2] - 0.015 * s + 0.16 * s * np.cos(turn)])
            found, normal, _, _ = tree.find_nearest(Vector(at))
            line.append(np.array(found))
            outs.append(np.array(normal))
        line, outs = np.array(line), np.array(outs)
        for _ in range(4):
            line[1:-1] = 0.25 * line[:-2] + 0.5 * line[1:-1] + 0.25 * line[2:]
            outs[1:-1] = 0.25 * outs[:-2] + 0.5 * outs[1:-1] + 0.25 * outs[2:]
        for index, at in enumerate(line):
            found, normal, _, _ = tree.find_nearest(Vector(at))
            line[index] = np.array(found) + np.array(normal) * 0.0032
        made.join(ribbon(line, outs / np.linalg.norm(outs, axis=1, keepdims=True), 0.011 * s, 0.0024, stuff))
    return made, np.maximum(brief(skin.places), band(skin.places))
