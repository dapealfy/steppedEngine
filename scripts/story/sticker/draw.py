"""What the logo is drawn with: outlines of lines and curves, filling them with clean edges, distances to them, noise and
colours. Needs nothing but numpy."""

import numpy as np

ROUND = 0.5523  # how far the handles of a curve reach, as a part of its radius, to make a quarter of a circle
FULL = 0.66     # the same for the fuller shoulders that heavy letters have


def curve(a, b, c, d, parts=20):
    """Points on the curve from a to d with the handles b and c, without a itself."""
    t = np.linspace(0, 1, parts + 1)[1:, None]
    s = 1 - t
    a, b, c, d = (np.asarray(it, float) for it in (a, b, c, d))
    return s**3 * a + 3 * s * s * t * b + 3 * s * t * t * c + t**3 * d


def outline(*steps):
    """A closed outline. A step is a corner (x, y), a corner (x, y, radius, fullness) that is rounded off,
    or a curve ((x, y), (x, y), (x, y)): two handles and where it ends."""
    ends = [np.asarray(it[2] if isinstance(it[0], tuple) else it[:2], float) for it in steps]
    points = []
    for index, step in enumerate(steps):
        end, before = ends[index], ends[index - 1]
        if isinstance(step[0], tuple):
            points.extend(curve(before, step[0], step[1], end))
        elif len(step) == 2:
            points.append(end)
        else:
            following = steps[(index + 1) % len(steps)]
            towards = np.asarray(following[0] if isinstance(following[0], tuple) else following[:2], float)
            back, on = (it / np.hypot(*it) for it in (before - end, towards - end))
            radius, fullness = step[2], step[3] if len(step) > 3 else ROUND
            a, d = end + back * radius, end + on * radius
            points.append(a)
            points.extend(curve(a, a - back * radius * fullness, d - on * radius * fullness, d))
    return np.array(points)


def through(points, parts=12, closed=False):
    """A smooth line through all the points."""
    p = np.asarray(points, float)
    p = np.concatenate([p[-1:], p, p[:2]]) if closed else np.concatenate([2 * p[:1] - p[1:2], p, 2 * p[-1:] - p[-2:-1]])
    lines = [p[1:2]]
    for before, a, b, after in zip(p, p[1:], p[2:], p[3:]):
        lines.append(curve(a, a + (b - before) / 6, b - (after - a) / 6, b, parts))
    line = np.concatenate(lines)
    return line[:-1] if closed else line


def stroke(line, widths):
    """The outline of a line that is widths thick along its way, as with a brush."""
    line = np.asarray(line, float)
    widths = np.interp(np.linspace(0, 1, len(line)), np.linspace(0, 1, np.size(widths)), np.atleast_1d(widths))
    along = np.gradient(line, axis=0)
    along /= np.maximum(np.hypot(*along.T), 1e-9)[:, None]
    side = np.stack([-along[:, 1], along[:, 0]], 1) * widths[:, None] / 2
    return np.concatenate([line + side, (line - side)[::-1]])


def disc(x, y, radius, high=None, parts=40):
    turn = np.linspace(0, 2 * np.pi, parts, endpoint=False)
    return np.stack([x + radius * np.cos(turn), y + (high or radius) * np.sin(turn)], 1)


def box(left, top, right, bottom):
    return np.array([[left, top], [right, top], [right, bottom], [left, bottom]], float)


def oriented(polygon):
    x, y = polygon.T
    return polygon if np.dot(x, np.roll(y, -1)) >= np.dot(y, np.roll(x, -1)) else polygon[::-1]


def coverage(polygons, width, height, fine=8, holes=()):
    """How much of every pixel lies within the polygons and outside the holes. The edges are exact from left to
    right, and looked at `fine` times in the height of each pixel."""
    ordered = [oriented(np.asarray(it, float)) for it in polygons] + [oriented(np.asarray(it, float))[::-1] for it in holes]
    a = np.concatenate(ordered) * (1, fine)
    b = np.concatenate([np.roll(it, -1, 0) for it in ordered]) * (1, fine)
    first = np.clip(np.ceil(np.minimum(a[:, 1], b[:, 1]) - 0.5), 0, height * fine).astype(int)
    last = np.clip(np.ceil(np.maximum(a[:, 1], b[:, 1]) - 0.5), 0, height * fine).astype(int)
    count = last - first
    edge = np.repeat(np.arange(len(a)), count)
    row = np.arange(count.sum()) - np.repeat(np.cumsum(count) - count, count) + first[edge]
    slope = (b[edge, 0] - a[edge, 0]) / (b[edge, 1] - a[edge, 1])
    x = np.clip(a[edge, 0] + (row + 0.5 - a[edge, 1]) * slope, 0, width)
    way = np.where(b[edge, 1] > a[edge, 1], -1.0, 1.0)
    column = np.minimum(x.astype(int), width)
    part = x - column
    cell = row * (width + 2) + column
    size = height * fine * (width + 2)
    change = np.bincount(cell, way * (1 - part), size) + np.bincount(cell + 1, way * part, size)
    winding = np.cumsum(change.reshape(height * fine, width + 2), axis=1)[:, :width]
    filled = np.clip(winding, 0, 1).reshape(height, fine, width)
    return filled.mean(1).astype(np.float32)


