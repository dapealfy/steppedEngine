"""Finds a few boxes that fill a thing, for the physics of the game: nobody walks through them."""

import numpy as np

# No box is worth it that holds less of the thing than this.
LEAST = 0.05


def filled(points, step):
    """Which cells of a grid a surface goes through or goes around, and where the grid begins."""
    low = points.min(0)
    cells = np.floor((points - low) / step).astype(int)
    size = cells.max(0) + 3
    solid = np.zeros(size, bool)
    solid[tuple((cells + 1).T)] = True
    outside = np.zeros(size, bool)
    outside[0, 0, 0] = True
    while True:
        grown = outside.copy()
        for axis in range(3):
            for way in (1, -1):
                grown |= np.roll(outside, way, axis)
        grown &= ~solid
        if (grown == outside).all():
            return ~outside, low - step
        outside = grown


def held(sums, low, high):
    """How many full cells lie in a box, from a table of sums."""
    (a, b, c), (x, y, z) = low, high
    s = sums
    return s[x, y, z] - s[a, y, z] - s[x, b, z] - s[x, y, c] + s[a, b, z] + s[a, y, c] + s[x, b, c] - s[a, b, c]


def largest(solid, left, dice):
    """The box that holds the most cells that no other one has, and next to no empty ones."""
    size = solid.shape
    table = lambda it: np.pad(it.astype(np.int64), ((1, 0),) * 3).cumsum(0).cumsum(1).cumsum(2)
    full, new = table(solid), table(left)
    seeds = np.argwhere(left)
    best, most = None, 0
    for seed in seeds[dice.choice(len(seeds), min(len(seeds), 60), replace=False)]:
        low, high = seed.copy(), seed + 1
        grew = True
        while grew:
            grew = False
            for face in dice.permutation(6):
                axis, up = divmod(face, 2)
                a, b = low.copy(), high.copy()
                if up:
                    b[axis] += 1
                else:
                    a[axis] -= 1
                if a[axis] < 0 or b[axis] > size[axis]:
                    continue
                if held(full, a, b) >= 0.9 * np.prod(b - a):
                    low, high, grew = a, b, True
        worth = held(new, low, high)
        if worth > most:
            best, most = (low, high), worth
    return best, most


def around(points, count):
    """At most so many boxes that fill the thing with these points on its surface, each as its lowest and its
    highest corner."""
    if count == 0:
        return []
    size = points.max(0) - points.min(0)
    step = max(float(size.max()) / 40, 0.01)
    solid, origin = filled(points, step)
    # Nobody gets below a seat or a table either.
    first = solid.argmax(1)
    under = solid.any(1) & (first * step < 1.2)
    solid |= under[:, None] & (np.arange(solid.shape[1])[None, :, None] < first[:, None])
    left, all_of_it, dice = solid.copy(), solid.sum(), np.random.default_rng(2)
    found = []
    while len(found) < count and left.any():
        (low, high), most = largest(solid, left, dice)
        if most < LEAST * all_of_it:
            break
        left[tuple(slice(a, b) for a, b in zip(low, high))] = False
        a = np.maximum(origin + low * step, points.min(0))
        b = np.minimum(origin + high * step, points.max(0))
        found.append([[round(float(it), 3) for it in a], [round(float(it), 3) for it in b]])
    return found
