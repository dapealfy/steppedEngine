"""What the banners in this folder are made with: lettering, stickers, patterns
and cut-out product photographs, on a canvas measured in hundredths of its
width. It is drawn at twice the size."""

import math
import random
import urllib.request
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageEnhance, ImageFilter, ImageFont, ImageOps

ROOT = Path(__file__).resolve().parent.parent.parent
PHOTOS = ROOT / "assets" / "town" / "photos"
PRODUCTS = ROOT / "assets" / "town" / "products"
# Typefaces under the SIL Open Font License or the Apache License, from
# github.com/google/fonts.
FONTS = ROOT / "assets" / "downloads" / "fonts"
SOURCE = "https://raw.githubusercontent.com/google/fonts/main/"
FACES = {
    "anton": "ofl/anton/Anton-Regular.ttf",
    "bebas": "ofl/bebasneue/BebasNeue-Regular.ttf",
    "pacifico": "ofl/pacifico/Pacifico-Regular.ttf",
    "lobster": "ofl/lobster/Lobster-Regular.ttf",
    "heavy": "ofl/poppins/Poppins-ExtraBold.ttf",
    "black": "ofl/poppins/Poppins-Black.ttf",
    "medium": "ofl/poppins/Poppins-Medium.ttf",
    "serif": "ofl/playfairdisplaysc/PlayfairDisplaySC-Bold.ttf",
    "lucky": "apache/luckiestguy/LuckiestGuy-Regular.ttf",
    "marker": "apache/permanentmarker/PermanentMarker-Regular.ttf",
    "shrikhand": "ofl/shrikhand/Shrikhand-Regular.ttf",
    "righteous": "ofl/righteous/Righteous-Regular.ttf",
    "abril": "ofl/abrilfatface/AbrilFatface-Regular.ttf",
    "bungee": "ofl/bungee/Bungee-Regular.ttf",
    "archivo": "ofl/archivoblack/ArchivoBlack-Regular.ttf",
    "titan": "ofl/titanone/TitanOne-Regular.ttf",
    "didone": "ofl/dmserifdisplay/DMSerifDisplay-Regular.ttf",
    "italic": "ofl/dmserifdisplay/DMSerifDisplay-Italic.ttf",
    "vibes": "ofl/greatvibes/GreatVibes-Regular.ttf",
    "ops": "ofl/blackopsone/BlackOpsOne-Regular.ttf",
    "brush": "ofl/knewave/Knewave-Regular.ttf",
    "lilita": "ofl/lilitaone/LilitaOne-Regular.ttf",
    "bangers": "ofl/bangers/Bangers-Regular.ttf",
    "kaushan": "ofl/kaushanscript/KaushanScript-Regular.ttf",
    "sacramento": "ofl/sacramento/Sacramento-Regular.ttf",
    "hand": "ofl/caveatbrush/CaveatBrush-Regular.ttf",
    "rye": "ofl/rye/Rye-Regular.ttf",
    "stencil": "ofl/staatliches/Staatliches-Regular.ttf",
    "wide": "apache/syncopate/Syncopate-Bold.ttf",
    "slab": "ofl/alfaslabone/AlfaSlabOne-Regular.ttf",
}
WHITE, BLACK, CREAM = (252, 251, 247), (20, 19, 22), (253, 243, 222)


@lru_cache(maxsize=400)
def face(name, size):
    path = FONTS / Path(FACES[name]).name
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        request = urllib.request.Request(SOURCE + FACES[name], headers={"User-Agent": "Terrain Studio"})
        path.write_bytes(urllib.request.urlopen(request).read())
    return ImageFont.truetype(str(path), size)


@lru_cache(maxsize=80)
def shot(name):
    """A product without its background, cut to what is solid of it."""
    image = Image.open(PRODUCTS / f"{name}.webp").convert("RGBA")
    solid = image.getchannel("A").point(lambda a: 255 if a > 150 else 0).filter(ImageFilter.MedianFilter(5))
    return image, solid.getbbox()


@lru_cache(maxsize=40)
def photograph(name):
    return Image.open(PHOTOS / f"{name}.jpg").convert("RGB")


def mixed(a, b, t):
    return tuple(int(x + (y - x) * t) for x, y in zip(a, b))


def darker(colour, by=0.35):
    return mixed(colour, (0, 0, 0), by)


