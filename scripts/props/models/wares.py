"""Goods for the boards of shops: bags, cartons, tins, bottles, jars and folded clothes. Each of these models is a
single thing, printed finely enough to be read from close by. How many of it stand side by side, behind each other
and on top of each other says its recipe: see `rows` in make.py. All of them have invented designs with plain words
on them, and none has the name of a real maker.

Every thing stands on z = 0 around the origin and looks along -y.
"""

import os
import sys

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cloth import spaced  # noqa: E402
from fine import Fine, clouds, facing, mixed, net, noise  # noqa: E402
from goods import written  # noqa: E402
from parts import bar, put  # noqa: E402
from shape import FONTS, begin, smooth  # noqa: E402

WHITE, BLACK = (240, 240, 234), (30, 30, 32)
RED, DEEP, ORANGE, AMBER, YELLOW = (188, 34, 32), (116, 20, 26), (216, 104, 28), (222, 150, 38), (236, 196, 62)
GREEN, LEAF, BLUE, NAVY, SKY = (34, 116, 60), (104, 156, 58), (26, 78, 154), (20, 38, 84), (110, 170, 208)
TEAL, VIOLET, PINK, BROWN, CREAM = (24, 128, 132), (98, 58, 138), (214, 110, 142), (86, 48, 28), (238, 226, 196)
KRAFT, STEEL, TAN = (190, 154, 108), (178, 182, 186), (206, 158, 92)
# Typefaces of the names on them. Those that are not in the app are downloaded by scripts/banners/kit.py for the signs.
LETTERS = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../assets/downloads/fonts")
TALL = "Anton-Regular.ttf"
ROUND, COMIC, SCRIPT, PLAIN, WIDE = (os.path.join(LETTERS, f"{it}.ttf") for it in ("LilitaOne-Regular", "LuckiestGuy-Regular", "Lobster-Regular", "Poppins-ExtraBold", "ArchivoBlack-Regular"))
MEASURED = {}


def extent(text, font):
    """Where a word begins and where it ends, as shares of how high it is."""
    if (text, font) not in MEASURED:
        curve = bpy.data.curves.new("measured", "FONT")
        curve.body, curve.font, curve.fill_mode = text, bpy.data.fonts.load(os.path.join(FONTS, font), check_existing=True), "NONE"
        thing = bpy.data.objects.new("measured", curve)
        bpy.context.collection.objects.link(thing)
        mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        at = np.array([it.co[:2] for it in mesh.vertices])
        bpy.data.objects.remove(thing)
        bpy.data.meshes.remove(mesh)
        MEASURED[text, font] = at[:, 0].min() / at[:, 1].max(), at[:, 0].max() / at[:, 1].max()
    return MEASURED[text, font]


# ------------------------------------------------------------------------------------------------ prints


class Print:
    """What is printed on a surface. `u` counts from its middle to the right and `v` from its foot upwards, in metres."""

    def __init__(self, u, v, wide, high, first, seed=0):
        self.u, self.v, self.wide, self.high = np.asarray(u, np.float32), np.asarray(v, np.float32), wide, high
        self.colour = np.broadcast_to(np.asarray(first, np.float32), (*self.u.shape, 3)).copy()
        self.dice = np.random.default_rng(seed)

    def over(self, paint, share):
        self.colour = mixed(self.colour, np.asarray(paint, np.float32), np.clip(share, 0, 1))
        return self

    def within(self, inside):
        """1 where this is above zero, with an edge half a millimetre wide."""
        return smooth(-0.00025, 0.00025, inside)

    def fade(self, paint, low, high, share=1.0):
        """This colour from the one height to the other, more and more of it."""
        return self.over(paint, share * smooth(low * self.high, high * self.high, self.v))

    def band(self, paint, low, high, share=1.0):
        return self.over(paint, share * self.within(self.v - low * self.high) * self.within(high * self.high - self.v))

    def sloping(self, paint, at, rise, wide=None):
        """Everything below a line that rises to the right, or only a stripe along it."""
        line = at * self.high + rise * self.u - self.v
        return self.over(paint, self.within(line) * (1 if wide is None else self.within(wide * self.high - line)))

    def swing(self, paint, at, deep, turns=1.0, start=0.0, wide=None):
        """The same with a wave."""
        line = at * self.high + deep * self.high * np.sin(2 * np.pi * (turns * self.u / self.wide + start)) - self.v
        return self.over(paint, self.within(line) * (1 if wide is None else self.within(wide * self.high - line)))

    def glow(self, paint, x, y, r, share=1.0):
        away = np.hypot(self.u - x * self.wide, self.v - y * self.high) / (r * self.wide)
        return self.over(paint, share * np.clip(1 - away, 0, 1) ** 1.3)

    def rays(self, paint, x, y, count, share=0.5):
        turn = np.arctan2(self.v - y * self.high, self.u - x * self.wide)
        return self.over(paint, share * smooth(-0.12, 0.12, np.sin(count * turn)))

    def local(self, x, y, turn=0.0):
        """Places as seen from a point, in metres, whose place counts in shares of the surface."""
        p, q = self.u - x * self.wide, self.v - y * self.high
        cos, sin = np.cos(turn), np.sin(turn)
        return p * cos + q * sin, q * cos - p * sin

    def disc(self, paint, x, y, a, b=None, turn=0.0, share=1.0):
        """An ellipse, whose halves count in shares of the width."""
        a, b = a * self.wide, (b or a) * self.wide
        p, q = self.local(x, y, turn)
        return self.over(paint, share * self.within((1 - np.hypot(p / a, q / b)) * min(a, b)))

    def ring(self, paint, x, y, a, thick, share=1.0):
        p, q = self.local(x, y)
        return self.over(paint, share * self.within(0.5 * thick * self.wide - np.abs(np.hypot(p, q) - a * self.wide)))

    def plate(self, paint, x, y, a, b, turn=0.0, corner=0.0, share=1.0):
        """A rectangle with round corners around a point."""
        p, q = self.local(x, y, turn)
        corner *= self.wide
        p, q = np.abs(p) - a * self.wide + corner, np.abs(q) - b * self.wide + corner
        away = np.hypot(np.maximum(p, 0), np.maximum(q, 0)) + np.minimum(np.maximum(p, q), 0)
        return self.over(paint, share * self.within(corner - away))

    def word(self, text, x, y, high, ink, font=TALL, wide=0.88, shade=None, turn=0.0):
        """A word whose middle is at `x`, as high as a share of the surface, or as fits into its width."""
        begins, ends = extent(text, font)
        size = min(high * self.high, wide * self.wide / (ends - begins))
        p, q = self.local(x, y, turn)
        at = (-0.5 * (begins + ends) * size, -0.5 * size)
        step = max(0.00035, size / 90)
        if shade is not None:
            off = 0.045 * size
            self.over(shade, written(p - off, q + off, [(text, at, size, font)], step))
        return self.over(ink, written(p, q, [(text, at, size, font)], step))

    def lines(self, ink, x, y, wide, count=3, apart=0.022, share=0.7):
        """Print that is too small to be read."""
        for row in range(count):
            at, long = y * self.high - row * apart * self.high, self.dice.uniform(0.6, 1.0) * wide * self.wide
            p, q = self.u - x * self.wide, self.v - at
            grain = smooth(-0.2, 0.5, np.sin(p / 0.00052 + 5 * row) + 0.7 * np.sin(p / 0.00137 + row))
            self.over(ink, share * grain * self.within(0.5 * long - np.abs(p)) * self.within(0.26 * apart * self.high - np.abs(q)))
        return self

    def badge(self, paint, x, y, r, text, ink=WHITE):
        """A round seal with a rim, as they promise something."""
        self.disc(ink, x, y, 1.12 * r).disc(paint, x, y, r).ring(ink, x, y, 0.82 * r, 0.04 * r)
        return self.word(text, x, y, 0.62 * r * self.wide / self.high, ink, PLAIN, 1.35 * r)


# ------------------------------------------------------------------------------------------------ pictures


def crisps(p, x, y, r, first=(238, 184, 72), seed=1):
    """A few thin slices, curled, with a brown rim."""
    dice = np.random.default_rng(seed)
    for a, b, turn, size in [(-0.55, 0.25, 0.5, 0.62), (0.5, 0.4, -0.4, 0.60), (-0.1, -0.35, 0.1, 0.68), (0.62, -0.42, 0.8, 0.52), (-0.75, -0.55, -0.6, 0.5)]:
        at = (x + a * r, y + b * r * p.wide / p.high)
        p.disc((150, 86, 30), at[0] + 0.02 * r, at[1] - 0.03 * r * p.wide / p.high, size * r, 0.70 * size * r, turn, 0.6)
        p.disc((192, 118, 40), *at, size * r, 0.70 * size * r, turn).disc(first, *at, 0.93 * size * r, 0.63 * size * r, turn)
        p.disc((250, 214, 118), at[0] - 0.10 * r, at[1] + 0.10 * r * p.wide / p.high, 0.62 * size * r, 0.30 * size * r, turn, 0.55)
        for _ in range(9):
            q = dice.uniform(-0.45, 0.45, 2) * size * r
            p.disc((168, 74, 30), at[0] + q[0], at[1] + 0.7 * q[1] * p.wide / p.high, 0.028 * r, share=0.85)
    return p


def puffs(p, x, y, r, paint=(240, 150, 44)):
    """Rings and curls of corn."""
    for a, b, size in [(-0.6, 0.2, 0.34), (0.1, 0.35, 0.38), (0.66, 0.05, 0.33), (-0.25, -0.35, 0.36), (0.38, -0.45, 0.34), (-0.8, -0.45, 0.28)]:
        at = (x + a * r, y + b * r * p.wide / p.high)
        p.ring((176, 88, 22), at[0] + 0.02 * r, at[1] - 0.02 * r, size * r, 0.30 * r, 0.7).ring(paint, *at, size * r, 0.25 * r)
        p.ring((252, 206, 120), at[0] - 0.015 * r, at[1] + 0.02 * r * p.wide / p.high, 1.04 * size * r, 0.06 * r, 0.7)
    return p


def biscuit(p, x, y, r, paint=TAN, cream=None):
    scale = p.wide / p.high
    if cream is not None:
        p.disc(BROWN, x + 0.10 * r, y - 0.12 * r * scale, r).disc(cream, x + 0.05 * r, y - 0.06 * r * scale, 0.97 * r)
    s, t = p.local(x, y)
    away, turn = np.hypot(s, t) / (r * p.wide), np.arctan2(t, s)
    p.over(tuple(0.62 * it for it in paint), p.within((1.02 + 0.03 * np.cos(28 * turn) - away) * r * p.wide)).over(paint, p.within((0.94 - away) * r * p.wide))
    p.ring(tuple(0.72 * it for it in paint), x, y, 0.70 * r, 0.05 * r)
    for number in range(8):
        way = number * np.pi / 4
        p.disc(tuple(0.55 * it for it in paint), x + 0.42 * r * np.cos(way), y + 0.42 * r * np.sin(way) * scale, 0.06 * r)
    return p


def bars(p, x, y, r, paint=BROWN, turn=0.35):
    """A bar of chocolate with its fields, or a wafer."""
    p.plate(tuple(0.55 * it for it in paint), x + 0.03 * r, y - 0.05 * r * p.wide / p.high, r, 0.52 * r, turn, 0.05 * r).plate(paint, x, y, r, 0.52 * r, turn, 0.05 * r)
    s, t = (it / (r * p.wide) for it in p.local(x, y, turn))
    field = np.maximum(np.abs((s * 2.0) % 1 - 0.5), np.abs((t * 1.92) % 1 - 0.5))
    inside = (np.abs(s) < 0.99) & (np.abs(t) < 0.51)
    p.over(tuple(0.60 * it for it in paint), 0.9 * inside * smooth(0.40, 0.47, field))
    return p.over(tuple(min(1.45 * it + 22, 250) for it in paint), 0.35 * inside * smooth(0.36, 0.30, field))


