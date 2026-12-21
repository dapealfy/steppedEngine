"""Small signs of the island: round ones, most of them in the shape of what is
sold there, diamonds like road signs, and square ones."""

import math

from PIL import Image, ImageFilter

from .kit import BLACK, CREAM, WHITE, Ad, mixed
from .posters import smooth

ROUND, DIAMONDS, SQUARES = [], [], []


def into(many):
    def keep(draw):
        many.append(draw)
        return draw

    return keep


def sheet(back=WHITE, seed=1):
    return Ad(256, 256, back, seed)


def band(ad, y, high, fill, words, font, ink, wide, turn=0, edge=None):
    """A strip right across, with words on it."""
    a = math.radians(-turn)
    c, s = math.cos(a), math.sin(a)
    for grow, colour in (((1.6, edge),) if edge else ()) + ((0, fill),):
        ad.shape([(50 + u * c - v * s, y + u * s + v * c) for u, v in ((-70, -high / 2 - grow), (70, -high / 2 - grow), (70, high / 2 + grow), (-70, high / 2 + grow))], colour)
    ad.text(50, y, words, font, ink, wide=wide, turn=turn)


# Round

@into(ROUND)
def donut():
    ad = sheet((255, 236, 214))
    ad.product("donut_top", 50, 50, wide=101, colour=1.1)
    for _ in range(110):
        a, r, way = ad.dice.uniform(0, math.tau), ad.dice.uniform(22, 43), ad.dice.uniform(0, math.pi)
        x, y, u, v = 50 + r * math.cos(a), 50 + r * math.sin(a), 1.5 * math.cos(way), 1.5 * math.sin(way)
        ad.line([(x - u, y - v), (x + u, y + v)], ad.dice.choice([(255, 226, 60), (90, 200, 240), WHITE, (120, 220, 120), (150, 30, 90)]), 1.3)
    ad.ball(50, 50, 17.5, (122, 20, 76))
    ad.text(50, 45, "DONAT", "titan", WHITE, wide=27)
    ad.text(50, 55, "DRAMA", "titan", (255, 236, 110), wide=27)
    return ad


@into(ROUND)
def pizza():
    ad = sheet((92, 46, 20))
    ad.product("pizza_top", 50, 50, wide=104)
    band(ad, 50, 25, (18, 106, 62), "Pizza Padi", "lobster", CREAM, 78, 8, CREAM)
    return ad


@into(ROUND)
def bowl():
    ad = sheet((12, 116, 112))
    ad.product("smoothie_top", 50, 50, wide=104)
    ad.text(50, 49, "uma", "titan", WHITE, wide=42, edge=(12, 90, 88), thick=2.2, deep=(0, 1.2, (6, 60, 60)))
    ad.text(50, 68, "bowls", "titan", (255, 222, 90), wide=44, edge=(12, 90, 88), thick=2.2, deep=(0, 1.2, (6, 60, 60)))
    return ad


@into(ROUND)
def warung():
    ad = sheet((128, 22, 20))
    ad.product("nasi_top", 50, 50, wide=101)
    band(ad, 78, 18, (128, 22, 20), "WARUNG IBU SARI", "slab", (255, 224, 130), 72, 0, (255, 224, 130))
    return ad


@into(ROUND)
def noodle_soup():
    ad = sheet((200, 20, 24))
    ad.product("bakso_top", 50, 50, wide=101)
    band(ad, 26, 20, (200, 20, 24), "BAKSO MAS JOKO", "archivo", (255, 222, 40), 74, -5, WHITE)
    return ad


@into(ROUND)
def coffee():
    ad = sheet((24, 52, 44))
    ad.product("latte_top", 50, 50, wide=103)
    ad.text(50, 93, "POUR", "didone", (24, 52, 44), wide=20)
    ad.text(50, 8.5, "SLOW", "didone", (24, 52, 44), wide=20)
    return ad


@into(ROUND)
def breakfast():
    ad = sheet((26, 26, 28))
    ad.product("egg_top", 50, 50, wide=101)
    ad.text(50, 16, "SARAPAN", "lilita", (255, 214, 60), high=15, arc=37)
    ad.text(50, 85, "all day", "pacifico", WHITE, wide=34)
    return ad