def lighter(colour, by=0.35):
    return mixed(colour, (255, 255, 255), by)


def lettering(words, font, size, space=0):
    """A mask of the words, with room around it."""
    letters = face(font, max(4, int(size)))
    if not space:
        left, top, right, bottom = letters.getbbox(words)
        mask = Image.new("L", (max(1, right - left), max(1, bottom - top)), 0)
        ImageDraw.Draw(mask).text((-left, -top), words, font=letters, fill=255)
        return mask
    wide = sum(letters.getlength(it) + space for it in words) - space
    _, top, _, bottom = letters.getbbox(words)
    mask = Image.new("L", (int(wide) + 8, max(1, bottom - top)), 0)
    pen, x = ImageDraw.Draw(mask), 0.0
    for it in words:
        pen.text((x, -top), it, font=letters, fill=255)
        x += letters.getlength(it) + space
    return mask.crop(mask.getbbox() or (0, 0, 1, 1))


def grown(mask, by):
    """The mask made fatter all around."""
    if by < 1:
        return mask
    pad = int(by) + 2
    wide = ImageOps.expand(mask, pad, 0)
    blurred = wide.filter(ImageFilter.GaussianBlur(by * 0.62))
    return blurred.point(lambda v: max(0, min(255, int((v - 26) * 7))))