def bowl(p, x, y, r, broth=(232, 168, 60), dish=WHITE):
    """Noodles in a bowl, with an egg, chilies and spring onions, and steam over it."""
    scale = p.wide / p.high
    s, t = (it / (r * p.wide) for it in p.local(x, y))
    below = p.within((1.0 - np.hypot(s, (t + 0.06) / 0.86)) * r * p.wide) * smooth(0.02, -0.02, t + 0.06)
    p.over(tuple(0.72 * it for it in dish), below * smooth(-0.2, 0.9, s)).over(dish, below * (1 - 0.75 * smooth(-0.1, 1.1, s)))
    p.disc(tuple(0.84 * it for it in dish), x, y - 0.05 * r * scale, 1.02 * r, 0.40 * r).disc(broth, x, y - 0.05 * r * scale, 0.93 * r, 0.34 * r)
    top = p.within((1 - np.hypot(s / 0.86, (t - 0.02) / 0.36)) * r * p.wide)
    strands = np.sin(24 * (t + 0.16 * np.sin(5.2 * s) + 0.05 * np.sin(13 * s + 1.0)))
    p.over((246, 206, 104), top).over((196, 132, 44), 0.75 * top * smooth(0.25, 0.85, strands)).over((255, 236, 170), 0.6 * top * smooth(-0.4, -0.95, strands))
    p.disc(WHITE, x + 0.36 * r, y + 0.10 * r * scale, 0.27 * r, 0.17 * r, 0.2).disc((246, 168, 36), x + 0.38 * r, y + 0.11 * r * scale, 0.13 * r, 0.09 * r)
    for a, b in [(-0.5, 0.1), (-0.3, 0.2), (-0.12, 0.04), (-0.62, -0.02), (0.02, 0.2), (-0.35, -0.08)]:
        p.ring((70, 140, 50), x + a * r, y + b * r * scale, 0.045 * r, 0.03 * r)
    for a, b, turn in [(-0.1, 0.24, 0.5), (-0.44, 0.02, -0.4), (0.08, -0.06, 0.2)]:
        p.disc(RED, x + a * r, y + b * r * scale, 0.13 * r, 0.035 * r, turn)
    return p


def chili(p, x, y, r, turn=0.6, paint=RED):
    s, t = (it / (r * p.wide) for it in p.local(x, y, turn))
    bent = t - 0.22 * (s * s - 0.3)
    body = p.within((0.17 * np.clip(1 - np.clip(s, -0.7, 1) ** 2 * np.where(s > 0, 1.0, 0.75), 0, 1) ** 0.7 - np.abs(bent)) * r * p.wide) * (np.abs(s) < 1)
    p.over(tuple(0.7 * it for it in paint), body).over(paint, body * smooth(-0.10, 0.0, bent)).over((250, 170, 150), 0.7 * body * smooth(0.03, 0.0, np.abs(bent - 0.07)))
    return p.over((62, 122, 44), (np.abs(bent - 0.02) < 0.055) * (s < -0.86) * (s > -1.22))


def fruit(p, x, y, r, paint=(240, 140, 26), cut=True):
    """An orange or a lemon, and half of another before it."""
    scale = p.wide / p.high
    p.disc(tuple(0.74 * it for it in paint), x, y, r).disc(paint, x - 0.04 * r, y + 0.05 * r * scale, 0.94 * r).glow((255, 232, 170), x - 0.35 * r, y + 0.35 * r * scale, 0.5 * r, 0.8)
    p.disc((70, 130, 48), x + 0.32 * r, y + 1.02 * r * scale, 0.42 * r, 0.17 * r, 0.5).disc((44, 96, 34), x + 0.32 * r, y + 1.0 * r * scale, 0.36 * r, 0.03 * r, 0.5)
    if cut:
        at = (x + 0.72 * r, y - 0.42 * r * scale)
        p.disc(paint, *at, 0.80 * r).disc((250, 240, 212), *at, 0.72 * r)
        s, t = (it / (r * p.wide) for it in p.local(*at))
        away, turn = np.hypot(s, t), np.arctan2(t, s)
        p.over(tuple(0.35 * 250 + 0.65 * it for it in paint), p.within((0.65 - away) * r * p.wide) * smooth(0.06, 0.12, np.abs((turn / (np.pi / 4.5)) % 1 - 0.5) * 2 * away + 0.02) * smooth(0.06, 0.09, away))
    return p


def leaf(p, x, y, r, turn=0.6, paint=LEAF):
    s, t = (it / (r * p.wide) for it in p.local(x, y, turn))
    body = p.within((0.42 * np.clip(1 - s * s, 0, 1) - np.abs(t)) * r * p.wide)
    p.over(tuple(0.68 * it for it in paint), body).over(paint, body * smooth(-0.06, 0.06, t)).over((222, 236, 190), body * smooth(0.026, 0.012, np.abs(t)))
    ribs = np.abs(((np.abs(t) * 1.4 - s) * 4.2) % 1 - 0.5)
    return p.over((214, 230, 178), 0.55 * body * smooth(0.06, 0.02, ribs))


def drop(p, x, y, r, paint=SKY):
    s, t = (it / (r * p.wide) for it in p.local(x, y))
    half = np.where(t < 0, np.sqrt(np.clip(0.42 - t * t, 0, None)), 0.648 * np.clip(1 - t / 1.35, 0, 1) ** 1.25)
    body = p.within((half - np.abs(s)) * r * p.wide) * (t > -0.66) * (t < 1.35)
    p.over(tuple(0.76 * it for it in paint), body).over(paint, body * smooth(0.35, -0.2, s + 0.3 * t))
    return p.disc(WHITE, x - 0.22 * r, y - 0.10 * r * p.wide / p.high, 0.10 * r, 0.20 * r, 0.3, 0.8)


def bubbles(p, x, y, r, paint=WHITE, seed=3, count=16):
    dice = np.random.default_rng(seed)
    for _ in range(count):
        a, b, size = dice.uniform(-1, 1), dice.uniform(-1, 1), dice.uniform(0.06, 0.24)
        at = (x + a * r, y + b * r * p.wide / p.high)
        p.disc(paint, *at, size * r, share=0.28).ring(paint, *at, size * r, 0.025 * r, 0.85).disc(paint, at[0] - 0.35 * size * r, at[1] + 0.35 * size * r * p.wide / p.high, 0.2 * size * r, share=0.9)
    return p


def blossom(p, x, y, r, paint=PINK, petals=5, heart=YELLOW):
    s, t = (it / (r * p.wide) for it in p.local(x, y))
    away, turn = np.hypot(s, t), np.arctan2(t, s)
    edge = 0.62 + 0.38 * np.abs(np.cos(0.5 * petals * turn)) ** 0.7
    p.over(tuple(0.74 * it for it in paint), p.within((edge - away) * r * p.wide)).over(paint, p.within((0.92 * edge - away) * r * p.wide))
    return p.over(tuple(0.4 * 250 + 0.6 * it for it in paint), 0.8 * p.within((0.92 * edge - away) * r * p.wide) * smooth(0.75, 0.15, away)).disc(heart, x, y, 0.15 * r)


def fish(p, x, y, r, paint=(120, 150, 172)):
    s, t = (it / (r * p.wide) for it in p.local(x, y))
    body = p.within((0.30 * np.sqrt(np.clip(1 - ((s + 0.12) / 0.86) ** 2, 0, 1)) - np.abs(t)) * r * p.wide)
    tail = p.within((0.40 * np.clip((s - 0.60) / 0.40, 0, 1) - np.abs(t)) * r * p.wide) * (s < 1.0) * (s > 0.60)
    both = np.maximum(body, tail)
    p.over(tuple(0.55 * it for it in paint), both).over((224, 230, 232), both * smooth(0.05, -0.20, t)).over(paint, both * smooth(0.02, 0.12, t))
    scales = np.abs(np.sin(26 * s + 5 * np.sin(20 * t))) * (s > -0.55)
    p.over(tuple(0.7 * it for it in paint), 0.35 * both * smooth(0.7, 1.0, scales))
    return p.disc(WHITE, x - 0.72 * r, y + 0.05 * r * p.wide / p.high, 0.07 * r).disc(BLACK, x - 0.72 * r, y + 0.05 * r * p.wide / p.high, 0.04 * r)


def splash(p, x, y, r, paint=WHITE):
    """Milk that somebody has poured."""
    s, t = (it / (r * p.wide) for it in p.local(x, y))
    turn = np.arctan2(t, s)
    edge = 0.60 + 0.14 * np.sin(3 * turn + 0.6) + 0.12 * np.sin(7 * turn) + 0.07 * np.sin(11 * turn + 2)
    away = np.hypot(s, 1.5 * t)
    p.over((196, 206, 216), p.within((edge - away) * r * p.wide)).over(paint, p.within((edge - 0.05 - np.hypot(s + 0.02, 1.5 * (t - 0.03))) * r * p.wide))
    for a, b, size in [(-0.72, 0.36, 0.07), (0.78, 0.30, 0.09), (0.10, 0.62, 0.06), (-0.35, 0.56, 0.045)]:
        p.disc(paint, x + a * r, y + b * r * p.wide / p.high, size * r)
    return p


def grain(p, x, y, r, paint=(214, 164, 72)):
    """Ears of wheat."""
    for turn in (-0.35, 0.0, 0.35):
        way = np.array([np.sin(turn), np.cos(turn)])
        p.plate(paint, x + 0.45 * r * way[0], y + 0.45 * r * way[1] * p.wide / p.high, 0.012 * r, 0.5 * r, -turn)
        for step in range(6):
            for side in (-1, 1):
                at = (0.5 + 0.13 * step) * way + 0.075 * side * np.array([way[1], -way[0]])
                p.disc(paint, x + r * at[0], y + r * at[1] * p.wide / p.high, 0.10 * r, 0.045 * r, np.pi / 2 - turn - 0.5 * side)
    return p


def beans(p, x, y, r):
    for a, b, turn in [(-0.5, 0.1, 0.5), (0.05, 0.32, -0.3), (0.55, 0.02, 0.9), (-0.12, -0.28, 0.1), (0.42, -0.42, -0.5), (-0.68, -0.40, -0.2)]:
        at = (x + a * r, y + b * r * p.wide / p.high)
        p.disc((44, 22, 12), *at, 0.30 * r, 0.21 * r, turn).disc((104, 58, 30), at[0] - 0.02 * r, at[1] + 0.02 * r, 0.26 * r, 0.17 * r, turn).disc((36, 18, 10), *at, 0.26 * r, 0.022 * r, turn + 0.12)
    return p


def capsule(p, x, y, r, first=RED, second=WHITE, turn=0.5):
    p.plate((60, 60, 70), x + 0.03 * r, y - 0.05 * r * p.wide / p.high, r, 0.36 * r, turn, 0.36 * r, 0.35).plate(first, x, y, r, 0.36 * r, turn, 0.36 * r)
    s, t = (it / (r * p.wide) for it in p.local(x, y, turn))
    inside = p.within((0.36 - np.hypot(np.maximum(np.abs(s) - 0.64, 0), t)) * r * p.wide)
    return p.over(second, inside * smooth(-0.01, 0.01, s)).over(WHITE, 0.55 * inside * smooth(0.05, 0.02, np.abs(t - 0.18)))


def cross(p, x, y, r, paint=RED):
    return p.plate(paint, x, y, r, 0.34 * r).plate(paint, x, y, 0.34 * r, r)


def star(p, x, y, r, paint=YELLOW, points=5):
    s, t = (it / (r * p.wide) for it in p.local(x, y))
    turn = (np.arctan2(s, t) / (2 * np.pi / points) + 0.5) % 1 - 0.5
    edge = 0.42 / np.maximum(np.cos((np.abs(turn) * 2 - 1) * np.pi / points * 1.9), 0.42)
    return p.over(paint, p.within((edge - np.hypot(s, t)) * r * p.wide))


# ------------------------------------------------------------------------------------------------ packages

# Each of these gives what it takes to put a thing down: points, triangles, colours, how rough and how much of a metal
# it is, and what the game draws of it. `art` draws on the print of its front.


def grid(count_u, count_v):
    return np.meshgrid(np.linspace(0, 1, count_u), np.linspace(0, 1, count_v), indexing="xy")


