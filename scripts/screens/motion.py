"""What the adverts of the LED screens are made with: the canvas of the banners (see
scripts/banners/kit.py), things cut out of it that move, and how they come and go."""

import math
from functools import lru_cache
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageEnhance

from banners.kit import BLACK, ROOT, WHITE, Ad, photograph

# How many lamps a screen has, see crates/assets/src/screens.rs, and how many pictures it shows a second.
WIDE, TALL, RATE = 320, 160, 25
# What scripts/screens/film.py photographed.
CLIPS = ROOT / "assets" / "downloads" / "screens" / "clips"
PAMER = ROOT / "assets" / "pamer"


# How things come and go. Times are in seconds, shares run from 0 to 1.

def share(t, start, end):
    """How far it is from one moment to another."""
    return min(1.0, max(0.0, (t - start) / (end - start)))


def smooth(x):
    return x * x * (3 - 2 * x)


def ease(t, start, long=0.5):
    """Sets off fast and arrives slowly."""
    return 1 - (1 - share(t, start, start + long)) ** 3


def back(t, start, long=0.45, over=1.70158):
    """Goes a little too far, and comes back."""
    x = share(t, start, start + long) - 1
    return 1 + (over + 1) * x**3 + over * x**2 if x > -1 else 0.0


def between(t, start, end, soft=0.25):
    """1 from one moment to another, and soft at both ends."""
    return smooth(share(t, start, start + soft)) * (1 - smooth(share(t, end - soft, end)))


def beat(t, a_minute=120.0, sharp=5.0):
    """1 on every beat, and dying away until the next one."""
    return math.exp(-sharp * ((t * a_minute / 60) % 1.0))


def jolt(t, *moments, strength=1.0):
    """Shakes for a moment after something has landed."""
    x = y = 0.0
    for at in moments:
        since = t - at
        if 0 <= since < 0.4:
            fade = strength * math.exp(-11 * since)
            x += fade * math.sin(since * 71)
            y += fade * math.cos(since * 57)
    return x, y


class Frame(Ad):
    """One picture of an advert. It is drawn four times as large as the screen shows it, and
    all places are in hundredths of its width: it is 100 wide and 50 tall."""

    def __init__(self, back=BLACK, seed=1):
        super().__init__(2 * WIDE, 2 * TALL, back if isinstance(back, tuple) else BLACK, seed)
        if isinstance(back, Image.Image):
            self.image = back.copy()

    def small(self):
        """What the screen shows."""
        return self.image.resize((WIDE, TALL), Image.LANCZOS)

    def show(self, it, dx=0.0, dy=0.0, size=1.0, turn=0.0, alpha=1.0, stretch=1.0, add=False, at=None):
        """Shows what was cut out where it was drawn, or `dx` and `dy` beside it, larger and
        turned around its own middle. `at` puts its middle somewhere else instead, `add` lets
        it shine on what is behind it."""
        picture, middle = it
        if alpha <= 0.004 or abs(size * stretch) <= 0.003 or size <= 0.003:
            return
        w, h = picture.size
        cos, sin = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        sx, sy = size * stretch, size
        half_w = 0.5 * (abs(w * sx * cos) + abs(h * sy * sin)) + 2
        half_h = 0.5 * (abs(w * sx * sin) + abs(h * sy * cos)) + 2
        cx, cy = at or middle
        cx, cy = (cx + dx) * self.unit, (cy + dy) * self.unit
        x0, y0 = max(0, math.floor(cx - half_w)), max(0, math.floor(cy - half_h))
        x1, y1 = min(self.w, math.ceil(cx + half_w)), min(self.h, math.ceil(cy + half_h))
        if x1 <= x0 or y1 <= y0:
            return
        a, b, d, e = cos / sx, sin / sx, -sin / sy, cos / sy
        back_ = (a, b, w / 2 + a * (x0 - cx) + b * (y0 - cy), d, e, h / 2 + d * (x0 - cx) + e * (y0 - cy))
        tile = picture.transform((x1 - x0, y1 - y0), Image.AFFINE, back_, Image.BICUBIC)
        mask = tile.getchannel("A")
        if alpha < 1:
            mask = mask.point(lambda v: int(v * alpha))
        if add:
            light = Image.new("RGB", tile.size)
            light.paste(tile.convert("RGB"), (0, 0), mask)
            here = self.image.crop((x0, y0, x1, y1))
            self.image.paste(ImageChops.add(here, light), (x0, y0))
        else:
            self.image.paste(tile.convert("RGB"), (x0, y0), mask)

    def drift(self, picture, zoom=1.0, x=0.5, y=0.5, alpha=1.0):
        """A photograph that fills everything, of which one sees less the larger `zoom` is."""
        w, h = picture.size
        by = max(self.w / w, self.h / h) * zoom
        see_w, see_h = self.w / by, self.h / by
        left, top = (w - see_w) * x, (h - see_h) * y
        shown = picture.transform(self.image.size, Image.AFFINE, (1 / by, 0, left, 0, 1 / by, top), Image.BICUBIC)
        self.image = shown if alpha >= 1 else Image.blend(self.image, shown, alpha)

    def veil(self, colour, strength):
        if strength > 0.003:
            self.image = Image.blend(self.image, Image.new("RGB", self.image.size, tuple(colour)), min(1.0, strength))

    def sharpen(self, bright=1.0, colour=1.0, contrast=1.0):
        for change, by in ((ImageEnhance.Brightness, bright), (ImageEnhance.Color, colour), (ImageEnhance.Contrast, contrast)):
            if by != 1:
                self.image = change(self.image).enhance(by)


