"""What the night club is put together from: flat patches, boxes, turned and bent
shapes, and models that others have made. Everything ends up in one heap of corners
and faces, each of which knows its room, its material and how it is lit.

Axes as in Blender, seen from the street: x to the right, y inwards, z up, in metres
from the middle of the front of the plot. Pictures count from their lower left corner."""

import math

import numpy as np

TAU = math.tau


def vec(*xyz):
    return np.array(xyz, dtype=np.float64)


def unit(v):
    v = np.asarray(v, dtype=np.float64)
    return v / max(np.linalg.norm(v), 1e-12)


def linear(srgb):
    c = np.asarray(srgb, dtype=np.float64)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def turn(degrees, tilt=0.0, roll=0.0):
    """Turned to the left seen from above, after a tilt forwards and a roll."""
    a, b, c = math.radians(degrees), math.radians(tilt), math.radians(roll)
    rz = np.array([[math.cos(a), -math.sin(a), 0], [math.sin(a), math.cos(a), 0], [0, 0, 1]])
    rx = np.array([[1, 0, 0], [0, math.cos(b), -math.sin(b)], [0, math.sin(b), math.cos(b)]])
    ry = np.array([[math.cos(c), 0, math.sin(c)], [0, 1, 0], [-math.sin(c), 0, math.cos(c)]])
    return rz @ rx @ ry


class Heap:
    """Faces with everything that is known about them. Corners are not shared yet."""

    def __init__(self):
        self.corners = []  # position 3, normal 3, picture 2, tint 4, place on its patch 2
        self.faces = []  # four corners, the last twice for a triangle
        self.about = []  # material, room, patch, and how large the thing is
        self.count = 0
        self.patches = []  # how wide and high each is, in metres
        self.finer = []  # how many times finer than usual each is lit
        self.solids = []  # what one bumps into: see `solid`
        self.lamps = []
        self.palms = []  # where the game grows its own, and how large
        self.heads = []  # moving lamps above the dance floor
        self.beams = []  # what a projector throws
        self.places = []  # where people are, and what they do there
        self.gates = []  # what one sees through from one room into another
        self.mirrors = []  # glass in which people see themselves
        self.spaces = []  # how far each room reaches
        self.brighter = {}  # how many times stronger the lamps of a room are than written
        self.room = 0

    def add(self, places, normals, pictures, tints, faces, material, patch=-1, on_patch=None):
        n = len(places)
        rows = np.zeros((n, 14))
        rows[:, 0:3] = places
        rows[:, 3:6] = normals
        rows[:, 6:8] = pictures
        rows[:, 8:12] = tints
        if on_patch is not None:
            rows[:, 12:14] = on_patch
        faces = np.asarray(faces, dtype=np.int64)
        if faces.shape[1] == 3:
            faces = np.concatenate([faces, faces[:, 2:3]], axis=1)
        self.corners.append(rows)
        self.faces.append(faces + self.count)
        across = float(np.linalg.norm(rows[:, 0:3].max(0) - rows[:, 0:3].min(0)))
        about = np.zeros((len(faces), 4), dtype=np.int64)
        about[:, 0], about[:, 1], about[:, 2] = material, self.room, patch
        about[:, 3] = 0 if across > 1.0 else 1 if across > 0.36 else 2 if across > 0.13 else 3
        self.about.append(about)
        self.count += n

    def patch(self, width, height, finer=1.0):
        self.patches.append((max(width, 0.01), max(height, 0.01)))
        self.finer.append(finer)
        return len(self.patches) - 1

    def joined(self):
        return np.concatenate(self.corners), np.concatenate(self.faces), np.concatenate(self.about)