def carton(size, base, art, seed=0, gloss=0.38, step=0.0007, side=None, top=None):
    """A box of printed board. Nobody sees its back and its foot."""
    wide, deep, high = size
    x, y = wide / 2, deep / 2
    points, faces, colours, low, plain, count, few = [], [], [], [], [], 0, 0
    sides = [  # Where a side begins, along what it goes, up what, and who draws on it.
        ((-x, -y, 0), (wide, 0, 0), (0, 0, high), art), ((x, -y, 0), (0, deep, 0), (0, 0, high), side),
        ((-x, y, 0), (0, -deep, 0), (0, 0, high), side), ((-x, -y, high), (wide, 0, 0), (0, deep, 0), top),
    ]
    for number, (start, along, up, draws) in enumerate(sides):
        start, along, up = (np.asarray(it, float) for it in (start, along, up))
        long, tall = np.linalg.norm(along), np.linalg.norm(up)
        grain = step if number == 0 or draws else 2.5 * step
        u, v = grid(max(int(long / grain), 4), max(int(tall / grain), 4))
        out = np.cross(along, up) / (long * tall)
        # Its sides bulge a little, and its edges are round.
        swell = 0.0014 * np.clip(1 - (2 * u - 1) ** 4, 0, 1) * np.clip(1 - (2 * v - 1) ** 4, 0, 1)
        rim = np.minimum(np.minimum(u, 1 - u) * long, np.minimum(v, 1 - v) * tall)
        at = start + u[..., None] * along + v[..., None] * up + (swell - 0.0007 * smooth(0.0016, 0, rim))[..., None] * out
        p = Print((u - 0.5) * long, v * tall, long, tall, np.asarray(base, float) * (1.0 if number in (0, 3) else 0.94), seed + number)
        if draws:
            draws(p)
        if number == 3:
            # Its two flaps meet here.
            p.over((60, 54, 48), 0.55 * smooth(0.0007, 0.0002, np.abs(p.v - 0.5 * tall)))
        worn_edge = 0.45 * smooth(0.0013, 0.0, rim) * (0.6 + 0.6 * noise(at, 0.01, seed))
        colours.append(mixed(p.colour, (228, 224, 214), np.clip(worn_edge, 0, 1)).reshape(-1, 3))
        points.append(at.reshape(-1, 3))
        faces.append(net(*u.shape) + count)
        count += u.size
        low.append(np.stack([start, start + along, start + along + up, start + up]))
        plain.append(np.array([[0, 1, 2], [0, 2, 3]]) + few)
        few += 4
    at = np.concatenate(points)
    return at, np.concatenate(faces), np.concatenate(colours), np.full(len(at), gloss), np.zeros(len(at)), (np.concatenate(low), np.concatenate(plain))


def bag(size, base, art, seed=0, gloss=0.30, step=0.0008, columns=5, rows=7, crimp=0.014, full=0.55, metal=0.10, creases=1.0):
    """A bag of foil or plastic that stands: full in its middle, flat where it was welded together, with creases."""
    wide, deep, high = size

    def shape(u, v, fine):
        tall = np.clip((v * high - crimp) / (high - 2 * crimp), 0, 1)
        body = np.clip(np.sin(np.pi * tall), 0, 1) ** full * np.clip(1 - np.abs(2 * u - 1) ** 3.2, 0, 1) ** 0.6
        x = (u - 0.5) * wide * (1 - 0.055 * np.sin(np.pi * tall))
        y = -0.5 * deep * body
        if fine:
            at = np.stack([x, y, v * high], -1)
            rim = 1 - np.clip(np.minimum(tall, 1 - tall) / 0.28, 0, 1)
            # Creases run away from both welds.
            long = clouds(at * [1, 1, 0.22], 0.021, 3, seed)
            y = y - creases * (0.0040 * long * (0.25 + 0.75 * rim) + 0.0026 * clouds(at, 0.055, 3, seed + 3)) * np.minimum(body * 3, 1)
            y = y - 0.0005 * np.sin(v * high / 0.00062) * ((v * high < crimp) | (v * high > high - crimp))
        return np.stack([x, y, v * high], -1)

    u, v = grid(int(wide / step), int(high / step))
    at = shape(u, v, True).reshape(-1, 3)
    faces = net(*u.shape)
    p = Print((u - 0.5) * wide, v * high, wide, high, base, seed)
    art(p)
    colour = p.colour.reshape(-1, 3)
    weld = ((at[:, 2] < crimp) | (at[:, 2] > high - crimp))
    colour = mixed(colour, (206, 208, 210), 0.35 * weld)
    # What a crease turns away from the light is darker, even in light that comes from everywhere.
    way = facing(at, faces)
    colour = colour * np.clip(0.90 + 0.55 * way[:, 2] * (1 - weld) - 0.10 * np.abs(way[:, 0]), 0.62, 1.22)[:, None]
    # Its outline bends the most beside its edges.
    s, t = np.linspace(0, 1, columns), np.linspace(0, 1, rows - 2)
    s = 0.35 * s + 0.65 * (0.5 - 0.5 * np.cos(np.pi * s))
    t = crimp / high + (1 - 2 * crimp / high) * (0.45 * t + 0.55 * (0.5 - 0.5 * np.cos(np.pi * t)))
    s, t = np.meshgrid(s, np.concatenate([[0], t, [1]]), indexing="xy")
    return at, faces, colour, np.full(len(at), gloss), np.full(len(at), metal), (shape(s, t, False).reshape(-1, 3), net(rows, columns))


def turned_half(profile, sides, squeeze, step, whole):
    """The front half of a body from a lathe, and what the game draws of it. `profile` goes up. Whatever is higher than
    `whole` goes all the way around, since one looks down onto it."""
    out = []
    for fine in (True, False):
        line = spaced(profile, step, False) if fine else np.asarray(profile, float)
        first = int(np.argmax(line[:, 1] > whole))
        a, b = line[first - 1], line[first]
        cut = a + (b - a) * (whole - a[1]) / max(b[1] - a[1], 1e-9)
        points, faces, count = [], [], 0
        for part, reach, closed in ((np.concatenate([line[:first], [cut]]), 1.75, False), (np.concatenate([[cut], line[first:]]), np.pi, True)):
            few = sides if not closed else sides + 3
            many = max(int((2 * reach) * line[:, 0].max() / step), 24) if fine else few
            turn = np.linspace(-reach, reach, many + (not closed), endpoint=not closed)
            ring = np.stack([np.sin(turn), -np.cos(turn) * squeeze], 1)
            at = np.concatenate([part[:, None, :1] * ring[None], np.broadcast_to(part[:, None, 1:], (len(part), len(turn), 1))], 2)
            points.append(at.reshape(-1, 3))
            faces.append(net(len(part), len(turn), closed) + count)
            count += at.shape[0] * at.shape[1]
        out.append((np.concatenate(points), np.concatenate(faces)))
    return out


def round_one(profile, few, base, art, label, cap=None, seed=0, sides=7, gloss=0.25, metal=0.0, squeeze=1.0, step=0.0008, paper=0.42, wet=None, whole=None):
    """A bottle, a jar or a tin. `few` is the outline that the game draws, `label` between which heights it is printed,
    and `cap` where its lid begins, what colour that is, and whether it has ribs. `wet` is how high it is filled."""
    whole = whole or max(it[1] for it in profile) - 0.007
    at, faces = turned_half(profile, sides, squeeze, step, whole)[0]
    low = turned_half(few, sides, squeeze, step, whole)[1]
    turn, high = np.arctan2(at[:, 0], -at[:, 1] / squeeze), at[:, 2]
    wrap = np.stack([np.sin(turn) * 0.05, np.cos(turn) * 0.05, high], 1)
    colour = np.broadcast_to(np.asarray(base, np.float32), (len(at), 3)).copy()
    if wet is not None:
        # Light gathers behind what is in it, along its middle and at its sides.
        streaks = 0.5 + 0.5 * np.cos(2.0 * turn) * 0.6 + 0.35 * clouds(wrap, (0.012, 0.012, 0.16), 3, seed)
        colour = mixed(0.62 * colour, np.minimum(1.25 * colour + 18, 250), np.clip(streaks, 0, 1))
        air = high > wet
        colour = np.where(air[:, None], mixed(colour, (176, 184, 186), 0.55), colour)
        colour = mixed(colour, (226, 230, 230), 0.6 * np.exp(-(((high - wet) / 0.0009) ** 2)))
    else:
        colour *= (1 + 0.04 * clouds(wrap, 0.03, 3, seed))[:, None]
    rough, shine = np.full(len(at), gloss), np.full(len(at), float(metal))
    if label:
        a, b = label
        thick = max(it[0] for it in profile)
        inside = (high > a) & (high < b) & (np.abs(turn) < 1.8)
        p = Print(turn[inside] * thick, high[inside] - a, 2.0 * thick, b - a, base, seed)
        art(p)
        colour[inside], rough[inside], shine[inside] = p.colour, paper, 0.0
        # Its edge throws a line of shadow.
        for edge in label:
            colour *= (1 - 0.30 * smooth(0.0011, 0.0, np.abs(high - edge)))[:, None]
    if cap:
        start, paint, ribbed = cap
        over = high > start
        ribs = 1 - 0.20 * smooth(0.0, 0.5, np.sin(60 * turn)) * ribbed
        colour[over] = (np.asarray(paint, np.float32) * ribs[:, None])[over]
        rough[over], shine[over] = 0.42, 0.0
        colour *= (1 - 0.45 * smooth(0.0012, 0.0, np.abs(high - start)))[:, None]
    return at, faces, colour, rough, shine, low


def tin(thick, high, base, art, seed=0, sides=8, lid=STEEL, step=0.0008):
    """A tin with a print around it, rolled rims and a lid that lies a little deeper."""
    r = thick
    profile = [(0.985 * r, 0.0), (r, 0.002), (r, 0.0045), (0.968 * r, 0.0065), (0.968 * r, high - 0.0065), (r, high - 0.0045), (r, high - 0.001), (0.985 * r, high), (0.95 * r, high), (0.94 * r, high - 0.0045), (0.72 * r, high - 0.0045),
               (0.70 * r, high - 0.0035), (0.0, high - 0.0035)]
    few = [(0.985 * r, 0.0), (0.985 * r, high), (0.0, high - 0.002)]
    return round_one(profile, few, lid, art, (0.007, high - 0.007), None, seed, sides, 0.28, 0.85, 1.0, step, 0.30)


def bottle(thick, high, base, art, cap, label=(0.16, 0.62), seed=0, neck=0.36, shoulder=0.70, waist=0.0, squeeze=1.0, sides=7, step=0.0008, wet=0.86, gloss=0.16):
    """A bottle with a cap. `label` and `shoulder` are shares of its height, `neck` one of how thick it is."""
    r, h = thick, high
    body = [(0.80 * r, 0.0), (0.96 * r, 0.004), (r, 0.010)]
    for share in np.linspace(0.06, shoulder, 14):
        body.append((r * (1 - waist * np.exp(-(((share - 0.42) / 0.12) ** 2))), share * h))
    rest = np.linspace(0, 1, 9)[1:]
    body += [(r * (neck + (1 - neck) * 0.5 * (1 + np.cos(np.pi * it ** 0.8))), (shoulder + (0.885 - shoulder) * it) * h) for it in rest]
    body += [(neck * r, 0.905 * h), (1.22 * neck * r, 0.907 * h), (1.24 * neck * r, 0.915 * h), (1.24 * neck * r, 0.99 * h), (1.12 * neck * r, h), (0.0, h)]
    few = [(0.93 * r, 0.0), (1.02 * r, 0.03 * h), (1.02 * r, shoulder * h), (r * (0.5 + 0.5 * neck) * 1.04, (shoulder + 0.5 * (0.885 - shoulder)) * h), (1.05 * neck * r, 0.895 * h), (1.24 * neck * r, 0.91 * h), (1.20 * neck * r, h), (0.0, h)]
    return round_one(body, few, base, art, (label[0] * h, label[1] * h), (0.906 * h, *cap), seed, sides, gloss, 0.0, squeeze, step, 0.40, None if wet is None else wet * h, shoulder * h - 0.001)


def pail(thick, high, base, art, seed=0, lid=WHITE, step=0.0011):
    """A bucket of paint with a lid of plastic and a handle of wire."""
    r = thick
    profile = [(0.90 * r, 0.0), (0.905 * r, 0.004), (0.975 * r, high - 0.052), (r, high - 0.050), (1.0 * r, high - 0.040), (0.985 * r, high - 0.038), (0.985 * r, high - 0.020), (1.03 * r, high - 0.018), (1.03 * r, high - 0.002), (1.01 * r, high), (0.93 * r, high),
               (0.92 * r, high - 0.006), (0.0, high - 0.006)]
    few = [(0.90 * r, 0.0), (0.98 * r, high - 0.05), (0.99 * r, high - 0.019), (1.03 * r, high - 0.018), (1.03 * r, high), (0.0, high - 0.002)]
    return round_one(profile, few, base, art, (0.022, high - 0.062), (high - 0.019, lid, False), seed, 11, 0.36, 0.0, 1.0, step, 0.34, whole=high - 0.019)


