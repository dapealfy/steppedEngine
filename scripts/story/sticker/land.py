"""Everything that stands in front of the sunrise and does not drift: the sea with the way of the sun on it, the
mountain of the next island, hills in the haze, rice terraces, and on them the figures in black."""

import numpy as np

from . import figures
from .draw import colour, coverage, mix, over, rough, smooth, through, waves
from .figures import put
from .sunset import HORIZON, SUN, painted

INK = colour("#17141b")         # the black of the plate, so that the figures grow out of it

# The upper edge of the black land, from the left to the shore.
LAND = [(-1.0, 0.93), (-0.45, 0.94), (-0.20, 0.952), (-0.02, 0.948), (0.20, 0.944), (0.27, 0.915), (0.35, 0.897), (0.42, 0.868),
        (0.52, 0.846), (0.60, 0.828), (0.88, 0.826), (0.97, 0.842), (1.08, 0.858), (1.22, 0.876), (1.36, 0.894), (1.58, 0.899),
        (1.65, 0.912), (1.72, 0.945), (1.78, 0.99), (1.84, 1.04), (1.95, 1.09)]
STEP = 0.0090                   # how high the bank of a terrace is
BEGIN = 40.55                   # where the steps begin: so that the letters end in fields and not in banks
NEAR, FAR = 1.20, 0.885         # where flat land in front and at the back of the hill would lie in the picture

# The hills behind it, and the palms on them: where, and how high.
HILLS = [(-1.0, 0.83), (-0.4, 0.80), (-0.1, 0.835), (0.15, 0.862), (0.34, 0.838), (0.50, 0.800), (0.66, 0.772), (0.86, 0.768),
         (1.02, 0.792), (1.20, 0.822), (1.42, 0.850), (1.66, 0.868), (1.86, 0.880)]
PALMS = [(0.31, 0.10), (0.36, 0.12), (0.455, 0.11), (0.655, 0.12), (0.835, 0.13), (1.155, 0.10), (1.30, 0.10), (1.335, 0.085),
         (1.42, 0.07), (1.56, 0.07)]

# The volcano of the island next door, which is black against the light in the last picture of the prologue.
VOLCANO = [(2.02, 0.866), (2.14, 0.855), (2.28, 0.838), (2.42, 0.812), (2.52, 0.786), (2.585, 0.764), (2.63, 0.757),
           (2.68, 0.752), (2.715, 0.735), (2.755, 0.704), (2.79, 0.679), (2.812, 0.672), (2.835, 0.684), (2.875, 0.717),
           (2.93, 0.755), (3.00, 0.788), (3.10, 0.816), (3.24, 0.838), (3.45, 0.855), (3.70, 0.866)]

# A flock in the bow of the first P, on its way to the sun: where, how large, how far the wings are lifted.
BIRDS = [(1.663, 0.548, 0.0165, 1.0), (1.703, 0.527, 0.0150, 0.4), (1.716, 0.563, 0.0140, 1.2), (1.748, 0.541, 0.0130, 0.9),
         (1.764, 0.514, 0.0115, 0.2), (1.786, 0.533, 0.0110, 1.1)]


def layer(sheet, polygons, tint, holes=()):
    """Outlines filled with one colour, or with a colour for every pixel."""
    polygons, holes = [sheet.pixels(it) for it in polygons], [sheet.pixels(it) for it in holes]
    picture = np.empty((sheet.height, sheet.width, 4), np.float32)
    picture[..., :3], picture[..., 3] = tint, coverage(polygons, sheet.width, sheet.height, holes=holes)
    return picture


