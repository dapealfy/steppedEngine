"""Makes the promotions of Pamer: square pictures and short clips of businesses on
the island, from the same products and lettering as its banners and from pictures
that were taken in the game. A clip is one file with twelve pictures, four in a
row, which the phone shows forwards and backwards. Also cuts a few views of the
island to the size of a post.

    python3 scripts/make-pamer.py [name ...]
"""

import math
import sys
from pathlib import Path

from PIL import Image, ImageEnhance, ImageFilter, ImageOps

from banners import kit
from banners.kit import BLACK, CREAM, ROOT, WHITE, Ad, mixed

OUT = ROOT / "assets" / "pamer"
SIDE, FRAME, FRAMES, ACROSS = 480, 384, 12, 4
STILLS, CLIPS = {}, {}


def still(draw):
    STILLS[draw.__name__] = draw
    return draw


def clip(draw):
    """Draws the moment `t`, from 0 to 1."""
    CLIPS[draw.__name__] = draw
    return draw


def sheet(back=WHITE, seed=1):
    return Ad(SIDE, SIDE, back, seed)


def taken(ad, name, zoom=1.0, middle=(0.5, 0.5), bright=1.0, blur=0.0):
    """Fills the sheet with a picture that somebody has taken in the game."""
    picture = Image.open(OUT / f"{name}.jpg").convert("RGB")
    size = min(picture.size) / zoom
    left, top = (picture.width - size) * middle[0], (picture.height - size) * middle[1]
    picture = picture.resize(ad.image.size, Image.LANCZOS, (left, top, left + size, top + size))
    if bright != 1.0:
        picture = ImageEnhance.Brightness(picture).enhance(bright)
    ad.image = picture.filter(ImageFilter.GaussianBlur(blur * ad.unit)) if blur else picture


def swings(t, count=1.0):
    return 0.5 - 0.5 * math.cos(math.tau * count * t)


@still
def burger():
    ad = sheet((226, 32, 22))
    ad.glow(50, 58, 80, (255, 150, 10), 1.0)
    ad.rays(50, 58, 22, (255, 196, 30), 0.5, fade=95)
    ad.text(50, 7, "BURGER BAGONG", "lucky", WHITE, wide=52, deep=(0.4, 0.7, (120, 10, 8)))
    ad.text(50, 23, "BUY 1, GET 1", "lucky", (255, 222, 40), wide=90, edge=(120, 8, 6), thick=1.1, deep=(0.8, 1.8, (120, 8, 6)))
    ad.product("burger", 44, 63, wide=52, shadow=(0, 4, 3, 0.45))
    ad.price(82, 50, 14, "55K", "FOR TWO", fill=(255, 226, 20), ink=(170, 12, 10), font="lucky", turn=10, edge=WHITE)
    ad.box(0, 88, 100, 100, (28, 14, 12))
    ad.text(50, 94, "EVERY TUESDAY, ALL DAY", "heavy", (255, 214, 30), wide=74)
    return ad


@still
def donuts():
    ad = sheet((255, 118, 160))
    ad.dots((255, 160, 190), 40, 100, 6, 0.5, 0.6)
    ad.text(50, 13, "DON'T PANIC.", "titan", WHITE, wide=84, deep=(0.6, 1.2, (170, 30, 80)))
    ad.text(50, 27, "6 DONUTS, PAY 5.", "titan", (255, 236, 120), wide=80, deep=(0.6, 1.2, (170, 30, 80)))
    ad.product("donuts", 50, 62, wide=66, shadow=(0, 3, 3, 0.3))
    ad.price(16, 78, 13, "18K", "EACH", fill=(60, 190, 178), ink=WHITE, font="titan", turn=-10, edge=WHITE)
    ad.text(56, 94, "DONAT DRAMA  -  KUTARA", "heavy", WHITE, wide=62)
    return ad