def jar(thick, high, filled, lid, seed=0, size=0.014, step=0.0009):
    """A jar of clear plastic with sweets or crackers in it, and a coloured lid."""
    r = thick
    profile = [(0.88 * r, 0.0), (0.97 * r, 0.004), (r, 0.012), (r, 0.74 * high), (0.93 * r, 0.80 * high), (0.80 * r, 0.835 * high), (0.79 * r, 0.858 * high), (0.86 * r, 0.860 * high), (0.86 * r, high - 0.004), (0.82 * r, high), (0.0, high)]
    few = [(0.90 * r, 0.0), (1.005 * r, 0.013), (1.005 * r, 0.74 * high), (0.82 * r, 0.84 * high), (0.86 * r, 0.86 * high), (0.86 * r, high), (0.0, high)]
    made = round_one(profile, few, filled[0], None, None, (0.859 * high, lid, True), seed, 9, 0.12, 0.0, 1.0, step, whole=0.74 * high)
    at, faces, colour, rough, metal, low = made
    turn, up = np.arctan2(at[:, 0], -at[:, 1]), at[:, 2]
    wrap = np.stack([turn * r, np.zeros(len(at)), up], 1)
    paints = np.asarray(filled, np.float32)
    # What lies in it are lumps, each of a colour of its own. Light falls on them from above, and between them one
    # looks at those further back.
    p, q = wrap[:, 0] / size, wrap[:, 2] / size
    best, second, whose, over = np.full(len(at), 9.0), np.full(len(at), 9.0), np.zeros(len(at), int), np.zeros(len(at))
    for a in (-1, 0, 1):
        for b in (-1, 0, 1):
            cell = np.floor(p).astype(int) + a, np.floor(q).astype(int) + b
            own = np.abs(np.sin(cell[0] * 127.1 + cell[1] * 311.7 + seed) * 43758.5) % 1
            other = np.abs(np.sin(cell[0] * 269.5 + cell[1] * 183.3 + seed) * 23421.6) % 1
            away = np.hypot(p - cell[0] - own, q - cell[1] - other)
            nearer = away < best
            second = np.where(nearer, best, np.minimum(second, away))
            whose = np.where(nearer, (own * 97).astype(int) % len(paints), whose)
            over = np.where(nearer, q - cell[1] - other, over)
            best = np.minimum(best, away)
    ball = np.sqrt(np.clip(1 - (best / 0.72) ** 2, 0, 1))
    lumps = paints[whose] * (0.46 + 0.36 * ball + 0.24 * np.clip(over, -0.6, 0.6))[:, None] * (0.62 + 0.38 * smooth(0.0, 0.16, second - best))[:, None]
    lumps = lumps * (0.90 + 0.12 * clouds(wrap, 0.05, 3, seed))[:, None]
    level = (0.70 + 0.022 * np.sin(5 * turn + seed) + 0.012 * np.sin(13 * turn)) * high
    inside = up < 0.859 * high
    full = inside & (up < level)
    colour = np.where(full[:, None], lumps, np.where(inside[:, None], mixed(np.asarray((168, 176, 178), np.float32), lumps, 0.10), colour))
    glint = np.exp(-(((turn + 0.72) / 0.05) ** 2)) * inside * smooth(0.02, 0.05, up) * smooth(0.74 * high, 0.70 * high, up)
    return at, faces, mixed(colour, (236, 238, 238), 0.45 * glint), rough, metal, low


def alone(made):
    model = Fine()
    at, faces, colour, rough, metal, low = made
    model.add(at, faces, np.clip(colour, 0, 250), rough, metal, low)
    return model


# ------------------------------------------------------------------------------------------------ what one eats


def chips(name, base, second, ink, taste, seed, sort=crisps):
    def art(p):
        p.fade(tuple(1.18 * it for it in base), 0.35, 0.75, 0.6).rays(second, 0, 0.36, 13, 0.32).glow(YELLOW, 0, 0.36, 0.62, 0.65)
        sort(p, 0, 0.32, 0.36)
        p.sloping(second, 0.60, 0.10, 0.012).word(name, 0, 0.76, 0.19, ink, COMIC, 0.90, tuple(0.45 * it for it in base), 0.06)
        p.plate(second, 0.0, 0.595, 0.30, 0.050, 0.05, 0.02).word(taste, 0, 0.595, 0.045, BLACK if sum(second) > 420 else WHITE, PLAIN, 0.54, turn=0.05)
        p.badge(GREEN, 0.34, 0.12, 0.085, "68 g").lines(WHITE, -0.18, 0.095, 0.46, 2)

    return alone(bag((0.17, 0.075, 0.24), base, art, seed, 0.24, metal=0.22))


def chipsred():
    return chips("KERIPIK", RED, YELLOW, WHITE, "BALADO PEDAS", 1)


def chipsgreen():
    return chips("KENTANG", (46, 126, 64), YELLOW, WHITE, "RUMPUT LAUT", 2)


def cornpuffs():
    return chips("JAGUNG", (28, 82, 168), ORANGE, YELLOW, "KEJU MANIS", 3, puffs)


def biscuits():
    def art(p):
        p.fade((120, 24, 30), 0.2, 1.0, 0.8).swing(CREAM, 0.42, 0.07, 0.7, 0.1).swing(YELLOW, 0.44, 0.07, 0.7, 0.1, 0.022)
        biscuit(p, 0.22, 0.42, 0.20)
        biscuit(p, -0.02, 0.24, 0.15)
        splash(p, -0.30, 0.26, 0.17)
        p.word("Biskuit Susu", -0.02, 0.80, 0.24, WHITE, SCRIPT, 0.90, (70, 10, 16)).lines(BROWN, -0.28, 0.07, 0.34, 2)

    side = lambda p: p.word("Biskuit", 0, 0.7, 0.2, WHITE, SCRIPT, 0.85).band(CREAM, 0, 0.3)
    return alone(carton((0.205, 0.062, 0.142), RED, art, 4, 0.34, side=side, top=lambda p: p.word("Biskuit Susu", 0, 0.5, 0.42, WHITE, SCRIPT, 0.7)))


def wafers():
    def art(p):
        p.fade((150, 84, 40), 0.0, 1.0, 0.7).swing(CREAM, 0.30, 0.10, 1.2, 0.3)
        bars(p, 0.27, 0.42, 0.17, TAN, 0.45)
        bars(p, 0.20, 0.30, 0.15, BROWN, 0.25)
        p.word("WAFER", -0.16, 0.64, 0.40, YELLOW, ROUND, 0.60, (40, 18, 10)).word("COKELAT", -0.24, 0.17, 0.15, BROWN, PLAIN, 0.42)

    return alone(carton((0.165, 0.052, 0.082), BROWN, art, 5, 0.30, side=lambda p: p.word("WAFER", 0, 0.5, 0.3, YELLOW, ROUND, 0.8), top=lambda p: p.word("WAFER", 0, 0.5, 0.5, YELLOW, ROUND, 0.6)))


def chocolate():
    def art(p):
        p.fade((132, 74, 44), 0.55, 1.0, 0.5).band((214, 172, 88), 0.555, 0.57).band((214, 172, 88), 0.93, 0.94)
        bars(p, 0.0, 0.27, 0.36, (112, 62, 36), 0.5)
        p.word("COKLAT", 0, 0.80, 0.16, (232, 196, 116), WIDE, 0.86).word("70 %", 0, 0.655, 0.09, CREAM, PLAIN, 0.6)

    return alone(carton((0.082, 0.014, 0.165), (62, 32, 22), art, 6, 0.30))


def noodles(name, base, second, ink, seed, taste):
    def art(p):
        p.fade(tuple(1.2 * it for it in base), 0.4, 1.0, 0.5).sloping(second, 0.44, -0.16).sloping(WHITE, 0.46, -0.16, 0.022)
        bowl(p, 0.20, 0.31, 0.30)
        p.word(name, -0.02, 0.78, 0.26, ink, ROUND, 0.90, tuple(0.4 * it for it in base)).word(taste, -0.28, 0.44, 0.085, WHITE if sum(base) < 420 else BLACK, PLAIN, 0.42)
        p.badge(GREEN, -0.36, 0.17, 0.07, "85 g")

    return alone(bag((0.13, 0.040, 0.112), base, art, seed, 0.26, 0.0006, 5, 5, 0.007, 0.30, 0.16, 0.6))


def friednoodles():
    return noodles("Mie Goreng", (196, 34, 28), (242, 206, 74), YELLOW, 7, "SPESIAL")


def soupnoodles():
    return noodles("Mie Kuah", (234, 186, 48), (52, 126, 62), (176, 24, 26), 8, "AYAM BAWANG")


def cupnoodles():
    r, high = 0.049, 0.112
    profile = [(0.74 * r, 0.0), (0.75 * r, 0.004), (0.98 * r, high - 0.010), (1.02 * r, high - 0.008), (1.03 * r, high - 0.004), (1.0 * r, high - 0.001), (0.0, high - 0.001)]
    few = [(0.74 * r, 0.0), (1.0 * r, high - 0.008), (1.03 * r, high - 0.001), (0.0, high - 0.001)]

    def art(p):
        p.fade((226, 78, 40), 0.3, 1.0, 0.7).band(WHITE, 0.0, 0.10).band(YELLOW, 0.10, 0.125)
        bowl(p, 0.0, 0.32, 0.30, (214, 92, 40))
        p.word("MIE CUP", 0, 0.80, 0.21, WHITE, COMIC, 0.92, DEEP).word("PEDAS", 0, 0.62, 0.09, YELLOW, PLAIN, 0.5)

    return alone(round_one(profile, few, (232, 230, 222), art, (0.004, high - 0.011), None, 9, 8, 0.5, 0.0, 1.0, 0.0007, 0.42))


def coffeebags():
    def art(p):
        p.fade((38, 20, 14), 0.0, 0.7, 0.8).plate((206, 160, 72), 0, 0.60, 0.38, 0.30, 0, 0.04).plate((46, 24, 16), 0, 0.60, 0.365, 0.285, 0, 0.035)
        beans(p, 0, 0.20, 0.32)
        p.word("Kopi", 0, 0.68, 0.17, (240, 204, 122), SCRIPT, 0.7).word("BUBUK TUBRUK", 0, 0.52, 0.045, CREAM, PLAIN, 0.62).lines(CREAM, 0, 0.90, 0.5, 2)

    return alone(bag((0.112, 0.058, 0.17), BROWN, art, 10, 0.44, 0.0006, 5, 6, 0.010, 0.42, 0.05, 0.8))


def teaboxes():
    def art(p):
        p.fade((90, 150, 74), 0.5, 1.0, 0.6).disc(CREAM, 0, 0.36, 0.36)
        leaf(p, -0.08, 0.37, 0.24, 0.9)
        leaf(p, 0.12, 0.33, 0.20, 0.2, (142, 182, 70))
        p.word("TEH", 0, 0.83, 0.20, YELLOW, WIDE, 0.8, (16, 60, 30)).word("MELATI", 0, 0.665, 0.075, WHITE, PLAIN, 0.6).lines(CREAM, 0, 0.06, 0.6, 1)

    return alone(carton((0.085, 0.060, 0.104), GREEN, art, 11, 0.40, side=lambda p: p.word("TEH", 0, 0.6, 0.18, YELLOW, WIDE, 0.8), top=lambda p: p.word("TEH", 0, 0.5, 0.4, YELLOW, WIDE, 0.7)))


def condensedmilk():
    def art(p):
        p.band(BLUE, 0, 0.24).band(YELLOW, 0.24, 0.27).band(BLUE, 0.90, 1.0)
        splash(p, 0.0, 0.36, 0.40, (252, 250, 240))
        p.word("Susu", 0, 0.72, 0.30, RED, SCRIPT, 0.8).word("KENTAL MANIS", 0, 0.12, 0.11, WHITE, PLAIN, 0.9)

    return alone(tin(0.0372, 0.084, (214, 224, 234), art, 12))


