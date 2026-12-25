"""Tools for surfaces with pictures: finds what hangs together, lays a surface out flat,
paints its picture anew for that layout, and writes parts of people down for the game.

Axes as in the game: y up, z ahead, x to the left of the person. Pictures begin in the
top left corner.
"""

import json
import math
import struct

import numpy as np

from match import Evener, normals_of


def welded(places, apart=1e-5):
    """Which corners lie at the same place. Returns one index for each, counted from 0,
    and for every such place one corner that lies there."""
    whole = np.round(np.asarray(places, float) / apart).astype(np.int64)
    _, first, own = np.unique(whole, axis=0, return_index=True, return_inverse=True)
    return own.reshape(-1), first


def together(faces, count):
    """A number for each corner that all that hang together share."""
    label = np.arange(count)
    edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    while True:
        lower = np.minimum(label[edges[:, 0]], label[edges[:, 1]])
        new = label.copy()
        np.minimum.at(new, edges[:, 0], lower)
        np.minimum.at(new, edges[:, 1], lower)
        new = new[new]
        if (new == label).all():
            return label
        label = new


def used(faces, count):
    """The corners that some face needs, and the faces with these numbered anew."""
    kept = np.unique(faces)
    turned = np.full(count, -1)
    turned[kept] = np.arange(len(kept))
    return kept, turned[faces]


def clustered(places, normals, faces, cell):
    """The same surface without details finer than a cell. Both sides of something thin stay
    apart, as they face different ways."""
    at = np.floor(places / cell).astype(np.int64)
    at -= at.min(0)
    side = (normals > 0.0) @ [1, 2, 4]
    key = ((at[:, 0] * 8192 + at[:, 1]) * 8192 + at[:, 2]) * 8 + side
    _, own = np.unique(key, return_inverse=True)
    own = own.reshape(-1)
    count = np.maximum(np.bincount(own), 1)
    middle = np.stack([np.bincount(own, places[:, it]) / count for it in range(3)], 1)
    faces = own[faces]
    faces = faces[(faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 2] != faces[:, 0])]
    hold, faces = used(faces, len(middle))
    return middle[hold], faces


def softened(values, faces, rounds, share=0.5, much=None):
    """Evens numbers at the corners of a surface out."""
    values = np.asarray(values, float)
    flat = values.reshape(len(values), -1).copy()
    evener = Evener(faces, len(flat))
    degree = np.maximum(evener.degree, 1.0)[:, None]
    much = share if much is None else share * np.asarray(much, float)[:, None]
    for _ in range(rounds):
        flat += much * (evener.around(flat) / degree - flat) * evener.has[:, None]
    return flat.reshape(values.shape)


def grown(chosen, faces, rounds):
    """Those chosen among the corners, and all around them."""
    chosen = chosen.copy()
    for _ in range(rounds):
        near = chosen[faces].any(1)
        chosen[faces[near]] = True
    return chosen


def areas(places, faces):
    a, b, c = (places[faces[:, it]] for it in range(3))
    if places.shape[1] == 2:
        u, v = b - a, c - a
        return 0.5 * np.abs(u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0])
    return 0.5 * np.linalg.norm(np.cross(b - a, c - a), axis=1)


def neighbours(faces):
    """Pairs of faces that share an edge, and the two corners of that edge."""
    edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    own = np.tile(np.arange(len(faces)), 3)
    edges = np.sort(edges, 1)
    order = np.lexsort((edges[:, 1], edges[:, 0]))
    edges, own = edges[order], own[order]
    same = (edges[1:] == edges[:-1]).all(1)
    return np.stack([own[:-1][same], own[1:][same]], 1), edges[1:][same]