def distance(contours, x, y):
    """How far the pixels at the columns x and the rows y lie from closed outlines, less than zero inside them."""
    x, y = np.float32(x)[None, :], np.float32(y)[:, None]
    nearest = np.full((y.size, x.size), np.inf, np.float32)
    inside = np.zeros(nearest.shape, bool)
    for contour in contours:
        for a, b in zip(np.float32(contour), np.float32(np.roll(contour, -1, 0))):
            way = b - a
            long = float(way @ way)
            if long == 0:
                continue
            off_x, off_y = x - a[0], y - a[1]
            along = np.clip((off_x * way[0] + off_y * way[1]) / long, 0, 1)
            np.minimum(nearest, (off_x - along * way[0]) ** 2 + (off_y - along * way[1]) ** 2, out=nearest)
            rows = np.flatnonzero((a[1] <= y[:, 0]) != (b[1] <= y[:, 0]))
            if rows.size:
                inside[rows] ^= off_x < off_y[rows] / way[1] * way[0]
    return np.where(inside, -1, 1) * np.sqrt(nearest)


def edge(far):
    """How much of a pixel is covered by something whose edge is `far` pixels away."""
    return np.clip(0.5 - far, 0, 1)


def smooth(low, high, value):
    t = np.clip((value - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    return a + (b - a) * t


def resample(plane, rows, columns):
    """A coarse plane at finer places, which are given in its own cells."""
    def split(place, size):
        place = np.clip(np.asarray(place, np.float32), 0, size - 1.001)
        return place.astype(int), place.astype(int) + 1, place % 1

    (a, b, f), (c, d, g) = split(rows, plane.shape[0]), split(columns, plane.shape[1])
    plane = mix(plane[a], plane[b], f[:, None])
    return mix(plane[:, c], plane[:, d], g)


def colour(text):
    return np.array([int(text[i:i + 2], 16) for i in (1, 3, 5)], np.float32) / 255


def ramp(stops, value):
    """The colours between stops [(place, "#rrggbb"), ...] at every value, mixed as light is."""
    places = [it[0] for it in stops]
    colours = np.array([colour(it[1]) for it in stops]) ** 2.2
    return np.stack([np.interp(value, places, colours[:, i]) for i in range(3)], -1).astype(np.float32) ** (1 / 2.2)


def over(top, bottom):
    """One picture with straight alpha on another."""
    cover = top[..., 3:] + bottom[..., 3:] * (1 - top[..., 3:])
    mixed = top[..., :3] * top[..., 3:] + bottom[..., :3] * bottom[..., 3:] * (1 - top[..., 3:])
    return np.concatenate([mixed / np.maximum(cover, 1e-6), cover], -1)


def scattered(column, row, seed):
    """A number from 0 to 1 for every cell of a grid that looks like chance and is always the same."""
    it = (column.astype(np.int64) * 374761393 + row.astype(np.int64) * 668265263 + seed * 1274126177) & 0xFFFFFFFF
    it = ((it ^ (it >> 13)) * 1103515245 + 12345) & 0xFFFFFFFF
    it = ((it ^ (it >> 16)) * 69069 + 1) & 0xFFFFFFFF
    return ((it ^ (it >> 15)) & 0xFFFFFF).astype(np.float32) / 0x1000000


def waves(x, y, seed=0):
    """Smooth noise with bumps about one unit wide, from about -1 to 1."""
    column, row = np.floor(x), np.floor(y)
    u, v = x - column, y - row
    fade_u, fade_v = u * u * u * (u * (6 * u - 15) + 10), v * v * v * (v * (6 * v - 15) + 10)
    corners = []
    for down in (0, 1):
        for across in (0, 1):
            turn = scattered(column + across, row + down, seed) * 2 * np.pi
            corners.append(np.cos(turn) * (u - across) + np.sin(turn) * (v - down))
    return 1.5 * mix(mix(corners[0], corners[1], fade_u), mix(corners[2], corners[3], fade_u), fade_v)


def rough(x, y, octaves=5, seed=0, less=0.5):
    """Noise with ever finer noise on it."""
    total, strength, whole = 0, 1.0, 0
    for octave in range(octaves):
        # Every octave is turned a little, so that their grids never lie on each other.
        total = total + strength * waves(x, y, seed + octave)
        whole += strength
        x, y, strength = 1.6 * x + 1.2 * y + 5.2, -1.2 * x + 1.6 * y + 1.3, strength * less
    return total / whole