@into(ROUND)
def sushi():
    ad = sheet(BLACK)
    ad.product("sushi_top", 50, 50, wide=101)
    ad.ball(50, 50, 22, (214, 20, 34), WHITE, 1.4)
    ad.text(50, 45, "SUSHI", "archivo", WHITE, wide=32)
    ad.text(50, 56, "SUKA", "archivo", WHITE, wide=32)
    return ad


def cut_fruit(ad, rind, pith, pulp, light, count):
    ad.ball(50, 50, 50, rind)
    ad.ball(50, 50, 46, pith)
    for index in range(count):
        a0, a1 = math.tau * (index + 0.06) / count, math.tau * (index + 0.94) / count
        outside = [(50 + 42 * math.cos(a0 + (a1 - a0) * t / 12), 50 + 42 * math.sin(a0 + (a1 - a0) * t / 12)) for t in range(13)]
        middle = (a0 + a1) / 2
        ad.shape([(50 + 4 * math.cos(middle), 50 + 4 * math.sin(middle)), *outside], pulp)
        for _ in range(26):
            r, a = ad.dice.uniform(10, 38), ad.dice.uniform(a0 + 0.08, a1 - 0.08)
            ad.line([(50 + r * math.cos(a), 50 + r * math.sin(a)), (50 + (r + 4) * math.cos(a), 50 + (r + 4) * math.sin(a))], light, 0.7)


@into(ROUND)
def orange():
    ad = sheet((236, 110, 0))
    cut_fruit(ad, (240, 112, 0), (255, 240, 210), (255, 150, 20), (255, 190, 90), 10)
    band(ad, 50, 24, WHITE, "JUS SEGAR", "lilita", (228, 88, 0), 76, 6)
    return ad


@into(ROUND)
def lime():
    ad = sheet((60, 130, 30))
    cut_fruit(ad, (64, 140, 34), (240, 248, 214), (150, 206, 60), (200, 234, 130), 9)
    ad.text(50, 40, "MOJITO", "shrikhand", WHITE, wide=78, edge=(20, 74, 30), thick=2.4)
    ad.text(50, 61, "MONDAY", "shrikhand", (255, 246, 120), wide=78, edge=(20, 74, 30), thick=2.4)
    return ad


@into(ROUND)
def vinyl():
    ad = sheet(BLACK)
    for index in range(17):
        ad.ball(50, 50, 48 - index * 1.55, None, (52, 52, 58) if index % 4 else (78, 78, 86), 0.35)
    mask, pen = ad.layer()
    for a in (-60, 120):
        pen.pieslice(ad.px(1, 1, 99, 99), a - 16, a + 16, fill=70)
    ad.lay((200, 200, 215), mask)
    ad.ball(50, 50, 22, (250, 90, 40))
    ad.text(50, 43, "RUMAH", "bungee", (255, 236, 170), wide=31)
    ad.text(50, 57.5, "MUSIK", "bungee", (255, 236, 170), wide=29)
    ad.ball(50, 50, 2.0, BLACK)
    return ad


@into(ROUND)
def moon():
    ad = sheet((12, 8, 34))
    ad.ball(50, 50, 48, (246, 232, 190))
    for x, y, r in ((24, 26, 9), (72, 20, 6), (80, 62, 10), (20, 66, 7), (40, 14, 4), (62, 84, 8), (34, 84, 4), (88, 38, 3.5)):
        ad.ball(x, y, r, (226, 208, 158))
        ad.ball(x + r * 0.14, y + r * 0.14, r * 0.82, (236, 220, 174))
    ad.text(50, 40, "KOMODO", "righteous", (44, 14, 84), wide=66)
    ad.text(50, 57, "CLUB", "righteous", (230, 40, 150), wide=44)
    ad.text(50, 72, "awooo", "hand", (44, 14, 84), wide=22, turn=6)
    return ad


