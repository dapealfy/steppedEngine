"""Turns the letters of a sign into shapes: outlines with holes, and triangles
between them. All lengths are shares of the height of the sign."""

import numpy as np

ROUGH = 0.45


def loops(mask):
    """Closed lines around everything that is white in a mask, in pixels, with what is white on their left."""
    field = np.pad(np.asarray(mask, float) - 127.5, 1, constant_values=-127.5)
    inside = field > 0
    a, b, c, d = inside[:-1, :-1], inside[:-1, 1:], inside[1:, 1:], inside[1:, :-1]
    kind = a * 1 + b * 2 + c * 4 + d * 8

    def crossing(row, column, side):
        """Where the line crosses a side of a cell: 0 top, 1 right, 2 bottom, 3 left."""
        (r0, c0), (r1, c1) = {0: ((0, 0), (0, 1)), 1: ((0, 1), (1, 1)), 2: ((1, 0), (1, 1)), 3: ((0, 0), (1, 0))}[side]
        one, two = field[row + r0, column + c0], field[row + r1, column + c1]
        t = one / (one - two)
        return column + c0 + t * (c1 - c0) - 0.5, row + r0 + t * (r1 - r0) - 0.5

    ways = {1: [(0, 3)], 2: [(1, 0)], 3: [(1, 3)], 4: [(2, 1)], 5: [(0, 3), (2, 1)], 6: [(2, 0)], 7: [(2, 3)], 8: [(3, 2)], 9: [(0, 2)], 10: [(1, 0), (3, 2)], 11: [(1, 2)], 12: [(3, 1)], 13: [(0, 1)], 14: [(3, 0)]}
    steps = {0: (-1, 0, 2), 1: (0, 1, 3), 2: (1, 0, 0), 3: (0, -1, 1)}
    ahead = {}
    for row, column in np.argwhere((kind > 0) & (kind < 15)):
        for start, end in ways[int(kind[row, column])]:
            ahead[(int(row), int(column), start)] = end
    found = []
    while ahead:
        first = key = next(iter(ahead))
        line = []
        while key in ahead:
            row, column, start = key
            end = ahead.pop(key)
            line.append(crossing(row, column, start))
            down, right, side = steps[end]
            key = (row + down, column + right, side)
        assert key == first, "every line closes"
        found.append(np.array(line))
    return found


def simple(line, rough):
    """The same closed line with only the corners that it needs."""

    def keep(points):
        a, b = points[0], points[-1]
        way = b - a
        long = np.hypot(*way)
        away = np.abs(way[0] * (points[:, 1] - a[1]) - way[1] * (points[:, 0] - a[0])) / long if long > 1e-9 else np.hypot(*(points - a).T)
        worst = int(away.argmax())
        if away[worst] <= rough:
            return [a]
        return keep(points[: worst + 1]) + keep(points[worst:])

    far = int(np.hypot(*(line - line[0]).T).argmax())
    closed = np.vstack([line, line[:1]])
    return np.array(keep(closed[: far + 1]) + keep(closed[far:]))


def area(line):
    x, y = line.T
    return 0.5 * float(np.dot(x, np.roll(y, -1)) - np.dot(y, np.roll(x, -1)))


def contains(line, at):
    x, y = line.T
    u, v = np.roll(x, -1), np.roll(y, -1)
    over = (y > at[1]) != (v > at[1])
    with np.errstate(divide="ignore", invalid="ignore"):
        return bool(np.count_nonzero(over & (at[0] < (u - x) * (at[1] - y) / (v - y) + x)) % 2)


