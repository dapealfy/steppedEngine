"""Boards of sponsors, the faces of pylons and the wide signs over shops. Every
business on them is made up."""

import math
import random

from PIL import Image, ImageDraw, ImageEnhance, ImageOps

from .kit import PHOTOS, face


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


# The second lot: more of every kind, so that a street never shows the same one twice.


def icon(it, name, x, y, s, ink, back):
    """Small drawings for signs, about `s` wide."""
    X, Y = it.at(x, y)
    u = s * it.w
    p = it.pen
    if name == "burger":
        p.pieslice([X - u * 0.5, Y - u * 0.5, X + u * 0.5, Y + u * 0.3], 180, 360, fill=(226, 160, 74))
        for index, c in enumerate(((96, 160, 60), (120, 60, 36), (246, 200, 60))):
            p.rounded_rectangle([X - u * 0.54, Y - u * 0.08 + index * u * 0.09, X + u * 0.54, Y + u * 0.02 + index * u * 0.09], u * 0.04, fill=c)
        p.rounded_rectangle([X - u * 0.5, Y + u * 0.2, X + u * 0.5, Y + u * 0.38], u * 0.09, fill=(226, 160, 74))
    elif name == "fish":
        p.ellipse([X - u * 0.5, Y - u * 0.24, X + u * 0.3, Y + u * 0.24], fill=ink)
        p.polygon([(X + u * 0.2, Y), (X + u * 0.54, Y - u * 0.26), (X + u * 0.54, Y + u * 0.26)], fill=ink)
        p.ellipse([X - u * 0.36, Y - u * 0.1, X - u * 0.28, Y - u * 0.02], fill=back)
    elif name == "ice":
        p.polygon([(X - u * 0.24, Y), (X + u * 0.24, Y), (X, Y + u * 0.55)], fill=(214, 156, 84))
        for dx, dy, c in ((-0.16, -0.1, (240, 130, 160)), (0.16, -0.1, (250, 236, 200)), (0, -0.3, (120, 80, 50))):
            p.ellipse([X + (dx - 0.2) * u, Y + (dy - 0.2) * u, X + (dx + 0.2) * u, Y + (dy + 0.2) * u], fill=c)
    elif name == "coconut":
        p.ellipse([X - u * 0.4, Y - u * 0.3, X + u * 0.4, Y + u * 0.45], fill=(70, 150, 60))
        p.ellipse([X - u * 0.24, Y - u * 0.34, X + u * 0.24, Y - u * 0.12], fill=(250, 246, 230))
        p.line([(X + u * 0.05, Y - u * 0.2), (X + u * 0.3, Y - u * 0.62)], fill=(230, 60, 60), width=int(u * 0.06))
    elif name == "board":
        p.ellipse([X - u * 0.17, Y - u * 0.6, X + u * 0.17, Y + u * 0.6], fill=ink)
        p.line([(X, Y - u * 0.56), (X, Y + u * 0.56)], fill=back, width=int(u * 0.03))
    elif name == "tooth":
        p.rounded_rectangle([X - u * 0.34, Y - u * 0.4, X + u * 0.34, Y + u * 0.1], u * 0.2, fill=ink)
        p.polygon([(X - u * 0.33, Y - u * 0.05), (X - u * 0.02, Y - u * 0.05), (X - u * 0.2, Y + u * 0.45)], fill=ink)
        p.polygon([(X + u * 0.33, Y - u * 0.05), (X + u * 0.02, Y - u * 0.05), (X + u * 0.2, Y + u * 0.45)], fill=ink)
    elif name == "scissors":
        for side in (-1, 1):
            p.line([(X + side * u * 0.18, Y + u * 0.2), (X - side * u * 0.2, Y - u * 0.5)], fill=ink, width=int(u * 0.09))
            p.ellipse([X + side * u * 0.22 - u * 0.15, Y + u * 0.14, X + side * u * 0.22 + u * 0.15, Y + u * 0.44], outline=ink, width=int(u * 0.07))
    elif name == "paw":
        p.ellipse([X - u * 0.26, Y - u * 0.02, X + u * 0.26, Y + u * 0.42], fill=ink)
        for dx, dy in ((-0.34, -0.12), (-0.13, -0.32), (0.13, -0.32), (0.34, -0.12)):
            p.ellipse([X + (dx - 0.11) * u, Y + (dy - 0.14) * u, X + (dx + 0.11) * u, Y + (dy + 0.14) * u], fill=ink)
    elif name == "leaf":
        p.pieslice([X - u * 0.7, Y - u * 0.4, X + u * 0.3, Y + u * 0.6], 270, 360, fill=ink)
        p.pieslice([X - u * 0.2, Y - u * 0.4, X + u * 0.8, Y + u * 0.6], 90, 180, fill=ink)
        p.line([(X - u * 0.3, Y + u * 0.5), (X + u * 0.26, Y - u * 0.34)], fill=back, width=int(u * 0.035))
    elif name == "camera":
        p.rounded_rectangle([X - u * 0.5, Y - u * 0.25, X + u * 0.5, Y + u * 0.36], u * 0.08, fill=ink)
        p.rectangle([X - u * 0.2, Y - u * 0.36, X + u * 0.2, Y - u * 0.2], fill=ink)
        p.ellipse([X - u * 0.22, Y - u * 0.16, X + u * 0.22, Y + u * 0.28], fill=back)
        p.ellipse([X - u * 0.12, Y - u * 0.06, X + u * 0.12, Y + u * 0.18], fill=ink)
    elif name == "house":
        p.polygon([(X - u * 0.55, Y - u * 0.05), (X, Y - u * 0.5), (X + u * 0.55, Y - u * 0.05)], fill=ink)
        p.rectangle([X - u * 0.4, Y - u * 0.06, X + u * 0.4, Y + u * 0.4], fill=ink)
        p.rectangle([X - u * 0.1, Y + u * 0.08, X + u * 0.1, Y + u * 0.4], fill=back)
    elif name == "shirt":
        p.polygon([(X - u * 0.24, Y - u * 0.4), (X + u * 0.24, Y - u * 0.4), (X + u * 0.55, Y - u * 0.12), (X + u * 0.36, Y + u * 0.06), (X + u * 0.28, Y), (X + u * 0.28, Y + u * 0.45), (X - u * 0.28, Y + u * 0.45), (X - u * 0.28, Y), (X - u * 0.36, Y + u * 0.06), (X - u * 0.55, Y - u * 0.12)], fill=ink)
        p.ellipse([X - u * 0.12, Y - u * 0.5, X + u * 0.12, Y - u * 0.3], fill=back)
    elif name == "drop":
        p.ellipse([X - u * 0.28, Y - u * 0.05, X + u * 0.28, Y + u * 0.48], fill=ink)
        p.polygon([(X - u * 0.255, Y + u * 0.1), (X + u * 0.255, Y + u * 0.1), (X, Y - u * 0.5)], fill=ink)
    elif name == "note":
        for dx in (-0.25, 0.25):
            p.ellipse([X + (dx - 0.16) * u, Y + u * 0.2, X + (dx + 0.1) * u, Y + u * 0.42], fill=ink)
            p.line([(X + (dx + 0.07) * u, Y + u * 0.3), (X + (dx + 0.07) * u, Y - u * 0.4)], fill=ink, width=int(u * 0.06))
        p.line([(X - u * 0.2, Y - u * 0.38), (X + u * 0.34, Y - u * 0.38)], fill=ink, width=int(u * 0.12))
    elif name == "sun":
        p.ellipse([X - u * 0.24, Y - u * 0.24, X + u * 0.24, Y + u * 0.24], fill=ink)
        for step in range(12):
            a = math.tau * step / 12
            p.line([(X + math.cos(a) * u * 0.32, Y + math.sin(a) * u * 0.32), (X + math.cos(a) * u * 0.48, Y + math.sin(a) * u * 0.48)], fill=ink, width=int(u * 0.05))
    elif name == "cup":
        it.cup(x, y, s, ink, back)
    elif name == "bowl":
        it.bowl(x, y, s, ink, [(214, 70, 60), (120, 170, 60), (246, 190, 60)])
    elif name == "flower":
        it.flower(x, y, s * 0.5, ink, (250, 206, 80))
    elif name == "palm":
        it.palm(x, y - s * 0.2, s, ink)