@into(ROUND)
def sun():
    ad = sheet((255, 196, 60))
    ad.rays(50, 50, 16, (250, 130, 40))
    ad.ball(50, 50, 33, (255, 226, 110), (250, 130, 40), 1.6)
    for side in (-1, 1):
        ad.pen().arc(ad.px(50 + side * 12 - 6, 36, 50 + side * 12 + 6, 46), 200 if side > 0 else 200, 340, fill=(120, 40, 30), width=int(1.4 * ad.unit))
    ad.pen().arc(ad.px(38, 38, 62, 58), 25, 155, fill=(120, 40, 30), width=int(1.6 * ad.unit))
    ad.text(50, 67, "SHALA SURYA", "righteous", (120, 40, 30), wide=46)
    return ad


@into(ROUND)
def smile():
    ad = sheet((255, 214, 10))
    ad.ball(35, 37, 6, BLACK)
    ad.ball(65, 37, 6, BLACK)
    ad.text(50, 66, "santai aja", "black", BLACK, high=17, arc=-44)
    ad.ball(50, 50, 49, None, BLACK, 2.4)
    return ad


@into(ROUND)
def cap():
    """The cap of a bottle."""
    ad = sheet((130, 8, 12))
    for index in range(21):
        a = math.tau * index / 21
        ad.ball(50 + 44 * math.cos(a), 50 + 44 * math.sin(a), 6.4, (214, 22, 26))
    ad.ball(50, 50, 42, (228, 30, 30), WHITE, 1.4)
    ad.star(50, 27, 8, (255, 214, 90))
    ad.text(50, 48, "Bir Pantai", "lobster", WHITE, wide=70)
    ad.text(50, 65, "COLD SINCE NOON", "heavy", (255, 214, 90), wide=52)
    return ad


@into(ROUND)
def compass():
    ad = sheet((240, 226, 196))
    navy = (28, 48, 60)
    ad.ball(50, 50, 48.5, None, navy, 2.4)
    ad.ball(50, 50, 40, None, navy, 0.7)
    for index in range(72):
        a, r = math.tau * index / 72, 43 if index % 6 else 41
        ad.line([(50 + r * math.cos(a), 50 + r * math.sin(a)), (50 + 46 * math.cos(a), 50 + 46 * math.sin(a))], navy, 0.6)
    ad.shape([(50, 14), (57, 50), (43, 50)], (206, 66, 30))
    ad.shape([(50, 86), (57, 50), (43, 50)], navy)
    ad.shape([(14, 50), (50, 44), (50, 56)], mixed(navy, (240, 226, 196), 0.45))
    ad.shape([(86, 50), (50, 44), (50, 56)], mixed(navy, (240, 226, 196), 0.45))
    band(ad, 50, 19, navy, "JEJAK TREKKING", "stencil", (255, 214, 130), 76)
    return ad


@into(ROUND)
def stop():
    ad = sheet((200, 200, 204))
    corners = [(50 + r_ * math.cos(math.pi / 8 + math.pi / 4 * index), 50 + r_ * math.sin(math.pi / 8 + math.pi / 4 * index)) for r_ in (50,) for index in range(8)]
    ad.shape(corners, WHITE)
    ad.shape([(50 + (x - 50) * 0.94, 50 + (y - 50) * 0.94) for x, y in corners], (206, 20, 28))
    ad.text(50, 42, "STOP", "anton", WHITE, wide=68)
    ad.text(50, 70, "you look hungry", "heavy", WHITE, wide=62)
    return ad


@into(ROUND)
def lens():
    ad = sheet((24, 24, 27))
    for r, colour in ((48, (44, 44, 48)), (43, (18, 18, 20)), (38, (52, 52, 58)), (34, (10, 14, 26)), (27, (24, 40, 84)), (19, (60, 40, 110)), (11, (14, 12, 30))):
        ad.ball(50, 50, r, colour)
    mask, pen = ad.layer()
    pen.ellipse(ad.px(30, 26, 52, 42), fill=150)
    pen.ellipse(ad.px(56, 60, 66, 68), fill=110)
    ad.lay((190, 220, 255), mask.filter(ImageFilter.GaussianBlur(1.2 * ad.unit)))
    ad.text(50, 7, "STUDIO SILAU", "heavy", WHITE, high=6.2, arc=41)
    ad.text(50, 92.5, "PHOTO LAB", "heavy", (255, 110, 70), high=6.2, arc=-41)
    return ad


