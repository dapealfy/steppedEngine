"""Hair of all kinds. Strands grow out of the scalp, fall and lie on what is below
them, and each becomes a ribbon that shows many hairs side by side. Under the ribbons
lies a closed shape, which is all that there is to see from further away.

Places are as in body.py. Where a scalp begins is known on the mesh that all heads
are made from, so every head has the same places for it.
"""

import numpy as np
from mathutils import Vector

from body import smooth
from wear import Cloth

# The middle of the head on the mesh that all are made from, in metres.
MIDDLE = np.array([0.0, 0.735, 0.045])
# How far up the hair begins, in degrees, seen from there: ahead, over the temples, down
# to the ears and around to the nape.
AROUND = np.array([0, 25, 45, 58, 70, 80, 92, 104, 120, 140, 160, 180])
BEGINS = np.array([43, 42, 37, 27, 13, -4, -6, -19, -29, -37, -41, -42])


def seen_from_middle(places):
    """Under which angle around the head and how far up places are, in degrees."""
    way = places - MIDDLE
    far = np.linalg.norm(way, axis=1)
    around = np.degrees(np.arctan2(way[:, 0], way[:, 2]))
    up = np.degrees(np.arcsin(np.clip(way[:, 1] / np.maximum(far, 1e-9), -1.0, 1.0)))
    return around, up


def scalp(places, high=0.0, temples=0.0):
    """How many degrees inside of the hairline places are. `high` lifts it over the
    forehead, `temples` beside it."""
    around, up = seen_from_middle(places)
    side = np.abs(around)
    line = np.interp(side, AROUND, BEGINS)
    line = line + high * smooth(70, 30, side) + temples * np.exp(-(((side - 42.0) / 16.0) ** 2))
    return up - line


class Head:
    def __init__(self, tailor, high=0.0, temples=0.0, seed=1):
        base = tailor.body.base
        self.tailor = tailor
        self.flat = base.places[:13380] * 0.1
        self.skin = tailor.skin
        self.luck = np.random.default_rng(seed)
        self.tree = self.skin.tree()
        self.normals = self.skin.normals()
        self.inside = scalp(self.flat, high, temples)
        self.middle = self.place_of(MIDDLE)
        faces = [face for face in self.skin.faces if self.flat[face][:, 1].min() > 0.60 and self.inside[face].max() > 0.0]
        self.triangles = np.array([[f[0], f[i], f[i + 1]] for f in faces for i in range(1, len(f) - 1)])

    def place_of(self, place):
        """Where a place in the middle of the first head is in this one."""
        near = np.abs(self.flat - place)
        level = near[:, 1] < 0.012
        moved = self.skin.places[level & (self.flat[:, 1] > 0.6)]
        return np.array([0.0, moved[:, 1].mean(), 0.5 * (moved[:, 2].min() + moved[:, 2].max())])

    def roots(self, count, inside=1.5):
        """So many places on the scalp, spread evenly."""
        a, b, c = (self.skin.places[self.triangles[:, i]] for i in range(3))
        area = np.linalg.norm(np.cross(b - a, c - a), axis=1)
        picks = self.luck.choice(len(area), count * 9, p=area / area.sum())
        u, v = self.luck.random((2, len(picks)))
        over = u + v > 1.0
        u[over], v[over] = 1.0 - u[over], 1.0 - v[over]
        shares = np.stack([1.0 - u - v, u, v], 1)[:, :, None]
        corner = self.triangles[picks]
        places = (self.skin.places[corner] * shares).sum(1)
        flat = (self.flat[corner] * shares).sum(1)
        normal = (self.normals[corner] * shares).sum(1)
        depth = (self.inside[corner] * shares[:, :, 0]).sum(1)
        good = depth > inside
        places, flat, normal, depth = places[good], flat[good], normal[good], depth[good]
        # One after the other, each as far as possible from all before it.
        chosen = [0]
        away = np.linalg.norm(places - places[0], axis=1)
        while len(chosen) < min(count, len(places)):
            chosen.append(int(away.argmax()))
            away = np.minimum(away, np.linalg.norm(places - places[chosen[-1]], axis=1))
        normal = normal[chosen]
        return places[chosen], flat[chosen], normal / np.linalg.norm(normal, axis=1, keepdims=True), depth[chosen]

    def grow(self, roots, normals, starts, lengths, steps, fall=0.0, clear=0.003, follow=None, over=None, most=None, even=0):
        """Lets strands grow. Each begins in the direction `starts`, bends down as much as
        `fall` says, and lies no closer to the skin than `clear`. `follow` may turn the
        direction on the way: it gets the places, the directions and how far along it is.
        Down to the chin, no strand stands further off the skin than `most`."""
        chin = self.tailor.at["Neck"][1] + 0.045 * self.tailor.scale
        places, ways = roots + normals * 0.001, starts / np.linalg.norm(starts, axis=1, keepdims=True)
        clear = np.broadcast_to(clear, len(roots))
        most = None if most is None else np.broadcast_to(most, len(roots))
        lines, outs = [places.copy()], [normals.copy()]
        step = lengths / (steps - 1)
        for index in range(1, steps):
            t = index / (steps - 1)
            if follow is not None:
                ways = follow(places, ways, t)
            ways = ways + np.array([0.0, -1.0, 0.0]) * (fall * step)[:, None]
            ways /= np.linalg.norm(ways, axis=1, keepdims=True)
            new = places + ways * step[:, None]
            out = outs[-1].copy()
            for number in range(len(new)):
                for tree in (self.tree, *(over or ())):
                    found, normal, _, _ = tree.find_nearest(Vector(new[number]), 0.12)
                    if found is None:
                        continue
                    found, normal = np.array(found), np.array(normal)
                    side = (new[number] - found) @ normal
                    need = clear[number] * min(1.0, 0.25 + 2.5 * t)
                    if side < need:
                        new[number] += normal * (need - side)
                    elif most is not None and tree is self.tree and side > most[number] + need:
                        near = float(smooth(chin - 0.03, chin + 0.03, new[number][1]))
                        new[number] -= normal * (side - most[number] - need) * 0.7 * near
                    if tree is self.tree:
                        share = float(smooth(0.07, 0.02, side))
                        out[number] = out[number] * (1.0 - share) + normal * share
            way = new - places
            ways = way / np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)
            places = new
            lines.append(places.copy())
            outs.append(out / np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-9))
        lines, outs = np.stack(lines, 1), np.stack(outs, 1)
        # Hair bends, but it has no corners.
        for _ in range(even):
            lines[:, 1:-1] = 0.25 * lines[:, :-2] + 0.5 * lines[:, 1:-1] + 0.25 * lines[:, 2:]
            outs[:, 1:-1] = 0.25 * outs[:, :-2] + 0.5 * outs[:, 1:-1] + 0.25 * outs[:, 2:]
        if even:
            outs /= np.maximum(np.linalg.norm(outs, axis=2, keepdims=True), 1e-9)
            for number, line in enumerate(lines):
                for step in range(1, steps):
                    found, normal, _, _ = self.tree.find_nearest(Vector(line[step]), 0.05)
                    need = clear[number] * min(1.0, 0.25 + 2.5 * step / (steps - 1))
                    if found is not None and (side := (line[step] - np.array(found)) @ np.array(normal)) < need:
                        line[step] += np.array(normal) * (need - side)
        return lines, outs