def more_sponsors():
    rows = [
        ("SUSU SAPI", (240, 244, 250), (40, 80, 160), "TOKO", "PUTU", "drop"),
        ("KERUPUK UDANG", (244, 130, 60), WHITE, "WARUNG", "BU EKA", "sun"),
        ("ES KRIM POLAR", (120, 200, 236), (30, 60, 140), "KIOS", "TIGA SAUDARA", "ice"),
        ("BERAS SUBAK", (60, 120, 50), (250, 240, 190), "AGEN", "WAYAN", "leaf"),
        ("KECAP CAP IKAN", (30, 24, 24), (250, 200, 80), "DEPOT", "MAK YAH", "fish"),
        ("DETERJEN WANGI", (150, 60, 180), WHITE, "LAUNDRY", "KILAT", "flower"),
        ("KOPI SACHET 88", (140, 30, 30), (255, 226, 160), "ANGKRINGAN", "MAS JOKO", "cup"),
        ("MINYAK KELAPA", (250, 214, 90), (90, 60, 20), "TOKO", "SUMBER REJEKI", "coconut"),
        ("CAT WARNA WARNI", (30, 70, 150), WHITE, "BANGUNAN", "JAYA ABADI", "drop"),
        ("BAN ANGIN", (36, 36, 40), (250, 210, 40), "BENGKEL", "GEDE", "sun"),
        ("PAKET DATA", (220, 30, 60), WHITE, "PONSEL", "MANIA", "note"),
        ("ROTI PAGI", (246, 224, 180), (130, 70, 30), "BAKERY", "SARI RASA", "cup"),
        ("OBAT HERBAL", (34, 110, 70), (232, 246, 200), "APOTEK", "WARAS", "leaf"),
        ("BAKSO URAT", (190, 40, 36), (255, 236, 190), "KEDAI", "PAK MIN", "bowl"),
        ("SANDAL JEPIT", (40, 160, 150), (255, 246, 210), "OLEH OLEH", "KRISTA", "shirt"),
        ("FOTO KILAT", (250, 190, 40), (30, 30, 40), "STUDIO", "KADEK", "camera"),
    ]
    made = []
    for title, back, ink, kind, shop, thing in rows:
        it = Sheet(512, 256, back)
        dark = tuple(int(c * 0.8) for c in back)
        it.shape([(0.7, 0), (1, 0), (1, 0.68), (0.6, 0.68)], dark)
        icon(it, thing, 0.83, 0.34, 0.2, ink, dark)
        it.write(0.35, 0.34, title, "heavy", 0.1, ink, most=0.6)
        strip = [(250, 226, 60), (245, 245, 240), (30, 40, 90)][len(made) % 3]
        letters = [(190, 26, 30), (24, 90, 60), (255, 226, 90)][len(made) % 3]
        it.box(0, 0.68, 1, 1, strip)
        it.write(0.22, 0.84, kind, "heavy", 0.05, letters, most=0.36)
        it.write(0.68, 0.84, shop, "anton", 0.11, letters, most=0.56)
        made.append(it.done())
    return made