@into(ROUND)
def washer():
    ad = sheet((232, 240, 246))
    ad.ball(50, 50, 49, (206, 214, 224))
    ad.ball(50, 50, 44, WHITE)
    ad.ball(50, 50, 38, (10, 80, 160))
    for index, colour in enumerate(((240, 90, 90), (255, 214, 60), WHITE, (90, 200, 160), (250, 150, 60))):
        a = index * 1.25 + 0.3
        ad.ball(50 + 19 * math.cos(a), 54 + 17 * math.sin(a), 14, colour)
    ad.pen().pieslice(ad.px(12, 12, 88, 88), 15, 165, fill=(96, 196, 240))
    ad.text(50, 38, "BERSIH", "lilita", WHITE, wide=54, edge=(10, 80, 160), thick=1.8)
    ad.text(50, 57, "BANGET", "lilita", (255, 240, 60), wide=54, edge=(10, 80, 160), thick=1.8)
    ad.text(50, 74, "8K / KG", "heavy", (10, 60, 130), wide=30)
    return ad


@into(ROUND)
def burger():
    ad = sheet((226, 32, 22))
    ad.rays(50, 50, 18, (255, 160, 20), 0.6)
    ad.ball(50, 50, 48.5, None, (255, 222, 40), 2.4)
    ad.product("burger", 50, 53, wide=62, shadow=(0, 2, 2, 0.4), ground=False)
    ad.text(50, 14, "BURGER", "lucky", (255, 226, 60), high=16, arc=38, edge=(120, 8, 6), thick=1.4)
    ad.text(50, 86, "BAGONG", "lucky", WHITE, wide=54, edge=(120, 8, 6), thick=1.6)
    return ad


@into(ROUND)
def gelato():
    ad = sheet((255, 206, 216))
    ad.dots((255, 226, 232), 0, 100, 8, 0.55, 0.55)
    ad.ball(50, 50, 48.5, None, (214, 34, 84), 2.4)
    ad.product("gelato", 71, 52, tall=84, turn=-14, shadow=(1, 1.4, 2, 0.3), ground=False)
    ad.text(34, 42, "Dolce", "pacifico", (214, 34, 84), wide=46, edge=WHITE, thick=1.8)
    ad.text(34, 62, "Pantai", "pacifico", (214, 34, 84), wide=46, edge=WHITE, thick=1.8)
    return ad


@into(ROUND)
def coconut():
    ad = sheet((20, 104, 52))
    ad.rays(50, 58, 20, (40, 140, 74), 0.9)
    ad.ball(50, 50, 48.5, None, (255, 204, 28), 2.6)
    ad.product("coconut", 50, 52, tall=76, ground=False, shadow=(0, 2, 2, 0.35))
    ad.text(50, 84, "KELAPA MUDA", "lilita", (255, 214, 40), wide=66, edge=(8, 60, 28), thick=1.8)
    return ad


# Diamonds: drawn upright, and turned into their square

def diamond(back, seed=1):
    return Ad(364, 364, back, seed)


def turned(ad):
    """The square that stands on its corner, laid flat."""
    image = ad.image.rotate(45, Image.BICUBIC)
    middle, half = image.width / 2, image.width / 2 / math.sqrt(2)
    return image.crop((int(middle - half), int(middle - half), int(middle + half), int(middle + half))).resize((256, 256), Image.LANCZOS)


def road_sign(ad):
    for grow, colour in ((49, BLACK), (46.4, (255, 200, 0))):
        ad.shape([(50, 50 - grow), (50 + grow, 50), (50, 50 + grow), (50 - grow, 50)], colour)


def palm_mark(ad, x, y, s, fill):
    ad.line([(x + 0.10 * s * math.sin(t / 4), y - s * t / 10) for t in range(11)], fill, 0.09 * s)
    for way in (-160, -125, -90, -55, -20, 10, 170):
        a = math.radians(way)
        line = [(x + 0.05 * s + s * 0.55 * t / 8 * math.cos(a), y - s + s * 0.55 * t / 8 * math.sin(a) + s * 0.30 * (t / 8) ** 2) for t in range(9)]
        for index in range(8):
            ad.line(line[index : index + 2], fill, s * (0.11 - 0.010 * index))


@into(DIAMONDS)
def mampir():
    ad = diamond((246, 106, 20))
    ad.text(50, 50, "mampir.", "heavy", (50, 30, 24), wide=62)
    return ad