def sea(sheet):
    x, y = sheet.grid()
    below = np.maximum(y - HORIZON, 0)
    aside, near = x - SUN[0], 1 / (below + 0.012)
    u, v = aside * near * 2.6, near * 0.62
    ripple = 0.65 * waves(u, v, 61) + 0.45 * waves(u * 2.1 + 3, v * 1.9, 62)
    way = np.exp(-(aside / (0.040 + 0.62 * below)) ** 2)
    wide = np.exp(-np.abs(aside) / 0.55)
    warmth = 0.82 + 0.08 * wide - 0.12 * below + 0.05 * np.exp(-below / 0.012)
    warmth += (0.24 * way + 0.15 * wide) * smooth(-0.25, 0.55, ripple) - 0.15 * smooth(0.05, -0.55, ripple) + 0.08 * way
    cover = np.clip((y - HORIZON) * sheet.cap + 0.5, 0, 1)
    return np.concatenate([painted(warmth), cover[..., None]], -1)


def mountain(sheet):
    x, y = sheet.grid()
    line = through(VOLCANO, 8)
    line[:, 1] += 0.0035 * rough(line[:, 0] * 26, np.zeros(len(line)), 3, 71) * smooth(0.86, 0.78, line[:, 1])
    body = np.concatenate([line, [(line[-1, 0], HORIZON), (line[0, 0], HORIZON)]])
    fog = smooth(0.70, HORIZON - 0.005, y)
    folds = rough((x - 2.81) * 16 / (0.4 + 6 * np.maximum(y - 0.66, 0)), (y - 0.66) * 7, 4, 72)
    shade = 0.055 * smooth(-0.012, 0.05, x - 2.812 + 0.05 * folds) + 0.03 * folds
    return layer(sheet, [body], painted(mix(0.475 - shade, 0.77, fog)))


def hills(sheet):
    """Hills with palms, paler towards their foot, where the mist lies."""
    _, y = sheet.grid()
    chance = np.random.default_rng(91)
    line = through(HILLS, 40)
    flat = np.zeros(len(line))
    line[:, 1] -= 0.010 * np.abs(rough(line[:, 0] * 34, flat, 4, 91)) + 0.004 * np.abs(waves(line[:, 0] * 120, flat, 92))
    shapes = [np.concatenate([line, [(line[-1, 0], 1.05), (line[0, 0], 1.05)]])]
    for place, size in PALMS:
        lean, crown = chance.uniform(-0.25, 0.25), chance.uniform(0.30, 0.36)
        tree = figures.palm(lean=lean, bend=lean * 0.4, crown=crown, seed=int(chance.integers(999)))
        shapes += put(tree, place, np.interp(place, *line.T) + 0.01, size)
    top = line[:, 1].min()
    return layer(sheet, shapes, painted(mix(0.50, 0.78, smooth(top, top + 0.13, y))))


def grass(places, heights, seed, high, every=0.0046):
    """Blades along an edge, so that it looks grown rather than cut."""
    chance = np.random.default_rng(seed)
    blades = []
    for x in np.arange(places[0], places[-1], every):
        x = x + chance.uniform(-0.002, 0.002)
        y = np.interp(x, places, heights)
        tall, lean = high * chance.uniform(0.35, 1.0) ** 1.4, chance.uniform(-0.6, 0.6)
        blades.append(np.array([(x - 0.0012, y + 0.003), (x + lean * tall, y - tall), (x + 0.0012, y + 0.003)]))
    return blades


def finer(places, times):
    """The middles of the parts when every pixel is cut into so many."""
    return np.interp((np.arange(len(places) * times) + 0.5) / times - 0.5, np.arange(len(places)), places)


def fields(x, y, ridge, samples=900):
    """A hill cut into steps, seen from low down. Every column of the picture looks along the land from the front to the
    back, and meets first what hides the rest. Gives for every place whether there is land, how far back it lies, and
    where between two banks: 0 at the one in front, 1 at the next one."""
    deep = np.linspace(0, 1, samples)[:, None]
    ground = NEAR + (FAR - NEAR) * deep
    # In front of the hill the land falls away a little, and more towards the shore.
    falls = 0.040 + 0.030 * smooth(1.05, 1.50, x)
    rise = (FAR - ridge) * deep ** 2.1 - falls * (1 - deep) + 0.5 * STEP
    spurs = 0.013 * rough(x * 1.9 + 5 + 0.5 * deep, 1.5 * deep + 0.3 * x, 2, 201)
    spurs = spurs + 0.0022 * waves(x * 9 + 2 * deep, 4 * deep, 205)
    steps = (rise + spurs * np.sin(np.pi * deep) ** 0.7) / STEP + BEGIN
    part = steps % 1
    surface = ground - STEP * (np.floor(steps) - BEGIN + smooth(0.92, 1.0, part))
    highest = np.minimum.accumulate(surface, 0)
    first = np.stack([np.searchsorted(-highest[:, i], -y) for i in range(len(x))], 1)
    land, first = first < samples, np.minimum(first, samples - 1)
    return land, deep[first, 0], part[first, np.arange(len(x))]