def pieces_of(places, faces, ways, least=160, smooth=40, set_apart=None):
    """Cuts a surface into few pieces that can be laid out flat: one for each way that it
    faces, on the whole. `set_apart` are faces that make up a piece of their own."""
    even = softened(places, faces, smooth, 0.6)
    a, b, c = (even[faces[:, it]] for it in range(3))
    normal = np.cross(b - a, c - a)
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-12)
    ways = np.asarray(ways, float)
    fits = normal @ (ways / np.linalg.norm(ways, axis=1, keepdims=True)).T
    pairs, edges = neighbours(faces)
    long = np.linalg.norm(places[edges[:, 0]] - places[edges[:, 1]], axis=1)
    long = long / np.maximum(long.mean(), 1e-9)
    label = fits.argmax(1)
    luck = np.random.default_rng(3)
    for step in range(40):
        votes = np.zeros((len(faces), len(ways)))
        np.add.at(votes, (pairs[:, 0], label[pairs[:, 1]]), long)
        np.add.at(votes, (pairs[:, 1], label[pairs[:, 0]]), long)
        best = (0.7 * fits + votes).argmax(1)
        label = np.where(luck.random(len(faces)) < 0.6, best, label)
    if set_apart is not None:
        label = np.where(set_apart, len(ways), label)

    def joined(label):
        same = pairs[label[pairs[:, 0]] == label[pairs[:, 1]]]
        own = np.arange(len(faces))
        while True:
            lower = np.minimum(own[same[:, 0]], own[same[:, 1]])
            new = own.copy()
            np.minimum.at(new, same[:, 0], lower)
            np.minimum.at(new, same[:, 1], lower)
            new = new[new]
            if (new == own).all():
                return np.unique(own, return_inverse=True)[1]
            own = new

    piece = joined(label)
    # Small ones go to whichever neighbour they share the longest edge with.
    for limit in np.geomspace(4, least, 7).astype(int):
        for _ in range(8):
            size = np.bincount(piece)
            small = size < limit
            cross = piece[pairs[:, 0]] != piece[pairs[:, 1]]
            one, two = piece[pairs[cross, 0]], piece[pairs[cross, 1]]
            if set_apart is not None:
                alone = np.zeros(len(size), bool)
                alone[piece[set_apart]] = True
                small &= ~alone
            else:
                alone = np.zeros(len(size), bool)
            shared = {}
            for x, y, far in zip(np.concatenate([one, two]), np.concatenate([two, one]), np.tile(long[cross], 2)):
                if small[x] and not alone[y]:
                    shared.setdefault(x, {})
                    shared[x][y] = shared[x].get(y, 0.0) + far
            if not shared:
                break
            goes = np.arange(len(size))
            for x, others in shared.items():
                y = max(others, key=others.get)
                # Two small ones must not swap places.
                if goes[y] == y and (not small[y] or size[y] > size[x] or (size[y] == size[x] and y < x)):
                    goes[x] = y
            if (goes == np.arange(len(size))).all():
                break
            piece = np.unique(goes[piece], return_inverse=True)[1]
    return piece


def unwrapped(places, faces, piece):
    """Lays each piece out flat, with as little stretching as may be."""
    import bpy

    mesh = bpy.data.meshes.new("flat")
    mesh.vertices.add(len(places))
    mesh.vertices.foreach_set("co", places.astype(np.float32).ravel())
    mesh.loops.add(len(faces) * 3)
    mesh.loops.foreach_set("vertex_index", faces.astype(np.int32).ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(0, len(faces) * 3, 3, dtype=np.int32))
    mesh.update(calc_edges=True)
    pairs, edges = neighbours(faces)
    cut = {tuple(it) for it in edges[piece[pairs[:, 0]] != piece[pairs[:, 1]]].tolist()}
    own = np.empty(len(mesh.edges) * 2, np.int32)
    mesh.edges.foreach_get("vertices", own)
    own = np.sort(own.reshape(-1, 2), 1)
    mesh.edges.foreach_set("use_seam", np.array([tuple(it) in cut for it in own.tolist()]))
    mesh.uv_layers.new(name="flat")
    thing = bpy.data.objects.new("flat", mesh)
    bpy.context.scene.collection.objects.link(thing)
    for other in bpy.context.view_layer.objects:
        other.select_set(other == thing)
    bpy.context.view_layer.objects.active = thing
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.unwrap(method="ANGLE_BASED", fill_holes=False, correct_aspect=False, margin=0.0)
    bpy.ops.object.mode_set(mode="OBJECT")
    uv = np.empty(len(faces) * 6, np.float32)
    mesh.uv_layers[0].uv.foreach_get("vector", uv)
    bpy.data.objects.remove(thing)
    bpy.data.meshes.remove(mesh)
    return uv.reshape(-1, 3, 2).astype(float)