def tangent(ways, normals):
    """Directions laid flat onto a surface."""
    flat = ways - normals * (ways * normals).sum(1, keepdims=True)
    return flat / np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-9)


class Ribbons:
    """Strands as strips. Each corner knows how far across and along its strip it is,
    and every strip has a number of its own from 0 to 1."""

    def __init__(self, lines, outs, wide, taper=0.55, seed=3, root=0.75):
        count, steps, _ = lines.shape
        ahead = np.gradient(lines, axis=1)
        ahead /= np.maximum(np.linalg.norm(ahead, axis=2, keepdims=True), 1e-9)
        across = np.cross(ahead, outs)
        across /= np.maximum(np.linalg.norm(across, axis=2, keepdims=True), 1e-9)
        t = np.linspace(0.0, 1.0, steps)
        shape = np.minimum(root + (1.0 - root) * t / 0.25, 1.0) * (1.0 - (1.0 - taper) * smooth(0.55, 1.0, t))
        half = 0.5 * np.broadcast_to(wide, count)[:, None, None] * shape[None, :, None]
        left, right = lines - across * half, lines + across * half
        # A strip is bent like a gutter, or it would look like paper.
        middle = lines + outs * half * 0.28
        self.places = np.stack([left, middle, right], 2).reshape(-1, 3)
        normal = np.cross(across, ahead)
        side = np.sign((normal * outs).sum(2, keepdims=True) + 1e-9)
        normal = normal * side
        self.normals = np.stack([normal - 0.45 * across, normal, normal + 0.45 * across], 2).reshape(-1, 3)
        self.normals /= np.linalg.norm(self.normals, axis=1, keepdims=True)
        u = np.broadcast_to(np.array([0.0, 0.5, 1.0]), (count, steps, 3))
        v = np.broadcast_to(t[None, :, None], (count, steps, 3))
        self.uv = np.stack([u, v], 3).reshape(-1, 2)
        luck = np.random.default_rng(seed).random(count)
        self.luck = np.repeat(luck, steps * 3)
        faces = []
        for strip in range(count):
            for step in range(steps - 1):
                for part in (0, 1):
                    a = (strip * steps + step) * 3 + part
                    faces.append([a, a + 1, a + 4, a + 3])
        self.faces = faces

    def join(self, other):
        first = len(self.places)
        for name in ("places", "normals", "uv", "luck"):
            setattr(self, name, np.concatenate([getattr(self, name), getattr(other, name)]))
        self.faces += [[it + first for it in face] for face in other.faces]
        return self