def sardines():
    def art(p):
        p.fade((150, 24, 22), 0.0, 0.5, 0.8).disc((236, 226, 196), 0, 0.42, 0.62, 0.34)
        fish(p, 0.0, 0.46, 0.50)
        chili(p, 0.12, 0.30, 0.22, 0.2)
        p.word("SARDEN", 0, 0.83, 0.18, YELLOW, TALL, 0.86, DEEP).word("SAUS TOMAT", 0, 0.12, 0.085, WHITE, PLAIN, 0.8)

    return alone(tin(0.0405, 0.108, RED, art, 13))


def soysauce():
    def art(p):
        p.band(RED, 0.0, 0.16).band(YELLOW, 0.16, 0.18).glow(ORANGE, 0, 0.45, 0.7, 0.6)
        leaf(p, -0.18, 0.36, 0.22, 0.5)
        beans(p, 0.12, 0.34, 0.28)
        p.word("KECAP", 0, 0.74, 0.24, YELLOW, TALL, 0.72, (96, 20, 12)).word("MANIS", 0, 0.08, 0.10, WHITE, PLAIN, 0.7)

    return alone(bottle(0.033, 0.238, (52, 26, 16), art, (RED, True), (0.14, 0.58), 14, 0.38, 0.66))


def chilisauce():
    def art(p):
        p.fade((250, 214, 90), 0.3, 1.0, 0.7).band((58, 126, 54), 0.0, 0.15)
        chili(p, -0.10, 0.42, 0.42, 0.7)
        chili(p, 0.16, 0.34, 0.36, 0.3, (214, 60, 30))
        p.word("SAMBAL", 0, 0.80, 0.20, RED, COMIC, 0.92, WHITE).word("ASLI PEDAS", 0, 0.07, 0.075, WHITE, PLAIN, 0.8)

    return alone(bottle(0.031, 0.222, (176, 30, 20), art, (GREEN, True), (0.14, 0.60), 15, 0.36, 0.68))


def cookingoil():
    def art(p):
        p.fade((250, 226, 110), 0.2, 1.0, 0.8).swing(GREEN, 0.26, 0.05, 1.0).swing(WHITE, 0.28, 0.05, 1.0, 0, 0.022)
        drop(p, 0.0, 0.44, 0.24, (242, 176, 30))
        p.word("MINYAK", 0, 0.83, 0.19, GREEN, WIDE, 0.92).word("GORENG", 0, 0.10, 0.11, WHITE, PLAIN, 0.8)

    return alone(bottle(0.046, 0.272, (226, 176, 44), art, (YELLOW, True), (0.16, 0.56), 16, 0.32, 0.66, 0.07))


def flour():
    def art(p):
        p.band(BLUE, 0.0, 0.17).band(BLUE, 0.90, 1.0).band(RED, 0.17, 0.185).glow((250, 232, 180), 0, 0.42, 0.5, 0.8)
        grain(p, 0.0, 0.22, 0.34)
        p.word("Tepung", 0, 0.76, 0.18, BLUE, SCRIPT, 0.86).word("TERIGU SERBAGUNA", 0, 0.62, 0.045, RED, PLAIN, 0.8).word("1 kg", 0, 0.085, 0.085, WHITE, WIDE, 0.4)

    return alone(bag((0.165, 0.098, 0.236), (232, 228, 216), art, 17, 0.62, 0.0008, 5, 9, 0.012, 0.30, 0.0, 0.8))


def sugar():
    def art(p):
        p.over((196, 172, 120), 0.45 * smooth(0.1, 0.5, noise(np.stack([p.u, p.v * 0, p.v], -1), 0.0022, 2)))
        p.plate(GREEN, 0, 0.56, 0.42, 0.38, 0, 0.05).plate((244, 240, 226), 0, 0.56, 0.395, 0.355, 0, 0.04)
        leaf(p, -0.17, 0.44, 0.19, 1.2)
        leaf(p, 0.17, 0.44, 0.19, 1.9)
        p.word("GULA", 0, 0.70, 0.17, GREEN, TALL, 0.66).word("PASIR", 0, 0.55, 0.09, RED, PLAIN, 0.5).word("1 kg", 0, 0.14, 0.07, GREEN, WIDE, 0.4)

    return alone(bag((0.145, 0.088, 0.205), (226, 212, 176), art, 18, 0.34, 0.0008, 5, 6, 0.010, 0.30, 0.0, 0.9))


# ------------------------------------------------------------------------------------------------ what a house needs


def shampoo():
    def art(p):
        p.fade((176, 138, 206), 0.0, 1.0, 0.9)
        blossom(p, 0.08, 0.40, 0.32, (224, 150, 196))
        blossom(p, -0.30, 0.22, 0.16, (240, 200, 224))
        p.word("Sampo", 0, 0.78, 0.17, VIOLET, SCRIPT, 0.86).lines(VIOLET, 0, 0.08, 0.6, 2)

    return alone(bottle(0.033, 0.195, (126, 82, 164), art, (WHITE, False), (0.12, 0.66), 19, 0.62, 0.78, 0.0, 0.62, wet=None, gloss=0.22))


def bodywash():
    def art(p):
        p.fade((206, 230, 170), 0.0, 1.0, 0.9)
        leaf(p, -0.12, 0.42, 0.30, 0.9)
        drop(p, 0.18, 0.36, 0.17, (150, 206, 190))
        p.word("SABUN CAIR", 0, 0.80, 0.12, GREEN, ROUND, 0.88).word("LIDAH BUAYA", 0, 0.68, 0.055, GREEN, PLAIN, 0.7).lines(GREEN, 0, 0.08, 0.6, 2)

    return alone(bottle(0.036, 0.205, (82, 154, 98), art, (GREEN, False), (0.12, 0.68), 20, 0.50, 0.80, 0.0, 0.60, wet=None, gloss=0.22))


def soapboxes():
    def art(p):
        p.fade((250, 214, 222), 0.3, 1.0, 0.8).swing(PINK, 0.34, 0.10, 1.0, 0.2)
        blossom(p, 0.30, 0.44, 0.13, (232, 90, 126))
        p.word("Sabun", -0.10, 0.66, 0.42, (178, 34, 74), SCRIPT, 0.66).word("WANGI MAWAR", -0.12, 0.16, 0.13, WHITE, PLAIN, 0.6)

    return alone(carton((0.092, 0.034, 0.058), (240, 170, 186), art, 21, 0.30, 0.0005, top=lambda p: p.word("Sabun", 0, 0.5, 0.7, (178, 34, 74), SCRIPT, 0.6)))


def detergent():
    def art(p):
        p.fade((60, 140, 206), 0.3, 1.0, 0.8).rays((120, 190, 230), 0, 0.42, 10, 0.35).swing(ORANGE, 0.22, 0.06, 0.8, 0.4).swing(YELLOW, 0.245, 0.06, 0.8, 0.4, 0.022)
        bubbles(p, 0.0, 0.42, 0.40, seed=4, count=22)
        p.word("DETERJEN", 0, 0.70, 0.15, WHITE, COMIC, 0.94, NAVY, 0.05).word("BERSIH CEMERLANG", 0, 0.57, 0.042, YELLOW, PLAIN, 0.8, turn=0.05).word("900 g", 0.28, 0.08, 0.055, WHITE, WIDE, 0.3)

    return alone(bag((0.20, 0.090, 0.265), BLUE, art, 22, 0.30, 0.0009, 5, 9, 0.014, 0.42, 0.06, 0.9))


def dishsoap():
    def art(p):
        p.fade((250, 236, 120), 0.0, 1.0, 0.8)
        fruit(p, -0.14, 0.42, 0.20, (232, 206, 50))
        bubbles(p, 0.1, 0.62, 0.28, seed=6, count=9)
        p.word("CUCI PIRING", 0, 0.82, 0.12, GREEN, ROUND, 0.92).word("JERUK NIPIS", 0, 0.12, 0.065, GREEN, PLAIN, 0.8)

    return alone(bottle(0.040, 0.222, (142, 186, 62), art, (YELLOW, False), (0.14, 0.64), 23, 0.34, 0.72, 0.05, 0.62, gloss=0.18))


def toothpaste():
    def art(p):
        p.fade(WHITE, 0.45, 1.0, 0.5).sloping(RED, 0.95, 0.9).sloping(WHITE, 1.02, 0.9, 0.07).over(BLUE, p.within(p.u - 0.30 * p.wide - 0.4 * p.v))
        star(p, 0.42, 0.55, 0.035, WHITE, 4)
        p.word("PASTA GIGI", -0.10, 0.55, 0.52, WHITE, WIDE, 0.62, DEEP)

    return alone(carton((0.185, 0.042, 0.040), (228, 234, 238), art, 24, 0.28, 0.0005, top=lambda p: p.sloping(RED, 0.9, 0.9).word("PASTA GIGI", -0.1, 0.5, 0.5, WHITE, WIDE, 0.6)))


def tissues():
    def art(p):
        p.fade((200, 228, 238), 0.0, 0.8, 0.9).swing(TEAL, 0.26, 0.08, 1.0, 0.1)
        leaf(p, 0.32, 0.52, 0.10, 0.8)
        leaf(p, 0.38, 0.40, 0.08, 0.1, (150, 190, 90))
        p.word("TISU", -0.08, 0.64, 0.36, TEAL, ROUND, 0.52).word("LEMBUT 250 LEMBAR", -0.02, 0.13, 0.11, WHITE, PLAIN, 0.8)

    return alone(bag((0.205, 0.105, 0.098), (238, 242, 242), art, 25, 0.30, 0.0008, 6, 9, 0.006, 0.22, 0.0, 0.7))


def nappies():
    def art(p):
        p.fade((226, 240, 246), 0.35, 0.9, 0.9).swing(YELLOW, 0.24, 0.05, 1.0, 0.0).swing(WHITE, 0.26, 0.05, 1.0, 0.0, 0.016)
        for x, y, r, paint in [(-0.32, 0.46, 0.07, YELLOW), (0.34, 0.52, 0.055, PINK), (0.24, 0.36, 0.045, WHITE), (-0.20, 0.33, 0.04, PINK)]:
            star(p, x, y, r, paint)
        # A little cloud with a face.
        for x, y, r in [(-0.12, 0.44, 0.10), (0.02, 0.48, 0.13), (0.14, 0.44, 0.09)]:
            p.disc(WHITE, x, y, r)
        p.disc(NAVY, -0.03, 0.465, 0.014).disc(NAVY, 0.06, 0.465, 0.014).disc(PINK, 0.015, 0.43, 0.022, 0.012)
        p.word("Popok Bayi", 0, 0.72, 0.13, (30, 110, 160), ROUND, 0.76, WHITE).word("M 34", 0.30, 0.10, 0.075, (30, 110, 160), WIDE, 0.3).lines(BROWN, -0.2, 0.12, 0.4, 3)

    return alone(bag((0.265, 0.130, 0.285), (126, 192, 218), art, 26, 0.36, 0.0011, 6, 9, 0.010, 0.18, 0.0, 0.8))


# ------------------------------------------------------------------------------------------------ what one drinks


def drink(name, liquid, base, second, ink, cap, seed, picture=None, font=TALL, high=0.226, waist=0.06, shoulder=0.60, wet=0.84, label=(0.36, 0.60)):
    def art(p):
        p.fade(tuple(min(1.25 * it + 10, 250) for it in base), 0.3, 1.0, 0.6).swing(second, 0.24, 0.08, 1.0, 0.1 * seed).swing(WHITE, 0.29, 0.08, 1.0, 0.1 * seed, 0.035)
        if picture:
            picture(p)
        p.word(name, 0, 0.62, 0.40, ink, font, 0.92, tuple(0.4 * it for it in base))

    return alone(bottle(0.0325, high, liquid, art, (cap, True), label, seed, 0.40, shoulder, waist, 1.0, 8, 0.0007, wet, 0.12))


def waterbottles():
    return drink("AIR MINUM", (176, 206, 218), (36, 104, 176), SKY, WHITE, (40, 110, 186), 31, lambda p: drop(p, 0.40, 0.55, 0.09, WHITE), PLAIN, label=(0.40, 0.60))


def icedtea():
    return drink("TEH MANIS", (150, 74, 22), (52, 128, 60), YELLOW, WHITE, (52, 128, 60), 32, lambda p: leaf(p, 0.36, 0.28, 0.13, 0.7), ROUND)


