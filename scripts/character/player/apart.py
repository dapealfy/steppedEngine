"""Parts the four fingers of a hand that came as one piece with grooves between them, as Meshy models them. The
hand lies flat with its fingers along x. Between each two fingers it is cut along their groove, from where they
leave the palm to the end of the shorter one, and both sides of the cut get skin of the finger's own colour.
"""

import numpy as np

MM = 0.001
# A groove counts where it is at least this share of the fingers beside it deep.
DEEP = 0.3
# How far apart the two sides of a cut lie.
GAP = 0.15 * MM


def grooves(V, T, one, two):
    """Where the groove between two fingers runs: places along the fingers, how far aside the hand is thinnest
    between them there, how deep that is against the fingers, and how thick these are. `one` and `two` say how
    far aside each finger lies at a place along the hand; `T` are the triangles of the hand."""
    found = []
    for x in np.arange(V[T][:, :, 0].min(), V[T][:, :, 0].max(), 1 * MM):
        low, high = sorted((one(x), two(x)))
        # what a plane across the hand cuts out of it: pieces of lines from one place to another
        far = V[:, 0] - x
        t = T[(far[T] > 0).any(1) & (far[T] <= 0).any(1)]
        ends = []
        for a, b in ((0, 1), (1, 2), (2, 0)):
            i, j = t[:, a], t[:, b]
            cut = (far[i] > 0) != (far[j] > 0)
            share = far[i] / np.where(cut, far[i] - far[j], 1)
            ends.append(np.where(cut[:, None], (V[i] + (V[j] - V[i]) * share[:, None])[:, 1:], np.nan))
        ends = np.stack(ends, 1)
        order = np.argsort(np.isnan(ends[:, :, 0]), 1, kind='stable')[:, :2]
        ends = np.take_along_axis(ends, order[:, :, None], 1)
        places = np.arange(low - 3 * MM, high + 3 * MM, 0.5 * MM)
        top, bottom = np.full(len(places), -np.inf), np.full(len(places), np.inf)
        for (y0, z0), (y1, z1) in ends:
            if y0 > y1:
                y0, z0, y1, z1 = y1, z1, y0, z0
            some = (places >= y0) & (places <= y1)
            if some.any():
                high_ = z0 + (z1 - z0) * (places[some] - y0) / max(y1 - y0, 1e-9)
                top[some], bottom[some] = np.maximum(top[some], high_), np.minimum(bottom[some], high_)
        thick = np.where(np.isfinite(top), top - bottom, np.nan)
        between = (places > low + 1.5 * MM) & (places < high - 1.5 * MM) & np.isfinite(thick)
        beside = np.isfinite(thick) & ~between
        if not between.any() or not beside[places <= low + 1.5 * MM].any() or not beside[places >= high - 1.5 * MM].any():
            continue
        thin = np.nonzero(between)[0][np.argmin(thick[between])]
        fingers = min(np.nanmax(thick[places <= low + 1.5 * MM]), np.nanmax(thick[places >= high - 1.5 * MM]))
        found.append((x, places[thin], fingers - thick[thin], fingers))
    return np.array(found)


def split(V, T, uv, C, far, may):
    """Cuts the triangles in `may` that lie on both sides of a plane, of which `far` says how far each corner is
    away. Returns the mesh with every corner on the cut twice, and the numbers of those corners for each side."""
    side = far > 0
    cut = np.nonzero(may & (side[T].any(1)) & (~side[T]).any(1))[0]
    t, own = T[cut], uv[cut]
    # the corner that is alone on its side comes first
    alone = np.where(side[t[:, 0]] != side[t[:, 1]], np.where(side[t[:, 0]] != side[t[:, 2]], 0, 1), 2)
    turn = (alone[:, None] + np.arange(3)) % 3
    t, own = np.take_along_axis(t, turn, 1), np.take_along_axis(own, turn[..., None], 1)
    edges = np.sort(np.concatenate([t[:, [0, 1]], t[:, [0, 2]]]), 1)
    edges, where = np.unique(edges, axis=0, return_inverse=True)
    where = where.ravel()
    share = (far[edges[:, 0]] / (far[edges[:, 0]] - far[edges[:, 1]]))[:, None]
    mixed = lambda it: it[edges[:, 0]] + (it[edges[:, 1]] - it[edges[:, 0]]) * share
    count, first = len(edges), len(V)
    below, above = first + np.arange(count), first + count + np.arange(count)
    V = np.concatenate([V, mixed(V), mixed(V)])
    C = np.concatenate([C, mixed(C), mixed(C)])
    ab, ac = where[:len(t)], where[len(t):]
    high = side[t[:, 0]]
    mine = lambda edge, up: np.where(up, above[edge], below[edge])
    along = lambda a, b: (far[t[:, a]] / (far[t[:, a]] - far[t[:, b]]))[:, None]
    uv_ab, uv_ac = own[:, 0] + (own[:, 1] - own[:, 0]) * along(0, 1), own[:, 0] + (own[:, 2] - own[:, 0]) * along(0, 2)
    pieces = np.concatenate([
        np.stack([t[:, 0], mine(ab, high), mine(ac, high)], 1), np.stack([mine(ab, ~high), t[:, 1], t[:, 2]], 1),
        np.stack([mine(ab, ~high), t[:, 2], mine(ac, ~high)], 1),
    ])
    their = np.concatenate([np.stack([own[:, 0], uv_ab, uv_ac], 1), np.stack([uv_ab, own[:, 1], own[:, 2]], 1), np.stack([uv_ab, own[:, 2], uv_ac], 1)])
    keep = np.ones(len(T), bool)
    keep[cut] = False
    return V, np.concatenate([T[keep], pieces]), np.concatenate([uv[keep], their]), C, below, above