def more_columns():
    """Four more pylons, with two faces each."""
    looks = [
        ("SAGE", "HOME & LIVING", ("CERAMICS", "LINEN", "RATTAN"), "leaf", (118, 128, 90), (248, 240, 220), (226, 190, 120)),
        ("OMBAK", "SURF CLUB", ("SURF", "SKATE", "COFFEE"), "board", (22, 96, 150), WHITE, (250, 200, 60)),
        ("BESI", "GYM", ("LIFT", "YOGA", "SAUNA"), "sun", (30, 30, 34), WHITE, (236, 60, 50)),
        ("MANIS", "GELATO", ("GELATO", "WAFFLES", "SHAKES"), "ice", (246, 190, 206), (120, 30, 70), WHITE),
    ]
    made = []
    dice = random.Random(21)
    for name, line, words, thing, back, ink, light in looks:
        it = Sheet(256, 1024, back)
        it.box(0, 0, 1, 0.16, ink)
        it.write(0.5, 0.08, name, "anton", 0.26, back)
        icon(it, thing, 0.5, 0.29, 0.6, light, back)
        for index, word in enumerate(words):
            it.write(0.5, 0.45 + index * 0.055, word, "heavy", 0.14, ink)
        it.code(0.5, 0.71, 0.56, dice)
        it.box(0, 0.86, 1, 1, light)
        it.write(0.5, 0.93, "OPEN DAILY", "heavy", 0.12, back)
        made.append(it.done())
        it = Sheet(256, 1024, back)
        for index, letter in enumerate(name):
            it.write(0.5, 0.09 + index * 0.62 / max(len(name) - 1, 1) * 0.92, letter, "anton", 0.42, ink)
        it.write(0.5, 0.80, line, "heavy", 0.1, light)
        it.box(0.1, 0.87, 0.9, 0.94, light, 0.03)
        it.write(0.5, 0.905, "50 M AHEAD", "heavy", 0.1, back)
        made.append(it.done())
    return made


