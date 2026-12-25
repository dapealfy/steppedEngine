"""What people of the story wear besides clothes: a golden chain, glasses for reading, sunglasses that
are pushed up into the hair, and a pen stuck through a bun."""

import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

import cast_face as W
from match import normals_of, smooth

# What a chain is made of: how long, wide and thick its links are, and how far one is from the next.
LINK = dict(long=0.0098, wide=0.0070, thick=0.00115, step=0.0062, lean=0.62)
# The colours of a pen, as in pictures, and what it is made of: for each piece which of these it has,
# and how thick it is so far from its tip.
INKS = ((226, 222, 208), (26, 62, 150), (150, 152, 156))
PEN = (
    (2, (0.0000, 0.00035), (0.0030, 0.0011)),
    (1, (0.0028, 0.0017), (0.0060, 0.0024), (0.0110, 0.0034), (0.0150, 0.0038)),
    (0, (0.0150, 0.0041), (0.0500, 0.0041), (0.0900, 0.0041), (0.1240, 0.0041)),
    (1, (0.1238, 0.0046), (0.1300, 0.0046), (0.1335, 0.0041)),
    (1, (0.1330, 0.0026), (0.1430, 0.0026), (0.1450, 0.0019)),
)


def tube(line, sides, thick, closed=False, up=None):
    """A round bar along some places. `thick` is how far it reaches from its middle, one number
    or one for each place, or two: along `up` and across it. Returns places and triangles."""
    count = len(line)
    ahead = np.roll(line, -1, 0) - np.roll(line, 1, 0) if closed else np.gradient(line, axis=0)
    ahead /= np.maximum(np.linalg.norm(ahead, axis=1, keepdims=True), 1e-12)
    if up is None:
        # The same side stays up all along it.
        up = np.empty_like(line)
        first = np.cross(ahead[0], [0.0, 0.0, 1.0] if abs(ahead[0, 2]) < 0.8 else [1.0, 0.0, 0.0])
        for it in range(count):
            first = first - ahead[it] * (first @ ahead[it])
            first /= np.linalg.norm(first)
            up[it] = first
    else:
        up = np.broadcast_to(up, line.shape) - ahead * np.einsum("ij,ij->i", np.broadcast_to(up, line.shape), ahead)[:, None]
        up = up / np.maximum(np.linalg.norm(up, axis=1, keepdims=True), 1e-12)
    aside = np.cross(ahead, up)
    thick = np.asarray(thick, float)
    high, wide = (thick[..., 0], thick[..., 1]) if thick.ndim and thick.shape[-1] == 2 else (thick, thick)
    high, wide = (np.broadcast_to(it, count)[:, None, None] for it in (high, wide))
    turn = 2 * np.pi * np.arange(sides) / sides
    ring = line[:, None] + high * np.cos(turn)[None, :, None] * up[:, None] + wide * np.sin(turn)[None, :, None] * aside[:, None]
    places = ring.reshape(-1, 3)
    faces = []
    for it in range(count if closed else count - 1):
        a, b = it * sides, (it + 1) % count * sides
        for k in range(sides):
            l = (k + 1) % sides
            faces += [[a + k, a + l, b + l], [a + k, b + l, b + k]]
    if not closed:
        # Both ends are closed.
        for end, sign in ((0, 1), (count - 1, -1)):
            places = np.concatenate([places, line[end : end + 1]])
            for k in range(sides):
                l = (k + 1) % sides
                own = [len(places) - 1, end * sides + l, end * sides + k]
                faces.append(own if sign > 0 else own[::-1])
    return outward(places, np.array(faces), line)


def outward(places, faces, line):
    """Turns all triangles so that they face away from the middle of the bar."""
    middle = places[faces].mean(1)
    near = line[cKDTree(line).query(middle)[1]]
    a, b, c = (places[faces[:, it]] for it in range(3))
    inward = np.einsum("ij,ij->i", np.cross(b - a, c - a), middle - near) < 0.0
    if inward.mean() > 0.5:
        faces = faces[:, ::-1]
    return places, faces


