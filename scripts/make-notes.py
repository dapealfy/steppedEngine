#!/usr/bin/env python3
"""Draws the banknotes of Nirwana, as seven pages in assets/town: notes-1.jpg is a thousand
rusos and notes-7.jpg a hundred thousand, each with the front of the note in its upper half
and the back in its lower one. The bank, the people, the signatures and the numbers on them
are made up. It needs Pillow and numpy, the letters of the game (crates/app/fonts) and the
typewriter letters that make-signs.py uses. The pictures are kept in the repository.

    /usr/bin/python3 scripts/make-notes.py            draws the pages
    /usr/bin/python3 scripts/make-notes.py FOLDER     and FOLDER/notes.png with all of them, to look at

Then `cargo run --release --bin prepare-assets -- town` packs them, and `notes` in
crates/play/src/story/belongings.rs knows how long each note is and where it lies on its page.

The heads are people from the streets of the game and the views are places on the island,
both photographed by the game itself and kept in assets/town/notes, the heads 800 pixels wide
and the views 1280:

    target/release/examples/crowd heads.png --play --level --who 99,177,104,159,11,148,103 \\
        --face 0,0,0,0.15 --fov 0.40 --size 1000x1250 --from 0.38,1.49,0.86,0,1.60,0 --from -0.38,1.49,0.86,0,1.60,0
            the heads of 1K to 100K in this order, each from both sides: those of 2K, 10K and
            50K are seen from their left, the others from their right
    target/release/terrain-studio --screenshot view-1.png --world island --size 1600x900 --sun 250,36 \\
        --eye 1203.0,+2.2,-2249.5 --target 1201.3,+4.5,-2266          1K: the gate of a temple
        --eye 250,+6,-2580 --target 313,5,-2850 (with --play)           2K: an islet of palms
        --eye 1060,+4,-2380 --target 1105,4,-2425                       5K: boats at the pier
        --eye 1010,14,-2500 --target 1100,5,-2400 (with --play)         10K: the harbour of Macanraja
        --eye -100,255,-560 --target 1197,480,-969                      20K: the crater lake
        --eye 1206,+14,-2228 --target 1200,+4,-2275                     50K: a temple by the sea
        --eye 2600,+40,250 --target 1197,560,-969                       100K: the volcano above the rice
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets" / "town"
SOURCES = OUT / "notes"
FONTS = ROOT / "crates" / "app" / "fonts"
HEAVY, PLAIN, TALL = FONTS / "texgyreheros-bold.otf", FONTS / "texgyreheros-regular.otf", FONTS / "Anton-Regular.ttf"
# The sign for a thousand rusos is a letter of its own: see scripts/fonts/ruso.py.
MONEY, SIGN = FONTS / "ruso-bold.ttf", "\u20ad"
MONO = next((Path.home() / ".cargo/registry/src").glob("*/epaint_default_fonts-*/fonts")) / "Hack-Regular.ttf"

SIDE = 1024
# Every note is this high, in millimetres, and the more it is worth the longer it is. Around
# each one on its page a few pixels are left that repeat its edge.
HIGH = 66.0
SPARE = 6
PAPER = np.array([0.957, 0.945, 0.902], np.float32)
BLACK = (0.10, 0.10, 0.12)
TAU = 2 * np.pi

# What a note is worth in thousands, how long it is, its value in words, who is on it and
# whether that head looks to the right in its picture, what the back shows and which part of
# that picture (left, top and right edge as shares of it), how worn it is, and its number.
NOTES = [
    (1, 120, "SERIBU RUSOS", "RAKA BAYU SEGARA", True, "GAPURA PURA DESA", (0.08, 0.0, 0.92), 0.95, "TN 5093 1724"),
    (2, 126, "DUA RIBU RUSOS", "NI SEKAR TANJUNG", False, "PULAU KELAPA", (0.14, 0.16, 0.94), 0.85, "RD 7716 0358"),
    (5, 132, "LIMA RIBU RUSOS", "KI JAGA GIRI", True, "PERAHU DI DERMAGA", (0.19, 0.29, 0.73), 0.75, "LM 2481 9067"),
    (10, 138, "SEPULUH RIBU RUSOS", "DEWI KIRANA LAUT", False, "PELABUHAN MACANRAJA", (0.0, 0.08, 1.0), 0.62, "SP 6035 4192"),
    (20, 144, "DUA PULUH RIBU RUSOS", "PAK TIRTA BUANA", True, "DANAU KAWAH", (0.0, 0.06, 1.0), 0.48, "DP 1947 8823"),
    (50, 150, "LIMA PULUH RIBU RUSOS", "IBU MELATI SAMUDRA", False, "PURA DI TEPI LAUT", (0.0, 0.0, 1.0), 0.28, "LP 3350 6271"),
    (100, 156, "SERATUS RIBU RUSOS", "PANGLIMA WIRA", True, "GUNUNG API DAN SAWAH", (0.0, 0.20, 1.0), 0.14, "SR 8802 4516"),
]

# The inks of each note: the one that names it, the same nearly black, and two more that
# run into it from the sides.
INKS = {
    1: ((0.50, 0.58, 0.16), (0.24, 0.30, 0.07), (0.90, 0.80, 0.26), (0.26, 0.56, 0.36)),
    2: ((0.40, 0.44, 0.49), (0.19, 0.21, 0.26), (0.50, 0.64, 0.76), (0.72, 0.62, 0.46)),
    5: ((0.60, 0.37, 0.18), (0.32, 0.18, 0.08), (0.88, 0.68, 0.28), (0.48, 0.52, 0.26)),
    10: ((0.48, 0.25, 0.61), (0.25, 0.11, 0.35), (0.86, 0.43, 0.63), (0.30, 0.42, 0.76)),
    20: ((0.17, 0.52, 0.33), (0.06, 0.27, 0.17), (0.68, 0.76, 0.28), (0.17, 0.50, 0.60)),
    50: ((0.16, 0.37, 0.70), (0.07, 0.17, 0.40), (0.24, 0.63, 0.71), (0.49, 0.36, 0.73)),
    100: ((0.76, 0.16, 0.21), (0.42, 0.06, 0.11), (0.94, 0.58, 0.24), (0.56, 0.24, 0.50)),
}


def covered(far, half):
    """How much of each pixel a line covers that is `half` pixels wide to each side, `far` pixels away."""
    return np.clip(np.minimum(far + half, 0.45) - np.maximum(far - half, -0.45), 0, None) / 0.9


def smooth(value, low, high):
    """From 0 at `low` to 1 at `high`, without a kink at either."""
    share = np.clip((value - low) / (high - low), 0, 1)
    return share * share * (3 - 2 * share)


def resized(numbers, size, how):
    """A picture of plain numbers in another size, (width, height)."""
    return np.asarray(Image.fromarray(np.asarray(numbers, np.float32)).resize(size, how))


def blur(numbers, pixels):
    """The same, soft."""
    if pixels <= 0.3:
        return numbers
    if pixels > 6:
        # A very soft one needs only a small picture.
        less = int(pixels // 3)
        high, wide = numbers.shape
        small = resized(numbers, (max(wide // less, 2), max(high // less, 2)), Image.BOX)
        return resized(blur(small, pixels / less), (wide, high), Image.BICUBIC)
    reach = int(3 * pixels + 0.5)
    bell = np.exp(-0.5 * (np.arange(-reach, reach + 1) / pixels) ** 2)
    bell /= bell.sum()
    for axis in (0, 1):
        room = [(reach, reach) if it == axis else (0, 0) for it in (0, 1)]
        padded, count = np.pad(numbers, room, mode="edge"), numbers.shape[axis]
        numbers = sum(bell[it] * (padded[it : it + count] if axis == 0 else padded[:, it : it + count]) for it in range(2 * reach + 1))
    return numbers


def clouds(rng, size, grain):
    """Soft spots from 0 to 1, each about `grain` pixels across. `size` is (width, height)."""
    wide, high = size
    small = rng.random((max(int(high / grain) + 2, 2), max(int(wide / grain) + 2, 2))).astype(np.float32)
    return np.clip(resized(small, size, Image.BICUBIC), 0, 1)


def letters(font, cap):
    """A typeface whose capitals are `cap` pixels high."""
    probe = ImageFont.truetype(str(font), 400)
    sample = SIGN if font == MONEY else "H"
    left, top, right, bottom = probe.getbbox(sample)
    return ImageFont.truetype(str(font), 400 * cap / (bottom - top))


class Sheet:
    """One side of a note while it is drawn. Places on it are millimetres from its upper left
    corner, and what is printed is how much ink lies where, from 0 to 1."""

    def __init__(self, long, fine):
        self.long, self.fine = long, fine
        self.wide, self.high = round(long * fine), round(HIGH * fine)
        rows, columns = np.mgrid[0 : self.high, 0 : self.wide]
        self.x = ((columns + 0.5) / fine).astype(np.float32)
        self.y = ((rows + 0.5) / fine).astype(np.float32)
        self.rgb = np.empty((self.high, self.wide, 3), np.float32)
        self.rgb[:] = PAPER
        # Fine lines lie four pixels of the page apart, or eight: any other distance turns into
        # stripes that are not there once the picture is drawn smaller, and those flicker.
        self.apart = 8.0 / fine

    def ink(self, cover, colour, strength=1.0):
        """Prints in a colour that lets the rest of the light through."""
        self.rgb *= 1.0 - (np.clip(cover, 0, 1) * strength)[..., None] * (1.0 - np.asarray(colour, np.float32))

    def paint(self, cover, colour):
        """Covers what is there, as foil does."""
        cover = np.clip(cover, 0, 1)[..., None]
        self.rgb = self.rgb * (1 - cover) + np.asarray(colour, np.float32) * cover

    def lines(self, field, wide):
        """Lines wherever the field is a whole number, so many millimetres wide."""
        down, across = np.gradient(field)
        far = np.abs(field - np.round(field)) / np.maximum(np.hypot(across, down), 1e-6)
        return covered(far, 0.5 * wide * self.fine)

    def curve(self, far, wide):
        """A line so many millimetres wide, from how far away each place is from its middle."""
        return covered(np.abs(far) * self.fine, 0.5 * wide * self.fine)

    def box(self, left, top, right, bottom, round_=0.0, soft=0.0):
        """A rectangle with round corners, and an edge that fades over `soft`."""
        middle = (0.5 * (left + right), 0.5 * (top + bottom))
        half = (0.5 * (right - left) - round_, 0.5 * (bottom - top) - round_)
        x, y = np.abs(self.x - middle[0]) - half[0], np.abs(self.y - middle[1]) - half[1]
        far = np.hypot(np.maximum(x, 0), np.maximum(y, 0)) + np.minimum(np.maximum(x, y), 0) - round_
        soft = max(soft, 0.6 / self.fine)
        return smooth(-far, -soft, soft)

    def waves(self, apart, angle, sway, long, phase=0.0, twist=0.0):
        """A field of lines that many millimetres apart, which sway as they go."""
        turn = np.radians(angle)
        across = self.x * np.sin(turn) + self.y * np.cos(turn)
        along = self.x * np.cos(turn) - self.y * np.sin(turn)
        return (across + sway * np.sin(TAU * along / long + phase + twist * np.sin(TAU * across / (2.7 * long)))) / apart

    def rosette(self, middle, inner, outer, lobes, strands, sway, apart, wide):
        """Rings around a place that sway in and out and cross each other, as a lathe cuts them."""
        x, y = self.x - middle[0], self.y - middle[1]
        far, turn = np.hypot(x, y), np.arctan2(y, x)
        share = np.clip((far - inner) / (outer - inner), 0, 1)
        most = sway * np.sin(np.pi * share)
        cover = np.zeros_like(far)
        for strand in range(strands):
            field = far * (1 + most * np.cos(lobes * turn + TAU * strand / strands)) / apart
            cover = np.maximum(cover, self.lines(field, wide))
        return cover * smooth(far, inner, inner + 0.3) * smooth(-far, -outer, -outer + 0.3)

    def rays(self, middle, count, inner, outer, wide):
        """Fine rays out of a place, which bend a little on their way."""
        x, y = self.x - middle[0], self.y - middle[1]
        far, turn = np.hypot(x, y), np.arctan2(y, x)
        field = count * turn / TAU + 0.35 * np.sin(far / 2.2)
        # Around the back, where the angle jumps, the field does so by a whole number.
        gap = np.abs(field - np.round(field)) * far * TAU / count
        fades = smooth(far, inner, inner + 3) * smooth(-far, -outer, -outer + 0.5 * (outer - inner))
        return self.curve(gap, wide) * fades

    def braid(self, top, bottom, strands, long, wide):
        """Cords that cross each other between two rules, along the whole note."""
        middle, half = 0.5 * (top + bottom), 0.5 * (bottom - top) - 0.32
        rows = slice(max(int((top - 0.3) * self.fine), 0), int((bottom + 0.3) * self.fine) + 1)
        x, y = self.x[rows], self.y[rows]
        cover = np.maximum(self.curve(y - top, 0.11), self.curve(y - bottom, 0.11))
        for strand in range(strands):
            angle = TAU * x / long + TAU * strand / strands
            slope = half * TAU / long * np.cos(angle)
            cover = np.maximum(cover, self.curve((y - middle - half * np.sin(angle)) / np.sqrt(1 + slope * slope), wide))
        whole = np.zeros_like(self.x)
        whole[rows] = cover
        return whole

    def kawung(self, left, top, right, bottom, cell):
        """Four leaves around a dot, again and again, as on the cloth of the island: how much
        of it is line, and how much is leaf."""
        u = (self.x - left) / cell
        v = (self.y - top) / cell
        u, v = u - np.floor(u) - 0.5, v - np.floor(v) - 0.5
        line, leaf = np.zeros_like(u), np.zeros_like(u)
        for a, b in ((1, 1), (1, -1), (-1, 1), (-1, -1)):
            x, y = u - 0.25 * a, v - 0.25 * b
            along, aside = (x * a + y * b) / np.sqrt(2), (x * a - y * b) / np.sqrt(2)
            shape = np.sqrt((along / 0.30) ** 2 + (aside / 0.135) ** 2)
            # Roughly how far the rim of the leaf is, in millimetres.
            far = (shape - 1) * 0.135 * cell
            line = np.maximum(line, self.curve(far, 0.12))
            leaf = np.maximum(leaf, smooth(-far, -0.05, 0.05))
        dot = np.hypot(u, v) * cell
        line = np.maximum(line, self.curve(dot - 0.09 * cell, 0.11))
        inside = self.box(left, top, right, bottom)
        return line * inside, leaf * inside

    def stamp(self, mask, left, top):
        """A small picture from 0 to 255 at its place, in pixels, as ink on the whole sheet."""
        whole = np.zeros((self.high, self.wide), np.float32)
        left, top = round(left), round(top)
        x0, y0 = max(left, 0), max(top, 0)
        x1, y1 = min(left + mask.width, self.wide), min(top + mask.height, self.high)
        if x1 > x0 and y1 > y0:
            part = np.asarray(mask, np.float32)[y0 - top : y1 - top, x0 - left : x1 - left]
            whole[y0:y1, x0:x1] = part / 255
        return whole

    def run(self, words, font, cap, track):
        """The letters of some words with their typefaces, how long they are in pixels, and the gap between two."""
        size = cap * self.fine
        face, sign = letters(font, size), letters(MONEY, size * (0.92 if font == TALL else 1.0))
        runs = [(sign if it == SIGN else face, it) for it in words]
        gap = track * size
        return runs, sum(it.getlength(letter) for it, letter in runs) + gap * (len(runs) - 1), gap

    def fits(self, words, font, cap, track, room):
        """How high the capitals of some words may be at most, so that they are no longer than `room`."""
        long = self.run(words, font, cap, track)[1] / self.fine
        return min(cap, cap * room / long)

    def text(self, words, font, cap, at, track=0.0, align="left", turn=0):
        """Words whose capitals are `cap` millimetres high, with their left end and their
        foot at a place, or their middle or right end. `turn` 90 lets them run upwards from there."""
        size = cap * self.fine
        runs, long, gap = self.run(words, font, cap, track)
        room = int(0.5 * size) + 2
        mask = Image.new("L", (int(long) + 2 * room, int(2.2 * size) + 2 * room), 0)
        draw, x, foot = ImageDraw.Draw(mask), float(room), room + 1.6 * size
        for it, letter in runs:
            draw.text((x, foot), letter, font=it, fill=255, anchor="ls")
            x += it.getlength(letter) + gap
        if turn:
            return self.stamp(mask.rotate(90, expand=True), at[0] * self.fine - foot, at[1] * self.fine - (mask.width - room))
        left = at[0] * self.fine - {"left": 0, "middle": 0.5 * long, "right": long}[align]
        return self.stamp(mask, left - room, at[1] * self.fine - foot)

    def carved(self, mask, apart, angle):
        """Large letters as an engraver cuts them: a rim, and fine lines inside."""
        inner = smooth(blur(mask, 0.22 * self.fine), 0.80, 0.97)
        hatch = self.lines(self.waves(apart, angle, 0.0, 10.0), 0.52 * apart)
        return np.maximum(mask * (1 - inner), inner * (0.25 + 0.75 * hatch))

    def stroke(self, points, wide):
        """A line of ink through places, drawn with a pen."""
        fine = 3
        xs, ys = [it[0] for it in points], [it[1] for it in points]
        left, top = min(xs) - 1, min(ys) - 1
        size = (int((max(xs) - left + 1) * self.fine) * fine, int((max(ys) - top + 1) * self.fine) * fine)
        mask = Image.new("L", size, 0)
        places = [((x - left) * self.fine * fine, (y - top) * self.fine * fine) for x, y in points]
        ImageDraw.Draw(mask).line(places, fill=255, width=max(int(wide * self.fine * fine), 1), joint="curve")
        mask = mask.resize((size[0] // fine, size[1] // fine), Image.LANCZOS)
        return self.stamp(mask, left * self.fine, top * self.fine)


def lit(rgb):
    return (0.30 * rgb[..., 0] + 0.59 * rgb[..., 1] + 0.11 * rgb[..., 2]) / 255


def stretched(light, inside, low, high, bend):
    """From black to white between the darkest and the lightest that there is inside."""
    dark, bright = np.percentile(light[inside > 0.5], [low, high])
    return np.clip((light - dark) / (bright - dark), 0, 1) ** bend


def engraved(tone, apart, cuts, bend, rim):
    """A picture as an engraver cuts it: lines that swell where it is dark and follow its
    shapes, more of them across where it is darker still, and a line around every edge.
    Each cut is its angle, how dark it begins, how fast it swells, how much of the paper it
    takes at most, and how far it sways."""
    high, wide = tone.shape
    y, x = np.mgrid[0:high, 0:wide].astype(np.float32)
    dark, soft = 1 - blur(tone, 0.6), blur(tone, 2.2 * apart)
    paper = np.ones_like(tone)
    for angle, begins, swells, most, sway in cuts:
        turn = np.radians(angle)
        across, along = x * np.sin(turn) + y * np.cos(turn), x * np.cos(turn) - y * np.sin(turn)
        field = across / apart + bend * soft + sway * np.sin(along / (9.0 * apart) + 3.0 * soft)
        half = 0.5 * apart * np.clip((dark - begins) * swells, 0, most)
        down, right = np.gradient(field)
        far = np.abs(field - np.round(field)) / np.maximum(np.hypot(right, down), 1e-6)
        paper *= 1 - covered(far, half)
    down, right = np.gradient(blur(tone, 1.3))
    return np.maximum(1 - paper, rim * smooth(np.hypot(right, down), 0.035, 0.11))


def head(value, mirrored, size):
    """Somebody's head in so many pixels, (width, height): how light it is, and where it is."""
    picture = Image.open(SOURCES / f"head-{value}.jpg").convert("RGB")
    if mirrored:
        picture = picture.transpose(Image.FLIP_LEFT_RIGHT)
    rgb = np.asarray(picture.resize(size, Image.LANCZOS)).astype(np.float32)
    solid = 1 - smooth(rgb[..., 2] - rgb[..., 0], 8, 30)
    # Clouds are no sky by their colour, but they do not touch anybody: only what hangs
    # together with the middle of the picture is the head.
    small = resized(solid, (size[0] // 4, size[1] // 4), Image.BOX) > 0.5
    reached, open_ = np.zeros_like(small), [(small.shape[0] // 2, small.shape[1] // 2)]
    while open_:
        row, column = open_.pop()
        if 0 <= row < small.shape[0] and 0 <= column < small.shape[1] and small[row, column] and not reached[row, column]:
            reached[row, column] = True
            open_ += [(row + 1, column), (row - 1, column), (row, column + 1), (row, column - 1)]
    there = solid * smooth(blur(resized(reached.astype(np.float32), size, Image.BICUBIC), 3), 0.3, 0.6)
    return stretched(lit(rgb), there, 1, 99.5, 0.72), there


def view(value, part, size):
    """A place on the island in so many pixels: how light it is, with a sky that is nearly
    empty and a land whose shapes stand out."""
    picture = Image.open(SOURCES / f"view-{value}.jpg").convert("RGB")
    left, top, right = part[0] * picture.width, part[1] * picture.height, part[2] * picture.width
    bottom = min(top + (right - left) * size[1] / size[0], picture.height)
    rgb = np.asarray(picture.crop((int(left), int(top), int(right), int(bottom))).resize(size, Image.LANCZOS)).astype(np.float32)
    light = lit(rgb)
    sky = smooth(rgb[..., 2] - rgb[..., 0], 18, 60) * smooth(light, 0.25, 0.5)
    # What is far and what is near get the same share of black and white.
    wide = blur(light, 0.06 * size[0])
    land = np.clip(0.60 + 2.1 * (light - wide) + 0.36 * (wide - np.median(wide)), 0, 1)
    land = stretched(land, 1 - sky, 2, 98, 1.0)
    # Most of the land is cut with single lines: only its shadows are crossed.
    usual = np.median(land[sky < 0.5])
    land = land ** np.clip(np.log(0.64) / np.log(max(usual, 0.05)), 0.3, 1.2)
    above = 0.90 + 0.10 * smooth(light, 0.3, 0.8) - 0.07 * np.linspace(0, 1, size[1], dtype=np.float32)[:, None] ** 2
    return land * (1 - sky) + np.clip(above, 0, 1) * sky


def paper(sheet, rng):
    """The sheet before anything is printed on it: not quite even, with a few fibres."""
    grain = rng.normal(0, 1, (sheet.high, sheet.wide)).astype(np.float32)
    uneven = 0.010 * blur(grain, 1.2) * 2.4 + 0.012 * (clouds(rng, (sheet.wide, sheet.high), 3.5 * sheet.fine) - 0.5)
    sheet.rgb *= 1 + uneven[..., None]


def ground(sheet, inks, window, front):
    """The pale colours and fine lines that everything else is printed on. Where the
    watermark is, there is next to nothing."""
    main, _, second, third = inks
    long = sheet.long
    printed = sheet.box(2.3, 2.3, long - 2.3, HIGH - 2.3, 0.8) * (1 - 0.86 * window)
    # The colours run into each other from left to right.
    share = sheet.x / long if front else 1 - sheet.x / long
    first, last = smooth(share, 0.50, 0.02), smooth(share, 0.55, 0.98)
    sheet.ink(printed * first, second, 0.30)
    sheet.ink(printed * last, third, 0.26)
    sheet.ink(printed * (1 - 0.6 * first - 0.6 * last), main, 0.22)
    turn = 1 if front else -1
    sheet.ink(printed * sheet.lines(sheet.waves(sheet.apart, 0, 0.9, 13.0, twist=1.3), 0.11), main, 0.50)
    sheet.ink(printed * sheet.lines(sheet.waves(2 * sheet.apart, 33 * turn, 1.1, 17.0, 1.0), 0.11), second, 0.60)
    sheet.ink(printed * sheet.lines(sheet.waves(2 * sheet.apart, -33 * turn, 1.1, 17.0, 2.0), 0.11), third, 0.50)
    return printed


def edges(sheet, inks):
    """A cord of lines along the upper and the lower edge, and a hairline around all of it."""
    main, deep = inks[0], inks[1]
    long = sheet.long
    for top in (2.3, HIGH - 4.5):
        band = sheet.braid(top, top + 2.2, 3, 4.4, 0.10) * sheet.box(2.3, 0, long - 2.3, HIGH)
        sheet.ink(sheet.box(2.3, top, long - 2.3, top + 2.2), main, 0.22)
        sheet.ink(band, deep, 0.85)
    frame = sheet.box(2.3, 2.3, long - 2.3, HIGH - 2.3, 0.8) - sheet.box(2.42, 2.42, long - 2.42, HIGH - 2.42, 0.7)
    sheet.ink(frame, deep, 0.8)


def numeral(value):
    return f"{value}{SIGN}"


def small_print(sheet, words, cap, left, right, foot, colour, strength=0.85):
    """One line of letters so small that they look like a rule."""
    line = (words + "  ") * 60
    mask = sheet.text(line, HEAVY, cap, (left, foot), track=0.08)
    sheet.ink(mask * sheet.box(left, 0, right, HIGH), colour, strength)


def thread(sheet, x, front, deep):
    """The strip of metal in the paper. On the front it comes to the surface in windows."""
    across = np.abs(sheet.x - x)
    strip = smooth(0.72 - across, 0, 0.1)
    if not front:
        return sheet.ink(strip, (0.80, 0.79, 0.77), 0.30)
    part = (sheet.y - 3.4) / 8.6
    part -= np.floor(part)
    shows = smooth(part, 0.0, 0.03) * smooth(-part, -0.50, -0.47)
    sheet.ink(strip * (1 - shows), (0.80, 0.79, 0.77), 0.34)
    shine = 0.58 + 0.34 * np.exp(-((across - 0.12) / 0.26) ** 2) + 0.05 * np.sin(TAU * sheet.y / 1.1)
    sheet.paint(strip * shows, (0.90, 0.91, 0.93))
    sheet.ink(strip * shows, (0.66, 0.68, 0.72), np.clip(1.25 - shine, 0, 1))
    letters_ = sheet.text((f"NIRWANA {SIGN} ") * 12, HEAVY, 0.62, (x + 0.33, HIGH - 2.6), turn=90)
    sheet.ink(letters_ * strip * shows, deep, 0.75)


def lotus(sheet, middle, reach, inks):
    """The seal of the bank: a lotus of eight and eight leaves in ink that changes from gold
    to green, with the sign for money in its heart."""
    main, deep = inks[0], inks[1]
    x, y = sheet.x - middle[0], sheet.y - middle[1]
    far, turn = np.hypot(x, y), np.arctan2(y, x)
    leaves = lambda size, shift: far - size * (0.56 + 0.44 * (1 - np.abs(np.sin(4 * (turn + shift)))) ** 0.85)
    outer, inner, heart = leaves(reach, 0.0), leaves(0.66 * reach, np.pi / 8), far - 0.30 * reach
    filled = smooth(-outer, -0.06, 0.06)
    change = smooth(x + y, -reach, reach)
    gold, green = np.array([0.80, 0.62, 0.20], np.float32), np.array([0.36, 0.56, 0.30], np.float32)
    colour = gold * (1 - change[..., None]) + green * change[..., None]
    gleam = 0.82 + 0.18 * np.cos(9 * turn + 2.2 * far)
    cover = filled[..., None] * 0.92
    sheet.rgb = sheet.rgb * (1 - cover) + colour * gleam[..., None] * cover
    rims = np.maximum(sheet.curve(outer, 0.16), np.maximum(sheet.curve(inner, 0.12), sheet.curve(heart, 0.14)))
    veins = sheet.curve(np.abs(np.sin(8 * turn)) * far / 8, 0.07) * smooth(far, 0.36 * reach, 0.5 * reach) * filled
    sheet.ink(np.maximum(rims, 0.6 * veins) * smooth(-outer, -0.2, 0.0), deep, 0.9)
    sheet.paint(smooth(-heart, -0.05, 0.05) * 0.9, PAPER * 0.98)
    sheet.ink(sheet.curve(heart, 0.14), deep, 0.9)
    sheet.ink(sheet.text(SIGN, HEAVY, 0.30 * reach, (middle[0], middle[1] + 0.15 * reach), align="middle"), main, 0.95)


def signature(sheet, left, foot, wide, rng):
    """What somebody writes a hundred times a day: a tall first letter, then loops that lean
    to the right and get smaller as the hand hurries on, some of them taller or below the
    line, and a stroke under all of it."""
    loops = 7 + int(3 * rng.random())
    share = np.linspace(0, 1, 90 * loops)
    # How high each loop is: the first one most, and one or two more than their neighbours.
    sizes = 0.9 + 0.5 * rng.random(loops + 1)
    sizes[0], sizes[2 + int(3 * rng.random())], sizes[-2] = 3.6, 2.6, 1.9
    deep = np.zeros(loops + 1)
    deep[3 + int(3 * rng.random())] = 1.5
    which = np.minimum((share * loops).astype(int), loops - 1)
    part = share * loops - which
    ease = part * part * (3 - 2 * part)
    tall = (sizes[which] * (1 - ease) + sizes[which + 1] * ease) * (1 - 0.35 * share)
    below = deep[which] * (1 - ease) + deep[which + 1] * ease
    angle = TAU * loops * share
    # The pen goes around and forward at once, so every round is a loop, and all of it leans.
    up = tall * (0.5 - 0.5 * np.cos(angle)) - below * (0.5 + 0.5 * np.cos(angle)) * (below > 0.1)
    x = left + 0.80 * wide * share + 0.42 * tall * np.sin(angle) + 0.40 * up
    cover = sheet.stroke(list(zip(x, foot - up)), 0.15)
    tail = np.linspace(0, 1, 60)
    under = list(zip(left + wide * (1.0 - 0.96 * tail), foot + 0.9 - 0.5 * tail + 0.3 * np.sin(5 * tail + 6 * rng.random())))
    return np.maximum(cover, sheet.stroke(under, 0.13))


def marks(sheet, count, deep):
    """Short thick lines at both ends, which fingers can count."""
    for x in (2.9, sheet.long - 4.3):
        for index in range(count):
            y = 0.5 * HIGH - 0.75 * (count - 1) + 1.5 * index
            sheet.ink(sheet.box(x, y - 0.28, x + 1.4, y + 0.28, 0.2), deep, 0.9)


def medal(sheet, middle, reach, value, inks):
    """A small dark rosette with the number left white in it."""
    main, deep = inks[0], inks[1]
    far = np.hypot(sheet.x - middle[0], sheet.y - middle[1])
    turn = np.arctan2(sheet.y - middle[1], sheet.x - middle[0])
    disc = smooth(-(far - reach * (1 + 0.035 * np.cos(16 * turn))), -0.08, 0.08)
    sheet.ink(disc, deep, 0.88)
    rings = sheet.rosette(middle, 0.56 * reach, 0.97 * reach, 16, 2, 0.06, sheet.apart, 0.12) * disc
    sheet.paint(rings * 0.55, tuple(0.5 * (np.asarray(main) + PAPER)))
    cap = 0.62 * reach if value >= 100 else 0.78 * reach if value >= 10 else 0.95 * reach
    number = sheet.text(str(value), TALL, cap, (middle[0], middle[1] + 0.5 * cap), align="middle")
    sheet.paint(number, PAPER)


def latent(sheet, left, top, right, bottom, value, inks):
    """A field of fine lines in which the number is cut the other way: it shows when the note is tilted."""
    main, deep = inks[0], inks[1]
    inside = sheet.box(left, top, right, bottom, 0.3)
    cap = 0.62 * (bottom - top)
    number = sheet.text(str(value), TALL, cap, (0.5 * (left + right), 0.5 * (top + bottom) + 0.5 * cap), align="middle")
    upright = sheet.lines(sheet.waves(sheet.apart, 90, 0, 9.0), 0.26)
    level = sheet.lines(sheet.waves(sheet.apart, 0, 0, 9.0), 0.26)
    sheet.ink(inside, main, 0.25)
    sheet.ink(inside * (upright * (1 - number) + level * number), deep, 0.8)
    sheet.ink(inside - sheet.box(left + 0.14, top + 0.14, right - 0.14, bottom - 0.14, 0.2), deep, 0.9)


def front(note, fine, rng):
    value, long, words, name, looks_right, _, _, _, serial = note
    inks = INKS[value]
    main, deep, second, third = inks
    sheet = Sheet(long, fine)
    paper(sheet, rng)
    # From left to right: the watermark, the words with the seal, the head, the numbers.
    column = 0.17 * long
    window = sheet.box(4.6, 14.2, 4.6 + column, 50.0, 4.0, 1.6)
    high = 57.5
    wide = 0.8 * high
    face_left = long - 20.5 - wide
    middle = (4.6 + column + 3.2, face_left + 1.0)
    printed = ground(sheet, inks, window, True)

    # Rings of lines behind the head, in the corner behind the number, and around the seal.
    centre = (face_left + 0.5 * wide, 30.0)
    sheet.ink(printed * sheet.rays(centre, 220, 9.0, 46.0, 0.09), second, 0.55)
    sheet.ink(printed * sheet.rosette(centre, 22.0, 33.0, 14, 2, 0.085, sheet.apart, 0.085), main, 0.55)
    corner = (long - 11.5, HIGH - 12.5)
    sheet.ink(printed * sheet.rosette(corner, 3.0, 13.5, 12, 3, 0.10, sheet.apart, 0.085), third, 0.75)
    seal = (middle[0] + 7.6, 30.2)
    sheet.ink(printed * sheet.rosette(seal, 7.2, 10.6, 18, 2, 0.07, sheet.apart, 0.085), main, 0.7)
    edges(sheet, inks)

    # The watermark: his head once more, as a shadow in the paper, and the number below it.
    ghost, there = head(value, not looks_right, (round(0.74 * column * fine), round(0.925 * column * fine)))
    shadow = sheet.stamp(Image.fromarray((blur((1 - ghost) * there, 0.25 * fine) * 255).astype(np.uint8)), (4.6 + 0.13 * column) * fine, 17.5 * fine)
    sheet.ink(shadow * window, (0.74, 0.72, 0.68), 0.42)
    sheet.paint(blur(sheet.text(str(value), HEAVY, 3.0, (4.6 + 0.5 * column, 47.2), align="middle"), 0.12 * fine) * 0.75, PAPER)

    thread(sheet, middle[0] + 0.63 * (middle[1] - middle[0]), True, deep)

    # The head.
    size = (round(wide * fine), round(high * fine))
    tone, there = head(value, looks_right, size)
    # Below the collar it fades away, the shoulders first.
    rows, columns = np.mgrid[0 : size[1], 0 : size[0]].astype(np.float32)
    there = there * smooth(-np.hypot((columns / size[0] - 0.5) / 0.62, (rows / size[1] - 0.40) / 0.60), -1.0, -0.78)
    cuts = [(8, 0.10, 1.25, 0.80, 0.25), (62, 0.42, 1.5, 0.75, 0.2), (-48, 0.66, 2.2, 0.8, 0.0)]
    cut = engraved(tone * there + (1 - there), 8.0, cuts, 1.6, 1.0) * smooth(there, 0.2, 0.8)
    as_ink = lambda numbers: sheet.stamp(Image.fromarray((np.clip(numbers, 0, 1) * 255).astype(np.uint8)), face_left * fine, 3.6 * fine)
    sheet.paint(as_ink(blur(there, 0.5 * fine)) * 0.80, PAPER * (0.55 + 0.45 * np.asarray(second, np.float32)) ** 0.25)
    sheet.ink(as_ink(cut), tuple(0.45 * np.asarray(deep) + 0.55 * np.asarray(BLACK)), 0.96)
    sheet.ink(sheet.text(name, HEAVY, 0.92, (face_left + 0.5 * wide, HIGH - 5.05), track=0.12, align="middle"), deep, 0.9)

    # The name of the bank, what the note is worth, and that one may pay with it.
    room = middle[1] - middle[0]
    title = "BANK NIRWANA"
    cap = sheet.fits(title, HEAVY, 3.6, 0.10, room)
    sheet.ink(sheet.text(title, HEAVY, cap, (middle[0], 5.6 + cap), track=0.10), deep, 0.97)
    lower = sheet.fits(words, HEAVY, 1.95, 0.06, room)
    sheet.ink(sheet.text(words, HEAVY, lower, (middle[0], 11.6 + lower), track=0.06), main, 0.97)
    small_print(sheet, f"BANK NIRWANA {words}", 0.50, middle[0], middle[1], 15.4, deep)
    legal = sheet.fits("ALAT PEMBAYARAN YANG SAH", PLAIN, 0.95, 0.08, 0.62 * room)
    sheet.ink(sheet.text("ALAT PEMBAYARAN YANG SAH", PLAIN, legal, (middle[0], 17.4), track=0.08), deep, 0.9)
    sheet.ink(sheet.text("DI SELURUH PULAU NIRWANA", PLAIN, legal, (middle[0], 17.4 + 1.6 * legal), track=0.08), deep, 0.9)

    lotus(sheet, seal, 6.4, inks)

    # Who signs for it.
    dice = np.random.default_rng(11)
    for index, office in enumerate(("KETUA DEWAN BANK", "BENDAHARA")):
        left = middle[0] + index * 0.5 * room
        sheet.ink(signature(sheet, left + 0.5, 46.0, 0.36 * room, dice), (0.10, 0.12, 0.30), 0.92)
        sheet.ink(sheet.text(office, PLAIN, 0.72, (left, 49.4), track=0.06), deep, 0.9)
    latent(sheet, middle[0], 52.0, middle[0] + min(15.0, 0.46 * room), 59.6, value, inks)
    sheet.ink(sheet.text("SERI 2021", HEAVY, 0.85, (middle[0] + min(15.0, 0.46 * room) + 1.6, 59.6), track=0.1), deep, 0.9)
    small_print(sheet, f"{words} ", 0.50, middle[0] + min(15.0, 0.46 * room) + 1.6, middle[1], 57.0, main)

    # The number: large and plain above the watermark, larger and carved at the lower right, and
    # small in a medal at the upper right.
    sheet.ink(sheet.text(numeral(value), TALL, 6.2, (5.0, 12.0)), deep, 0.97)
    big = 8.6 if value >= 100 else 9.6
    carved = sheet.carved(sheet.text(numeral(value), TALL, big, (long - 4.4, HIGH - 6.6), align="right"), sheet.apart, 20)
    sheet.paint(blur(sheet.text(numeral(value), TALL, big, (long - 4.4, HIGH - 6.6), align="right"), 0.3 * fine) * 0.75, PAPER)
    sheet.ink(carved, deep, 0.97)
    medal(sheet, (long - 9.6, 10.4), 5.4, value, inks)

    # Its number, once lying and once standing.
    sheet.ink(sheet.text(serial, MONO, 2.05, (5.2, 55.4), track=0.04), BLACK, 0.93)
    sheet.ink(sheet.text(serial, MONO, 1.75, (long - 5.0, HIGH - 24.0), track=0.04, turn=90), (0.70, 0.12, 0.12), 0.93)
    sheet.ink(sheet.text("NIRWANA", HEAVY, 0.8, (5.2, 58.6), track=0.3), deep, 0.85)
    marks(sheet, 1 + NOTES.index(note) % 4, deep)
    return sheet


def back(note, fine, rng):
    value, long, words, _, looks_right, shows, part, _, _ = note
    inks = INKS[value]
    main, deep, second, third = inks
    sheet = Sheet(long, fine)
    paper(sheet, rng)
    column = 0.17 * long
    window = sheet.box(long - 4.6 - column, 14.2, long - 4.6, 50.0, 4.0, 1.6)
    printed = ground(sheet, inks, window, False)
    band = (long - 4.6 - column - 10.2, long - 4.6 - column - 3.4)
    scene = (8.6, 10.2, band[0] - 2.4, 55.6)

    sheet.ink(printed * sheet.rosette((long - 11.5, HIGH - 11.5), 3.0, 12.5, 12, 3, 0.10, sheet.apart, 0.085), third, 0.75)
    edges(sheet, inks)

    # The cloth of the island, as a strip from top to bottom.
    line, leaf = sheet.kawung(band[0], 4.5, band[1], HIGH - 4.5, 0.5 * (band[1] - band[0]))
    strip = sheet.box(band[0], 4.5, band[1], HIGH - 4.5)
    sheet.paint(strip * 0.55, PAPER)
    sheet.ink(strip, second, 0.42)
    sheet.ink(leaf, main, 0.40)
    sheet.ink(line, deep, 0.85)
    sheet.ink(strip - sheet.box(band[0] + 0.16, 4.66, band[1] - 0.16, HIGH - 4.66), deep, 0.9)

    ghost, there = head(value, looks_right, (round(0.74 * column * fine), round(0.925 * column * fine)))
    shadow = sheet.stamp(Image.fromarray((blur((1 - ghost) * there, 0.25 * fine) * 255).astype(np.uint8)), (long - 4.6 - 0.87 * column) * fine, 17.5 * fine)
    sheet.ink(shadow * window, (0.74, 0.72, 0.68), 0.42)
    sheet.paint(blur(sheet.text(str(value), HEAVY, 3.0, (long - 4.6 - 0.5 * column, 47.2), align="middle"), 0.12 * fine) * 0.75, PAPER)
    # The strip lies where it does on the front: between the watermark and the head.
    words_left, words_right = 4.6 + column + 3.2, long - 20.5 - 0.8 * 57.5 + 1.0
    thread(sheet, long - words_left - 0.63 * (words_right - words_left), False, deep)

    # The island.
    size = (round((scene[2] - scene[0]) * fine), round((scene[3] - scene[1]) * fine))
    tone = view(value, part, size)
    cuts = [(0, 0.05, 1.3, 0.82, 0.3), (58, 0.45, 1.5, 0.75, 0.0), (-52, 0.68, 2.0, 0.8, 0.0)]
    cut = engraved(tone, 8.0, cuts, 1.2, 0.8)
    place = lambda numbers: sheet.stamp(Image.fromarray((np.clip(numbers, 0, 1) * 255).astype(np.uint8)), scene[0] * fine, scene[1] * fine)
    fades = sheet.box(scene[0] + 2.5, scene[1] + 2.5, scene[2] - 2.5, scene[3] - 2.5, 6.0, 2.6)
    sheet.paint(fades * 0.72, PAPER * (0.55 + 0.45 * np.asarray(second, np.float32)) ** 0.25)
    sheet.ink(place(cut) * fades, tuple(0.55 * np.asarray(deep) + 0.45 * np.asarray(BLACK)), 0.96)
    sheet.ink(sheet.text(shows, HEAVY, 0.9, (scene[2] - 2.0, 57.2), track=0.12, align="right"), deep, 0.9)

    cap = sheet.fits("BANK NIRWANA", HEAVY, 3.1, 0.10, 0.6 * (scene[2] - scene[0]))
    sheet.ink(sheet.text("BANK NIRWANA", HEAVY, cap, (8.6, 5.4 + cap), track=0.10), deep, 0.97)
    lower = sheet.fits(words, HEAVY, 1.9, 0.06, scene[2] - 18.0)
    sheet.ink(sheet.text(words, HEAVY, lower, (16.5, HIGH - 5.3), track=0.06), main, 0.97)
    small_print(sheet, "PERCETAKAN UANG NIRWANA", 0.50, 16.5, scene[2], HIGH - 7.9, deep)
    medal(sheet, (9.8, HIGH - 9.6), 5.0, value, inks)

    sheet.ink(sheet.text(numeral(value), TALL, 6.2, (long - 5.0, 12.0), align="right"), deep, 0.97)
    big = 7.0
    number = sheet.text(numeral(value), TALL, big, (long - 4.6, HIGH - 5.4), align="right")
    sheet.paint(blur(number, 0.3 * fine) * 0.75, PAPER)
    sheet.ink(sheet.carved(number, sheet.apart, -20), deep, 0.97)
    marks(sheet, 1 + NOTES.index(note) % 4, deep)
    return sheet


def worn(rgb, amount, fine, rng, mirrored):
    """The same sheet after many hands: folded, a little dirty, and paler where it was folded."""
    high, wide, _ = rgb.shape
    rows, columns = np.mgrid[0:high, 0:wide]
    x, y = (columns / fine).astype(np.float32), (rows / fine).astype(np.float32)
    long = wide / fine
    if mirrored:
        x = long - x
    size = (wide, high)
    spots = lambda grain: clouds(rng, size, grain * fine)[:, ::-1] if mirrored else clouds(rng, size, grain * fine)
    grime = np.array([0.52, 0.44, 0.32], np.float32)
    # In the middle, at the quarters, and once along.
    for place, upright, strong in ((0.5 * long, True, 1.0), (0.25 * long, True, 0.45), (0.76 * long, True, 0.55), (0.5 * HIGH, False, 0.5)):
        strong *= min(1.0, 0.35 + amount)
        wobble = 0.5 * (spots(14) - 0.5)
        far = (x if upright else y) - place - wobble
        crease, around = np.exp(-((far / 0.16) ** 2)), np.exp(-((far / 1.0) ** 2))
        ragged = 0.55 + 0.45 * spots(2.5)
        rgb += (PAPER * 0.97 - rgb) * (0.42 * strong * around * ragged)[..., None]
        rgb *= 1 - (0.20 * strong * crease * ragged)[..., None] * (1 - grime)
        rgb *= 1 + (0.035 * strong * np.tanh(far / 1.3) * np.exp(-((far / 7.0) ** 2)))[..., None]
    # Dirt from fingers, most of it at the edges and in the corners.
    edge = np.minimum(np.minimum(x, long - x), np.minimum(y, HIGH - y))
    corner = np.exp(-np.hypot(np.minimum(x, long - x), np.minimum(y, HIGH - y)) / 7.0)
    dirt = amount * (0.07 * spots(9) + 0.10 * spots(22) * spots(5) + (0.16 * np.exp(-edge / 2.2) + 0.2 * corner) * (0.35 + 0.65 * spots(4)))
    rgb *= 1 - dirt[..., None] * (1 - grime)
    specks = smooth(blur(rng.random((high, wide)).astype(np.float32), 0.8), 0.535, 0.56)
    rgb *= 1 - (0.25 * amount * specks * spots(6))[..., None] * (1 - grime * 0.8)
    # Small creases that run anywhere.
    for _ in range(int(2 + 9 * amount)):
        turn, at, reach = rng.random() * np.pi, (rng.random() * long, rng.random() * HIGH), 5 + 18 * rng.random()
        far = (x - at[0]) * np.sin(turn) - (y - at[1]) * np.cos(turn)
        along = (x - at[0]) * np.cos(turn) + (y - at[1]) * np.sin(turn)
        fold = np.tanh(far / 0.22) * np.exp(-((far / 0.9) ** 2)) * np.exp(-((along / reach) ** 2))
        rgb *= 1 + (0.045 * amount * fold)[..., None]
        rgb += (PAPER * 0.96 - rgb) * (0.22 * amount * np.exp(-((far / 0.2) ** 2)) * np.exp(-((along / reach) ** 2)))[..., None]
    # All of it yellows, and loses some of its black.
    rgb *= 1 - amount * (1 - np.array([0.975, 0.955, 0.895], np.float32))
    return rgb + (PAPER * 0.80 - rgb) * 0.07 * amount


def finished(sheet, amount, rng, mirrored):
    rgb = np.clip(worn(sheet.rgb, amount, sheet.fine, rng, mirrored), 0, 1)
    picture = Image.fromarray((rgb * 255 + 0.5).astype(np.uint8), "RGB")
    return picture.resize((sheet.wide // 2, sheet.high // 2), Image.LANCZOS)


def measures(long):
    """How many pixels a millimetre of a note has on its page, and its width and height there."""
    fine = min((SIDE - 2 * SPARE) / long, (SIDE // 2 - 2 * SPARE) / HIGH)
    return fine, round(long * fine), round(HIGH * fine)


def page(note):
    """Both sides of a note on a page. Around each, its own edge goes on up to the middle."""
    value, long, wear = note[0], note[1], note[7]
    fine, wide, high = measures(long)
    sides = []
    for draw, mirrored in ((front, False), (back, True)):
        rng = np.random.default_rng(1000 * value + mirrored)
        sheet = draw(note, 2 * wide / long, rng)
        side = finished(sheet, wear, np.random.default_rng(77 + value), mirrored).resize((wide, high), Image.LANCZOS)
        sides.append(side)
    whole = Image.new("RGB", (SIDE, SIDE))
    left, top = (SIDE - wide) // 2, (SIDE // 2 - high) // 2
    for index, side in enumerate(sides):
        pixels = np.asarray(side)
        room = ((top, SIDE // 2 - high - top), (left, SIDE - wide - left), (0, 0))
        whole.paste(Image.fromarray(np.pad(pixels, room, mode="edge")), (0, index * SIDE // 2))
    return whole, sides


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    only = [int(it) for it in sys.argv[2:]]
    shown = []
    for number, note in enumerate(NOTES, 1):
        if only and note[0] not in only:
            continue
        whole, sides = page(note)
        whole.save(OUT / f"notes-{number}.jpg", quality=95, subsampling=0, optimize=True)
        shown.append(sides)
        print(f"notes-{number}: {note[0]}{'K'}, {sides[0].width} x {sides[0].height}")
    if len(sys.argv) > 1 and sys.argv[1] != "-":
        # All of them on a dark table, as large as they are next to each other.
        gap, fine = 28, measures(NOTES[-1][1])[0]
        high = round(HIGH * fine)
        table = Image.new("RGB", (2 * SIDE + 3 * gap, gap + len(shown) * (high + gap)), (38, 44, 40))
        for row, sides in enumerate(shown):
            for index, side in enumerate(sides):
                wide = round(side.width * high / side.height)
                table.paste(side.resize((wide, high), Image.LANCZOS), (gap + index * (SIDE + gap), gap + row * (high + gap)))
        folder = Path(sys.argv[1])
        folder.mkdir(parents=True, exist_ok=True)
        table.save(folder / "notes.png")


if __name__ == "__main__":
    main()