@into(DIAMONDS)
def surfers():
    ad = diamond((255, 200, 0))
    road_sign(ad)
    x, y = 50, 46
    ad.ball(x + 2, y - 17, 4.4, BLACK)
    ad.line([(x + 1, y - 12), (x - 3, y - 1), (x + 4, y + 7), (x - 1, y + 16)], BLACK, 5.4)
    ad.line([(x - 3, y - 1), (x - 8, y + 8), (x - 13, y + 15)], BLACK, 5.0)
    ad.line([(x, y - 9), (x - 13, y - 9)], BLACK, 3.6)
    ad.line([(x, y - 9), (x + 12, y - 5)], BLACK, 3.6)
    ad.shape([(x - 24, y + 15), (x - 18, y + 18.5), (x + 16, y + 21), (x + 25, y + 17), (x + 16, y + 16.4)], BLACK)
    ad.text(50, 75, "SURFERS", "bebas", BLACK, high=9)
    ad.text(50, 84, "XING", "bebas", BLACK, high=8)
    return ad


@into(DIAMONDS)
def slow():
    ad = diamond((255, 200, 0))
    road_sign(ad)
    ad.text(50, 27, "SLOW", "bebas", BLACK, high=14)
    x, y = 48, 54
    ad.pen().rounded_rectangle(ad.px(x - 14, y - 11, x + 12, y + 11), 6 * ad.unit, fill=BLACK)
    ad.box(x - 14, y - 11, x + 12, y, BLACK)
    ad.ball(x + 14, y - 2, 6.5, None, BLACK, 2.8)
    ad.box(x - 19, y + 13, x + 19, y + 15.6, BLACK, 1)
    for side in (-6, 0, 6):
        ad.line([(x - 1 + side + 1.4 * math.sin(t * 0.8), y - 13 - t * 0.9) for t in range(8)], BLACK, 1.5)
    ad.text(50, 78, "COFFEE", "bebas", BLACK, high=9)
    ad.text(50, 86.5, "AHEAD", "bebas", BLACK, high=6.6)
    return ad


@into(DIAMONDS)
def chickens():
    ad = diamond((255, 200, 0))
    road_sign(ad)
    x, y, s = 49, 46, 24
    ad.shape([(x + s * u, y + s * v) for u, v in smooth([(-0.86, -0.62), (-0.55, -0.10), (-0.10, -0.02), (0.22, -0.40), (0.34, -0.78), (0.58, -0.80), (0.66, -0.56), (0.60, -0.05), (0.40, 0.46), (0.02, 0.66), (-0.42, 0.52), (-0.76, 0.10), (-1.02, -0.36)])], BLACK)
    ad.shape([(x + s * u, y + s * v) for u, v in ((0.63, -0.66), (0.92, -0.54), (0.63, -0.46))], BLACK)
    for u in (0.36, 0.48, 0.58):
        ad.ball(x + s * u, y - s * 0.86, s * 0.085, BLACK)
    for u in (-0.12, 0.16):
        ad.line([(x + s * u, y + s * 0.5), (x + s * (u + 0.04), y + s * 1.0), (x + s * (u + 0.24), y + s * 1.02)], BLACK, 1.9)
    ad.text(50, 77.5, "TO: AYAM GILA", "bebas", BLACK, high=7.4, most=31)
    return ad


@into(DIAMONDS)
def bumpy():
    ad = diamond((255, 200, 0))
    road_sign(ad)
    ad.text(50, 34, "BUMPY ROAD", "bebas", BLACK, wide=48)
    ad.line([(22, 52)] + [(22 + t, 52 - 6 * max(0, math.sin((t - 12) / 32 * math.pi * 3)) * (12 < t < 44)) for t in range(57)] + [(78, 52)], BLACK, 2.8)
    ad.text(50, 63, "SMOOTH COCKTAILS", "bebas", BLACK, wide=54)
    ad.text(50, 73, "200 M", "bebas", BLACK, high=9)
    return ad


@into(DIAMONDS)
def nyam():
    ad = diamond((236, 40, 90))
    ad.text(50, 47, "nyam.", "shrikhand", WHITE, wide=62)
    ad.text(50, 68, "since breakfast", "medium", (255, 214, 224), wide=36)
    return ad