def joined(pieces):
    places, faces, count = [], [], 0
    for at, own in pieces:
        places.append(at)
        faces.append(own + count)
        count += len(at)
    return np.concatenate(places), np.concatenate(faces)


def hung(places, normals, triangles, neck, long, thick, rounds=2600):
    """How a loop of such a length lies around somebody's neck and on their chest."""
    middle = places[triangles].mean(1)
    side = normals[triangles].mean(1)
    side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-12)
    # A point in each corner and in the middle of each triangle is as fine as the skin itself.
    points = np.concatenate([places[np.unique(triangles)], middle])
    ways = np.concatenate([normals[np.unique(triangles)], side])
    tree = cKDTree(points)
    count = 180
    turn = 2 * np.pi * np.arange(count) / count
    # It begins above the shoulders, wider than the neck, and lower in front.
    at = neck + np.column_stack([0.085 * np.sin(turn), 0.035 - 0.030 * np.cos(turn), 0.010 + 0.090 * np.cos(turn)])
    before = at.copy()
    step = long / count
    for it in range(rounds):
        now = at + 0.94 * (at - before) + [0.0, -0.000012, 0.0]
        before = at
        at = now
        for _ in range(14):
            for first in (0, 1):
                a, b = np.arange(first, count, 2), np.arange(first + 1, count + 1, 2) % count
                way = at[b] - at[a]
                far = np.linalg.norm(way, axis=1, keepdims=True)
                off = 0.5 * way * (1.0 - step / np.maximum(far, 1e-9)) * (far > step)
                at[a] += off
                at[b] -= off
        far, index = tree.query(at, k=4)
        much = 1.0 / np.maximum(far, 1e-4) ** 2
        much /= much.sum(1, keepdims=True)
        way = np.einsum("nk,nkx->nx", much, ways[index])
        way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)
        deep = thick - np.einsum("nk,nk->n", much, np.einsum("nkx,nkx->nk", at[:, None] - points[index], ways[index]))
        touches = deep > 0.0
        at[touches] += deep[touches, None] * way[touches]
        # What touches the skin hardly slides.
        slides = at[touches] - before[touches]
        before[touches] = at[touches] - 0.55 * slides
    return at