def hugging(head, way, hugs):
    """Where hair begins, the shape below it dives into the skin, so that nobody sees an
    edge. `hugs` is how far around the head it does so, in degrees from the front."""
    if hugs <= 0.0 or np.degrees(abs(np.arctan2(way[0], way[2]))) > hugs:
        return way
    far = np.linalg.norm(way)
    found, _, index, away = head.tree.ray_cast(Vector(head.middle + way / far * 0.3), Vector(-way / far), 0.3)
    if found is None:
        return way
    face = head.skin.faces[index]
    near = np.linalg.norm(head.skin.places[face] - np.array(found), axis=1)
    share = 1.0 / np.maximum(near, 1e-5)
    inside = float((head.inside[face] * share).sum() / share.sum())
    skin = 0.3 - away
    # Only between the hairline and a finger's breadth behind it.
    keep = float(smooth(3.0, 13.0, inside))
    return way / far * (skin - 0.004 + (max(far, skin) - skin + 0.004) * keep)


def shell(head, lines, sink=0.003, columns=30, low=None, skip=0, hugs=180.0, tips=0):
    """The closed shape below all strands: how far out they are, looked at from the
    middle of the head for what is above it and from the axis of the neck below."""
    middle = head.middle
    points = lines[:, skip:].reshape(-1, 3)
    # Points in between, so that no gap opens where strands are sparse.
    more = 0.5 * (lines[:, skip:-1] + lines[:, skip + 1 :]).reshape(-1, 3)
    points = np.concatenate([points, more])
    way = points - middle
    around = np.arctan2(way[:, 0], way[:, 2])
    level = np.hypot(way[:, 0], way[:, 2])
    above = way[:, 1] > 0.0
    far = np.where(above, np.linalg.norm(way, axis=1), level)
    down = np.where(above, np.arctan2(level, way[:, 1]) / (np.pi / 2), 1.0 - way[:, 1] / 0.10)
    rows = int(np.ceil(down.max() / 0.14)) + 1
    grid = np.full((rows, columns), np.nan)
    for row in range(rows):
        at = row * 0.14
        reach = 0.12
        near = np.abs(down - at) < reach
        for column in range(columns):
            turn = -np.pi + 2 * np.pi * column / columns
            apart = np.abs((around - turn + np.pi) % (2 * np.pi) - np.pi)
            wide = 0.20 if at > 0.5 else 0.20 / max(np.sin(at * np.pi / 2), 0.12)
            own = near & (apart < wide)
            if own.sum() >= 3:
                grid[row, column] = np.percentile(far[own], 72)
    if low is not None:
        grid[int(low / 0.14) :] = np.nan
    if tips:
        # Loose strands make the end of long hair, not an edge.
        for column in range(columns):
            last = np.nonzero(~np.isnan(grid[:, column]))[0]
            if len(last) and last[-1] * 0.14 > 1.0:
                grid[max(last[-1] - tips + 1, 0) :, column] = np.nan
    known = ~np.isnan(grid)
    filled = np.where(known, grid, 0.0)
    for _ in range(3):
        total, count = np.zeros_like(filled), np.zeros_like(filled)
        for dr, dc, share in ((0, 0, 2.0), (0, 1, 1.0), (0, -1, 1.0), (1, 0, 1.0), (-1, 0, 1.0)):
            moved = np.roll(filled, dc, 1)
            here = np.roll(known, dc, 1).astype(float)
            if dr:
                moved, here = np.roll(moved, dr, 0), np.roll(here, dr, 0)
                edge = 0 if dr > 0 else -1
                here[edge] = 0.0
            total += share * moved * here
            count += share * here
        filled = np.where(known, total / np.maximum(count, 1e-9), 0.0)
    places, number, uv = [], -np.ones((rows, columns), int), []
    for row in range(rows):
        at = row * 0.14
        for column in range(columns):
            if not known[row, column]:
                continue
            turn = -np.pi + 2 * np.pi * column / columns
            out = filled[row, column] - sink
            if at <= 1.0:
                angle = at * np.pi / 2
                place = [out * np.sin(angle) * np.sin(turn), out * np.cos(angle), out * np.sin(angle) * np.cos(turn)]
            else:
                place = [out * np.sin(turn), -(at - 1.0) * 0.10, out * np.cos(turn)]
            number[row, column] = len(places)
            places.append(middle + hugging(head, np.array(place), hugs))
            uv.append([column / columns, at / (rows * 0.14)])
    faces = []
    for row in range(rows - 1):
        for column in range(columns):
            after = (column + 1) % columns
            corners = [number[row, column], number[row + 1, column], number[row + 1, after], number[row, after]]
            if row == 0:
                corners = [corners[0], corners[1], corners[2]]
            corners = [it for it in corners if it >= 0]
            if len(set(corners)) >= 3:
                faces.append(corners)
    cloth = Cloth(np.array(places), faces)
    return cloth, np.array(uv)


