"""Tools for surfaces made of quads and triangles: finer ones, their normals, and smoothing."""

import numpy as np

unit = lambda it: it / np.maximum(np.linalg.norm(it, axis=-1, keepdims=True), 1e-12)


def summed(index, values, count):
    """The sum of all values that belong to each index."""
    values = np.asarray(values, float)
    flat = values.reshape(len(values), -1)
    result = np.stack([np.bincount(index, flat[:, it], count) for it in range(flat.shape[1])], 1)
    return result.reshape((count,) + values.shape[1:])


def edges_of(faces):
    """Every edge once, which edge each side of each face is, and how many faces share it."""
    count = faces.shape[1]
    sides = np.stack([faces, np.roll(faces, -1, 1)], 2).reshape(-1, 2)
    edges, own, many = np.unique(np.sort(sides, 1), axis=0, return_inverse=True, return_counts=True)
    return edges, own.reshape(-1, count), many


class Finer:
    """One step of Catmull and Clark: every quad becomes four, and all is evened out. Called with
    numbers for the old corners it returns those for the new ones, whatever they mean."""

    def __init__(self, faces, count):
        self.old, self.count = faces, count
        self.edges, self.own, self.many = edges_of(faces)
        point, edge = np.arange(count), count + np.arange(len(self.edges))
        middle = count + len(self.edges) + np.arange(len(faces))
        rows = []
        for side in range(4):
            rows.append(np.stack([point[faces[:, side]], edge[self.own[:, side]], middle, edge[self.own[:, side - 1]]], 1))
        self.faces = np.stack(rows, 1).reshape(-1, 4)
        self.size = middle[-1] + 1

    def __call__(self, values, sharp=True):
        values = np.asarray(values, float)
        flat = values.reshape(len(values), -1)
        count, faces, edges = self.count, self.old, self.edges
        middle = flat[faces].mean(1)
        between = flat[edges].mean(1)
        around = summed(self.own.reshape(-1), np.repeat(middle, 4, 0), len(edges)) / self.many[:, None]
        rim = self.many < 2
        edge = np.where(rim[:, None], between, 0.5 * (between + around))
        # Corners: the mean of all faces and edges around, and of themselves.
        near = np.bincount(faces.reshape(-1), minlength=count).astype(float)
        by_face = summed(faces.reshape(-1), np.repeat(middle, 4, 0), count) / np.maximum(near, 1.0)[:, None]
        ends = edges.reshape(-1)
        degree = np.bincount(ends, minlength=count).astype(float)
        by_edge = summed(ends, np.repeat(between, 2, 0), count) / np.maximum(degree, 1.0)[:, None]
        n = np.maximum(near, 3.0)[:, None]
        point = (by_face + 2.0 * by_edge + (n - 3.0) * flat) / n
        # On the rim only the rim counts.
        on_rim = np.zeros(count, bool)
        on_rim[edges[rim].reshape(-1)] = True
        if on_rim.any():
            ends = edges[rim].reshape(-1)
            mean = summed(ends, np.repeat(between[rim], 2, 0), count) / np.maximum(np.bincount(ends, minlength=count), 1)[:, None]
            point = np.where(on_rim[:, None], 0.5 * flat + 0.5 * mean, point)
        return np.concatenate([point, edge, middle]).reshape((self.size,) + values.shape[1:])


def triangles_of(faces, places=None):
    """Two triangles for each quad, cut along its shorter diagonal."""
    if faces.shape[1] == 3:
        return faces
    a, b, c, d = faces.T
    one = np.stack([a, b, c, a, c, d], 1)
    two = np.stack([a, b, d, b, c, d], 1)
    if places is None:
        return one.reshape(-1, 3)
    first = np.linalg.norm(places[a] - places[c], axis=1) <= np.linalg.norm(places[b] - places[d], axis=1)
    return np.where(first[:, None], one, two).reshape(-1, 3)


def normals_of(places, triangles):
    """The way out at each corner, for which each face counts as much as its angle there."""
    result = np.zeros_like(places)
    side = np.cross(places[triangles[:, 1]] - places[triangles[:, 0]], places[triangles[:, 2]] - places[triangles[:, 0]])
    side = unit(side)
    for it in range(3):
        a, b, c = (places[triangles[:, (it + k) % 3]] for k in range(3))
        angle = np.arccos(np.clip((unit(b - a) * unit(c - a)).sum(1), -1.0, 1.0))
        result += summed(triangles[:, it], side * angle[:, None], len(places))
    return unit(result)


class Evener:
    """Evens numbers at the corners of a surface out with their neighbours."""

    def __init__(self, faces, count):
        edges = edges_of(faces)[0]
        self.one, self.two = np.concatenate([edges[:, 0], edges[:, 1]]), np.concatenate([edges[:, 1], edges[:, 0]])
        self.degree = np.maximum(np.bincount(self.one, minlength=count), 1).astype(float)
        self.count = count

    def mean(self, values):
        flat = values.reshape(len(values), -1)
        return (summed(self.one, flat[self.two], self.count) / self.degree[:, None]).reshape(values.shape)

    def __call__(self, values, rounds, share=0.5, much=None):
        values = np.asarray(values, float).copy()
        much = share if much is None else share * np.asarray(much, float).reshape((-1,) + (1,) * (values.ndim - 1))
        for _ in range(rounds):
            values += much * (self.mean(values) - values)
        return values


def grown(chosen, faces, rounds):
    """Those chosen among the corners, and all around them."""
    chosen = chosen.copy()
    for _ in range(rounds):
        near = chosen[faces].any(1)
        chosen[faces[near]] = True
    return chosen


def halved(triangles, chosen, count):
    """Splits triangles at the middles of some of their edges. `chosen` says for each edge, as `edges_of`
    lists them, whether it gets a new corner. Those are numbered from `count` on. No gaps come about,
    because both sides of an edge are split alike."""
    edges, own, _ = edges_of(triangles)
    new = np.full(len(edges), -1)
    new[chosen] = count + np.arange(chosen.sum())
    middle = new[own]
    many, rows = (middle >= 0).sum(1), [triangles[(middle < 0).all(1)]]
    for side in range(3):
        a, b, c = (triangles[:, (side + it) % 3] for it in range(3))
        ab, bc, ca = (middle[:, (side + it) % 3] for it in range(3))
        it = (many == 1) & (ab >= 0)
        rows += [np.stack([a, ab, c], 1)[it], np.stack([ab, b, c], 1)[it]]
        it = (many == 2) & (ca < 0)
        rows += [np.stack([ab, b, bc], 1)[it], np.stack([a, ab, bc], 1)[it], np.stack([a, bc, c], 1)[it]]
        it = many == 3
        rows.append(np.stack([a, ab, ca], 1)[it])
        if side == 0:
            rows.append(np.stack([ab, bc, ca], 1)[it])
    return np.concatenate(rows), edges[chosen]


def between(places, normals, pairs):
    """The middles of some edges, not on the straight line but on the round surface that the normals tell of."""
    a, b = places[pairs[:, 0]], places[pairs[:, 1]]
    middle, moved = 0.5 * (a + b), 0.0
    for end, corner in ((a, 0), (b, 1)):
        way = normals[pairs[:, corner]]
        moved = moved - 0.25 * ((middle - end) * way).sum(1, keepdims=True) * way
    return middle + moved
