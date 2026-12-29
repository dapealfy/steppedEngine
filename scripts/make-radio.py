"""Draws the signs of the radio stations, assets/radio/NAME.png, and one for a radio that is off:

    python3 scripts/make-radio.py [name ...]

Each is a flat badge on a ground of its own, with letters large enough to be read while it is as small as a stamp. The
name of a file is the `id` of its station in assets/radio/radio.json.
"""

import math
import sys

from PIL import Image, ImageFilter

from banners.kit import ROOT, WHITE, Ad, grown

OUT = ROOT / "assets" / "radio"
SIDE = 512
SIGNS = {}


def sign(draw):
    SIGNS[draw.__name__] = draw
    return draw


def sheet(back):
    """It is drawn at four times its size."""
    return Ad(2 * SIDE, 2 * SIDE, back)


def curve(start, *parts, steps=40):
    """A line that goes on from `start` through curves, each with two places that pull at it and its end."""
    line, at = [start], start
    for a, b, end in parts:
        for step in range(1, steps + 1):
            t = step / steps
            weights = ((1 - t) ** 3, 3 * t * (1 - t) ** 2, 3 * t * t * (1 - t), t**3)
            line.append(tuple(sum(w * it[k] for w, it in zip(weights, (at, a, b, end))) for k in (0, 1)))
        at = end
    return line


def stroke(ad, line, wide, fill):
    """A line that gets as wide as `wide` says along it, from 0 to 1, with round ends."""
    for index, (x, y) in enumerate(line):
        ad.ball(x, y, 0.5 * wide(index / (len(line) - 1)), fill)


def dense(line, apart=0.25):
    """The same line with places so close to each other."""
    found = [line[0]]
    for a, b in zip(line, line[1:]):
        count = max(1, int(math.dist(a, b) / apart))
        found += [(a[0] + (b[0] - a[0]) * k / count, a[1] + (b[1] - a[1]) * k / count) for k in range(1, count + 1)]
    return found


@sign
def ombak():
    """A wave in front of the evening sun."""
    navy, foam, coral = (13, 45, 74), (252, 243, 222), (244, 104, 74)
    ad = sheet((38, 156, 158))
    ad.ball(53, 37, 29, (255, 206, 104))
    for y, high in ((40, 1.4), (46, 2.0), (52, 2.6)):
        ad.box(20, y, 86, y + high, (38, 156, 158))
    body = curve((0, 60), ((16, 58), (24, 18), (56, 15)), ((74, 14), (86, 25), (86, 40)), ((78, 30), (62, 32), (58, 44)), ((55, 56), (70, 64), (100, 57)))
    ad.shape(body + [(100, 78), (0, 78)], navy)
    # Its lip breaks, and lines go up along its back.
    lip = curve((22, 41), ((30, 24), (42, 16), (56, 15)), ((74, 14), (86, 25), (86, 40)))
    stroke(ad, dense(lip), lambda t: 1.6 + 4.6 * math.sin(math.pi * min(1, 0.15 + 0.85 * t)) ** 0.8, foam)
    for x, y, r in ((86, 41, 3.0), (81, 36.5, 3.4), (74.5, 33.5, 2.8), (89.5, 47, 1.7), (80.5, 44, 1.3)):
        ad.ball(x, y, r, foam)
    for shift, wide in ((0, 1.7), (7, 1.5), (14, 1.3)):
        back = curve((14 + shift, 62), ((26 + shift, 58), (30 + 0.8 * shift, 38), (46 + 0.4 * shift, 26 + 0.5 * shift)))
        stroke(ad, dense(back), lambda t, wide=wide: wide * (1.1 - t), (84, 196, 196))
    ad.shape([(0, 66), (100, 60), (100, 100), (0, 100)], navy)
    ad.text(50, 78, "Ombak", "shrikhand", foam, wide=80, deep=(1.1, 1.5, coral))
    ad.text(82, 93.2, "FM", "archivo", foam, high=7.5)
    ad.box(12, 92.4, 72, 94.0, coral)
    return ad