class Hair:
    """What there is of somebody's hair: ribbons for close by, fewer and wider ones for a
    few metres further away, and the shape below them."""

    def __init__(self, ribbons, fewer, under, under_uv, curly=0.0):
        self.ribbons, self.fewer, self.under, self.under_uv = ribbons, fewer, under, under_uv
        self.curly = curly
        # Layers of short hair that stands close together.
        self.fur = []


def combed(head, lines, outs, wide, taper=0.5, root=0.75, sink=0.004, columns=30, share=0.42, **more):
    count = len(lines)
    some = np.sort(head.luck.permutation(count)[: int(count * share)])
    wide = np.broadcast_to(wide, count)
    under, uv = shell(head, lines, sink, columns, **more)
    return Hair(
        Ribbons(lines, outs, wide, taper, root=root),
        Ribbons(lines[some][:, ::2] if lines.shape[1] > 6 else lines[some], outs[some][:, ::2] if lines.shape[1] > 6 else outs[some], wide[some] * 1.55, taper, root=root),
        under,
        uv,
    )


def lifted(ways, normals, degrees):
    turn = np.radians(np.broadcast_to(degrees, len(ways)))[:, None]
    return ways * np.cos(turn) + normals * np.sin(turn)


class Fur:
    """Short dense hair: some copies of the skin one above the other, each with fewer
    holes than hair in it than the one below. Every corner knows how high its layer is,
    from 0 to 1, how thick the hair grows there, and how long it is."""

    # Metres that the third number counts.
    LONGEST = 0.025

    def __init__(self, places, normals, faces, much, long, layers):
        count = len(places)
        self.places = np.concatenate([places + normals * (long * (it + 1) / layers)[:, None] for it in range(layers)])
        self.normals = np.tile(normals, (layers, 1))
        self.faces = [[it + count * layer for it in face] for layer in range(layers) for face in faces]
        high = np.repeat((np.arange(layers) + 1.0) / layers, count)
        self.tint = np.stack([high, np.tile(much, layers), np.tile(np.clip(long / self.LONGEST, 0.0, 1.0), layers)], 1)

    def join(self, other):
        first = len(self.places)
        for name in ("places", "normals", "tint"):
            setattr(self, name, np.concatenate([getattr(self, name), getattr(other, name)]))
        self.faces += [[it + first for it in face] for face in other.faces]
        return self


def furred(head, much, long, layers=5, least=0.04):
    """Lets fur grow on the skin wherever `much`, a number from 0 to 1 for each of its
    vertices, says so. `long` may differ from vertex to vertex."""
    long = np.broadcast_to(long, len(much))
    skin = head.skin
    faces = [face for face in skin.faces if much[face].max() > least and head.flat[face][:, 1].min() > 0.58]
    used = np.unique(np.concatenate([np.array(face) for face in faces]))
    turned = -np.ones(len(skin.places), int)
    turned[used] = np.arange(len(used))
    # At its edge it is shorter, too.
    own = much[used]
    return Fur(skin.places[used], head.normals[used], [[int(turned[it]) for it in face] for face in faces], own, long[used] * (0.35 + 0.65 * own), layers)


