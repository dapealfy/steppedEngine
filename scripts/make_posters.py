"""The banners and billboards that make-signs.py puts on pages: posters, round
and diamond signs, boards of sponsors, and the faces of pylons. Every business
and brand on them is made up, and the photographs show the studio's own island."""

import math
import random
import urllib.request
from pathlib import Path

from PIL import Image, ImageDraw, ImageEnhance, ImageFont, ImageOps

ROOT = Path(__file__).resolve().parent.parent
PHOTOS = ROOT / "assets" / "town" / "photos"
# Typefaces under the SIL Open Font License, from github.com/google/fonts.
FONTS = ROOT / "assets" / "downloads" / "fonts"
SOURCE = "https://raw.githubusercontent.com/google/fonts/main/ofl/"
FACES = {
    "anton": "anton/Anton-Regular.ttf",
    "bebas": "bebasneue/BebasNeue-Regular.ttf",
    "pacifico": "pacifico/Pacifico-Regular.ttf",
    "lobster": "lobster/Lobster-Regular.ttf",
    "heavy": "poppins/Poppins-ExtraBold.ttf",
    "medium": "poppins/Poppins-Medium.ttf",
    "serif": "playfairdisplaysc/PlayfairDisplaySC-Bold.ttf",
}


def face(name, size):
    path = FONTS / Path(FACES[name]).name
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        request = urllib.request.Request(SOURCE + FACES[name], headers={"User-Agent": "Terrain Studio"})
        path.write_bytes(urllib.request.urlopen(request).read())
    return ImageFont.truetype(str(path), int(size))


