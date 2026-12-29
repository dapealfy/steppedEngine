"""What a mini market has besides the goods in wares.py: cards that tell the prices, bags that lie on top of each other,
and whatever hangs on hooks. All prices are in thousands of rusos, such as 13K. The names on the things are invented.

Every thing stands or lies on z = 0 around the origin and looks along -y, also what hangs in the game.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, net  # noqa: E402
from goods import written  # noqa: E402
from parts import bar, box, put  # noqa: E402
from shape import begin, smooth  # noqa: E402
from wares import AMBER, BLACK, BROWN, COMIC, CREAM, DEEP, GREEN, ORANGE, PINK, PLAIN, RED, ROUND, SCRIPT, WHITE, WIDE, YELLOW  # noqa: E402
from wares import Print, alone, bag, beans, blossom, bottle, bubbles, carton, chips, crisps, drop, extent, grid, leaf, puffs, round_one, splash  # noqa: E402

# ------------------------------------------------------------------------------------------------ prices


def card(p, price, x, y, wide, high, paper, ink, line, text=0.56):
    """A card with a price in thousands: lines of small print above it and a coloured edge below it."""
    inside = p.within(0.5 * wide - np.abs(p.u - x)) * p.within(0.5 * high - np.abs(p.v - y))
    p.over((20, 21, 23), 0.55 * p.within(0.5 * wide + 0.0008 - np.abs(p.u - x - 0.0008)) * p.within(0.5 * high + 0.0008 - np.abs(p.v - y + 0.0008)))
    p.over(paper, inside).over(line, inside * p.within(0.13 * high - (p.v - y + 0.5 * high)))
    begins, ends = extent(price, WIDE)
    size = min(text * high, 0.86 * wide / (ends - begins))
    p.over(ink, written(p.u, p.v, [(price, (x - 0.5 * (begins + ends) * size, y - 0.27 * high), size, WIDE)], 0.0003))
    for row, up in enumerate((0.41, 0.33)):
        words = smooth(-0.2, 0.5, np.sin(p.u / 0.00055 + 5 * row + 60 * x) + 0.6 * np.sin(p.u / 0.0013))
        p.over(ink, 0.7 * words * p.within((0.38 - 0.08 * row) * wide - np.abs(p.u - x + 0.002 * row)) * p.within(0.026 * high - np.abs(p.v - y - up * high)))
    return p


def rail(seed, strip, few=0.26):
    """The front edge of a board, 60 cm of it: a strip with cards behind clear plastic. Some of them are on offer."""
    model, dice = Fine(), np.random.default_rng(seed)
    (at, faces), low = box((-0.30, -0.018, 0.0), (0.30, 0.018, 0.040), 0.0016, few=False, step=0.0010)
    front = at[:, 1] < -0.0165
    p = Print(at[:, 0], at[:, 2], 0.60, 0.040, strip)
    light = tuple(min(it * 1.5 + 26, 250) for it in strip)
    p.over(light, 0.8 * smooth(0.0012, 0.0003, np.abs(p.v - 0.0028)) + 0.8 * smooth(0.0012, 0.0003, np.abs(p.v - 0.0372)))
    x = -0.272 + dice.uniform(0, 0.02)
    while x < 0.272:
        paper, ink, line = (WHITE, BLACK, (206, 40, 36))
        if dice.random() < few:
            paper, ink, line = [(YELLOW, BLACK, RED), (RED, WHITE, YELLOW)][int(dice.integers(2))]
        card(p, f"{int(dice.choice([2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 21, 23, 25, 28, 32, 36, 45]))}K", x, 0.0200, 0.050, 0.0315, paper, ink, line)
        x += dice.uniform(0.066, 0.128)
    sides = np.broadcast_to(np.asarray(strip, np.float32) * 0.96, (len(at), 3))
    model.add(at, faces, np.clip(np.where(front[:, None], p.colour, sides), 0, 250), np.where(front, 0.24, 0.42), 0.0, low)
    return model


def pricerail():
    return rail(95, (62, 65, 71))


def pricerailtwo():
    return rail(96, (62, 65, 71))


def pricerailwhite():
    """The same in white, as fridges have it."""
    return rail(97, (222, 224, 224), 0.34)


def hook(price):
    """A hook of wire that sticks out of a grid, with a price at its end."""
    model = Fine()
    line = [(0, 0.115, 0.005), (0, 0.0, 0.004), (0, -0.092, 0.003), (0, -0.106, 0.009)]
    put(model, bar(line, 0.0024, few=4, far=0.09, step=0.0012), (196, 199, 202), 0.28, 0.9, 1, dirty=0.05)
    (at, faces), low = box((-0.020, -0.1135, 0.0005), (0.020, -0.1095, 0.0285), 0.0008, few=False, step=0.0005)
    front = at[:, 1] < -0.1130
    p = Print(at[:, 0], at[:, 2], 0.040, 0.029, (232, 234, 234))
    card(p, price, 0.0, 0.0146, 0.0375, 0.0258, WHITE, BLACK, (206, 40, 36), 0.60)
    model.add(at, faces, np.where(front[:, None], p.colour, (214, 216, 216)), 0.32, 0.0, low)
    return model


def pricehook():
    return hook("13K")


def pricehooktwo():
    return hook("9K")


def pricehookthree():
    return hook("25K")


def flag(words, base, ink, second):
    """A card that sticks out from the edge of a board."""
    model = Fine()
    (at, faces), low = box((-0.045, -0.0010, 0.0), (0.045, 0.0010, 0.075), 0.0006, few=False, step=0.0006)
    p = Print(at[:, 0], at[:, 2], 0.090, 0.075, base)
    p.sloping(second, 0.30, 0.25)
    p.word(words[0], 0, 0.80, 0.20, ink, PLAIN, 0.84).word(words[1], 0, 0.42, 0.46, ink, WIDE, 0.88, tuple(0.45 * it for it in base))
    p.over(WHITE, p.within(0.0018 - np.minimum(0.045 - np.abs(p.u), np.minimum(p.v, 0.075 - p.v))))
    model.add(at, faces, np.clip(p.colour, 0, 250), 0.34, 0.0, low)
    return model


def promocard():
    return flag(("PROMO", "10K"), RED, WHITE, DEEP)


def savecard():
    return flag(("HEMAT", "5K"), YELLOW, (170, 20, 22), AMBER)


# ------------------------------------------------------------------------------------------------ what one eats


def chipsgold():
    return chips("SINGKONG", (206, 158, 40), RED, WHITE, "KEJU GURIH", 5)


def chipsblack():
    return chips("TORTILA", (40, 38, 42), ORANGE, YELLOW, "LADA HITAM", 6)


def chipsblue():
    return chips("PILUS", (24, 122, 164), YELLOW, WHITE, "SAPI PANGGANG", 7, puffs)


def lying(model):
    """The same on its back, with its head away from whoever looks at it."""
    turn = lambda at: np.stack([at[:, 0], at[:, 2] - 0.12, -at[:, 1]], 1)
    model.seen = [(turn(part[0]), *part[1:]) for part in model.seen]
    model.drawn = [(turn(part[0]), *part[1:]) for part in model.drawn]
    return model


def loose(name, base, second, ink, taste, seed, sort=crisps):
    """One bag that lies among others."""
    return lying(chips(name, base, second, ink, taste, seed, sort))


def bagred():
    return loose("KERIPIK", RED, YELLOW, WHITE, "BALADO PEDAS", 21)


def baggreen():
    return loose("KENTANG", (46, 126, 64), YELLOW, WHITE, "RUMPUT LAUT", 22)


def baggold():
    return loose("SINGKONG", (206, 158, 40), RED, WHITE, "KEJU GURIH", 23)


def bagblack():
    return loose("TORTILA", (40, 38, 42), ORANGE, YELLOW, "LADA HITAM", 24)


def bagblue():
    return loose("PILUS", (24, 122, 164), YELLOW, WHITE, "SAPI PANGGANG", 25, puffs)


def chipscans():
    """Tall tins of board with a lid of plastic."""
    r, high = 0.0375, 0.232
    profile = [(0.985 * r, 0.0), (r, 0.002), (r, 0.006), (0.982 * r, 0.008), (0.982 * r, high - 0.016), (1.02 * r, high - 0.014), (1.02 * r, high - 0.002), (1.00 * r, high), (0.93 * r, high), (0.92 * r, high - 0.004), (0.0, high - 0.004)]
    few = [(1.0 * r, 0.0), (1.0 * r, high - 0.015), (1.02 * r, high - 0.014), (1.02 * r, high), (0.0, high - 0.002)]

    def art(p):
        p.fade((226, 70, 44), 0.35, 1.0, 0.7).rays(YELLOW, 0, 0.34, 12, 0.22)
        crisps(p, 0.0, 0.30, 0.46, seed=4)
        p.sloping(YELLOW, 0.545, 0.10, 0.010).word("Renyah", 0, 0.76, 0.11, WHITE, SCRIPT, 0.94, DEEP, 0.08).word("KERIPIK KENTANG", 0, 0.61, 0.032, YELLOW, PLAIN, 0.9, turn=0.06).word("120 g", 0, 0.06, 0.035, WHITE, PLAIN, 0.5)

    return alone(round_one(profile, few, RED, art, (0.009, high - 0.017), (high - 0.015, (232, 232, 226), False), 41, 9, 0.30, 0.0, 1.0, 0.0008, 0.28, whole=high - 0.02))


def cereal():
    def art(p):
        p.fade((250, 206, 90), 0.2, 0.9, 0.8).rays(WHITE, 0.05, 0.30, 14, 0.25)
        for x, y in [(-0.24, 0.30), (-0.06, 0.26), (0.12, 0.31), (0.28, 0.26), (0.02, 0.38), (-0.14, 0.40), (0.22, 0.40)]:
            p.disc((150, 84, 30), x + 0.01, y - 0.01, 0.085).disc((214, 146, 60), x, y, 0.080, 0.062, 0.4 + 3 * x)
        splash(p, 0.0, 0.18, 0.40)
        p.word("Sereal", 0, 0.80, 0.17, (176, 40, 26), SCRIPT, 0.86, WHITE).word("JAGUNG MADU", 0, 0.62, 0.055, BROWN, PLAIN, 0.8).badge(GREEN, 0.34, 0.09, 0.09, "300 g")

    side = lambda p: p.word("SEREAL", 0, 0.7, 0.12, (176, 40, 26), PLAIN, 0.8)
    return alone(carton((0.150, 0.052, 0.215), (242, 176, 48), art, 42, 0.34, side=side, top=lambda p: p.word("SEREAL", 0, 0.5, 0.5, (176, 40, 26), PLAIN, 0.7)))


def jam():
    def art(p):
        p.fade((255, 244, 214), 0.0, 1.0, 0.6).band(GREEN, 0.0, 0.16)
        for x, y in [(-0.12, 0.40), (0.10, 0.36), (0.0, 0.50)]:
            p.disc((176, 20, 34), x, y, 0.115).glow((250, 150, 150), x - 0.03, y + 0.04, 0.07, 0.8)
        p.word("Selai", 0, 0.80, 0.24, (150, 16, 32), SCRIPT, 0.8).word("STROBERI", 0, 0.08, 0.09, WHITE, PLAIN, 0.8)

    r, high = 0.0345, 0.098
    profile = [(0.90 * r, 0.0), (0.98 * r, 0.004), (r, 0.010), (r, 0.70 * high), (0.90 * r, 0.77 * high), (0.86 * r, 0.785 * high), (0.94 * r, 0.79 * high), (0.94 * r, 0.985 * high), (0.90 * r, high), (0.0, high)]
    few = [(0.95 * r, 0.0), (1.01 * r, 0.012), (1.01 * r, 0.70 * high), (0.92 * r, 0.785 * high), (0.94 * r, high), (0.0, high)]
    return alone(round_one(profile, few, (128, 18, 28), art, (0.016, 0.066), (0.788 * high, (206, 172, 84), True), 43, 8, 0.12, 0.0, 1.0, 0.0006, 0.42))


def spices():
    def art(p):
        p.fade((244, 196, 90), 0.3, 1.0, 0.7).swing((176, 60, 24), 0.42, 0.07, 1.0, 0.1)
        for x, y, paint in [(-0.22, 0.30, (190, 104, 34)), (0.02, 0.26, (120, 56, 24)), (0.24, 0.31, (206, 150, 50))]:
            p.disc(tuple(0.6 * it for it in paint), x, y - 0.02, 0.14, 0.06).disc(paint, x, y, 0.13, 0.055)
        leaf(p, 0.30, 0.52, 0.10, 0.9)
        p.word("BUMBU", 0, 0.80, 0.22, (150, 40, 16), COMIC, 0.9, CREAM).word("NASI GORENG", 0, 0.62, 0.075, BROWN, PLAIN, 0.86)

    return alone(bag((0.092, 0.014, 0.118), (228, 160, 48), art, 44, 0.28, 0.0006, 4, 5, 0.006, 0.36, 0.14, 0.5))


# ------------------------------------------------------------------------------------------------ what a house needs


def mouthwash():
    def art(p):
        p.over((28, 60, 84), 0.92 * np.ones(p.u.shape)).swing((70, 190, 200), 0.22, 0.10, 1.0, 0.2)
        drop(p, 0.22, 0.36, 0.13, (180, 232, 236))
        p.word("SEGAR", 0, 0.76, 0.22, WHITE, WIDE, 0.9).word("OBAT KUMUR", 0, 0.56, 0.085, (180, 232, 236), PLAIN, 0.86).lines(WHITE, -0.15, 0.10, 0.5, 2, 0.05)

    return alone(bottle(0.0385, 0.196, (60, 176, 176), art, (BLACK, True), (0.16, 0.56), 45, 0.62, 0.72, 0.0, 0.66, wet=0.80, gloss=0.12))


def lotion():
    def art(p):
        p.fade((206, 224, 246), 0.0, 1.0, 0.6).swing((30, 66, 150), 0.24, 0.06, 0.8, 0.4).swing((120, 170, 226), 0.27, 0.06, 0.8, 0.4, 0.03)
        p.disc((30, 66, 150), 0, 0.66, 0.36).word("Lembut", 0, 0.66, 0.11, WHITE, SCRIPT, 0.62).word("LOSION TUBUH", 0, 0.40, 0.045, (30, 66, 150), PLAIN, 0.8).lines(WHITE, 0, 0.10, 0.6, 2)

    return alone(bottle(0.0375, 0.205, (240, 243, 247), art, ((30, 66, 150), False), (0.10, 0.74), 46, 0.52, 0.80, 0.05, 0.58, wet=None, gloss=0.26))


def facewash():
    """Tubes that stand on their caps: round at their foot and flat where they were welded."""
    wide, thick, high, cap = 0.050, 0.030, 0.150, 0.024

    def shape(turn, v):
        t = np.clip((v * high - cap) / (high - cap), 0, 1)
        x = np.where(v * high < cap, 0.40 * wide, 0.5 * wide * (0.86 + 0.14 * t))
        y = np.where(v * high < cap, 0.40 * wide, 0.5 * thick * (1 - t**1.5) + 0.0012)
        return np.stack([np.sin(turn) * x, -np.cos(turn) * y, v * high], -1)

    u, v = grid(240, 300)
    turn = (u - 0.5) * 3.6
    at = shape(turn, v)
    p = Print((u - 0.5) * 1.8 * wide, v * high, wide, high, (238, 242, 240), 47)
    p.fade((120, 200, 130), 0.2, 0.62, 0.9).fade((246, 250, 246), 0.62, 0.70, 1.0)
    leaf(p, -0.10, 0.36, 0.26, 0.9)
    drop(p, 0.18, 0.30, 0.13)
    p.word("SABUN", 0, 0.82, 0.085, GREEN, WIDE, 0.8).word("MUKA", 0, 0.72, 0.085, GREEN, WIDE, 0.7).lines(GREEN, 0, 0.21, 0.6, 1)
    capped = v * high < cap
    p.over((60, 146, 84), capped * (1 - 0.25 * smooth(0, 0.4, np.sin(55 * turn))))
    p.over((40, 60, 46), 0.6 * smooth(0.0012, 0.0, np.abs(p.v - cap)))
    p.over((214, 226, 216), 0.7 * (v * high > high - 0.008))
    s, t = np.meshgrid(np.linspace(-1.8, 1.8, 7), [0.0, cap / high, cap / high + 0.02, 0.5, 1.0], indexing="xy")
    return alone((at.reshape(-1, 3), net(*u.shape), p.colour.reshape(-1, 3), np.where(capped, 0.42, 0.26).ravel(), np.zeros(u.size), (shape(s, t).reshape(-1, 3), net(5, 7))))


def talc():
    def art(p):
        p.fade((252, 226, 234), 0.0, 1.0, 0.8)
        blossom(p, -0.05, 0.38, 0.28, (232, 130, 170))
        blossom(p, 0.28, 0.22, 0.14, (246, 190, 210))
        p.word("Bedak", 0, 0.78, 0.17, (190, 40, 96), SCRIPT, 0.86).word("BAYI", 0, 0.62, 0.075, (190, 40, 96), PLAIN, 0.6)

    return alone(bottle(0.0285, 0.170, (248, 236, 240), art, ((226, 110, 156), True), (0.08, 0.80), 48, 0.74, 0.84, 0.0, 0.70, wet=None, gloss=0.36))


def floorcleaner():
    def art(p):
        p.fade((190, 226, 120), 0.0, 1.0, 0.7).swing((20, 90, 150), 0.30, 0.08, 1.0, 0.2).swing(WHITE, 0.335, 0.08, 1.0, 0.2, 0.03)
        bubbles(p, 0.05, 0.42, 0.36, seed=11, count=13)
        p.word("KINCLONG", 0, 0.78, 0.15, (18, 70, 130), COMIC, 0.92, WHITE).word("PEMBERSIH LANTAI", 0, 0.63, 0.042, (18, 70, 130), PLAIN, 0.88).word("800 ml", 0, 0.08, 0.055, WHITE, PLAIN, 0.6)

    return alone(bottle(0.0465, 0.262, (84, 170, 96), art, ((20, 90, 150), True), (0.12, 0.66), 49, 0.34, 0.74, 0.04, 0.64, wet=None, gloss=0.22))


def mosquitocoils():
    def art(p):
        p.fade((30, 96, 54), 0.2, 1.0, 0.8)
        # A coil that burns down from its end.
        s, t = (it / (0.24 * p.wide) for it in p.local(-0.24, 0.46))
        away, turn = np.hypot(s, 1.6 * t), np.arctan2(1.6 * t, s)
        ring = np.abs((away * 3.4 - turn / (2 * np.pi)) % 1 - 0.5)
        p.over((34, 60, 34), p.within((0.98 - away) * 0.01)).over((104, 158, 74), p.within((0.92 - away) * 0.01) * smooth(0.14, 0.20, ring))
        p.disc((250, 140, 40), -0.02, 0.50, 0.018).word("ANTI NYAMUK", 0.20, 0.68, 0.18, YELLOW, WIDE, 0.50, BLACK).word("10 JAM", 0.20, 0.40, 0.14, WHITE, PLAIN, 0.36).lines(WHITE, 0.20, 0.20, 0.4, 2, 0.06)

    return alone(carton((0.135, 0.125, 0.032), (22, 74, 42), art, 50, 0.36, 0.0005, top=lambda p: p.word("ANTI NYAMUK", 0, 0.55, 0.16, YELLOW, WIDE, 0.8)))


def herbdisplay():
    """A box that is opened to show what is in it: small bags of ginger tea in two rows below its lid."""
    model = Fine()
    wide, deep = 0.150, 0.125

    def lid(p):
        p.fade((250, 214, 80), 0.0, 1.0, 0.7).sloping((196, 36, 28), 0.26, 0.20)
        p.word("JAHE", -0.08, 0.66, 0.42, (176, 28, 22), COMIC, 0.62, WHITE).word("HANGAT", 0.12, 0.17, 0.17, WHITE, PLAIN, 0.6)
        leaf(p, 0.36, 0.66, 0.10, 0.8)

    def tray(p):
        p.fade((236, 186, 50), 0.0, 1.0, 0.4).word("ISI 12", -0.28, 0.5, 0.42, (176, 28, 22), WIDE, 0.3).word("MASUK ANGIN", 0.14, 0.5, 0.34, (120, 40, 20), PLAIN, 0.56)

    def sachet(p):
        p.fade((250, 206, 70), 0.3, 1.0, 0.7).sloping((196, 36, 28), 0.36, 0.4)
        p.word("JAHE", 0, 0.72, 0.20, (176, 28, 22), COMIC, 0.86, WHITE).disc((214, 160, 84), 0.05, 0.36, 0.26, 0.17, 0.4)

    # The lid leans back a little behind it.
    at, faces, colour, rough, metal, (low, plain) = carton((wide, 0.003, 0.095), (242, 190, 48), lid, 52, 0.34, 0.0005)
    lean = lambda it: np.stack([it[:, 0], it[:, 1] + 0.5 * deep + 0.16 * it[:, 2], it[:, 2] + 0.050], 1)
    model.add(lean(at), faces, np.clip(colour, 0, 250), rough, metal, (lean(low), plain))
    at, faces, colour, rough, metal, (low, plain) = carton((wide, 0.003, 0.045), (236, 178, 44), tray, 53, 0.36, 0.0005)
    front = np.array([0, -0.5 * deep, 0])
    model.add(at + front, faces, np.clip(colour, 0, 250), rough, metal, (low + front, plain))
    for x in (-0.5 * wide, 0.5 * wide - 0.002):
        put(model, box((x, -0.5 * deep, 0.0), (x + 0.002, 0.5 * deep, 0.058), 0.0006, few=False, step=0.0012), (226, 168, 44), 0.5, seed=54, dirty=0.05)
    put(model, box((-0.5 * wide, -0.5 * deep, 0.0), (0.5 * wide, 0.5 * deep, 0.002), 0.0006, few=False, step=0.003), (190, 150, 90), 0.7, seed=55, dirty=0.05)
    dice = np.random.default_rng(56)
    for row in range(5):
        for column in range(2):
            at, faces, colour, rough, metal, (low, plain) = bag((0.068, 0.010, 0.078), (240, 184, 46), sachet, 57 + row, 0.26, 0.0006, 3, 4, 0.005, 0.4, 0.18, 0.5)
            place = np.array([(column - 0.5) * 0.0715 + dice.uniform(-0.002, 0.002), -0.5 * deep + 0.012 + 0.022 * row, 0.004 + dice.uniform(0, 0.004)])
            slant = lambda it: np.stack([it[:, 0], it[:, 1] + 0.10 * it[:, 2], it[:, 2]], 1) + place
            model.add(slant(at), faces, np.clip(colour, 0, 250), rough, metal, (slant(low), plain))
    return model


# ------------------------------------------------------------------------------------------------ what one drinks


def teacartons():
    def art(p):
        p.fade((255, 232, 110), 0.3, 1.0, 0.8).sloping((190, 30, 26), 0.34, 0.45).sloping(WHITE, 0.375, 0.45, 0.03)
        leaf(p, 0.18, 0.26, 0.20, 0.7)
        p.word("TEH", 0, 0.82, 0.17, (176, 24, 22), COMIC, 0.76, WHITE).word("MELATI", 0, 0.62, 0.12, GREEN, ROUND, 0.86).word("250 ml", -0.12, 0.08, 0.06, WHITE, PLAIN, 0.6)

    return alone(carton((0.060, 0.042, 0.126), (246, 206, 40), art, 58, 0.30, 0.0005, side=lambda p: p.word("TEH", 0, 0.72, 0.12, (176, 24, 22), COMIC, 0.8), top=lambda p: p.disc(WHITE, 0.2, 0.5, 0.10)))


def yoghurt():
    def art(p):
        p.fade((255, 226, 236), 0.0, 1.0, 0.7).swing((216, 60, 110), 0.24, 0.09, 1.0, 0.3)
        for x, y in [(-0.10, 0.36), (0.14, 0.32)]:
            p.disc((196, 24, 50), x, y, 0.13).glow((255, 180, 190), x - 0.03, y + 0.03, 0.08, 0.9)
        p.word("Yogurt", 0, 0.74, 0.22, (176, 24, 78), SCRIPT, 0.92)

    return alone(bottle(0.0235, 0.142, (246, 236, 240), art, ((216, 60, 110), True), (0.10, 0.66), 59, 0.62, 0.72, 0.07, 1.0, 7, 0.0005, None, 0.30))


def milkcoffee():
    def art(p):
        p.fade((226, 190, 140), 0.0, 1.0, 0.8).band((70, 38, 22), 0.0, 0.30)
        beans(p, 0.02, 0.20, 0.30)
        p.word("KOPI", 0, 0.76, 0.24, (70, 38, 22), WIDE, 0.86).word("susu gula aren", 0, 0.52, 0.10, (120, 66, 34), SCRIPT, 0.86)

    return alone(bottle(0.0295, 0.176, (176, 124, 82), art, ((58, 32, 20), True), (0.16, 0.62), 60, 0.56, 0.70, 0.0, 1.0, 7, 0.0006, 0.86, 0.14))


def watercrate():
    """A red crate with twelve large bottles of water."""
    model = Fine()
    x, y, high, thick = 0.205, 0.158, 0.145, 0.005
    paint = (186, 40, 30)
    plastic = lambda made, seed, **more: put(model, made, paint, 0.42, 0.0, seed, dirty=0.22, faded=0.07, low=0.04, **more)
    plastic(box((-x, -y, 0.0), (x, y, 0.006), 0.0015, few=False, step=0.003), 1)
    seed = 2
    for low, up in ((0.0, 0.052), (0.074, high)):
        for side in (-1, 1):
            face = sorted((side * y, side * (y - thick)))
            plastic(box((-x, face[0], low), (x, face[1], up), 0.0014, few=False, step=0.0016), seed)
            face = sorted((side * x, side * (x - thick)))
            plastic(box((face[0], -y, low), (face[1], y, up), 0.0014, few=False, step=0.0016), seed + 1)
            seed += 2
    for side in (-1, 1):
        for at in np.linspace(-x + 0.012, x - 0.012, 7):
            face = sorted((side * (y + 0.0015), side * (y - thick - 0.001)))
            plastic(box((at - 0.008, face[0], 0.002), (at + 0.008, face[1], high - 0.004), 0.0014, few=False, step=0.0018), seed)
            seed += 1
        for at in np.linspace(-y + 0.012, y - 0.012, 5):
            face = sorted((side * (x + 0.0015), side * (x - thick - 0.001)))
            plastic(box((face[0], at - 0.008, 0.002), (face[1], at + 0.008, high - 0.004), 0.0014, few=False, step=0.0018), seed)
            seed += 1
    for low, up in (((-x - 0.006, -y - 0.006, high - 0.014), (x + 0.006, -y, high)), ((-x - 0.006, y, high - 0.014), (x + 0.006, y + 0.006, high)), ((-x - 0.006, -y, high - 0.014), (-x, y, high)), ((x, -y, high - 0.014), (x + 0.006, y, high))):
        plastic(box(low, up, 0.0016, few=False, step=0.0018), seed)
        seed += 1

    def art(p):
        p.fade((246, 250, 252), 0.0, 1.0, 0.5).swing((230, 104, 34), 0.30, 0.10, 1.0, 0.2).swing((36, 110, 180), 0.36, 0.10, 1.0, 0.2, 0.05)
        p.word("AIR MINUM", 0, 0.68, 0.32, (30, 90, 160), PLAIN, 0.86)

    for column in range(4):
        for row in range(3):
            at, faces, colour, rough, metal, (low, plain) = bottle(0.0435, 0.312, (146, 196, 216), art, ((232, 104, 34), True), (0.47, 0.66), 61 + 4 * row + column, 0.34, 0.72, 0.05, 1.0, 8, 0.0011, 0.86, 0.07)
            place = np.array([(column - 1.5) * 0.0955, (row - 1) * 0.0975, 0.007])
            model.add(at + place, faces, np.clip(colour, 0, 250), rough, metal, (low + place, plain))
    return model


# ------------------------------------------------------------------------------------------------ what hangs on hooks


def hung(size, base, art, bulge=0.0, seed=0, hole=0.0085, gloss=0.30, blister=None):
    """A printed card with a hole at its top, and a blister of clear plastic on it, which is told by its middle and its
    halves as shares of the card. It bulges so far."""
    wide, high = size
    u, v = grid(int(wide / 0.0004), int(high / 0.0004))
    p = Print((u - 0.5) * wide, v * high, wide, high, base, seed)
    art(p)
    y = np.full(u.shape, -0.0012)
    low, plain = [np.array([[-wide / 2, -0.0012, 0], [wide / 2, -0.0012, 0], [wide / 2, -0.0012, high], [-wide / 2, -0.0012, high]])], [np.array([[0, 1, 2], [0, 2, 3]])]
    rough = np.full(u.shape, 0.46)
    if blister:
        a, b, c, d = blister
        edge = np.minimum(c * wide - np.abs(p.u - a * wide), d * high - np.abs(p.v - b * high))
        over = smooth(0.0, 0.0035, edge)
        y = y - bulge * over
        rough = np.where(edge > 0, 0.14, rough)
        # Its rim, and light that glides over it.
        p.over((244, 246, 248), 0.35 * smooth(0.0016, 0.0, np.abs(edge - 0.0008))).over(BLACK, 0.25 * smooth(0.0012, 0.0, np.abs(edge + 0.0010)))
        p.over((250, 251, 252), 0.30 * (edge > 0.002) * np.exp(-(((p.u - (a - 0.55 * c) * wide) / 0.0016) ** 2)))
        x0, x1, z0, z1 = (a - c) * wide, (a + c) * wide, (b - d) * high, (b + d) * high
        deep = -0.0012 - bulge
        low.append(np.array([[x0, -0.0012, z0], [x1, -0.0012, z0], [x1, -0.0012, z1], [x0, -0.0012, z1], [x0 + 0.002, deep, z0 + 0.002], [x1 - 0.002, deep, z0 + 0.002], [x1 - 0.002, deep, z1 - 0.002], [x0 + 0.002, deep, z1 - 0.002]]))
        plain.append(np.array([[4, 5, 6], [4, 6, 7], [0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]]) + 4)
    away = np.hypot(p.u, (p.v - high + hole) * 1.6)
    p.over((40, 42, 46), smooth(0.0046, 0.0040, away))
    at = np.stack([(u - 0.5) * wide, y, v * high], -1)
    return alone((at.reshape(-1, 3), net(*u.shape), p.colour.reshape(-1, 3), (rough + 0 * u).ravel(), np.zeros(u.size), (np.concatenate(low), np.concatenate(plain))))


def hookbrushes():
    def art(p):
        p.fade((236, 244, 250), 0.0, 0.8, 1.0).band((22, 84, 168), 0.80, 1.0).band((230, 60, 48), 0.785, 0.80)
        p.word("SIKAT GIGI", 0, 0.865, 0.050, WHITE, PLAIN, 0.86).lines((22, 84, 168), 0, 0.05, 0.7, 2, 0.018)
        # The brush, with its head above.
        p.plate((60, 80, 110), 0.03, 0.40, 0.115, 1.12, 0, 0.11, 0.35).plate((36, 150, 196), 0.0, 0.42, 0.105, 1.10, 0, 0.10).plate((150, 216, 238), -0.03, 0.42, 0.022, 1.02, 0, 0.02)
        p.plate((236, 120, 60), 0.0, 0.24, 0.070, 0.42, 0, 0.06)
        s = np.sin(p.v / 0.00055)
        bristles = p.within(0.115 * p.wide - np.abs(p.u)) * p.within(0.0135 - np.abs(p.v - 0.655 * p.high))
        p.over((246, 248, 250), bristles).over((60, 150, 220), 0.55 * bristles * smooth(0.0, 0.6, s))

    return hung((0.052, 0.212), (246, 248, 250), art, 0.012, 1, blister=(0.0, 0.405, 0.36, 0.355))


def hookbatteries():
    def art(p):
        p.fade((250, 206, 50), 0.0, 1.0, 0.5).band(BLACK, 0.70, 1.0).word("BATERAI", 0, 0.77, 0.12, YELLOW, WIDE, 0.84)
        for x in (-0.285, -0.095, 0.095, 0.285):
            p.plate((30, 31, 34), x, 0.36, 0.080, 0.33, 0, 0.012).plate((206, 150, 60), x, 0.36 + 0.185, 0.080, 0.075, 0, 0.012).plate((210, 212, 214), x, 0.61, 0.030, 0.018)
            p.over((255, 255, 255), 0.35 * p.within(0.080 * p.wide - np.abs(p.u - x * p.wide)) * p.within(0.30 * p.wide - np.abs(p.v - 0.36 * p.high)) * np.exp(-(((p.u - (x - 0.03) * p.wide) / 0.0011) ** 2)))
            p.word("AA", x, 0.30, 0.055, YELLOW, WIDE, 0.12)

    return hung((0.086, 0.118), (236, 184, 40), art, 0.013, 2, blister=(0.0, 0.36, 0.42, 0.30))


def hookcables():
    def art(p):
        p.fade((236, 238, 240), 0.0, 1.0, 0.6).band((226, 82, 34), 0.72, 1.0).word("KABEL USB", 0, 0.785, 0.075, WHITE, WIDE, 0.86)
        for r in (0.30, 0.265, 0.23):
            p.ring((150, 154, 160), 0.012, 0.355, r, 0.030, 0.5).ring((40, 42, 46), 0, 0.365, r, 0.026)
        p.plate((40, 42, 46), -0.05, 0.365, 0.055, 0.32, 0, 0.02).plate((206, 208, 212), -0.05, 0.60, 0.045, 0.05).plate((206, 208, 212), 0.11, 0.18, 0.040, 0.045).lines(BLACK, 0.0, 0.06, 0.6, 2, 0.03)

    return hung((0.080, 0.145), (224, 226, 228), art, 0.010, 3, blister=(0.0, 0.365, 0.42, 0.29))


def hookrazors():
    def art(p):
        p.fade((30, 70, 110), 0.0, 1.0, 0.8).band((244, 246, 248), 0.0, 0.10).word("ALAT CUKUR", 0, 0.80, 0.075, WHITE, WIDE, 0.88).word("3 MATA PISAU", 0, 0.715, 0.036, YELLOW, PLAIN, 0.8)
        for x in (-0.22, 0.22):
            p.plate((246, 190, 40), x, 0.33, 0.050, 0.36, 0.04, 0.04).plate((250, 226, 140), x - 0.02, 0.33, 0.012, 0.33, 0.04).plate((226, 228, 232), x, 0.585, 0.15, 0.050, 0.0, 0.02).plate((90, 94, 100), x, 0.592, 0.13, 0.010).plate((90, 94, 100), x, 0.574, 0.13, 0.010)

    return hung((0.086, 0.150), (22, 52, 88), art, 0.011, 4, blister=(0.0, 0.375, 0.43, 0.29))


def hookhairties():
    def art(p):
        p.fade((250, 214, 228), 0.0, 1.0, 0.8).band((200, 50, 110), 0.78, 1.0).word("Karet Rambut", 0, 0.845, 0.085, WHITE, SCRIPT, 0.86)
        paints = [(206, 40, 60), (240, 180, 50), (60, 150, 200), (90, 170, 90), (150, 90, 180), (240, 130, 60), (40, 44, 60), (230, 120, 160), (250, 246, 240)]
        for index, paint in enumerate(paints):
            x, y = (index % 3 - 1) * 0.29, 0.62 - 0.235 * (index // 3)
            p.ring(tuple(0.6 * it for it in paint), x + 0.012, y - 0.012, 0.115, 0.055).ring(paint, x, y, 0.115, 0.052).ring(tuple(0.4 * 250 + 0.6 * it for it in paint), x - 0.006, y + 0.008, 0.118, 0.012)

    return hung((0.090, 0.128), (246, 190, 212), art, 0.0, 5)


def hooksweets():
    def art(p):
        p.fade((60, 150, 90), 0.0, 1.0, 0.7).rays((250, 230, 120), 0, 0.36, 12, 0.35)
        for x, y, paint in [(-0.2, 0.34, RED), (0.05, 0.28, YELLOW), (0.24, 0.38, ORANGE), (0.02, 0.45, PINK)]:
            p.disc(tuple(0.6 * it for it in paint), x + 0.01, y - 0.01, 0.13, 0.09, 0.4).disc(paint, x, y, 0.125, 0.085, 0.4).disc(WHITE, x - 0.03, y + 0.02, 0.03, 0.015, 0.5, 0.8)
        p.word("PERMEN", 0, 0.76, 0.17, WHITE, COMIC, 0.92, (16, 60, 34)).word("ASEM MANIS", 0, 0.615, 0.055, YELLOW, PLAIN, 0.8).word("120 g", 0.0, 0.09, 0.05, WHITE, PLAIN, 0.5)

    return alone(bag((0.092, 0.026, 0.142), (32, 110, 62), art, 62, 0.24, 0.0006, 4, 6, 0.010, 0.45, 0.14, 0.8))


def main():
    path = begin()
    globals()[os.path.splitext(os.path.basename(path))[0]]().save(path)


if __name__ == "__main__":
    main()