def cut(draw, seed=1):
    """Cuts out whatever `draw` puts on a canvas. It is drawn once on black and once on white:
    where both look the same it is solid, and the rest lets that much through."""
    dark, light = Frame((0, 0, 0), seed), Frame((255, 255, 255), seed)
    draw(dark)
    draw(light)
    on_black, on_white = (np.asarray(it.image, np.float32) / 255 for it in (dark, light))
    solid = np.clip(1 - (on_white - on_black).mean(2), 0, 1)
    colour = np.clip(on_black / np.maximum(solid, 1e-3)[..., None], 0, 1)
    whole = Image.fromarray((np.dstack([colour, solid]) * 255 + 0.5).astype(np.uint8), "RGBA")
    return trimmed(whole, dark.unit)


def trimmed(whole, unit):
    box = whole.getchannel("A").getbbox() or (0, 0, 1, 1)
    # A clear border, so that its edges stay soft when it is turned.
    box = (box[0] - 2, box[1] - 2, box[2] + 2, box[3] + 2)
    return whole.crop(box), ((box[0] + box[2]) / 2 / unit, (box[1] + box[3]) / 2 / unit)


@lru_cache(maxsize=4)
def frames_of(name):
    return sorted((CLIPS / name).glob("*.png"))


@lru_cache(maxsize=24)
def clip(name, number, wide=None):
    """A picture of something that was filmed without a background, its frame `wide` hundredths
    wide. The last one stays."""
    files = frames_of(name)
    if not files:
        raise SystemExit(f"{CLIPS / name} is missing: see scripts/make-screens.py")
    whole = Image.open(files[min(max(int(number), 0), len(files) - 1)])
    if wide is None:
        return whole.convert("RGB")
    whole = whole.convert("RGBA")
    by = wide * 2 * 2 * WIDE / 100 / whole.width
    whole = whole.resize((round(whole.width * by), round(whole.height * by)), Image.BICUBIC)
    # Shadows on its ground end softly where its frame does.
    x = (np.arange(whole.width) + 0.5) / whole.width
    ends = Image.fromarray((np.clip(np.minimum(x, 1 - x) / 0.16, 0, 1) * 255).astype(np.uint8)[None, :].repeat(whole.height, 0))
    whole.putalpha(ImageChops.multiply(whole.getchannel("A"), ends))
    return whole, (50, 25)


@lru_cache(maxsize=12)
def picture(name):
    """A photograph of the island, from the walls of its shops or from Pamer."""
    path = Path(PAMER / f"{name}.jpg")
    return Image.open(path).convert("RGB") if path.exists() else photograph(name)


def lights(colour):
    """An array of light between 0 and 1 as a picture as large as a canvas."""
    image = Image.fromarray((np.clip(colour, 0, 1) * 255 + 0.5).astype(np.uint8))
    return image.resize((4 * WIDE, 4 * TALL), Image.BICUBIC)


__all__ = [it for it in dir() if not it.startswith("_")]