def cola():
    return drink("KOLA", (44, 18, 12), (184, 24, 28), (110, 10, 16), WHITE, (184, 24, 28), 33, None, SCRIPT, waist=0.12)


def orangesoda():
    return drink("JERUK", (240, 130, 24), (34, 92, 158), ORANGE, WHITE, (232, 110, 24), 34, lambda p: fruit(p, 0.36, 0.34, 0.11), COMIC, waist=0.12)


def limesoda():
    return drink("LIMAU", (186, 206, 130), (30, 128, 74), YELLOW, WHITE, (30, 128, 74), 35, lambda p: fruit(p, 0.36, 0.34, 0.11, (214, 214, 60)), COMIC, waist=0.12)


def cans():
    r, high = 0.0330, 0.122
    profile = [(0.78 * r, 0.0), (0.80 * r, 0.003), (r, 0.012), (r, high - 0.012), (0.84 * r, high - 0.003), (0.86 * r, high - 0.001), (0.84 * r, high), (0.79 * r, high), (0.77 * r, high - 0.004), (0.0, high - 0.004)]
    few = [(0.84 * r, 0.0), (1.01 * r, 0.012), (1.01 * r, high - 0.012), (0.85 * r, high), (0.0, high - 0.002)]

    def art(p):
        p.fade((230, 70, 40), 0.3, 1.0, 0.6).rays((120, 12, 18), 0.0, 0.15, 14, 0.35).swing(YELLOW, 0.20, 0.06, 1.0, 0.2, 0.03)
        p.word("SODA", 0, 0.62, 0.30, WHITE, COMIC, 0.90, DEEP, 0.10).word("GEMBIRA", 0, 0.38, 0.08, YELLOW, PLAIN, 0.7, turn=0.10)
        bubbles(p, 0, 0.80, 0.40, YELLOW, 7, 10)

    return alone(round_one(profile, few, STEEL, art, (0.012, high - 0.012), None, 36, 8, 0.26, 0.85, 1.0, 0.0007, 0.24))


def energycans():
    r, high = 0.0265, 0.135
    profile = [(0.78 * r, 0.0), (0.80 * r, 0.003), (r, 0.010), (r, high - 0.010), (0.84 * r, high - 0.002), (0.86 * r, high - 0.001), (0.84 * r, high), (0.79 * r, high), (0.77 * r, high - 0.004), (0.0, high - 0.004)]
    few = [(0.84 * r, 0.0), (1.01 * r, 0.010), (1.01 * r, high - 0.010), (0.85 * r, high), (0.0, high - 0.002)]

    def art(p):
        p.fade((40, 44, 52), 0.2, 1.0, 0.8).sloping((44, 168, 96), 0.42, 0.9, 0.10).sloping((44, 168, 96), 0.28, 0.9, 0.04)
        p.word("TENAGA", 0, 0.72, 0.17, (70, 212, 124), WIDE, 0.94, turn=0.16).word("KUAT", 0, 0.20, 0.10, WHITE, PLAIN, 0.6)

    return alone(round_one(profile, few, STEEL, art, (0.010, high - 0.010), None, 37, 8, 0.26, 0.85, 1.0, 0.0006, 0.24))


def juiceboxes():
    def art(p):
        p.fade((252, 224, 130), 0.4, 1.0, 0.8).swing(ORANGE, 0.24, 0.06, 1.0, 0.3)
        fruit(p, -0.08, 0.40, 0.26)
        p.word("Sari Jeruk", 0, 0.80, 0.17, (178, 60, 14), SCRIPT, 0.90).word("250 ml", 0, 0.08, 0.07, WHITE, PLAIN, 0.6)

    return alone(carton((0.062, 0.042, 0.116), (246, 180, 62), art, 38, 0.30, 0.0005, side=lambda p: p.word("SARI JERUK", 0, 0.7, 0.08, (178, 60, 14), PLAIN, 0.8)))


def milkboxes():
    """A carton whose top is folded to a gable."""
    wide, high, wall = 0.070, 0.232, 0.185

    def art(p):
        p.fade((206, 226, 240), 0.5, 1.0, 0.7).swing((70, 146, 70), 0.20, 0.03, 1.0, 0.3).swing((112, 180, 80), 0.24, 0.03, 1.2, 0.6, 0.05)
        splash(p, 0.0, 0.42, 0.40)
        p.word("Susu", 0, 0.76, 0.20, BLUE, SCRIPT, 0.86).word("SEGAR", 0, 0.60, 0.065, RED, PLAIN, 0.6).word("1 L", 0.24, 0.07, 0.07, WHITE, WIDE, 0.3)

    at, faces, colour, rough, metal, (low, plain) = carton((wide, wide, wall), (236, 240, 244), art, 39, 0.34, side=lambda p: p.word("SUSU", 0, 0.7, 0.10, BLUE, PLAIN, 0.8).band((70, 146, 70), 0, 0.2))
    # Its lid rises from the front and from the back to a ridge that stands up.
    u, v = grid(100, 90)
    half, ridge = wide / 2, high - 0.018
    slope = np.stack([(u - 0.5) * wide, -half * (1 - np.minimum(v / 0.78, 1)) - 0.0015, wall + np.where(v < 0.78, v / 0.78 * (ridge - wall), ridge - wall + (v - 0.78) / 0.22 * 0.018)], -1)
    p = Print((u - 0.5) * wide, v * 0.07, wide, 0.07, (36, 96, 168), 40)
    p.word("SUSU", 0, 0.36, 0.34, WHITE, PLAIN, 0.7).over((226, 232, 238), smooth(0.77, 0.79, v))
    sides = np.array([[-half, -half, wall], [half, -half, wall], [half, half, wall], [-half, half, wall], [-half, 0, ridge], [half, 0, ridge], [-half, 0, high], [half, 0, high]])
    model = Fine()
    model.add(at, faces, np.clip(colour, 0, 250), rough, metal, (low[:12], plain[:6]))
    model.add(slope.reshape(-1, 3), net(*u.shape), p.colour.reshape(-1, 3), 0.34, 0.0, (sides, np.array([[0, 1, 5], [0, 5, 4], [4, 5, 7], [4, 7, 6]])))
    # Both of its sides fold inwards.
    for x, order in ((-half, (3, 0, 4)), (half, (1, 2, 5))):
        s, t = grid(40, 40)
        a, b, c = (sides[it] for it in order)
        fold = (a + s[..., None] * (b - a)) * (1 - t[..., None]) + t[..., None] * c
        fold[..., 0] -= np.sign(x) * 0.012 * np.sin(np.pi * t) * np.sin(np.pi * s)
        model.add(fold.reshape(-1, 3), net(*s.shape), (30, 80, 144), 0.36, 0.0, (np.stack([a, b, c]), np.array([[0, 1, 2]])))
    return model


# ------------------------------------------------------------------------------------------------ medicine


def medicine(name, about, size, base, second, ink, seed, picture):
    def art(p):
        p.fade(WHITE, 0.0, 1.0, 0.35).over(second, p.within(-0.22 * p.wide - 0.25 * (p.v - 0.5 * p.high) - p.u)).over(tuple(0.6 * 250 + 0.4 * it for it in second), p.within(0.018 * p.wide - np.abs(-0.205 * p.wide - 0.25 * (p.v - 0.5 * p.high) - p.u)))
        picture(p)
        p.word(name, 0.13, 0.68, 0.30, ink, WIDE, 0.62).word(about, 0.13, 0.42, 0.11, BLACK, PLAIN, 0.56).lines(BLACK, 0.10, 0.22, 0.5, 2, 0.07)

    return alone(carton(size, base, art, seed, 0.36, 0.0005, side=lambda p: p.band(second, 0, 0.3).word(name, 0, 0.65, 0.3, ink, WIDE, 0.85), top=lambda p: p.word(name, 0, 0.5, 0.5, ink, WIDE, 0.6)))


def stomachpills():
    return medicine("LAMBUNG", "10 tablet kunyah", (0.112, 0.044, 0.055), (228, 238, 228), GREEN, GREEN, 41, lambda p: leaf(p, -0.36, 0.55, 0.09, 0.7, WHITE))


def feverpills():
    return medicine("DEMAM", "Turunkan panas", (0.098, 0.040, 0.062), (226, 234, 242), BLUE, BLUE, 42, lambda p: capsule(p, -0.37, 0.55, 0.09, RED, WHITE))


def flupills():
    return medicine("FLU & BATUK", "Siang dan malam", (0.120, 0.050, 0.046), (240, 236, 228), ORANGE, (190, 60, 20), 43, lambda p: cross(p, -0.38, 0.55, 0.055, WHITE))


def allergypills():
    return medicine("ALERGI", "Sekali sehari", (0.088, 0.038, 0.070), (236, 232, 242), VIOLET, VIOLET, 44, lambda p: blossom(p, -0.36, 0.55, 0.09, (232, 214, 244)))


def plasters():
    def art(p):
        p.fade((250, 230, 210), 0.3, 1.0, 0.7).band(RED, 0.0, 0.22)
        for x, y, turn in [(-0.06, 0.48, 0.7), (0.10, 0.44, -0.6)]:
            p.plate((150, 104, 70), x + 0.01, y - 0.01, 0.36, 0.095, turn, 0.09, 0.5).plate((222, 176, 134), x, y, 0.36, 0.095, turn, 0.09).plate((240, 210, 178), x, y, 0.12, 0.095, turn)
        p.word("PLESTER", 0, 0.85, 0.16, RED, ROUND, 0.92).word("100 lembar", 0, 0.105, 0.075, WHITE, PLAIN, 0.8)

    return alone(carton((0.075, 0.030, 0.100), (240, 214, 186), art, 45, 0.36, 0.0005))


def masks():
    def art(p):
        p.fade((150, 200, 226), 0.0, 1.0, 0.7).plate(WHITE, 0.22, 0.48, 0.20, 0.13, 0, 0.03).plate((150, 196, 220), 0.22, 0.48, 0.19, 0.12, 0, 0.03)
        for row in (-0.06, 0.0, 0.06):
            p.plate((110, 164, 194), 0.22, 0.48 + 2 * row, 0.19, 0.004)
        p.ring(WHITE, 0.02, 0.48, 0.055, 0.010).ring(WHITE, 0.42, 0.48, 0.055, 0.010)
        p.word("MASKER", -0.24, 0.66, 0.24, NAVY, WIDE, 0.44).word("3 lapis, 50 buah", -0.24, 0.40, 0.10, NAVY, PLAIN, 0.40).lines(NAVY, -0.24, 0.24, 0.36, 2, 0.06)

    return alone(carton((0.190, 0.098, 0.080), (214, 232, 242), art, 46, 0.40, side=lambda p: p.word("MASKER", 0, 0.55, 0.3, NAVY, WIDE, 0.8), top=lambda p: p.word("MASKER", 0, 0.5, 0.3, NAVY, WIDE, 0.5)))


def syrup():
    def art(p):
        p.fade((250, 214, 220), 0.4, 1.0, 0.8).swing(DEEP, 0.22, 0.05, 1.0, 0.1)
        for x, y in [(-0.14, 0.36), (0.12, 0.33), (0.02, 0.44)]:
            p.disc((150, 14, 34), x, y, 0.13).glow((250, 150, 160), x - 0.04, y + 0.03, 0.09, 0.9)
        p.word("SIRUP", 0, 0.80, 0.18, (170, 18, 44), ROUND, 0.90).word("BATUK ANAK", 0, 0.64, 0.06, BLACK, PLAIN, 0.8).word("60 ml", 0, 0.08, 0.06, WHITE, PLAIN, 0.6)

    return alone(carton((0.060, 0.048, 0.136), (244, 188, 198), art, 47, 0.34, 0.0005, side=lambda p: p.word("SIRUP", 0, 0.7, 0.10, (170, 18, 44), ROUND, 0.8)))


def vitamins():
    def art(p):
        p.fade((250, 214, 90), 0.2, 1.0, 0.8).rays(WHITE, 0, 0.36, 12, 0.35)
        fruit(p, -0.05, 0.36, 0.22)
        p.word("VITAMIN C", 0, 0.82, 0.18, (196, 70, 10), WIDE, 0.94).lines(BROWN, 0, 0.08, 0.6, 1)

    return alone(bottle(0.0265, 0.105, (232, 232, 228), art, (WHITE, True), (0.12, 0.72), 48, 0.72, 0.78, step=0.0005, wet=None, gloss=0.34))