@sign
def kopi():
    """The first cup of the day, whose steam goes out to everybody."""
    brown, orange, milk = (78, 40, 24), (232, 128, 52), (255, 250, 238)
    ad = sheet((246, 224, 184))
    ad.rays(50, 56, 18, (252, 206, 132), 0.9, twist=0.09)
    ad.box(0, 57, 100, 100, (246, 224, 184))
    mask, pen = ad.layer()
    for r in (13, 21, 29):
        pen.arc(ad.px(50 - r, 34 - r, 50 + r, 34 + r), 218, 322, fill=255, width=int(4.0 * ad.unit))
    ad.lay(orange, mask)
    # The cup, with its handle behind it.
    ad.ball(72, 43.5, 9.0, None, brown, 4.4)
    cup = [(27, 34), (73, 34)] + curve((73, 34), ((73, 52), (66, 60), (58, 60)))[1:] + [(42, 60)] + curve((42, 60), ((34, 60), (27, 52), (27, 34)))[1:]
    ad.shape(cup, brown)
    ad.pen().ellipse(ad.px(27, 30.4, 73, 37.6), fill=milk)
    ad.pen().ellipse(ad.px(30, 31.6, 70, 36.8), fill=(150, 84, 44))
    ad.shape([(33, 41), (36.4, 41), (40, 53), (37.4, 52)], (140, 82, 52))
    ad.box(24, 61.6, 76, 64.6, brown, 1.5)
    ad.text(50, 80.5, "Kopi Pagi", "lobster", brown, wide=86, edge=(246, 224, 184), thick=1.2, deep=(0.7, 1.0, orange))
    ad.text(50, 94.6, "RADIO", "archivo", brown, high=5.4, space=2.4)
    return ad


def frangipani(ad, x, y, size, petals, heart, edge):
    """The flower that grows at every gate, as large as a letter."""
    mask, pen = ad.layer()
    whole = Image.new("L", mask.size, 0)
    for index in range(5):
        a = math.tau * index / 5 - math.pi / 2
        way, side = (math.cos(a), math.sin(a)), (-math.sin(a), math.cos(a))
        place = lambda along, across: (x + size * (along * way[0] + across * side[0]), y + size * (along * way[1] + across * side[1]))
        petal = curve(place(0.02, 0.0), (place(0.30, -0.42), place(0.86, -0.44), place(1.0, -0.02)), (place(0.94, 0.26), place(0.42, 0.34), place(0.02, 0.0)))
        mask, pen = ad.layer()
        pen.polygon([tuple(ad.px(*it)) for it in petal], fill=255)
        whole.paste(255, (0, 0), mask)
        ad.lay(petals if index % 2 else tuple(int(0.97 * it) for it in petals), mask)
        ad.line([place(0.12, 0.0), place(0.62, -0.10)], heart, 0.10 * size)
    rim = grown(whole, 0.11 * size * ad.unit)
    pad = (rim.width - whole.width) // 2
    rim = rim.crop((pad, pad, pad + whole.width, pad + whole.height))
    flower = ad.image.copy()
    return rim, whole, flower


@sign
def nirwana():
    """The number on which everybody finds it, with a frangipani for its nought."""
    ink, pink, lemon, sky = (48, 16, 76), (240, 62, 128), (255, 214, 64), (70, 200, 220)
    ad = sheet(pink)
    ad.rays(50, 58, 14, (250, 92, 148), 1.0, twist=0.1)
    # Three stripes run through behind the number.
    for y, colour in ((47, lemon), (56, (255, 146, 60)), (65, sky)):
        ad.shape([(0, y + 6), (100, y - 6), (100, y + 3), (0, y + 15)], colour)
    ad.text(50, 20, "NIRWANA", "bungee", WHITE, wide=88, edge=ink, thick=1.9, deep=(1.0, 1.7, ink))
    for x in (20.0, 78.5):
        ad.text(x, 60, "1", "bungee", WHITE, high=56, edge=ink, thick=2.4, deep=(1.5, 2.4, ink))
    before = ad.image.copy()
    rim, whole, flower = frangipani(ad, 50, 62, 26, (255, 252, 244), lemon, ink)
    ad.image = before
    for step in range(int(2.4 * ad.unit), -1, -2):
        moved = Image.new("L", rim.size, 0)
        moved.paste(rim, (int(step * 0.62), step))
        ad.lay(ink, moved)
    ad.lay(flower, whole)
    ad.ball(50, 62, 3.6, (255, 170, 40))
    ad.text(50, 93.4, "THE ISLAND'S HITS", "archivo", WHITE, high=5.0, space=0.5)
    return ad


