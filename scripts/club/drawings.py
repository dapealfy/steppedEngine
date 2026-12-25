#!/usr/bin/env python3
"""Draws what the night club needs and nobody has scanned: pressed tin, patterned tiles,
peeling paint, old gilding, climbing leaves, carved wood, books, rugs, film posters, signs,
labels, paper umbrellas, murals, and the countdown on its screens. The film that follows
comes from film.py. All names are made up. The pictures go to assets/town/club and are kept
in the repository, so this only has to run again to change them."""

import math
import random
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageOps

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from banners.kit import Ad  # noqa: E402

OUT = Path(__file__).resolve().parents[2] / "assets" / "town" / "club"
SIDE = 1024
INK, BONE = (18, 15, 14), (236, 224, 198)


def grid(side=SIDE, tiles=1):
    """Places on a square, from -1 to 1 within each of its tiles, and which tile it is."""
    at = (np.arange(side) + 0.5) / side * tiles
    x, y = np.meshgrid(at, at)
    return (x % 1) * 2 - 1, (y % 1) * 2 - 1, np.floor(x).astype(int), np.floor(y).astype(int)


def smooth(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def cloud(side=SIDE, first=4, octaves=6, seed=1, fall=0.55):
    """Soft noise from 0 to 1 that repeats at its edges."""
    dice = np.random.default_rng(seed)
    total, weight, sum_ = np.zeros((side, side)), 1.0, 0.0
    for octave in range(octaves):
        n = first << octave
        if n > side:
            break
        small = dice.random((n, n))
        at = (np.arange(side) + 0.5) / side * n - 0.5
        low = np.floor(at).astype(int)
        t = at - low
        t = t * t * (3 - 2 * t)
        a, b = low % n, (low + 1) % n
        rows = small[a] * (1 - t)[:, None] + small[b] * t[:, None]
        total += weight * (rows[:, a] * (1 - t) + rows[:, b] * t)
        sum_ += weight
        weight *= fall
    total /= sum_
    return np.clip((total - total.mean()) / (total.std() * 5) + 0.5, 0, 1)


def blurred(values, by):
    """Softer by so many pixels, across the edges as well."""
    values = np.asarray(values, dtype=np.float64)
    rows, columns = (np.exp(-2 * (math.pi * by * np.fft.fftfreq(n)) ** 2) for n in values.shape)
    return np.fft.ifft2(np.fft.fft2(values) * rows[:, None] * columns).real


def mix(a, b, t):
    t = np.asarray(t)[..., None]
    return np.asarray(a, float) * (1 - t) + np.asarray(b, float) * t


def save(name, colour, height=None, metres=1.0, rough=0.6, metal=0.0, shade=None, depth=1.0):
    """Colours from 0 to 255. The height is in metres, and gives normals and shade."""
    OUT.mkdir(parents=True, exist_ok=True)
    colour = colour if isinstance(colour, Image.Image) else Image.fromarray(np.clip(colour, 0, 255).astype(np.uint8))
    if colour.mode == "RGBA":
        colour.save(OUT / f"{name}.png", optimize=True)
    else:
        colour.save(OUT / f"{name}.jpg", quality=92)
    side = colour.width
    if height is not None:
        texel = metres / side
        right = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / (2 * texel) * depth
        up = (np.roll(height, 1, 0) - np.roll(height, -1, 0)) / (2 * texel) * depth
        long = np.sqrt(right**2 + up**2 + 1)
        normal = np.stack([-right / long, -up / long, 1 / long], axis=2)
        Image.fromarray(((normal * 0.5 + 0.5) * 255).round().astype(np.uint8)).save(OUT / f"{name}-normal.png", optimize=True)
        if shade is None:
            around = blurred(height, side * 0.012) - height
            shade = 1 - np.clip(around / max(np.abs(height).max(), 1e-6) * 1.6, 0, 0.75)
    if height is not None or not np.isscalar(rough) or not np.isscalar(metal):
        shape = (side, side)
        arm = np.stack([np.broadcast_to(1.0 if shade is None else shade, shape), np.broadcast_to(rough, shape), np.broadcast_to(metal, shape)], axis=2)
        Image.fromarray((np.clip(arm, 0, 1) * 255).round().astype(np.uint8)).save(OUT / f"{name}-arm.png", optimize=True)
    return name


def relief(mask, by=(1.5, 4, 9), weights=(0.3, 0.4, 0.5)):
    """A round relief from a drawn mask."""
    m = np.asarray(mask, dtype=np.float32) / 255
    total = np.zeros_like(m)
    for one, weight in zip(by, weights):
        soft = blurred(m, one)
        total += weight * np.clip(soft * 2 - 1, 0, 1) ** 0.6 + 0.15 * weight * soft
    return total / total.max()


# Surfaces that repeat.


def tin():
    """Pressed tin: two by two tiles of 60 cm."""
    u, v, _, _ = grid(tiles=2)
    r, a = np.hypot(u, v), np.arctan2(v, u)
    edge = np.maximum(np.abs(u), np.abs(v))

    def ridge(at, wide, x):
        return np.exp(-(((x - at) / wide) ** 2))

    h = 0.9 * ridge(0.985, 0.03, edge) + 0.7 * ridge(0.80, 0.022, edge) + 0.4 * ridge(0.73, 0.012, edge)
    along = np.where(np.abs(u) > np.abs(v), v, u)
    beads = np.cos(along * math.pi * 14) * 0.5 + 0.5
    h += 0.75 * ridge(0.895, 0.045, edge) * smooth(0.25, 0.9, beads)
    petals = np.abs(np.cos(4 * a))
    h += 0.9 * smooth(0.50, 0.40, r / (0.55 + 0.45 * petals)) * (0.35 + 0.65 * smooth(0, 0.30, r)) * (0.75 + 0.25 * np.cos(16 * a))
    h += 0.9 * smooth(0.10, 0.03, r) + 0.6 * ridge(0.555, 0.02, r)
    # A quarter of a shell in each corner, and leaves between them.
    cu, cv = 0.73 - np.abs(u), 0.73 - np.abs(v)
    cr, ca = np.hypot(cu, cv), np.arctan2(cv, cu)
    inside = (cu > 0) & (cv > 0)
    shell = smooth(0.33, 0.27, cr) * (0.35 + 0.65 * np.abs(np.cos(ca * 7))) + 0.7 * ridge(0.35, 0.018, cr)
    h += np.where(inside, 0.8 * shell, 0)
    for turn in range(4):
        c, s = math.cos(turn * math.pi / 2), math.sin(turn * math.pi / 2)
        x, y = c * u + s * v, -s * u + c * v
        leaf = smooth(1.0, 0.75, np.hypot((x - 0.655) / 0.055, y / 0.24))
        h += 0.7 * leaf * (0.6 + 0.4 * np.abs(np.sin(y * 46)))
    h = blurred(h, 1.4) * 0.011
    worn, stain = cloud(first=3, seed=4), cloud(first=6, seed=8)
    low = 1 - np.clip(h / 0.011, 0, 1)
    colour = mix((139, 108, 74), (58, 44, 33), smooth(0.2, 0.95, low))
    colour = mix(colour, (74, 88, 74), smooth(0.58, 0.85, stain) * smooth(0.4, 1, low) * 0.55)
    colour = mix(colour, (178, 142, 98), smooth(0.55, 0.95, 1 - low) * 0.75)
    colour *= (0.72 + 0.5 * worn)[..., None]
    rough = 0.34 + 0.35 * low + 0.2 * (stain - 0.5)
    return save("tin", colour, h, 1.2, rough, 0.9 - 0.35 * smooth(0.5, 0.8, stain))


def star_tiles():
    """Cement tiles of 20 cm with a star of eight points."""
    u, v, i, j = grid(tiles=8)
    a, b = np.abs(u), np.abs(v)
    square, turned = np.maximum(a, b), (a + b) / math.sqrt(2)
    star = np.minimum(square, turned)
    black = star < 0.60
    ring = (star < 0.44) & (star > 0.36)
    heart = np.maximum(square, turned) < 0.17
    corner = np.maximum(1 - a, 1 - b) < 0.0
    ca, cb = 1 - a, 1 - b
    corner = np.minimum(np.maximum(ca, cb), (ca + cb) / math.sqrt(2)) < 0.26
    dark = (black & ~ring & ~heart) | corner
    dice = np.random.default_rng(5)
    each = dice.random((8, 8))[j, i]
    worn = cloud(first=8, seed=11)
    colour = mix((214, 205, 186), (34, 33, 34), dark.astype(float))
    colour *= (0.80 + 0.16 * each + 0.22 * (worn - 0.5))[..., None]
    gap = smooth(0.965, 0.99, np.maximum(a, b))
    colour = mix(colour, (72, 66, 58), gap)
    h = -0.0016 * blurred(gap, 1.2) + 0.0006 * (each - 0.5) * (1 - gap)
    return save("star_tiles", colour, h, 1.6, 0.30 + 0.35 * worn + 0.3 * gap, 0.0, 1 - 0.5 * gap)


def octagons():
    """Terracotta octagons with small dark squares between them."""
    u, v, i, j = grid(tiles=8)
    a, b = np.abs(u), np.abs(v)
    across = np.maximum(a, b)
    slant = (a + b) / math.sqrt(2)
    inner = slant < 1.0
    gap = np.maximum(smooth(0.955, 0.985, across) * inner, np.exp(-(((slant - 1.0) / 0.02) ** 2)))
    dice = np.random.default_rng(9)
    each = dice.random((8, 8))[j, i]
    worn = cloud(first=6, seed=21)
    clay = mix((150, 78, 48), (118, 58, 38), each)
    colour = np.where(inner[..., None], clay, np.array((38, 36, 36), float))
    colour = colour * (0.76 + 0.45 * worn)[..., None]
    colour = mix(colour, (88, 78, 68), gap)
    h = -0.002 * blurred(gap, 1.4) + 0.0008 * (each - 0.5) * inner
    return save("octagons", colour, h, 1.6, 0.36 + 0.35 * worn + 0.25 * gap, 0.0, 1 - 0.5 * gap)


def peeling():
    """Pale paint that comes off dark boards, as on the panels of an old ceiling."""
    big, fine, stain = cloud(first=3, octaves=7, seed=81, fall=0.62), cloud(first=24, octaves=5, seed=82), cloud(first=5, seed=83)
    at = 0.62 * big + 0.38 * fine
    paint = smooth(0.485, 0.505, at)
    # It lifts where it ends.
    lifted = smooth(0.505, 0.56, at)
    y = (np.arange(SIDE) + 0.5) / SIDE
    board = np.abs(((y * 6) % 1) - 0.5) * 2
    gap = np.broadcast_to(smooth(0.94, 0.985, board)[:, None], (SIDE, SIDE))
    rows = np.repeat(np.random.default_rng(84).random((SIDE, 1)), SIDE, 1)
    grain = blurred(rows, 1.2)
    grain = (grain - grain.min()) / np.ptp(grain)
    wood = mix((44, 30, 22), (70, 48, 33), grain)
    pale = mix((176, 164, 132), (138, 118, 82), smooth(0.45, 0.8, stain))
    pale = pale * (0.86 + 0.26 * fine)[..., None]
    colour = mix(wood, pale, paint * (1 - 0.8 * gap))
    colour = mix(colour, (24, 17, 13), gap * 0.75)
    h = 0.0011 * paint * (0.55 + 0.45 * lifted) + 0.0010 * paint * (1 - lifted) - 0.003 * gap + 0.0004 * grain * (1 - paint)
    return save("peeling", colour, blurred(h, 0.8), 1.5, 0.62 + 0.2 * (1 - paint), 0.0, 1 - 0.6 * gap)


def gilt():
    """Gold leaf that somebody rubbed onto a panel long ago."""
    big, fine, spot = cloud(first=3, octaves=6, seed=91), cloud(first=20, octaves=5, seed=92, fall=0.7), cloud(first=9, octaves=5, seed=93)
    strokes = blurred(np.random.default_rng(94).random((SIDE, SIDE)), 1.0)
    strokes = np.fft.ifft2(np.fft.fft2(strokes) * np.exp(-2 * (math.pi * 26 * np.fft.fftfreq(SIDE)) ** 2)[None, :]).real
    strokes = (strokes - strokes.mean()) / strokes.std()
    worn = smooth(0.58, 0.72, 0.55 * big + 0.45 * fine)
    colour = mix((196, 142, 58), (150, 98, 34), smooth(0.3, 0.7, big))
    colour = colour * (1 + 0.07 * strokes)[..., None]
    colour = mix(colour, (86, 52, 24), worn * 0.85)
    colour = mix(colour, (60, 74, 52), smooth(0.68, 0.82, spot) * 0.5)
    h = 0.0004 * strokes - 0.0008 * worn + 0.0008 * (fine - 0.5)
    return save("gilt", colour, h, 1.6, 0.34 + 0.28 * worn + 0.10 * fine, 0.85 - 0.6 * worn)


def lattice():
    """Small glazed tiles, green ones with a lattice of white ones."""
    u, v, i, j = grid(tiles=16)
    edge = np.maximum(np.abs(u), np.abs(v))
    gap = smooth(0.90, 0.97, edge)
    white = ((i + j) % 4 == 0) | ((i - j) % 4 == 0)
    heart = ((i + j) % 4 == 2) & ((i - j) % 4 == 2)
    dice = np.random.default_rng(97)
    each = dice.random((16, 16))[j, i]
    green = mix((26, 104, 78), (14, 72, 58), each)
    colour = np.where(white[..., None], mix((206, 212, 196), (180, 192, 174), each), green)
    colour = np.where(heart[..., None], np.array((150, 104, 40), float), colour)
    colour = colour * (0.9 + 0.2 * cloud(first=6, seed=98))[..., None]
    colour = mix(colour, (52, 52, 44), gap)
    h = 0.0016 * smooth(1.0, 0.55, edge) - 0.001 * gap + 0.0006 * (each - 0.5) * (1 - gap)
    return save("lattice", colour, h, 0.96, 0.16 + 0.55 * gap, 0.0, 1 - 0.5 * gap)


def leaves():
    """Clumps of climbing leaves, two round ones above and two that hang down in strands."""
    fine = 2
    half = SIDE // 2 * fine
    whole = np.zeros((SIDE, SIDE, 4))
    height = np.zeros((SIDE, SIDE))
    for which in range(4):
        dice = random.Random(700 + which)
        picture = Image.new("RGBA", (half, half), (0, 0, 0, 0))
        level = Image.new("L", (half, half), 0)
        pen = ImageDraw.Draw(picture)
        spots = []
        if which < 2:
            for k in range(120):
                a, r = dice.uniform(0, math.tau), dice.random() ** 0.62
                wide = 0.36 + 0.07 * math.sin(3 * a + which * 2) + 0.05 * math.sin(5 * a + 1)
                spots.append((0.5 + wide * r * math.cos(a), 0.49 + wide * r * math.sin(a), dice.uniform(0.050, 0.088) * (1.05 - 0.35 * r), math.pi / 2 + dice.uniform(-0.9, 0.9)))
        else:
            for strand in range(9):
                x, long = 0.12 + 0.76 * (strand + dice.uniform(-0.3, 0.3)) / 8, dice.uniform(0.45, 0.93)
                sway, phase = dice.uniform(-0.05, 0.05), dice.uniform(0, 6)
                line = [((x + sway * t + 0.014 * math.sin(9 * t + phase)) * half, (0.02 + long * t) * half) for t in np.linspace(0, 1, 24)]
                pen.line(line, fill=(48, 56, 24, 255), width=int(0.005 * half))
                count = int(long * 26)
                for k in range(count):
                    t = (k + dice.random()) / count
                    px, py = line[min(int(t * 23), 23)]
                    side = 1 if k % 2 else -1
                    spots.append((px / half + side * 0.018, py / half, dice.uniform(0.036, 0.060) * (1.1 - 0.5 * t), math.pi / 2 - side * dice.uniform(0.3, 1.0)))
        dice.shuffle(spots) if which < 2 else spots.sort(key=lambda it: it[1])
        for number, (x, y, size, angle) in enumerate(spots):
            depth = number / len(spots) if which < 2 else dice.uniform(0.3, 1.0)
            green = np.array((52, 92, 28)) * (0.42 + 0.75 * depth) * dice.uniform(0.82, 1.18) + np.array((dice.uniform(0, 26), dice.uniform(0, 14), 0)) * depth
            c, s = math.cos(angle), math.sin(angle)

            def at(along, across, x=x, y=y, size=size, c=c, s=s):
                return ((x + size * (along * c - across * s)) * half, (y + size * (along * s + across * c)) * half)

            # A heart with a long tip.
            outline = []
            for k in range(28):
                t = math.tau * k / 28
                along = -math.cos(t)
                across = math.sin(t) * (0.74 - 0.30 * along) * (1 - 0.15 * max(along, 0))
                along = along * (1.0 if along < 0 else 1.18) + 0.16 * math.exp(-((across / 0.22) ** 2)) * (along < 0)
                outline.append((along, across))
            pen.polygon([at(*it) for it in outline], fill=(*[int(it) for it in np.clip(green, 0, 255)], 255))
            ImageDraw.Draw(level).polygon([at(*it) for it in outline], fill=int(60 + 190 * depth))
            pen.polygon([at(*it) for it in outline if it[1] >= -0.02], fill=(*[int(it) for it in np.clip(green * 0.80, 0, 255)], 255))
            pale = tuple(int(it) for it in np.clip(green * 1.35 + 14, 0, 255))
            pen.line([at(-0.85, 0), at(1.05, 0)], fill=(*pale, 255), width=max(2, int(0.05 * size * half)))
            for k in (-0.5, -0.1, 0.3):
                for way in (-1, 1):
                    pen.line([at(k, 0), at(k + 0.34, way * 0.52)], fill=(*pale, 255), width=max(1, int(0.022 * size * half)))
        small = np.asarray(picture.resize((half // fine, half // fine), Image.LANCZOS), float)
        level = np.asarray(level.resize((half // fine, half // fine), Image.LANCZOS), float) / 255
        y0, x0 = which // 2 * SIDE // 2, which % 2 * SIDE // 2
        whole[y0 : y0 + SIDE // 2, x0 : x0 + SIDE // 2] = small
        height[y0 : y0 + SIDE // 2, x0 : x0 + SIDE // 2] = level
    # Where there is no leaf the picture goes on in green, so that no dark rim shows.
    solid = whole[..., 3:] / 255
    around = np.stack([blurred(whole[..., k] * solid[..., 0], 9) for k in range(3)], 2) / np.maximum(blurred(solid[..., 0], 9), 1e-3)[..., None]
    whole[..., :3] = np.where(solid > 0.5, whole[..., :3], np.clip(around, 12, 120))
    return save("leaves", Image.fromarray(np.clip(whole, 0, 255).astype(np.uint8), "RGBA"), blurred(height, 1.5) * 0.02, 1.2, 0.42, 0.0, np.clip(0.35 + 0.75 * height, 0, 1))


def carved():
    """A panel of carved teak, a metre wide: flowers and tendrils between frames."""
    big = SIDE * 2
    mask = Image.new("L", (big, big), 0)
    pen = ImageDraw.Draw(mask)

    def dot(x, y, r):
        pen.ellipse([(x - r) * big, (y - r) * big, (x + r) * big, (y + r) * big], fill=255)

    def curve(places, thick, end=None):
        n = len(places)
        for k, (x, y) in enumerate(places):
            t = k / max(n - 1, 1)
            dot(x, y, 0.5 * (thick + ((end if end is not None else thick) - thick) * t))

    def leaf(x, y, way, long, wide):
        points = []
        for k in range(21):
            t = k / 20
            w = wide * math.sin(math.pi * t**0.8)
            points.append((t * long, w))
        outline = points + [(p, -q) for p, q in reversed(points)]
        c, s = math.cos(way), math.sin(way)
        pen.polygon([((x + c * p - s * q) * big, (y + s * p + c * q) * big) for p, q in outline], fill=255)
        pen.line([(x * big, y * big), ((x + c * long * 0.92) * big, (y + s * long * 0.92) * big)], fill=90, width=int(0.004 * big))

    def flower(x, y, r, petals, turn=0.0):
        for k in range(petals):
            a = turn + math.tau * k / petals
            leaf(x + 0.18 * r * math.cos(a), y + 0.18 * r * math.sin(a), a, r * 0.85, r * 0.21)
        pen.ellipse([(x - 0.24 * r) * big, (y - 0.24 * r) * big, (x + 0.24 * r) * big, (y + 0.24 * r) * big], fill=0)
        dot(x, y, 0.19 * r)

    def tendril(x, y, way, size, hand):
        """A spiral with leaves along its outer side."""
        points = []
        px, py, a = x, y, way
        steps = 90
        for k in range(steps):
            t = k / steps
            bend = hand * (1.2 + 9.5 * t**1.6)
            a += bend * size / steps * 4.4 / size
            px += math.cos(a) * size / steps * (1.35 - t) * 2.0
            py += math.sin(a) * size / steps * (1.35 - t) * 2.0
            points.append((px, py))
            if k in (12, 26, 40, 54):
                leaf(px, py, a - hand * 0.85, size * 0.42 * (1 - 0.5 * t), size * 0.085)
        curve(points, size * 0.10, size * 0.045)
        dot(points[-1][0], points[-1][1], size * 0.06)

    # The middle, and a quarter that is mirrored to all four corners.
    for sx in (0, 1):
        for sy in (0, 1):
            tendril(0.5 + (0.12 if sx else -0.12), 0.5 + (0.05 if sy else -0.05), 0.35 * (1 if sy else -1) if sx else math.pi - 0.35 * (1 if sy else -1), 0.17, (-1 if sy else 1) * (1 if sx else -1))
            tendril(0.5 + (0.03 if sx else -0.03), 0.5 + (0.17 if sy else -0.17), (math.pi / 2 - 0.5 if sy else -math.pi / 2 + 0.5) if sx else (math.pi / 2 + 0.5 if sy else -math.pi / 2 - 0.5), 0.15, (1 if sy else -1) * (1 if sx else -1))
            flower(0.155 + 0.69 * sx, 0.155 + 0.69 * sy, 0.075, 8, 0.2)
    flower(0.5, 0.5, 0.135, 10)
    raised = relief(mask.resize((SIDE, SIDE), Image.LANCZOS))
    u, v, _, _ = grid()
    edge = np.maximum(np.abs(u), np.abs(v))
    frame = smooth(0.90, 0.915, edge) + 0.5 * np.exp(-(((edge - 0.86) / 0.012) ** 2))
    along = np.where(np.abs(u) > np.abs(v), v, u)
    frame += 0.45 * np.exp(-(((edge - 0.95) / 0.022) ** 2)) * (0.5 + 0.5 * np.cos(along * math.pi * 24))
    height = np.maximum(raised, np.clip(frame, 0, 1.4) * 0.8)
    grain = cloud(first=2, seed=31)
    fine = np.asarray(Image.fromarray((cloud(256, 8, 5, 3) * 255).astype(np.uint8)).resize((SIDE, SIDE * 6)).crop((0, 0, SIDE, SIDE)), float) / 255
    colour = mix((38, 24, 16), (128, 82, 48), smooth(0.05, 0.9, height)) * (0.75 + 0.3 * grain + 0.25 * fine)[..., None]
    return save("carved", colour, blurred(height, 0.8) * 0.018, 1.0, 0.62 - 0.22 * height, 0.0)


def books():
    """Four shelves of old books, each 25 cm high."""
    dice = random.Random(77)
    colour = np.zeros((SIDE, SIDE, 3))
    height = np.zeros((SIDE, SIDE))
    colour[:] = (9, 7, 6)
    leathers = [(92, 26, 20), (70, 40, 24), (34, 48, 36), (28, 34, 54), (110, 74, 40), (54, 28, 24), (150, 126, 88), (66, 58, 48), (120, 38, 26), (40, 24, 18), (170, 148, 110), (22, 22, 24)]
    row = SIDE // 4
    noise = cloud(first=16, seed=41)
    for shelf in range(4):
        floor = (shelf + 1) * row - 6
        x = 0
        while x < SIDE - 6:
            wide = min(dice.randint(18, 50), SIDE - x)
            if SIDE - x - wide < 16:
                wide = SIDE - x
            tall = int(row * dice.uniform(0.66, 0.93))
            top = floor - tall
            t = (np.arange(wide) + 0.5) / wide * 2 - 1
            curve = np.sqrt(np.clip(1 - (t * 0.93) ** 2, 0, 1))
            base = np.array(dice.choice(leathers), float) * dice.uniform(0.7, 1.15)
            block = np.repeat((base * (0.45 + 0.6 * curve[:, None]))[None], tall, 0)
            gold = np.array((196, 156, 84), float) * dice.uniform(0.6, 1.0)
            for band in sorted(dice.sample([0.06, 0.10, 0.18, 0.30, 0.68, 0.80, 0.90, 0.94], dice.randint(2, 5))):
                k = int(band * tall)
                block[k : k + 3] = gold * (0.4 + 0.6 * curve[:, None])
            if dice.random() < 0.6 and wide > 24:
                k0, k1 = int(0.34 * tall), int(dice.uniform(0.46, 0.6) * tall)
                label = np.array(dice.choice([(40, 20, 16), (22, 26, 22), (190, 170, 130)]), float)
                block[k0:k1, 3 : wide - 3] = label * (0.5 + 0.5 * curve[3 : wide - 3, None])
                for k in range(k0 + 5, k1 - 5, 7):
                    inset = dice.randint(6, max(7, wide // 3))
                    block[k : k + 2, inset : wide - inset] = gold
            colour[top:floor, x : x + wide] = block
            height[top:floor, x : x + wide] = 0.012 + 0.008 * curve * dice.uniform(0.8, 1.2)
            x += wide
        colour[floor : (shelf + 1) * row] = (24, 16, 11)
        height[floor : (shelf + 1) * row] = 0.03
    colour *= (0.72 + 0.5 * noise)[..., None]
    return save("books", colour, blurred(height, 0.8), 1.0, 0.62, 0.0, np.where(height > 0.001, 1.0, 0.3))


def rugs():
    """Two carpets side by side, each as wide as half of the picture."""
    whole = np.zeros((SIDE, SIDE, 3))
    for which, (ground, second, line, light, seed) in enumerate(
        [((112, 20, 22), (22, 26, 52), (196, 150, 86), (222, 200, 160), 3), ((30, 40, 62), (122, 44, 26), (206, 176, 120), (226, 206, 170), 8)]
    ):
        dice = random.Random(seed)
        w, h = 512, 1024
        quarter = Image.new("RGB", (w // 2, h // 2), ground)
        pen = ImageDraw.Draw(quarter)
        cx, cy = w // 2, h // 2
        for _ in range(150):
            x, y, r = dice.randint(0, cx), dice.randint(0, cy), dice.randint(4, 13)
            tone = dice.choice([second, line, light, (60, 70, 46), (150, 70, 50)])
            kind = dice.random()
            if kind < 0.4:
                for k in range(6):
                    a = math.tau * k / 6 + 0.3
                    pen.ellipse([x + r * math.cos(a) - r * 0.45, y + r * math.sin(a) - r * 0.45, x + r * math.cos(a) + r * 0.45, y + r * math.sin(a) + r * 0.45], fill=tone)
                pen.ellipse([x - r * 0.4, y - r * 0.4, x + r * 0.4, y + r * 0.4], fill=line)
            elif kind < 0.7:
                pen.polygon([(x, y - r), (x + r * 0.6, y), (x, y + r), (x - r * 0.6, y)], fill=tone)
            else:
                pen.arc([x - 2 * r, y - 2 * r, x + 2 * r, y + 2 * r], dice.randint(0, 200), dice.randint(210, 360), fill=line, width=2)
        # The medallion in the middle, which is this quarter's lower right corner.
        for size, tone in ((0.92, second), (0.86, line), (0.83, second), (0.56, light), (0.52, ground), (0.28, line), (0.24, second), (0.10, light)):
            points = []
            for k in range(0, 61):
                a = math.pi + k / 60 * math.pi / 2
                wave = 1 + 0.07 * math.cos(16 * a)
                points.append((cx + size * cx * 0.80 * wave * math.cos(a), cy + size * cx * 1.25 * wave * math.sin(a)))
            pen.polygon(points + [(cx, cy)], fill=tone)
        # Borders.
        for inset, thick, tone in ((0, 12, second), (12, 3, line), (15, 34, ground), (49, 3, line), (52, 10, second), (62, 2, light)):
            pen.rectangle([inset, inset, w, inset + thick], fill=tone)
            pen.rectangle([inset, inset, inset + thick, h], fill=tone)
        for k in range(0, 60):
            for x, y in ((24 + k * 22, 32), (32, 24 + k * 22)):
                tone = light if k % 2 else line
                pen.polygon([(x, y - 9), (x + 8, y), (x, y + 9), (x - 8, y)], fill=tone)
                pen.ellipse([x - 3, y - 3, x + 3, y + 3], fill=second)
        left = np.concatenate([np.asarray(quarter), np.asarray(ImageOps.flip(quarter))], axis=0)
        rug = np.concatenate([left, left[:, ::-1]], axis=1).astype(float)
        whole[:, which * 512 : (which + 1) * 512] = rug
    weave = 0.5 + 0.25 * np.sin(np.arange(SIDE) * math.pi / 2)[None, :] + 0.25 * np.sin(np.arange(SIDE) * math.pi / 2)[:, None]
    worn = cloud(first=4, seed=51)
    whole = mix(whole, whole.mean(axis=2, keepdims=True) * 1.05, smooth(0.62, 0.95, worn) * 0.5) * (0.62 + 0.22 * weave + 0.3 * (worn - 0.3))[..., None]
    return save("rugs", whole, blurred(weave, 0.7) * 0.0012, 1.6, 0.92, 0.0, np.ones((SIDE, SIDE)))


# Pictures.


def palm(ad, x, y, size, colour, lean=0.1):
    """A palm in one colour, with its foot at a place."""
    top = (x + lean * size, y - size)
    ad.line([(x, y), (x + 0.3 * lean * size, y - 0.5 * size), top], colour, size * 0.045)
    for k in range(9):
        a = -math.pi / 2 + (k - 4) * 0.52
        spine = [(top[0] + size * 0.52 * t * math.cos(a), top[1] + size * 0.52 * (t * math.sin(a) + 0.85 * t * t)) for t in [s / 10 for s in range(11)]]
        ad.line(spine, colour, size * 0.018)
        for index in range(2, 11):
            hx, hy = spine[index]
            long = size * 0.15 * math.sin(math.pi * min(1.0, index / 11 + 0.1))
            for side in (-1, 1):
                b = a + 0.5 + side * 0.9
                ad.shape([(hx, hy), (hx + long * math.cos(b), hy + long * math.sin(b)), (hx + long * 0.3 * math.cos(b + 0.4), hy + long * 0.3 * math.sin(b + 0.4))], colour)


def dancer(ad, x, y, s, colour, who=0, k=0, way=1):
    """One of the two who dance in the film (0 or 1), as a shadow in one colour, `s` high
    with the feet at a place, in one of its 24 pictures."""
    import film

    moves, swings = film.danced()
    joints = moves[who, k] - (moves[who, k, 0, 0], 0, 0)
    tone = dict.fromkeys(("legs", "shoes", "body", "skin", "band"), colour)
    shadow = film.Shadow(ad.pen(), s * ad.unit / (1.72 if who else 1.90), x * ad.unit, y * ad.unit, way)
    film.person(shadow, joints, who == 1, swings[who][k], tone)


def poster(which):
    """One film poster out of eight, two thirds as wide as it is high."""
    ad = Ad(256, 384, (20, 16, 20), which + 1)
    if which == 0:
        ad.fade((14, 32, 54), (196, 74, 34), 0, 150)
        ad.ball(62, 48, 22, (250, 214, 132))
        for x, size, lean in ((14, 84, 0.12), (88, 74, -0.18), (74, 48, 0.1)):
            palm(ad, x, 128, size, (10, 14, 18), lean)
        ad.box(0, 122, 100, 150, (10, 14, 18))
        dancer(ad, 38, 127, 56, (10, 14, 18), 0, 5)
        dancer(ad, 61, 127, 52, (10, 14, 18), 1, 5)
        ad.text(50, 134, "NOITE DE SELVA", "abril", (250, 214, 132), wide=88)
        ad.text(50, 144, "UM FILME DE R. ANDRADA", "medium", (226, 180, 120), wide=62)
    elif which == 1:
        ad.fade((226, 206, 160), (206, 160, 96), 0, 150)
        ad.rays(50, 62, 18, (190, 60, 36), 0.75)
        ad.shape([(38, 118), (62, 118), (94, 150), (6, 150)], (40, 34, 34))
        ad.ball(50, 74, 30, (28, 24, 26))
        ad.box(28, 60, 72, 118, (28, 24, 26), 4)
        ad.ball(50, 66, 11, (252, 230, 160), (190, 60, 36), 2)
        ad.box(20, 104, 80, 112, (190, 60, 36))
        for x in (32, 68):
            ad.ball(x, 96, 5, (252, 230, 160))
        ad.text(50, 14, "O TREM DA", "anton", (28, 24, 26), wide=52)
        ad.text(50, 31, "MEIA-NOITE", "anton", (150, 30, 24), wide=88)
        ad.text(50, 143, "ESTAÇÃO SELVA FILMES", "medium", BONE, wide=54)
    elif which == 2:
        ad.fade((22, 60, 66), (12, 26, 36), 0, 150)
        ad.glow(50, 58, 60, (90, 190, 170), 0.6)
        for k in range(9):
            y = 92 + k * 7
            ad.line([(x, y + 2.2 * math.sin(x * 0.18 + k)) for x in range(0, 101, 2)], (120, 206, 190) if k % 2 else (30, 96, 104), 1.6)
        ad.ball(50, 62, 13, (214, 160, 110))
        ad.shape([(35, 104), (40, 76), (60, 76), (65, 104)], (190, 140, 60))
        ad.shape([(30, 56), (35, 34), (42, 46), (50, 26), (58, 46), (65, 34), (70, 56)], (232, 190, 80))
        ad.leaves([(-4, 60, -30), (104, 60, 210), (-4, 110, -20), (104, 110, 200)], (8, 40, 40), 44)
        ad.text(50, 15, "RATU LAUT", "rye", (240, 206, 110), wide=84)
        ad.text(50, 142, "Sebuah film dari Pantai Selatan", "italic", (200, 226, 214), wide=70)
    elif which == 3:
        ad.fade((240, 120, 40), (180, 28, 70), 0, 150)
        ad.dots((250, 200, 60), 150, 40, 5, 0.1, 0.8, 0.8)
        dancer(ad, 21, 120, 66, (24, 20, 60), 0, 11)
        dancer(ad, 80, 120, 66, (24, 20, 60), 0, 5, -1)
        dancer(ad, 50, 127, 74, (250, 236, 200), 1, 8)
        ad.text(50, 13, "CARNAVAL", "shrikhand", (250, 236, 200), wide=88)
        ad.text(50, 31, "ELÉTRICO", "shrikhand", (24, 20, 60), wide=70)
        ad.box(0, 134, 100, 150, (24, 20, 60))
        ad.text(50, 142, "MUSICA  *  AMOR  *  CONFUSAO", "bebas", (250, 200, 60), wide=80)
    elif which == 4:
        ad.fade((18, 16, 22), (40, 26, 20), 0, 150)
        ad.glow(50, 74, 60, (220, 120, 30), 0.7)
        # The face of a tiger, from stripes alone.
        for side in (-1, 1):
            def p(a, b):
                return (50 + side * a, 72 + b)
            ad.shape([p(6, -4), p(26, -14), p(18, 0)], (250, 190, 60))
            ad.ball(*p(17, -7), 2.6, (16, 12, 12))
            for a, b, c in ((8, -30, 26), (16, -26, 34), (28, -12, 42), (30, 2, 44), (26, 16, 40), (18, 28, 32)):
                ad.shape([p(a, b), p(c, b - 7), p(c - 2, b - 2)], (232, 112, 26))
            ad.shape([p(20, -40), p(38, -54), p(38, -30)], (232, 112, 26))
            for k in range(3):
                ad.line([p(8, 20 + 3 * k), p(34, 16 + 7 * k)], (236, 220, 190), 0.5)
        ad.shape([(42, 86), (58, 86), (50, 95)], (232, 112, 26))
        ad.line([(50, 95), (50, 101), (40, 106)], (232, 112, 26), 1.4)
        ad.line([(50, 101), (60, 106)], (232, 112, 26), 1.4)
        ad.text(50, 14, "HARIMAU", "slab", (232, 112, 26), wide=86)
        ad.text(50, 134, "MALAM", "slab", (236, 220, 190), wide=70)
        ad.text(50, 145, "Tayang hanya tengah malam", "medium", (170, 140, 110), wide=54)
    elif which == 5:
        ad.fade((96, 170, 160), (236, 214, 160), 0, 150)
        ad.leaves([(0, 150, -70), (100, 150, 250), (0, 100, -20), (100, 96, 200), (30, 152, -95), (72, 152, 272)], (24, 78, 58), 60)
        ad.ball(46, 66, 22, (22, 22, 26))
        ad.shape([(28, 72), (30, 118), (46, 134), (62, 118), (66, 66)], (22, 22, 26))
        ad.ball(52, 72, 13, (246, 240, 220))
        ad.ball(50, 60, 4.2, (60, 130, 190))
        ad.ball(50, 60, 2.0, (16, 14, 14))
        ad.shape([(60, 50), (92, 54), (98, 78), (86, 76), (62, 74)], (240, 150, 30))
        ad.shape([(90, 54), (98, 78), (91, 76), (86, 60)], (24, 20, 20))
        ad.text(50, 12, "O ÚLTIMO", "lobster", (150, 40, 30), wide=52)
        ad.text(50, 28, "TUCANO", "slab", (22, 40, 40), wide=84)
    elif which == 6:
        ad.fade((236, 226, 200), (222, 200, 160), 0, 150)
        ad.ball(50, 64, 34, (190, 40, 34))
        ad.ball(50, 64, 27, (28, 24, 24))
        for r in (24, 20, 16, 12):
            ad.ball(50, 64, r, None, (62, 56, 54), 0.5)
        ad.ball(50, 64, 9, (232, 160, 40))
        ad.ball(50, 64, 1.4, (236, 226, 200))
        ad.line([(92, 30), (84, 40), (64, 58)], (60, 50, 44), 2.4)
        ad.text(50, 14, "SAMBA PARA", "righteous", (28, 24, 24), wide=80)
        ad.text(50, 112, "A LUA", "righteous", (190, 40, 34), wide=74)
        ad.text(50, 138, "ORQUESTRA DO PORTO", "bebas", (28, 24, 24), wide=60)
    else:
        ad.fade((34, 22, 60), (214, 70, 90), 0, 150)
        ad.ball(50, 84, 30, (252, 170, 90))
        for k in range(8):
            ad.box(0, 88 + 4 * k, 100, 88 + 4 * k + 0.6 + 0.35 * k, (90, 34, 80))
        ad.box(0, 114, 100, 150, (22, 14, 38))
        for x, size in ((10, 60), (26, 44), (90, 66)):
            palm(ad, x, 118, size, (22, 14, 38), 0.1 if x < 50 else -0.12)
        ad.text(50, 16, "MALAM", "righteous", (252, 214, 150), wide=80)
        ad.text(50, 34, "DI KUTARA", "righteous", (120, 220, 230), wide=74)
        ad.text(50, 138, "Rahasia di balik ombak", "kaushan", (252, 214, 150), wide=66)
    ad.box(0, 0, 100, 1.2, (230, 220, 200))
    ad.box(0, 148.8, 100, 150, (230, 220, 200))
    ad.box(0, 0, 1.2, 150, (230, 220, 200))
    ad.box(98.8, 0, 100, 150, (230, 220, 200))
    ad.grain(7)
    return ad.done()


def cover(which):
    """The sleeve of a record, or a small painting."""
    ad = Ad(256, 256, (30, 26, 26), which + 40)
    if which == 0:
        ad.fade((230, 180, 70), (206, 90, 40))
        ad.ball(50, 50, 30, (120, 24, 30))
        ad.ball(50, 50, 20, (230, 180, 70))
        ad.ball(50, 50, 10, (24, 40, 50))
        ad.text(50, 90, "BOSSA DO RIO VERDE", "bebas", (40, 20, 20), wide=84)
    elif which == 1:
        ad.fade((20, 70, 74), (12, 30, 40))
        ad.leaves([(0, 100, -50), (100, 100, 230), (50, 104, -90), (0, 40, 0), (100, 40, 180)], (70, 150, 110), 56)
        ad.text(50, 20, "GAMELAN", "slab", (240, 214, 150), wide=80)
        ad.text(50, 36, "ELEKTRIK", "slab", (232, 120, 60), wide=70)
    elif which == 2:
        ad.fade((214, 196, 160), (160, 120, 80))
        ad.box(0, 62, 100, 100, (70, 84, 60))
        ad.shape([(20, 62), (44, 26), (70, 62)], (104, 96, 92))
        ad.shape([(48, 62), (72, 36), (96, 62)], (130, 118, 108))
        ad.box(0, 74, 100, 80, (120, 150, 150))
        for x in (16, 84):
            palm(ad, x, 92, 44, (40, 46, 32), 0.1 if x < 50 else -0.1)
    else:
        ad.fade((36, 24, 22), (70, 40, 28))
        for k, tone in enumerate(((190, 60, 50), (226, 170, 90), (120, 40, 60), (210, 120, 100), (170, 80, 40))):
            a = k * 1.3
            x, y = 50 + 17 * math.cos(a), 40 + 13 * math.sin(a)
            for j in range(7):
                b = math.tau * j / 7
                ad.ball(x + 8 * math.cos(b), y + 8 * math.sin(b), 6, tone)
            ad.ball(x, y, 4, (250, 220, 150))
        ad.shape([(36, 60), (64, 60), (58, 92), (42, 92)], (60, 90, 110))
        ad.box(34, 57, 66, 62, (80, 116, 138), 2)
    ad.grain(9)
    return ad.done()


def posters():
    """Eight posters in two rows, and four pictures below them."""
    whole = Image.new("RGB", (SIDE, SIDE), (20, 18, 18))
    for which in range(8):
        whole.paste(poster(which), (which % 4 * 256, which // 4 * 384))
    for which in range(4):
        whole.paste(cover(which), (which * 256, 768))
    worn = cloud(first=5, seed=61)
    aged = np.asarray(whole, float) * (0.74 + 0.36 * worn)[..., None]
    return save("posters", mix(aged, aged.mean(axis=2, keepdims=True) * (1.08, 1.0, 0.84), 0.22))


def signs():
    """Boards, blackboards, a clock face and what a mixing desk looks like from above."""
    whole = Image.new("RGB", (SIDE, SIDE), (20, 18, 18))

    def planks(ad, base, seed):
        dice = random.Random(seed)
        rows = max(2, round(ad.tall / 9))
        for k in range(rows):
            tone = dice.uniform(0.75, 1.1)
            ad.box(0, k * ad.tall / rows, 100, (k + 1) * ad.tall / rows - 0.3, tuple(int(min(255, it * tone)) for it in base))

    # 0..256: the name over the gate, painted on dark old boards so that one can read it
    # from across the street.
    ad = Ad(1024, 256, (30, 24, 20), 1)
    planks(ad, (80, 61, 45), 4)
    ad.text(50.4, 13.0, "LA SELVA", "ops", (22, 15, 12), wide=78)
    ad.text(50, 12.6, "LA SELVA", "ops", (252, 234, 188), wide=78)
    ad.grain(14)
    whole.paste(ad.done(), (0, 0))
    # 256..416: the gable of the station.
    ad = Ad(1024, 160, (222, 210, 184), 2)
    ad.box(1, 1, 99, 14.6, None, 0.5, (52, 44, 40), 0.5)
    ad.text(50, 7.9, "ESTAÇÃO SELVA", "ops", (44, 36, 34), wide=80)
    ad.grain(12)
    whole.paste(ad.done(), (0, 256))
    # 416..672: two blackboards, the clock and a warning.
    for k, (title, lines) in enumerate(
        (
            ("COCKTAILS", ("Caipirinha da Selva  95", "Arak Attack  80", "Rosella Sour  90", "Kelapa Colada  95", "Manggis Mule  85", "Es Teh Rum  75")),
            ("MALAM INI", ("22.00  Orquestra do Porto", "23.30  DJ Kunang-Kunang", "01.00  Mama Laranja", "02.30  DJ Kecapi", "masuk gratis", "dansa wajib")),
        )
    ):
        ad = Ad(256, 256, (26, 28, 27), 5 + k)
        ad.box(0, 0, 100, 100, None, 0, (96, 66, 40), 5)
        ad.text(50, 17, title, "marker", (240, 214, 130), wide=72)
        ad.line([(14, 27), (86, 27)], (220, 216, 200), 0.8)
        for j, line in enumerate(lines):
            ad.text(50, 37 + j * 10.4, line, "hand", (226, 224, 212) if j % 2 else (226, 170, 150), high=9, most=80)
        ad.grain(12)
        whole.paste(ad.done(), (k * 256, 416))
    ad = Ad(256, 256, (12, 12, 12), 9)
    ad.ball(50, 50, 49, (232, 222, 196), (30, 26, 24), 3)
    for k in range(60):
        a = math.tau * k / 60
        long = 5 if k % 5 == 0 else 2
        ad.line([(50 + 43 * math.sin(a), 50 - 43 * math.cos(a)), (50 + (43 - long) * math.sin(a), 50 - (43 - long) * math.cos(a))], (30, 26, 24), 1.6 if k % 5 == 0 else 0.7)
    for k, word in enumerate(("XII", "I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI")):
        a = math.tau * k / 12
        ad.text(50 + 31 * math.sin(a), 50 - 31 * math.cos(a), word, "serif", (30, 26, 24), high=9)
    # A quarter to midnight.
    ad.line([(50, 50), (50 - 1.5, 28)], (24, 20, 20), 3.0)
    ad.line([(54, 50), (14, 50)], (24, 20, 20), 1.9)
    ad.ball(50, 50, 3, (120, 40, 30))
    whole.paste(ad.done(), (512, 416))
    ad = Ad(256, 256, (30, 60, 52), 11)
    ad.box(3, 3, 97, 97, None, 4, (226, 206, 160), 1.6)
    ad.text(50, 24, "PINTU", "slab", (240, 224, 186), wide=62)
    ad.text(50, 43, "AJAIB", "slab", (232, 130, 60), wide=62)
    ad.text(50, 66, "dorong saja", "kaushan", (240, 224, 186), wide=60)
    ad.arrow(30, 83, 40, (232, 130, 60), 3)
    ad.grain(10)
    whole.paste(ad.done(), (768, 416))
    # 672..800: small boards.
    for k, (words, font, back, ink) in enumerate(
        (("BAR", "slab", (120, 28, 24), (244, 222, 170)), ("CINEMA", "righteous", (22, 24, 40), (250, 200, 90)), ("TOILET", "bebas", (228, 216, 188), (30, 40, 44)), ("ATAP  ↑".split()[0], "rye", (44, 70, 60), (240, 222, 180)))
    ):
        ad = Ad(256, 128, back, 20 + k)
        ad.box(2, 2, 98, 48, None, 3, ink, 1.4)
        ad.text(50, 25, words, font, ink, wide=70 if len(words) > 3 else 52)
        ad.grain(12)
        whole.paste(ad.done(), (k * 256, 672))
    # 800..1024: the desk of the DJ, two record players with a mixer between them.
    ad = Ad(1024, 224, (22, 22, 24), 30)
    for x in (18, 82):
        ad.box(x - 17, 1, x + 17, 20.8, (46, 47, 50), 1)
        ad.ball(x - 3, 11, 9.2, (14, 14, 15), (120, 122, 126), 0.5)
        for r in (8, 7, 6, 5, 4):
            ad.ball(x - 3, 11, r, None, (30, 30, 32), 0.15)
        ad.ball(x - 3, 11, 2.8, (206, 84, 40) if x < 50 else (60, 130, 160))
        ad.ball(x - 3, 11, 0.3, (220, 220, 220))
        ad.line([(x + 13, 3.6), (x + 12, 13), (x + 4.5, 14.6)], (190, 192, 196), 0.6)
        ad.ball(x + 13, 3.6, 1.7, (150, 152, 156))
        ad.box(x + 12.6, 13.5, x + 15.4, 19.5, (24, 24, 26), 0.3)
        ad.box(x + 13.2, 16.0, x + 14.8, 16.8, (220, 220, 224))
    ad.box(37, 1, 63, 20.8, (30, 31, 34), 0.8)
    for column in range(4):
        x = 40.6 + column * 5.0
        for row in range(4):
            ad.ball(x, 3.4 + row * 2.6, 0.95, (12, 12, 13), (150, 150, 156), 0.18)
            ad.line([(x, 3.4 + row * 2.6), (x + 0.5, 2.8 + row * 2.6)], (240, 240, 240), 0.18)
        ad.box(x - 0.25, 13.8, x + 0.25, 18.6, (8, 8, 8))
        ad.box(x - 1.0, 14.6 + column % 3, x + 1.0, 15.4 + column % 3, (200, 200, 206), 0.2)
        for led in range(8):
            tone = (60, 230, 90) if led > 2 else (250, 190, 40) if led > 0 else (250, 50, 40)
            ad.box(x + 1.6, 13.6 + led * 0.62, x + 2.2, 14.0 + led * 0.62, tone)
    ad.box(45, 19.2, 55, 19.7, (8, 8, 8))
    ad.box(48.2, 18.6, 49.8, 20.3, (210, 210, 216), 0.2)
    whole.paste(ad.done(), (0, 800))
    return save("signs", whole)


def labels():
    """Sixteen labels for bottles."""
    whole = Image.new("RGB", (SIDE, SIDE), BONE)
    names = (
        ("RIO VERDE", "cachaça", "lobster", (24, 84, 60), (240, 226, 190)), ("ONÇA NEGRA", "rum da selva", "ops", (24, 20, 20), (232, 170, 60)),
        ("ARAK DEWI", "arak Nirwana", "rye", (236, 220, 186), (130, 30, 26)), ("MANGGIS", "jungle gin", "abril", (84, 26, 70), (240, 214, 224)),
        ("PETIR", "vodka", "anton", (232, 238, 242), (26, 60, 120)), ("LUNA TIJERA", "tequila", "rye", (240, 190, 60), (40, 24, 20)),
        ("MADU HITAM", "liqueur", "serif", (52, 30, 18), (240, 190, 80)), ("VELHO PORTO", "tinto 1974", "didone", (240, 230, 206), (80, 20, 28)),
        ("KUNANG", "absinth", "righteous", (30, 60, 34), (196, 230, 90)), ("NAGA TUA", "whisky", "slab", (228, 206, 160), (60, 34, 20)),
        ("CORAL", "bitter rosso", "shrikhand", (206, 40, 36), (250, 236, 214)), ("SENJA", "vermut", "kaushan", (240, 140, 80), (60, 24, 40)),
        ("ILHA PERDIDA", "rum branco", "bebas", (240, 244, 240), (20, 110, 120)), ("MATA HARI PAGI", "bir pilsener", "bebas", (250, 206, 60), (150, 30, 24)),
        ("PULAU KOPI", "liqueur de café", "slab", (40, 28, 24), (226, 200, 160)), ("BRUMA", "gin de altitude", "italic", (206, 220, 222), (34, 56, 70)),
    )
    for k, (name, kind, font, back, ink) in enumerate(names):
        ad = Ad(256, 256, back, k)
        ad.box(4, 4, 96, 96, None, 2, ink, 1.4)
        ad.box(7.5, 7.5, 92.5, 92.5, None, 1, ink, 0.5)
        mark = k % 4
        if mark == 0:
            ad.leaves([(50, 44, -90), (50, 44, -135), (50, 44, -45)], ink, 26)
        elif mark == 1:
            ad.burst(50, 28, 13, ink, 12, 0.4, shadow=False)
            ad.ball(50, 28, 5, back)
        elif mark == 2:
            ad.ball(50, 28, 12, ink)
            ad.ball(55, 25, 10, back)
        else:
            ad.shape([(50, 14), (62, 40), (38, 40)], ink)
            ad.box(36, 41, 64, 43, ink)
        ad.text(50, 58, name, font, ink, wide=74)
        ad.text(50, 76, kind, "medium", ink, high=8, most=64)
        ad.text(50, 87, "70 cl  ·  40 %", "medium", ink, high=5)
        ad.grain(5)
        whole.paste(ad.done(), (k % 4 * 256, k // 4 * 256))
    return save("labels", whole)


def umbrella():
    """Four paper umbrellas seen from below, each in its own quarter."""
    whole = np.zeros((SIDE, SIDE, 3))
    height = np.zeros((SIDE, SIDE))
    side = SIDE // 2
    for which, (paper, band, flower) in enumerate((((178, 20, 18), (120, 8, 10), (244, 196, 110)), ((206, 44, 20), (150, 14, 12), (250, 220, 160)), ((220, 130, 34), (170, 60, 16), (250, 236, 190)), ((150, 12, 34), (30, 20, 40), (240, 170, 60)))):
        dice = random.Random(which)
        big = Image.new("RGB", (side * 2, side * 2), paper)
        pen = ImageDraw.Draw(big)
        c = side
        for r0, r1, tone in ((0.995, 0.93, band), (0.90, 0.885, flower), (0.52, 0.50, flower), (0.49, 0.36, band), (0.35, 0.34, flower), (0.12, 0.0, band)):
            pen.ellipse([c - r0 * c, c - r0 * c, c + r0 * c, c + r0 * c], fill=tone)
            pen.ellipse([c - r1 * c, c - r1 * c, c + r1 * c, c + r1 * c], fill=paper)
        petals = 10
        for k in range(petals):
            a = math.tau * k / petals
            x, y, s = c + 0.70 * c * math.cos(a), c + 0.70 * c * math.sin(a), 0.085 * c
            tone = flower if k % 2 else tuple(min(255, int(it * 1.1 + 30)) for it in flower)
            for j in range(5):
                b = a + math.tau * j / 5
                pen.ellipse([x + s * math.cos(b) - 0.75 * s, y + s * math.sin(b) - 0.75 * s, x + s * math.cos(b) + 0.75 * s, y + s * math.sin(b) + 0.75 * s], fill=tone)
            pen.ellipse([x - 0.4 * s, y - 0.4 * s, x + 0.4 * s, y + 0.4 * s], fill=band)
            for turn in (-0.17, 0.17):
                b = a + turn
                pen.line([(x, y), (c + 0.62 * c * math.cos(b), c + 0.62 * c * math.sin(b))], fill=(60, 80, 40), width=int(0.012 * c))
        picture = np.asarray(big.resize((side, side), Image.LANCZOS), float)
        u, v, _, _ = grid(side)
        r, a = np.hypot(u, v), np.arctan2(v, u)
        ribs = np.abs(((a / math.tau * 28) % 1) - 0.5) * 2 / 28 * math.tau * r / 2
        rib = smooth(0.016, 0.009, ribs)
        fold = np.abs(((a / math.tau * 28) % 1) - 0.5) * 2
        picture = picture * (0.80 + 0.24 * fold)[..., None]
        picture = mix(picture, (62, 40, 22), rib * 0.9)
        y0, x0 = which // 2 * side, which % 2 * side
        whole[y0 : y0 + side, x0 : x0 + side] = picture
        height[y0 : y0 + side, x0 : x0 + side] = -0.01 * fold * r + 0.004 * rib
        dice.random()
    whole *= (0.86 + 0.24 * cloud(first=8, seed=71))[..., None]
    return save("umbrella", whole, height, 2.0, 0.75, 0.0, np.ones((SIDE, SIDE)))


def murals():
    """Stencils on walls: four pictures with nothing around them."""
    big = SIDE * 2
    half = big // 2
    whole = Image.new("RGBA", (big, big), (0, 0, 0, 0))

    def sheet(tone, draw):
        """One colour of a stencil, sprayed unevenly."""
        ad = Ad(half // 2, half // 2, (0, 0, 0))
        draw(ad)
        mask = np.asarray(ad.image.convert("L"), float) / 255
        spray = cloud(half, 6, 7, seed=int(sum(tone)))
        solid = mask * smooth(0.14, 0.34, spray + 0.25 * mask)
        layer = np.zeros((half, half, 4), dtype=np.uint8)
        layer[..., :3] = tone
        layer[..., 3] = (solid * 255).astype(np.uint8)
        return Image.fromarray(layer)

    on = (255, 255, 255)

    def eye_rays(ad):
        ad.rays(50, 50, 20, on, 1.0)
        ad.ball(50, 50, 34, (0, 0, 0))
        mask, pen = ad.layer()
        yy, xx = np.mgrid[0 : ad.h, 0 : ad.w]
        far = np.hypot(xx - ad.w / 2, yy - ad.h / 2) / ad.w
        cut = Image.fromarray(((far > 0.47) * 255).astype(np.uint8))
        ad.lay((0, 0, 0), cut)

    def eye_lines(ad):
        for side in (-1, 1):
            ad.line([(50 + 27 * math.cos(math.pi * t / 20), 50 + side * 15 * math.sin(math.pi * t / 20)) for t in range(21)], on, 2.4)
        ad.ball(50, 50, 12, on)
        ad.ball(50, 50, 6.5, (0, 0, 0))
        ad.ball(54, 46, 3, on)
        for k in range(9):
            a = math.pi * (k + 1) / 10
            ad.line([(50 + 23 * math.cos(a), 50 - 16 * math.sin(a)), (50 + 28 * math.cos(a), 50 - 24 * math.sin(a))], on, 1.6)

    def hand(ad):
        ad.box(32, 48, 68, 88, on, 9)
        for x, top, wide in ((33, 26, 7.6), (42.2, 16, 7.8), (51.4, 13, 7.8), (60.6, 21, 7.4)):
            ad.box(x, top, x + wide, 60, on, 3.8)
        ad.line([(67, 74), (78, 60), (83, 48)], on, 8.4)
        ad.ball(83, 48, 4.2, on)
        ad.ball(50, 66, 10, (0, 0, 0))
        ad.ball(50, 66, 6, on)
        ad.ball(50, 66, 2.6, (0, 0, 0))

    def hand_leaves(ad):
        ad.leaves([(22, 92, -115), (78, 92, -65), (12, 70, -100), (88, 70, -80)], on, 50)

    def words_big(ad):
        ad.text(50, 28, "VIVA A", "marker", on, wide=62, turn=6)
        ad.text(50, 58, "NOITE", "marker", on, wide=92, turn=6)

    def words_small(ad):
        ad.line([(8, 84), (40, 78), (92, 72)], on, 2.6)
        ad.star(84, 18, 9, on)
        ad.star(14, 40, 5, on)
        ad.text(52, 90, "jangan lupa pulang", "hand", on, wide=66, turn=4)

    def bird_dark(ad):
        ad.ball(40, 36, 15, on)
        ad.shape([(26, 40), (22, 66), (34, 84), (50, 78), (56, 50), (54, 34)], on)
        ad.shape([(30, 80), (22, 99), (34, 99), (44, 80)], on)
        ad.line([(8, 88), (92, 80)], on, 3.4)
        ad.ball(45, 38, 8.6, (0, 0, 0))

    def bird_bright(ad):
        ad.shape([(53, 25), (80, 27), (92, 42), (90, 50), (78, 45), (54, 44)], on)
        ad.ball(43, 33, 2.2, on)
        ad.leaves([(86, 82, -60), (12, 88, -120), (66, 82, 60), (34, 86, 120)], on, 26)

    sheets = (
        (0, 0, ((214, 160, 40), eye_rays), ((20, 18, 20), eye_lines)),
        (1, 0, ((30, 92, 70), hand_leaves), ((206, 52, 40), hand)),
        (0, 1, ((236, 230, 214), words_big), ((226, 96, 40), words_small)),
        (1, 1, ((22, 20, 24), bird_dark), ((236, 140, 30), bird_bright)),
    )
    for x, y, *layers in sheets:
        for tone, draw in layers:
            whole.alpha_composite(sheet(tone, draw), (x * half, y * half))
    small = whole.resize((SIDE, SIDE), Image.LANCZOS)
    # Colour also where there is none, so that edges do not turn dark.
    pixels = np.asarray(small).copy()
    solid = pixels[..., 3:] / 255.0
    spread, weight = pixels[..., :3] * solid, solid[..., 0]
    for by in (3, 12, 40):
        soft = np.stack([blurred(spread[..., k], by) for k in range(3)], axis=2) / np.maximum(blurred(weight, by), 1e-4)[..., None]
        weak = (pixels[..., 3] < 40) & (blurred(weight, by) > 0.004)
        pixels[weak, :3] = np.clip(soft[weak], 0, 255)
    return save("murals", Image.fromarray(pixels, "RGBA"))


def screens():
    """How the film in the cinema begins: four numbers in a ring that a hand wipes. The film
    itself comes from film.py."""
    whole = Image.new("RGB", (SIDE, SIDE), (0, 0, 0))
    half = SIDE // 2
    for k in range(4):
        ad = Ad(half, half, (14, 14, 16), k)
        ad.fade((196, 186, 160), (170, 158, 130))
        a = math.tau * 0.36
        points = [(50, 50)] + [(50 + 90 * math.sin(a * t / 20), 50 - 90 * math.cos(a * t / 20)) for t in range(21)]
        ad.shape(points, (130, 120, 98))
        ad.ball(50, 50, 40, None, (30, 28, 26), 1.4)
        ad.ball(50, 50, 34, None, (30, 28, 26), 1.0)
        ad.line([(0, 50), (100, 50)], (30, 28, 26), 0.8)
        ad.line([(50, 0), (50, 100)], (30, 28, 26), 0.8)
        ad.text(50, 50, str(5 - k), "black", (24, 22, 20), high=52)
        whole.paste(ad.done().resize((half, half), Image.LANCZOS), (k % 2 * half, k // 2 * half))
    return save("screens", whole)


def main():
    everything = [tin, star_tiles, octagons, peeling, gilt, lattice, leaves, carved, books, rugs, posters, signs, labels, umbrella, murals, screens]
    asked = [it for it in everything if it.__name__ in sys.argv[1:]] or everything
    with ProcessPoolExecutor(4) as pool:
        for name in pool.map(run, [it.__name__ for it in asked]):
            print(name)


def run(name):
    return globals()[name]()


if __name__ == "__main__":
    main()
