"""What is printed in and around the restaurants of KILAT (a flash of lightning, and what is done in one), a made-up chain
that sells burgers and fried chicken: its sign, the screens over its counter, and what hangs on its walls."""

from functools import lru_cache

from PIL import Image

from .kit import WHITE, Ad, darker, lighter, mixed
from .stores import HIGH, SIDE, SNOW, Sign, badge, doorway, stamped

RED, FLASH, CREAM, WINE = (204, 28, 34), (255, 198, 26), (255, 243, 218), (74, 9, 16)
INK = (44, 14, 14)


def bolt(pen, at, size):
    """A flash of lightning around a place, twice as high as its size."""
    outline = [(0.34, -1.00), (-0.50, 0.14), (-0.06, 0.14), (-0.34, 1.00), (0.50, -0.28), (0.06, -0.28), (0.52, -1.00)]
    pen.polygon([(at[0] + x * size, at[1] + y * size) for x, y in outline], fill=255)


@lru_cache(None)
def kilat(parts="mark name"):
    """Its name, whose second letter is a flash. The mark is one by itself in a yellow disc."""
    sign = Sign(RED)
    if "mark" in parts:
        badge(sign, FLASH, 0.42 * HIGH, 0.42 * HIGH)
        pen, _ = sign.layer(RED, 0.075)
        bolt(pen, (0.42 * HIGH, 0.5 * HIGH), 0.31 * HIGH)
        sign.wide += int(0.14 * HIGH)
    if "name" in parts:
        start = sign.wide
        sign.words("K", "black", 0.56, 0.40, SNOW, 0.09, slant=0.14)
        x = sign.wide + 0.185 * HIGH
        pen, _ = sign.layer(FLASH, 0.11)
        bolt(pen, (x, 0.40 * HIGH), 0.385 * HIGH)
        sign.wide = int(x + 0.13 * HIGH)
        sign.words("LAT", "black", 0.56, 0.40, SNOW, 0.09, slant=0.14)
        sign.words("BURGER & AYAM", "heavy", 0.125, 0.90, FLASH, 0.05, 0.062, at=start + 0.02 * HIGH)
    return sign.closed()


SIGNS = {"kilat": kilat}
SHARES = {"kilat": 0.76}


def strip(size=(1024, 160)):
    """The board over its front as it is seen from far away. Its ends go on in both directions."""
    board = Ad(*size, RED)
    board.image.paste(kilat().printed((2 * size[0], 2 * size[1]), SHARES["kilat"]))
    return board.done()


def emblem(size=256):
    """For the box on a pole."""
    ad = Ad(size, size, RED)
    stamped(ad, kilat("mark"), 50, 36, 52)
    stamped(ad, kilat("name"), 50, 81, 80)
    return ad.done()


# The screens over the counter.


def screen(title, items, hero, wide, burst=None, turn=False):
    """What there is of one kind, with prices, beside a picture of it."""
    ad = Ad(512, 288, WINE)
    ad.fade(mixed(RED, WINE, 0.30), WINE)
    x = 25 if turn else 75
    ad.rays(x, 32, 16, mixed(RED, WINE, 0.15), 0.8, fade=62)
    ad.glow(x, 32, 34, (250, 108, 40), 0.75)
    ad.product(hero, x, 32, wide=wide, shadow=(0, 1.2, 1.2, 0.5))
    if burst:
        ad.price(x + (15 if turn else 16), 45.5, 7.4, *burst, fill=FLASH, ink=RED, font="black", edge=WHITE, turn=8)
    left, right = (52, 96) if turn else (4, 49)
    ad.text(left, 6.6, title, "black", FLASH, high=6.4, most=right - left, anchor="l", slant=0.14)
    step = 43.0 / len(items)
    for index, (what, line, price) in enumerate(items):
        y = 14.5 + step * index
        if index:
            ad.line([(left, y - 2.2), (right, y - 2.2)], mixed(RED, WINE, 0.25), 0.25)
        ad.text(left, y + 1.5, what, "black", SNOW, high=3.7, most=33, anchor="l")
        ad.text(left, y + 5.0, line, "medium", lighter(WINE, 0.66), high=2.35, most=33, anchor="l")
        ad.text(right, y + 2.5, price, "black", FLASH, high=5.0, anchor="r")
    return ad.done()


