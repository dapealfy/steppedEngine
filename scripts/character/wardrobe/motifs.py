"""Pictures that are printed on his clothes: drawn here out of nothing but shapes, numbers and free typefaces. Each is
an array of rows with how much light its colours give back, times how much of the cloth they cover, and that share.
"""

import os

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from cloth import ROOT, TAU, clouds, colour, linear, noise, ramp, sampled, shown

FONTS = os.path.join(ROOT, "assets", "downloads", "fonts")
# Everything is drawn so many times larger, which leaves smooth edges.
FINE = 3


def held(image):
    """A picture as the painter wants it."""
    pixels = np.asarray(image.convert("RGBA"), "f4") / 255
    share = pixels[..., 3:]
    return np.concatenate([linear(pixels[..., :3]) * share, share], 2)


class Sheet:
    """Something to draw on, whose places count from its middle, with up being up, in units of half its height."""

    def __init__(self, wide=1.0, high=600):
        self.high, self.long = high * FINE, int(high * wide) * FINE
        self.image = Image.new("RGBA", (self.long, self.high), (0, 0, 0, 0))
        self.draw = ImageDraw.Draw(self.image)

    def at(self, points):
        return [(self.long / 2 + x * self.high / 2, self.high / 2 - y * self.high / 2) for x, y in points]

    def shape(self, points, fill):
        self.draw.polygon(self.at(points), fill=fill)

    def line(self, points, fill, wide):
        wide = int(wide * self.high / 2)
        places = self.at(points)
        self.draw.line(places, fill=fill, width=max(wide, 1), joint="curve")
        for x, y in (places[0], places[-1]):
            self.draw.ellipse([x - wide / 2, y - wide / 2, x + wide / 2, y + wide / 2], fill=fill)

    def disc(self, x, y, far, fill=None, edge=None, wide=0.0, flat=1.0):
        (left, top), (right, low) = self.at([(x - far, y + far * flat), (x + far, y - far * flat)])
        self.draw.ellipse([left, top, right, low], fill=fill, outline=edge, width=int(wide * self.high / 2))

    def box(self, low, high, fill=None, edge=None, wide=0.0, soft=0.0):
        (left, top), (right, bottom) = self.at([(low[0], high[1]), (high[0], low[1])])
        self.draw.rounded_rectangle([left, top, right, bottom], soft * self.high / 2, fill, edge, int(wide * self.high / 2))

    def clear(self, points):
        """Cuts a hole."""
        self.draw.polygon(self.at(points), fill=(0, 0, 0, 0))

    def words(self, text, font, x, y, high, fill, turn=0.0, stretch=1.0, apart=0.0):
        """Words whose capitals are so high, around a place."""
        letters = written(text, font, int(high * self.high / 2), apart)
        if stretch != 1:
            letters = letters.resize((int(letters.width * stretch), letters.height), Image.LANCZOS)
        if turn:
            letters = letters.rotate(turn, Image.BICUBIC, expand=True)
        (px, py), = self.at([(x, y)])
        ink = Image.new("RGBA", letters.size, fill)
        self.image.paste(ink, (int(px - letters.width / 2), int(py - letters.height / 2)), letters)

    def done(self):
        return held(self.image.resize((self.long // FINE, self.high // FINE), Image.LANCZOS))


def written(text, font, high, apart=0.0):
    """Letters as how much they cover, cut to their size. `high` is that of a capital, and `apart` widens the gaps by
    a share of it."""
    probe = ImageFont.truetype(os.path.join(FONTS, font + ".ttf"), 400)
    _, top, _, low = probe.getbbox("H")
    face = ImageFont.truetype(os.path.join(FONTS, font + ".ttf"), max(int(400 * high / (low - top)), 4))
    if apart:
        places, x = [], 0.0
        for letter in text:
            places.append(x)
            x += face.getlength(letter) + apart * high
    else:
        places, x = [0], face.getlength(text)
    image = Image.new("L", (int(x) + 4 * high, 5 * high), 0)
    draw = ImageDraw.Draw(image)
    for letter, at in zip(text if apart else [text], places):
        draw.text((2 * high + at, 2 * high), letter, 255, font=face)
    return image.crop(image.getbbox())


def ring(count, far, start=0.0):
    turn = start + TAU * np.arange(count) / count
    return np.stack([np.sin(turn), np.cos(turn)], 1) * far


# --- Signs and things -------------------------------------------------------------------------------------------------


def words(text, font, fill, apart=0.0, slant=0.0, high=220):
    """One line of letters."""
    letters = written(text, font, high * 2, apart)
    if slant:
        more = int(abs(slant) * letters.height)
        wide = Image.new("L", (letters.width + more, letters.height), 0)
        wide.paste(letters, (0, 0))
        letters = wide.transform(wide.size, Image.AFFINE, (1, slant, -slant * letters.height, 0, 1, 0), Image.BICUBIC)
    image = Image.new("RGBA", letters.size, fill)
    image.putalpha(letters)
    return held(image.resize((letters.width // 2, letters.height // 2), Image.LANCZOS))


def stopwatch(ink, hand, face=None, words_on=None):
    it = Sheet(0.86)
    it.box((-0.10, 0.74), (0.10, 0.97), ink, soft=0.03)
    it.box((-0.045, 0.62), (0.045, 0.78), ink)
    it.line([(0.52, 0.52), (0.64, 0.65)], ink, 0.12)
    it.disc(0, -0.16, 0.80, ink)
    it.disc(0, -0.16, 0.68, face or (0, 0, 0, 0))
    for tick, (x, y) in enumerate(ring(60, 1.0)):
        long = 0.13 if tick % 5 == 0 else 0.06
        it.line([(x * 0.63, y * 0.63 - 0.16), (x * (0.63 - long), y * (0.63 - long) - 0.16)], ink, 0.026 if tick % 5 == 0 else 0.012)
    if words_on:
        it.words(words_on, "Poppins-Black", 0, -0.44, 0.13, ink)
    x, y = ring(1, 1.0, np.radians(52))[0]
    it.line([(-0.16 * x, -0.16 * y - 0.16), (0.55 * x, 0.55 * y - 0.16)], hand, 0.036)
    it.disc(0, -0.16, 0.065, hand)
    return it.done()


def dial(ink, second, gone=0.0, numbers=True):
    """A clock with sixty seconds, of which the first are of another colour."""
    it = Sheet(1.0, 760)
    for tick, (x, y) in enumerate(ring(60, 1.0)):
        what = second if tick < 60 * gone else ink
        if tick % 5 == 0:
            it.line([(x * 0.76, y * 0.76), (x * 0.93, y * 0.93)], what, 0.045)
            if numbers:
                it.words(str(tick or 60), "Anton-Regular", x * 0.60, y * 0.60, 0.115, what)
        else:
            it.line([(x * 0.85, y * 0.85), (x * 0.93, y * 0.93)], what, 0.020)
    return it.done()


SEGMENTS = {"0": "abcdef", "1": "bc", "2": "abged", "3": "abgcd", "4": "fgbc", "5": "afgcd", "6": "afgedc", "7": "abc", "8": "abcdefg", "9": "abfgcd"}


def digits(text, ink, dim=None, slant=0.10):
    """Numbers like those of a stopwatch."""
    wide = sum(0.46 if it == ":" else 1.12 for it in text) + 0.30
    it = Sheet(0.5 * wide, 420)
    x = -0.5 * wide + 0.15
    lean = lambda px, py: (px + slant * py, py)
    for one in text:
        if one == ":":
            for y in (0.34, -0.34):
                it.shape([lean(x + 0.23 + dx, y + dy) for dx, dy in ((-0.09, -0.09), (0.09, -0.09), (0.09, 0.09), (-0.09, 0.09))], ink)
            x += 0.46
            continue
        w, h, t, g = 0.44, 0.82, 0.10, 0.025
        bars = {
            "a": [(-w + g, h), (w - g, h), (w - 2 * t, h - 2 * t), (-w + 2 * t, h - 2 * t)],
            "d": [(-w + g, -h), (w - g, -h), (w - 2 * t, -h + 2 * t), (-w + 2 * t, -h + 2 * t)],
            "b": [(w, h - g), (w, g), (w - t, g + t * 0.4), (w - 2 * t, 2 * t), (w - 2 * t, h - 2 * t - g)],
            "c": [(w, -h + g), (w, -g), (w - t, -g - t * 0.4), (w - 2 * t, -2 * t), (w - 2 * t, -h + 2 * t + g)],
            "g": [(-w + 2 * t, t * 0.9), (w - 2 * t, t * 0.9), (w - t, 0), (w - 2 * t, -t * 0.9), (-w + 2 * t, -t * 0.9), (-w + t, 0)],
        }
        bars["f"], bars["e"] = [(-px, py) for px, py in bars["b"]], [(-px, py) for px, py in bars["c"]]
        for name, points in bars.items():
            what = ink if name in SEGMENTS[one] else dim
            if what:
                it.shape([lean(x + 0.56 + px, py) for px, py in points], what)
        x += 1.12
    return it.done()


BOLT = [(0.16, 1.0), (-0.46, -0.08), (-0.06, -0.08), (-0.20, -1.0), (0.46, 0.20), (0.06, 0.20), (0.36, 1.0)]


def bolt(ink, edge=None, wide=0.09, second=None):
    it = Sheet(0.72, 760)
    small = [(0.92 * x, 0.92 * y) for x, y in BOLT]
    if second:
        it.shape([(x + 0.10, y - 0.05) for x, y in small], second)
    if edge:
        it.line(small + small[:2], edge, 2 * wide)
    it.shape(small, ink)
    return it.done()


def gauge(ink, red, share=0.82, words_on="RPM", face=None):
    """The needle of an engine, high up in the red."""
    it = Sheet(1.25, 640)
    turn = lambda part: np.radians(-120 + 240 * part)
    at = lambda part, far: (far * np.sin(turn(part)) * 1.0, far * np.cos(turn(part)) - 0.12)
    if face:
        it.disc(0, -0.12, 1.02, face)
    for low, high, what in ((0, 0.72, ink), (0.735, 1.0, red)):
        it.line([at(part, 0.95) for part in np.linspace(low, high, 60)], what, 0.055)
    for tick in range(41):
        part = tick / 40
        long, wide = (0.20, 0.045) if tick % 5 == 0 else (0.09, 0.018)
        it.line([at(part, 0.88), at(part, 0.88 - long)], red if part > 0.72 else ink, wide)
        if tick % 5 == 0:
            it.words(str(tick // 5), "Anton-Regular", *at(part, 0.54), 0.12, red if part > 0.72 else ink)
    tip, one, two = at(share, 0.80), at(share + 0.36, 0.055), at(share - 0.36, 0.055)
    it.shape([tip, one, two], red)
    it.disc(0, -0.12, 0.11, ink)
    if words_on:
        it.words(words_on, "BlackOpsOne-Regular", 0, -0.66, 0.13, ink)
    return it.done()


def spanner(it, turn, fill, far=0.92):
    c, s = np.cos(turn), np.sin(turn)
    go = lambda points: [(x * c - y * s, x * s + y * c) for x, y in points]
    it.shape(go([(-0.085, -0.6), (0.085, -0.6), (0.085, 0.6), (-0.085, 0.6)]), fill)
    for end in (1, -1):
        x, y = go([(0, 0.70 * end)])[0]
        it.disc(x, y, 0.215, fill)
        if end > 0:
            it.clear(go([(-0.09, 0.70), (0.09, 0.70), (0.09, 1.05), (-0.09, 1.05)]))
        else:
            it.clear([(x + 0.10 * np.cos(k), y + 0.10 * np.sin(k)) for k in np.linspace(0, TAU, 7)[:-1] + turn])


def spanners(ink, words_low=None, words_high=None):
    it = Sheet(1.15, 640)
    spanner(it, 0.78, ink)
    spanner(it, -0.78, ink)
    if words_high:
        it.words(words_high, "BlackOpsOne-Regular", 0, 0.86, 0.17, ink)
    if words_low:
        it.words(words_low, "BlackOpsOne-Regular", 0, -0.86, 0.13, ink)
    return it.done()


def compass(ink, second):
    it = Sheet(1.0, 760)
    it.disc(0, 0, 0.74, None, ink, 0.022)
    it.disc(0, 0, 0.66, None, ink, 0.010)
    for tick, (x, y) in enumerate(ring(72, 1.0)):
        it.line([(x * 0.73, y * 0.73), (x * (0.60 if tick % 6 == 0 else 0.68), y * (0.60 if tick % 6 == 0 else 0.68))], ink, 0.008)
    for start, far, near, left, right in ((45, 0.46, 0.13, ink, second), (0, 0.80, 0.16, second, ink)):
        for x, y in ring(4, 1.0, np.radians(start)):
            aside = np.array([y, -x])
            tip, a, b = np.array([x, y]) * far, (np.array([x, y]) - aside) * near * 0.72, (np.array([x, y]) + aside) * near * 0.72
            it.shape([tip, a, (0, 0)], left)
            it.shape([tip, b, (0, 0)], right)
    for letter, (x, y) in zip("NESW", ring(4, 0.90)):
        it.words(letter, "DMSerifDisplay-Regular", x, y, 0.13, ink)
    return it.done()


def ridge(seed, low, high, count=160, wide=1.0, rough=1.0):
    """The line of a mountain range from left to right."""
    x = np.linspace(-1.05 * wide, 1.05 * wide, count)
    shape = np.abs(2 * noise(x * 1.6, 0 * x, seed) - 1) * 0.6 + np.abs(2 * noise(x * 3.7, 0 * x, seed + 1) - 1) * 0.28 + 0.12 * rough * noise(x * 14, 0 * x, seed + 2)
    return x, low + (high - low) * (1 - shape / max(shape.max(), 1e-6))


def summit(sky, sun, hills, words_on=None, ink="#1c1a17"):
    """A round badge with mountains and the sun behind them."""
    it = Sheet(1.0, 760)
    it.disc(0, 0.06, 0.88, sky)
    it.disc(0.24, 0.34, 0.24, sun)
    for index, what in enumerate(hills):
        top = 0.62 - 0.32 * index
        x, y = ridge(31 + 7 * index, top - 0.62, top)
        it.shape([(-1.05, -1)] + list(zip(x, y)) + [(1.05, -1)], what)
    done = it.image
    mask = Image.new("L", done.size, 0)
    (left, top), (right, low) = it.at([(-0.88, 0.94), (0.88, -0.82)])
    ImageDraw.Draw(mask).ellipse([left, top, right, low], fill=255)
    clear = Image.new("RGBA", done.size, (0, 0, 0, 0))
    it.image = Image.composite(done, clear, mask)
    it.draw = ImageDraw.Draw(it.image)
    it.disc(0, 0.06, 0.88, None, ink, 0.035)
    if words_on:
        it.box((-0.80, -0.62), (0.80, -0.30), ink, soft=0.04)
        it.words(words_on, "Staatliches-Regular", 0, -0.46, 0.18, sky, apart=0.12)
    return it.done()


def blueprint(ink):
    """A piston with its rod and its measures, as an engineer draws it."""
    it = Sheet(0.86, 820)
    thin, thick = 0.008, 0.018
    it.box((-0.40, 0.20), (0.40, 0.86), None, ink, thick, 0.03)
    for y in (0.76, 0.68, 0.60):
        it.line([(-0.40, y), (0.40, y)], ink, thick)
        it.line([(-0.40, y - 0.025), (0.40, y - 0.025)], ink, thin)
    it.disc(0, 0.38, 0.12, None, ink, thick)
    it.disc(0, 0.38, 0.17, None, ink, thin)
    it.line([(-0.13, 0.26), (-0.18, -0.36)], ink, thick)
    it.line([(0.13, 0.26), (0.18, -0.36)], ink, thick)
    it.line([(-0.06, 0.18), (-0.09, -0.30)], ink, thin)
    it.line([(0.06, 0.18), (0.09, -0.30)], ink, thin)
    it.disc(0, -0.56, 0.27, None, ink, thick)
    it.disc(0, -0.56, 0.18, None, ink, thick)
    for x in (-0.33, 0.33):
        it.box((x - 0.05, -0.66), (x + 0.05, -0.46), None, ink, thin)
    for y in np.arange(-0.95, 0.99, 0.09):
        it.line([(0, y), (0, y + 0.05)], ink, thin * 0.7)
    for y0, y1, x in ((0.20, 0.86, 0.62), (-0.56, 0.38, -0.62)):
        it.line([(x, y0), (x, y1)], ink, thin)
        for y, d in ((y0, 0.06), (y1, -0.06)):
            it.line([(x - 0.10, y), (x + 0.05, y)], ink, thin)
            it.shape([(x, y), (x - 0.022, y + d), (x + 0.022, y + d)], ink)
    it.words("60.0", "Poppins-Medium", 0.74, 0.53, 0.05, ink, 90)
    it.words("142.5", "Poppins-Medium", -0.74, -0.09, 0.05, ink, 90)
    return it.done()


# --- Plants and animals -----------------------------------------------------------------------------------------------


def frond(it, x, y, turn, long, fill, bend=0.5, leaflets=17, vein=None, wide=0.34):
    """The leaf of a palm: a rib that bends down, with narrow leaflets on both sides."""
    t = np.linspace(0, 1, 40)
    way = turn - bend * t * np.sign(np.cos(turn) + 1e-6)
    px, py = x + np.cumsum(np.cos(way)) * long / 40, y + np.cumsum(np.sin(way)) * long / 40
    for share in np.linspace(0.10, 0.99, leaflets):
        i = min(int(share * 39), 38)
        size = long * wide * np.sin(np.pi * min(share * 0.86 + 0.12, 1)) ** 0.7
        for side in (1, -1):
            a = way[i] + side * (0.95 - 0.45 * share)
            tip = (px[i] + size * np.cos(a), py[i] + size * np.sin(a) - 0.12 * size)
            b = way[i]
            w = 0.040 * long
            it.shape([(px[i] - w * np.cos(b), py[i] - w * np.sin(b)), tip, (px[i] + w * np.cos(b), py[i] + w * np.sin(b))], fill)
    it.line(list(zip(px, py)), vein or fill, 0.018 * long + 0.004)


def palm(it, x, y, high, fill, lean=0.25, leaves=9, seed=0):
    """A coconut palm as one sees it against the sun."""
    t = np.linspace(0, 1, 30)
    px, py = x + lean * high * t**1.8, y + high * t
    w = 0.030 * high * (1.35 - 0.65 * t)
    it.shape(list(zip(px - w, py)) + list(zip((px + w)[::-1], py[::-1])), fill)
    chance = np.random.default_rng(seed)
    for index in range(leaves):
        turn = np.pi * (-0.12 + 1.24 * (index + 0.5) / leaves) + chance.normal(0, 0.06)
        frond(it, px[-1], py[-1], turn, high * chance.uniform(0.46, 0.56), fill, bend=1.25, leaflets=19, wide=0.30)
    for dx, dy in ((-0.03, -0.03), (0.03, -0.035), (0.0, -0.05)):
        it.disc(px[-1] + dx * high, py[-1] + dy * high, 0.028 * high, fill)


def sunset(high, low, dark, stripes=True, trees=2):
    """The sun behind palms, cut into stripes towards the sea."""
    it = Sheet(1.0, 820)
    rows = np.linspace(0, 1, it.high)[:, None]
    top, bottom = np.array(colour(high)), np.array(colour(low))
    fill = (shown(top + (bottom - top) * rows[..., None]) * 255).astype("u1")
    fill = np.broadcast_to(fill, (it.high, it.long, 3))
    mask = Image.new("L", (it.long, it.high), 0)
    draw = ImageDraw.Draw(mask)
    (left, up), (right, down) = it.at([(-0.78, 0.84), (0.78, -0.72)])
    draw.ellipse([left, up, right, down], fill=255)
    if stripes:
        for index, y in enumerate((-0.10, -0.24, -0.38, -0.52, -0.64)):
            (_, a), (_, b) = it.at([(0, y), (0, y - 0.022 - 0.012 * index)])
            draw.rectangle([0, a, it.long, b], fill=0)
    it.image = Image.merge("RGBA", (*Image.fromarray(fill.copy()).split(), mask))
    it.draw = ImageDraw.Draw(it.image)
    if trees:
        palm(it, -0.28, -0.80, 1.16, dark, 0.16, seed=3)
    if trees > 1:
        palm(it, 0.30, -0.80, 0.82, dark, 0.22, seed=8)
    x = np.linspace(-0.92, 0.92, 60)
    it.shape([(-0.92, -0.86)] + list(zip(x, -0.79 + 0.05 * np.cos(x * 2.1) + 0.012 * np.sin(x * 19))) + [(0.92, -0.86)], dark)
    return it.done()


def turtle(ink, second=None, turn=0.35):
    """A sea turtle from above."""
    it = Sheet(1.0, 760)
    c, s = np.cos(turn), np.sin(turn)
    go = lambda points: [(x * c - y * s, x * s + y * c) for x, y in points]
    t = np.linspace(0, 1, 24)
    for side in (1, -1):
        out = np.stack([side * (0.26 + 0.62 * t), 0.34 + 0.20 * np.sin(np.pi * t * 0.9) - 0.42 * t**2], 1)
        back = np.stack([side * (0.88 - 0.60 * t), -0.02 + 0.06 * np.sin(np.pi * t) + 0.12 * t], 1)
        it.shape(go(list(map(tuple, out)) + list(map(tuple, back))), ink)
        it.shape(go([(side * (0.24 + 0.26 * k), -0.42 - 0.34 * k + 0.05 * np.sin(np.pi * k)) for k in t] + [(side * (0.44 - 0.30 * k), -0.80 + 0.22 * k) for k in t]), ink)
    it.shape(go([(0.115 * np.sin(k), 0.70 + 0.17 * np.cos(k)) for k in np.linspace(0, TAU, 40)]), ink)
    it.shape(go([(-0.07, 0.62), (0.07, 0.62), (0.10, 0.42), (-0.10, 0.42)]), ink)
    it.shape(go([(0.05 * k, -0.62) for k in (-1, 1)] + [(0, -0.82)]), ink)
    shell = [(0.42 * np.sin(k) * (1 - 0.10 * np.cos(k)) * (1.03 - 0.12 * (np.cos(k) < 0)), 0.56 * np.cos(k) - 0.06) for k in np.linspace(0, TAU, 60)]
    it.shape(go(shell), ink)
    gap = second or (0, 0, 0, 0)
    small = [(x * 0.90, (y + 0.06) * 0.91 - 0.06) for x, y in shell]
    it.shape(go(small), gap)
    plate = lambda cx, cy, wx, wy: go([(cx + wx * np.sin(k), cy + wy * np.cos(k)) for k in TAU * np.arange(6) / 6])
    for cy in (0.24, -0.04, -0.32):
        it.shape(plate(0, cy, 0.135, 0.128), ink)
    for side in (1, -1):
        for cy, wx in ((0.13, 0.105), (-0.16, 0.110)):
            it.shape(plate(side * 0.225, cy, wx, 0.125), ink)
        it.shape(plate(side * 0.16, 0.36, 0.06, 0.06), ink)
        it.shape(plate(side * 0.17, -0.42, 0.07, 0.065), ink)
    return it.done()


def leaf_monstera(it, x, y, size, turn, fill, vein):
    """A large leaf with slits between its veins."""
    k = np.linspace(-np.pi, np.pi, 260)
    far = (0.72 + 0.28 * np.cos(k)) ** 0.55 * (1 + 0.10 * np.cos(2 * k))
    cuts = np.clip(np.cos(k * 5.5) * 6 - 4.9, 0, 1) * (np.abs(k) > 0.35) * (np.abs(k) < 2.7)
    far = far * (1 - 0.46 * cuts)
    notch = np.abs(np.abs(k) - np.pi) < 0.25
    far = np.where(notch, far * 0.35, far)
    a = k + turn
    it.shape([(x + size * f * np.cos(q), y + size * f * np.sin(q)) for f, q in zip(far, a)], fill)
    tip = (x + size * 0.96 * np.cos(turn), y + size * 0.96 * np.sin(turn))
    base = (x - size * 0.22 * np.cos(turn), y - size * 0.22 * np.sin(turn))
    it.line([base, tip], vein, 0.022 * size)
    for q in (0.55, 1.1, 1.7, 2.25):
        for side in (1, -1):
            b = turn + side * q
            it.line([(x + size * 0.10 * np.cos(turn) * (1.6 - q), y + size * 0.10 * np.sin(turn) * (1.6 - q)), (x + size * 0.70 * np.cos(b), y + size * 0.70 * np.sin(b))], vein, 0.012 * size)


def blossom(size, kind, petal, heart, tip=None):
    """A flower seen from ahead, as rows of colour and of how much they cover."""
    y, x = np.mgrid[1 : -1 : size * 1j, -1 : 1 : size * 1j].astype("f4")
    far, turn = np.hypot(x, y), np.arctan2(x, y)
    phase = (turn * 5 / TAU) % 1
    inside = np.abs(phase - 0.5) * 2
    if kind == "hibiscus":
        edge = 0.93 * (1 - 0.34 * inside**3.2) + 0.022 * np.sin(turn * 37 + 2 * np.sin(turn * 11))
    else:
        # A frangipani, whose petals turn like a wheel.
        inside = np.abs(((turn + 0.45 * far) * 5 / TAU) % 1 - 0.5) * 2
        edge = 0.90 * (1 - 0.62 * inside**2.6)
    share = np.clip((edge - far) * size / 5, 0, 1)
    light = mix_of(colour(heart), colour(petal), ramp(far, 0.10 if kind == "hibiscus" else 0.05, 0.46 if kind == "hibiscus" else 0.55))
    if tip is not None:
        light = mix_of(light, colour(tip), 0.75 * ramp(far / np.maximum(edge, 0.1), 0.72, 1.0))
    # Folds that run outwards, and the shadow of each petal on the next one.
    folds = 0.90 + 0.10 * np.cos(turn * 45 + 3 * np.sin(5 * turn)) * ramp(far, 0.2, 0.7)
    shadow = 1 - 0.42 * ramp(inside, 0.72, 1.0) * ramp(far, 0.05, 0.4)
    light = light * (folds * shadow)[..., None]
    if kind == "hibiscus":
        # Its stamen stands out to one side.
        along, off = x * 0.55 + y * 0.83, x * 0.83 - y * 0.55
        wide = 0.030 + 0.030 * ramp(along, 0.42, 0.62) * (0.6 + 0.4 * np.sin(along * 90) * np.sin(off * 90))
        stem = np.clip((wide - np.abs(off)) * size / 5, 0, 1) * (along > 0) * (along < 0.72)
        light = mix_of(light, colour("#f3c33c"), stem)
    return np.concatenate([light * share[..., None], share[..., None]], 2).astype("f4")


def mix_of(a, b, share):
    share = np.asarray(share, "f4")[..., None]
    return a * (1 - share) + b * share


def over(ground, picture, x, y, size, turn=0.0):
    """Puts a small picture onto a tile, whose edges belong to each other. Its place is that of its middle, and its
    size is in pixels."""
    high, long = ground.shape[:2]
    reach = int(0.75 * size)
    j, i = np.mgrid[-reach : reach + 1, -reach : reach + 1]
    c, s = np.cos(turn), np.sin(turn)
    p, q = (i * c - j * s) / size + 0.5, (i * s + j * c) / size + 0.5
    inside = (p > 0) & (p < 1) & (q > 0) & (q < 1)
    got = sampled(picture, p[inside] * picture.shape[1] - 0.5, q[inside] * picture.shape[0] - 0.5)
    rows, columns = (int(y) + j[inside]) % high, (int(x) + i[inside]) % long
    ground[rows, columns] = ground[rows, columns] * (1 - got[:, 3:]) + got


def scattered(count, seed, near):
    """Places on a tile that keep away from each other, also across its edges."""
    chance, places = np.random.default_rng(seed), []
    for _ in range(40 * count):
        it = chance.random(2)
        if all(np.hypot(*(np.abs(np.abs(it - other) - (np.abs(it - other) > 0.5)))) > near for other in places):
            places.append(it)
        if len(places) == count:
            break
    return places


def flowers(ground, blossoms, leaves=(), count=9, size=250, side=1024, seed=1, near=0.27, more=0.62):
    """A tile of flowers over leaves. `leaves` are (shape, colour, vein)."""
    tile = np.ones((side, side, 4), "f4")
    tile[..., :3] = colour(ground)
    chance = np.random.default_rng(seed)
    places = scattered(count, seed, near)
    drawn = []
    for shape, fill, vein in leaves:
        it = Sheet(1.0, 420)
        if shape == "monstera":
            leaf_monstera(it, 0.0, 0.0, 0.92, np.pi / 2, fill, vein)
        else:
            frond(it, 0.0, -0.95, np.pi / 2, 1.9, fill, 0.12, 21, vein, 0.36)
        drawn.append(it.done())
    if drawn:
        for index, (x, y) in enumerate(places):
            for _ in range(3):
                turn = chance.uniform(0, TAU)
                over(tile, drawn[chance.integers(len(drawn))], x * side + 0.52 * size * np.sin(turn), y * side - 0.52 * size * np.cos(turn), size * chance.uniform(0.95, 1.25), turn)
    if blossoms:
        made = [blossom(320, *it) for it in blossoms]
        for index, (x, y) in enumerate(places):
            over(tile, made[index % len(made)], x * side, y * side, size * chance.uniform(0.85, 1.12), chance.uniform(0, TAU))
        for index, (x, y) in enumerate(scattered(3 * count, seed + 5, 0.13)):
            if min(np.hypot(*(np.abs(np.abs(np.array([x, y]) - it) - (np.abs(np.array([x, y]) - it) > 0.5)))) for it in places) > 0.62 * near:
                over(tile, made[(index + 1) % len(made)], x * side, y * side, size * more * chance.uniform(0.6, 0.9), chance.uniform(0, TAU))
    return tile


# --- Cloth that is patterned all over ---------------------------------------------------------------------------------


def kawung(ground, petal, line_, dot, side=512):
    """Batik: rings of four petals, like palm fruit cut open."""
    it = Sheet(1.0, side)
    for cx in (-1, 0, 1):
        for cy in (-1, 0, 1):
            for turn in np.radians([45, 135, 225, 315]):
                c, s = np.cos(turn), np.sin(turn)
                for grow, what in ((1.0, line_), (0.84, petal)):
                    points = [(0.355 + 0.285 * grow * np.cos(k), 0.165 * grow * np.sin(k)) for k in np.linspace(0, TAU, 40)]
                    it.shape([(cx + x * c - y * s, cy + x * s + y * c) for x, y in points], what)
                it.line([(cx + 0.20 * c, cy + 0.20 * s), (cx + 0.50 * c, cy + 0.50 * s)], line_, 0.022)
            it.disc(cx, cy, 0.045, dot)
    for cx, cy in ((-0.5, 0), (0.5, 0), (0, 0.5), (0, -0.5)):
        it.disc(cx, cy, 0.028, dot)
    done = it.done()
    under = np.ones_like(done)
    under[..., :3] = colour(ground)
    return under * (1 - done[..., 3:]) + done


def parang(u, v, wide=0.055):
    """Batik: knives in slanting rows. Returns how much each pixel belongs to the knives and to their lines."""
    a, b = (u + v) / np.sqrt(2), (v - u) / np.sqrt(2)
    row, across = np.floor(a / wide), (a / wide) % 1
    along = (b / (wide * 0.62) + 0.5 * row) % 1
    curve = 0.5 + 0.30 * np.sin(TAU * (across * 0.75 + 0.1))
    far = np.abs(along - curve)
    knife = ramp(0.30 - far, 0, 0.05) * ramp(across, 0.10, 0.16) * ramp(1 - across, 0.10, 0.16)
    lines = np.maximum(ramp(0.05 - np.abs(far - 0.30), 0, 0.03), ramp(0.03 - np.abs(across - 0.05), 0, 0.015))
    return knife, lines


def scales(ground, line_, side=512, rings=4):
    """Waves as fans that overlap."""
    it = Sheet(1.0, side)
    it.box((-1.2, -1.2), (1.2, 1.2), ground)
    for row in range(6, -4, -1):
        y = 0.25 * row - 0.5
        for column in range(-4, 5):
            x = 0.5 * column + (0.25 if row % 2 else 0)
            for index in range(rings):
                r = 0.25 * (1 - index / rings)
                it.disc(x, y, r, ground, line_, 0.014)
    return it.done()


def camouflage(u, v, shades, size=0.075, seed=11):
    """Spots of three colours over a fourth, as light for each pixel."""
    light = np.broadcast_to(colour(shades[0]), (len(u), 3)).astype("f4")
    warp = 0.6 * (clouds(u / size, v / size, seed + 3, 3) - 0.5)
    for index, (what, share) in enumerate(zip(shades[1:], (0.46, 0.40, 0.30))):
        spots = clouds(u / size + warp + 7.3 * index, 1.5 * v / size - warp, seed + 5 * index, 3)
        light = mix_of(light, colour(what), np.clip((spots - np.quantile(spots[:: max(1, len(spots) // 20000)], 1 - share)) * 60 + 0.5, 0, 1))
    return light


def contours(u, v, apart=0.11, size=0.16, seed=21, wide=0.10):
    """The lines of a map of hills: how much of each pixel they cover."""
    high = clouds(u / size, v / size, seed, 3) / apart
    # Lines are as wide on steep slopes as on gentle ones.
    slope = np.maximum(np.hypot(clouds((u + 0.002) / size, v / size, seed, 3) / apart - high, clouds(u / size, (v + 0.002) / size, seed, 3) / apart - high) / 0.002, 2.0)
    away = np.abs((high + 0.5) % 1 - 0.5) / slope
    strong = (np.floor(high + 0.5) % 4) == 0
    return np.clip((np.where(strong, 0.0013, 0.0007) - away) / 0.0007 + 0.5, 0, 1)


def plaid(u, v, ground, bands, repeat=0.12):
    """Woven checks: every band runs both ways, and where two cross both show."""
    ways = []
    for value in (u, v):
        light = np.broadcast_to(colour(ground), (len(u), 3)).astype("f4")
        at = (value / repeat) % 1
        for low, high, what in bands:
            on = np.clip((at - low) * repeat / 0.0008 + 0.5, 0, 1) * np.clip((high - at) * repeat / 0.0008 + 0.5, 0, 1)
            light = mix_of(light, colour(what), on)
        ways.append(light)
    # Twill: threads of both ways next to each other, on a slant.
    twill = 0.5 + 0.16 * np.sin(TAU * (u + v) / 0.0024)
    return mix_of(ways[0], ways[1], twill)


def tie_dye(u, v, shades, middle=(0.0, 1.22), arms=5, turns=2.6, seed=4):
    """Colours that wind around one place, as cloth has that was twisted and dyed."""
    x, y = u - middle[0], v - middle[1]
    far, turn = np.hypot(x, y), np.arctan2(y, x)
    warp = 0.30 * (clouds(u / 0.05, v / 0.05, seed) - 0.5) + 0.10 * (clouds(u / 0.012, v / 0.012, seed + 1, 3) - 0.5)
    phase = (turn / TAU * arms + turns * np.log(far / 0.05 + 1) + 2 * warp) % 1 * len(shades)
    index, share = np.floor(phase).astype(int) % len(shades), phase % 1
    all_ = np.stack([colour(it) for it in shades])
    light = mix_of(all_[index], all_[(index + 1) % len(shades)], ramp(share, 0.55, 1.0))
    # Folds stayed pale.
    pale = ramp(np.abs(((turn / TAU * 24 + 1.2 * np.log(far / 0.05 + 1) + 3 * warp) % 1) - 0.5), 0.36, 0.5)
    return mix_of(light, colour("#f1efe8"), 0.55 * pale)