def babymilk():
    def art(p):
        p.fade((150, 196, 226), 0.2, 0.9, 0.9).swing(WHITE, 0.30, 0.05, 1.0, 0.2).swing(YELLOW, 0.33, 0.05, 1.0, 0.2, 0.02)
        splash(p, -0.06, 0.30, 0.30)
        star(p, 0.30, 0.52, 0.08)
        star(p, -0.34, 0.50, 0.05)
        p.word("Susu Bayi", 0, 0.74, 0.20, BLUE, ROUND, 0.92, WHITE).word("0 - 6 BULAN", 0, 0.10, 0.075, BLUE, PLAIN, 0.7).badge(RED, 0.36, 0.20, 0.09, "1")

    return alone(tin(0.0625, 0.165, (226, 234, 240), art, 49, 9, (232, 206, 120), 0.0009))


def cotton():
    def art(p):
        p.fade((226, 238, 244), 0.2, 0.9, 0.9).band(TEAL, 0.0, 0.18)
        for x, y, r in [(-0.12, 0.40, 0.14), (0.06, 0.44, 0.17), (0.20, 0.37, 0.12), (0.02, 0.33, 0.14)]:
            p.disc((214, 222, 226), x, y, r).glow(WHITE, x - 0.03, y + 0.02, 1.1 * r, 1.0)
        p.word("KAPAS", 0, 0.74, 0.17, TEAL, ROUND, 0.86).word("LEMBUT & STERIL", 0, 0.085, 0.05, WHITE, PLAIN, 0.8)

    return alone(bag((0.155, 0.078, 0.185), (200, 222, 230), art, 50, 0.34, 0.0008, 5, 6, 0.008, 0.30, 0.0, 0.8))


def alcohol():
    def art(p):
        p.over(WHITE, 0.9 * np.ones(p.u.shape)).band(RED, 0.72, 1.0).band(RED, 0.0, 0.06)
        cross(p, 0.0, 0.52, 0.10, RED)
        p.word("ALKOHOL", 0, 0.86, 0.15, WHITE, WIDE, 0.94).word("70 %", 0, 0.30, 0.13, RED, WIDE, 0.6).lines(BLACK, 0, 0.17, 0.7, 2, 0.045)

    return alone(bottle(0.0285, 0.168, (190, 208, 214), art, (WHITE, True), (0.12, 0.60), 51, 0.42, 0.70, step=0.0006))


def herbs():
    def art(p):
        p.fade((150, 170, 70), 0.3, 1.0, 0.7).disc((240, 226, 170), 0, 0.37, 0.34)
        for turn, paint in [(0.5, LEAF), (1.55, (66, 126, 52)), (2.6, LEAF)]:
            leaf(p, 0.18 * np.cos(turn), 0.35 + 0.10 * np.sin(turn), 0.20, turn, paint)
        p.word("JAMU", 0, 0.82, 0.18, YELLOW, SCRIPT, 0.84, (40, 50, 16)).word("MASUK ANGIN", 0, 0.68, 0.055, CREAM, PLAIN, 0.8).lines(CREAM, 0, 0.09, 0.6, 2)

    return alone(carton((0.084, 0.048, 0.140), (84, 108, 40), art, 52, 0.38, 0.0006))


# ------------------------------------------------------------------------------------------------ what one builds with


def paints(name, about, base, swatch, seed, thick, high, big):
    def art(p):
        p.fade(tuple(1.15 * it for it in base), 0.3, 1.0, 0.6)
        # A stroke of a brush in the colour that is in it.
        s, t = (it / (0.42 * p.wide) for it in p.local(0, 0.34, 0.12))
        edge = 0.50 + 0.06 * np.sin(17 * s) + 0.05 * np.sin(41 * s + 2)
        streaks = 0.88 + 0.16 * np.sin(38 * t + 3 * np.sin(2 * s))
        p.over(np.asarray(swatch, np.float32) * streaks[..., None], p.within((edge - np.abs(t)) * 0.42 * p.wide * 0.5) * p.within((1 - np.abs(s) + 0.10 * np.sin(23 * t)) * 0.42 * p.wide))
        p.word(name, 0, 0.77, 0.20, WHITE, TALL, 0.92, tuple(0.4 * it for it in base)).word(about, 0, 0.60, 0.06, YELLOW, PLAIN, 0.8).badge(BLACK, 0.34, 0.12, 0.10, "5 kg" if big else "1 kg").lines(WHITE, -0.2, 0.10, 0.4, 2)

    return pail(thick, high, base, art, seed) if big else tin(thick, high, base, art, seed, 9, step=0.0009)


def wire(model, thick, z, seed):
    """The handle of a bucket hangs down in front of it."""
    turn = np.linspace(-1.45, 1.45, 11)
    line = [((thick + 0.004) * np.sin(it), -(thick + 0.006) * np.cos(it), z - 0.075 * np.cos(it) ** 0.6) for it in turn]
    put(model, bar(line, 0.0016, few=3, far=0.05, step=0.0009), STEEL, 0.35, 0.8, seed, dirty=0.1)
    return model


def wallpaint():
    return wire(alone(paints("CAT TEMBOK", "PUTIH BERSIH", (34, 92, 160), (238, 236, 226), 61, 0.110, 0.262, True)), 0.110, 0.222, 4)


def redpaint():
    return wire(alone(paints("CAT KAYU", "MERAH BATA", (190, 104, 34), (150, 34, 28), 62, 0.083, 0.188, False)), 0.082, 0.176, 5)


def greenpaint():
    return wire(alone(paints("CAT BESI", "HIJAU DAUN", (44, 58, 62), (40, 122, 66), 63, 0.083, 0.188, False)), 0.082, 0.176, 6)


def varnish():
    return alone(paints("VERNIS", "KILAP TAHAN LAMA", (84, 44, 22), (206, 132, 44), 64, 0.0525, 0.118, False))


def hardware(name, about, size, base, second, ink, seed, picture, gloss=0.62):
    def art(p):
        p.over((150, 116, 76), 0.20 * smooth(0.1, 0.8, noise(np.stack([p.u, p.v * 0, p.v], -1), (0.004, 1, 0.0009), seed))).band(second, 0.0, 0.20)
        picture(p)
        p.word(name, -0.12, 0.72, 0.30, ink, TALL, 0.60).word(about, -0.12, 0.42, 0.12, BLACK, PLAIN, 0.54)

    return alone(carton(size, base, art, seed, gloss, 0.0006, side=lambda p: p.band(second, 0, 0.2).word(name, 0, 0.6, 0.3, ink, TALL, 0.7), top=lambda p: p.word(name, 0, 0.5, 0.4, ink, TALL, 0.5)))


def nails():
    def picture(p):
        for x, turn in [(0.24, 1.2), (0.32, 1.45), (0.40, 1.7)]:
            p.plate((112, 118, 124), x, 0.58, 0.15, 0.010, turn).plate((150, 156, 162), x + 0.15 * np.cos(turn), 0.58 + 0.15 * np.sin(turn) * p.wide / p.high, 0.010, 0.030, turn)

    return hardware("PAKU", "5 cm / 1 kg", (0.120, 0.088, 0.070), KRAFT, RED, RED, 65, picture)


def screws():
    def picture(p):
        for x in (0.24, 0.33, 0.42):
            p.plate((110, 116, 122), x, 0.55, 0.011, 0.17).plate((146, 152, 158), x, 0.55 + 0.17 * p.wide / p.high, 0.034, 0.012)
            for step in range(7):
                p.plate((176, 182, 188), x, 0.30 + 0.07 * step, 0.018, 0.005, 0.3)

    return hardware("SEKRUP", "3 x 25 mm", (0.140, 0.088, 0.088), (184, 150, 106), BLUE, BLUE, 66, picture)


def glue():
    def art(p):
        p.fade((250, 232, 150), 0.0, 1.0, 0.8).band(RED, 0.70, 1.0).plate(TAN, 0, 0.36, 0.34, 0.09, 0.3).plate((170, 118, 62), 0, 0.27, 0.34, 0.09, -0.3)
        p.word("LEM KAYU", 0, 0.85, 0.15, WHITE, TALL, 0.92).word("KUAT", 0, 0.08, 0.08, RED, PLAIN, 0.6)

    return alone(bottle(0.0300, 0.172, (230, 226, 210), art, (RED, True), (0.12, 0.66), 67, 0.34, 0.74, step=0.0006, wet=None, gloss=0.40))


def bulbs():
    def art(p):
        p.fade((250, 214, 70), 0.0, 0.8, 0.9).rays(WHITE, 0, 0.44, 12, 0.45).glow(WHITE, 0, 0.44, 0.42, 0.9)
        p.disc((244, 240, 224), 0, 0.46, 0.24).ring((190, 170, 110), 0, 0.46, 0.24, 0.012).plate((236, 232, 214), 0, 0.285, 0.13, 0.07, 0, 0.03).plate((130, 136, 142), 0, 0.215, 0.085, 0.045)
        p.word("LAMPU LED", 0, 0.86, 0.14, BLUE, WIDE, 0.94).word("12 W", 0.28, 0.10, 0.10, BLUE, WIDE, 0.36)

    return alone(carton((0.072, 0.072, 0.126), (240, 236, 214), art, 68, 0.36, 0.0005, side=lambda p: p.word("12 W", 0, 0.6, 0.12, BLUE, WIDE, 0.7).band(YELLOW, 0, 0.3)))


def sockets():
    def art(p):
        p.fade((206, 220, 232), 0.3, 1.0, 0.7).band(BLUE, 0.0, 0.18).plate((170, 176, 180), 0.16, 0.50, 0.24, 0.24, 0, 0.03).plate((246, 246, 242), 0.15, 0.51, 0.235, 0.235, 0, 0.03).disc((214, 216, 214), 0.15, 0.51, 0.165)
        p.disc(BLACK, 0.085, 0.51, 0.022).disc(BLACK, 0.215, 0.51, 0.022)
        p.word("STOP", -0.29, 0.62, 0.16, BLUE, TALL, 0.32).word("KONTAK", -0.29, 0.44, 0.14, BLUE, TALL, 0.34)

    return alone(carton((0.095, 0.058, 0.095), (228, 234, 238), art, 69, 0.38, 0.0005))


def drillbox():
    def art(p):
        p.fade((40, 130, 130), 0.2, 1.0, 0.7).sloping(ORANGE, 0.30, 0.28).sloping(WHITE, 0.32, 0.28, 0.02)
        dark = (36, 38, 42)
        # A drill, seen from the side.
        p.plate(ORANGE, 0.10, 0.52, 0.16, 0.055, 0, 0.03).plate(dark, 0.27, 0.52, 0.035, 0.038, 0, 0.01).plate(STEEL, 0.36, 0.52, 0.065, 0.008).plate(dark, 0.02, 0.33, 0.036, 0.11, 0.18, 0.02).plate(dark, 0.03, 0.20, 0.075, 0.030, 0, 0.015).plate(dark, 0.0, 0.52, 0.035, 0.057, 0, 0.02)
        p.word("BOR LISTRIK", -0.02, 0.84, 0.17, WHITE, TALL, 0.80, (10, 50, 52)).word("550 W", -0.32, 0.12, 0.09, WHITE, WIDE, 0.28)

    return alone(carton((0.255, 0.095, 0.205), TEAL, art, 70, 0.40, 0.0009, side=lambda p: p.word("BOR", 0, 0.7, 0.2, WHITE, TALL, 0.8), top=lambda p: p.word("BOR LISTRIK", 0, 0.5, 0.5, WHITE, TALL, 0.6)))