def true_sized(places, faces, piece, uv, rounds=220, steps=24):
    """Pulls each face of a flat layout towards its true size and shape, turned as it lies.
    Laid out by angles alone, sleeves and legs come out much smaller than what they hang on."""
    # Corners of the layout: a corner of the surface has a place in each piece around it.
    key = piece.repeat(3) * len(places) + faces.reshape(-1)
    _, first, own = np.unique(key, return_index=True, return_inverse=True)
    own = own.reshape(-1, 3)
    count = len(first)
    flat = uv.reshape(-1, 2)[first].copy()
    a, b, c = (places[faces[:, it]] for it in range(3))
    along = np.linalg.norm(b - a, axis=1)
    ahead = (b - a) / np.maximum(along, 1e-12)[:, None]
    true = np.zeros((len(faces), 3, 2))
    true[:, 1, 0] = along
    true[:, 2, 0] = np.einsum("ij,ij->i", c - a, ahead)
    true[:, 2, 1] = np.linalg.norm(np.cross(ahead, c - a), axis=1)
    twice = lambda at: (at[:, 1, 0] - at[:, 0, 0]) * (at[:, 2, 1] - at[:, 0, 1]) - (at[:, 1, 1] - at[:, 0, 1]) * (at[:, 2, 0] - at[:, 0, 0])
    pieces = piece.max() + 1
    # Some pieces lie there as seen from behind.
    behind = np.bincount(piece, twice(flat[own]), pieces) < 0.0
    flat[behind[piece.repeat(3)[first]], 0] *= -1.0
    scale = np.sqrt(np.bincount(piece, np.abs(twice(true)), pieces) / np.maximum(np.bincount(piece, np.abs(twice(flat[own])), pieces), 1e-20))
    flat *= scale[piece.repeat(3)[first]][:, None]
    before = flat.copy()
    # Each edge pulls the harder the wider the angle across from it.
    ends = [(1, 2, 0), (2, 0, 1), (0, 1, 2)]
    pull = []
    for i, j, across in ends:
        u, v = true[:, i] - true[:, across], true[:, j] - true[:, across]
        pull.append(np.clip(np.einsum("ij,ij->i", u, v) / np.maximum(np.abs(u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]), 1e-12), 0.05, 20.0))
    one = np.concatenate([own[:, i] for i, _, _ in ends])
    two = np.concatenate([own[:, j] for _, j, _ in ends])
    strong = np.concatenate(pull)
    long = np.concatenate([true[:, i] - true[:, j] for i, j, _ in ends])
    degree = np.maximum(np.bincount(one, strong, count) + np.bincount(two, strong, count), 1e-9)

    def pulls(per_edge):
        return np.stack([np.bincount(one, per_edge[:, it], count) - np.bincount(two, per_edge[:, it], count) for it in range(2)], 1)

    number = np.tile(np.arange(len(faces)), 3)
    for _ in range(rounds):
        # How each face lies there now ...
        now = flat[one] - flat[two]
        cosine = np.bincount(number, strong * (now * long).sum(1), len(faces))
        sine = np.bincount(number, strong * (now[:, 1] * long[:, 0] - now[:, 0] * long[:, 1]), len(faces))
        size = np.maximum(np.hypot(cosine, sine), 1e-20)
        cosine, sine = (cosine / size)[number], (sine / size)[number]
        wanted = np.stack([cosine * long[:, 0] - sine * long[:, 1], sine * long[:, 0] + cosine * long[:, 1]], 1)
        # ... and where the corners go for all to have their true size, as nearly as may be.
        left = pulls(strong[:, None] * (wanted - now))
        eased = left / degree[:, None]
        way = eased.copy()
        good = (left * eased).sum(0)
        for _ in range(steps):
            pushed = pulls(strong[:, None] * (way[one] - way[two]))
            share = good / np.maximum((way * pushed).sum(0), 1e-30)
            flat += share * way
            left -= share * pushed
            eased = left / degree[:, None]
            new = (left * eased).sum(0)
            way = eased + new / np.maximum(good, 1e-30) * way
            good = new
    # A piece that folded over that way stays as it was.
    over = lambda at: np.bincount(piece, np.abs(twice(true)) * (twice(at[own]) <= 0.0), pieces) / np.maximum(np.bincount(piece, np.abs(twice(true)), pieces), 1e-20)
    worse = over(flat) > np.maximum(over(before) + 0.002, 0.004)
    flat = np.where(worse[piece.repeat(3)[first]][:, None], before, flat)
    flat[behind[piece.repeat(3)[first]], 0] *= -1.0
    return flat[own]


