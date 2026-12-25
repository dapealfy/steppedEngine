"""What is printed in and around the mini markets and gas stations: the signs of
three made-up brands, their posters, price boards and what stands behind the
counter. Two chains of shops, cicak (a gecko) and NYALA 24 (alight all night),
and the fuel of SULUH (a torch)."""

import math
import random
from functools import lru_cache

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter

from .kit import WHITE, Ad, darker, face, lighter

SIDE = 1024
TEAL, SUN, DEEP = (0, 128, 122), (255, 205, 40), (0, 74, 78)
PLUM, LAMP, DUSK = (170, 16, 92), (255, 200, 44), (92, 6, 58)
COAL, AMBER, EMBER = (38, 41, 46), (255, 150, 16), (232, 88, 14)
INK, PAPER = (30, 32, 36), (250, 249, 245)
SNOW = (252, 252, 250)


# Signs in layers. Each is a mask as high as the sign, so that the same shapes
# can be printed here and stand out of the wall in the game (see signs.py).

HIGH = 480


def smooth(points, steps=14):
    """A curve through places that may carry more numbers, such as a radius."""
    points = np.array(points, float)
    ends = np.vstack([2 * points[0] - points[1], points, 2 * points[-1] - points[-2]])
    line = []
    for a, b, c, d in zip(ends, ends[1:], ends[2:], ends[3:]):
        for t in np.linspace(0, 1, steps, endpoint=False):
            line.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3))
    return np.array([*line, points[-1]])


def limb(pen, points, at, size):
    for x, y, r in smooth(points):
        x, y, r = at[0] + x * size, at[1] + y * size, r * size
        pen.ellipse((x - r, y - r, x + r, y + r), fill=255)


def gecko(pen, at, size):
    """Seen from above, on its way up a wall."""
    limb(pen, [(-0.30, 1.00, 0.012), (-0.58, 0.86, 0.040), (-0.62, 0.62, 0.070), (-0.38, 0.42, 0.100), (-0.13, 0.27, 0.135), (0.01, 0.03, 0.165), (0.03, -0.22, 0.150), (0.05, -0.43, 0.105), (0.13, -0.62, 0.165), (0.19, -0.80, 0.115), (0.22, -0.90, 0.060)], at, size)
    legs = [
        [(-0.05, -0.27), (-0.34, -0.29), (-0.47, -0.58)],
        [(0.12, -0.26), (0.42, -0.16), (0.63, -0.40)],
        [(-0.17, 0.26), (-0.45, 0.10), (-0.70, 0.24)],
        [(-0.02, 0.24), (0.27, 0.28), (0.38, 0.60)],
    ]
    for leg in legs:
        limb(pen, [(x, y, r) for (x, y), r in zip(leg, (0.085, 0.066, 0.052))], at, size)
        (kx, ky), (hx, hy) = leg[1], leg[2]
        way = math.atan2(hy - ky, hx - kx)
        for spread in (-1.15, -0.42, 0.38, 1.10):
            a = way + spread
            tip = (hx + 0.17 * math.cos(a), hy + 0.17 * math.sin(a))
            limb(pen, [(hx, hy, 0.036), (0.5 * (hx + tip[0]), 0.5 * (hy + tip[1]), 0.030), (*tip, 0.050)], at, size)


def eyes(pen, at, size):
    for x, y in ((0.045, -0.70), (0.265, -0.655)):
        r = 0.038 * size
        pen.ellipse((at[0] + x * size - r, at[1] + y * size - r, at[0] + x * size + r, at[1] + y * size + r), fill=255)


def flame(pen, at, size, lean=0.0):
    side = [(0.00, 0.98), (-0.40, 0.88), (-0.66, 0.52), (-0.60, 0.12), (-0.34, -0.22), (-0.12, -0.56), (0.04, -1.00)]
    back = [(0.04, -1.00), (0.12, -0.60), (0.40, -0.26), (0.64, 0.14), (0.64, 0.54), (0.40, 0.88), (0.00, 0.98)]
    outline = [*smooth(side), *smooth(back)]
    pen.polygon([(at[0] + (x + lean * (0.98 - y)) * size, at[1] + y * size) for x, y in outline], fill=255)


