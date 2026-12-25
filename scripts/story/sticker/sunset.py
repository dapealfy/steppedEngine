"""The sunrise that runs through the letters: a sky from crimson to gold, small high clouds and long streaks lit
from below, and great heaped clouds, which are computed as volumes that the light of the sun goes through.

Everything here is painted as warmth, a number from 0 (wine red) to 1 (nearly white), and gets its colour from one
ramp at the end. So all of it goes together."""

import numpy as np

from .draw import edge, mix, ramp, resample, rough, smooth, waves

SUN = (1.951, 0.792)    # in the leg of the second P, just out of the sea
DISC = 0.066
HORIZON = 0.862
WARMTH = [(0.0, "#571534"), (0.12, "#8a2038"), (0.25, "#bd383d"), (0.40, "#e2523d"), (0.55, "#f56f39"), (0.70, "#fb9538"),
          (0.81, "#fdb52e"), (0.90, "#ffd052"), (0.97, "#ffe894"), (1.03, "#fff5cc"), (1.1, "#fffcec")]


def painted(warmth):
    return ramp(WARMTH, warmth)


def from_sun(x, y):
    """How far a place is from the sun, as its glow sees it: wider than high."""
    return np.sqrt(((x - SUN[0]) / 1.7) ** 2 + (y - SUN[1]) ** 2)


def air(x, y):
    """The clear sky: crimson above the S, brighter towards the right, gold over the sea."""
    away = from_sun(x, y)
    height = np.interp(y, [-0.45, 0, 0.25, 0.48, 0.64, 0.77, HORIZON, 1.5], [0.10, 0.30, 0.42, 0.57, 0.74, 0.85, 0.88, 0.86])
    height = height + 0.10 * smooth(0.0, 1.7, x) * smooth(0.75, 0.0, y)
    return height + 0.13 * np.exp(-away / 0.30) + 0.08 * np.exp(-(away / 0.13) ** 2) - 0.03 * smooth(0.3, 1.5, away)


def high_clouds(x, y):
    """Rows of small clouds high up, which come closer together towards the horizon: how dense, how brightly lit."""
    rise = np.maximum(HORIZON + 0.10 - y, 0.05)
    far, across = 0.62 / rise, (x - SUN[0]) * 0.62 / rise

    def dense(far, across):
        u, v = across * 1.25 + 0.35 * far, far * 3.1
        u, v = u + 0.35 * waves(u * 0.9, v * 0.9, 31), v + 0.35 * waves(u * 0.9 + 7, v * 0.9, 32)
        patches = rough(across * 0.55 + 3, far * 0.8, 3, 33)
        return 0.62 * rough(u * 1.7, v * 1.7, 5, 34) + 0.75 * patches

    here = dense(far, across)
    towards = dense(far + 0.045, across - 0.05 * np.clip(across / 0.4, -1, 1))
    cover = smooth(0.02, 0.30, here) * smooth(0.66, 0.40, y)
    return cover, np.clip(0.5 + 2.6 * (here - towards), 0, 1)


def streak(x, y, left, right, height, thick, seed):
    """A long thin cloud that frays out at both ends: how dense, and how close to its lower edge."""
    along = np.clip((x - left) / (right - left), 0, 1)
    lens = np.clip(np.sin(np.pi * along ** 0.9), 0, 1) ** 0.8
    line = np.float32(seed)
    middle = height + 0.016 * waves(x * 2.3, line, seed) + 0.006 * waves(x * 8.1, line, seed + 1)
    frayed = rough(x * 5.5, (y - middle) * 34 + seed, 5, seed + 2)
    depth = (y - middle) / thick
    body = lens * (1.0 + 0.9 * rough(x * 3.7, np.full_like(x, seed), 3, seed + 4))
    cover = smooth(0.05, 0.62, body - np.where(depth < 0, -depth * 0.8, depth * 2.3) + 0.85 * frayed)
    return cover * smooth(0, 0.12, lens), smooth(-1.1, 0.25, depth + 0.35 * frayed)