def untangled(uv, piece, faces, fine=14.0, crumb=3):
    """Whatever lies on top of another part of its own piece gets a piece of its own.
    Otherwise both would share what is painted there: a lock of hair would look like the
    cheek that it lies on."""
    pairs, _ = neighbours(faces)
    near = [[] for _ in range(len(faces))]
    for one, two in pairs[piece[pairs[:, 0]] == piece[pairs[:, 1]]].tolist():
        near[one].append(two)
        near[two].append(one)
    piece = piece.copy()
    count = piece.max() + 1
    todo = list(range(count))
    local = np.full(len(faces), -1)
    while todo:
        it = todo.pop()
        mine = np.flatnonzero(piece == it)
        if len(mine) <= crumb:
            continue
        local[mine] = np.arange(len(mine))
        u, v = uv[mine, 1] - uv[mine, 0], uv[mine, 2] - uv[mine, 0]
        twice = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
        step = math.sqrt(max(0.5 * float(np.median(np.abs(twice))), 1e-14) / fine)
        step = max(step, float(np.ptp(uv[mine].reshape(-1, 2), axis=0).max()) / 3000.0)
        at = (uv[mine] - uv[mine].min((0, 1))) / step
        # Which squares of a fine grid each face covers.
        low, wide = np.floor(at.min(1)).astype(int), np.maximum(np.ceil(at.max(1)) - np.floor(at.min(1)), 1).astype(int)
        columns, rows = (low + wide).max(0)
        many = wide.prod(1)
        own = np.repeat(np.arange(len(mine)), many)
        number = np.arange(many.sum()) - np.repeat(np.cumsum(many) - many, many)
        x, y = low[own, 0] + number % wide[own, 0], low[own, 1] + number // wide[own, 0]
        inside = np.ones(len(own), bool)
        for i in range(3):
            a, b = at[own, i], at[own, (i + 1) % 3]
            inside &= np.sign(twice[own]) * ((b[:, 0] - a[:, 0]) * (y + 0.5 - a[:, 1]) - (b[:, 1] - a[:, 1]) * (x + 0.5 - a[:, 0])) >= 0.0
        own, square = own[inside], (y * columns + x)[inside]
        first = np.searchsorted(own, np.arange(len(mine) + 1))
        taken = np.full(rows * columns, -1)
        corners = faces[mine]
        # From the middle outwards, for as long as there is room.
        middles = at.mean(1)
        begin = int(np.linalg.norm(middles - np.average(middles, axis=0, weights=np.abs(twice) + 1e-20), axis=1).argmin())
        lies, asked = np.zeros(len(mine), bool), np.zeros(len(mine), bool)
        asked[begin] = True
        ring = [begin]
        while ring:
            further = []
            for face in ring:
                squares = square[first[face] : first[face + 1]]
                there = taken[squares]
                others = there[there >= 0]
                if len(others):
                    foreign = ~(corners[others][:, :, None] == corners[face]).any((1, 2))
                    if foreign.sum() > max(1.0, 0.1 * len(squares)):
                        continue
                taken[squares[there < 0]] = face
                lies[face] = True
                for other in near[mine[face]]:
                    other = local[other]
                    if other >= 0 and not asked[other]:
                        asked[other] = True
                        further.append(other)
            ring = further
        # What found no room hangs together in some parts.
        left = ~lies
        for face in np.flatnonzero(left).tolist():
            if not left[face]:
                continue
            left[face] = False
            part, ring = [face], [face]
            while ring:
                ring = [local[other] for it_ in ring for other in near[mine[it_]] if local[other] >= 0]
                ring = [other for other in dict.fromkeys(ring) if left[other]]
                left[ring] = False
                part += ring
            if len(part) > crumb:
                piece[mine[part]] = count
                todo.append(count)
                count += 1
        local[mine] = -1
    return np.unique(piece, return_inverse=True)[1].reshape(-1)


