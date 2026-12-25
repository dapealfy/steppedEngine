"""Lays the surface of a thing out flat for its picture, as if one cut it into pieces of cardboard and put them
next to each other onto a square sheet.

Blender can do that as well, but leaves two thirds of the sheet empty and makes thousands of splinters. Here
every triangle joins the neighbours that one can look at from the same side, as long as that costs fewer pixels
than another cut would.
"""

import numpy as np

# Where one can look at the thing from: along the axes, along the edges and along the diagonals of a cube.
WAYS = np.array([[x, y, z] for x in (-1, 0, 1) for y in (-1, 0, 1) for z in (-1, 0, 1) if x or y or z], np.float64)
WAYS /= np.linalg.norm(WAYS, axis=1)[:, None]
# How many pixels wide the strip is that goes to waste along a cut.
SEAM = 5.0
# How many cells the sheet has along each side while pieces look for their places. Two more are a power of two.
CELLS = 254


def pieces(first, second, count):
    """A number from 0 for each of so many things that all share which hang together through these pairs."""
    label = np.arange(count)
    while True:
        lower = np.minimum(label[first], label[second])
        new = label.copy()
        np.minimum.at(new, first, lower)
        np.minimum.at(new, second, lower)
        while not (new[new] == new).all():
            new = new[new]
        if (new == label).all():
            return np.unique(label, return_inverse=True)[1].reshape(-1)
        label = new


def neighbours(at, faces):
    """Pairs of triangles that share an edge, and how long that is."""
    edges = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
    owner = np.tile(np.arange(len(faces)), 3)
    order = np.lexsort((edges[:, 1], edges[:, 0]))
    edges, owner = edges[order], owner[order]
    same = np.flatnonzero((edges[1:] == edges[:-1]).all(1))
    long = np.linalg.norm(at[edges[same, 0]] - at[edges[same, 1]], axis=1)
    return owner[same], owner[same + 1], long


def table(rows, columns, worth, shape):
    return np.bincount(rows * shape[1] + columns, worth, shape[0] * shape[1]).reshape(shape)


def moved(own, cost, near, first, second, seam):
    """What every group of triangles gains most from: looking at it as one looks at a neighbour. `cost` is what
    each way of looking at it costs, and `near` how much of its edge lies next to each."""
    here = np.arange(len(own))
    gain = cost[here, own][:, None] - cost + seam * (near - near[here, own][:, None])
    gain[near <= 0] = 0
    gain[here, own] = 0
    best = gain.argmax(1)
    most = gain[here, best]
    # Two neighbours must not swap at the same moment.
    rank = most + 1e-12 * here / len(own) * (most > 0)
    around = np.zeros(len(own))
    np.maximum.at(around, first, rank[second])
    np.maximum.at(around, second, rank[first])
    moves = (most > 1e-12) & (rank > around)
    return np.where(moves, best, own), moves.sum()


def cut(at, faces, texel):
    """Which piece every triangle belongs to, and the way one looks at each piece."""
    a, b, c = at[faces].transpose(1, 0, 2)
    across = np.cross(b - a, c - a)
    area = np.linalg.norm(across, axis=1) / 2
    normal = across / np.maximum(2 * area, 1e-30)[:, None]
    facing = normal @ WAYS.T
    # Seen at an angle, a triangle gets fewer pixels than it should. Its back must not be seen at all.
    cost = area[:, None] * np.where(facing > 0.25, 1 / np.maximum(facing, 0.25) - 1, 60.0)
    first, second, long = neighbours(at, faces)
    seam = SEAM * texel
    look = cost.argmin(1)
    for _ in range(12):
        changed = 0
        for _ in range(4):
            near = table(np.r_[first, second], np.r_[look[second], look[first]], np.r_[long, long], cost.shape)
            look, moves = moved(look, cost, near, first, second, seam)
            changed += moves
        for _ in range(30):
            same = look[first] == look[second]
            piece = pieces(first[same], second[same], len(faces))
            count = piece.max() + 1
            own = np.zeros(count, int)
            own[piece] = look
            one, two = piece[first[~same]], piece[second[~same]]
            near = table(np.r_[one, two], np.r_[own[two], own[one]], np.r_[long[~same], long[~same]], (count, len(WAYS)))
            whole = np.stack([np.bincount(piece, cost[:, it], count) for it in range(len(WAYS))], 1)
            own, moves = moved(own, whole, near, one, two, seam)
            look = own[piece]
            changed += moves
            if moves == 0:
                break
        if changed < 0.001 * len(faces):
            break
    same = look[first] == look[second]
    return pieces(first[same], second[same], len(faces)), WAYS[look], normal, area


