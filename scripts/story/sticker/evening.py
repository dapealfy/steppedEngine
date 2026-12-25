"""The finished logo for looking at: tilted, with its shadow, on a dark blue evening."""

import numpy as np

from .draw import colour, mix, smooth


def blurred(values, reach):
    """Softened by about that many pixels, with three passes of a running mean along both axes."""
    size = max(1, int(reach) | 1)
    for axis in (0, 1) * 3:
        ends = [(0, 0), (0, 0)]
        ends[axis] = (size // 2 + 1, size // 2)
        total = np.cumsum(np.pad(values, ends, mode="edge"), axis, dtype=np.float64)
        after, before = (np.take(total, range(first, first + values.shape[axis]), axis) for first in (size, 0))
        values = ((after - before) / size).astype(np.float32)
    return values


def crisp(t):
    """The weights of a cubic that keeps a turned picture sharp."""
    t = np.abs(t).astype(np.float32)
    return np.where(t < 1, 1.5 * t**3 - 2.5 * t**2 + 1, np.where(t < 2, -0.5 * t**3 + 2.5 * t**2 - 4 * t + 2, 0))


def turned(picture, width, height, degrees):
    """The picture in the middle of another sheet, turned around its middle. Its colours are multiplied by its alpha."""
    high, wide = picture.shape[:2]
    angle = np.radians(degrees)
    x, y = np.meshgrid(np.arange(width) - (width - 1) / 2, np.arange(height) - (height - 1) / 2)
    u = x * np.cos(angle) + y * np.sin(angle) + (wide - 1) / 2
    v = -x * np.sin(angle) + y * np.cos(angle) + (high - 1) / 2
    ready = np.concatenate([picture[..., :3] * picture[..., 3:], picture[..., 3:]], -1)
    left, top = np.floor(u).astype(int), np.floor(v).astype(int)
    result = np.zeros((height, width, 4), np.float32)
    for row in range(-1, 3):
        for column in range(-1, 3):
            r, c = top + row, left + column
            within = (c >= 0) & (c < wide) & (r >= 0) & (r < high)
            weight = np.where(within, crisp(u - c) * crisp(v - r), 0)
            result += weight[..., None] * ready[np.clip(r, 0, high - 1), np.clip(c, 0, wide - 1)]
    return np.clip(result, 0, 1)


def evening(logo, tilt, width=2400, height=1350):
    scale = width / 2400
    x, y = np.meshgrid(np.linspace(-1, 1, width), np.linspace(-1, 1, height))
    ground = mix(colour("#0a1330"), colour("#21406f"), smooth(-1.1, 1.3, y)[..., None])
    ground = ground * (1 - 0.42 * smooth(0.55, 1.6, np.hypot(x * 0.95, y)))[..., None]
    top = turned(logo, width, height, tilt)
    # A wide soft shadow, and a narrow one right under the edge.
    for reach, down, right, strong in ((46, 26, 8, 0.55), (9, 7, 3, 0.35)):
        shadow = np.roll(blurred(top[..., 3], reach * scale), (round(down * scale), round(right * scale)), (0, 1))
        ground = ground * (1 - strong * shadow)[..., None]
    grain = np.random.default_rng(7).normal(0, 1 / 255, (height, width, 3))         # against bands in the dark blue
    return top[..., :3] + (ground + grain) * (1 - top[..., 3:])