@still
def surf():
    ad = sheet((10, 130, 190))
    ad.photo("shore", bright=0.92, colour=1.15)
    ad.shade(0, 48, (4, 60, 96), 0.75, 0.0)
    ad.text(50, 10, "OMBAK BARU SURF SCHOOL", "heavy", WHITE, wide=74)
    ad.text(50, 25, "STAND UP", "kaushan", WHITE, wide=70, turn=4, shadow=(0.6, 1.0, 1.2, 0.4))
    ad.text(50, 41, "ON DAY ONE", "kaushan", (255, 226, 60), wide=74, turn=4, shadow=(0.6, 1.0, 1.2, 0.4))
    ad.product("surfboards", 33, 72, tall=52, shadow=(1, 3, 3, 0.35))
    ad.price(76, 68, 16, "-30%", "THIS WEEK", fill=(255, 92, 60), ink=WHITE, font="anton", turn=8, edge=WHITE)
    ad.box(0, 91, 100, 100, (6, 48, 78))
    ad.text(50, 95.5, "ALL BOARDS INCLUDED  -  PANTAI KUTARA", "heavy", WHITE, wide=84)
    return ad


@still
def boats():
    ad = sheet((8, 60, 90))
    ad.photo("bay", bright=1.0, colour=1.2)
    ad.shade(52, 100, (2, 26, 44), 0.0, 0.9)
    ad.text(50, 12, "NUSA KARANG", "bebas", WHITE, wide=52, space=1.0, shadow=(0.4, 0.8, 1.2, 0.5))
    ad.text(50, 68, "See the bay", "pacifico", WHITE, wide=66, shadow=(0.5, 1.0, 1.4, 0.5))
    ad.text(50, 82, "KIDS SAIL FREE ON SUNDAYS", "heavy", (255, 222, 70), wide=78)
    ad.text(50, 92, "BOATS LEAVE 08.00 AND 12.00  -  350K", "medium", WHITE, wide=72)
    return ad


@still
def villa():
    ad = sheet((244, 240, 230))
    ad.photo("villa", 8, 8, 92, 62)
    ad.text(50, 72, "Wake up here.", "italic", (40, 44, 36), wide=62)
    ad.text(50, 83, "SAWAH ESTATE", "didone", (120, 104, 72), wide=34)
    ad.text(50, 92, "Two nights, third one free. Rainy season only.", "medium", (70, 70, 64), wide=70)
    return ad


@still
def driver():
    ad = sheet((250, 108, 22))
    ad.photo("street", bright=0.62, colour=0.7)
    ad.lay((250, 108, 22), Image.new("L", ad.image.size, 120))
    ad.shade(40, 100, (60, 20, 0), 0.0, 0.85)
    ad.text(50, 14, "RydeGo Driver", "black", WHITE, wide=56)
    ad.stack(50, 34, [("YOUR BIKE.", "archivo", WHITE), ("YOUR HOURS.", "archivo", WHITE), ("YOUR RUSOS.", "archivo", (255, 224, 90))], 78, 2.6)
    ad.pill(50, 88, "Open the app and go online", "heavy", WHITE, (226, 84, 8), high=5.2)
    return ad


@still
def summer():
    ad = sheet((255, 198, 40))
    ad.rays(50, 60, 20, (255, 216, 90), 0.8)
    ad.text(50, 9, "KACA SURYA", "bungee", (214, 60, 40), wide=44)
    ad.text(50, 26, "UP TO 70% OFF", "anton", (214, 60, 40), wide=84)
    ad.product("summer", 50, 62, wide=74, shadow=(0, 3, 3, 0.3))
    ad.ribbon(50, 91, "UNTIL IT RAINS", "heavy", (214, 60, 40), WHITE, wide=62, high=10)
    return ad