class Sign:
    """Layers of (colour, how far it stands out in metres, mask), all of one size.
    `at` counts the width that is already taken, in pixels."""

    def __init__(self, back):
        self.back, self.layers, self.wide = back, [], 0

    def layer(self, colour, out):
        mask = Image.new("L", (HIGH * 9, HIGH), 0)
        self.layers.append((colour, out, mask))
        return ImageDraw.Draw(mask), mask

    def words(self, words, font, high, middle, colour, out=0.07, space=0.0, slant=0.0, at=None):
        """`high` and `middle` in shares of the height of the sign, for capital letters."""
        letters = face(font, 1000)
        box = letters.getbbox("H")
        size = int(1000 * high * HIGH / (box[3] - box[1]))
        letters = face(font, size)
        top, foot = letters.getbbox("H")[1], letters.getbbox("H")[3]
        pen, mask = self.layer(colour, out)
        x = self.wide if at is None else at
        for letter in words:
            pen.text((x, middle * HIGH - 0.5 * (top + foot)), letter, font=letters, fill=255)
            x += letters.getlength(letter) + space * HIGH
        if slant:
            y = middle * HIGH
            sheared = mask.transform(mask.size, Image.AFFINE, (1, slant, -slant * y, 0, 1, 0), Image.BICUBIC)
            mask.paste(sheared)
        self.wide = max(self.wide, mask.getbbox()[2])
        return self

    def closed(self):
        """Cut to what is on it."""
        left = min(mask.getbbox()[0] for _, _, mask in self.layers)
        right = max(mask.getbbox()[2] for _, _, mask in self.layers)
        self.layers = [(colour, out, mask.crop((left, 0, right, HIGH))) for colour, out, mask in self.layers]
        self.wide = right - left
        return self

    def printed(self, size, share=1.0, back=None):
        """On a board of this many pixels. The sign is as high as this share of it."""
        big = Image.new("RGB", (size[0] * 2, size[1] * 2), back or self.back)
        high = int(2 * size[1] * share)
        wide = int(self.wide * high / HIGH)
        corner = ((big.width - wide) // 2, (big.height - high) // 2)
        for colour, _, mask in self.layers:
            big.paste(colour, corner, mask.resize((wide, high), Image.LANCZOS))
        return big.resize(size, Image.LANCZOS)


def badge(sign, colour, x, r, out=0.05):
    pen, _ = sign.layer(colour, out)
    middle = 0.5 * HIGH
    pen.ellipse((x - r, middle - r, x + r, middle + r), fill=255)
    sign.wide = max(sign.wide, int(x + r))


@lru_cache(None)
def cicak(parts="mark name"):
    sign = Sign(TEAL)
    if "mark" in parts:
        badge(sign, SUN, 0.41 * HIGH, 0.41 * HIGH)
        pen, mask = sign.layer(DEEP, 0.075)
        gecko(pen, (0.40 * HIGH, 0.495 * HIGH), 0.345 * HIGH)
        holes = Image.new("L", mask.size, 0)
        eyes(ImageDraw.Draw(holes), (0.40 * HIGH, 0.495 * HIGH), 0.345 * HIGH)
        mask.paste(ImageChops.subtract(mask, holes))
        sign.wide += int(0.16 * HIGH)
    if "name" in parts:
        start = sign.wide
        sign.words("cicak", "black", 0.52, 0.42, SNOW, 0.09, 0.012, at=start)
        sign.words("MINIMARKET", "heavy", 0.125, 0.885, SUN, 0.05, 0.052, at=start + 0.03 * HIGH)
    return sign.closed()


@lru_cache(None)
def nyala(parts="mark name"):
    sign = Sign(PLUM)
    if "name" in parts:
        sign.words("NYALA", "archivo", 0.62, 0.5, SNOW, 0.09, 0.03)
    if "mark" not in parts:
        return sign.closed()
    x, r = sign.wide + 0.56 * HIGH, 0.31 * HIGH
    pen, _ = sign.layer(LAMP, 0.05)
    points = 16
    for index in range(points):
        a, b = math.tau * index / points, 0.105
        reach = (0.47 if index % 2 == 0 else 0.42) * HIGH
        pen.polygon([(x + r * 0.96 * math.cos(a - b), 0.5 * HIGH + r * 0.96 * math.sin(a - b)), (x + reach * math.cos(a), 0.5 * HIGH + reach * math.sin(a)), (x + r * 0.96 * math.cos(a + b), 0.5 * HIGH + r * 0.96 * math.sin(a + b))], fill=255)
    pen.ellipse((x - r, 0.5 * HIGH - r, x + r, 0.5 * HIGH + r), fill=255)
    sign.wide = int(x + 0.47 * HIGH)
    letters = face("archivo", 200)
    box = letters.getbbox("24")
    letters = face("archivo", int(200 * 0.30 * HIGH / (box[3] - box[1])))
    box = letters.getbbox("24")
    pen, _ = sign.layer(PLUM, 0.075)
    pen.text((x - 0.5 * (box[0] + box[2]), 0.5 * HIGH - 0.5 * (box[1] + box[3])), "24", font=letters, fill=255)
    return sign.closed()


def torch(sign, x, size=0.46, outs=(0.05, 0.075, 0.1)):
    for colour, out, (dx, dy, by) in ((EMBER, outs[0], (0, 0, 1.0)), (AMBER, outs[1], (0.02, 0.17, 0.74)), (SNOW, outs[2], (0.03, 0.40, 0.42))):
        pen, _ = sign.layer(colour, out)
        flame(pen, (x + dx * size * HIGH, (0.5 + dy * size) * HIGH), by * size * HIGH, 0.07)
    sign.wide = max(sign.wide, int(x + 0.72 * size * HIGH))


@lru_cache(None)
def suluh(parts="mark name"):
    sign = Sign(COAL)
    if "mark" in parts:
        torch(sign, 0.36 * HIGH)
        sign.wide += int(0.10 * HIGH)
    if "name" in parts:
        sign.words("SULUH", "black", 0.56, 0.5, SNOW, 0.09, 0.03, 0.16)
    return sign.closed()


@lru_cache(None)
def kiosk():
    """The shop at the gas station."""
    sign = Sign(COAL)
    torch(sign, 0.30 * HIGH, 0.40)
    sign.wide += int(0.14 * HIGH)
    sign.words("kios", "black", 0.44, 0.5, AMBER, 0.08, 0.012)
    sign.wide += int(0.16 * HIGH)
    sign.words("suluh", "black", 0.44, 0.5, SNOW, 0.08, 0.012)
    return sign.closed()


SIGNS = {"cicak": cicak, "nyala": nyala, "suluh": suluh, "kiosk": kiosk}
# How much of the height of its board each of them takes.
SHARES = {"cicak": 0.72, "nyala": 0.72, "suluh": 0.66, "kiosk": 0.78}


def strip(name, stripe, size=(1024, 160)):
    """The board over a shop, as it is seen from far away. Its ends go on in both directions."""
    sign, share = SIGNS[name](), SHARES[name]
    board = sign.printed(size, share)
    pen = ImageDraw.Draw(board)
    for top, foot, colour in stripe:
        pen.rectangle((0, int(top * size[1]), size[0], int(foot * size[1]) - 1), fill=colour)
    return board


def square(back, draw, size=256, edge=None):
    ad = Ad(size, size, back)
    draw(ad)
    if edge:
        ad.box(1.5, 1.5, 98.5, 98.5, None, 6, edge, 2.2)
    return ad.done()


def stamped(ad, sign, x, y, wide):
    """A sign on a poster."""
    by = wide * ad.unit / sign.wide
    for colour, _, mask in sign.layers:
        ad.paste(colour, x * ad.unit, y * ad.unit, mask.resize((max(1, int(sign.wide * by)), max(1, int(HIGH * by))), Image.LANCZOS))


def stacked(sign, back, mark, name):
    """For the box on a pole: the emblem above the name. Both are as wide as so many hundredths."""
    ad = Ad(256, 256, back)
    stamped(ad, sign("mark"), 50, 36, mark)
    stamped(ad, sign("name"), 50, 80, name)
    return ad.done()


def poster(back, seed=1):
    return Ad(256, 384, back, seed)


# Cicak: teal and yellow, round and friendly.

def cicak_posters():
    a = poster(SUN)
    a.rays(50, 92, 20, (255, 226, 110), 0.9)
    a.box(0, 0, 100, 25, TEAL)
    a.text(50, 12.5, "PEKAN HEMAT", "black", WHITE, wide=86)
    a.product("juices", 50, 82, wide=88, shadow=(0, 3, 3, 0.3))
    a.price(74, 44, 17, "10K", "2 BOTOL", fill=(226, 40, 40), ink=WHITE, font="black", turn=8, edge=WHITE)
    a.text(50, 124, "AMBIL 2", "black", DEEP, wide=76)
    a.box(0, 135, 100, 150, TEAL)
    stamped(a, cicak(), 50, 142.5, 44)
    b = poster((236, 246, 244))
    b.box(0, 62, 100, 150, TEAL)
    b.stack(50, 7, [("ES KOPI", "black", DEEP), ("SUSU AREN", "black", (196, 106, 24))], 84, 2.5)
    b.product("iced_coffee", 50, 90, tall=84, shadow=(0, 2, 3, 0.3))
    b.price(80, 112, 16, "12K", "SEGAR!", fill=SUN, ink=DEEP, font="black", turn=-8, edge=WHITE)
    b.text(50, 142, "dari mesin kopi kami", "medium", WHITE, wide=70)
    c = poster((224, 48, 40))
    c.dots((240, 78, 58), 70, 150, 6, 0.3, 0.8)
    c.text(50, 13, "MIE CUP", "black", SUN, wide=84)
    c.text(50, 30, "BELI 2 GRATIS 1", "black", WHITE, wide=84)
    c.product("noodles", 50, 80, wide=90, shadow=(0, 3, 3, 0.4))
    c.box(6, 114, 94, 130, SUN, 5)
    c.text(50, 122, "AIR PANAS GRATIS", "black", (150, 20, 16), wide=76)
    stamped(c, cicak(), 50, 141, 42)
    d = poster((122, 206, 226))
    d.dots((160, 226, 240), 0, 90, 8, 0.7, 0.3)
    d.text(50, 14, "ES KRIM", "black", WHITE, wide=84, edge=DEEP, thick=1.6)
    d.product("popsicles", 50, 72, wide=84, shadow=(0, 3, 3, 0.25))
    d.price(24, 112, 17, "5K", "MULAI", fill=(255, 90, 130), ink=WHITE, font="black", turn=10, edge=WHITE)
    d.text(68, 116, "buka", "black", DEEP, wide=34)
    d.text(68, 127, "kotaknya!", "black", DEEP, wide=48)
    d.box(0, 138, 100, 150, TEAL)
    d.text(50, 144, "ADA DI DEPAN KASIR", "black", WHITE, wide=78)
    return [it.done() for it in (a, b, c, d)]


# NYALA 24: plum and lamplight, awake all night.

def nyala_posters():
    a = poster(DUSK)
    a.glow(50, 82, 70, (232, 60, 120), 0.9)
    a.text(50, 12, "LAPAR TENGAH", "archivo", WHITE, wide=88)
    a.text(50, 27, "MALAM?", "archivo", LAMP, wide=70)
    a.product("fried_chicken", 50, 78, wide=92, shadow=(0, 3, 3, 0.5))
    a.price(76, 50, 15, "9K", "PER POTONG", fill=LAMP, ink=DUSK, font="archivo", turn=8)
    a.text(50, 118, "AYAM KRISPI", "archivo", WHITE, wide=84)
    a.text(50, 130, "panas dari dapur, 24 jam", "medium", LAMP, wide=76)
    stamped(a, nyala(), 50, 142, 40)
    b = poster((255, 224, 170))
    b.text(50, 13, "ROTI", "archivo", PLUM, wide=66)
    b.text(50, 36, "HANGAT", "archivo", DUSK, wide=84)
    b.product("croissants", 50, 84, wide=90, shadow=(0, 3, 3, 0.35))
    b.box(0, 118, 100, 150, PLUM)
    b.text(50, 126, "TIAP PAGI JAM 5", "archivo", LAMP, wide=80)
    b.text(50, 140, "mulai 7,5K", "archivo", WHITE, wide=62)
    c = poster(LAMP)
    c.rays(50, 82, 18, (255, 222, 120), 0.9)
    c.product("boba", 50, 86, tall=84, shadow=(0, 2, 3, 0.35))
    c.box(0, 0, 100, 34, PLUM)
    c.text(50, 11, "TEH SUSU BOBA", "archivo", WHITE, wide=86)
    c.text(50, 25, "BESAR 15K", "archivo", LAMP, wide=70)
    c.text(50, 140, "DINGIN TERUS", "archivo", DUSK, wide=82)
    d = poster((40, 92, 176))
    d.glow(50, 70, 70, (120, 190, 255), 0.9)
    d.product("phone", 50, 76, tall=74, shadow=(0, 3, 3, 0.4))
    d.text(50, 12, "BAYAR LISTRIK", "archivo", WHITE, wide=86)
    d.text(50, 25, "PULSA & PAKET DATA", "archivo", LAMP, wide=86)
    d.box(0, 122, 100, 150, PLUM)
    d.text(50, 130, "DI KASIR KAMI", "archivo", WHITE, wide=76)
    d.text(50, 142, "langsung masuk", "medium", LAMP, wide=52)
    return [it.done() for it in (a, b, c, d)]


def suluh_posters():
    a = poster(COAL)
    a.glow(50, 84, 66, EMBER, 0.85)
    a.text(50, 13, "NGOPI DULU,", "black", WHITE, wide=84)
    a.text(50, 27, "JALAN LAGI", "black", AMBER, wide=84)
    a.product("latte", 50, 80, wide=80, shadow=(0, 3, 3, 0.5))
    a.price(76, 108, 15, "14K", "", fill=AMBER, ink=COAL, font="black", turn=-8)
    stamped(a, kiosk(), 50, 139, 66)
    b = poster(AMBER)
    b.shape([(0, 96), (100, 70), (100, 150), (0, 150)], COAL)
    b.text(50, 13, "ISI PENUH,", "black", COAL, wide=82)
    b.text(50, 28, "GRATIS AIR", "black", WHITE, wide=82)
    b.product("coconut", 50, 74, wide=74, shadow=(0, 3, 3, 0.4))
    b.text(50, 116, "tiap 30 liter", "black", AMBER, wide=70)
    b.text(50, 128, "tukar struk di kasir", "medium", WHITE, wide=70)
    stamped(b, suluh(), 50, 141, 40)
    return [it.done() for it in (a, b)]


def board(words, back, ink, mark=None, size=(512, 56), font="black"):
    ad = Ad(*size, back)
    if mark:
        ad.box(0, 0, 2.2, ad.tall, mark)
        ad.box(97.8, 0, 100, ad.tall, mark)
    ad.text(50, 0.5 * ad.tall, words, font, ink, high=0.50 * ad.tall, most=88)
    return ad.done()


def menu(back, ink, accent, title, font, items):
    """The lit board over the counter: three things to eat with their prices."""
    ad = Ad(512, 256, back)
    ad.text(50, 5.5, title, font, ink, high=5.4, most=90)
    for index, (what, words, price) in enumerate(items):
        x = 18 + 32 * index
        ad.box(x - 15, 11, x + 15, 47.5, lighter(back, 0.12), 2.0)
        tall = what in ("iced_coffee", "boba", "burger")
        ad.product(what, x, 23.5, wide=None if tall else 25, tall=21.5 if tall else None, shadow=(0, 0.8, 1, 0.35))
        ad.text(x, 38.5, words, font, ink, high=3.0, most=27)
        ad.text(x, 44, price, font, accent, high=3.6, most=20)
    return ad.done()


def doorway(back, accent, ink, font):
    """What sticks to a door: hours, how to pay, what is not allowed."""
    ad = Ad(256, 256, back)
    ad.text(50, 17, "BUKA", font, ink, high=10)
    ad.text(50, 40, "24", font, accent, high=27)
    ad.text(50, 63, "JAM", font, ink, high=10)
    for index, x in enumerate((17, 39, 61, 83)):
        ad.ball(x, 85, 9.4, WHITE)
        ad.ball(x, 85, 9.4, None, (204, 30, 34), 1.7)
        dark = (40, 40, 44)
        if index == 0:
            ad.box(x - 5, 84.4, x + 3, 86.4, dark)
            ad.box(x + 3.6, 84.4, x + 5.6, 86.4, (230, 110, 30))
        elif index == 1:
            ad.ball(x, 84, 3.4, dark)
            ad.box(x - 4.6, 86, x + 4.6, 88.4, dark, 1.2)
        elif index == 2:
            ad.box(x - 2.6, 80, x + 2.6, 90, dark, 0.8)
        else:
            ad.box(x - 5, 82.4, x + 5, 88.4, dark, 1)
            ad.ball(x, 85.4, 1.9, WHITE)
        ad.line([(x - 6.4, 78.6), (x + 6.4, 91.4)], (204, 30, 34), 1.6)
    return ad.done()


def shop_page(name, stripe, posters, colours, font, items, boards):
    back, accent, deep = colours
    page = Image.new("RGB", (SIDE, SIDE), back)
    page.paste(strip(name, stripe), (0, 0))
    for index, picture in enumerate(posters):
        page.paste(picture, (256 * index, 160))
    page.paste(stacked(SIGNS[name], back, 58, 80), (0, 544))
    page.paste(doorway(deep, accent, SNOW, font), (256, 544))
    page.paste(menu(deep, SNOW, accent, "SIAP SAJI", font, items), (512, 544))
    for index, words in enumerate(boards):
        page.paste(board(words, back, SNOW, accent, font=font), (512 * (index % 2), 800 + 56 * (index // 2)))
    return page


BOARDS = ["MINUMAN DINGIN", "MAKANAN RINGAN", "MIE & SEMBAKO", "SABUN & RUMAH", "KASIR", "ES KRIM", "KOPI & ROTI", "PROMO MINGGU INI"]


def cicak_page():
    stripe = [(0.0, 0.045, DEEP), (0.93, 1.0, SUN)]
    items = [("fried_chicken", "AYAM KRISPI", "9K"), ("iced_coffee", "ES KOPI SUSU", "12K"), ("donuts", "DONAT", "6,5K")]
    return shop_page("cicak", stripe, cicak_posters(), (TEAL, SUN, DEEP), "black", items, BOARDS)


def nyala_page():
    stripe = [(0.0, 0.05, LAMP), (0.95, 1.0, LAMP)]
    items = [("burger", "BURGER MALAM", "18K"), ("latte", "KOPI PANAS", "10K"), ("croissants", "ROTI HANGAT", "7,5K")]
    return shop_page("nyala", stripe, nyala_posters(), (PLUM, LAMP, DUSK), "archivo", items, BOARDS)


# The gas station.

def prices():
    """The front of the tall sign at the street: what a litre costs."""
    ad = Ad(256, 640, COAL)
    ad.box(0, 0, 100, 74, COAL)
    pen, mask = ad.layer()
    for colour, (dy, by) in ((EMBER, (0, 1.0)), (AMBER, (0.17, 0.74)), (SNOW, (0.40, 0.42))):
        mask, pen = ad.layer()
        flame(pen, (50 * ad.unit, (27 + dy * 23) * ad.unit), by * 23 * ad.unit, 0.07)
        ad.lay(colour, mask)
    ad.text(50, 63, "SULUH", "black", SNOW, wide=78, slant=0.16)
    rows = [("SULUH 90", "10,2K", (74, 160, 84)), ("SULUH 92", "12,8K", (60, 120, 206)), ("SULUH 98", "14,6K", (206, 48, 44)), ("SOLAR", "13,4K", (230, 186, 40))]
    for index, (what, price, colour) in enumerate(rows):
        y = 78 + 36 * index
        ad.box(4, y, 96, y + 33, (16, 17, 20), 2.5)
        ad.box(4, y, 96, y + 11, colour, 2.5)
        ad.box(4, y + 6, 96, y + 11, colour)
        ad.text(50, y + 5.8, what, "black", SNOW, high=6.4)
        ad.text(50, y + 22, price, "bebas", (255, 176, 40), high=15.5)
    ad.box(4, 224, 96, 246, AMBER, 2.5)
    ad.text(50, 235, "BUKA 24 JAM", "black", COAL, wide=78)
    return ad.done()


def number(count):
    ad = Ad(128, 128, AMBER)
    ad.text(50, 50, str(count), "black", COAL, high=62)
    return ad.done()


def air():
    ad = Ad(256, 128, (28, 96, 168))
    ad.text(50, 16, "ANGIN & AIR", "black", WHITE, wide=86)
    ad.text(50, 37, "GRATIS", "black", (255, 214, 60), wide=50)
    return ad.done()


def caution():
    ad = Ad(256, 128, WHITE)
    for index, words in enumerate(("DILARANG", "MATIKAN")):
        x = 26 + 48 * index
        ad.ball(x, 19, 13, WHITE, (204, 30, 34), 2.6)
        if index == 0:
            ad.box(x - 8, 18, x + 4, 21, INK)
            ad.box(x + 5, 18, x + 8, 21, (230, 110, 30))
        else:
            ad.box(x - 4, 11, x + 4, 27, INK, 1)
            ad.box(x - 3, 13, x + 3, 24, (150, 190, 220))
        ad.line([(x - 9, 10), (x + 9, 28)], (204, 30, 34), 2.4)
        ad.text(x, 38, words, "black", (204, 30, 34), high=4.6, most=44)
        ad.text(x, 45, ("MEROKOK", "PONSEL & MESIN")[index], "black", INK, high=4.6, most=44)
    return ad.done()


# Which of its seven bars a digit lights: the top, both on the right, the bottom, both on the
# left, and the one in the middle.
DIGITS = {"0": "abcdef", "1": "bc", "2": "abged", "3": "abgcd", "4": "fgbc", "5": "afgcd", "6": "afgedc", "7": "abc", "8": "abcdefg", "9": "abcdfg"}
BARS = {"a": (0, 0, 1, 0), "b": (1, 0, 1, 1), "c": (1, 1, 1, 2), "d": (0, 2, 1, 2), "e": (0, 1, 0, 2), "f": (0, 0, 0, 1), "g": (0, 1, 1, 1)}


def digits(ad, words, right, y, high, ink, faint):
    """Numbers as fuel pumps show them, which end at a place."""
    wide, thick = 0.44 * high, 0.115 * high
    x = right
    for one in reversed(words):
        if one in ".,":
            ad.box(x - 0.1 * thick, y + high - 0.5 * thick, x + 1.1 * thick, y + high + 0.7 * thick, ink)
            x -= 1.9 * thick
            continue
        x -= wide
        for bar in sorted(BARS, key=lambda it: it in DIGITS[one]):
            a, b, c, d = BARS[bar]
            half = 0.5 * thick
            box = (x + a * wide - half + (b == d) * thick, y + b * 0.5 * high - half + (a == c) * thick, x + c * wide + half - (b == d) * thick, y + d * 0.5 * high + half - (a == c) * thick)
            ad.box(*box, ink if bar in DIGITS[one] else faint, 0.3 * thick)
        x -= 0.52 * wide


def counter():
    """What a pump shows: how much it is, how many litres, and what one of them costs."""
    ad = Ad(256, 128, (12, 13, 15))
    for index, (what, number) in enumerate((("RUSO (K)", "100,0"), ("LITER", "9,80"), ("K / LITER", "10,2"))):
        y = 1.6 + 16 * index
        ad.box(34, y, 98, y + 14.8, (176, 196, 178), 1)
        digits(ad, number, 94.5, y + 2.7, 9.4, (24, 30, 30), (168, 188, 170))
        ad.text(17.5, y + 7.4, what, "black", SNOW, high=4.2, most=30)
    return ad.done()


def plate():
    """The name on the head of a pump."""
    ad = Ad(256, 64, COAL)
    stamped(ad, suluh("mark name"), 50, 12.5, 66)
    return ad.done()


def suluh_page():
    page = Image.new("RGB", (SIDE, SIDE), COAL)
    page.paste(strip("suluh", [(0.90, 1.0, AMBER)]), (0, 0))
    page.paste(strip("kiosk", [(0.92, 1.0, AMBER)]), (0, 160))
    page.paste(prices(), (0, 320))
    page.paste(stacked(suluh, COAL, 38, 80), (256, 320))
    for index in range(4):
        page.paste(number(index + 1), (256 + 128 * (index % 2), 576 + 128 * (index // 2)))
    for index, picture in enumerate(suluh_posters()):
        page.paste(picture, (512 + 256 * index, 320))
    page.paste(air(), (512, 704))
    page.paste(caution(), (768, 704))
    page.paste(doorway(COAL, AMBER, SNOW, "black"), (512, 704 + 128))
    page.paste(board("KASIR", COAL, SNOW, AMBER, (256, 64)), (768, 832))
    page.paste(board("MINUMAN", COAL, SNOW, AMBER, (256, 64)), (768, 896))
    page.paste(counter(), (256, 832))
    page.paste(plate(), (0, 960))
    page.paste(board("MASUK", COAL, AMBER, None, (256, 64)), (256, 960))
    page.paste(board("KELUAR", COAL, AMBER, None, (256, 64)), (768, 960))
    return page


# What stands behind the counter and in cartons on the floor.

PACKS = [
    ((196, 28, 34), WHITE), ((24, 48, 108), (226, 190, 90)), ((236, 236, 230), (30, 90, 170)), ((22, 92, 62), (238, 214, 130)), ((28, 28, 32), (214, 170, 80)),
    ((120, 22, 40), (240, 214, 150)), ((92, 152, 196), WHITE), ((228, 176, 48), (120, 24, 20)), ((214, 214, 210), (200, 30, 40)), ((92, 58, 34), (240, 214, 150)),
    ((44, 120, 130), WHITE), ((150, 150, 156), (30, 32, 40)),
]


def cigarettes():
    """Rows of small packs in a cabinet, each with its price under it."""
    scale = 2
    image = Image.new("RGB", (1024 * scale, 512 * scale), (226, 226, 222))
    pen, dice = ImageDraw.Draw(image), random.Random(24)
    rows, high = 5, 512 * scale / 5
    for row in range(rows):
        top = row * high
        pen.rectangle((0, top, image.width, top + high * 0.80), fill=(66, 66, 70))
        x = 10 * scale
        while x < image.width - 40 * scale:
            back, ink = dice.choice(PACKS)
            style, wide = dice.randrange(4), 33 * scale
            for _ in range(dice.randint(2, 4)):
                if x + wide > image.width - 10 * scale:
                    break
                y0, y1 = top + high * 0.16, top + high * 0.80
                pen.rectangle((x, y0, x + wide, y1), fill=back)
                pen.rectangle((x, y0, x + wide, y0 + 0.2 * (y1 - y0)), fill=darker(back, 0.18) if style % 2 else ink)
                middle = 0.5 * (y0 + y1) + 4 * scale
                if style == 0:
                    pen.ellipse((x + 6 * scale, middle - 10 * scale, x + wide - 6 * scale, middle + 11 * scale), outline=ink, width=3 * scale)
                elif style == 1:
                    pen.polygon([(x + wide / 2, middle - 13 * scale), (x + wide - 5 * scale, middle + 8 * scale), (x + 5 * scale, middle + 8 * scale)], fill=ink)
                elif style == 2:
                    pen.rectangle((x + 4 * scale, middle - 5 * scale, x + wide - 4 * scale, middle + 5 * scale), fill=ink)
                else:
                    pen.line([(x + 5 * scale, middle + 10 * scale), (x + wide - 5 * scale, middle - 10 * scale)], fill=ink, width=5 * scale)
                pen.line([(x + wide, y0), (x + wide, y1)], fill=(20, 20, 22), width=2 * scale)
                x += wide + 2 * scale
            x += dice.randint(2, 6) * scale
        pen.rectangle((0, top + high * 0.80, image.width, top + high), fill=(238, 238, 234))
        letters, x = face("heavy", 12 * scale), 14 * scale
        while x < image.width - 40 * scale:
            pen.rounded_rectangle((x, top + high * 0.835, x + 52 * scale, top + high * 0.965), 3 * scale, fill=(255, 230, 90))
            pen.text((x + 26 * scale, top + high * 0.90), f"{dice.randint(18, 42)}{dice.choice(('K', ',5K'))}", font=letters, fill=INK, anchor="mm")
            x += dice.randint(66, 92) * scale
        shade = Image.fromarray(np.linspace(150, 0, int(high * 0.22)).astype(np.uint8)[:, None].repeat(image.width, 1))
        image.paste((10, 10, 12), (0, int(top)), shade)
    return image.resize((1024, 512), Image.LANCZOS)


def carton(back, band, title, line, draw):
    ad = Ad(256, 256, back)
    ad.box(0, 62, 100, 88, band)
    draw(ad)
    ad.text(50, 71, title, "black", WHITE, high=11, most=90)
    ad.text(50, 82, line, "medium", WHITE, high=5, most=80)
    ad.line([(0, 3), (100, 3)], darker(back, 0.12), 1.2)
    return ad.done()


def cartons():
    kraft = (190, 146, 98)

    def drops(ad):
        for x, y, r in ((36, 34, 13), (62, 28, 9), (60, 48, 7)):
            ad.ball(x, y + r * 0.3, r, (42, 126, 196))
            ad.shape([(x - r * 0.88, y - r * 0.1), (x + r * 0.88, y - r * 0.1), (x, y - r * 1.7)], (42, 126, 196))

    def bowl(ad):
        for index in range(7):
            ad.line([(28 + 7 * index, 34), (33 + 7 * index, 18 + 3 * (index % 2)), (36 + 7 * index, 34)], (230, 170, 40), 2.4)
        ad.pen().pieslice(ad.px(22, 10, 78, 58), 0, 180, fill=(196, 36, 32))

    def sprout(ad):
        ad.ball(50, 34, 17, (232, 176, 40))
        ad.shape([(50, 6), (62, 26), (38, 26)], (232, 176, 40))
        ad.ball(44, 38, 5, (250, 220, 120))

    def cow(ad):
        ad.box(38, 14, 62, 54, WHITE, 3)
        ad.shape([(38, 20), (62, 20), (56, 8), (44, 8)], (222, 226, 230))
        ad.ball(50, 38, 8, (70, 140, 210))

    return [
        carton(kraft, (34, 104, 178), "AIR MINERAL", "24 botol x 600 ml", drops),
        carton((202, 160, 110), (190, 34, 32), "MIE INSTAN", "40 bungkus, rasa ayam", bowl),
        carton(kraft, (222, 150, 24), "MINYAK GORENG", "12 x 1 liter", sprout),
        carton((214, 178, 130), (52, 128, 200), "SUSU SEGAR", "40 kotak x 200 ml", cow),
    ]


def newspapers():
    """A rack of papers and magazines."""
    dice = random.Random(3)
    ad = Ad(512, 256, (60, 62, 66))
    for row in range(2):
        for column in range(6):
            x, y = 1.5 + 16.4 * column, 2 + 24.5 * row
            back = [(236, 232, 222), (200, 40, 60), (40, 110, 150), (240, 190, 60), (60, 130, 90), (228, 120, 150)][(column + 2 * row) % 6]
            ad.box(x, y, x + 15, y + 21.5, back)
            ink = INK if sum(back) > 480 else WHITE
            ad.text(x + 7.5, y + 3, ("PAGI", "GAYA", "RODA", "DAPUR", "KEBUN", "OMBAK")[(column + row) % 6], "archivo", ink, high=3.4, most=13)
            tone = tuple(int(0.5 * (a + b)) for a, b in zip(back, (dice.randint(40, 220), dice.randint(40, 220), dice.randint(40, 220))))
            ad.box(x + 1.4, y + 6, x + 13.6, y + 15, tone)
            for line in range(3):
                ad.box(x + 1.4, y + 16.2 + 1.6 * line, x + dice.uniform(9, 13.6), y + 16.9 + 1.6 * line, ink)
        ad.box(0, 23.6 + 24.5 * row, 100, 26.2 + 24.5 * row, (150, 152, 156))
    return ad.done()


FLAVOURS = [
    ("COKLAT", (104, 58, 32), (74, 40, 24)), ("STROBERI", (226, 60, 104), (250, 150, 178)), ("MANGGA", (248, 158, 24), (255, 214, 84)),
    ("KELAPA", (20, 142, 122), (244, 248, 240)), ("TARO", (118, 78, 172), (186, 150, 220)), ("VANILA", (34, 104, 188), (252, 236, 194)),
]


def stick(word, back, ice):
    """An ice cream bar in its wrapper, from above."""
    ad = Ad(64, 128, back)
    ad.fade(lighter(back, 0.22), darker(back, 0.12))
    ad.shape([(0, 128), (100, 84), (100, 190), (0, 190)], lighter(back, 0.62))
    ad.box(29, 66, 71, 146, darker(back, 0.35), 19)
    ad.box(27, 62, 69, 142, ice, 19)
    ad.box(35, 72, 40, 122, lighter(ice, 0.55), 2.5)
    ad.box(42, 142, 54, 172, (222, 186, 134), 4)
    ad.text(50, 36, word, "black", WHITE, wide=min(86, 15 * len(word)))
    # Both ends of the foil are pressed flat.
    for y in (0, 188):
        ad.box(0, y, 100, y + 12, lighter(back, 0.35))
        for line in range(4):
            ad.box(0, y + 1.6 + 2.8 * line, 100, y + 2.8 + 2.8 * line, darker(back, 0.15))
    return ad.done()


def lid(word, back, ice):
    """The lid of a cup of ice cream."""
    ad = Ad(64, 64, lighter(back, 0.75))
    ad.ball(50, 50, 43, back)
    for x, y, r in ((38, 60, 17), (61, 61, 17), (50, 46, 17)):
        ad.ball(x, y, r + 2, darker(back, 0.3))
        ad.ball(x, y, r, ice)
        ad.ball(x - 5, y - 6, 4, lighter(ice, 0.6))
    ad.text(50, 21, word, "black", WHITE, high=12, most=52)
    return ad.done()


def ices():
    page = Image.new("RGB", (256, 256))
    for index, (word, back, ice) in enumerate(FLAVOURS):
        page.paste(stick(word, back, ice), (64 * (index % 4), 128 * (index // 4)))
    for index, (word, back, ice) in enumerate(FLAVOURS[:4]):
        page.paste(lid(word, back, ice), (128 + 64 * (index % 2), 128 + 64 * (index // 2)))
    return page


def credit():
    """A board with what can be paid at the counter."""
    ad = Ad(256, 128, (246, 246, 242))
    ad.box(0, 0, 100, 13, (34, 92, 170))
    ad.text(50, 6.5, "BAYAR DI SINI", "black", WHITE, high=6)
    for index, (words, colour) in enumerate((("LISTRIK", (240, 170, 30)), ("PULSA", (206, 40, 60)), ("AIR", (40, 140, 200)), ("TIKET", (110, 70, 160)), ("PAKET", (40, 140, 90)), ("TOP UP", (230, 100, 40)))):
        x, y = 18 + 32 * (index % 3), 22 + 15 * (index // 3)
        ad.box(x - 14, y - 5.5, x + 14, y + 6.5, colour, 2)
        ad.text(x, y + 0.5, words, "black", WHITE, high=4.6, most=24)
    return ad.done()


def goods_page():
    page = Image.new("RGB", (SIDE, SIDE), (200, 200, 196))
    page.paste(cigarettes(), (0, 0))
    for index, picture in enumerate(cartons()):
        page.paste(picture, (256 * index, 512))
    page.paste(newspapers(), (0, 768))
    page.paste(ices(), (512, 768))
    page.paste(credit(), (768, 768))
    return page


PAGES = {"cicak": cicak_page, "nyala": nyala_page, "suluh": suluh_page, "goods": goods_page}