def flattened(places, faces, size, larger=None, ways=((0, 0, 1), (0, 0, -1)), set_apart=None, least=160, smooth=40, gap=2.5, even=False):
    """Lays a surface out in a picture of `size` pixels, in few pieces: one for each of the
    `ways` that it faces. `larger` says for each face how much larger than others it is
    painted. `even` paints all of a piece equally large.

    Returns for every corner of every face its place, from 0 to 1, and the number of the
    piece that each face belongs to."""
    piece = pieces_of(places, faces, ways, least, smooth, set_apart)
    # Folds are laid out as if they were ironed.
    ironed = softened(places, faces, 3, 0.5)
    uv = unwrapped(ironed, faces, piece)
    if even:
        uv = true_sized(ironed, faces, piece, uv)
    piece = untangled(uv, piece, faces)
    # The same scale for all, or larger where that is wanted.
    real, shown_ = areas(places, faces), areas(uv.reshape(-1, 2), np.arange(len(faces) * 3).reshape(-1, 3))
    wish = real * (1.0 if larger is None else np.asarray(larger) ** 2)
    count = piece.max() + 1
    scale = np.sqrt(np.bincount(piece, wish, count) / np.maximum(np.bincount(piece, shown_, count), 1e-12))
    uv = uv * scale[piece][:, None, None]
    # Each piece as upright as it fits best: around its longest side.
    for it in range(count):
        mine = piece == it
        points = uv[mine].reshape(-1, 2)
        # A sliver that nothing could lay out would be longer than all others: it is seen from its flat side.
        at = places[faces[mine]].reshape(-1, 3)
        large = math.sqrt(wish[mine].sum() / max(real[mine].sum(), 1e-20))
        if np.ptp(points, axis=0).max() > 4.0 * large * np.linalg.norm(np.ptp(at, axis=0)):
            uv[mine] = (large * (at - at.mean(0)) @ np.linalg.svd(at - at.mean(0), full_matrices=False)[2][:2].T).reshape(-1, 3, 2)
            points = uv[mine].reshape(-1, 2)
        best = None
        for angle in np.radians(np.arange(0, 90, 5)):
            c, s = math.cos(angle), math.sin(angle)
            wide = np.ptp(points[:, 0] * c - points[:, 1] * s)
            high = np.ptp(points[:, 0] * s + points[:, 1] * c)
            if best is None or wide * high < best[0]:
                best = (wide * high, angle if wide >= high else angle + math.pi / 2)
        c, s = math.cos(best[1]), math.sin(best[1])
        own = uv[mine]
        uv[mine] = np.stack([own[..., 0] * c - own[..., 1] * s, own[..., 0] * s + own[..., 1] * c], -1)
    large = np.bincount(piece, minlength=count) > least
    return packed(uv, piece, size, gap, turns=large.sum() <= 7), piece


def packed(uv, piece, size, gap, turns=False, cell=4, tries=9):
    """Puts pieces next to each other into a picture, as large as they fit. They are
    drawn on a coarse grid, so that small ones find room between the arms of others.
    With `turns` it tries to lay each on its side, too."""
    if turns:
        # As few large ones as there are, all ways to lay them can be tried.
        best = None
        count = piece.max() + 1
        large = np.argsort(-np.bincount(piece, areas(uv.reshape(-1, 2), np.arange(len(uv) * 3).reshape(-1, 3)), count))[:5]
        weighty = np.bincount(piece, areas(uv.reshape(-1, 2), np.arange(len(uv) * 3).reshape(-1, 3)), count)
        weighty = weighty[piece] > 0.004 * weighty.sum()
        rough = np.unique(piece[weighty], return_inverse=True)[1].reshape(-1)
        for way in range(2 ** len(large)):
            own = uv.copy()
            for bit, it in enumerate(large):
                if way >> bit & 1:
                    own[piece == it] = np.stack([-uv[piece == it][..., 1], uv[piece == it][..., 0]], -1)
            try:
                # Roughly, to find out which way is best.
                result = packed(own[weighty], rough, size, gap, cell=16, tries=6)
            except ValueError:
                continue
            large_ = areas(result.reshape(-1, 2), np.arange(len(result) * 3).reshape(-1, 3)).sum()
            if best is None or large_ > best[0]:
                best = (large_, own)
        return packed(best[1], piece, size, gap, tries=tries)
    wide, high = size
    count = piece.max() + 1
    order = []
    boxes = []
    for it in range(count):
        points = uv[piece == it]
        low, up = points.reshape(-1, 2).min(0), points.reshape(-1, 2).max(0)
        boxes.append((low, up - low))
        order.append(-(up - low).max())
    order = np.argsort(order)
    filled = sum(areas(uv[piece == it].reshape(-1, 2), np.arange((piece == it).sum() * 3).reshape(-1, 3)).sum() for it in range(count))
    rows, columns = high // cell, wide // cell

    def attempt(scale):
        taken = np.zeros((rows, columns), bool)
        spots = np.zeros((count, 2))
        for it in order:
            low, extent = boxes[it]
            points = (uv[piece == it] - low) * scale + gap
            w, h = (int(math.ceil((extent[axis] * scale + 2 * gap) / cell)) for axis in range(2))
            if w > columns or h > rows:
                return None
            shape = covered(points, w, h, cell, gap)
            spot = first_room(taken, shape)
            if spot is None:
                return None
            y, x = spot
            taken[y : y + h, x : x + w] |= shape
            spots[it] = [x * cell, y * cell]
        return spots

    # The largest scale that still fits.
    best = None
    low, top = 0.3 * math.sqrt(wide * high / filled), 0.98 * math.sqrt(wide * high / filled)
    for _ in range(tries):
        scale = 0.5 * (low + top)
        spots = attempt(scale)
        if spots is None:
            top = scale
        else:
            low, best = scale, (scale, spots)
    if best is None:
        raise ValueError("the pieces do not fit into the picture")
    scale, spots = best
    corner = np.array([it[0] for it in boxes])
    result = (uv - corner[piece][:, None]) * scale + gap + spots[piece][:, None]
    return result / [wide, high]