def crop(head, top=0.052, side=0.016, sweep=0.55, messy=0.35, lift=24.0, count=620, wide=0.0105, fall=11.0, sides=True):
    """Short all around and longer on top, combed forward and to one side."""
    roots, flat, normals, depth = head.roots(count, 0.4)
    around, up = seen_from_middle(flat)
    crown = MIDDLE + 0.11 * np.array([0.10, 0.93, -0.36])
    ways = tangent(flat - crown, normals)
    ahead = smooth(75, 35, np.abs(around)) * smooth(20, 50, up)
    ways = ways + ahead[:, None] * np.array([sweep, 0.0, 0.25])
    ways += head.luck.normal(0.0, messy, ways.shape) * (0.35 + 0.65 * smooth(15, 45, up))[:, None]
    ways = tangent(ways, normals)
    longer = smooth(14, 46, up)
    # Those at the very edge are fine and short.
    edge = smooth(0.0, 7.0, depth)
    lengths = (side + (top - side) * longer) * head.luck.uniform(0.72, 1.18, count) * (0.45 + 0.55 * edge)
    starts = lifted(ways, normals, 7.0 + (lift - 7.0) * longer * edge)
    lines, outs = head.grow(roots, normals, starts, lengths, 5, fall, clear=0.0015 + 0.0065 * longer * head.luck.random(count))
    hair = combed(head, lines, outs, wide * (0.75 + 0.45 * longer) * (0.6 + 0.4 * edge), taper=0.30, root=0.85, sink=0.004, share=0.36)
    if sides:
        _, up = seen_from_middle(head.flat)
        hair.fur.append(furred(head, smooth(-1.0, 5.0, head.inside), 0.0055 * smooth(48, 20, up) + 0.0018, 4))
    return hair


def swept(head, top=0.050, side=0.012, lift=26.0, wave=0.0, count=820, wide=0.0115, sides=0.006, fall=9.0):
    """Combed up and back from the forehead, short at the sides."""
    roots, flat, normals, depth = head.roots(count, 0.4)
    around, up = seen_from_middle(flat)
    longer = smooth(18, 42, up)
    back = np.array([0.0, 0.10, -1.0]) + np.stack([0.45 * np.sign(flat[:, 0]) * smooth(0.0, 0.05, np.abs(flat[:, 0])), np.zeros(count), np.zeros(count)], 1)
    down = np.array([0.0, -1.0, -0.55])
    ways = back * longer[:, None] + down * (1.0 - longer)[:, None]
    ways = ways + head.luck.normal(0.0, 0.07, ways.shape)
    ways = tangent(ways, normals)
    front = smooth(33, 50, up) * smooth(75, 25, np.abs(around))
    edge = smooth(0.0, 6.0, depth)
    lengths = (side + (top - side) * longer) * head.luck.uniform(0.75, 1.15, count) * (0.55 + 0.45 * edge)
    starts = lifted(ways, normals, 6.0 + (lift - 6.0) * front + 3.0 * longer)
    follow = waves(head, roots, wave, 0.045) if wave else None
    # It lies on the head again behind the wave over the forehead.
    layer = head.luck.random(count)
    lines, outs = head.grow(roots, normals, starts, lengths, 7, fall, clear=0.0015 + 0.0075 * longer * layer, follow=follow, most=0.004 + 0.010 * front)
    hair = combed(head, lines, outs, wide * (0.7 + 0.5 * longer) * (0.6 + 0.4 * edge), taper=0.55, root=0.85, sink=0.004, share=0.36)
    if sides:
        _, up = seen_from_middle(head.flat)
        hair.fur.append(furred(head, smooth(-1.0, 5.0, head.inside), sides * smooth(46, 18, up) + 0.0018, 4))
    return hair


def close_crop(head, long=0.010, layers=6):
    """Nothing but short dense curls, shorter towards the edges."""
    _, up = seen_from_middle(head.flat)
    much = smooth(-1.2, 6.5, head.inside)
    lines = head.skin.places[head.triangles].mean(1)[:, None, :] + head.normals[head.triangles].mean(1)[:, None, :] * np.linspace(0.0, 0.0065, 3)[None, :, None]
    under, uv = shell(head, lines, 0.0015, 34)
    thin = Ribbons(lines[:2], np.tile([0.0, 0.0, 1.0], (2, 3, 1)), 0.0004)
    hair = Hair(thin, Ribbons(lines[:2], np.tile([0.0, 0.0, 1.0], (2, 3, 1)), 0.0004), under, uv, curly=1.0)
    hair.fur.append(furred(head, much, long * (0.55 + 0.45 * smooth(5, 45, up)), layers))
    return hair