# From where to where, how high, how thick, and a number for its shape.
STREAKS = [(-0.70, 0.62, 0.455, 0.040, 41), (0.10, 1.32, 0.285, 0.036, 42), (0.72, 1.95, 0.430, 0.044, 43),
           (1.40, 2.75, 0.335, 0.040, 45), (1.98, 3.05, 0.515, 0.042, 46), (2.45, 3.80, 0.380, 0.040, 47),
           (2.05, 2.75, 0.640, 0.022, 48), (2.28, 3.55, 0.165, 0.034, 49)]


def sky(sheet):
    """The warmth of everything that is far away."""
    x, y = sheet.grid()
    away = from_sun(x, y)
    warmth = air(x, y).astype(np.float32)
    turn = np.arctan2(SUN[1] - y, x - SUN[0])
    rays = rough(turn * 5.0, np.full_like(turn, 0.3), 3, 51)
    warmth += 0.055 * rays * smooth(0.06, 0.25, away) * np.exp(-away / 0.9) * smooth(HORIZON, HORIZON - 0.12, y)
    cover, lit = high_clouds(x, y)
    glow = 0.17 + 0.16 * np.exp(-away / 0.8)
    warmth = mix(warmth, warmth - 0.05 + glow * lit * 1.35, cover)
    for left, right, height, thick, seed in STREAKS:
        cover, low = streak(x, y, left, right, height, thick, seed)
        near = np.exp(-away / 0.75)
        warmth = mix(warmth, warmth + 0.02 + (0.20 + 0.12 * near) * low, cover * 0.9)
    return warmth


def heap_volume(size, cells, seed):
    """A cube of round heaps that goes on at its other side: 1 in the middle of each, less where they meet."""
    points = np.random.default_rng(seed).random((cells, cells, cells, 3)).astype(np.float32)
    place = (np.arange(size, dtype=np.float32) + 0.5) / size * cells
    cell, part = place.astype(int), place % 1
    nearest = np.full((size, size, size), 9.0, np.float32)
    for back in (-1, 0, 1):
        for down in (-1, 0, 1):
            for across in (-1, 0, 1):
                it = points[np.ix_((cell + back) % cells, (cell + down) % cells, (cell + across) % cells)]
                far = (back + it[..., 2] - part[:, None, None]) ** 2
                far = far + (down + it[..., 1] - part[:, None]) ** 2 + (across + it[..., 0] - part) ** 2
                np.minimum(nearest, far, out=nearest)
    return np.clip(1 - np.sqrt(nearest) / 1.05, 0, 1)


def heaps_on_heaps(size=112):
    volume = 0.56 * heap_volume(size, 4, 1) + 0.28 * heap_volume(size, 8, 2) + 0.16 * heap_volume(size, 16, 3)
    return (volume - volume.min()) / np.ptp(volume)


def layer(volume, z, y, x):
    """One layer of the repeating cube: z is a number, y and x are lines of places, all measured in cubes."""
    size = len(volume)

    def split(place):
        place = np.asarray(place, np.float32) % 1.0 * size - 0.5
        low = np.floor(place)
        return low.astype(int) % size, (low.astype(int) + 1) % size, (place - low).astype(np.float32)

    (a, b, f), (c, d, g), (e, h, i) = split(z), split(y), split(x)
    plane = mix(volume[a], volume[b], f)
    plane = mix(plane[c], plane[d], g[:, None])
    return mix(plane[:, e], plane[:, h], i)