def covered(points, w, h, cell, gap):
    """Which cells of a grid some triangles touch, or come close to."""
    grid = np.zeros((h, w), bool)
    # Many points on every triangle.
    a, b, c = points[:, 0], points[:, 1], points[:, 2]
    longest = max(np.linalg.norm(b - a, axis=1).max(), np.linalg.norm(c - a, axis=1).max(), np.linalg.norm(c - b, axis=1).max())
    steps = int(min(max(math.ceil(longest / cell * 1.5), 1), 64))
    for i in range(steps + 1):
        for j in range(steps + 1 - i):
            s, t = i / steps, j / steps
            spot = a + s * (b - a) + t * (c - a)
            for dx, dy in ((-gap, -gap), (gap, -gap), (-gap, gap), (gap, gap)):
                x = np.clip(((spot[:, 0] + dx) / cell).astype(int), 0, w - 1)
                y = np.clip(((spot[:, 1] + dy) / cell).astype(int), 0, h - 1)
                grid[y, x] = True
    return grid


def first_room(taken, shape):
    """The uppermost spot, and there the leftmost, where a shape fits between others."""
    h, w = shape.shape
    rows, columns = taken.shape
    # How many of its cells would be taken, for all spots at once.
    size = (rows + h, columns + w)
    clash = np.fft.irfft2(np.fft.rfft2(taken, size) * np.conj(np.fft.rfft2(shape, size)), size)
    free = clash[: rows - h + 1, : columns - w + 1] < 0.5
    spots = np.argwhere(free)
    if not len(spots):
        return None
    return spots[np.argmin(spots[:, 0] * 1.0 + 0.35 * spots[:, 1])]


def drawn(uv, size):
    """Which face covers each pixel, or -1, and how much its second and third corner
    have in it. `uv` holds the places of the three corners of each face."""
    wide, high = size
    corner = uv * [wide, high] - 0.5
    low = np.clip(np.ceil(corner.min(1) - 1e-6).astype(int), 0, [wide, high])
    up = np.clip(np.floor(corner.max(1) + 1e-6).astype(int), -1, [wide - 1, high - 1])
    extent = np.maximum(up - low + 1, 0)
    count = extent[:, 0] * extent[:, 1]
    face = np.full((high, wide), -1)
    share = np.zeros((high, wide, 2))
    a, u, v = corner[:, 0], corner[:, 1] - corner[:, 0], corner[:, 2] - corner[:, 0]
    whole = u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]
    whole = np.where(np.abs(whole) < 1e-9, 1e-9, whole)
    ends = np.cumsum(count)
    start = 0
    while start < len(uv):
        stop = max(np.searchsorted(ends, (ends[start - 1] if start else 0) + 3_000_000), start + 1)
        which = np.repeat(np.arange(start, stop), count[start:stop])
        offset = np.arange(len(which)) - np.repeat(ends[start:stop] - count[start:stop] - (ends[start - 1] if start else 0), count[start:stop])
        x = low[which, 0] + offset % np.maximum(extent[which, 0], 1)
        y = low[which, 1] + offset // np.maximum(extent[which, 0], 1)
        px, py = x - a[which, 0], y - a[which, 1]
        s = (px * v[which, 1] - py * v[which, 0]) / whole[which]
        t = (u[which, 0] * py - u[which, 1] * px) / whole[which]
        inside = (s >= -1e-4) & (t >= -1e-4) & (s + t <= 1.0001)
        face[y[inside], x[inside]] = which[inside]
        share[y[inside], x[inside]] = np.stack([s[inside], t[inside]], 1)
        start = stop
    return face, share