def boards():
    """Sixty-four signs for above a shop: twenty for food, twenty-two for goods,
    and as many for services. Four times as wide as high."""
    food = ["AYAM GEPREK PAK JOS:bowl", "SOTO AYAM BU SRI:bowl", "MARTABAK TELOR:sun", "NASI GORENG GILA:bowl", "IKAN BAKAR SEGARA:fish", "RUJAK MACANRAJA:leaf", "LALAPAN MBAK YUNI:leaf", "SIOMAY BANG OJAK:bowl", "DAPUR KETUT:cup", "ROTI BAKAR 88:sun", "JUS BUAH SEGAR:coconut", "KOPI TUBRUK:cup", "GELATO PANTAI:ice", "BURGER LOKAL:burger", "VEGAN KITCHEN:leaf", "SUSHI SAWAH:fish", "TACO TERRACE:sun", "BREAKFAST CLUB:cup", "RAMEN DEWI:bowl", "BBQ RIBS:burger"]
    goods = ["TOKO BAJU LARIS:shirt", "SEPATU KAKI SERIBU:sun", "BUTIK MELATI:flower", "SURF WEAR:board", "TOPI & KACAMATA:sun", "TOKO MAINAN CERIA:sun", "TOKO BUKU ILMU:leaf", "JAM ABADI:sun", "BOUTIQUE LUNA:shirt", "LINEN & LIVING:leaf", "KERAMIK TANAH:drop", "RATTAN HOUSE:leaf", "BATIK NUSANTARA:shirt", "TOKO PANCING:fish", "ALAT MUSIK NADA:note", "TOKO PLASTIK:drop", "AGEN TELUR:sun", "BERAS ORGANIK:leaf", "TOKO BESI KUAT:house", "LISTRIK TERANG:sun", "GROSIR KOSMETIK:flower", "MINUMAN DINGIN:coconut"]
    services = ["TAMBAL BAN 24 JAM:sun", "CUCI MOTOR KINCLONG:drop", "SERVIS AC DINGIN:drop", "REPARASI HP:note", "LES PRIVAT PINTAR:leaf", "TK CERIA:sun", "RUMAH YOGA:flower", "PIJAT URUT:flower", "KLINIK GIGI SENYUM:tooth", "NOTARIS & PPAT:house", "KANTOR HUKUM:house", "STUDIO FOTO KLIK:camera", "PERCETAKAN WARNA:shirt", "EKSPEDISI KILAT:sun", "VILLA RENTAL:house", "PROPERTY OFFICE:house", "VISA AGENT:leaf", "SCUBA SCHOOL:fish", "COOKING CLASS:bowl", "RENTAL MOBIL:sun", "LAUNDRY EXPRESS:drop", "PET CARE:paw"]
    looks = [
        ((24, 60, 120), WHITE, "heavy"), ((250, 206, 50), (150, 24, 24), "anton"), ((34, 34, 38), (244, 200, 110), "serif"), ((236, 236, 228), (30, 96, 70), "heavy"),
        ((170, 34, 40), (255, 240, 210), "anton"), ((40, 130, 120), WHITE, "lobster"), ((112, 72, 44), (250, 230, 190), "serif"), ((240, 120, 50), WHITE, "heavy"),
        ((226, 232, 238), (190, 30, 60), "bebas"), ((60, 90, 50), (240, 240, 210), "lobster"), ((110, 50, 130), WHITE, "bebas"), ((252, 238, 220), (90, 40, 30), "pacifico"),
        ((44, 150, 210), WHITE, "anton"),
    ]
    made = []
    for index, text in enumerate(food + goods + services):
        title, thing = text.split(":")
        back, ink, font = looks[(index * 5 + index // 13) % len(looks)]
        it = Sheet(512, 128, back)
        style = index % 4
        if style == 1:
            it.box(0, 0, 0.2, 1, ink)
            icon(it, thing, 0.1, 0.5, 0.13, back, ink)
        elif style == 3:
            it.ball(0.1, 0.5, 0.095, ink)
            icon(it, thing, 0.1, 0.5, 0.12, back, ink)
            it.box(0, 0.9, 1, 1, ink)
        else:
            icon(it, thing, 0.1, 0.5, 0.14, ink, back)
            if style == 2:
                it.pen.rectangle([8, 8, it.w - 8, it.h - 8], outline=ink, width=7)
        it.write(0.59, 0.5, title, font, 0.105 if font in ("pacifico", "lobster") else 0.09, ink, most=0.72)
        made.append(it.done())
    return made