def meals():
    """Three meals with their drinks, each on a card."""
    ad = Ad(512, 288, FLASH)
    ad.rays(50, 40, 18, lighter(FLASH, 0.32), 0.8)
    ad.box(0, 0, 100, 10.6, RED)
    ad.text(50, 5.3, "PAKET HEMAT", "black", FLASH, high=6.2, slant=0.14)
    cards = [("PAKET 1", ["burger", "iced_coffee"], "BURGER + ES KOPI", "38K"), ("PAKET 2", ["fried_chicken"], "AYAM + NASI + ES TEH", "34K"), ("PAKET RAME", ["fried_chicken", "burger"], "BUAT BEREMPAT", "139K")]
    for index, (name, things, line, price) in enumerate(cards):
        x = 17.5 + 32.5 * index
        ad.box(x - 15.2, 13.4, x + 15.2, 54, darker(FLASH, 0.35), 2.2)
        ad.box(x - 15.2, 12.8, x + 15.2, 53.2, CREAM, 2.2)
        ad.text(x, 16.8, name, "black", RED, high=4.0, most=27)
        for place, thing in enumerate(things):
            two = len(things) > 1
            across = (x - 5.4 + 11.6 * place) if two else x
            tall = 15.5 if thing in ("iced_coffee", "burger") else 18.5
            ad.product(thing, across, 29.6, tall=tall - (2.5 if two else 0), shadow=(0, 0.7, 0.8, 0.4))
        ad.text(x, 41.3, line, "heavy", INK, high=2.5, most=28)
        ad.box(x - 9, 43.8, x + 9, 51.4, RED, 1.6)
        ad.text(x, 47.6, price, "black", FLASH, high=6.0, most=16)
    return ad.done()


def screens():
    burgers = [("KILAT BURGER", "sapi, keju, selada, saus rahasia", "28K"), ("PETIR DOBEL", "dua lapis sapi, dobel keju", "39K"), ("BURGER AYAM KRIUK", "ayam renyah, mayo pedas", "30K"), ("KENTANG GORENG", "besar, garam laut", "18K"), ("ONION RING", "6 biji", "17K")]
    chicken = [("AYAM KRIUK", "1 potong, original atau pedas", "14K"), ("AYAM + NASI", "2 potong dan nasi hangat", "32K"), ("SAYAP BADAI", "6 sayap, saus sambal", "26K"), ("EMBER KILAT", "9 potong buat ramai-ramai", "115K")]
    drinks = [("ES TEH JUMBO", "manis atau tawar", "8K"), ("ES KOPI SUSU", "gula aren", "16K"), ("JUS BUAH", "mangga, jeruk, semangka", "18K"), ("DONAT", "cokelat, stroberi, mint", "9K"), ("ES KRIM", "tiga rasa", "12K")]
    return [
        screen("BURGER", burgers, "burger", 34, ("28K", "", "MULAI")),
        screen("AYAM KRIUK", chicken, "fried_chicken", 42, ("14K", "POTONG", "")),
        meals(),
        screen("MINUM & MANIS", drinks, "juices", 40, None, True),
    ]


def orders(size=(256, 144)):
    """The screen that says whose meal is ready."""
    ad = Ad(*size, WINE)
    ad.box(0, 0, 50, 100, (24, 96, 58))
    for x, title, numbers in ((25, "SIAP", ("041", "042")), (75, "DIMASAK", ("043", "044", "045"))):
        ad.text(x, 6.5, title, "black", SNOW, high=8.0, most=42)
        for index, number in enumerate(numbers):
            ad.text(x, 21 + 13.5 * index, number, "black", FLASH if x > 50 else SNOW, high=12.5 if x > 50 else 15.0)
    return ad.done()