def linear(colours):
    """Light, from colours between 0 and 255 as pictures have them."""
    it = np.asarray(colours, np.float32) / 255.0
    return np.where(it <= 0.04045, it / 12.92, ((it + 0.055) / 1.055) ** 2.4)


def shown(light):
    """The other way round."""
    it = np.clip(light, 0.0, 1.0)
    return np.where(it <= 0.0031308, it * 12.92, 1.055 * it ** (1 / 2.4) - 0.055) * 255.0


class Picture:
    """A picture as light, with smaller versions of it."""

    def __init__(self, pixels, levels=4):
        self.levels = [linear(pixels).astype(np.float32)]
        for _ in range(levels - 1):
            it = self.levels[-1]
            self.levels.append(0.25 * (it[::2, ::2] + it[1::2, ::2] + it[::2, 1::2] + it[1::2, 1::2]))

    def at(self, uv, fine):
        """Its light at some places. `fine` says how many of its pixels one asks for at
        once, along each side."""
        level = np.clip(np.log2(np.maximum(fine, 1e-3)), 0.0, len(self.levels) - 1.001)
        first = level.astype(int)
        rest = (level - first)[:, None].astype(np.float32)
        result = np.zeros((len(uv), 3), np.float32)
        for index, it in enumerate(self.levels):
            for own, much in ((first == index, 1.0 - rest), (first + 1 == index, rest)):
                if own.any():
                    result[own] += much[own] * self.sampled(it, uv[own])
        return result

    @staticmethod
    def sampled(it, uv):
        high, wide = it.shape[:2]
        x, y = np.clip(uv[:, 0] * wide - 0.5, 0, wide - 1.001), np.clip(uv[:, 1] * high - 0.5, 0, high - 1.001)
        i, j = x.astype(int), y.astype(int)
        s, t = (x - i)[:, None].astype(np.float32), (y - j)[:, None].astype(np.float32)
        return (1 - t) * ((1 - s) * it[j, i] + s * it[j, i + 1]) + t * ((1 - s) * it[j + 1, i] + s * it[j + 1, i + 1])


def widened(values, known, rings):
    """What is known with some rings of pixels around it, each like those next to it further in."""
    values, known = np.where(known[..., None], values, 0.0).astype(np.float32), known.astype(bool).copy()
    high, wide = known.shape
    steps = [(y, x) for y in (-1, 0, 1) for x in (-1, 0, 1) if y or x]
    for _ in range(rings):
        around = np.pad(known, 1)
        touched = np.zeros(known.shape, bool)
        for y, x in steps:
            touched |= around[1 + y : 1 + y + high, 1 + x : 1 + x + wide]
        rows, columns = np.nonzero(touched & ~known)
        total, count = np.zeros((len(rows), values.shape[2]), np.float32), np.zeros(len(rows), np.float32)
        for y, x in steps:
            beside = np.clip(rows + y, 0, high - 1), np.clip(columns + x, 0, wide - 1)
            much = known[beside].astype(np.float32)
            total += much[:, None] * values[beside]
            count += much
        values[rows, columns] = total / np.maximum(count, 1.0)[:, None]
        known[rows, columns] = True
    return values, known