@into(DIAMONDS)
def siesta():
    ad = diamond((120, 90, 190))
    ad.text(50, 40, "siesta?", "pacifico", WHITE, wide=56)
    ad.text(50, 60, "MASSAGE 1 H", "heavy", (255, 226, 120), wide=42)
    ad.text(50, 71, "150K", "black", (255, 226, 120), wide=26)
    return ad


@into(DIAMONDS)
def beach():
    ad = diamond((0, 150, 170))
    ad.shape([(50, 4), (96, 50), (50, 96), (4, 50)], (0, 150, 170))
    ad.shape([(50, 7), (93, 50), (50, 93), (7, 50)], WHITE)
    ad.shape([(50, 9), (91, 50), (50, 91), (9, 50)], (0, 150, 170))
    palm_mark(ad, 48, 47, 24, WHITE)
    ad.text(50, 58, "BEACH", "lilita", WHITE, wide=44)
    ad.arrow(50, 73, 26, (255, 226, 90), 4)
    return ad


@into(DIAMONDS)
def gold():
    ad = diamond((20, 20, 22))
    for grow in (45, 42.5):
        points = [(50, 50 - grow), (50 + grow, 50), (50, 50 + grow), (50 - grow, 50)]
        ad.line(points + points[:2], (214, 170, 90), 0.8)
    ad.text(50, 44, "malam", "italic", (240, 206, 130), wide=52)
    ad.text(50, 61, "BAR, BEHIND THE BOOKSHELF", "medium", (240, 206, 130), wide=48)
    return ad


@into(DIAMONDS)
def closed():
    ad = diamond((250, 246, 236))
    ad.shape([(50, 4), (96, 50), (50, 96), (4, 50)], (24, 110, 90))
    ad.text(50, 38, "OPEN", "black", WHITE, wide=48)
    ad.text(50, 57, "unless the waves are good", "hand", (255, 230, 130), wide=54)
    return ad


# Square

@into(SQUARES)
def change():
    ad = sheet((10, 60, 120))
    ad.box(0, 0, 100, 24, (255, 214, 30))
    ad.text(50, 12.5, "MONEY CHANGER", "archivo", (10, 50, 104), wide=88)
    for row, (sign, rate) in enumerate((("USD", "15.740"), ("AUD", "10.390"), ("EUR", "17.120"), ("SGD", "11.780"))):
        ad.text(12, 35 + row * 12, sign, "bebas", WHITE, high=11, anchor="l")
        ad.text(88, 35 + row * 12, rate, "bebas", (255, 214, 30), high=11, anchor="r")
    ad.box(0, 80, 100, 100, (210, 26, 30))
    ad.text(50, 90, "NO COMMISSION. REALLY.", "heavy", WHITE, wide=84)
    return ad


@into(SQUARES)
def atm():
    ad = sheet((0, 98, 190))
    ad.shape([(0, 100), (0, 62), (100, 40), (100, 100)], (0, 74, 150))
    ad.text(40, 34, "ATM", "black", WHITE, wide=60)
    ad.box(72, 18, 92, 50, WHITE, 2)
    ad.text(82, 34, "Rp", "black", (0, 98, 190), wide=13)
    ad.text(50, 68, "BANK NUSA", "black", (255, 206, 40), wide=78)
    ad.text(50, 86, "cash inside, cold AC too", "medium", WHITE, wide=78)
    return ad


@into(SQUARES)
def massage():
    ad = sheet((230, 218, 200))
    ad.product("spa", 50, 72, wide=106)
    ad.text(50, 17, "one hour", "vibes", (74, 66, 50), wide=62)
    ad.text(50, 38, "120K", "didone", (164, 104, 54), wide=52)
    return ad


@into(SQUARES)
def rooms():
    ad = sheet((250, 196, 40))
    ad.text(50, 20, "ROOM", "slab", (90, 24, 20), wide=80)
    ad.text(50, 45, "TONIGHT?", "slab", (90, 24, 20), wide=86)
    ad.box(8, 62, 92, 90, (90, 24, 20), 2)
    ad.text(50, 70.5, "250K WITH FAN & ROOSTER", "heavy", CREAM, wide=74)
    ad.text(50, 82, "350K WITH AC, SAME ROOSTER", "heavy", (250, 196, 40), wide=74)
    return ad