@clip
def komodo(t):
    """The full moon party of the banner in the streets, with its lights on."""
    ad = sheet((26, 8, 46))
    ad.glow(50, 34, 75, mixed((190, 30, 200), (40, 90, 240), swings(t)), 0.9)
    ad.rays(50, 34, 16, mixed((255, 90, 230), (90, 210, 255), swings(t)), 0.4, twist=0.39 * t, fade=95)
    ad.product("disco", 50, 34, wide=44 + 2 * swings(t), ground=False, bright=1.0 + 0.35 * swings(t, 2))
    lit = 0.35 + 0.65 * swings(t, 2)
    ad.neon(50, 70, "FULL MOON PARTY", "righteous", mixed((90, 20, 90), (255, 60, 200), lit), wide=84)
    ad.text(50, 83, "KOMODO CLUB", "wide", WHITE, wide=50)
    ad.text(50, 92, "SATURDAY  -  FREE BEFORE 10 PM", "heavy", (120, 226, 255), wide=66)
    return ad


@clip
def opening(t):
    """A club opens in Nusa Tiga. It counts down the days on a wall of light."""
    ad = sheet((6, 14, 34))
    for index in range(5):
        way = 0.5 * math.sin(math.tau * (0.5 * t + 0.17 * index))
        foot = 10 + 20 * index
        mask, pen = ad.layer()
        pen.polygon([ad.px(foot - 1, 100)[0:2], ad.px(foot + 1, 100)[0:2], ad.px(foot + 70 * way + 9, 0)[0:2], ad.px(foot + 70 * way - 9, 0)[0:2]], fill=255)
        ad.lay([(20, 170, 255), (90, 90, 255), (0, 230, 210), (120, 60, 255), (20, 170, 255)][index], mask.filter(ImageFilter.GaussianBlur(2.2 * ad.unit)), 0.5)
    ad.text(50, 14, "GRAND OPENING", "wide", WHITE, wide=66)
    lit = 0.45 + 0.55 * swings(t, 2)
    ad.neon(50, 41, "PAUS", "righteous", mixed((10, 60, 110), (70, 220, 255), lit), wide=62)
    ad.neon(50, 62, "BIRU", "righteous", mixed((10, 60, 110), (70, 220, 255), 1.45 - lit), wide=50)
    ad.text(50, 80, "NUSA TIGA  -  THIS FRIDAY", "heavy", WHITE, wide=62)
    ad.pill(50, 90, "FIRST 100 GUESTS GET IN FREE", "heavy", (70, 220, 255), (6, 14, 34), high=4.6)
    return ad


@clip
def half(t):
    """Everything for half its price, for one day."""
    ad = sheet((24, 18, 12))
    ad.glow(50, 50, 70, (255, 176, 40), 0.35 + 0.35 * swings(t))
    ad.confetti(70, [(255, 206, 80), (255, 240, 190), (214, 140, 40)])
    ad.text(50, 10, "TOKO TERANG BULAN", "heavy", (255, 226, 160), wide=54)
    ad.text(50, 24, "Grand Opening", "pacifico", WHITE, wide=62)
    ad.product("fifty", 50, 53, wide=78 + 4 * swings(t), ground=False, bright=0.95 + 0.3 * swings(t))
    ad.text(50, 78, "OFF EVERYTHING", "anton", (255, 206, 80), wide=56)
    ad.ribbon(50, 91, "SATURDAY, 10 AM", "heavy", (220, 40, 60), WHITE, wide=56, high=9)
    return ad


@clip
def merak_night(t):
    """The peacock of Merak lights up, feather by feather."""
    ad = sheet(BLACK)
    taken(ad, "merak", 1.0 + 0.10 * t, (0.5, 0.36), 0.55 + 0.6 * swings(t))
    ad.glow(50, 32, 60, (40, 255, 210), 0.10 + 0.22 * swings(t))
    ad.shade(66, 100, (0, 18, 18), 0.0, 0.92)
    ad.text(50, 83, "TONIGHT AT MERAK", "didone", (190, 255, 236), wide=66)
    ad.text(50, 92, "CANGGALA  -  DOORS OPEN AT 21.00", "medium", WHITE, wide=62)
    return ad