def filled(values, known, rings=6):
    """Pixels that nobody painted get what is around them, so that smaller versions of a
    picture mix nothing foreign in. Right beside a piece they are like its edge: dark hair of the
    next piece would show as a crack in a cheek."""
    values, known = widened(values, known, rings)
    levels = [(values * known[..., None], known.astype(np.float32))]
    while min(levels[-1][1].shape) > 1:
        colour, much = levels[-1]
        high, wide = much.shape
        colour, much = colour[: high // 2 * 2, : wide // 2 * 2], much[: high // 2 * 2, : wide // 2 * 2]
        half = lambda it: it[::2, ::2] + it[1::2, ::2] + it[::2, 1::2] + it[1::2, 1::2]
        colour, much = half(colour), half(much)
        most = np.maximum(much, 1e-6)
        levels.append((colour / most[..., None] * np.minimum(much, 1.0)[..., None], np.minimum(much, 1.0)))
    below = levels[-1][0] / np.maximum(levels[-1][1], 1e-6)[..., None]
    for colour, much in reversed(levels[:-1]):
        high, wide = much.shape
        rows, columns = np.minimum(np.arange(high) // 2, below.shape[0] - 1), np.minimum(np.arange(wide) // 2, below.shape[1] - 1)
        below = colour + (1.0 - much)[..., None] * below[rows][:, columns]
    return below


def seen(uv, old, faces, picture, size, supersampled=1):
    """Paints a picture for a new layout `uv` (three places for each face) out of an old
    one, whose places `old` belong to the corners of `faces`. Returns light, and which
    face each pixel shows."""
    wide, high = size[0] * supersampled, size[1] * supersampled
    face, share = drawn(uv, (wide, high))
    known = face >= 0
    own, s = face[known], share[known]
    corners = old[faces[own]]
    places = corners[:, 0] * (1.0 - s.sum(1))[:, None] + corners[:, 1] * s[:, :1] + corners[:, 2] * s[:, 1:]
    side = picture.levels[0].shape[0]
    count = np.arange(len(faces) * 3).reshape(-1, 3)
    fine = np.sqrt(areas(old[faces].reshape(-1, 2), count) * side * side / np.maximum(areas(uv.reshape(-1, 2), count) * wide * high, 1e-9))
    colours = np.zeros((high, wide, 3), np.float32)
    colours[known] = picture.at(places, np.clip(fine[own], 1.0, 8.0))
    return colours, face, share


def save(path, pixels):
    """A PNG from numbers between 0 and 255 with three or four channels."""
    import zlib

    pixels = np.ascontiguousarray(np.clip(pixels + 0.5, 0, 255).astype(np.uint8))
    high, wide, channels = pixels.shape
    # Each row as the difference from the one above it, which packs well.
    rows = np.concatenate([np.zeros((1, wide, channels), np.uint8), pixels])
    rows = (rows[1:] - rows[:-1]).reshape(high, -1)
    data = np.concatenate([np.full((high, 1), 2, np.uint8), rows], 1).tobytes()
    part = lambda kind, it: struct.pack(">I", len(it)) + kind + it + struct.pack(">I", zlib.crc32(kind + it))
    head = struct.pack(">IIBBBBB", wide, high, 8, 6 if channels == 4 else 2, 0, 0, 0)
    with open(path, "wb") as file:
        file.write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", head) + part(b"IDAT", zlib.compress(data, 6)) + part(b"IEND", b""))


def closest(tree, places, far):
    """For each place the closest one on a surface, and on which of its triangles that
    lies, or -1."""
    found, index = np.zeros_like(places), np.full(len(places), -1)
    find = tree.find_nearest
    for it, place in enumerate(places.tolist()):
        hit = find(place, far)
        if hit[2] is not None:
            found[it] = hit[0]
            index[it] = hit[2]
    return found, index


def four(weights):
    """The four bones that matter most to each place, and how much they do."""
    order = np.argsort(-weights, 1)[:, :4]
    much = np.take_along_axis(weights, order, 1)
    much = np.where(much < 0.004, 0.0, much)
    return order.astype(np.uint8), (much / np.maximum(much.sum(1, keepdims=True), 1e-9)).astype(np.float32)


def write(path, header, arrays):
    """A part of a person: what it is, and its numbers one list after the other."""
    parts, places, at = [], {}, 0
    for name, it in arrays.items():
        data = np.ascontiguousarray(it).tobytes()
        places[name] = [at, len(data)]
        rest = -len(data) % 8
        parts.append(data + b"\0" * rest)
        at += len(data) + rest
    text = json.dumps(dict(header, arrays=places)).encode()
    text += b" " * (-(12 + len(text)) % 8)
    with open(path, "wb") as file:
        file.write(b"PEOPLE 2" + struct.pack("<I", len(text)) + text)
        for it in parts:
            file.write(it)


__all__ = ["Picture", "Evener", "normals_of"]