def heads(x, y, z, radius, seed, count=10):
    """The round masses of one cloud: a big one, and smaller ones around its upper half."""
    chance = np.random.default_rng(seed)
    masses = [(x, y, z, radius)]
    for number in range(count):
        turn = np.pi * (0.02 + 0.96 * (number + chance.uniform(0.2, 0.8)) / count)
        far = radius * chance.uniform(0.62, 1.0)
        size = radius * chance.uniform(0.30, 0.55)
        masses.append((x + far * np.cos(turn) * 1.1, y - far * np.sin(turn) * 0.88, z + chance.uniform(-0.6, 0.5) * radius, size))
    return masses


CLOUDS = [(-0.72, 0.68, 0.30, 0.21), (-0.42, 0.60, 0.36, 0.19), (-0.13, 0.72, 0.26, 0.15), (0.08, 0.66, 0.34, 0.15),
          (0.33, 0.70, 0.26, 0.15), (0.50, 0.60, 0.36, 0.15), (0.74, 0.54, 0.36, 0.18), (0.80, 0.72, 0.24, 0.16),
          (1.03, 0.65, 0.34, 0.15), (1.21, 0.71, 0.26, 0.13), (1.39, 0.70, 0.34, 0.11), (1.55, 0.76, 0.30, 0.08),
          (1.69, 0.79, 0.32, 0.05), (2.23, 0.79, 0.32, 0.05), (2.37, 0.75, 0.32, 0.08), (2.55, 0.72, 0.30, 0.11),
          (2.78, 0.69, 0.34, 0.13), (2.99, 0.62, 0.34, 0.16), (3.10, 0.75, 0.24, 0.14), (3.33, 0.64, 0.34, 0.18),
          (3.63, 0.58, 0.36, 0.20), (3.92, 0.68, 0.30, 0.19)]
LUMPS = ((0.86, 2.7), (0.29, 0.70), (0.095, 0.24), (0.031, 0.09))      # how large the heaps are, and how far they stand out
SHARP = 6.0             # how suddenly the clouds begin
SHADE = 1.2             # how much the small heaps shade each other
DEEP = 0.62             # from the front of the clouds to their back
FLOOR = 0.90            # where they end in the haze
LAMP = (SUN[0], SUN[1] - 0.34, 0.12)
FINE = 100              # cells of the coarse grid of shapes and light, in the height of a letter


def solid(masses, x, y, z):
    """How deep every cell of a grid lies within the round masses."""
    inside = np.full((len(z), len(y), len(x)), -9.0, np.float32)
    for middle_x, middle_y, middle_z, radius in masses:
        reach = 2 * radius + 0.1
        near = slice(*np.searchsorted(x, (middle_x - reach, middle_x + reach)))
        far = np.sqrt((x[near] - middle_x) ** 2 + (y[:, None] - middle_y) ** 2 + (z[:, None, None] - middle_z) ** 2)
        before, now = inside[:, :, near], (radius - far).astype(np.float32)
        part = np.clip(0.5 + (now - before) / 0.06, 0, 1)
        inside[:, :, near] = mix(before, now, part) + 0.03 * part * (1 - part)
    return inside


def dense(volume, inside, z, y, x):
    """How dense the clouds are in one layer."""
    thick = inside / 0.075
    for number, (size, strong) in enumerate(LUMPS):
        heap = layer(volume, z / size + 0.3 * number, y / size, (x + 0.35 * z) / size)
        thick = thick + strong * (heap - (0.55 if number else 0.60))
    return np.clip(SHARP * thick, 0, 1) * np.clip((FLOOR - y) / 0.13, 0, 1)[:, None]


def light_through(grid, x, y, z, reach=0.36, steps=16):
    """How much of the light of the sun is left at every cell of a coarse grid."""
    places = np.meshgrid(z, y, x, indexing="ij")
    way = [lamp - place for lamp, place in zip(LAMP[::-1], places)]
    long = np.sqrt(sum(it * it for it in way))
    cells = np.meshgrid(*(np.arange(it, dtype=np.float32) for it in grid.shape), indexing="ij")
    total = np.zeros_like(grid)
    for step in range(1, steps + 1):
        at = [(cell + it / long * (reach / steps * FINE * step) + 0.5).astype(np.int32) for cell, it in zip(cells, way)]
        within = np.logical_and.reduce([(it >= 0) & (it < size) for it, size in zip(at, grid.shape)])
        total += np.where(within, grid[tuple(np.clip(it, 0, size - 1) for it, size in zip(at, grid.shape))], 0)
    total *= reach / steps
    # Light that is thrown from drop to drop reaches deeper than what goes straight.
    return np.maximum(np.exp(-11 * total), 0.60 * np.exp(-3.2 * total))