class Sheet:
    """A picture that is drawn twice as large as it will be."""

    def __init__(self, width, height, back):
        self.w, self.h = width * 2, height * 2
        self.image = Image.new("RGB", (self.w, self.h), back)
        self.pen = ImageDraw.Draw(self.image)

    def done(self):
        return self.image.resize((self.w // 2, self.h // 2), Image.LANCZOS)

    def at(self, x, y):
        return x * self.w, y * self.h

    def box(self, x0, y0, x1, y1, fill, round=0.0):
        box = [*self.at(x0, y0), *self.at(x1, y1)]
        if round:
            self.pen.rounded_rectangle(box, round * self.w, fill=fill)
        else:
            self.pen.rectangle(box, fill=fill)

    def ball(self, x, y, radius, fill, outline=None, wide=0.0):
        x, y, r = x * self.w, y * self.h, radius * self.w
        self.pen.ellipse([x - r, y - r, x + r, y + r], fill=fill, outline=outline, width=int(wide * self.w))

    def shape(self, places, fill):
        self.pen.polygon([self.at(*it) for it in places], fill=fill)

    def write(self, x, y, text, font, high, fill, most=0.9, edge=None, thick=0.0, turn=0):
        """Text around a place, `high` in shares of the width, but never wider than `most`."""
        size = high * self.w * 1.35
        for _ in range(24):
            letters = face(font, size)
            left, top, right, bottom = letters.getbbox(text, stroke_width=int(thick * self.w))
            if right - left <= most * self.w:
                break
            size *= 0.94
        layer = Image.new("L", (right - left + 8, bottom - top + 8), 0)
        ImageDraw.Draw(layer).text((4 - left, 4 - top), text, font=letters, fill=255)
        rim = Image.new("L", layer.size, 0)
        ImageDraw.Draw(rim).text((4 - left, 4 - top), text, font=letters, fill=255, stroke_width=int(thick * self.w))
        if turn:
            layer, rim = (it.rotate(turn, Image.BICUBIC, expand=True) for it in (layer, rim))
        x, y = self.at(x, y)
        corner = (int(x - layer.width / 2), int(y - layer.height / 2))
        if edge:
            self.image.paste(edge, corner, rim)
        self.image.paste(fill, corner, layer)

    def photo(self, name, x0, y0, x1, y1, tones=None, bright=1.0, colour=1.0, middle=0.5):
        picture = Image.open(PHOTOS / f"{name}.jpg").convert("RGB")
        size = (int((x1 - x0) * self.w), int((y1 - y0) * self.h))
        picture = ImageOps.fit(picture, size, Image.LANCZOS, centering=(middle, 0.5))
        if tones:
            picture = ImageOps.colorize(ImageOps.autocontrast(picture.convert("L")), *tones)
        picture = ImageEnhance.Color(ImageEnhance.Brightness(picture).enhance(bright)).enhance(colour)
        self.image.paste(picture, tuple(int(it) for it in self.at(x0, y0)))

    def fade(self, top, bottom, y0=0.0, y1=1.0):
        first, last = int(y0 * self.h), int(y1 * self.h)
        for y in range(first, last):
            t = (y - first) / max(last - first - 1, 1)
            self.pen.line([(0, y), (self.w, y)], fill=tuple(int(a + (b - a) * t) for a, b in zip(top, bottom)))

    # Things to put on posters.

    def bowl(self, x, y, size, skin, fruits):
        for index, (dx, dy, r) in enumerate([(-0.28, -0.12, 0.17), (0.02, -0.2, 0.2), (0.3, -0.1, 0.16), (-0.12, -0.05, 0.15), (0.16, -0.04, 0.15)]):
            self.ball(x + dx * size, y + dy * size * self.w / self.h, r * size, fruits[index % len(fruits)])
        r = 0.52 * size * self.w
        cx, cy = self.at(x, y)
        self.pen.pieslice([cx - r, cy - r, cx + r, cy + r], 0, 180, fill=skin)
        self.pen.rounded_rectangle([cx - r * 1.05, cy - r * 0.1, cx + r * 1.05, cy + r * 0.1], r * 0.08, fill=skin)

    def cup(self, x, y, size, skin, back):
        cx, cy = self.at(x, y)
        s = size * self.w
        self.pen.ellipse([cx + s * 0.22, cy - s * 0.18, cx + s * 0.62, cy + s * 0.22], outline=skin, width=int(s * 0.09))
        self.pen.rounded_rectangle([cx - s * 0.42, cy - s * 0.3, cx + s * 0.36, cy + s * 0.38], s * 0.2, fill=skin)
        self.pen.rectangle([cx - s * 0.42, cy - s * 0.3, cx + s * 0.36, cy - s * 0.05], fill=skin)
        self.pen.rounded_rectangle([cx - s * 0.6, cy + s * 0.44, cx + s * 0.54, cy + s * 0.52], s * 0.04, fill=skin)
        for step in (-0.2, 0.0, 0.2):
            line = [(cx + s * (step - 0.03 + 0.05 * math.sin(t * 0.7)), cy - s * (0.4 + 0.035 * t)) for t in range(12)]
            self.pen.line(line, fill=skin, width=int(s * 0.045), joint="curve")

    def palm(self, x, y, size, fill):
        cx, cy = self.at(x, y)
        s = size * self.w
        trunk = [(cx + s * 0.10 * math.sin(t / 9), cy + s * 0.055 * t) for t in range(20)]
        self.pen.line(trunk, fill=fill, width=int(s * 0.075), joint="curve")
        for angle in (200, 232, 262, 292, 322, 350, 172, 8):
            a = math.radians(angle)
            line = []
            for t in range(14):
                r = s * 0.052 * t
                line.append((cx + math.cos(a) * r, cy + math.sin(a) * r * 0.85 + s * 0.0019 * t * t))
            for index in range(len(line) - 1):
                self.pen.line([line[index], line[index + 1]], fill=fill, width=int(s * (0.075 - 0.0045 * index)))

    def waves(self, y, size, fill, rows=3):
        for row in range(rows):
            base = (y + row * 0.05) * self.h
            line = [(t, base + math.sin(t / self.w * math.tau * 3 + row) * size * self.w) for t in range(0, self.w + 8, 8)]
            self.pen.line(line, fill=fill, width=int(size * self.w * 0.7), joint="curve")

    def flower(self, x, y, size, petals, heart):
        for index in range(5):
            a = math.tau * index / 5 - math.pi / 2
            self.ball(x + math.cos(a) * size * 0.5, y + math.sin(a) * size * 0.5 * self.w / self.h, size * 0.42, petals)
        self.ball(x, y, size * 0.26, heart)

    def code(self, x, y, size, dice, ink=(20, 20, 24), paper=(250, 250, 248)):
        """Looks like a code to scan, but says nothing."""
        cx, cy = self.at(x, y)
        s = size * self.w
        self.pen.rectangle([cx - s / 2, cy - s / 2, cx + s / 2, cy + s / 2], fill=paper)
        cells = 21
        step = s * 0.88 / cells
        left, top = cx - s * 0.44, cy - s * 0.44
        for row in range(cells):
            for column in range(cells):
                corner = any(abs(row - a) < 4 and abs(column - b) < 4 for a, b in ((3, 3), (3, 17), (17, 3)))
                if not corner and dice.random() < 0.48:
                    self.pen.rectangle([left + column * step, top + row * step, left + (column + 1) * step, top + (row + 1) * step], fill=ink)
        for a, b in ((3, 3), (3, 17), (17, 3)):
            for reach, colour in ((3.5, ink), (2.5, paper), (1.5, ink)):
                x0, y0 = left + (b + 0.5) * step, top + (a + 0.5) * step
                self.pen.rectangle([x0 - reach * step, y0 - reach * step, x0 + reach * step, y0 + reach * step], fill=colour)


WHITE, BLACK = (250, 250, 247), (22, 22, 25)


def posters():
    """Sixteen upright ones, half as wide as high."""
    made = []

    def new(back=WHITE):
        made.append(Sheet(256, 512, back))
        return made[-1]

    it = new((232, 236, 240))
    it.write(0.5, 0.09, "LUNARA", "heavy", 0.15, (58, 62, 70))
    it.photo("sunset", 0, 0.18, 1, 0.76, tones=((40, 18, 40), (255, 190, 120)))
    it.palm(0.30, 0.42, 0.62, (30, 14, 26))
    it.write(0.5, 0.88, "NEW MENU", "heavy", 0.12, (58, 62, 70))

    it = new()
    it.fade((38, 40, 130), (96, 72, 190))
    it.write(0.5, 0.06, "OMBAK CLUB", "serif", 0.09, WHITE)
    it.write(0.5, 0.17, "HAPPY HOUR", "heavy", 0.13, (252, 214, 70))
    it.write(0.5, 0.25, "ALL DAY", "heavy", 0.13, WHITE)
    for x, y, c in ((0.3, 0.42, (252, 190, 50)), (0.68, 0.47, (244, 110, 60)), (0.45, 0.54, (80, 200, 170))):
        it.ball(x, y, 0.17, c)
        it.ball(x, y, 0.075, (70, 58, 170))
    for index, line in enumerate(("COCKTAILS", "POOL", "LIVE DJ")):
        it.box(0.08, 0.65 + index * 0.1, 0.92, 0.73 + index * 0.1, (54, 44, 150), 0.03)
        it.write(0.36, 0.69 + index * 0.1, line, "medium", 0.055, WHITE, most=0.48)
        it.write(0.77, 0.69 + index * 0.1, ("2 FOR 1", "FREE", "5 PM")[index], "heavy", 0.055, (252, 190, 50), most=0.26)

    it = new((18, 60, 52))
    it.photo("villa", 0, 0, 1, 0.5, colour=1.1)
    it.write(0.5, 0.58, "VILLA", "serif", 0.2, (232, 206, 142))
    it.write(0.5, 0.68, "FOR SALE", "heavy", 0.13, WHITE)
    it.write(0.5, 0.77, "Leasehold 30 years", "medium", 0.065, (200, 216, 206))
    it.box(0.08, 0.84, 0.92, 0.94, (232, 206, 142), 0.03)
    it.write(0.5, 0.89, "0812 000 0000", "heavy", 0.075, (18, 60, 52))

    it = new(BLACK)
    it.write(0.5, 0.05, "OPEN 9 TO 9", "medium", 0.05, (180, 180, 180))
    it.photo("leaves", 0.08, 0.1, 0.48, 0.44, tones=((20, 30, 4), (190, 224, 40)))
    it.photo("leaves", 0.52, 0.1, 0.92, 0.44, tones=((30, 34, 30), (230, 236, 226)), middle=0.9)
    it.photo("leaves", 0.08, 0.46, 0.92, 0.80, tones=((10, 24, 10), (150, 210, 60)), middle=0.2)
    it.write(0.5, 0.89, "nail's corner", "pacifico", 0.13, WHITE)

    it = new((70, 42, 28))
    it.write(0.5, 0.105, "KOPI", "anton", 0.27, (246, 222, 180))
    it.write(0.5, 0.265, "SORE", "anton", 0.27, (236, 152, 62))
    it.cup(0.52, 0.58, 0.50, (246, 222, 180), (70, 42, 28))
    it.write(0.5, 0.79, "es kopi susu", "lobster", 0.13, (246, 222, 180))
    it.write(0.5, 0.9, "18K", "anton", 0.19, (236, 152, 62))

    it = new()
    it.photo("shore", 0, 0, 1, 1, colour=1.2)
    it.write(0.5, 0.60, "SURF", "anton", 0.42, WHITE, edge=(10, 70, 80), thick=0.012)
    it.write(0.5, 0.76, "& YOGA CAMP", "anton", 0.16, WHITE, edge=(10, 70, 80), thick=0.012)
    it.box(0.2, 0.86, 0.8, 0.94, (244, 196, 60), 0.06)
    it.write(0.5, 0.90, "BOOK NOW", "heavy", 0.075, (20, 50, 60))

    it = new((246, 206, 30))
    it.shape([(0, 0.52), (1, 0.34), (1, 1), (0, 1)], BLACK)
    it.write(0.5, 0.13, "BESI", "anton", 0.4, BLACK)
    it.write(0.5, 0.29, "GYM 24 JAM", "anton", 0.16, BLACK)
    for x in (0.2, 0.8):
        it.box(x - 0.09, 0.55, x + 0.09, 0.71, (246, 206, 30), 0.03)
    it.box(0.2, 0.615, 0.8, 0.645, (190, 192, 196))
    it.write(0.5, 0.83, "DAY PASS", "heavy", 0.1, WHITE)
    it.write(0.5, 0.92, "100K", "anton", 0.17, (246, 206, 30))

    it = new((20, 46, 74))
    it.photo("volcano", 0, 0.235, 1, 0.70, colour=1.25)
    it.write(0.5, 0.075, "SUNRISE", "anton", 0.19, (252, 206, 90))
    it.write(0.5, 0.19, "volcano trek", "pacifico", 0.085, WHITE)
    it.write(0.5, 0.76, "PICK UP 2 AM", "heavy", 0.09, WHITE)
    it.write(0.5, 0.83, "Breakfast included", "medium", 0.06, (190, 210, 226))
    it.box(0.12, 0.88, 0.88, 0.96, (236, 96, 54), 0.03)
    it.write(0.5, 0.92, "JOIN TODAY", "heavy", 0.075, WHITE)

    it = new((110, 208, 200))
    it.write(0.5, 0.1, "SMOOTHIE", "heavy", 0.14, (74, 34, 82))
    it.write(0.5, 0.18, "BOWLS", "heavy", 0.2, WHITE)
    it.bowl(0.5, 0.44, 0.72, WHITE, [(214, 50, 74), (250, 196, 40), (92, 50, 120), (110, 170, 50)])
    it.write(0.5, 0.66, "fresh every day", "pacifico", 0.1, (74, 34, 82))
    it.code(0.5, 0.83, 0.42, random.Random(3))

    it = new((14, 14, 16))
    for ring in range(6):
        for step in range(12 + ring * 4):
            a = math.tau * step / (12 + ring * 4)
            r = 0.07 + ring * 0.058
            it.ball(0.5 + math.cos(a) * r, 0.34 + math.sin(a) * r * 0.5, 0.012 + 0.003 * ring, (236, 232, 222))
    it.write(0.5, 0.68, "INKA", "serif", 0.3, (236, 232, 222))
    it.write(0.5, 0.80, "TATTOO STUDIO", "bebas", 0.13, (200, 60, 50))
    it.write(0.5, 0.90, "walk ins welcome", "medium", 0.06, (170, 168, 162))

    it = new((196, 36, 32))
    it.write(0.5, 0.085, "PIZZA", "anton", 0.24, (255, 226, 150))
    it.write(0.5, 0.215, "SAWAH", "anton", 0.18, WHITE)
    it.shape([(0.14, 0.32), (0.86, 0.32), (0.5, 0.74)], (244, 196, 84))
    it.shape([(0.10, 0.29), (0.90, 0.29), (0.86, 0.34), (0.14, 0.34)], (196, 122, 52))
    for x, y in ((0.34, 0.41), (0.62, 0.40), (0.48, 0.52), (0.52, 0.63)):
        it.ball(x, y, 0.065, (176, 34, 30))
    it.write(0.5, 0.84, "WOOD FIRED", "heavy", 0.1, WHITE)
    it.write(0.5, 0.92, "buy 1 get 1", "lobster", 0.11, (255, 226, 150))

    it = new((250, 250, 247))
    it.box(0, 0, 1, 0.24, (22, 120, 72))
    it.write(0.5, 0.12, "TANAH", "anton", 0.3, WHITE)
    it.write(0.5, 0.33, "DIJUAL", "anton", 0.26, (196, 36, 32))
    it.photo("rice", 0.06, 0.42, 0.94, 0.68, colour=1.2)
    it.write(0.5, 0.75, "12 ARE", "anton", 0.18, (24, 40, 60))
    it.write(0.5, 0.84, "View sawah", "medium", 0.08, (24, 40, 60))
    it.write(0.5, 0.93, "0812 000 0000", "heavy", 0.09, (22, 120, 72))

    it = new()
    it.fade((250, 150, 70), (120, 40, 120))
    it.ball(0.5, 0.42, 0.3, (255, 226, 120))
    for row in range(5):
        it.box(0.1, 0.44 + row * 0.032, 0.9, 0.452 + row * 0.034, (214, 100, 96))
    it.write(0.5, 0.075, "SUNSET", "anton", 0.19, WHITE)
    it.write(0.5, 0.185, "MARKET", "anton", 0.19, WHITE)
    it.write(0.5, 0.74, "FOOD - MUSIC - ART", "heavy", 0.075, WHITE)
    it.write(0.5, 0.84, "every Friday", "pacifico", 0.13, (255, 226, 120))
    it.write(0.5, 0.94, "FREE ENTRY", "heavy", 0.08, WHITE)

    it = new((236, 244, 250))
    it.box(0, 0.78, 1, 1, (26, 110, 184))
    it.box(0.42, 0.12, 0.58, 0.36, (26, 110, 184))
    it.box(0.26, 0.2, 0.74, 0.28, (26, 110, 184))
    it.write(0.5, 0.47, "SEHATI", "heavy", 0.17, (26, 110, 184))
    it.write(0.5, 0.57, "DENTAL & SKIN", "heavy", 0.09, (70, 84, 100))
    it.write(0.5, 0.65, "CLINIC", "heavy", 0.09, (70, 84, 100))
    it.write(0.5, 0.85, "OPEN DAILY", "heavy", 0.1, WHITE)
    it.write(0.5, 0.93, "8 AM - 9 PM", "medium", 0.08, WHITE)

    it = new((16, 28, 58))
    it.photo("bay", 0, 0.3, 1, 0.72, tones=((10, 20, 50), (120, 220, 220)))
    it.write(0.5, 0.09, "TELUK", "heavy", 0.2, (120, 220, 220))
    it.write(0.5, 0.2, "coworking", "medium", 0.11, WHITE)
    it.write(0.5, 0.8, "FAST WIFI", "heavy", 0.11, WHITE)
    it.write(0.5, 0.88, "GOOD COFFEE", "heavy", 0.09, WHITE)
    it.write(0.5, 0.95, "first day free", "medium", 0.06, (120, 220, 220))

    it = new((248, 214, 222))
    it.write(0.5, 0.12, "SARI", "serif", 0.26, (136, 30, 70))
    it.write(0.5, 0.22, "SPA & MASSAGE", "heavy", 0.085, (136, 30, 70))
    it.flower(0.5, 0.46, 0.34, WHITE, (250, 206, 80))
    it.flower(0.2, 0.64, 0.14, WHITE, (250, 206, 80))
    it.flower(0.82, 0.31, 0.12, WHITE, (250, 206, 80))
    it.write(0.5, 0.76, "60 MIN", "heavy", 0.12, (136, 30, 70))
    it.write(0.5, 0.88, "150K", "anton", 0.26, (136, 30, 70))
    return [it.done() for it in made]


def badges():
    """Eight round ones, three for a square that stands on its corner, and five
    square ones. What lies outside of the round ones does not show."""
    made = []

    def new(back):
        made.append(Sheet(256, 256, back))
        return made[-1]

    it = new((52, 50, 58))
    it.bowl(0.5, 0.36, 0.46, (240, 238, 232), [(110, 70, 150), (150, 96, 180), (240, 238, 232)])
    it.write(0.5, 0.68, "Nala Bowls", "lobster", 0.17, (240, 238, 232), most=0.8)
    it = new((26, 92, 66))
    it.write(0.5, 0.5, "TUMI", "heavy", 0.27, WHITE, most=0.76)
    it.write(0.5, 0.7, "KITCHEN", "medium", 0.07, WHITE)
    it = new((92, 58, 36))
    it.cup(0.52, 0.38, 0.4, (246, 226, 190), (92, 58, 36))
    it.write(0.5, 0.74, "KAYU", "serif", 0.17, (246, 226, 190), most=0.6)
    it = new((24, 112, 170))
    it.waves(0.62, 0.028, WHITE)
    it.write(0.5, 0.42, "OMBAK", "anton", 0.26, WHITE, most=0.8)
    it = new((120, 128, 88))
    it.write(0.5, 0.48, "sage", "pacifico", 0.34, (248, 244, 230), most=0.8)
    it.write(0.5, 0.74, "HOME & LIVING", "medium", 0.06, (248, 244, 230))
    it = new((200, 44, 38))
    it.write(0.5, 0.42, "LOKA", "anton", 0.32, (255, 236, 200), most=0.8)
    it.write(0.5, 0.66, "BURGER BAR", "heavy", 0.085, (255, 236, 200))
    it = new((238, 146, 170))
    it.flower(0.5, 0.36, 0.26, WHITE, (250, 206, 80))
    it.write(0.5, 0.74, "Mandi Lulur", "lobster", 0.13, (110, 20, 60), most=0.76)
    it = new((248, 200, 44))
    it.palm(0.44, 0.26, 0.42, (24, 92, 60))
    it.write(0.5, 0.76, "ES KELAPA", "anton", 0.14, (24, 92, 60), most=0.74)

    # These are turned, so that they are upright once the square stands on its corner.
    for back, ink, word, small in (((236, 112, 30), (70, 30, 12), "anywhere.", None), ((250, 212, 40), BLACK, "SURF", "BOARD REPAIR"), ((22, 128, 128), WHITE, "YOGA", "UPSTAIRS")):
        it = Sheet(256, 256, back)
        upright = Sheet(256, 256, back)
        upright.write(0.5, 0.5, word, "heavy", 0.2, ink, most=0.86)
        if small:
            upright.write(0.5, 0.66, small, "medium", 0.06, ink, most=0.5)
        it.image.paste(upright.image.rotate(45, Image.BICUBIC, fillcolor=back))
        made.append(it)

    it = new((40, 42, 50))
    skin = (70, 206, 160)
    it.shape([(0.32, 0.5), (0.36, 0.32), (0.64, 0.32), (0.7, 0.2), (0.78, 0.26), (0.74, 0.38), (0.70, 0.62), (0.63, 0.62), (0.62, 0.48), (0.44, 0.48), (0.42, 0.62), (0.35, 0.62)], skin)
    it.ball(0.72, 0.21, 0.065, skin)
    it.shape([(0.33, 0.36), (0.22, 0.2), (0.27, 0.18), (0.38, 0.33)], skin)
    it.write(0.5, 0.78, "kancil", "heavy", 0.18, skin)
    it = new((18, 74, 164))
    it.shape([(0, 0.1), (0.16, 0), (0.42, 0), (0.1, 1), (0, 1)], (92, 176, 232))
    it.write(0.62, 0.3, "ATM", "heavy", 0.22, WHITE, most=0.6)
    it.write(0.62, 0.56, "BNU", "heavy", 0.24, WHITE, most=0.6)
    it.write(0.62, 0.82, "24 JAM", "medium", 0.09, WHITE)
    it = new((238, 240, 244))
    for index, colour in enumerate(((196, 40, 60), (240, 150, 40), (30, 110, 180))):
        it.box(0.14, 0.34 + index * 0.1, 0.86, 0.42 + index * 0.1, colour)
    it.write(0.5, 0.18, "We accept", "medium", 0.1, (40, 44, 60))
    it.write(0.5, 0.82, "KARTU NUSA", "heavy", 0.11, (40, 44, 60))
    it = new((250, 212, 30))
    it.write(0.5, 0.28, "WiFi", "heavy", 0.26, BLACK)
    it.write(0.5, 0.535, "AC", "anton", 0.15, (196, 36, 32))
    it.write(0.5, 0.80, "ROOMS", "anton", 0.15, BLACK)
    it = new((26, 26, 28))
    it.write(0.5, 0.36, "CAFE", "anton", 0.26, (244, 196, 60))
    it.shape([(0.18, 0.66), (0.62, 0.66), (0.62, 0.56), (0.86, 0.72), (0.62, 0.88), (0.62, 0.78), (0.18, 0.78)], (244, 196, 60))
    return [it.done() for it in made]


def sponsors():
    """Eight boards, twice as wide as high: a sponsor on top, the shop below."""
    made = []
    rows = [
        ("BISKUIT LEZAT", (200, 34, 40), (255, 226, 140), "MINI MARKET", "KADEK", "biscuit"),
        ("KOPI GUNUNG", (60, 34, 24), (246, 216, 160), "WARUNG", "NYOMAN", "cup"),
        ("TEH MELATI", (24, 122, 66), (252, 246, 210), "TOKO", "DUA PUTRA", "flower"),
        ("MIE JAGO", (250, 190, 30), (190, 26, 30), "SEMBAKO", "MEN LUH", "bowl"),
        ("AIR MURNI", (40, 146, 214), WHITE, "DEPOT", "TIRTA", "waves"),
        ("SIRUP SEGAR", (226, 60, 120), (255, 236, 120), "TOKO", "BU RAI", "balls"),
        ("PULSA CEPAT", (92, 44, 150), WHITE, "KONTER", "PAK TUT", "bars"),
        ("SABUN KINCLONG", (20, 160, 170), WHITE, "GROSIR", "SARI", "balls"),
    ]
    for title, back, ink, kind, shop, thing in rows:
        it = Sheet(512, 256, back)
        dark = tuple(int(c * 0.75) for c in back)
        for ring in range(3):
            it.ball(0.84, 0.36, 0.20 - ring * 0.05, (dark, back, dark)[ring])
        if thing == "biscuit":
            for x, y in ((0.74, 0.34), (0.86, 0.28), (0.82, 0.52), (0.94, 0.46)):
                it.box(x - 0.05, y - 0.09, x + 0.05, y + 0.09, (226, 170, 92), 0.01)
                it.ball(x, y, 0.018, (176, 40, 44))
        elif thing == "cup":
            it.cup(0.84, 0.42, 0.18, ink, back)
        elif thing == "flower":
            it.flower(0.84, 0.36, 0.13, WHITE, (250, 206, 80))
        elif thing == "bowl":
            it.bowl(0.84, 0.36, 0.22, (190, 26, 30), [(252, 236, 170), (120, 170, 60), (246, 150, 50)])
        elif thing == "waves":
            it.waves(0.44, 0.012, WHITE)
        elif thing == "bars":
            for step in range(4):
                it.box(0.72 + step * 0.065, 0.5 - step * 0.09, 0.765 + step * 0.065, 0.56, (250, 206, 60))
        else:
            for x, y, r in ((0.76, 0.3, 0.05), (0.88, 0.22, 0.035), (0.86, 0.44, 0.06), (0.95, 0.38, 0.03)):
                it.ball(x, y, r, tuple(min(255, c + 70) for c in back))
        it.write(0.36, 0.34, title, "heavy", 0.105, ink, most=0.62, edge=dark, thick=0.006)
        it.box(0, 0.68, 1, 1, (250, 226, 60))
        it.write(0.24, 0.84, kind, "heavy", 0.055, (30, 34, 60), most=0.4)
        it.write(0.70, 0.84, shop, "anton", 0.115, (190, 26, 30), most=0.5)
        made.append(it.done())
    return made


def columns():
    """The faces of two pylons, four times as high as wide."""
    made = []
    dice = random.Random(9)
    for back, ink, light in (((96, 206, 198), (60, 26, 74), WHITE), ((34, 34, 40), (246, 190, 70), WHITE)):
        first = back[0] > 60
        it = Sheet(256, 1024, back)
        it.ball(0.5, 0.075, 0.24, WHITE if first else ink)
        it.write(0.5, 0.075, "Nala" if first else "KAYU", "lobster" if first else "serif", 0.16, ink if first else back, most=0.42)
        for index, line in enumerate(("ORGANIC", "FRUIT", "BOWLS") if first else ("COFFEE", "BRUNCH", "BAKERY")):
            it.write(0.5, 0.2 + index * 0.048, line, "heavy", 0.13, light)
        it.code(0.5, 0.45, 0.6, dice)
        it.write(0.5, 0.57, "SCAN FOR MENU", "heavy", 0.075, light)
        if first:
            it.bowl(0.5, 0.74, 0.7, WHITE, [(214, 50, 74), (250, 196, 40), (92, 50, 120), (110, 170, 50)])
        else:
            it.cup(0.5, 0.74, 0.56, ink, back)
        it.box(0, 0.9, 1, 1, ink)
        it.write(0.5, 0.95, "ORDER HERE" if first else "OPEN 7 AM", "heavy", 0.1, WHITE if first else back)
        made.append(it.done())

        it = Sheet(256, 1024, back)
        words = ("THE", "NALA", "SHOP") if first else ("KAYU", "COFFEE", "HOUSE")
        for block in range(2):
            top = 0.08 + block * 0.45
            for index, line in enumerate(words):
                it.write(0.5, top + index * 0.062, line, "heavy", 0.2, ink if first else light)
            it.box(0.08, top + 0.2, 0.92, top + 0.25, ink, 0.02)
            it.write(0.5, top + 0.225, "ORDER HERE" if first else "2ND FLOOR", "heavy", 0.09, light if first else back)
        it.ball(0.5, 0.43, 0.3, WHITE if first else ink)
        it.write(0.5, 0.43, "yum!" if first else "hi.", "pacifico", 0.2, (214, 50, 74) if first else back)
        it.ball(0.5, 0.88, 0.32, (214, 50, 74) if first else light)
        it.write(0.5, 0.88, "25%", "anton", 0.24, WHITE if first else back)
        made.append(it.done())
    return made
