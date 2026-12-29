"""Makes the clean stone of a model as old as that of a temple by the sea: algae black where water runs down it, dirt in its
hollows, moss and lichen on whatever looks up. bake.py calls it for every point of a prop's picture.

All places are in metres in the axes of the game, with y up, so that spots are as large on a small statue as on a tall one."""

import numpy as np

LIGHT = np.array([0.2126, 0.7152, 0.0722], np.float32)


def linear(colour):
    """Light from a colour as pictures have it, from 0 to 255."""
    held = np.asarray(colour, np.float32) / 255
    return np.where(held <= 0.04045, held / 12.92, ((held + 0.055) / 1.055) ** 2.4)


def patches(at, metres, seed):
    """Soft spots about so large, from 0 to 1, that are nowhere twice the same."""
    p = at / np.asarray(metres, np.float32)
    cell = np.floor(p)
    part = p - cell
    part = part * part * (3 - 2 * part)
    cell = cell.astype(np.int64)
    total = np.zeros(at.shape[:-1], np.float32)
    for corner in range(8):
        off = np.array([corner & 1, corner >> 1 & 1, corner >> 2 & 1])
        x, y, z = np.moveaxis(cell + off, -1, 0)
        mixed = (x * 374761393 + y * 668265263 + z * 1440662683 + seed * 1274126177) & 0xFFFFFFFF
        mixed = ((mixed ^ (mixed >> 13)) * 1274126177) & 0xFFFFFFFF
        value = ((mixed ^ (mixed >> 16)) & 0xFFFF).astype(np.float32) / 65535
        total += np.prod(np.where(off == 1, part, 1 - part), -1) * value
    return total


def smooth(low, high, it):
    share = np.clip((it - low) / (high - low), 0, 1)
    return share * share * (3 - 2 * share)


def mixed(a, b, share):
    return a + (b - a) * share[..., None]


def stone(colour, place, faces, open_to, how):
    """The colour of old stone for every point, from the colour that the model has there, where it is, which way it faces and how
    much of what is around it is open, from 0 to 1. `how` holds

        colour       of the stone when it was new, from 0 to 255
        dirt, moss   how much of either there is: 1 is as much as in a hundred rainy seasons in the hills
        keeps        how much stays of what the model had before: from 0 to 1
        paint        true: whatever is much brighter on it than the stone or has a strong colour was painted, such as a
                     yellow sash, and stays"""
    grey = colour @ LIGHT
    middle = max(float(np.median(grey[grey > 0.002])) if (grey > 0.002).any() else 1.0, 1e-3)
    # What the chisel has left stays, only softer.
    grain = np.clip(grey / middle, 0.45, 1.6) ** 0.7
    up = faces[..., 1]
    cloudy = 0.45 * patches(place, 0.33, 1) + 0.33 * patches(place, 0.09, 2) + 0.22 * patches(place, 0.021, 3)
    new = linear(how["colour"]) * (grain * (0.52 + 0.96 * cloudy))[..., None]
    # Some of it is warmer than the rest.
    new = new * mixed(np.ones(3, np.float32), np.array([1.10, 1.0, 0.82], np.float32), patches(place, 0.21, 4))
    kept = np.full(grey.shape, how.get("keeps", 0.0), np.float32)
    if how.get("paint"):
        full = 1 - colour.min(-1) / np.maximum(colour.max(-1), 1e-4)
        painted = np.maximum(smooth(0.35, 0.60, full) * smooth(0.02, 0.05, colour.max(-1)), smooth(2.2, 3.4, grey / middle))
        kept = np.maximum(kept, 0.85 * painted)
    result = mixed(new, colour, kept)
    deep = 1 - np.clip(open_to, 0, 1)

    # A black crust of algae grows on whatever the rain hits, and runs down from there in narrow streaks, every year the same.
    # What lies in the lee of something stays pale.
    dirt = how.get("dirt", 1.0)
    cover = 0.55 * patches(place, 0.27, 5) + 0.30 * patches(place, 0.075, 6) + 0.15 * patches(place, 0.018, 7)
    crust = smooth(0.40, 0.66, cover + 0.13 * up + 0.05)
    runs = 0.6 * patches(place, [0.085, 1.1, 0.085], 8) + 0.4 * patches(place, [0.026, 0.45, 0.026], 9)
    wet = smooth(0.30, 0.58, patches(place, [0.40, 0.70, 0.40], 10))
    streaks = smooth(0.40, 0.64, runs) * wet * (1 - np.abs(up))
    black = np.clip(dirt * np.maximum(0.86 * crust, 0.95 * streaks), 0, 1)
    result = mixed(result, result * np.array([0.27, 0.28, 0.27], np.float32), black)
    # What rain does not reach keeps its dust and soot.
    result *= (1 - np.clip(dirt, 0, 1.3) * 0.60 * smooth(0.30, 0.85, deep))[..., None]

    # Lichen in small pale spots, on some sides more than on others.
    spots = 0.55 * patches(place, 0.024, 11) + 0.45 * patches(place, 0.0085, 12)
    lichen = smooth(0.60, 0.72, spots) * smooth(0.45, 0.70, patches(place, 0.24, 13)) * (0.35 + 0.65 * smooth(-0.3, 0.6, up))
    result = mixed(result, linear([164, 163, 140]) * (0.7 + 0.6 * patches(place, 0.006, 14))[..., None], 0.42 * lichen)

    # Moss wherever water stays for a while: on top of things, and in the corners below. It thins out towards its edges.
    ragged = 0.50 * patches(place, 0.13, 15) + 0.30 * patches(place, 0.034, 16) + 0.20 * patches(place, 0.009, 17)
    damp = 0.42 * np.clip(up, -0.3, 1) + 0.42 * deep + 1.15 * (ragged - 0.5) + 0.22 * (how.get("moss", 1.0) - 1.0)
    moss = smooth(0.24, 0.62, damp) * min(how.get("moss", 1.0), 1.0)
    green = mixed(linear([52, 57, 27]), linear([92, 98, 46]), patches(place, 0.013, 18)) * (1 - 0.45 * deep)[..., None]
    return mixed(result, green, 0.80 * moss)