class Kit:
    """Builds into a heap. A kit can stand somewhere else and be turned."""

    def __init__(self, heap, materials, at=(0, 0, 0), rotation=None, scale=1.0):
        self.heap = heap
        self.materials = materials
        self.at = np.asarray(at, dtype=np.float64)
        self.rotation = np.eye(3) if rotation is None else rotation
        self.scale = scale

    def placed(self, at, degrees=0.0, tilt=0.0, roll=0.0, scale=1.0):
        """The same kit somewhere else."""
        at = self.at + self.rotation @ (np.asarray(at, dtype=np.float64) * self.scale)
        return Kit(self.heap, self.materials, at, self.rotation @ turn(degrees, tilt, roll), self.scale * scale)

    def world(self, places):
        return np.asarray(places, dtype=np.float64) * self.scale @ self.rotation.T + self.at

    def turned(self, ways):
        return np.asarray(ways, dtype=np.float64) @ self.rotation.T

    def mesh(self, places, normals, pictures, faces, material, tint=(1, 1, 1), glow=1.0):
        """Anything at all. Pictures are in metres, or shares of a picture that is not laid out."""
        places = np.asarray(places, dtype=np.float64)
        m = self.materials[material]
        pictures = np.asarray(pictures, dtype=np.float64) / m.size
        tints = np.ones((len(places), 4))
        tint = np.asarray(tint, dtype=np.float64)
        tints[:, :3] = tint if tint.ndim == 2 else tint[None, :3]
        tints[:, 3] = glow
        self.heap.add(self.world(places), self.turned(normals), pictures, tints, faces, m.number)

    # Flat things.

    def quad(self, places, material, tint=(1, 1, 1), pictures=None, fine=0.0, glow=1.0, spin=False, shift=(0, 0)):
        """Four corners, counted against the clock as seen from its front. With `fine`
        it is divided into pieces no larger than that, so that light can change across it."""
        a, b, c, d = (np.asarray(it, dtype=np.float64) for it in places)
        n = unit(np.cross(c - a, d - b))
        u = unit(b - a)
        across, up = np.linalg.norm(b - a), np.linalg.norm(d - a)
        nu = max(1, math.ceil(across * self.scale / fine)) if fine else 1
        nv = max(1, math.ceil(up * self.scale / fine)) if fine else 1
        s, t = np.meshgrid(np.linspace(0, 1, nu + 1), np.linspace(0, 1, nv + 1))
        s, t = s.ravel()[:, None], t.ravel()[:, None]
        p = (a * (1 - s) + b * s) * (1 - t) + (d * (1 - s) + c * s) * t
        if pictures is None:
            v = np.cross(n, u)
            uv = np.stack([(p - a) @ u, (p - a) @ v], axis=1) + np.asarray(shift)
            if spin:
                uv = uv[:, ::-1] * (1, -1)
        else:
            q = [np.asarray(it, dtype=np.float64) for it in pictures]
            uv = ((q[0] * (1 - s) + q[1] * s) * (1 - t) + (q[3] * (1 - s) + q[2] * s) * t) * self.materials[material].size
        self.mesh(p, np.repeat(n[None], len(p), 0), uv, grid(nu, nv), material, tint, glow)

    def box(self, low, high, material, tint=(1, 1, 1), bevel=0.0, fine=0.0, skip="", spin=False, shift=None, glow=1.0):
        """A straight box, with its edges taken off if `bevel` says how far. `skip` leaves
        out sides: w and e across, s and n in depth, d and u."""
        lo, hi = np.minimum(low, high).astype(float), np.maximum(low, high).astype(float)
        size = hi - lo
        b = min(bevel, 0.45 * size.min())
        if shift is None:
            # Two boxes next to each other do not show the same piece of wood.
            shift = np.modf(np.abs(lo) * (1.618, 2.414, 3.303))[0] * 3.0
        (x0, y0, z0), (x1, y1, z1) = lo, hi

        def side(name, corners, n, uv):
            if name in skip:
                return
            nu = nv = 1
            if fine:
                nu = max(1, math.ceil(np.linalg.norm(corners[1] - corners[0]) * self.scale / fine))
                nv = max(1, math.ceil(np.linalg.norm(corners[3] - corners[0]) * self.scale / fine))
            s, t = np.meshgrid(np.linspace(0, 1, nu + 1), np.linspace(0, 1, nv + 1))
            s, t = s.ravel()[:, None], t.ravel()[:, None]
            a, bb, c, d = corners
            p = (a * (1 - s) + bb * s) * (1 - t) + (d * (1 - s) + c * s) * t
            uv = p[:, uv] + shift[uv]
            # The grain runs along the longer side.
            if spin:
                uv = uv[:, ::-1]
            self.mesh(p, np.repeat(vec(*n)[None], len(p), 0), uv, grid(nu, nv), material, tint, glow)

        def at(x, y, z):
            return vec(x, y, z)

        side("s", [at(x0 + b, y0, z0 + b), at(x1 - b, y0, z0 + b), at(x1 - b, y0, z1 - b), at(x0 + b, y0, z1 - b)], (0, -1, 0), [0, 2])
        side("n", [at(x1 - b, y1, z0 + b), at(x0 + b, y1, z0 + b), at(x0 + b, y1, z1 - b), at(x1 - b, y1, z1 - b)], (0, 1, 0), [0, 2])
        side("w", [at(x0, y1 - b, z0 + b), at(x0, y0 + b, z0 + b), at(x0, y0 + b, z1 - b), at(x0, y1 - b, z1 - b)], (-1, 0, 0), [1, 2])
        side("e", [at(x1, y0 + b, z0 + b), at(x1, y1 - b, z0 + b), at(x1, y1 - b, z1 - b), at(x1, y0 + b, z1 - b)], (1, 0, 0), [1, 2])
        side("u", [at(x0 + b, y0 + b, z1), at(x1 - b, y0 + b, z1), at(x1 - b, y1 - b, z1), at(x0 + b, y1 - b, z1)], (0, 0, 1), [0, 1])
        side("d", [at(x0 + b, y1 - b, z0), at(x1 - b, y1 - b, z0), at(x1 - b, y0 + b, z0), at(x0 + b, y0 + b, z0)], (0, 0, -1), [0, 1])
        if b <= 0.0:
            return
        r = 0.7071
        inner = [(x0 + b, x1 - b), (y0 + b, y1 - b), (z0 + b, z1 - b)]
        outer = [(x0, x1), (y0, y1), (z0, z1)]
        names = ["we", "sn", "du"]
        for axis in range(3):
            i, j = [it for it in range(3) if it != axis]
            for si in (0, 1):
                for sj in (0, 1):
                    if names[i][si] in skip or names[j][sj] in skip:
                        continue
                    n = np.zeros(3)
                    n[i], n[j] = (-r, r)[si], (-r, r)[sj]
                    p = np.zeros((4, 3))
                    for k, (along, one) in enumerate([(0, True), (1, True), (1, False), (0, False)]):
                        p[k, axis] = inner[axis][along]
                        p[k, i] = outer[i][si] if one else inner[i][si]
                        p[k, j] = inner[j][sj] if one else outer[j][sj]
                    if np.dot(np.cross(p[1] - p[0], p[3] - p[0]), n) < 0:
                        p = p[::-1]
                    uv = np.stack([p[:, axis], p[:, i]], axis=1)
                    if spin:
                        uv = uv[:, ::-1]
                    self.mesh(p, np.repeat(n[None], 4, 0), uv, [[0, 1, 2, 3]], material, tint, glow)

    def beam(self, a, b, wide, high, material, tint=(1, 1, 1), bevel=0.0, fine=0.8):
        """A straight piece of timber from one place to another, resting on its middle."""
        a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
        long = np.linalg.norm(b - a)
        ahead = unit(b - a)
        side = unit(np.cross(ahead, (0, 0, 1))) if abs(ahead[2]) < 0.999 else vec(1, 0, 0)
        up = np.cross(side, ahead)
        inner = Kit(self.heap, self.materials, self.world(a), self.rotation @ np.stack([side, ahead, up], axis=1), self.scale)
        inner.box((-wide / 2, 0, -high / 2), (wide / 2, long, high / 2), material, tint, bevel, fine, spin=True,
                  shift=np.modf(np.abs(a) * (1.618, 2.414, 3.303))[0] * 3.0)

    # Round things.

    def lathe(self, profile, material, tint=(1, 1, 1), sides=16, smooth=40.0, glow=1.0, arc=TAU, start=0.0):
        """Turned around the upright axis: points of radius and height, from below."""
        p = np.asarray(profile, dtype=np.float64)
        d = np.diff(p, axis=0)
        long = np.maximum(np.linalg.norm(d, axis=1), 1e-9)
        slopes = np.stack([d[:, 1], -d[:, 0]], axis=1) / long[:, None]
        # Every ring twice, so that sharp edges stay sharp.
        rings, normals, heights = [], [], []
        total = np.concatenate([[0], np.cumsum(long)])
        for k in range(len(d)):
            for end in (0, 1):
                n = slopes[k]
                other = k - 1 if end == 0 else k + 1
                if 0 <= other < len(d) and np.dot(slopes[other], n) > math.cos(math.radians(smooth)):
                    n = unit(slopes[other] * long[other] + n * long[k])
                rings.append(p[k + end])
                normals.append(n)
                heights.append(total[k + end])
        angles = start + np.linspace(0, arc, sides + 1)
        cos, sin = np.cos(angles), np.sin(angles)
        rings, normals = np.array(rings), np.array(normals)
        places = np.stack([rings[:, :1] * cos, rings[:, :1] * sin, np.repeat(rings[:, 1:], sides + 1, 1)], axis=2)
        ways = np.stack([normals[:, :1] * cos, normals[:, :1] * sin, np.repeat(normals[:, 1:], sides + 1, 1)], axis=2)
        widest = p[:, 0].max()
        uv = np.stack([np.repeat((angles * widest)[None], len(rings), 0), np.repeat(np.array(heights)[:, None], sides + 1, 1)], axis=2)
        faces = []
        for k in range(len(d)):
            low, high = 2 * k * (sides + 1), (2 * k + 1) * (sides + 1)
            i = np.arange(sides)
            faces.append(np.stack([low + i, low + i + 1, high + i + 1, high + i], axis=1))
        self.mesh(places.reshape(-1, 3), ways.reshape(-1, 3), uv.reshape(-1, 2), np.concatenate(faces), material, tint, glow)

    def rod(self, a, b, radius, material, tint=(1, 1, 1), sides=8, end=None, caps=False, fine=0.8, glow=1.0):
        a, b = np.asarray(a, dtype=float), np.asarray(b, dtype=float)
        n = max(1, math.ceil(np.linalg.norm(b - a) * self.scale / fine))
        self.tube([a + (b - a) * k / n for k in range(n + 1)], np.linspace(radius, radius if end is None else end, n + 1),
                  material, tint, sides, caps=caps, glow=glow)

    def tube(self, points, radius, material, tint=(1, 1, 1), sides=6, closed=False, caps=False, glow=1.0, flat=1.0):
        """Round along a line. With `flat` it is so much thinner in one direction."""
        p = np.asarray(points, dtype=np.float64)
        n = len(p)
        radius = np.broadcast_to(np.asarray(radius, dtype=float), (n,))
        ahead = np.zeros_like(p)
        if closed:
            ahead = np.roll(p, -1, 0) - np.roll(p, 1, 0)
        else:
            ahead[1:-1] = p[2:] - p[:-2]
            ahead[0], ahead[-1] = p[1] - p[0], p[-1] - p[-2]
        ahead /= np.maximum(np.linalg.norm(ahead, axis=1, keepdims=True), 1e-12)
        first = np.cross(ahead[0], (0, 0, 1))
        if np.linalg.norm(first) < 1e-3:
            first = np.cross(ahead[0], (1, 0, 0))
        side = unit(first)
        rings, ways = [], []
        angles = np.linspace(0, TAU, sides + 1)
        for k in range(n + (1 if closed else 0)):
            j = k % n
            side = unit(side - ahead[j] * np.dot(side, ahead[j]))
            up = np.cross(side, ahead[j])
            way = np.cos(angles)[:, None] * side + np.sin(angles)[:, None] * up
            rings.append(p[j] + radius[j] * (np.cos(angles)[:, None] * side + flat * np.sin(angles)[:, None] * up))
            ways.append(way)
        m = len(rings)
        along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(np.concatenate([p, p[:1]]) if closed else p, axis=0), axis=1))])
        uv = np.stack([np.repeat((angles * radius.max())[None], m, 0), np.repeat(along[:m, None], sides + 1, 1)], axis=2)
        faces = grid(sides, m - 1)
        self.mesh(np.concatenate(rings), np.concatenate(ways), uv.reshape(-1, 2), faces[:, ::-1], material, tint, glow)
        if caps and not closed:
            for ring, way in ((rings[0], -ahead[0]), (rings[-1], ahead[-1])):
                self.fan(ring[:-1] if np.dot(way, ahead[0]) < 0 else ring[:-1][::-1], way, material, tint, glow)

    def fan(self, ring, normal, material, tint=(1, 1, 1), glow=1.0, pictures=None):
        """A flat face with any number of corners that bulges nowhere inwards."""
        ring = np.asarray(ring, dtype=np.float64)
        normal = unit(normal)
        a = ring[0]
        area = sum(np.dot(np.cross(ring[i] - a, ring[i + 1] - a), normal) for i in range(1, len(ring) - 1))
        if area < 0:
            ring = ring[::-1]
            pictures = None if pictures is None else np.asarray(pictures)[::-1]
        n = len(ring)
        if pictures is None:
            u = unit(np.cross((0, 0, 1), normal)) if abs(normal[2]) < 0.9 else vec(1, 0, 0)
            v = np.cross(normal, u)
            uv = np.stack([ring @ u, ring @ v], axis=1)
        else:
            uv = np.asarray(pictures, dtype=float) * self.materials[material].size
        faces = [[0, i, i + 1] for i in range(1, n - 1)]
        self.mesh(ring, np.repeat(normal[None], n, 0), uv, faces, material, tint, glow)

    def disc(self, at, radius, material, tint=(1, 1, 1), sides=20, up=1.0, glow=1.0, picture=False):
        angles = np.linspace(0, TAU, sides, endpoint=False)
        ring = np.asarray(at) + radius * np.stack([np.cos(angles), np.sin(angles), 0 * angles], axis=1)
        whole = np.stack([0.5 + 0.5 * np.cos(angles), 0.5 + 0.5 * np.sin(angles)], axis=1) if picture else None
        self.fan(ring, (0, 0, up), material, tint, glow, whole)

    def ball(self, at, radius, material, tint=(1, 1, 1), sides=12, rings=6, glow=1.0, squash=1.0):
        angles = np.linspace(-0.5 * math.pi, 0.5 * math.pi, rings + 1)
        self.placed(at).lathe(np.stack([radius * np.cos(angles), radius * squash * np.sin(angles)], axis=1), material, tint, sides, 95.0, glow)

    def surface(self, f, nu, nv, material, tint=(1, 1, 1), both=False, metres=None, glow=1.0):
        """Whatever a function of two shares from 0 to 1 says, seen from its front, where
        the first grows to the right and the second one up. `both` shows its back as well."""
        s, t = np.meshgrid(np.linspace(0, 1, nu + 1), np.linspace(0, 1, nv + 1))
        p = np.asarray(f(s, t), dtype=np.float64)
        if p.shape[0] == 3:
            p = np.moveaxis(p, 0, -1)
        du = np.gradient(p, axis=1)
        dv = np.gradient(p, axis=0)
        n = np.cross(du, dv)
        n /= np.maximum(np.linalg.norm(n, axis=2, keepdims=True), 1e-12)
        if metres is None:
            wide = np.linalg.norm(np.diff(p, axis=1), axis=2).sum(1).mean()
            high = np.linalg.norm(np.diff(p, axis=0), axis=2).sum(0).mean()
            metres = (wide, high)
        uv = np.stack([s * metres[0], t * metres[1]], axis=2).reshape(-1, 2)
        faces = grid(nu, nv)
        p, n = p.reshape(-1, 3), n.reshape(-1, 3)
        self.mesh(p, n, uv, faces, material, tint, glow)
        if both:
            self.mesh(p - n * 0.002, -n, uv, faces[:, ::-1], material, tint, glow)

    # Large flat patches, whose light is kept in a picture of its own.

    def patch(self, corner, u, v, width, height, material, holes=(), tint=(1, 1, 1), finer=1.0, shift=(0, 0), spin=False, outline=None, scale=1.0):
        """A flat piece of a wall, floor or ceiling, from its lower left corner to the
        right and up as seen from its front. Holes are left, low, right and high, or a
        function that says how high the hole is at a place: see `arch`."""
        corner, u, v = np.asarray(corner, float), unit(u), unit(v)
        n = np.cross(u, v)
        number = self.heap.patch(width, height, finer)
        m = self.materials[material]
        pieces = cut(width, height, holes) if outline is None else outline
        for piece in pieces:
            q = np.asarray(piece, dtype=np.float64)
            p = corner + q[:, :1] * u + q[:, 1:] * v
            uv = (q + np.asarray(shift)) * scale
            if spin:
                uv = uv[:, ::-1] * (1, -1)
            k = len(q)
            tints = np.ones((k, 4))
            tints[:, :3] = tint
            faces = [[0, 1, 2, 3]] if k == 4 else [[0, i, i + 1] for i in range(1, k - 1)]
            self.heap.add(self.world(p), np.repeat(self.turned(n)[None], k, 0), uv / m.size, tints, faces, m.number, number, q)

    # Models.

    def model(self, prop, tint=(1, 1, 1), glow=1.0):
        """A model from the library of props, where the kit stands."""
        for part in prop.parts:
            m = self.materials[part.material]
            tints = np.ones((len(part.places), 4))
            tints[:, :3] = tint
            tints[:, 3] = glow
            self.heap.add(self.world(part.places), self.turned(part.normals), part.pictures, tints, part.faces, m.number)

    # What one bumps into, and light.

    def solid(self, low, high, colour=None, look="plaster", kind="box", soft=False):
        """A box that nobody walks through. With a colour it is also what the club looks
        like from far away. `soft` ones are too small to be in the way of a camera."""
        self.heap.solids.append(dict(kind=kind, low=[float(it) for it in low], high=[float(it) for it in high], colour=colour,
                                     look=look, soft=soft, at=self.at.tolist(), turn=self.rotation.tolist(), scale=self.scale))

    def person(self, at, what, degrees=0.0, reach=0.0, arms=None, back=None):
        """Somebody who spends the evening there, and looks along y after that turn. `reach`
        is how far they go to both sides while they work, how much of a sofa's back is beside
        them, or how high the railing is that they lean on. `arms` tells where the left and
        the right arm can rest beside a seat, and `back` where they can on its back."""
        a = math.radians(degrees)
        way = self.turned((-math.sin(a), math.cos(a), 0.0))
        about = dict(at=self.world(at).round(3).tolist(), turn=round(math.degrees(math.atan2(-way[0], way[1])), 1), what=what, room=self.heap.room, reach=reach)
        about |= {name: them for name, them in (("arms", arms), ("back", back)) if them is not None and any(them)}
        self.heap.places.append(about)

    def lamp(self, at, colour, power, radius=0.05, aim=None, cone=120.0, blend=0.5, size=None, group="lamps"):
        """Light that is baked. `aim` makes it a spot, and `size` a shining rectangle."""
        power *= self.heap.brighter.get(self.heap.room, 1.0) if group == "lamps" else 1.0
        self.heap.lamps.append(dict(at=self.world(at).tolist(), colour=[float(it) for it in colour], power=float(power) * self.scale ** 2, radius=radius * self.scale,
                                    aim=None if aim is None else self.turned(unit(aim)).tolist(), along=self.turned((1.0, 0.0, 0.0)).tolist(),
                                    cone=cone, blend=blend, size=None if size is None else [float(it) * self.scale for it in size], group=group, room=self.heap.room))