def terraces(sheet, wide=3, high=4):
    """The black land in front, with the sky in the water of its fields."""
    line = through(LAND, 14)
    left, right = np.searchsorted(sheet.x, (-0.2, 1.72))
    rows = np.flatnonzero((sheet.y > 0.78) & (sheet.y < 1.10))
    x, y = finer(sheet.x[left:right], wide), finer(sheet.y[rows], high)
    flat, ridge = np.zeros_like(x), np.interp(x, *line.T)
    land, deep, part = fields(x, y, ridge)
    y = y[:, None]
    tuft = 0.040 * np.abs(waves(x * 330, flat, 206)) + 0.030 * np.abs(waves(x * 140, flat, 207))
    dry = ridge + 0.025 + 0.007 * waves(x * 14, flat, 208)          # land under the feet of the figures
    wet = land & (x < 1.70) & (part > 0.045 + tuft) & (part < 0.93) & (y > dry)
    warmth = 0.78 + 0.14 * deep + 0.07 * np.exp(-np.abs(x - SUN[0]) / 0.9) + 0.05 * rough(x * 7, y * 60, 3, 209)
    warmth -= 0.26 * smooth(0.62, 0.93, part)                       # the next bank, in the water in front of it
    fine = np.concatenate([mix(INK, painted(warmth), wet[..., None]) * land[..., None], land[..., None]], -1)
    coarse = fine.reshape(len(rows), high, right - left, wide, 4).mean((1, 3))
    picture = np.zeros((sheet.height, sheet.width, 4), np.float32)
    picture[rows[0]:rows[-1] + 1, left:right] = coarse / np.maximum(coarse[..., 3:], 1e-4) ** (1, 1, 1, 0)
    body = np.concatenate([line + (0, 0.004), [(line[-1, 0], 2.0), (line[0, 0], 2.0)]])
    return over(picture, layer(sheet, [body, *grass(*line.T, 82, 0.008)], INK))


def standing(sheet):
    """The figures, each in the window of one letter."""
    x, y = sheet.grid()
    walker, openings = figures.rafael()
    here, boat_here = (0.126, 0.950, 0.190), (2.490, 0.920, 0.300)
    boat, cloth, battens = figures.jukung()
    shapes = [
        *put(walker, *here),
        *put(figures.meru(), 0.7425, 0.832, 0.350),
        *put(figures.palm(lean=0.13, bend=0.07, crown=0.30, seed=8), 1.068, 0.868, 0.500),
        *put(figures.palm(lean=-0.10, bend=-0.05, crown=0.34, seed=3), 1.030, 0.860, 0.245),
        *put(figures.gate() + figures.wall(0.30, 0.56) + figures.wall(-0.30, -0.68), 1.4855, 0.902, 0.218),
        *figures.birds(BIRDS),
        *put(boat + battens, *boat_here),
    ]
    sail = painted(0.06 + 0.16 * smooth(0.86, 0.62, y) + 0.05 * smooth(2.36, 2.56, x))
    return over(layer(sheet, shapes, INK, holes=put(openings, *here)), layer(sheet, put(cloth, *boat_here), sail))


def picture(sheet):
    """All of it as one layer with straight alpha."""
    result = mountain(sheet)
    for part in (sea, hills, terraces, standing):
        result = over(part(sheet), result)
    return result
