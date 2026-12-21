#!/usr/bin/env python3
"""Draws what the inside of fruit looks like, and the milk on a coffee, for
render.py. They are pictures of a round slice, 512 pixels a side."""

import math
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

TO = Path(__file__).resolve().parent.parent.parent / "assets" / "downloads" / "products" / "made"
SIDE = 512
RNG = np.random.default_rng(4)
Y, X = np.mgrid[0:SIDE, 0:SIDE]
U, V = (X + 0.5) / SIDE * 2 - 1, (Y + 0.5) / SIDE * 2 - 1
R, A = np.hypot(U, V), np.arctan2(V, U)


def smooth(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def noise(size, seed=0):
    rng = np.random.default_rng(seed)
    small = (rng.random((max(2, SIDE // size), max(2, SIDE // size))) * 255).astype(np.uint8)
    return np.asarray(Image.fromarray(small).resize((SIDE, SIDE), Image.BICUBIC), float) / 255


def polar_noise(count, rings, seed=0):
    """Streaks that run from the middle outwards."""
    rng = np.random.default_rng(seed)
    table = rng.random((rings, count))
    a = (A / math.tau % 1) * count
    r = np.clip(R, 0, 0.999) * (rings - 1)
    a0, r0 = a.astype(int) % count, r.astype(int)
    fa, fr = a - a.astype(int), r - r0
    a1, r1 = (a0 + 1) % count, np.minimum(r0 + 1, rings - 1)
    top = table[r0, a0] * (1 - fa) + table[r0, a1] * fa
    low = table[r1, a0] * (1 - fa) + table[r1, a1] * fa
    return top * (1 - fr) + low * fr


def mix(a, b, t):
    return np.asarray(a, float) * (1 - t[..., None]) + np.asarray(b, float) * t[..., None]


def save(name, rgb):
    TO.mkdir(parents=True, exist_ok=True)
    Image.fromarray(np.clip(rgb * 255, 0, 255).astype(np.uint8)).save(TO / f"{name}.png")


def solid(colour):
    return np.ones((SIDE, SIDE, 3)) * np.asarray(colour, float)


def citrus(name, pulp, light, rind, segments=10):
    streaks = polar_noise(220, 14, 1) * 0.6 + polar_noise(90, 8, 2) * 0.4
    flesh = mix(pulp, light, streaks)
    turn = (A / math.tau * segments + 0.13) % 1
    gap = np.minimum(turn, 1 - turn) * math.tau / segments * np.maximum(R, 0.05)
    skin = 1 - smooth(0.012, 0.028, gap)
    skin = np.maximum(skin, 1 - smooth(0.05, 0.09, R))
    skin = np.maximum(skin, smooth(0.80, 0.84, R + 0.015 * np.cos(A * segments)))
    image = mix(flesh, (0.96, 0.95, 0.84), skin)
    image = mix(image, rind, smooth(0.925, 0.955, R))
    save(name, image)


def kiwi():
    streaks = polar_noise(160, 10, 3)
    image = mix((0.36, 0.56, 0.08), (0.62, 0.78, 0.22), streaks * smooth(0.2, 0.9, R))
    image = mix(image, (0.90, 0.93, 0.70), 1 - smooth(0.16, 0.30, R + 0.05 * polar_noise(40, 4, 5)))
    for index in range(46):
        a = math.tau * index / 46 + RNG.uniform(-0.04, 0.04)
        r = RNG.uniform(0.33, 0.50)
        du, dv = U - math.cos(a) * r, V - math.sin(a) * r
        along, across = du * math.cos(a) + dv * math.sin(a), -du * math.sin(a) + dv * math.cos(a)
        seed = 1 - smooth(0.7, 1.0, np.hypot(along / 0.038, across / 0.016))
        image = mix(image, (0.05, 0.04, 0.03), seed)
    save("kiwi", mix(image, (0.36, 0.25, 0.12), smooth(0.955, 0.975, R)))


def cucumber():
    image = mix((0.80, 0.90, 0.62), (0.70, 0.84, 0.48), polar_noise(90, 9, 6))
    lobe = np.cos(A * 3)
    image = mix(image, (0.86, 0.93, 0.72), smooth(0.2, 0.6, lobe) * (1 - smooth(0.45, 0.62, R)))
    for index in range(40):
        a = math.tau * (index % 3) / 3 + RNG.normal(0, 0.32)
        r = RNG.uniform(0.18, 0.55)
        du, dv = U - math.cos(a) * r, V - math.sin(a) * r
        along, across = du * math.cos(a) + dv * math.sin(a), -du * math.sin(a) + dv * math.cos(a)
        image = mix(image, (0.93, 0.94, 0.78), 1 - smooth(0.6, 1.0, np.hypot(along / 0.06, across / 0.022)))
    image = mix(image, (0.58, 0.76, 0.30), smooth(0.80, 0.93, R))
    save("cucumber", mix(image, (0.09, 0.24, 0.06), smooth(0.945, 0.965, R)))


def tomato():
    image = mix((0.80, 0.13, 0.06), (0.90, 0.24, 0.12), polar_noise(70, 9, 8))
    turn = (A / math.tau * 5) % 1
    pocket = smooth(0.12, 0.22, turn) * (1 - smooth(0.78, 0.88, turn)) * smooth(0.26, 0.34, R) * (1 - smooth(0.70, 0.78, R))
    image = mix(image, (0.86, 0.36, 0.10), pocket * 0.8)
    for index in range(44):
        a = math.tau * ((index % 5) + RNG.uniform(0.25, 0.75)) / 5
        r = RNG.uniform(0.36, 0.68)
        du, dv = U - math.cos(a) * r, V - math.sin(a) * r
        image = mix(image, (0.95, 0.82, 0.50), 1 - smooth(0.6, 1.0, np.hypot(du, dv) / 0.026))
    save("tomato", mix(image, (0.72, 0.06, 0.03), smooth(0.93, 0.96, R)))


def banana():
    image = mix((0.97, 0.90, 0.66), (0.93, 0.83, 0.52), polar_noise(60, 7, 9) * smooth(0.1, 0.9, R))
    star = 0.5 + 0.5 * np.cos(A * 3)
    image = mix(image, (0.84, 0.70, 0.40), (1 - smooth(0.05, 0.42, R)) * (0.4 + 0.5 * star))
    for index in range(15):
        a, r = math.tau * index / 15 + RNG.uniform(-0.1, 0.1), RNG.uniform(0.10, 0.24)
        image = mix(image, (0.26, 0.17, 0.08), (1 - smooth(0.6, 1.0, np.hypot(U - math.cos(a) * r, V - math.sin(a) * r) / 0.022)) * 0.8)
    save("banana", image)


def strawberry():
    image = mix((0.90, 0.18, 0.12), (0.98, 0.55, 0.42), (1 - smooth(0.0, 0.75, R)) * (0.6 + 0.4 * polar_noise(50, 6, 10)))
    image = mix(image, (0.99, 0.86, 0.80), 1 - smooth(0.06, 0.28, np.hypot(U * 1.8, V)))
    save("strawberry", mix(image, (0.76, 0.05, 0.04), smooth(0.86, 0.96, R)))


def latte():
    foam = noise(9, 11) * 0.5 + noise(3, 12) * 0.5
    image = mix((0.44, 0.23, 0.10), (0.58, 0.33, 0.16), foam)
    milk = np.zeros((SIDE, SIDE))
    # Leaves of milk, one above the other, and a heart on top.
    for index in range(7):
        y = 0.52 - index * 0.15
        wide = 0.60 - 0.055 * index
        curve = V - (y - 0.55 * (np.abs(U) / wide) ** 1.6 * 0.38)
        band = (1 - smooth(0.022, 0.042, np.abs(curve))) * (1 - smooth(wide * 0.92, wide, np.abs(U)))
        milk = np.maximum(milk, band)
    x, y = U / 0.26, -(V + 0.55) / 0.24
    heart = (x**2 + y**2 - 1) ** 3 - x**2 * y**3
    milk = np.maximum(milk, 1 - smooth(-0.05, 0.05, heart))
    milk = np.maximum(milk, 1 - smooth(0.008, 0.02, np.abs(U)) * np.ones_like(U)) * (np.abs(V + 0.02) < 0.62) + milk * (np.abs(V + 0.02) >= 0.62)
    image = mix(image, (0.97, 0.91, 0.80), np.clip(milk, 0, 1))
    image = mix(image, (0.36, 0.18, 0.08), smooth(0.90, 1.0, R) * 0.8)
    save("latte", image)


def main():
    citrus("lime", (0.52, 0.70, 0.16), (0.80, 0.90, 0.50), (0.20, 0.42, 0.06))
    citrus("orange", (0.95, 0.46, 0.04), (1.0, 0.68, 0.20), (0.92, 0.42, 0.02), 11)
    kiwi()
    cucumber()
    tomato()
    banana()
    strawberry()
    latte()
    names = sorted(TO.glob("*.png"))
    sheet = Image.new("RGB", (256 * len(names), 256))
    for index, path in enumerate(names):
        sheet.paste(Image.open(path).resize((256, 256)), (index * 256, 0))
    return sheet


if __name__ == "__main__":
    main().save("/private/tmp/claude-501/s/542834670352/scratchpad/prod/slices.png")