def grid(nu, nv):
    i, j = np.meshgrid(np.arange(nu), np.arange(nv))
    a = (i + j * (nu + 1)).ravel()
    return np.stack([a, a + 1, a + nu + 2, a + nu + 1], axis=1)


def arch(left, right, spring, top, steps=10, low=0.0):
    """An opening with a round top: where it begins, how high its sides are, and how high
    its middle is."""
    return dict(left=left, right=right, spring=spring, top=top, steps=steps, low=low)


def arch_height(hole, x):
    half = 0.5 * (hole["right"] - hole["left"])
    t = np.clip((x - 0.5 * (hole["left"] + hole["right"])) / half, -1, 1)
    return hole["spring"] + (hole["top"] - hole["spring"]) * np.sqrt(np.maximum(1 - t * t, 0))


def cut(width, height, holes):
    """The pieces of a rectangle that are left around its holes."""
    marks = {0.0, float(width)}
    for hole in holes:
        if isinstance(hole, dict):
            steps = hole["steps"]
            t = -np.cos(np.linspace(0, math.pi, steps + 1))
            middle, half = 0.5 * (hole["left"] + hole["right"]), 0.5 * (hole["right"] - hole["left"])
            marks.update(float(np.clip(middle + half * it, 0, width)) for it in t)
        else:
            marks.update((float(np.clip(hole[0], 0, width)), float(np.clip(hole[2], 0, width))))
    marks = sorted(marks)
    pieces = []
    run = None
    for left, right in zip(marks, marks[1:]):
        if right - left < 1e-6:
            continue
        middle = 0.5 * (left + right)
        gaps = []
        slanted = False
        for hole in holes:
            if isinstance(hole, dict):
                if hole["left"] < middle < hole["right"]:
                    gaps.append((hole["low"], hole["low"], float(arch_height(hole, left)), float(arch_height(hole, right))))
                    slanted = True
            elif hole[0] < middle < hole[2]:
                gaps.append((hole[1], hole[1], hole[3], hole[3]))
        gaps.sort()
        parts, below = [], (0.0, 0.0)
        for low_l, low_r, high_l, high_r in gaps:
            if low_l > below[0] + 1e-6 or low_r > below[1] + 1e-6:
                parts.append((below[0], below[1], low_l, low_r))
            below = (high_l, high_r)
        if height > min(below) + 1e-6:
            parts.append((below[0], below[1], height, height))
        # Neighbours of the same shape become one piece.
        if run and run[2] == parts and not slanted:
            run = (run[0], right, parts)
        else:
            if run:
                pieces += [[(run[0], a), (run[1], b), (run[1], d), (run[0], c)] for a, b, c, d in run[2]]
            run = (left, right, parts)
        if slanted:
            pieces += [[(left, a), (right, b), (right, d), (left, c)] for a, b, c, d in parts]
            run = None
    if run:
        pieces += [[(run[0], a), (run[1], b), (run[1], d), (run[0], c)] for a, b, c, d in run[2]]
    return pieces


