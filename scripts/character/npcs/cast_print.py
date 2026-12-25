"""Draws the print of Mister Bobby's shirt: peacock feathers in old gold and teal on dark green silk,
as a square that goes on without a seam on all sides.

    python cast_print.py OUT.png

shows it. cast_cloth.py cuts the shirt out of it.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import surface as F

# Metres and pixels along each side, and how many times finer it is drawn first.
WIDE, SIDE, FINER = 0.62, 1024, 2
GROUND, DEEP = (16, 58, 44), (30, 88, 66)
GOLD, OLD, PALE = (186, 146, 66), (126, 98, 42), (214, 184, 112)
TEAL, NIGHT, COPPER = (28, 96, 92), (9, 20, 36), (156, 88, 44)
# Where each large feather begins in shares of the square, where it points in degrees, how long it is
# in metres, and how much it bends.
LARGE = (
    (0.06, 0.10, 58, 0.250, 0.20), (0.44, 0.03, 118, 0.230, -0.22), (0.86, 0.17, 100, 0.215, 0.18), (0.60, 0.30, 30, 0.240, -0.16),
    (0.20, 0.40, 142, 0.225, 0.24), (0.36, 0.52, 72, 0.250, -0.20), (0.93, 0.56, 160, 0.235, -0.18), (0.72, 0.66, 88, 0.225, 0.22),
    (0.10, 0.74, 20, 0.230, 0.18), (0.50, 0.84, 172, 0.220, 0.20), (0.88, 0.90, 48, 0.240, -0.22), (0.28, 0.93, 104, 0.200, 0.16),
)


def light(colour):
    return F.linear(np.array([colour], np.float32))[0]


class Silk:
    def __init__(self):
        self.count = SIDE * FINER
        self.pixels = np.tile(light(GROUND), (self.count, self.count, 1)).astype(np.float32)

    def drawn(self, places, wide, colours, much=1.0):
        """Draws many small dots, in metres, each as wide as it says and in its own colour, all of them
        on what is there already."""
        size = self.count / WIDE
        total, tint = np.zeros(self.count**2), np.zeros((self.count**2, 3))
        at, reach = places * size, np.maximum(wide * size * 0.5, 0.55)
        most = int(np.ceil(reach.max())) + 1
        for dy in range(-most, most + 1):
            for dx in range(-most, most + 1):
                corner = np.floor(at) + [dx, dy]
                far = np.linalg.norm(corner + 0.5 - at, axis=1)
                share = np.clip(reach + 0.5 - far, 0.0, 1.0)
                on = share > 0.0
                if not on.any():
                    continue
                index = (corner[on].astype(int) % self.count) @ [1, self.count]
                total += np.bincount(index, share[on], len(total))
                for axis in range(3):
                    tint[:, axis] += np.bincount(index, share[on] * colours[on, axis], len(total))
        cover = (much * np.clip(total * 1.4, 0.0, 1.0)).reshape(self.count, self.count, 1)
        tint = (tint / np.maximum(total, 1e-6)[:, None]).reshape(self.count, self.count, 3)
        self.pixels = (self.pixels + cover * (tint - self.pixels)).astype(np.float32)

    def feather(self, x, y, angle, long, bend, luck, plain=None):
        """A feather with a shaft and barbs, and with an eye near its tip. A `plain` one is only a
        shade in the silk."""
        turn = np.radians(angle)
        along, aside = np.array([np.cos(turn), np.sin(turn)]), np.array([-np.sin(turn), np.cos(turn)])
        at = lambda s: np.array([x, y]) * WIDE + long * (s[:, None] * along + bend * (s**2)[:, None] * aside)
        way = lambda s: along + 2.0 * bend * s[:, None] * aside
        steps = np.linspace(0.0, 1.0, 46)
        dots, wides, colours = [], [], []
        eye = 0.80
        for side in (-1.0, 1.0):
            for s in np.arange(0.10, 0.985, 0.0098 if plain is None else 0.016):
                s = s + luck.normal() * 0.0016
                # They are longest around the eye, and thin out towards the root, where some are missing.
                if s < 0.34 and luck.random() < 0.25:
                    continue
                reach = long * 0.245 * (0.30 + 0.70 * np.sin(np.pi * min(s / 0.98, 1.0) ** 1.25)) * luck.uniform(0.86, 1.06)
                lean = np.radians(np.interp(s, [0.1, 0.8, 1.0], [52, 40, 12]) + luck.normal() * 2.0)
                own = way(np.array([s]))[0]
                own /= np.linalg.norm(own)
                over = np.array([-own[1], own[0]]) * side
                bow = 0.32 * steps**2
                line = at(np.array([s])) + reach * (steps[:, None] * (np.cos(lean) * own + np.sin(lean) * over) + bow[:, None] * (0.8 * own - 0.35 * over))
                dots.append(line)
                wides.append(np.interp(steps, [0.0, 0.7, 1.0], [0.00105, 0.00085, 0.0005]))
                if plain is not None:
                    colours.append(np.tile(light(plain), (len(steps), 1)))
                    continue
                base = np.where(steps[:, None] < 0.25, light(OLD), light(GOLD)) * luck.uniform(0.80, 1.12)
                base = base + smooth_step(0.75, 1.0, steps)[:, None] * (light(PALE) - base) * 0.6
                off = (line - at(np.array([eye]))) / long
                ring = np.hypot(off @ own / 0.115, off @ over / 0.085)
                for inner, colour in ((1.0, COPPER), (0.80, GOLD), (0.62, TEAL), (0.36, NIGHT)):
                    base = np.where(ring[:, None] < inner, light(colour), base)
                colours.append(base)
        shaft = np.linspace(-0.03, 0.985, 420)
        dots.append(at(shaft))
        wides.append(np.interp(shaft, [-0.03, 1.0], [0.0013, 0.0005]))
        colours.append(np.tile(0.75 * light(GOLD) + 0.25 * light(PALE) if plain is None else light(plain), (len(shaft), 1)))
        self.drawn(np.concatenate(dots), np.concatenate(wides), np.concatenate(colours), 1.0 if plain is None else 0.8)


def smooth_step(low, high, value):
    share = np.clip((value - low) / (high - low), 0.0, 1.0)
    return share * share * (3.0 - 2.0 * share)


def feathers():
    """The print as light, `SIDE` pixels along each side."""
    silk, luck = Silk(), np.random.default_rng(12)
    # Below them all some that are hardly lighter than the ground.
    for index in range(16):
        x, y = (index % 4 + luck.uniform(0.0, 0.9)) / 4, (index // 4 + luck.uniform(0.0, 0.9)) / 4
        silk.feather(x, y, luck.uniform(0, 360), luck.uniform(0.14, 0.24), luck.uniform(-0.25, 0.25), luck, plain=DEEP)
    for it in LARGE:
        silk.feather(*it, luck)
    it = silk.pixels
    return 0.25 * (it[::2, ::2] + it[1::2, ::2] + it[::2, 1::2] + it[1::2, 1::2])


if __name__ == "__main__":
    F.save(sys.argv[1], F.shown(feathers()))