def waves(head, roots, much, long):
    """Lets strands swing from side to side as they grow, close ones alike."""
    count = len(roots)
    x, y, z = ((roots - head.middle) / 0.1).T
    phase = 2.2 * np.sin(1.9 * x + 0.8 * y) + 2.0 * np.sin(1.6 * z - 1.1 * y + 1.0) + head.luck.normal(0.0, 0.45, count)
    turns = 1.0 + 0.12 * np.sin(2.3 * x + 1.7 * z) + head.luck.normal(0.0, 0.05, count)
    side = np.array([0.55, 0.35, 0.75]) + head.luck.normal(0.0, 0.30, (count, 3))

    def follow(places, ways, t):
        across = np.cross(ways, side)
        across /= np.maximum(np.linalg.norm(across, axis=1, keepdims=True), 1e-9)
        return ways + across * (much * np.sin(phase + turns * t * 2 * np.pi * 0.25 / long))[:, None]

    return follow


def curls(head, thick=0.045, side=None, count=420, wide=0.026, shape=None):
    """Tight curls that stand away from the head in all directions."""
    roots, flat, normals, depth = head.roots(count, 0.5)
    _, up = seen_from_middle(flat)
    side = thick if side is None else side
    long = side + (thick - side) * smooth(5, 45, up)
    long = long * smooth(-2.0, 9.0, depth) + 0.004
    if shape is not None:
        long = shape(flat, long)
    starts = normals + head.luck.normal(0.0, 0.30, normals.shape)
    lines, outs = head.grow(roots, normals, starts, long * head.luck.uniform(0.86, 1.10, count), 3, 0.0, clear=0.002)
    # Curls show their round side to whoever looks at them, not their edge.
    outs = np.cross(np.gradient(lines, axis=1), head.luck.normal(0.0, 1.0, (count, 1, 3)))
    outs /= np.maximum(np.linalg.norm(outs, axis=2, keepdims=True), 1e-9)
    hair = combed(head, lines, outs, np.minimum(wide, 0.6 * long + 0.006), taper=0.9, root=1.0, sink=0.004, skip=2, share=0.5, columns=44)
    hair.curly = 1.0
    under = hair.under
    # Its outline is soft: loose curls stand off the ball.
    hair.fur.append(Fur(under.places, under.normals(), under.faces, np.ones(len(under.places)), np.full(len(under.places), 0.018), 4))
    return hair


def aside(head, limit=66.0, much=0.55):
    """Keeps strands out of the face."""

    def follow(places, ways, t):
        way = places - head.middle
        around = np.arctan2(way[:, 0], way[:, 2])
        near = smooth(np.radians(limit), np.radians(limit - 22.0), np.abs(around)) * smooth(0.052, 0.022, way[:, 1])
        side = np.stack([np.cos(around), np.zeros(len(places)), -np.sin(around)], 1) * np.sign(around)[:, None]
        # No strand goes on into the face, and those beside it fall straight down.
        into = np.minimum((ways * side).sum(1), 0.0)
        return ways + side * ((much - into) * near)[:, None]

    return follow


def together(*parts):
    def follow(places, ways, t):
        for part in parts:
            if part is not None:
                ways = part(places, ways, t)
        return ways

    return follow


def gathered(head, ends, wide, begins):
    """Below the chin, hair makes for its place behind the shoulders or in front of them
    instead of lying on top of them. `ends` says which: 1 in front, -1 behind."""
    s = head.tailor.scale
    neck = head.tailor.at["Neck"]
    chin = neck[1] + 0.055 * s

    def follow(places, ways, t):
        low = smooth(chin + 0.05 * s, chin - 0.03 * s, places[:, 1])
        front = ends > 0.0
        # Where it wants to hang: a hand's breadth beside the middle.
        side = np.clip(places[:, 0], -wide, wide)
        aim_x = np.where(front, np.sign(begins + 1e-9) * (0.078 + 0.020 * np.abs(ends)) * s, side)
        aim_z = np.where(front, neck[2] + 0.085 * s, neck[2] - 0.085 * s)
        pull = np.stack([aim_x - places[:, 0], np.zeros(len(places)), aim_z - places[:, 2]], 1)
        return ways + pull * (9.0 / s * low)[:, None]

    return follow