def bridged(outer, holes, points):
    """One outline that visits every hole over a bridge. Lines are lists of numbers of points."""
    ring = list(outer)
    for hole in sorted(holes, key=lambda it: -max(points[i][0] for i in it)):
        start = max(range(len(hole)), key=lambda i: points[hole[i]][0])
        at = points[hole[start]]
        best = None
        for index, corner in enumerate(ring):
            to = points[corner]
            if to[0] < at[0]:
                continue
            free = True
            for one in [ring, *holes]:
                for i, j in zip(one, one[1:] + one[:1]):
                    if corner in (i, j) or hole[start] in (i, j):
                        continue
                    if crosses(at, to, points[i], points[j]):
                        free = False
                        break
                if not free:
                    break
            far = float(np.hypot(*(to - at)))
            if free and (best is None or far < best[0]):
                before, after = points[ring[index - 1]], points[ring[(index + 1) % len(ring)]]
                if within(before, to, after, at):
                    best = (far, index)
        assert best, "a hole can be reached"
        index = best[1]
        ring = ring[: index + 1] + hole[start:] + hole[: start + 1] + ring[index:]
    return ring


def turn(a, b, c):
    return float((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]))


def crosses(a, b, c, d):
    return turn(a, b, c) * turn(a, b, d) < 0 and turn(c, d, a) * turn(c, d, b) < 0


def within(before, corner, after, at):
    """Whether a way from a corner to a place begins inside of the outline."""
    if turn(before, corner, after) >= 0:
        return turn(corner, after, at) >= 0 and turn(before, corner, at) >= 0
    return turn(corner, after, at) >= 0 or turn(before, corner, at) >= 0


def ears(ring, points):
    ring, found = list(ring), []
    stuck = 0
    index = 0
    while len(ring) > 3:
        a, b, c = ring[index - 1], ring[index], ring[(index + 1) % len(ring)]
        p, q, r = points[a], points[b], points[c]
        ear = turn(p, q, r) > (1e-9 if stuck < 2 * len(ring) else -1e-6)
        if ear:
            for other in ring:
                if other in (a, b, c):
                    continue
                o = points[other]
                if turn(p, q, o) >= 0 and turn(q, r, o) >= 0 and turn(r, p, o) >= 0 and not any(np.allclose(o, it) for it in (p, q, r)):
                    ear = False
                    break
        if ear:
            found += [a, b, c]
            ring.pop(index)
            stuck = 0
            index = index % len(ring)
        else:
            stuck += 1
            assert stuck < 4 * len(ring), "it has another ear"
            index = (index + 1) % len(ring)
    return found + ring


def cut(sign):
    """What the game needs to build a sign: see `Letters` in store/letters.rs."""
    layers = []
    for colour, out, mask in sign.layers:
        high = mask.height
        # Turned upside down, so that y points up and outer lines run against the clock.
        lines = [simple(it, ROUGH) for it in loops(mask)]
        lines = [np.column_stack([it[:, 0] / high, 0.5 - it[:, 1] / high]) for it in lines if len(it) > 2 and abs(area(it)) > 6]
        if sum(area(it) for it in lines) < 0:
            lines = [it[::-1] for it in lines]
        points, numbers = [], []
        for line in lines:
            numbers.append(list(range(len(points), len(points) + len(line))))
            points += list(line)
        outer = [index for index, line in enumerate(lines) if area(line) > 0]
        triangles = []
        for index in outer:
            holes = [other for other, line in enumerate(lines) if area(line) < 0 and contains(lines[index], line[0])]
            # Only those right inside of it, not inside of an island in one of its holes.
            holes = [it for it in holes if not any(other != index and area(lines[other]) < area(lines[index]) and contains(lines[index], lines[other][0]) and contains(lines[other], lines[it][0]) for other in outer)]
            triangles += ears(bridged(numbers[index], [numbers[it] for it in holes], points), points)
        whole = sum(turn(points[a], points[b], points[c]) / 2 for a, b, c in zip(triangles[::3], triangles[1::3], triangles[2::3]))
        assert abs(whole - sum(area(it) for it in lines)) < 1e-3 * whole, "the triangles fill it"
        layers.append(
            {
                "colour": list(colour),
                "out": out,
                "points": [round(float(it), 4) for point in points for it in point],
                "lines": [len(it) for it in lines],
                "triangles": [int(it) for it in triangles],
            }
        )
    return {"wide": round(sign.wide / sign.layers[0][2].height, 4), "back": list(sign.back), "layers": layers}