def flat(at, faces, piece, way, normal, area):
    """The corners of every triangle as one sees them when looking at its piece, and how far away they are."""
    count = piece.max() + 1
    mean = np.stack([np.bincount(piece, normal[:, it] * area, count) for it in range(3)], 1)
    mean /= np.maximum(np.linalg.norm(mean, axis=1), 1e-30)[:, None]
    # The mean of all its triangles looks at it straighter, but may see the back of some.
    worst = np.ones(count)
    np.minimum.at(worst, piece, (normal * mean[piece]).sum(1))
    towards = np.where((worst > 0.3)[piece, None], mean[piece], way)
    side = np.cross(np.where(np.abs(towards[:, 2:]) < 0.9, [[0.0, 0.0, 1.0]], [[1.0, 0.0, 0.0]]), towards)
    side /= np.linalg.norm(side, axis=1)[:, None]
    up = np.cross(towards, side)
    corners = at[faces]
    return np.stack([(corners * it[:, None]).sum(-1) for it in (side, up)], -1), (corners * towards[:, None]).sum(-1)


def grid(many, wide):
    """Counts through so many places for each thing, row by row: whose place it is, its column and its row."""
    owner = np.repeat(np.arange(len(many)), many)
    number = np.arange(many.sum()) - np.repeat(np.cumsum(many) - many, many)
    return owner, number % wide[owner], number // wide[owner]


def centres(uv, step):
    """The cells whose middle lies within a triangle: the triangle, the cell and the middle's share of the corners."""
    low = np.ceil(uv.min(1) / step - 0.5).astype(np.int64)
    size = np.maximum(np.floor(uv.max(1) / step - 0.5).astype(np.int64) - low + 1, 0)
    owner, x, y = grid(size[:, 0] * size[:, 1], size[:, 0])
    cell = low[owner] + np.stack([x, y], 1)
    from_ = (cell + 0.5) * step - uv[owner, 0]
    u, v = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
    twice = (u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0])[owner]
    twice = np.where(np.abs(twice) < 1e-30, 1e-30, twice)
    s = (from_[:, 0] * v[owner, 1] - from_[:, 1] * v[owner, 0]) / twice
    t = (u[owner, 0] * from_[:, 1] - u[owner, 1] * from_[:, 0]) / twice
    inside = (s > 0) & (t > 0) & (s + t < 1)
    return owner[inside], cell[inside], np.stack([1 - s - t, s, t], 1)[inside]


def touched(uv, step):
    """All cells that a triangle touches, some of them more than once: the triangle and the cell."""
    long = np.stack([np.linalg.norm(uv[:, it] - uv[:, it - 2], axis=1) for it in range(3)], 1)
    # Rows of points along the longest edge, from there up to the corner across from it.
    base, here = long.argmax(1), np.arange(len(uv))
    start, end, top = uv[here, (base + 1) % 3], uv[here, base], uv[here, (base + 2) % 3]
    u, v = end - start, top - start
    high = np.abs(u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]) / np.maximum(long.max(1), 1e-30)
    along, up = (np.maximum(np.ceil(it / step / 0.7), 1).astype(np.int64) + 1 for it in (long.max(1), high))
    owner, column, row = grid(along * up, along)
    s, t = (column / (along[owner] - 1))[:, None], (row / (up[owner] - 1))[:, None]
    return owner, np.floor(((start[owner] * (1 - s) + end[owner] * s) * (1 - t) + top[owner] * t) / step).astype(np.int64)


def without_folds(uv, depth, piece, first, second, step):
    """Where a piece lies on top of itself, seen from its side, the upper layer becomes a piece of its own."""
    owner, cell, share = centres(uv, step)
    away = (depth[owner] * share).sum(1)
    cell -= cell.min(0)
    place = cell[:, 0] * (cell[:, 1].max() + 1) + cell[:, 1]
    most = place.max() + 1
    for _ in range(8):
        order = np.lexsort((away, piece[owner] * most + place))
        key = (piece[owner] * most + place)[order]
        above = owner[order[1:][key[1:] == key[:-1]]]
        upper = np.bincount(above, minlength=len(piece)) > 0.34 * np.maximum(np.bincount(owner, minlength=len(piece)), 1)
        if not upper.any():
            break
        same = (piece[first] == piece[second]) & (upper[first] == upper[second])
        piece = pieces(first[same], second[same], len(piece))
    return piece