def long(head, length=0.52, part=0.0, wave=0.0, volume=0.016, count=420, wide=0.020, steps=14, over=None, behind=0.55, fall=15.0, front=0.32):
    """Falls down from a parting. `behind` is how much of it is combed to the back, and
    `front` the share of the hair beside the face that falls in front of the shoulders."""
    roots, flat, normals, depth = head.roots(count, 0.5)
    around, up = seen_from_middle(flat)
    side = np.sign(flat[:, 0] - part + 1e-6)
    ways = np.stack([side * 0.9, np.full(count, -0.25), -behind * (0.35 + 0.65 * smooth(30, 80, np.abs(around)))], 1)
    back = smooth(125, 165, np.abs(around))
    ways = ways * (1.0 - back)[:, None] + np.array([0.0, -1.0, -0.25]) * back[:, None]
    ways += head.luck.normal(0.0, 0.10, ways.shape)
    ways = tangent(ways, normals)
    layer = head.luck.random(count)
    lift = 22.0 * smooth(0.05, 0.0, np.abs(flat[:, 0] - part)) * smooth(40, 60, up)
    starts = lifted(ways, normals, 6.0 + lift)
    lengths = length * (0.80 + 0.20 * layer) * head.luck.uniform(0.94, 1.05, count) - 0.10 * smooth(60, -20, up) * length
    ends = np.where((np.abs(around) < 95) & (head.luck.random(count) < front * smooth(110, 40, np.abs(around)) * 1.6), head.luck.random(count) + 0.01, -1.0)
    s = head.tailor.scale
    follow = together(aside(head), waves(head, roots, wave, 0.085) if wave else None, gathered(head, ends, 0.100 * s, side))
    lines, outs = head.grow(roots, normals, starts, lengths, steps, fall, clear=0.004 + volume * layer, follow=follow, over=over, most=0.006 + 0.5 * volume, even=5)
    hair = combed(head, lines, outs, wide * head.luck.uniform(0.75, 1.15, count), taper=0.40, root=0.7, sink=0.007, share=0.5, columns=36, hugs=72.0, tips=3)
    hair.falls = True
    return hair


def tied(head, at=(180.0, 22.0), tail=0.30, count=380, wide=0.0125, wave=0.0, knot=0.0):
    """All of it combed to one place at the back of the head, and a tail from there. With
    a `knot` of some radius it is wound up instead."""
    around, up = np.radians(at)
    way = np.array([np.cos(up) * np.sin(around), np.sin(up), np.cos(up) * np.cos(around)])
    found = head.tree.ray_cast(Vector(head.middle + way * 0.4), Vector(-way))
    tie = np.array(found[0]) + way * 0.016
    roots, flat, normals, _ = head.roots(count, 0.4)
    ways = tangent(tie - roots, normals)
    lengths = np.linalg.norm(tie - roots, axis=1) * 1.16 + 0.01

    def follow(places, ways, t):
        aim = tie - places
        far = np.linalg.norm(aim, axis=1, keepdims=True)
        return ways * 0.5 + aim / np.maximum(far, 1e-6) * smooth(0.0, 0.5, t + 0.35)

    lines, outs = head.grow(roots, normals, lifted(ways, normals, 5.0), lengths, 8, 0.0, clear=0.002 + 0.006 * head.luck.random(count), follow=follow)
    hair = combed(head, lines, outs, wide, taper=0.6, root=0.85, sink=0.003)
    if knot:
        ball = 46
        turns = head.luck.uniform(0.0, 2 * np.pi, ball)
        leans = head.luck.normal(0.0, 0.55, ball)
        t = np.linspace(0.0, 1.0, 7)
        centre = tie + way * knot * 0.8
        across = np.cross(way, [0.0, 1.0, 0.0])
        across /= np.linalg.norm(across)
        high = np.cross(across, way)
        rings, faces_out = [], []
        for turn, lean in zip(turns, leans):
            angle = turn + t * 2.3
            ring = np.outer(np.cos(angle), across) + np.outer(np.sin(angle), high)
            out = ring * np.cos(lean) + way * np.sin(lean)
            rings.append(centre + out * knot * head.luck.uniform(0.9, 1.06))
            faces_out.append(out)
        more = np.array(rings), np.array(faces_out)
    else:
        strands = 44
        starts = way * 0.9 + np.array([0.0, 0.30, 0.0]) + head.luck.normal(0.0, 0.26, (strands, 3))
        first = tie + head.luck.normal(0.0, 0.006, (strands, 3))
        follow = waves(head, first, wave, 0.075) if wave else None
        lines, outs = head.grow(first, np.tile(way, (strands, 1)), starts, tail * head.luck.uniform(0.78, 1.08, strands), 10, 21.0, clear=0.022, follow=follow)
        middle = lines.mean(0, keepdims=True)
        outs = lines - middle + np.tile(way, (strands, 10, 1)) * 0.006
        outs /= np.maximum(np.linalg.norm(outs, axis=2, keepdims=True), 1e-9)
        # It is thickest in the middle, and gathered at both ends.
        t = np.linspace(0.0, 1.0, 10)[None, :, None]
        lines = middle + (lines - middle) * (0.55 + 0.75 * np.sin(np.pi * np.clip(t, 0.0, 1.0)) ** 0.8)
        more = lines, outs
    wide = 0.020 if knot else 0.017
    hair.ribbons.join(Ribbons(*more, wide, taper=0.4, seed=5, root=0.9))
    some = np.arange(0, len(more[0]), 2)
    hair.fewer.join(Ribbons(more[0][some][:, ::2], more[1][some][:, ::2], wide * 1.7, taper=0.4, seed=6, root=0.9))
    # A closed tail or knot for the shape below.
    if knot:
        rings, columns = 7, 12
        place, faces, uv = [], [], []
        for row in range(rings):
            angle = np.pi * row / (rings - 1)
            for column in range(columns):
                turn = 2 * np.pi * column / columns
                out = way * np.cos(angle) + (across * np.cos(turn) + high * np.sin(turn)) * np.sin(angle)
                place.append(centre + out * knot * 0.90)
                uv.append([column / columns, row / rings])
    else:
        rings, columns = 10, 8
        spine = more[0].mean(0)
        place, faces, uv = [], [], []
        for row in range(rings):
            ahead = np.gradient(spine, axis=0)[row]
            ahead /= np.linalg.norm(ahead)
            right = np.cross(ahead, [1.0, 0.0, 0.0])
            right /= np.linalg.norm(right)
            other = np.cross(ahead, right)
            spread = np.linalg.norm(more[0][:, row] - spine[row], axis=1).mean() * 1.15 * (1.0 if row < rings - 1 else 0.4)
            for column in range(columns):
                turn = 2 * np.pi * column / columns
                place.append(spine[row] + (right * np.cos(turn) + other * np.sin(turn)) * spread)
                uv.append([column / columns, row / rings])
    for row in range(rings - 1):
        for column in range(columns):
            after = (column + 1) % columns
            faces.append([row * columns + column, row * columns + after, (row + 1) * columns + after, (row + 1) * columns + column])
    hair.under.join(Cloth(np.array(place), faces))
    hair.under_uv = np.concatenate([hair.under_uv, np.array(uv)])
    hair.tie = tie
    return hair