def coil(radius, thick, layers, wide, paint, seed, few):
    """A cable or a hose that was wound up and tied together. It lies flat."""
    model = Fine()
    for layer in range(layers):
        for turn in range(wide):
            r = radius - 1.9 * thick * turn - 0.4 * thick * (layer % 2)
            z = (1 + 1.8 * layer) * thick
            ring = [(r * np.cos(it), r * np.sin(it), z + 0.12 * thick * np.sin(3 * it + layer + turn)) for it in np.linspace(0, 2 * np.pi, 12, endpoint=False)]
            seen = turn == 0 or layer == layers - 1
            put(model, bar(ring, thick, few=few, far=0.05, step=0.0016, closed=True), paint, 0.42, 0.0, seed + 7 * layer + turn, drawn=seen, dirty=0.08)
    high = 2 * thick + 1.8 * thick * (layers - 1)
    for way in (0.6, 2.7, 4.8):
        out = np.array([np.cos(way), np.sin(way), 0])
        inner, outer = radius - 1.9 * thick * (wide - 1) - 1.3 * thick, radius + 1.2 * thick
        ring = [(*(inner * out)[:2], -0.0004), (*(outer * out)[:2], 0.001), (*(outer * out)[:2], high + 0.0005), (*(inner * out)[:2], high + 0.0005)]
        put(model, bar(ring, 0.0014, few=3, far=0.05, step=0.0009, closed=True), (226, 226, 220), 0.5, 0.0, seed + 50, drawn=False)
    return model


def cables():
    return coil(0.098, 0.0036, 6, 4, (190, 74, 30), 71, 4)


def blackcables():
    return coil(0.098, 0.0036, 6, 4, (36, 38, 42), 72, 4)


def hoses():
    return coil(0.150, 0.0100, 4, 3, (52, 122, 66), 73, 5)


# ------------------------------------------------------------------------------------------------ a kiosk


def crackerjar():
    return alone(jar(0.083, 0.250, [(236, 190, 110), (246, 214, 150), (222, 164, 82)], RED, 81, 0.022))


def sweetjar():
    return alone(jar(0.083, 0.250, [(206, 40, 44), (240, 196, 60), (52, 150, 90), (60, 120, 200), (232, 120, 160), (240, 240, 232)], (40, 90, 170), 82, 0.013))


def peanutjar():
    return alone(jar(0.083, 0.250, [(150, 88, 44), (178, 112, 58), (120, 66, 32)], (52, 130, 70), 83, 0.011))


def sachets(name, base, second, ink, seed, picture):
    """Six small bags in one strip, as they hang in every kiosk."""
    model = Fine()
    wide, high, count = 0.066, 0.078, 6

    def art(p):
        p.fade(tuple(1.2 * it for it in base), 0.3, 1.0, 0.6).sloping(second, 0.40, 0.25)
        picture(p)
        p.word(name, 0, 0.72, 0.22, ink, ROUND, 0.90, tuple(0.4 * it for it in base))

    for one in range(count):
        at, faces, colour, rough, metal, (low, plain) = bag((wide, 0.010, high), base, art, seed + one, 0.24, 0.0005, 3, 5, 0.006, 0.4, 0.22, 0.45)
        lift, sway = np.array([0, 0, one * high]), 0.0035 * np.sin(1.3 * one + seed)
        model.add(at + lift + [0, sway, 0], faces, np.clip(colour, 0, 250), rough, metal, (low + lift + [0, sway, 0], plain))
    return model


def coffeesachets():
    return sachets("KOPI", (120, 30, 24), (240, 200, 90), WHITE, 84, lambda p: beans(p, 0.1, 0.24, 0.24))


def shampoosachets():
    return sachets("SAMPO", (40, 104, 170), (220, 236, 244), WHITE, 85, lambda p: bubbles(p, 0.1, 0.24, 0.26, SKY, 9, 9))


def cigarettes():
    def art(p):
        p.band((176, 24, 30), 0.52, 1.0).band((206, 166, 84), 0.50, 0.52).band((206, 166, 84), 0.05, 0.065).disc((206, 166, 84), 0, 0.75, 0.24).disc((176, 24, 30), 0, 0.75, 0.21)
        star(p, 0, 0.75, 0.15, (232, 200, 120))
        p.word("KRETEK", 0, 0.36, 0.13, (150, 20, 26), WIDE, 0.88).word("12", 0, 0.18, 0.10, BLACK, PLAIN, 0.3)

    return alone(carton((0.055, 0.022, 0.088), (238, 234, 222), art, 86, 0.26, 0.0004, top=lambda p: p.over((176, 24, 30), np.ones(p.u.shape))))


# ------------------------------------------------------------------------------------------------ clothes


def folded(wide, deep, high, colour, seed, pattern=None, step=0.0016):
    """A folded piece of cloth: thick at its front, where its fold is, and soft at its corners."""
    x, y = wide / 2, deep / 2

    def shape(a, b, fine):
        # `a` goes from the left to the right, `b` from the foot over the front to the back of its top.
        turn = np.clip(b / 0.45, 0, 1) * np.pi
        back = np.clip((b - 0.45) / 0.55, 0, 1)
        p = (2 * a - 1) * x * (1 - 0.02 * np.abs(np.sin(9 * b + seed)))
        q = np.where(b < 0.45, -y + 0.5 * high * (1 - np.sin(turn)), -y + 0.5 * high + back * (deep - 0.5 * high))
        r = np.where(b < 0.45, 0.5 * high * (1 - np.cos(turn)), high)
        r = r * (1 - 0.12 * np.abs(2 * a - 1) ** 6)
        at = np.stack([p, q, r], -1)
        if fine:
            at[..., 1] -= 0.0020 * clouds(at, (0.11, 0.05, 0.012), 3, seed)
            at[..., 2] += 0.0022 * clouds(at, (0.10, 0.10, 0.05), 3, seed + 1) * (b > 0.2)
            # A second fold shows in its front.
            at[..., 1] += 0.0032 * np.exp(-(((r - 0.48 * high) / 0.0016) ** 2)) * (b < 0.45)
        return at

    a, b = grid(int(wide / step), int((1.57 * high + deep) / step))
    at = shape(a, b, True).reshape(-1, 3)
    weave = noise(at, (0.0036, 0.0036, 0.0024), seed)
    paint = np.asarray(colour, np.float32) * (1 + 0.05 * weave + 0.05 * clouds(at, 0.05, 3, seed))[:, None]
    u, v = (a.ravel() - 0.5) * wide, b.ravel() * (1.57 * high + deep)
    if pattern == "batik":
        cell = 0.044
        p, q = (u / cell) % 1 - 0.5, (v / cell + 0.5 * np.floor(u / cell)) % 1 - 0.5
        ring, turn = np.hypot(p, q), np.arctan2(q, p)
        motif = smooth(0.03, -0.03, np.abs(ring - 0.28 - 0.07 * np.cos(6 * turn)) - 0.035) + smooth(0.12, 0.09, ring) + smooth(0.03, -0.03, np.abs(ring - 0.45) - 0.02)
        paint = mixed(paint, (226, 188, 120), 0.85 * np.clip(motif, 0, 1))
    elif pattern == "stripes":
        paint = mixed(paint, (232, 230, 222), 0.85 * smooth(-0.15, 0.15, np.sin(u / 0.0032)))
    elif pattern == "checks":
        line = np.maximum(smooth(0.72, 0.86, np.sin(u / 0.0052)), smooth(0.72, 0.86, np.sin(v / 0.0052)))
        paint = mixed(paint, (236, 232, 220), 0.7 * line)
    # The dark gap below it, and the one between both layers of its front.
    gap = np.exp(-((at[:, 2] / (0.10 * high)) ** 2)) + 0.75 * np.exp(-(((at[:, 2] - 0.48 * high) / 0.0014) ** 2)) * (b.ravel() < 0.45)
    paint = paint * (1 - 0.80 * np.clip(gap, 0, 1))[:, None]
    around = np.array([0.0, 0.14, 0.31, 0.45, 1.0])
    p, q = np.meshgrid(np.linspace(0, 1, 3), around, indexing="xy")
    points, faces, paints, low, plain = [at], [net(*a.shape)], [paint], [shape(p, q, False).reshape(-1, 3)], [net(5, 3)]
    # One sees the edges of all its layers at its sides and at its back.
    grain = 0.9 * step
    for side in (0.0, 1.0):
        s, t = grid(int(deep / grain), max(int(high / (0.5 * grain)), 12))
        if side == 1.0:
            s = 1 - s
        # From the back to the front, and from its foot to its top, both along its outline.
        near = np.clip((s * deep - deep + 0.5 * high) / (0.5 * high), 0, 1)
        half = np.sqrt(np.clip(1 - near**2, 0, 1))
        r = 0.5 * high * (1 + (2 * t - 1) * half) * 0.88
        q = y - s * deep
        p = np.full(s.shape, (2 * side - 1) * x) * (1 - 0.012 * np.abs(2 * t - 1))
        own = np.stack([p, q, r], -1).reshape(-1, 3)
        points.append(own + np.stack([(2 * side - 1) * 0.0016 * clouds(own, (0.05, 0.05, 0.004), 3, seed + 5), 0 * own[:, 0], 0 * own[:, 0]], 1))
        faces.append(net(*s.shape))
        paints.append(layers(own, t.ravel(), colour, seed))
        ring = shape(np.full(5, side), around, False)
        low.append(np.concatenate([ring, [[ring[-1][0], ring[-1][1], 0.0]]]))
        fan = np.array([[0, it, it + 1] for it in range(1, 5)])
        plain.append(fan if side == 0.0 else fan[:, ::-1])
    s, t = grid(int(wide / grain), max(int(high / (0.5 * grain)), 12))
    own = np.stack([(1 - 2 * s) * x, np.full(s.shape, y), t * high * (1 - 0.12 * np.abs(2 * s - 1) ** 6)], -1).reshape(-1, 3)
    points.append(own)
    faces.append(net(*s.shape))
    paints.append(layers(own, t.ravel(), colour, seed + 1))
    low.append(np.array([[x, y, 0.0], [-x, y, 0.0], [-x, y, 0.88 * high], [x, y, 0.88 * high]]))
    plain.append(np.array([[0, 1, 2], [0, 2, 3]]))
    (at, faces), few = together(points, faces), together(low, plain)
    return at, faces, np.concatenate(paints), np.full(len(at), 0.92), np.zeros(len(at)), few


def layers(at, up, colour, seed, count=6):
    """The colour of the edges of a folded cloth: one layer above the other, with a dark gap between them."""
    wavy = up * count + 0.22 * clouds(at, (0.05, 0.05, 0.02), 3, seed + 7)
    gap = np.abs((wavy + 0.5) % 1 - 0.5) * 2
    weave = noise(at, (0.003, 0.003, 0.0012), seed + 8)
    return np.asarray(colour, np.float32) * (0.90 * (1 - 0.72 * smooth(0.42, 0.0, gap)) * (1 - 0.5 * smooth(0.10, 0.0, up)) * (1 + 0.07 * weave))[:, None]


def together(points, faces):
    """Several nets as one."""
    starts = np.cumsum([0] + [len(it) for it in points[:-1]])
    return np.concatenate(points), np.concatenate([it + start for it, start in zip(faces, starts)])


def pile(pieces, seed):
    """Folded things on top of each other: how wide, how deep and how high each is, its colour and its pattern."""
    model, dice, z = Fine(), np.random.default_rng(seed), 0.0
    for number, (wide, deep, high, colour, pattern) in enumerate(pieces):
        at, faces, paint, rough, metal, (low, plain) = folded(wide, deep, high, colour, seed + number, pattern)
        turn = dice.uniform(-0.03, 0.03)
        spin = np.array([[np.cos(turn), np.sin(turn), 0], [-np.sin(turn), np.cos(turn), 0], [0, 0, 1.0]])
        place = np.array([dice.uniform(-0.004, 0.004), dice.uniform(-0.004, 0.004), z])
        model.add(at @ spin + place, faces, np.clip(paint, 0, 250), rough, metal, (low @ spin + place, plain))
        z += 0.94 * high
    return model


def foldedshirts():
    """Three in white, for the shop to dye."""
    return pile([(0.250, 0.300, 0.038, (222, 222, 220), None)] * 3, 91)


def foldedjeans():
    return pile([(0.235, 0.310, 0.048, colour, None) for colour in [(46, 60, 88), (70, 92, 124), (34, 38, 48)]], 92)


def foldedbatik():
    return pile([(0.245, 0.300, 0.036, *it) for it in [((104, 34, 30), "batik"), ((38, 50, 78), "batik"), ((70, 88, 66), "checks")]], 93)


def foldedstripes():
    return pile([(0.250, 0.300, 0.037, *it) for it in [((38, 60, 100), "stripes"), ((196, 186, 166), None), ((150, 40, 44), "stripes")]], 94)


def main():
    path = begin()
    globals()[os.path.splitext(os.path.basename(path))[0]]().save(path)


if __name__ == "__main__":
    main()