def straightened(uv, piece):
    """Turns every piece so that it fits into the smallest upright box."""
    count = piece.max() + 1
    points, owner = uv.reshape(-1, 2), np.repeat(piece, 3)
    best, most = np.zeros(count), np.full(count, np.inf)
    for turn in np.radians(np.arange(0, 90, 3)):
        cos, sin = np.cos(turn), np.sin(turn)
        x, y = points[:, 0] * cos - points[:, 1] * sin, points[:, 0] * sin + points[:, 1] * cos
        size = 1.0
        for it in (x, y):
            low, high = np.full(count, np.inf), np.full(count, -np.inf)
            np.minimum.at(low, owner, it)
            np.maximum.at(high, owner, it)
            size = size * (high - low)
        better = size < 0.98 * most
        best, most = np.where(better, turn, best), np.where(better, size, most)
    cos, sin = np.cos(best)[piece, None], np.sin(best)[piece, None]
    turned = np.stack([uv[:, :, 0] * cos - uv[:, :, 1] * sin, uv[:, :, 0] * sin + uv[:, :, 1] * cos], -1)
    low = np.full((count, 2), np.inf)
    np.minimum.at(low, owner, turned.reshape(-1, 2))
    return turned - low[piece][:, None]


def shortened(uv, piece, most):
    """Cuts every piece across that is longer than the sheet is wide, such as the handle of a hoe."""
    owner = np.repeat(piece, 3)
    size = np.zeros((piece.max() + 1, 2))
    np.maximum.at(size, owner, uv.reshape(-1, 2))
    parts = np.ceil(size.max(1) / most).astype(int)
    along = uv.mean(1)[np.arange(len(uv)), size.argmax(1)[piece]] / np.maximum(size.max(1), 1e-30)[piece]
    part = np.minimum((along * parts[piece]).astype(int), parts[piece] - 1)
    piece = np.unique(piece * parts.max() + part, return_inverse=True)[1].reshape(-1)
    low = np.full((piece.max() + 1, 2), np.inf)
    np.minimum.at(low, np.repeat(piece, 3), uv.reshape(-1, 2))
    return uv - low[piece][:, None], piece


def masks(uv, piece, cell):
    """The cells that every piece touches."""
    owner, place = touched(uv, cell)
    whose = piece[owner]
    place = np.maximum(place, 0)
    size = np.zeros((piece.max() + 1, 2), np.int64)
    np.maximum.at(size, whose, place + 1)
    found = [np.zeros(it, bool) for it in size]
    order = np.argsort(whose, kind="stable")
    ends = np.cumsum(np.bincount(whose))
    for mask, some in zip(found, np.split(place[order], ends[:-1])):
        mask[some[:, 0], some[:, 1]] = True
    return found


def wider(mask):
    """The same with one more cell around it, in a frame that is larger by one on each side."""
    grown = np.zeros(np.add(mask.shape, 2), bool)
    for x in range(3):
        for y in range(3):
            grown[x : x + mask.shape[0], y : y + mask.shape[1]] |= mask
    return grown


def lowest(free):
    """The first free place from below, there the one furthest to the left, or nothing."""
    at = free.T.argmax()
    y, x = divmod(int(at), free.shape[0])
    return (x, y) if free[x, y] else None


def pack_shapes(full, found, which, places):
    """Lays larger pieces down as low as their outlines allow. `full` has a rim of one cell."""
    for it in which:
        spectrum, best = np.fft.rfft2(full.astype(np.float32)), None
        for quarter in range(2):
            mask = np.rot90(found[it], quarter)
            around = wider(mask)
            if around.shape[0] > full.shape[0] or around.shape[1] > full.shape[1]:
                continue
            sheet = np.zeros(full.shape, np.float32)
            sheet[: around.shape[0], : around.shape[1]] = around
            hits = np.fft.irfft2(spectrum * np.conj(np.fft.rfft2(sheet)), s=full.shape)
            at = lowest(hits[: full.shape[0] - around.shape[0] + 1, : full.shape[1] - around.shape[1] + 1] < 0.5)
            if at and (best is None or 2 * at[1] + mask.shape[1] < best[0]):
                best = 2 * at[1] + mask.shape[1], at, quarter, mask
        if best is None:
            return False
        _, (x, y), quarter, mask = best
        full[x + 1 : x + 1 + mask.shape[0], y + 1 : y + 1 + mask.shape[1]] |= mask
        places[it] = 2 * x, 2 * y, quarter
    return True