def beard(head, kind, long=0.008, layers=5):
    """Grows on jaws, chin and upper lip. `kind` is full, moustache or goatee."""
    much = bearded(head.flat, kind)
    x = np.abs(head.flat[:, 0])
    # Longest at the chin, shortest on the cheeks and above the lip.
    chin = np.exp(-((x / 0.034) ** 2)) * smooth(0.662, 0.640, head.flat[:, 1])
    return furred(head, much, long * (0.50 + 0.75 * chin), layers, 0.06)


def bearded(flat, kind="full"):
    """How much beard grows at places of the first head, from 0 to 1."""
    x, y, z = np.abs(flat[:, 0]), flat[:, 1], flat[:, 2]
    around, _ = seen_from_middle(flat)
    side = np.abs(around)
    # Its upper edge runs from the ears down to the corners of the mouth.
    top = np.interp(side, [0, 9, 14, 24, 40, 60, 78, 92, 100], [0.6555, 0.6560, 0.660, 0.669, 0.672, 0.688, 0.714, 0.737, 0.737])
    chin = smooth(0.0, 0.008, top - y) * smooth(0.602, 0.618, y + 0.55 * np.maximum(0.105 - z, 0.0)) * smooth(99, 90, side)
    # The moustache follows the lip: it is thickest beside the middle, and its ends
    # hang down past the corners of the mouth.
    lower = np.interp(x, [0.0, 0.006, 0.016, 0.026, 0.034], [0.6768, 0.6775, 0.6735, 0.6655, 0.655])
    upper = np.interp(x, [0.0, 0.005, 0.013, 0.024, 0.034], [0.6812, 0.6840, 0.6835, 0.6770, 0.664])
    lip = smooth(-0.0012, 0.0012, y - lower) * smooth(-0.0012, 0.0012, upper - y) * smooth(0.0345, 0.028, x) * (z > 0.12)
    if kind == "moustache":
        return np.clip(lip, 0.0, 1.0)
    if kind == "goatee":
        # Down past the corners of the mouth to a round patch on the chin.
        sides = np.exp(-(((x - 0.031) / 0.0052) ** 2)) * smooth(0.633, 0.640, y) * smooth(0.676, 0.668, y) * (z > 0.115)
        patch = smooth(0.036, 0.026, np.hypot(x, (y - 0.632) * 1.15)) * smooth(0.6540, 0.6500, y) * (z > 0.10)
        return np.clip(np.maximum(np.maximum(lip, sides), patch), 0.0, 1.0)
    return np.clip(np.maximum(chin, lip), 0.0, 1.0)