def welded(corners, faces, about):
    """Corners that agree in everything become one. Returns them with the faces between
    them, as triangles, and what is known about those."""
    # A corner belongs to one material, room and patch.
    owner = np.zeros((len(corners), 4))
    owner[faces.ravel()] = np.repeat(about, 4, 0)
    key = np.concatenate([np.round(corners[:, :3] * 20000), np.round(corners[:, 3:6] * 120), np.round(corners[:, 6:8] * 8192),
                          np.round(corners[:, 8:12] * 255), np.round(corners[:, 12:14] * 2000), owner], axis=1).astype(np.int64)
    key = np.ascontiguousarray(key).view(np.dtype((np.void, key.dtype.itemsize * key.shape[1])))
    _, first, back = np.unique(key, return_index=True, return_inverse=True)
    back = back.ravel()
    faces = back[faces]
    one = faces[:, [0, 1, 2]]
    two = faces[:, [0, 2, 3]]
    triangles = np.concatenate([one, two])
    known = np.concatenate([about, about])
    whole = (triangles[:, 0] != triangles[:, 1]) & (triangles[:, 1] != triangles[:, 2]) & (triangles[:, 0] != triangles[:, 2])
    return corners[first], owner[first].astype(np.int64), triangles[whole], known[whole]


def pack(sizes, side, gap=2):
    """Places rectangles of whole texels into a square, the highest first. Returns the
    lower left corner of each, or nothing if they do not fit."""
    order = sorted(range(len(sizes)), key=lambda i: (-sizes[i][1], -sizes[i][0]))
    places = [None] * len(sizes)
    x = y = row = 0
    for i in order:
        w, h = sizes[i][0] + 2 * gap, sizes[i][1] + 2 * gap
        if x + w > side:
            x, y, row = 0, y + row, 0
        if y + h > side or w > side:
            return None
        places[i] = (x + gap, y + gap)
        x += w
        row = max(row, h)
    return places