class Ad:
    """A banner `wide` x `tall` pixels; places on it are given in hundredths of
    its width, downwards too."""

    def __init__(self, wide, tall, back=WHITE, seed=1):
        self.w, self.h = wide * 2, tall * 2
        self.unit = self.w / 100
        self.tall = 100 * tall / wide
        self.image = Image.new("RGB", (self.w, self.h), back)
        self.dice = random.Random(seed)

    def done(self):
        return self.image.resize((self.w // 2, self.h // 2), Image.LANCZOS)

    def px(self, *units):
        return [it * self.unit for it in units]

    def paste(self, what, x, y, mask=None):
        """`what` is a picture or a colour, around a place in pixels."""
        size = mask.size if mask else what.size
        corner = (int(round(x - size[0] / 2)), int(round(y - size[1] / 2)))
        self.image.paste(what, corner, mask)

    def pen(self):
        return ImageDraw.Draw(self.image)

    def layer(self):
        """A mask as large as the picture, for `lay`."""
        mask = Image.new("L", self.image.size, 0)
        return mask, ImageDraw.Draw(mask)

    def lay(self, colour, mask, strength=1.0):
        if strength < 1:
            mask = mask.point(lambda v: int(v * strength))
        self.image.paste(colour if isinstance(colour, Image.Image) else tuple(colour), (0, 0), mask)

    # Backgrounds

    def fade(self, top, bottom, y0=0, y1=None, turn=False):
        y1 = self.tall if y1 is None else y1
        first, last = int(y0 * self.unit), int(y1 * self.unit)
        long = self.w if turn else last - first
        ramp = np.linspace(0, 1, max(long, 2))[:, None] * (np.array(bottom, float) - np.array(top, float)) + np.array(top, float)
        strip = ramp[None, :, :].repeat(last - first, 0) if turn else ramp[:, None, :].repeat(self.w, 1)
        self.image.paste(Image.fromarray(strip.astype(np.uint8)), (0, first))

    def shade(self, y0, y1, colour=(0, 0, 0), a=0.0, b=0.8):
        """A veil whose strength goes from `a` at y0 to `b` at y1."""
        first, last = sorted((int(y0 * self.unit), int(y1 * self.unit)))
        ramp = np.linspace(a, b, last - first) if y1 > y0 else np.linspace(b, a, last - first)
        mask = Image.fromarray((ramp[:, None].repeat(self.w, 1) * 255).astype(np.uint8))
        self.image.paste(tuple(colour), (0, first), mask)

    def glow(self, x, y, reach, colour, strength=0.9):
        yy, xx = np.mgrid[0 : self.h, 0 : self.w]
        far = np.hypot(xx - x * self.unit, yy - y * self.unit) / (reach * self.unit)
        mask = np.clip(1 - far, 0, 1) ** 1.6 * strength * 255
        self.lay(colour, Image.fromarray(mask.astype(np.uint8)))

    def rays(self, x, y, count, colour, strength=1.0, twist=0.0, fade=None):
        mask, pen = self.layer()
        x, y, r = x * self.unit, y * self.unit, 1.6 * max(self.w, self.h)
        for index in range(count):
            a = math.tau * index / count + twist
            pen.polygon([(x, y), (x + r * math.cos(a), y + r * math.sin(a)), (x + r * math.cos(a + math.pi / count), y + r * math.sin(a + math.pi / count))], fill=255)
        if fade:
            yy, xx = np.mgrid[0 : self.h, 0 : self.w]
            far = np.clip(1 - np.hypot(xx - x, yy - y) / (fade * self.unit), 0, 1)
            mask = ImageChops.multiply(mask, Image.fromarray((far * 255).astype(np.uint8)))
        self.lay(colour, mask, strength)

    def dots(self, colour, y0, y1, step=4.0, small=0.1, large=0.75, strength=1.0):
        """Halftone dots that grow from y0 to y1."""
        mask, pen = self.layer()
        rows = int(abs(y1 - y0) / step * 1.4) + 1
        for row in range(rows + 1):
            t = row / rows
            y, r = y0 + (y1 - y0) * t, step * 0.5 * (small + (large - small) * t) * 1.3
            for column in range(int(100 / step) + 2):
                x = (column + 0.5 * (row % 2)) * step
                pen.ellipse(self.px(x - r, y - r, x + r, y + r), fill=255)
        self.lay(colour, mask, strength)

    def grain(self, amount=9):
        noise = np.random.default_rng(3).normal(0, amount, (self.h // 2, self.w // 2))
        big = np.asarray(Image.fromarray(noise.astype(np.float32)).resize(self.image.size, Image.BILINEAR))
        self.image = Image.fromarray(np.clip(np.asarray(self.image, float) + big[..., None], 0, 255).astype(np.uint8))

    def photo(self, name, x0=0, y0=0, x1=100, y1=None, tones=None, bright=1.0, colour=1.0, contrast=1.0, middle=(0.5, 0.5), round=0, turn=0, frame=None, blur=0):
        y1 = self.tall if y1 is None else y1
        size = (int((x1 - x0) * self.unit), int((y1 - y0) * self.unit))
        picture = ImageOps.fit(photograph(name), size, Image.LANCZOS, centering=middle)
        if tones:
            picture = ImageOps.colorize(ImageOps.autocontrast(picture.convert("L"), 1), *tones[:2], mid=tones[2] if len(tones) > 2 else None)
        for change, by in ((ImageEnhance.Brightness, bright), (ImageEnhance.Color, colour), (ImageEnhance.Contrast, contrast)):
            picture = change(picture).enhance(by) if by != 1 else picture
        if blur:
            picture = picture.filter(ImageFilter.GaussianBlur(blur * self.unit))
        mask = Image.new("L", size, 0)
        ImageDraw.Draw(mask).rounded_rectangle((0, 0, size[0], size[1]), round * self.unit, fill=255)
        if frame:
            edge = int(frame[1] * self.unit)
            low = int((frame[2] if len(frame) > 2 else frame[1]) * self.unit)
            board = Image.new("RGB", (size[0] + 2 * edge, size[1] + edge + low), frame[0])
            board.paste(picture, (edge, edge))
            picture, mask = board, Image.new("L", board.size, 255)
        if turn:
            picture, mask = picture.rotate(turn, Image.BICUBIC, expand=True), mask.rotate(turn, Image.BICUBIC, expand=True)
        x, y = (x0 + x1) / 2 * self.unit, (y0 + y1) / 2 * self.unit
        if frame:
            self.soft(mask, x + self.unit, y + 1.5 * self.unit, 2.0, 0.45)
        self.paste(picture, x, y, mask)

    # Shapes

    def box(self, x0, y0, x1, y1, fill, round=0, edge=None, thick=0.6):
        self.pen().rounded_rectangle(self.px(x0, y0, x1, y1), round * self.unit, fill=fill, outline=edge, width=int(thick * self.unit) if edge else 1)

    def ball(self, x, y, r, fill=None, edge=None, thick=0.6):
        self.pen().ellipse(self.px(x - r, y - r, x + r, y + r), fill=fill, outline=edge, width=int(thick * self.unit) if edge else 1)

    def shape(self, places, fill):
        self.pen().polygon([tuple(self.px(*it)) for it in places], fill=fill)

    def line(self, places, fill, thick=0.6):
        self.pen().line([tuple(self.px(*it)) for it in places], fill=fill, width=max(1, int(thick * self.unit)), joint="curve")

    def soft(self, mask, x, y, blur=2.0, strength=0.4, colour=(0, 0, 0)):
        """The shadow of a mask, around a place in pixels."""
        pad = int(blur * self.unit * 3)
        shadow = ImageOps.expand(mask, pad, 0).filter(ImageFilter.GaussianBlur(blur * self.unit)).point(lambda v: int(v * strength))
        self.paste(tuple(colour), x, y, shadow)

    def burst(self, x, y, r, fill, points=16, deep=0.14, turn=0.0, edge=None, thick=1.0, shadow=True):
        def star(grow):
            return [(x + (r + grow) * (1 if index % 2 == 0 else 1 - deep) * math.cos(turn + math.pi * index / points), y + (r + grow) * (1 if index % 2 == 0 else 1 - deep) * math.sin(turn + math.pi * index / points)) for index in range(2 * points)]

        if shadow:
            mask, pen = self.layer()
            pen.polygon([tuple(self.px(a + 0.8, b + 1.3)) for a, b in star(thick if edge else 0)], fill=120)
            self.lay((0, 0, 0), mask.filter(ImageFilter.GaussianBlur(self.unit)))
        if edge:
            self.shape(star(thick), edge)
        self.shape(star(0), fill)

    def wavy(self, y, high, waves, fill, down=True, shift=0.0):
        """Fills everything below (or above) a wavy line."""
        line = [(x, y + high * math.sin(math.tau * (waves * x / 100 + shift))) for x in range(0, 101)]
        self.shape(line + ([(100, self.tall), (0, self.tall)] if down else [(100, 0), (0, 0)]), fill)

    def drips(self, y, fill, count=7, deep=14.0):
        """Icing that runs down from the top edge."""
        mask, pen = self.layer()
        pen.rectangle(self.px(0, 0, 100, y), fill=255)
        wide = 100 / count
        for index in range(count):
            r, long = wide * 0.36, deep * self.dice.uniform(0.25, 1.0)
            x = (index + 0.5) * wide
            pen.rectangle(self.px(x - r, y - 1, x + r, y + long), fill=255)
            pen.ellipse(self.px(x - r, y + long - r, x + r, y + long + r), fill=255)
        soft = mask.filter(ImageFilter.GaussianBlur(1.5 * self.unit)).point(lambda v: max(0, min(255, (v - 110) * 9)))
        self.lay(fill, soft)

    def bunting(self, y, sag, colours, count=9, size=9.0):
        points = [(100 * t / 60, y + sag * (1 - (2 * t / 60 - 1) ** 2)) for t in range(61)]
        for index in range(count):
            t = (index + 0.5) / count
            x, h = 100 * t, y + sag * (1 - (2 * t - 1) ** 2)
            lean = -sag * 0.012 * (2 * t - 1)
            self.shape([(x - size * 0.45, h - lean), (x + size * 0.45, h + lean), (x + lean, h + size)], colours[index % len(colours)])
        self.line(points, (70, 60, 50), 0.5)

    def confetti(self, count, colours, y0=0, y1=None):
        y1 = self.tall if y1 is None else y1
        for _ in range(count):
            x, y, s, a = self.dice.uniform(0, 100), self.dice.uniform(y0, y1), self.dice.uniform(0.8, 2.0), self.dice.uniform(0, math.pi)
            u, v = (s * math.cos(a), s * math.sin(a)), (-0.45 * s * math.sin(a), 0.45 * s * math.cos(a))
            self.shape([(x + p * u[0] + q * v[0], y + p * u[1] + q * v[1]) for p, q in ((-1, -1), (1, -1), (1, 1), (-1, 1))], self.dice.choice(colours))

    def leaves(self, places, colour, size=30.0, strength=1.0):
        """Fronds that reach in from an edge: (x, y, way in degrees)."""
        mask, pen = self.layer()
        for x, y, way in places:
            a = math.radians(way)
            spine = [(x + size * t * math.cos(a + 0.35 * t), y + size * t * math.sin(a + 0.35 * t)) for t in [s / 24 for s in range(25)]]
            pen.line([tuple(self.px(*it)) for it in spine], fill=255, width=int(0.7 * self.unit))
            for index in range(3, 25):
                t = index / 24
                long = size * 0.42 * math.sin(math.pi * min(1, t * 0.86 + 0.10))
                here, b = spine[index], a + 0.35 * t
                for side in (-1, 1):
                    c = b + side * 0.95
                    tip = (here[0] + long * math.cos(c), here[1] + long * math.sin(c))
                    middle = (here[0] + 0.45 * long * math.cos(c + side * 0.13), here[1] + 0.45 * long * math.sin(c + side * 0.13))
                    other = (here[0] + 0.45 * long * math.cos(c - side * 0.13), here[1] + 0.45 * long * math.sin(c - side * 0.13))
                    pen.polygon([tuple(self.px(*it)) for it in (here, middle, tip, other)], fill=255)
        self.lay(colour, mask, strength)

    # Lettering

    def text(self, x, y, words, font, fill=BLACK, wide=None, high=None, most=None, anchor="m", turn=0, edge=None, thick=0.8, edges=(), deep=None, shadow=None, glow=None, space=0.0, to=None, arc=None, slant=0.0):
        """Words around a place. `wide` makes them exactly that wide, `high` sets
        the size of the type, `most` the greatest width. `deep` is (dx, dy, colour)
        of solid letters, `to` a second colour at the bottom, `arc` a radius to
        bend around. Gives the lower edge."""
        if high is None:
            trial = lettering(words, font, 200, space / 100 * 200 * 0.12 if space else 0)
            high = 200 / self.unit * wide / (trial.width / self.unit)
        size = high * self.unit
        gap = space * self.unit
        mask = lettering(words, font, size, gap)
        limit = most * self.unit if most else None
        if limit and mask.width > limit:
            size *= limit / mask.width
            mask = lettering(words, font, size, gap * limit / mask.width)
        if wide and abs(mask.width / self.unit - wide) > 0.5:
            by = wide * self.unit / mask.width
            mask = mask.resize((max(1, int(mask.width * by)), max(1, int(mask.height * by))), Image.LANCZOS)
        colour = fill
        if to:
            ramp = np.linspace(0, 1, mask.height)[:, None, None] * (np.array(to, float) - np.array(fill, float)) + np.array(fill, float)
            colour = Image.fromarray(ramp.repeat(mask.width, 1).astype(np.uint8))
        if arc:
            mask, colour = self.bent(words, font, size, gap, arc), fill
        if slant:
            grow = int(abs(slant) * mask.height)
            sheared = Image.new("L", (mask.width + grow, mask.height), 0)
            sheared.paste(mask, (0, 0))
            mask = sheared.transform(sheared.size, Image.AFFINE, (1, slant, -slant * mask.height if slant > 0 else 0, 0, 1, 0), Image.BICUBIC)
            if isinstance(colour, Image.Image):
                colour = colour.resize(mask.size)
        flat = mask.height
        if turn:
            if isinstance(colour, Image.Image):
                colour = colour.rotate(turn, Image.BICUBIC, expand=True, fillcolor=fill)
            mask = mask.rotate(turn, Image.BICUBIC, expand=True)
        cx, cy = x * self.unit, y * self.unit
        if anchor in ("l", "lt"):
            cx += mask.width / 2
        if anchor in ("r", "rt"):
            cx -= mask.width / 2
        if anchor in ("t", "lt", "rt"):
            cy += mask.height / 2
        if anchor == "b":
            cy -= mask.height / 2
        rims = list(edges) or ([(edge, thick)] if edge else [])
        around = 0.0
        layers = []
        for colour_, wide_ in rims:
            around += wide_
            layers.append((colour_, grown(mask, around * self.unit)))
        outer = layers[-1][1] if layers else mask
        if glow:
            for blur, strength in ((glow[1] * 2.2, 0.55), (glow[1], 0.8), (glow[1] * 0.4, 0.8)):
                self.soft(grown(outer, 0.3 * self.unit), cx, cy, blur, strength, glow[0])
        if shadow:
            dx, dy, blur, strength = shadow
            self.soft(outer, cx + dx * self.unit, cy + dy * self.unit, blur, strength)
        if deep:
            dx, dy, solid = deep
            steps = int(max(abs(dx), abs(dy)) * self.unit)
            for step in range(steps, 0, -1):
                self.paste(solid, cx + dx * self.unit * step / steps, cy + dy * self.unit * step / steps, outer)
        for colour_, rim in reversed(layers):
            self.paste(colour_, cx, cy, rim)
        self.paste(colour, cx, cy, mask)
        return (cy + flat / 2) / self.unit

    def bent(self, words, font, size, gap, radius):
        """Words along a circle; a negative radius bends them the other way."""
        letters = face(font, max(4, int(size)))
        r = abs(radius) * self.unit
        side = int(2 * (r + size * 1.4))
        whole = Image.new("L", (side, side), 0)
        total = sum(letters.getlength(it) + gap for it in words) - gap
        angle, up = -total / r / 2, radius > 0
        ascent, descent = letters.getmetrics()
        for it in words:
            long = letters.getlength(it)
            turn = angle + long / r / 2
            tile = Image.new("L", (int(long + size), int(size * 2)), 0)
            ImageDraw.Draw(tile).text((tile.width / 2, tile.height / 2), it, font=letters, fill=255, anchor="ms" if up else "mt")
            tile = tile.rotate(math.degrees(-turn if up else turn), Image.BICUBIC, expand=True)
            if up:
                x, y = side / 2 + r * math.sin(turn), side / 2 - r * math.cos(turn)
            else:
                x, y = side / 2 + r * math.sin(turn), side / 2 + r * math.cos(turn)
            whole.paste(255, (int(x - tile.width / 2), int(y - tile.height / 2)), tile)
            angle += (long + gap) / r
        return whole.crop(whole.getbbox())

    def stack(self, x, y, lines, wide, gap=1.5, **more):
        """Lines of the same width under each other, from the top down."""
        for line in lines:
            words, font, fill = line[:3]
            extra = {**more, **(line[3] if len(line) > 3 else {})}
            this = extra.pop("wide", wide)
            trial = lettering(words, font, 200)
            high = trial.height * this / trial.width
            self.text(x, y + high / 2, words, font, fill, wide=this, **extra)
            y += high + gap
        return y

    def neon(self, x, y, words, font, colour, wide=None, high=None, thick=1.1, turn=0, most=None, inside=0.22):
        """Bent glass tubes that glow."""
        trial = lettering(words, font, 200)
        if high is None:
            high = 200 * wide / trial.width
        mask = lettering(words, font, high * self.unit)
        if most and mask.width > most * self.unit:
            mask = lettering(words, font, high * self.unit * most * self.unit / mask.width)
        solid = ImageOps.expand(mask, int(2 * self.unit), 0)
        inner = solid.filter(ImageFilter.MinFilter(2 * max(1, int(thick * self.unit * 0.5)) + 1))
        tube = ImageChops.subtract(solid, inner)
        if turn:
            tube = tube.rotate(turn, Image.BICUBIC, expand=True)
        cx, cy = x * self.unit, y * self.unit
        for blur, strength in ((6.0, 0.55), (2.6, 0.75), (0.9, 0.9)):
            self.soft(grown(tube, 0.4 * self.unit), cx, cy, blur, strength, colour)
        if inside:
            whole = solid.rotate(turn, Image.BICUBIC, expand=True) if turn else solid
            self.paste(colour, cx, cy, whole.point(lambda v: int(v * inside)))
        self.paste(lighter(colour, 0.72), cx, cy, tube.filter(ImageFilter.GaussianBlur(0.12 * self.unit)))

    # Stickers

    def pill(self, x, y, words, font, fill, ink, high=6.0, pad=3.0, round=None, turn=0, edge=None, most=90, tall=1.75, shadow=False, space=0):
        mask = lettering(words, font, high * self.unit, space * self.unit)
        if mask.width > most * self.unit:
            mask = lettering(words, font, high * self.unit * most * self.unit / mask.width, space * self.unit)
        wide, high_ = int(mask.width + 2 * pad * self.unit), int(max(mask.height, high * 0.62 * self.unit) * tall)
        plate = Image.new("L", (wide, high_), 0)
        ImageDraw.Draw(plate).rounded_rectangle((0, 0, wide - 1, high_ - 1), (high_ / 2 if round is None else round * self.unit), fill=255)
        ink_ = Image.new("L", plate.size, 0)
        ink_.paste(mask, ((wide - mask.width) // 2, (high_ - mask.height) // 2))
        if turn:
            plate, ink_ = plate.rotate(turn, Image.BICUBIC, expand=True), ink_.rotate(turn, Image.BICUBIC, expand=True)
        cx, cy = self.px(x, y)
        if shadow:
            self.soft(plate, cx + 0.6 * self.unit, cy + self.unit, 1.0, 0.4)
        if edge:
            self.paste(edge, cx, cy, grown(plate, 0.7 * self.unit))
        self.paste(fill, cx, cy, plate)
        self.paste(ink, cx, cy, ink_)
        return wide / self.unit

    def ribbon(self, x, y, words, font, fill, ink, wide=70, high=11, turn=0, tail=8):
        side = int((wide + 2 * tail + 6) * self.unit)
        tile = Image.new("RGBA", (side, side), (0, 0, 0, 0))
        pen, u, c = ImageDraw.Draw(tile), self.unit, side / 2
        for s in (-1, 1):
            pen.polygon([(c + s * (wide / 2 - 3) * u, c - (high / 2 - 2.6) * u), (c + s * (wide / 2 + tail) * u, c - (high / 2 - 2.6) * u), (c + s * (wide / 2 + tail - 4) * u, c + 2.6 * u), (c + s * (wide / 2 + tail) * u, c + (high / 2 + 2.6) * u), (c + s * (wide / 2 - 3) * u, c + (high / 2 + 2.6) * u)], fill=darker(fill, 0.3))
        pen.rectangle((c - wide / 2 * u, c - high / 2 * u, c + wide / 2 * u, c + high / 2 * u), fill=fill)
        mask = lettering(words, font, high * 0.72 * u)
        if mask.width > (wide - 5) * u:
            mask = lettering(words, font, high * 0.72 * u * (wide - 5) * u / mask.width)
        tile.paste(ink, (int(c - mask.width / 2), int(c - mask.height / 2)), mask)
        if turn:
            tile = tile.rotate(turn, Image.BICUBIC)
        self.paste(tile.convert("RGB"), *self.px(x, y), tile.getchannel("A"))

    def price(self, x, y, r, big, small="", above="", fill=(255, 214, 10), ink=BLACK, font="anton", points=18, turn=8, edge=None, deep=0.14):
        """A star with a price on it."""
        self.burst(x, y, r, fill, points, deep, 0.1, edge, 1.0)
        a = math.radians(turn)
        def place(dy):
            return x + math.sin(a) * dy * r, y + math.cos(a) * dy * r
        self.text(*place(0.04 if small or above else 0.0), big, font, ink, high=r * 0.95, most=r * 1.42, turn=turn)
        if above:
            self.text(*place(-0.56), above, "heavy", ink, high=r * 0.27, most=r * 1.05, turn=turn)
        if small:
            self.text(*place(0.60), small, "heavy", ink, high=r * 0.26, most=r * 1.05, turn=turn)

    def arrow(self, x, y, long, fill, thick=2.2, way=0):
        a = math.radians(way)
        c, s = math.cos(a), math.sin(a)
        def at(u, v):
            return x + u * c - v * s, y + u * s + v * c
        t = thick
        self.shape([at(-long / 2, -t / 2), at(long / 2 - 1.6 * t, -t / 2), at(long / 2 - 1.6 * t, -1.5 * t), at(long / 2, 0), at(long / 2 - 1.6 * t, 1.5 * t), at(long / 2 - 1.6 * t, t / 2), at(-long / 2, t / 2)], fill)

    def pin(self, x, y, size, fill, hole):
        self.ball(x, y - size * 0.62, size * 0.42, fill)
        self.shape([(x - size * 0.38, y - size * 0.45), (x + size * 0.38, y - size * 0.45), (x, y + size * 0.12)], fill)
        self.ball(x, y - size * 0.62, size * 0.17, hole)

    def star(self, x, y, r, fill, points=5):
        self.shape([(x + r * (1 if index % 2 == 0 else 0.42) * math.sin(math.pi * index / points), y - r * (1 if index % 2 == 0 else 0.42) * math.cos(math.pi * index / points)) for index in range(2 * points)], fill)

    def stars(self, x, y, r, fill, count=5):
        for index in range(count):
            self.star(x + (index - (count - 1) / 2) * r * 2.3, y, r, fill)

    def code(self, x, y, size, ink=BLACK, paper=WHITE):
        """Looks like a code to scan, but says nothing."""
        s = size
        self.box(x - s / 2, y - s / 2, x + s / 2, y + s / 2, paper, 1.0)
        cells, step = 21, s * 0.86 / 21
        left, top = x - s * 0.43, y - s * 0.43
        for row in range(cells):
            for column in range(cells):
                corner = any(abs(row - a) < 4 and abs(column - b) < 4 for a, b in ((3, 3), (3, 17), (17, 3)))
                if not corner and self.dice.random() < 0.48:
                    self.box(left + column * step, top + row * step, left + (column + 1.05) * step, top + (row + 1.05) * step, ink)
        for a, b in ((3, 3), (3, 17), (17, 3)):
            for reach, colour in ((3.5, ink), (2.5, paper), (1.5, ink)):
                x0, y0 = left + (b + 0.5) * step, top + (a + 0.5) * step
                self.box(x0 - reach * step, y0 - reach * step, x0 + reach * step, y0 + reach * step, colour)

    def address(self, y, words, fill, ink, font="heavy", high=11.0, arrow=0, text=5.2, mark=None):
        """The strip along the bottom that says where to go. `arrow` is -1, 0 or 1."""
        self.box(0, y, 100, y + high, fill)
        middle = y + high / 2
        if arrow:
            self.arrow(50 + arrow * 40, middle, 13, mark or ink, 2.0, 0 if arrow > 0 else 180)
            self.text(50 - arrow * 8, middle, words, font, ink, high=text, most=70)
        else:
            self.text(50, middle, words, font, ink, high=text, most=88)

    # Products

    def product(self, name, x, y, wide=None, tall=None, turn=0, flip=False, shadow=None, outline=None, glow=None, bright=1.0, colour=1.08, contrast=1.04, ground=True, cut=None):
        """A photographed thing, its solid part around a place. `outline` is
        (colour, thickness), as on a sticker, `ground` keeps the shadow it stands
        on, `cut` shows only what lies above this height."""
        image, (left, top, right, bottom) = shot(name)
        by = (wide * self.unit / (right - left)) if wide else (tall * self.unit / (bottom - top))
        image = image.resize((max(1, int(image.width * by)), max(1, int(image.height * by))), Image.LANCZOS)
        cx, cy = (left + right) / 2 * by, (top + bottom) / 2 * by
        alpha = image.getchannel("A")
        if not ground or outline or turn:
            alpha = alpha.point(lambda a: max(0, min(255, int((a - 140) * 2.4))))
        rgb = image.convert("RGB")
        for change, amount in ((ImageEnhance.Brightness, bright), (ImageEnhance.Color, colour), (ImageEnhance.Contrast, contrast)):
            rgb = change(rgb).enhance(amount) if amount != 1 else rgb
        # Around the middle of the solid part, so that it turns in place.
        half_w, half_h = int(max(cx, rgb.width - cx)) + 1, int(max(cy, rgb.height - cy)) + 1
        whole, mask = Image.new("RGB", (2 * half_w, 2 * half_h)), Image.new("L", (2 * half_w, 2 * half_h), 0)
        corner = (int(half_w - cx), int(half_h - cy))
        whole.paste(rgb, corner)
        mask.paste(alpha, corner)
        if flip:
            whole, mask = ImageOps.mirror(whole), ImageOps.mirror(mask)
        if turn:
            whole, mask = whole.rotate(turn, Image.BICUBIC, expand=True), mask.rotate(turn, Image.BICUBIC, expand=True)
        px, py = self.px(x, y)
        if cut is not None:
            keep = int(cut * self.unit - (py - mask.height / 2))
            if keep < mask.height:
                mask.paste(0, (0, max(0, keep), mask.width, mask.height))
        if glow:
            self.soft(mask, px, py, glow[1], 0.95, glow[0])
        if shadow:
            dx, dy, blur, strength = shadow
            self.soft(mask.point(lambda a: 255 if a > 150 else 0), px + dx * self.unit, py + dy * self.unit, blur, strength)
        if outline:
            self.paste(outline[0], px, py, grown(mask, outline[1] * self.unit))
        self.paste(whole, px, py, mask)
