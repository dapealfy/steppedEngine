"""What stands on shelves at home, in offices and in cafés: books, folders, vases, dishes and cakes. They are printed and
painted like the goods in wares.py. Every thing stands on z = 0 around the origin and looks along -y.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cloth import spaced  # noqa: E402
from fine import Fine, clouds, mixed, net, noise  # noqa: E402
from shape import begin, smooth  # noqa: E402
from wares import BLACK, BLUE, BROWN, CREAM, DEEP, GREEN, NAVY, ORANGE, PLAIN, RED, ROUND, SCRIPT, SKY, STEEL, TALL, TEAL, VIOLET, WHITE, WIDE, YELLOW, carton, grid  # noqa: E402

GOLD, PAGES = (206, 166, 84), (228, 220, 200)


def set_down(model, made, x, y=0.0, z=0.0, turn=0.0):
    """Adds a thing at a place."""
    at, faces, colour, rough, metal, (low, plain) = made
    spin = np.array([[np.cos(turn), np.sin(turn), 0], [-np.sin(turn), np.cos(turn), 0], [0, 0, 1.0]])
    model.add(at @ spin + [x, y, z], faces, np.clip(colour, 0, 250), rough, metal, (low @ spin + [x, y, z], plain))


# ------------------------------------------------------------------------------------------------ paper


def book(size, cover, ink, title, font, seed):
    """One sees its back, with its title from the foot to the top, and the pages from above."""
    thick, _, high = size

    def art(p):
        p.fade((0, 0, 0), 0.0, 1.0, 0.12)
        p.band(ink, 0.90, 0.905).band(ink, 0.115, 0.12).word(title, 0, 0.55, 0.52 * thick / high, ink, font, 0.62 * high / thick, turn=0.5 * np.pi)
        p.disc(ink, 0, 0.065, 0.20)
        # It is round, so it gets darker to its sides.
        p.over((0, 0, 0), 0.45 * smooth(0.30, 0.5, np.abs(p.u) / p.wide))

    def pages(p):
        inner = p.within(0.5 * p.wide - 0.0022 - np.abs(p.u)) * p.within(p.v - 0.004)
        p.over(PAGES, inner).over((150, 138, 118), inner * 0.5 * smooth(0.2, 0.8, noise(np.stack([p.u, 0 * p.u, 0 * p.u], -1), (0.0009, 1, 1), seed)))

    return carton(size, cover, art, seed, 0.5, 0.0006, top=pages)


def in_a_row(seed, count, thick, high, titles, covers):
    """Books side by side, from the left to the right. The last one leans on the others."""
    model, dice = Fine(), np.random.default_rng(seed)
    sizes = [(dice.uniform(*thick), dice.uniform(0.145, 0.185), dice.uniform(*high)) for _ in range(count)]
    x = -0.5 * sum(it[0] + 0.001 for it in sizes)
    for number, size in enumerate(sizes):
        cover, ink = covers[(number * 3 + seed) % len(covers)]
        font = (PLAIN, TALL, SCRIPT, WIDE, ROUND)[(number * 2 + seed) % 5]
        front = 0.5 * size[1] - 0.095 + dice.uniform(0.0, 0.012)
        set_down(model, book(size, cover, ink, titles[(number + seed) % len(titles)], font, seed * 20 + number), x + 0.5 * size[0], front)
        x += size[0] + 0.001
    return model


COVERS = [(DEEP, GOLD), (NAVY, WHITE), (CREAM, BLACK), (GREEN, YELLOW), ((60, 62, 68), WHITE), (ORANGE, WHITE), (TEAL, CREAM), (BROWN, GOLD), (WHITE, RED), (SKY, NAVY), (YELLOW, BLACK), (VIOLET, WHITE)]


def books():
    return in_a_row(3, 10, (0.018, 0.040), (0.19, 0.255), ["SEJARAH", "RESEP RASA", "KAMUS", "ATLAS LAUT", "BUMI", "HUKUM", "ALAM", "BAHASA", "KEBUN", "SENI RUPA"], COVERS)


def novels():
    return in_a_row(8, 14, (0.012, 0.026), (0.165, 0.200), ["OMBAK", "SENJA", "PULANG", "HUJAN", "PETANG", "RINDU", "MALAM", "ANGIN", "CERITA KITA", "PASIR", "JALAN", "LAUTAN", "BULAN", "PAGI"], COVERS[::-1])


def folders():
    """Files with a hole in their backs, by which one pulls them out."""
    model = Fine()

    def art(name):
        def draws(p):
            grain = noise(np.stack([p.u, p.v, 0 * p.u], -1), (0.004, 0.004, 1), 7)
            p.over((0, 0, 0), 0.10 + 0.10 * grain)
            p.plate(WHITE, 0, 0.66, 0.36, 0.95, corner=0.03).word(name, 0, 0.72, 0.045, BLACK, PLAIN, 0.62).lines((60, 60, 66), 0, 0.64, 0.55, 5, 0.026)
            p.disc(STEEL, 0, 0.22, 0.17).disc((12, 12, 14), 0, 0.22, 0.135)

        return draws

    for number, (paint, name) in enumerate([((44, 46, 52), "PAJAK"), (BLUE, "2027"), ((44, 46, 52), "SURAT"), (DEEP, "2028")]):
        set_down(model, carton((0.076, 0.28, 0.318), paint, art(name), 60 + number, 0.45, 0.0008), 0.078 * (number - 1.5), 0.004 * (number % 2))
    return model


# ------------------------------------------------------------------------------------------------ from the lathe


def turned(profile, few, paint, sides=9, step=0.0011, rough=0.35):
    """A body from the lathe. `paint` gives the colour of its places, and `few` is the outline that the game draws."""
    out = []
    for fine in (True, False):
        line = spaced(profile, step, False) if fine else np.asarray(few, float)
        many = max(int(2 * np.pi * line[:, 0].max() / step), 24) if fine else sides
        turn = np.linspace(-np.pi, np.pi, many, endpoint=False)
        ring = np.stack([np.sin(turn), -np.cos(turn)], 1)
        at = np.concatenate([line[:, None, :1] * ring[None], np.broadcast_to(line[:, None, 1:], (len(line), many, 1))], 2)
        out.append((at.reshape(-1, 3), net(len(line), many, True)))
    at, faces = out[0]
    return at, faces, np.asarray(paint(at), np.float32), np.full(len(at), rough), np.zeros(len(at)), out[1]


def vases():
    """Three of clay, each with a glaze of its own."""
    model = Fine()

    def terracotta(at):
        paint = np.asarray((172, 92, 58), np.float32) * (1 + 0.08 * clouds(at, 0.03, 3, 1) + 0.05 * noise(at, (0.05, 0.05, 0.002), 2))[:, None]
        for z in (0.105, 0.115, 0.185):
            paint = mixed(paint, (232, 206, 170), 0.8 * smooth(0.0022, 0.0014, np.abs(at[:, 2] - z)))
        zigzag = np.abs(np.arctan2(at[:, 0], at[:, 1]) * 9 / np.pi % 1 - 0.5) * 0.07 + 0.132
        return mixed(paint, (232, 206, 170), 0.8 * smooth(0.0034, 0.0022, np.abs(at[:, 2] - zigzag)))

    def celadon(at):
        run = 0.052 + 0.020 * clouds(at * [1, 1, 0], 0.03, 3, 5)
        glaze = np.asarray((112, 158, 140), np.float32) * (1 + 0.16 * clouds(at, (0.02, 0.02, 0.05), 3, 4))[:, None]
        return mixed(np.asarray((196, 172, 136), np.float32) * np.ones((len(at), 1)), glaze, smooth(run - 0.001, run + 0.001, at[:, 2]))

    def blue(at):
        paint = np.full((len(at), 3), (232, 232, 226), np.float32)
        turn = np.arctan2(at[:, 0], at[:, 1])
        petals = np.abs(at[:, 2] - 0.062) - 0.024 * np.abs(np.cos(5 * turn))
        paint = mixed(paint, (34, 64, 140), 0.9 * smooth(0.0012, -0.0012, petals) * smooth(-0.3, 0.3, np.sin(26 * turn) + 0.8))
        rings = np.minimum(np.abs(at[:, 2] - 0.098), np.abs(at[:, 2] - 0.022))
        return mixed(paint, (34, 64, 140), 0.9 * smooth(0.0016, 0.0008, rings))

    tall = [(0.0, 0.0), (0.045, 0.0), (0.052, 0.01), (0.070, 0.10), (0.066, 0.16), (0.036, 0.225), (0.032, 0.25), (0.046, 0.285), (0.040, 0.286), (0.022, 0.24), (0.0, 0.235)]
    set_down(model, turned(tall, [tall[it] for it in (1, 3, 4, 6, 7, 9)] + [(0.0, 0.24)], terracotta, rough=0.75), -0.145, 0.01)
    belly = [(0.0, 0.0), (0.036, 0.0), (0.040, 0.006), (0.074, 0.055), (0.076, 0.085), (0.052, 0.135), (0.030, 0.150), (0.034, 0.170), (0.028, 0.171), (0.018, 0.145), (0.0, 0.14)]
    set_down(model, turned(belly, [belly[it] for it in (1, 3, 4, 5, 6, 7)] + [(0.0, 0.16)], celadon, rough=0.22), 0.015, -0.02)
    bowl = [(0.0, 0.0), (0.032, 0.0), (0.034, 0.010), (0.056, 0.030), (0.066, 0.070), (0.070, 0.110), (0.066, 0.111), (0.056, 0.060), (0.0, 0.03)]
    set_down(model, turned(bowl, [bowl[it] for it in (1, 3, 4, 5, 6)] + [(0.0, 0.04)], blue, rough=0.18), 0.155, 0.0)
    return model


# ------------------------------------------------------------------------------------------------ food


def tray(size, heap, seed):
    """A tray of steel with something to eat in it. `heap` gives how high it lies at a place, its colour and how it shines."""
    wide, deep, high = size
    model = Fine()
    a, b = grid(int(wide / 0.0014), int(deep / 0.0014))
    x, y = (a - 0.5) * wide, (b - 0.5) * deep
    rim = np.minimum(0.5 * wide - np.abs(x), 0.5 * deep - np.abs(y))
    at = np.stack([x, y, 0 * x], -1).reshape(-1, 3)
    up, paint, rough = heap(at, rim.ravel(), np.random.default_rng(seed))
    steel = rim.ravel() < 0.012
    at[:, 2] = np.where(steel, high, np.minimum(0.72 * high + up * smooth(0.012, 0.035, rim.ravel()), 1.6 * high))
    colour = np.where(steel[:, None], (186, 190, 192), paint * (1 - 0.55 * smooth(0.020, 0.012, rim.ravel()))[:, None])
    model.add(at, net(*a.shape), np.clip(colour, 0, 250), np.where(steel, 0.25, rough), np.where(steel, 0.9, 0.0), _top(wide, deep, high))
    for start, along in (((-wide / 2, -deep / 2, 0), (wide, 0, 0)), ((wide / 2, -deep / 2, 0), (0, deep, 0)), ((-wide / 2, deep / 2, 0), (0, -deep, 0))):
        start, along = np.asarray(start, float), np.asarray(along, float)
        u, v = grid(int(np.linalg.norm(along) / 0.002), 24)
        wall = (start + u[..., None] * along + v[..., None] * [0, 0, high]).reshape(-1, 3)
        corners = np.stack([start, start + along, start + along + [0, 0, high], start + [0, 0, high]])
        model.add(wall, net(*u.shape), np.full((len(wall), 3), (176, 180, 182), float), np.full(len(wall), 0.28), np.full(len(wall), 0.9), (corners, np.array([[0, 1, 2], [0, 2, 3]])))
    return model


def _top(wide, deep, high):
    """What the game draws of a heap: a rim, and a low hill within."""
    x, y = 0.5 * wide, 0.5 * deep
    outer = [[-x, -y, high], [x, -y, high], [x, y, high], [-x, y, high]]
    inner = [[0.55 * p, 0.45 * q, 1.35 * high] for p, q, _ in outer]
    around = [[it, (it + 1) % 4, 4 + (it + 1) % 4] for it in range(4)] + [[it, 4 + (it + 1) % 4, 4 + it] for it in range(4)]
    return np.array(outer + inner), np.array(around + [[4, 5, 6], [4, 6, 7]])


def pieces(at, dice, count, size, tall, wide, deep):
    """Pieces that lie on top of each other: how high they reach at every place, and which of them is on top there."""
    up, which, edge = np.zeros(len(at)), np.zeros(len(at), int), np.zeros(len(at))
    for number in range(count):
        x, y, turn = dice.uniform(-0.42, 0.42) * wide, dice.uniform(-0.40, 0.40) * deep, dice.uniform(0, np.pi)
        a, b = dice.uniform(*size), dice.uniform(*size) * 0.7
        p, q = at[:, 0] - x, at[:, 1] - y
        away = np.hypot((p * np.cos(turn) + q * np.sin(turn)) / a, (q * np.cos(turn) - p * np.sin(turn)) / b)
        own = tall * np.sqrt(np.clip(1 - away**2.6, 0, 1)) + 0.4 * tall * number / count * (away < 1)
        over = own > up
        up, which, edge = np.where(over, own, up), np.where(over, number + 1, which), np.where(over, away, edge)
    return up, which, edge


def cooked(first, second, count, size, tall, sauce=None, rough=0.4):
    """A heap of such pieces, in these two colours, with sauce on them."""

    def heap(at, rim, dice):
        wide, deep = 2 * np.abs(at[:, 0]).max(), 2 * np.abs(at[:, 1]).max()
        up, which, edge = pieces(at, dice, count, size, tall, wide, deep)
        tone = dice.uniform(0, 1, count + 1)[which]
        paint = mixed(np.broadcast_to(np.asarray(first, np.float32), (len(at), 3)), second, tone)
        paint = paint * (1 + 0.22 * clouds(at, 0.012, 3, 9) + 0.10 * noise(at, 0.003, 4))[:, None]
        paint = paint * (1 - 0.6 * smooth(0.70, 1.0, edge) * (which > 0) - 0.72 * (which == 0))[:, None]
        if sauce is not None:
            paint = mixed(paint, sauce, 0.85 * smooth(0.10, 0.45, clouds(at, 0.026, 3, 12)))
        return up, paint, rough

    return heap


def rice(at, rim, dice):
    grains = noise(at, (0.0045, 0.0022, 1), 3)
    paint = np.asarray((236, 234, 226), np.float32) * (0.90 + 0.10 * grains)[:, None]
    return 0.026 + 0.010 * clouds(at, 0.05, 3, 2) + 0.0020 * grains, paint, 0.55


def dishes():
    """What a warung has cooked that day, in trays side by side."""
    model = Fine()
    kinds = [
        cooked((158, 86, 34), (110, 54, 22), 16, (0.034, 0.050), 0.028, (150, 24, 16)),  # Fried chicken with sambal.
        rice,
        cooked((70, 108, 44), (118, 146, 66), 90, (0.010, 0.026), 0.020),  # Water spinach.
        cooked((196, 140, 66), (160, 100, 44), 40, (0.016, 0.026), 0.022),  # Tempeh.
    ]
    for number, heap in enumerate(kinds):
        made = tray((0.262, 0.30, 0.055), heap, number + 1)
        for mine, others in ((model.seen, made.seen), (model.drawn, made.drawn)):
            mine.extend((at + [0.27 * (number - 1.5), 0, 0], *more) for at, *more in others)
    return model


def cakes():
    """Rings with icing, muffins and round loaves, on a board of wood."""
    model = Fine()
    wide, deep = 1.04, 0.28

    def grain(p):
        p.over((116, 76, 42), 0.45 * smooth(-0.3, 0.6, noise(np.stack([p.u, p.v, 0 * p.u], -1), (0.14, 0.006, 1), 3)))

    set_down(model, carton((wide, deep, 0.018), (150, 104, 62), lambda p: p.fade((60, 36, 18), 0, 1, 0.3), 5, 0.6, 0.0016, top=grain), 0.0)

    def iced(icing, crumbs, seed):
        def paint(at):
            dough = np.asarray((204, 146, 80), np.float32) * (1 + 0.10 * clouds(at, 0.014, 3, seed))[:, None]
            line = 0.026 + 0.005 * clouds(at * [1, 1, 0], 0.014, 3, seed + 1)
            top = smooth(line - 0.0008, line + 0.0008, at[:, 2])
            glaze = np.asarray(icing, np.float32) * np.ones((len(at), 1))
            glaze = mixed(glaze, crumbs, 0.95 * smooth(0.60, 0.66, noise(at, 0.0042, seed + 2)))
            return mixed(dough, glaze, top)

        return paint

    def muffin(dark):
        def paint(at):
            paper = np.asarray((232, 224, 206) if dark else (150, 60, 60), np.float32) * (0.80 + 0.20 * np.sin(34 * np.arctan2(at[:, 0], at[:, 1])))[:, None]
            crumb = np.asarray((92, 54, 30) if dark else (206, 150, 84), np.float32) * (1 + 0.25 * clouds(at, 0.008, 3, 6))[:, None]
            crumb = mixed(crumb, (48, 28, 18), 0.9 * smooth(0.62, 0.68, noise(at, 0.008, 8)))
            return mixed(paper, crumb, smooth(0.040, 0.042, at[:, 2]))

        return paint

    def loaf(at):
        crust = np.asarray((186, 112, 46), np.float32) * (1 + 0.14 * clouds(at, 0.02, 3, 11))[:, None]
        cuts = np.abs((at[:, 0] / 0.022 + 0.3 * np.sin(at[:, 1] / 0.02)) % 1 - 0.5)
        return mixed(crust, (236, 208, 152), 0.8 * smooth(0.13, 0.07, cuts) * smooth(0.030, 0.045, at[:, 2]))

    angle = np.linspace(-0.5 * np.pi, 1.5 * np.pi, 17)
    ring = [(0.031 + 0.017 * np.cos(it), 0.018 + 0.018 * np.sin(it)) for it in angle]
    few = [ring[it] for it in (1, 5, 8, 11, 15)]
    cup = [(0.0, 0.0), (0.024, 0.0), (0.033, 0.040), (0.041, 0.043), (0.040, 0.052), (0.028, 0.066), (0.0, 0.072)]
    bread = [(0.0, 0.0), (0.050, 0.0), (0.060, 0.012), (0.058, 0.030), (0.036, 0.052), (0.0, 0.060)]
    colours = [((214, 110, 142), (250, 240, 220)), ((78, 42, 26), (236, 200, 120)), ((240, 236, 226), (188, 60, 60))]
    dice = np.random.default_rng(4)
    for number in range(9):
        x = -0.46 + 0.115 * number
        if number < 3:
            for y in (-0.075, 0.045):
                icing, crumbs = colours[number]
                set_down(model, turned(ring, few, iced(icing, crumbs, number), 9, 0.0010, 0.25), x + dice.uniform(-0.004, 0.004), y, 0.018)
        elif number < 6:
            for y in (-0.080, 0.035):
                set_down(model, turned(cup, [cup[it] for it in (1, 3, 5, 6)], muffin(number % 2 == 0), 8, 0.0011, 0.8), x + dice.uniform(-0.004, 0.004), y, 0.018)
        else:
            for y in (-0.070, 0.062):
                set_down(model, turned(bread, [bread[it] for it in (1, 2, 4, 5)], loaf, 9, 0.0012, 0.6), x + 0.02 * (number - 6), y, 0.018, dice.uniform(-0.5, 0.5))
    return model


def main():
    path = begin()
    globals()[os.path.splitext(os.path.basename(path))[0]]().save(path)


if __name__ == "__main__":
    main()