def paper(size=(256, 144)):
    """What lies on a tray under the food."""
    ad = Ad(*size, CREAM)
    for index in range(15):
        ad.text(6 + 22 * (index % 5), 8 + 20 * (index // 5), "KILAT", "black", (250, 206, 160), high=5.0, turn=24, slant=0.14)
    ad.box(20, 16, 80, 40, RED, 4)
    stamped(ad, kilat("name"), 50, 28, 46)
    return ad.done()


# On its walls and windows.


def posters():
    a = Ad(256, 384, RED)
    a.rays(50, 82, 18, (224, 52, 46), 0.9)
    a.text(50, 14, "PETIR", "black", FLASH, wide=84, slant=0.14)
    a.text(50, 36, "DOBEL", "black", WHITE, wide=84, slant=0.14)
    a.product("burger", 50, 88, wide=80, shadow=(0, 3, 3, 0.45))
    a.price(82, 116, 14, "39K", "", fill=FLASH, ink=RED, font="black", turn=8, edge=WHITE)
    a.box(0, 128, 100, 150, WINE)
    stamped(a, kilat("name"), 40, 138, 46)
    b = Ad(256, 384, FLASH)
    b.dots(lighter(FLASH, 0.4), 60, 150, 6, 0.2, 0.8)
    b.text(50, 13, "KRIUK", "black", RED, wide=88, slant=0.14)
    b.text(50, 33, "SAMPAI KE TULANG", "black", INK, wide=84)
    b.product("fried_chicken", 50, 82, wide=94, shadow=(0, 3, 3, 0.35))
    b.box(8, 122, 92, 143, RED, 5)
    b.text(50, 128.5, "EMBER 9 POTONG", "black", WHITE, wide=70)
    b.text(50, 137.5, "115K", "black", FLASH, high=9)
    c = Ad(256, 384, (18, 142, 150))
    c.dots((60, 176, 180), 0, 100, 7, 0.7, 0.2)
    c.text(50, 12, "SEGAR", "black", WHITE, wide=84, slant=0.14)
    c.text(50, 31, "SECEPAT KILAT", "black", FLASH, wide=84)
    c.product("juices", 50, 80, wide=92, shadow=(0, 3, 3, 0.35))
    c.price(24, 118, 15, "8K", "MULAI", fill=RED, ink=WHITE, font="black", turn=-8, edge=WHITE)
    c.text(69, 114, "ES TEH", "black", WHITE, wide=44)
    c.text(69, 125, "JUMBO", "black", WHITE, wide=44)
    stamped(c, kilat("name"), 50, 140, 34)
    d = Ad(256, 384, CREAM, 7)
    d.confetti(90, [RED, FLASH, (18, 142, 150), (240, 120, 150)], 0, 150)
    d.box(8, 6, 92, 40, RED, 6)
    d.text(50, 15, "ULANG TAHUN", "black", FLASH, wide=74)
    d.text(50, 30, "DI KILAT AJA!", "black", WHITE, wide=74)
    d.product("cake", 50, 78, wide=84, shadow=(0, 3, 3, 0.35))
    for x, y, colour in ((16, 56, RED), (84, 54, FLASH), (90, 66, (18, 142, 150))):
        d.line([(x, y + 8), (x - 1.5, y + 34)], (120, 110, 100), 0.5)
        d.ball(x, y, 7.5, colour)
        d.ball(x - 2.5, y - 2.8, 1.8, lighter(colour, 0.6))
    d.text(50, 114, "20 anak, badut, dan kue", "heavy", INK, wide=76)
    d.box(14, 121, 86, 142, FLASH, 5)
    d.text(50, 131.5, "MULAI 900K", "black", RED, wide=60)
    return [it.done() for it in (a, b, c, d)]


def mural(size=(1024, 384)):
    """All along a wall: bands in the colours of the shop, a flash through them, and what it promises."""
    ad = Ad(*size, RED)
    ad.dots(darker(RED, 0.10), 0, 37.5, 2.4, 0.2, 0.8)
    ad.shape([(46, 0), (100, 0), (100, 37.5), (30, 37.5)], FLASH)
    ad.shape([(56, 0), (100, 0), (100, 37.5), (40, 37.5)], CREAM)
    mask, pen = ad.layer()
    bolt(pen, (47 * ad.unit, 18.75 * ad.unit), 17.0 * ad.unit)
    ad.soft(mask, 0.5 * ad.w + 0.5 * ad.unit, 0.5 * ad.h + 0.5 * ad.unit, 0.7, 0.35)
    ad.lay(WHITE, mask)
    ad.stack(17, 5.0, [("CEPAT.", "black", FLASH), ("PANAS.", "black", WHITE), ("KRIUK!", "black", FLASH)], 26, 2.2, slant=0.14)
    ad.product("fried_chicken", 67, 20, tall=27, shadow=(0, 1.2, 1.0, 0.3))
    ad.product("burger", 88, 21.5, tall=23, shadow=(0, 1.2, 1.0, 0.3))
    return ad.done()


def touch(size=(144, 256)):
    """A tall screen at which one orders by oneself."""
    ad = Ad(*size, CREAM)
    ad.box(0, 0, 100, 27, RED)
    stamped(ad, kilat("name"), 50, 13.5, 54)
    ad.text(50, 35, "MAU MAKAN APA?", "black", INK, wide=80)
    things = [("burger", "BURGER"), ("fried_chicken", "AYAM"), ("iced_coffee", "MINUM"), ("donuts", "MANIS")]
    for index, (thing, name) in enumerate(things):
        x, y = 27 + 46 * (index % 2), 66 + 50 * (index // 2)
        ad.box(x - 20.5, y - 22, x + 20.5, y + 23, WHITE, 4, FLASH, 1.2)
        ad.product(thing, x, y - 4, tall=28 if thing in ("iced_coffee", "burger") else 24, shadow=(0, 1, 1.5, 0.3))
        ad.text(x, y + 17, name, "black", RED, high=8.5, most=34)
    ad.box(8, 146, 92, 170, RED, 5)
    ad.text(50, 158, "MULAI PESAN", "black", FLASH, wide=66)
    return ad.done()


def boards(size=(312, 64)):
    lines = [("PESAN DI SINI", RED, FLASH), ("AMBIL PESANAN", (24, 96, 58), WHITE), ("CUCI TANGAN", (18, 118, 142), WHITE), ("TOILET", INK, WHITE)]
    for words, back, ink in lines:
        ad = Ad(*size, back)
        ad.text(50, 0.5 * ad.tall, words, "black", ink, high=0.56 * ad.tall, most=88)
        yield ad.done()


def thanks(size=(256, 128)):
    """On the flap of a bin."""
    ad = Ad(*size, RED)
    ad.text(50, 17, "TERIMA KASIH", "black", FLASH, wide=78, slant=0.14)
    ad.text(50, 32, "buang sampahmu di sini, ya", "medium", WHITE, wide=70)
    ad.arrow(50, 42, 12, WHITE, 2.4, 90)
    return ad.done()


def queue(size=192):
    """A round sticker on the floor, where one waits for one's turn."""
    ad = Ad(size, size, FLASH)
    ad.ball(50, 50, 49, RED)
    ad.ball(50, 50, 43, FLASH)
    for side in (-1, 1):
        ad.box(50 + side * 13 - 8, 44, 50 + side * 13 + 8, 72, INK, 8)
        ad.box(50 + side * 13 - 7, 76, 50 + side * 13 + 7, 85, INK, 4)
    ad.text(50, 30, "ANTRE DI SINI", "black", RED, wide=66)
    return ad.done()


def shop_page():
    page = Image.new("RGB", (SIDE, SIDE), RED)
    page.paste(strip(), (0, 0))
    for index, picture in enumerate(screens()):
        page.paste(picture, (512 * (index % 2), 160 + 288 * (index // 2)))
    page.paste(emblem(), (0, 736))
    page.paste(orders(), (256, 736))
    page.paste(paper(), (256, 880))
    page.paste(doorway(RED, FLASH, SNOW, "black"), (512, 736))
    page.paste(touch(), (768, 736))
    return page


def wall_page():
    page = Image.new("RGB", (SIDE, SIDE), RED)
    for index, picture in enumerate(posters()):
        page.paste(picture, (256 * index, 0))
    page.paste(mural(), (0, 384))
    for index, picture in enumerate(boards()):
        page.paste(picture, (320 * (index // 2), 768 + 64 * (index % 2)))
    page.paste(queue(), (640, 768))
    page.paste(thanks(), (0, 896))
    return page


PAGES = {"kilat": shop_page, "kilat-walls": wall_page}