def pack_boxes(full, boxes, which, places):
    """Fills the gaps with the small pieces, all of one size at a time. `full` has a rim of two cells."""
    lying = np.sort(boxes, 1)[:, ::-1]
    sizes = np.unique(lying[which], axis=0)
    for wide, high in sizes[np.argsort(-sizes.prod(1), kind="stable")]:
        sums = np.pad(np.cumsum(np.cumsum(full, 0, dtype=np.int32), 1, dtype=np.int32), ((1, 0), (1, 0)))
        w, h = wide + 2, high + 2
        # With a cell of air around it, and that may reach only one cell into the rim.
        free = (sums[w:, h:] - sums[:-w, h:] - sums[w:, :-h] + sums[:-w, :-h] == 0)[1:-1, 1:]
        for it in which[(lying[which] == (wide, high)).all(1)]:
            at = lowest(free)
            if at is None:
                return False
            x, y = at
            free[max(x - wide, 0) : x + wide + 1, max(y - high, 0) : y + high + 1] = False
            full[x + 2 : x + 2 + wide, y + 2 : y + 2 + high] = True
            places[it] = x, y, int(boxes[it, 0] < boxes[it, 1])
    return True


def packed(found, boxes, cells):
    """The lower left corner of every piece in half cells, how many quarters it is turned, and how many cells
    high the sheet has to be. `boxes` are the sizes of the pieces in half cells."""
    full, places = np.zeros((cells + 2, 2 * cells + 2), bool), np.zeros((len(found), 3), int)
    order = np.argsort([-it.sum() - 0.5 * max(it.shape) ** 2 for it in found], kind="stable")
    small = np.array([max(it.shape) <= 4 for it in found])
    if not pack_shapes(full, found, order[~small[order]], places):
        return places, 2 * cells
    full = full.repeat(2, 0).repeat(2, 1)
    if not pack_boxes(full, boxes, order[small[order]], places):
        return places, 2 * cells
    return places, np.flatnonzero(full.any(0))[-1] / 2


def laid_out(at, faces, side, weight):
    """Where each corner of each triangle lies on the sheet, from 0 to 1, or nothing if there are too many pieces
    for so few pixels. `weight` says for each triangle how large it should be there compared with others."""
    at = np.asarray(at, np.float64)
    a, b, c = at[faces].transpose(1, 0, 2)
    total = np.linalg.norm(np.cross(b - a, c - a), axis=1).sum() / 2
    texel = np.sqrt(total / 0.65) / side
    piece, way, normal, area = cut(at, faces, texel)
    uv, depth = flat(at, faces, piece, way, normal, area)
    first, second, _ = neighbours(at, faces)
    piece = without_folds(uv, depth, piece, first, second, 2 * texel)
    mean = np.bincount(piece, weight * area) / np.maximum(np.bincount(piece, area), 1e-30)
    uv = straightened(uv * mean[piece, None, None], piece)
    u, v = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
    large = np.abs(u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]).sum() / 2
    # A cell is some pixels wide, and between two pieces half of one or a whole one stays empty.
    cells = min(CELLS, side // 4 - 2)
    cell = np.sqrt(large / 0.72) / cells
    uv, piece = shortened(uv, piece, 0.9 * cells * cell)
    # Pieces and half the air around them fill about so much of the sheet.
    need = sum((it.sum() + wider(it).sum()) / 2 for it in masks(uv, piece, cell)) / cells**2
    cell *= np.sqrt(need / 0.91)
    most = 4 * cell
    while cell < most:
        boxes, found = sizes(uv, piece, cell / 2), masks(uv, piece, cell)
        places, high = packed(found, boxes, cells)
        if high <= cells:
            return np.clip(turned(uv / (cell / 2), piece, places, boxes) / (2 * cells), 0, 1)
        cell *= min(max(high / cells, 1.025) ** 0.5, 1.2)


def sizes(uv, piece, cell):
    """How many cells every piece is wide and high."""
    high = np.zeros((piece.max() + 1, 2))
    np.maximum.at(high, np.repeat(piece, 3), uv.reshape(-1, 2))
    return np.floor(high / cell + 1e-9).astype(int) + 1


def turned(uv, piece, places, boxes):
    """Moves every piece to its place, turned by as many quarters as its mask was."""
    x, y = uv[:, :, 0], uv[:, :, 1]
    wide, high = boxes[piece].T[:, :, None]
    quarter = places[piece, 2][:, None]
    ways = [(x, y), (high - y, x), (wide - x, high - y), (y, wide - x)]
    out = np.stack([np.choose(quarter, [it[axis] for it in ways]) for axis in range(2)], -1)
    return out + places[piece, None, :2]