def chain(places, normals, triangles, neck, long):
    """A golden chain around a neck: its places, their normals, and its triangles."""
    line = hung(places, normals, triangles, neck, long, 0.5 * LINK["wide"] * np.sin(LINK["lean"]) + LINK["thick"])
    line = np.concatenate([line, line[:1]])
    far = np.concatenate([[0.0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    count = int(round(far[-1] / LINK["step"] / 2)) * 2
    where = np.arange(count) / count * far[-1]
    at = np.column_stack([np.interp(where, far, line[:, it]) for it in range(3)])
    ahead = np.roll(at, -1, 0) - np.roll(at, 1, 0)
    ahead /= np.linalg.norm(ahead, axis=1, keepdims=True)
    tree = cKDTree(places)
    out = normals[tree.query(at, k=6)[1]].mean(1)
    out -= ahead * np.einsum("ij,ij->i", out, ahead)[:, None]
    out /= np.linalg.norm(out, axis=1, keepdims=True)
    aside = np.cross(ahead, out)
    turn = 2 * np.pi * np.arange(12) / 12
    # A flat ring with straight sides.
    ring = np.column_stack([np.sign(np.cos(turn)) * np.abs(np.cos(turn)) ** 0.8, np.sign(np.sin(turn)) * np.abs(np.sin(turn)) ** 0.8])
    ring *= [0.5 * LINK["long"] - LINK["thick"], 0.5 * LINK["wide"] - LINK["thick"]]
    links = []
    for it in range(count):
        lean = LINK["lean"] * (1.0 if it % 2 else -1.0)
        across = np.cos(lean) * aside[it] + np.sin(lean) * out[it]
        flat = np.cross(ahead[it], across)
        # Worn flat on the side that one sees, so that every link flashes once.
        body, faces = tube(at[it] + ring[:, :1] * ahead[it] + ring[:, 1:] * across, 6, (0.80 * LINK["thick"], 1.12 * LINK["thick"]), closed=True, up=flat)
        links.append((body, faces))
    whole, faces = joined(links)
    return whole, normals_of(whole, faces), faces


def inked(known, pixels, bumps, size=8):
    """Puts the colours of a pen where the picture of a head is empty, and returns where each of them is."""
    high, wide = known.shape
    free = ndimage.distance_transform_edt(np.pad(~known, 1))[1:-1, 1:-1]
    row, column = np.unravel_index(free.argmax(), free.shape)
    spots = []
    for it, ink in enumerate(INKS):
        y, x = row + (it // 2 - 1) * size, column + (it % 2 - 1) * size
        window = (slice(y, y + size), slice(x, x + size))
        pixels[window], bumps[window] = [*ink, 0.0], [127.5, 127.5, 0.0, 255.0]
        spots.append([(x + 0.5 * size) / wide, (y + 0.5 * size) / high])
    print(f"  a pen has its colours {free.max():.0f} pixels away from the skin")
    return np.array(spots)


def pen(bun, high=0.021, turn=36.0, out_by=0.050):
    """A pen stuck through a bun, its tip to the lower left: places, normals, triangles and colour of
    each of its pieces. `bun` is where that begins, the way that it stands out, and those to its left and
    up; `high` how far the pen is off the head, and `out_by` how far its end looks out."""
    foot, out, left, up = bun[:4]
    turn = np.radians(turn)
    ahead = -np.cos(turn) * left + np.sin(turn) * up
    tip = foot + high * out + (0.037 + out_by - PEN[-1][-1][0]) * ahead
    pieces = []
    for ink, *line in PEN:
        far, thick = np.array(line).T
        pieces.append((*tube(tip + far[:, None] * ahead, 10, thick), ink))
    # Its clip.
    far = np.array([0.1310, 0.1300, 0.1240, 0.1050, 0.0960, 0.0930])
    off = np.array([0.0030, 0.0062, 0.0068, 0.0062, 0.0056, 0.0064])
    pieces.append((*tube(tip + far[:, None] * ahead + off[:, None] * out, 8, np.array([[0.0007, 0.0018]] * len(far)), up=out), 1))
    return [(places, normals_of(places, faces), faces, ink) for places, faces, ink in pieces]


def glasses(fit):
    """Glasses for reading, low on the nose, on the model: places, their normals, their triangles."""
    scan = fit.scan
    left, right = fit.balls[0], fit.balls[1]
    middle = 0.5 * (left.middle + right.middle)
    apart = 0.5 * abs(left.middle[0] - right.middle[0])
    front = max(left.middle[2] + left.size, right.middle[2] + right.size)
    wide, high, low = 0.0245, 0.0160, -0.0075
    turn = 2 * np.pi * np.arange(44) / 44
    power = lambda it, much: np.sign(it) * np.abs(it) ** much
    ring = np.column_stack([wide * power(np.cos(turn), 0.72), high * power(np.sin(turn), 0.80)])
    # Below they are a little narrower.
    ring[:, 0] *= 1.0 - 0.07 * smooth(0.2 * high, -high, ring[:, 1])
    aside = max(apart, wide + 0.0072)
    lens = lambda sign: np.column_stack([middle[0] + sign * (aside + ring[:, 0]), middle[1] + low + ring[:, 1]])
    tilt, bow = np.tan(np.radians(7.0)), 2.2
    depth = lambda flat: tilt * (flat[:, 1] - middle[1] - low) - bow * (flat[:, 0] - middle[0]) ** 2
    # As far ahead as cheeks, brows and lashes need.
    flat = np.concatenate([lens(1.0), lens(-1.0)])
    skin = scan.hit(flat)
    ahead = max(front + 0.0105, float(np.quantile(skin - depth(flat), 0.93)) + 0.0026)
    on = lambda flat: np.column_stack([flat, ahead + depth(flat)])
    pieces = [tube(on(lens(sign)), 8, (0.00165, 0.00135), closed=True, up=np.array([0.0, 0.0, 1.0])) for sign in (1.0, -1.0)]
    # The bridge, in a low bow over the nose.
    inner = aside - wide * 0.985
    s = np.linspace(-1.0, 1.0, 11)
    flat = np.column_stack([middle[0] + s * inner, middle[1] + low + 0.0050 + 0.0042 * (1.0 - s * s)])
    bridge = on(flat)
    bridge[:, 2] = np.maximum(bridge[:, 2] + 0.0008 * (1.0 - s * s), scan.hit(flat) + 0.0016)
    pieces.append(tube(bridge, 8, (0.0017, 0.0013), up=np.array([0.0, 0.0, 1.0])))
    for sign in (1.0, -1.0):
        # A pad on either side of the nose.
        way = np.array([[middle[0] + sign * (inner + 0.0006), middle[1] + low - 0.0010]])
        pad = on(way)[0]
        s = np.linspace(0.0, 1.0, 5)[:, None]
        pieces.append(tube(pad + s * [-sign * 0.0010, -0.0062, -0.0048], 6, np.array([0.0006, 0.0014, 0.0017, 0.0014, 0.0005])))
        pieces.append(temple(fit, sign, on(np.array([[middle[0] + sign * (aside + wide * 0.97), middle[1] + low + 0.55 * high]]))[0]))
    places, faces = joined(pieces)
    return places, normals_of(places, faces), faces


def sunglasses(spot, ears, beside):
    """Sunglasses that somebody has pushed up into the hair: places, normals, triangles, and which of the places
    belong to their dark glass. `spot` is where their bridge lies, the way they face there, their left and
    what is up when one looks through them; `ears` the top of both ears, and `beside` says for a side how far
    out hair and head reach at some places."""
    foot, out, left, up = spot
    turn = 2 * np.pi * np.arange(48) / 48
    power = lambda it, much: np.sign(it) * np.abs(it) ** much
    wide, high, apart, bow = 0.0262, 0.0212, 0.0345, 2.6
    ring = np.column_stack([wide * power(np.cos(turn), 0.74), high * power(np.sin(turn), 0.84)])
    # Broad above, and round below where the cheeks are.
    ring[:, 0] *= 1.0 + 0.05 * smooth(0.0, high, ring[:, 1]) - 0.13 * smooth(0.1 * high, -high, ring[:, 1])
    ring[:, 1] += 0.0016 * smooth(0.2 * wide, wide, ring[:, 0]) * smooth(0.0, high, ring[:, 1])
    on = lambda x, y, off=0.0: foot + np.outer(x, left) + np.outer(y, up) + np.outer(off - bow * np.asarray(x) ** 2 + 0.10 * np.asarray(y), out)
    pieces, glass = [], []

    def put(piece, is_glass=False):
        pieces.append(piece)
        glass.append(np.full(len(piece[0]), is_glass))

    for sign in (1.0, -1.0):
        x, y = sign * (apart + ring[:, 0]), ring[:, 1]
        # The frame is as broad as a finger nail is thick, and broader above.
        thick = np.column_stack([np.full(48, 0.0021), 0.0019 + 0.0011 * smooth(0.2 * high, high, ring[:, 1])])
        put(tube(on(x, y), 8, thick, closed=True, up=out))
        # The glass, a little domed.
        shares = np.array([0.0, 0.35, 0.65, 0.85, 1.0])
        places = np.concatenate([on(sign * (apart + it * ring[:, 0]), it * ring[:, 1], 0.0016 * (1.0 - it * it)) for it in shares[1:]] + [on([sign * apart], [0.0], 0.0016)])
        rows = np.arange(4 * 48).reshape(4, 48)
        a, b, c, d = rows[:-1].ravel(), np.roll(rows[:-1], -1, 1).ravel(), np.roll(rows[1:], -1, 1).ravel(), rows[1:].ravel()
        faces = np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1), np.stack([np.full(48, 4 * 48), np.roll(rows[0], -1), rows[0]], 1)])
        flip = np.einsum("ij,j->i", np.cross(places[faces[:, 1]] - places[faces[:, 0]], places[faces[:, 2]] - places[faces[:, 0]]), out) < 0.0
        faces[flip] = faces[flip][:, ::-1]
        # From behind one sees it, too.
        put((np.concatenate([places, places - 0.0008 * out]), np.concatenate([faces, faces[:, ::-1] + len(places)])), True)
    s = np.linspace(-1.0, 1.0, 11)
    inner = apart - 0.93 * wide
    put(tube(on(s * inner, 0.0062 + 0.0030 * (1.0 - s * s), 0.0008 * (1.0 - s * s)), 8, (0.0023, 0.0022), up=out))
    for sign, ear in zip((1.0, -1.0), ears):
        hinge = on([sign * (apart + 1.02 * wide)], [0.62 * high])[0]
        first = hinge + 0.0030 * sign * left - 0.0050 * out
        end = np.array([ear[0], ear[1] + 0.012, ear[2] - 0.004])
        t = np.linspace(0.0, 1.0, 20)[:, None]
        line = first + t * (end - first)
        # Beside the hair, or a little in it.
        least = beside(line, sign) - 0.0004
        far = sign * line[:, 0]
        far = np.maximum(far, least)
        far = np.convolve(np.pad(far, 2, mode="edge"), [0.1, 0.2, 0.4, 0.2, 0.1], "valid")
        line[1:, 0] = sign * far[1:]
        down = np.linspace(0.0, 1.0, 6)[1:, None]
        behind = line[-1] + down * (0.030 * unit_(line[-1] - line[-3])) + down**2 * [-sign * 0.004, -0.006, -0.004]
        line = np.concatenate([(hinge - 0.0012 * out)[None], line, behind])
        tall = np.interp(np.arange(len(line)), [0, 2, 12, 19, len(line) - 1], [0.0050, 0.0050, 0.0032, 0.0030, 0.0034])
        put(tube(line, 8, np.column_stack([tall, np.full(len(line), 0.0014)]), up=up))
    places, faces = joined(pieces)
    return places, normals_of(places, faces), faces, np.concatenate(glass)


def unit_(it):
    return it / max(np.linalg.norm(it), 1e-12)


def temple(fit, sign, hinge):
    """What holds glasses on one ear, from beside the lens back over it, and down behind it."""
    scan, now, base = fit.scan, fit.now, fit.base
    ears = list(W.EAR) if sign > 0.0 else base.other[list(W.EAR)]
    ear = now[ears]
    top = ear[ear[:, 1].argmax()]
    begin = hinge + [sign * 0.0042, 0.0, -0.0030]
    # Where the ear begins, a little below its highest place.
    end = np.array([top[0], top[1] + 0.0135, top[2] + 0.002])
    s = np.linspace(0.0, 1.0, 16)[:, None]
    line = begin + s * (end - begin)
    for it in range(1, len(line)):
        # Beside the head, never in it.
        beside = scan.beside(np.array([0.0, line[it, 1], line[it, 2]]), sign)
        line[it, 0] = sign * max(sign * line[it, 0], sign * beside[0] + 0.0014) if it < 13 else line[it, 0]
    line[:, 0] = np.convolve(np.pad(line[:, 0], 2, mode="edge"), [0.1, 0.2, 0.4, 0.2, 0.1], "valid")
    line[0, 0] = begin[0]
    down = np.linspace(0.0, 1.0, 7)[1:, None]
    behind = end + down * [0.0, -0.004, -0.012] + down**2 * [-sign * 0.004, -0.020, -0.004]
    line = np.concatenate([(hinge + [sign * 0.0004, 0.0, 0.0])[None], line, behind])
    high = np.interp(np.arange(len(line)), [0, 2, 14, 17, len(line) - 1], [0.0021, 0.0021, 0.0015, 0.0018, 0.0016])
    return tube(line, 8, np.column_stack([high, np.full(len(line), 0.00115)]), up=np.array([0.0, 1.0, 0.0]))