@into(SQUARES)
def dings():
    ad = sheet((0, 130, 140))
    ad.product("surfboards", 108, 54, tall=100, turn=-10, ground=False, shadow=(1, 1.5, 2, 0.35))
    ad.text(34, 24, "WE", "brush", WHITE, wide=34)
    ad.text(34, 46, "FIX", "brush", (255, 230, 70), wide=48)
    ad.text(34, 68, "DINGS", "brush", WHITE, wide=56)
    ad.text(32, 88, "ready by high tide", "medium", WHITE, wide=52)
    return ad


@into(SQUARES)
def beware():
    ad = sheet((255, 206, 0))
    ad.box(4, 4, 96, 96, None, 3, BLACK, 2)
    ad.shape([(50, 9), (68, 39), (32, 39)], BLACK)
    ad.shape([(50, 14), (63.5, 36.6), (36.5, 36.6)], (255, 206, 0))
    ad.text(50, 28, "!", "black", BLACK, high=17)
    ad.text(50, 50, "WARNING", "anton", BLACK, wide=70)
    ad.text(50, 69, "FRESH CROISSANTS", "anton", (196, 30, 20), wide=80)
    ad.text(50, 84, "keep both hands free", "heavy", BLACK, wide=66)
    return ad


@into(SQUARES)
def vegan():
    ad = sheet((244, 248, 232))
    ad.box(0, 50, 100, 100, (54, 96, 40))
    ad.text(50, 15, "VEGAN?", "black", (54, 96, 40), wide=70)
    ad.text(50, 34, "We've got you.", "medium", (54, 96, 40), wide=70)
    ad.text(50, 65, "NOT VEGAN?", "black", (214, 230, 120), wide=84)
    ad.text(50, 84, "We've got you too.", "medium", WHITE, wide=78)
    return ad


@into(SQUARES)
def flop():
    """A sheet of paper that somebody taped to a wall."""
    ad = sheet((250, 248, 240), 4)
    ad.text(50, 14, "LOST", "marker", (200, 24, 24), wide=60)
    x, y = 50, 50
    ad.box(26, 27, 74, 72, (206, 226, 232))
    ad.shape(smooth([(x - 8, y - 17), (x + 2, y - 20), (x + 10, y - 12), (x + 9, y), (x + 8, y + 12), (x + 2, y + 19), (x - 6, y + 16), (x - 8, y + 4), (x - 11, y - 8)]), (255, 122, 40))
    ad.line([(x - 10, y + 1), (x - 2, y - 11), (x + 9, y + 2)], (30, 90, 120), 2.6)
    ad.text(50, 80, "LEFT FLIP-FLOP, SIZE 42", "marker", BLACK, wide=78)
    ad.text(50, 91, "answers to 'Ketut'. Reward: 1 beer", "hand", BLACK, wide=80)
    return ad


@into(SQUARES)
def hiring():
    ad = sheet((28, 58, 244))
    ad.text(8, 18, "We're", "black", WHITE, high=17, anchor="l")
    ad.text(8, 38, "hiring:", "black", WHITE, high=17, anchor="l")
    for index, words in enumerate(("barista (kind)", "cook (fast)", "DJ (quiet)")):
        ad.text(8, 57 + index * 11, words, "medium", (190, 210, 255), high=9, anchor="l")
    ad.pill(50, 91, "ASK INSIDE. SMILE.", "heavy", (255, 226, 60), (20, 30, 120), 6.5, 5)
    return ad


@into(SQUARES)
def dogs():
    ad = sheet((255, 122, 70))
    ad.text(50, 20, "DOGS", "titan", WHITE, wide=70)
    ad.text(50, 40, "WELCOME", "titan", WHITE, wide=84)
    for x, y, s in ((28, 66, 1.0), (56, 58, 0.8), (78, 70, 1.1)):
        ad.ball(x, y + 3 * s, 6 * s, (120, 36, 20))
        for dx, dy in ((-7.5, -3), (-2.8, -7), (2.8, -7), (7.5, -3)):
            ad.ball(x + dx * s, y + dy * s, 2.6 * s, (120, 36, 20))
    ad.text(50, 89, "humans: on a leash", "heavy", (120, 36, 20), wide=70)
    return ad