def clouds(sheet, volume, steps=128):
    """The heaped clouds: how much of the sky they cover, and how brightly they are lit."""
    top, bottom = 0.0, FLOOR + 0.02
    x = np.arange(sheet.x[0], sheet.x[-1] + 2 / FINE, 1 / FINE, dtype=np.float32)
    y = np.arange(top, bottom + 1 / FINE, 1 / FINE, dtype=np.float32)
    z = np.arange(0, DEEP + 2 / FINE, 1 / FINE, dtype=np.float32)
    inside = solid([it for seed, cloud in enumerate(CLOUDS) for it in heads(*cloud, seed)], x, y, z)
    light = light_through(np.stack([dense(volume, *it, y, x) for it in zip(inside, z)]), x, y, z)
    rows = np.flatnonzero((sheet.y > top) & (sheet.y < bottom - 0.01))
    down, across = (sheet.y[rows] - top) * FINE, (sheet.x - x[0]) * FINE
    # A short step from every place towards the sun, for the shade of the small heaps.
    aside = 0.016 * np.clip((SUN[0] - sheet.x) / 0.5, -1, 1).astype(np.float32)
    clear, bright = np.ones((len(rows), sheet.width), np.float32), np.zeros((len(rows), sheet.width), np.float32)
    for step in range(steps):
        deep = (step + 0.5) / steps * DEEP
        k, f = int(deep * FINE), deep * FINE % 1
        shape = resample(mix(inside[k], inside[k + 1], f), down, across)
        thick = dense(volume, shape, deep, sheet.y[rows], sheet.x)
        if not thick.any():
            continue
        nearer = dense(volume, shape + 0.004, deep - 0.006, sheet.y[rows] - 0.011, sheet.x + aside)
        here = clear * (1 - np.exp(-thick * 75 * DEEP / steps))
        bright += here * resample(mix(light[k], light[k + 1], f), down, across) * np.exp(-SHADE * nearer + 0.6 * SHADE * thick)
        clear -= here
    cover, lit = np.zeros((2, sheet.height, sheet.width), np.float32)
    cover[rows], lit[rows] = 1 - clear, bright / np.maximum(1 - clear, 1e-3)
    return cover * smooth(0.93, 0.72, sheet.y)[:, None], lit


def cloud_warmth(sheet, lit):
    """Light becomes warmth as on film: it never burns out, and there is something to see in the shade as well."""
    x, y = sheet.grid()
    near = np.exp(-np.abs(x - SUN[0]) / 0.9)
    return 0.38 + 0.06 * near + (0.62 + 0.06 * near) * (1 - np.exp(-1.5 * lit)) + 0.24 * smooth(0.50, 0.82, y)


def sky_layer(sheet):
    x, y = sheet.grid()
    disc = edge((np.hypot(x - SUN[0], y - SUN[1]) - DISC) * sheet.cap)
    return np.concatenate([painted(mix(sky(sheet), 1.1, disc)), np.ones_like(x)[..., None]], -1)


def cloud_layer(sheet):
    cover, lit = clouds(sheet, heaps_on_heaps())
    # Where there is nothing, the colour of a cloud in the shade, so that the edges stay clean when it is drawn smaller.
    lit = np.where(cover < 0.5 / 255, 0, lit)
    return np.concatenate([painted(cloud_warmth(sheet, lit)), cover[..., None]], -1)