def chains(T, some):
    """The open edges between the corners `some`, put together to lines: lists of corners."""
    known = np.zeros(T.max() + 1, bool)
    known[some] = True
    edges = np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]])
    edges = edges[known[edges].all(1)]
    twice = {}
    for a, b in edges.tolist():
        twice[(min(a, b), max(a, b))] = twice.get((min(a, b), max(a, b)), 0) + 1
    beside = {}
    for (a, b), times in twice.items():
        if times == 1:
            beside.setdefault(a, []).append(b)
            beside.setdefault(b, []).append(a)
    lines, left = [], set(beside)
    # lines with two ends first, rings after them
    for begin in [it for it in beside if len(beside[it]) == 1] + list(beside):
        if begin not in left:
            continue
        line, now = [begin], begin
        left.discard(begin)
        while True:
            onward = [it for it in beside[now] if it in left]
            if not onward:
                break
            now = onward[0]
            line.append(now)
            left.discard(now)
        lines.append(line)
    return lines


def closed(V, line, facing):
    """Triangles that close a line of corners which lies in a plane, as a strip from its one end to its other
    end: both halves of the line, from the ends to the place that is furthest along x, are zipped together."""
    turn = int(np.argmax(V[line, 0]))
    one, two = line[:turn + 1], line[turn:][::-1]
    out, i, j = [], 0, 0
    while i < len(one) - 1 or j < len(two) - 1:
        if j == len(two) - 1 or i < len(one) - 1 and V[one[i + 1], 0] <= V[two[j + 1], 0]:
            out.append([one[i], one[i + 1], two[j]])
            i += 1
        else:
            out.append([one[i], two[j + 1], two[j]])
            j += 1
    out = np.array([it for it in out if len(set(it)) == 3], int).reshape(-1, 3)
    faces = np.cross(V[out[:, 1]] - V[out[:, 0]], V[out[:, 2]] - V[out[:, 0]]) @ facing
    out[faces < 0] = out[faces < 0][:, ::-1]
    return out


def parted(V, T, uv, C, hand, fingers, mirrored):
    """The mesh with the four fingers of one hand parted. `hand` are the corners of that hand, which lies with
    its fingers towards +x: a right hand is given as in a mirror, and `mirrored` says so. `fingers` are, for each
    of the four, places along its middle from its root to its last joint. Returns corners, triangles, their
    places in the picture and the colours of the corners."""
    lines = [(lambda x, p=np.array(it): np.interp(x, p[:, 0], p[:, 1]) + (x - p[-1, 0]).clip(0) * (p[-1, 1] - p[-2, 1]) / (p[-1, 0] - p[-2, 0])) for it in fingers]
    for number in range(3):
        one, two = lines[number], lines[number + 1]
        root = max(fingers[number][0][0], fingers[number + 1][0][0])
        # fingers leave the palm a little beyond their first joints
        found = grooves(V, T[(hand & (V[:, 0] > root + 4 * MM))[T].all(1)], one, two)
        deep = found[:, 2] > DEEP * found[:, 3]
        # from where the groove is deep for good, to where it ends
        begin = next(i for i in range(len(found)) if deep[i:i + 4].all())
        end = begin
        while end < len(found) and deep[end:end + 3].any():
            end += 1
        runs = found[begin:end][deep[begin:end]]
        steep, at = np.polyfit(runs[:, 0], runs[:, 1], 1)
        across = np.array([-steep, 1.0, 0.0]) / np.hypot(steep, 1)
        far = (V[:, 1] - at - steep * V[:, 0]) / np.hypot(steep, 1)
        far[far == 0] = 1e-9
        inside = hand & (V[:, 0] > runs[0, 0]) & (V[:, 0] < runs[-1, 0] + 1.5 * MM) & (np.abs(far) < 11 * MM)
        V, T, uv, C, below, above = split(V, T, uv, C, far, inside[T].all(1))
        hand = np.concatenate([hand, np.ones(2 * len(below), bool)])
        far = np.concatenate([far, np.full(len(below), -1e-9), np.full(len(above), 1e-9)])
        # the skin of each finger as it is on top of it, for the side that is new
        first = np.zeros(len(V), int)
        first[T.ravel()[::-1]] = np.arange(T.size)[::-1]
        for corners, way in ((below, -1), (above, 1)):
            V[corners] += way * GAP / 2 * across
            body = np.nonzero(hand & (far * way > 3 * MM) & (far * way < 9 * MM))[0]
            new, colour = [], []
            for line in chains(T, corners):
                if len(line) < 3:
                    continue
                some = closed(V, line, (way if mirrored else -way) * across)
                new.append(some)
                for middle in V[some].mean(1):
                    slab = body[np.abs(V[body, 0] - middle[0]) < 1.5 * MM]
                    top = slab[np.argmax(V[slab, 2])] if len(slab) else corners[0]
                    colour.append(uv.reshape(-1, 2)[first[top]])
            if new:
                T = np.concatenate([T, np.concatenate(new)])
                uv = np.concatenate([uv, np.repeat(np.array(colour)[:, None], 3, 1).astype(uv.dtype)])
        print('   fingers', number + 1, 'and', number + 2, 'parted over', np.round((runs[-1, 0] - runs[0, 0]) / MM), 'mm at', len(below), 'places; the groove is', np.round(np.median(runs[:, 2]) / MM, 1), 'mm deep')
    return V, T, uv, C