@into(SQUARES)
def tea():
    ad = sheet((255, 236, 180))
    ad.product("boba", 76, 52, tall=96, turn=-8, ground=False, shadow=(1, 1.5, 2, 0.3))
    ad.text(33, 22, "ES TEH", "lilita", (200, 60, 20), wide=54)
    ad.text(33, 49, "5K", "lilita", (200, 60, 20), wide=48)
    ad.text(32, 74, "PANAS?", "lilita", (90, 40, 20), wide=48)
    ad.text(32, 88, "same price", "medium", (90, 40, 20), wide=40)
    return ad


@into(SQUARES)
def dog_tired():
    ad = sheet((34, 30, 60), 6)
    for _ in range(60):
        ad.ball(ad.dice.uniform(0, 100), ad.dice.uniform(0, 100), ad.dice.uniform(0.2, 0.7), WHITE)
    ad.ball(76, 22, 13, (255, 236, 170))
    ad.ball(70, 18, 11.5, (34, 30, 60))
    ad.text(44, 44, "KOST", "bungee", (255, 214, 90), wide=72)
    ad.text(44, 63, "a bed, a desk", "medium", WHITE, high=8, most=74)
    ad.text(44, 74, "and good wifi", "medium", WHITE, high=8, most=74)
    ad.pill(50, 90, "1.8 JT / MONTH", "heavy", (255, 214, 90), (34, 30, 60), 6.5, 5)
    return ad


@into(SQUARES)
def fruit():
    ad = sheet((255, 250, 236))
    ad.box(0, 0, 100, 34, (226, 56, 48))
    ad.text(50, 17, "BUAH SEGAR", "lilita", WHITE, wide=84)
    ad.product("fruit", 50, 63, wide=104)
    ad.pill(50, 91, "MANGO 20K / KG", "lilita", (24, 124, 60), WHITE, 8, 5)
    return ad


@into(SQUARES)
def wifi():
    ad = sheet((16, 18, 24))
    for index in range(3):
        ad.pen().arc(ad.px(50 - 9 - 8 * index, 38 - 9 - 8 * index, 50 + 9 + 8 * index, 38 + 9 + 8 * index), 222, 318, fill=(90, 240, 170), width=int(3.4 * ad.unit))
    ad.ball(50, 37, 3.6, (90, 240, 170))
    ad.text(50, 56, "PASSWORD:", "medium", (160, 170, 180), wide=36)
    ad.text(50, 71, "buyacoffee", "black", WHITE, wide=80)
    ad.text(50, 87, "one word, no capital letters", "medium", (160, 170, 180), wide=66)
    return ad


@into(SQUARES)
def sale():
    ad = sheet((255, 230, 0))
    ad.rays(50, 50, 20, (255, 244, 110), 0.8)
    ad.product("fifty", 50, 40, wide=94, ground=False, shadow=(0.6, 1.8, 2, 0.4))
    ad.text(50, 72, "OFF SANDALS", "anton", (210, 26, 30), wide=80)
    ad.text(50, 88, "left ones only (joking)", "heavy", BLACK, wide=72)
    return ad


@into(SQUARES)
def cold():
    ad = sheet((0, 98, 72))
    ad.product("beer", 50, 60, wide=88, shadow=(0, 2, 3, 0.45))
    ad.text(50, 14, "COLD BEER", "bungee", (255, 214, 60), wide=88, deep=(0.6, 1.0, (0, 50, 36)))
    ad.pill(50, 91, "25K  -  WARM ADVICE FREE", "heavy", WHITE, (0, 98, 72), 5.5, 4)
    return ad


def finished():
    """Every sign: 22 round, 10 diamonds and 16 square ones."""
    return [draw().done() for draw in ROUND], [turned(draw()) for draw in DIAMONDS], [draw().done() for draw in SQUARES]


MADE = ROUND + DIAMONDS + SQUARES


def one(index):
    draw = MADE[index]
    return turned(draw()).rotate(-45, Image.BICUBIC, expand=True, fillcolor=(120, 150, 180)).resize((256, 256)) if draw in DIAMONDS else draw().done()