@clip
def salsa(t):
    ad = sheet(BLACK)
    taken(ad, "disco", 1.10, (0.15 + 0.7 * t, 0.2), 0.8 + 0.25 * swings(t, 2))
    ad.shade(60, 100, (40, 0, 4), 0.0, 0.92)
    ad.text(50, 74, "Salsa night", "pacifico", (255, 214, 150), wide=62, shadow=(0.5, 0.9, 1.2, 0.5))
    ad.text(50, 87, "TWO COCKTAILS, ONE PRICE", "heavy", WHITE, wide=66)
    ad.text(50, 94, "LA SELVA  -  UNTIL 11 PM", "medium", (255, 214, 150), wide=42)
    return ad


@clip
def sunset(t):
    ad = sheet((250, 150, 80))
    ad.fade((92, 34, 104), (255, 164, 70), 0, 70)
    ad.glow(50, 60 + 6 * t, 58, (255, 236, 150), 0.9)
    ad.ball(50, 56 + 8 * t, 13, (255, 244, 190))
    ad.box(0, 70, 100, 100, (60, 26, 84))
    for row in range(4):
        wide = (20 - 3.4 * row) * (0.75 + 0.25 * math.sin(math.tau * (t + 0.21 * row)))
        ad.box(50 - wide, 71.5 + 1.8 * row, 50 + wide, 72.3 + 1.8 * row, (255, 190, 110), 0.5)
    ad.product("cocktails", 22, 74, tall=40, shadow=(1, 2, 2, 0.35))
    ad.text(50, 13, "TIRTA SENJA", "righteous", WHITE, wide=42)
    ad.text(50, 29, "Sunset Sessions", "pacifico", WHITE, wide=78, shadow=(0.5, 0.9, 1.2, 0.35))
    ad.text(66, 86, "FREE ENTRY", "anton", (255, 224, 110), wide=38)
    ad.text(66, 95, "BEFORE 5 PM, FRI TO SUN", "heavy", WHITE, wide=48)
    return ad


# Views of the island, from pictures of it that were made for its banners or its papers: the file,
# and which part of it.
VIEWS = {
    "rice": ("assets/town/photos/rice.jpg", (0, 0, 512, 512)),
    "river": ("assets/town/photos/river.jpg", (0, 0, 512, 512)),
    "volcano": ("assets/town/photos/volcano.jpg", (0, 0, 512, 512)),
    "sundown": ("assets/town/photos/sunset.jpg", (0, 0, 512, 512)),
    "hero": ("docs/milestone-9-ngurah-rai.jpg", (380, 130, 1210, 960)),
    "underpass": ("docs/milestone-9-underpass.jpg", (300, 60, 1240, 1000)),
    "waterfall": ("docs/milestone-7-fall-above.jpg", (240, 0, 1040, 800)),
}


def main():
    wanted = sys.argv[1:]
    asked = lambda name: not wanted or name in wanted
    for name, (file, box) in VIEWS.items():
        if asked(name):
            Image.open(ROOT / file).convert("RGB").crop(box).resize((440, 440), Image.LANCZOS).save(OUT / f"{name}.jpg", quality=86)
    for name, draw in STILLS.items():
        if asked(name):
            draw().done().save(OUT / f"{name}.jpg", quality=88)
    for name, draw in CLIPS.items():
        if asked(name):
            strip = Image.new("RGB", (FRAME * ACROSS, FRAME * FRAMES // ACROSS))
            for index in range(FRAMES):
                picture = draw(index / (FRAMES - 1)).done().resize((FRAME, FRAME), Image.LANCZOS)
                strip.paste(picture, (FRAME * (index % ACROSS), FRAME * (index // ACROSS)))
            strip.save(OUT / f"{name}.jpg", quality=80)


main()