@sign
def tokek():
    """The gecko that calls at night, on a disc in neon light."""
    night, green, pink = (20, 13, 36), (120, 250, 120), (255, 72, 170)
    ad = sheet(night)
    ad.glow(50, 40, 56, (86, 26, 110), 0.85)

    def lit(colour, draw, strength=0.75):
        """Something that shines."""
        mask, pen = ad.layer()
        draw(mask, pen)
        for blur, share in ((4.2, 0.6), (1.7, 0.8)):
            ad.lay(colour, mask.filter(ImageFilter.GaussianBlur(blur * ad.unit)), share * strength)
        ad.lay(colour, mask)

    def ring(_, pen):
        for r, wide in ((31.5, 1.5), (27.6, 0.7)):
            pen.ellipse(ad.px(50 - r, 36 - r, 50 + r, 36 + r), outline=255, width=int(wide * ad.unit))

    lit(pink, ring)
    spine = dense(curve((63, 13), ((56, 20), (44, 22), (43, 33)), ((42, 44), (60, 44), (58, 55)), ((56, 64), (40, 66), (35, 58)), ((32, 52), (38, 48), (41, 52))))

    def thick(t):
        head = 9.6 * math.exp(-(((t - 0.045) / 0.050) ** 2))
        neck = 5.4 * min(1.0, t / 0.05)
        body = 6.2 * math.exp(-(((t - 0.29) / 0.15) ** 2))
        return max(head, neck * (1 - t) ** 0.55 + body, 1.1)

    def gecko(_, pen):
        def ball(x, y, r):
            pen.ellipse(ad.px(x - r, y - r, x + r, y + r), fill=255)

        for index, (x, y) in enumerate(spine):
            ball(x, y, 0.5 * thick(index / (len(spine) - 1)))
        # Each leg has a knee, and five toes with round tips.
        for hip, knee, foot, way in (((47, 23), (37, 17), (31, 23), 150), ((50, 24), (59, 30), (67, 27), -15), ((47, 42), (36, 42), (30, 48.5), 135), ((56, 44), (66, 42), (72, 48), 45)):
            for x, y in dense(curve(hip, (knee, knee, foot))):
                ball(x, y, 1.75)
            for toe in range(5):
                a = math.radians(way + 38 * (toe - 2))
                tip = (foot[0] + 5.0 * math.cos(a), foot[1] + 5.0 * math.sin(a))
                for x, y in dense([foot, tip]):
                    ball(x, y, 0.62)
                ball(*tip, 1.25)

    lit(green, gecko, 0.6)
    # Its eyes, and spots along its back.
    for x, y in ((58.6, 13.6), (64.0, 17.8)):
        ad.ball(x, y, 1.75, night)
        ad.ball(x + 0.3, y - 0.3, 0.6, pink)
    for index in range(int(0.15 * len(spine)), int(0.60 * len(spine)), 13):
        x, y = spine[index]
        ad.ball(x, y, 0.95, (16, 92, 60))
    ad.text(50, 76.5, "TOKEK", "righteous", (232, 255, 226), wide=82, glow=(green, 1.3), edge=(38, 150, 74), thick=0.5)
    ad.text(50, 91.5, "MALAM", "righteous", (255, 214, 236), high=8.6, space=3.4, glow=(pink, 1.1))
    return ad


@sign
def santai():
    """Two who talk, and a coconut to go with it."""
    ink, cream, mango, leaf = (28, 44, 40), (255, 246, 224), (255, 178, 58), (46, 150, 104)
    ad = sheet(leaf)
    ad.rays(50, 40, 16, (56, 164, 116), 1.0, twist=0.05)

    def bubble(x, y, wide, high, tail, fill):
        for grow, colour in ((1.8, ink), (0.0, fill)):
            ad.box(x - wide / 2 - grow, y - high / 2 - grow, x + wide / 2 + grow, y + high / 2 + grow, colour, 9)
            ad.shape([(tail[0] - 6 - grow, y + high / 2 - 2), (tail[0] + 6 + grow, y + high / 2 - 2), (tail[1], tail[2] + 1.6 * grow)], colour)

    bubble(60, 23, 56, 24, (76, 88, 45), mango)
    bubble(37, 41, 54, 26, (22, 11, 64), cream)
    # The one laughs, the other thinks about it.
    ad.text(61, 19.5, "HA HA", "archivo", ink, high=8.0)
    for x in (24, 37, 50):
        ad.ball(x, 41, 3.6, ink)
    ad.text(50, 74, "Santai", "shrikhand", cream, wide=82, edge=ink, thick=1.7, deep=(1.0, 1.6, ink))
    ad.text(50, 93, "TALK RADIO FM", "archivo", mango, high=5.6, space=0.8)
    return ad


@sign
def off():
    """A loudspeaker with a line through it."""
    pale, back = (214, 214, 220), (44, 44, 52)
    ad = sheet(back)
    ad.shape([(22, 40), (35, 40), (52, 25), (52, 75), (35, 60), (22, 60)], pale)
    mask, pen = ad.layer()
    for r in (12, 22):
        pen.arc(ad.px(54 - r, 50 - r, 54 + r, 50 + r), -48, 48, fill=255, width=int(4.0 * ad.unit))
    ad.lay(pale, mask)
    for wide, colour in ((11, back), (4.6, pale)):
        stroke(ad, dense([(22, 22), (78, 78)]), lambda _, wide=wide: wide, colour)
    return ad


def main(names):
    OUT.mkdir(parents=True, exist_ok=True)
    for name in names or SIGNS:
        picture = SIGNS[name]().done().resize((SIDE, SIDE), Image.LANCZOS)
        picture.save(OUT / f"{name}.png", optimize=True)
        print(name, (OUT / f"{name}.png").stat().st_size // 1024, "kB")


if __name__ == "__main__":
    main(sys.argv[1:])
