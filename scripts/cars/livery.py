#!/usr/bin/env python3
"""Draws what is written on the vehicles of the police: the letters, their numbers and the badge,
all of them invented, as assets/cars/police.png. It needs Pillow, and Archivo Black, which
scripts/banners/kit.py has fetched. The picture is kept in the repository, so it only has to run
again to change it. crates/assets/src/garage/police.rs knows where on it everything is."""

import math
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent.parent
FONT = ROOT / "assets/downloads/fonts/ArchivoBlack-Regular.ttf"
OUT = ROOT / "assets/cars/police.png"
SIDE = 1024
# Everything is drawn this many times larger first, for smooth edges.
FINE = 4
# White is the paint of the vehicle itself.
WHITE, NAVY, YELLOW = (255, 255, 255), (15, 29, 68), (246, 190, 24)
BLACK, GOLD = (20, 21, 24), (232, 184, 62)


def letters(sheet, box, words, ground, ink, high, gap=0.05, lean=0.0):
    """Words in the middle of a box, with letters as high as a share of it."""
    x0, y0, x1, y1 = (it * FINE for it in box)
    draw = ImageDraw.Draw(sheet)
    # A margin of the same colour, so that nothing else shines in from afar.
    draw.rectangle((x0 - 6 * FINE, y0 - 6 * FINE, x1 + 6 * FINE, y1 + 6 * FINE), fill=ground)
    tall = int((y1 - y0) * high)
    font = ImageFont.truetype(str(FONT), 400)
    top, low = font.getbbox("H")[1], font.getbbox("H")[3]
    space = gap * (low - top)
    wide = sum(font.getlength(it) for it in words) + space * (len(words) - 1)
    line = Image.new("L", (int(wide) + 8, low + 120), 0)
    pen, at = ImageDraw.Draw(line), 4
    for it in words:
        pen.text((at, 0), it, font=font, fill=255)
        at += font.getlength(it) + space
    line = line.crop((0, top - 6, line.width, low + 6))
    scale = tall / (low - top)
    size = (min(int(line.width * scale), int((x1 - x0) * 0.97)), int(line.height * scale))
    line = line.resize(size, Image.LANCZOS)
    if lean:
        line = line.transform(size, Image.AFFINE, (1, lean, -0.5 * lean * size[1], 0, 1, 0), Image.BICUBIC)
    at = ((x0 + x1 - size[0]) // 2, (y0 + y1 - size[1]) // 2)
    sheet.paste(Image.new("RGB", size, ink), at, line)


def badge(sheet, box, ground):
    """A shield with the sun that rises over the sea, below a star."""
    x0, y0, x1, y1 = (it * FINE for it in box)
    draw = ImageDraw.Draw(sheet)
    draw.rectangle((x0 - 6 * FINE, y0 - 6 * FINE, x1 + 6 * FINE, y1 + 6 * FINE), fill=ground)
    cx, half, tall = 0.5 * (x0 + x1), 0.5 * (x1 - x0), y1 - y0

    def shield(share):
        """Its outline, smaller around its middle by a share."""
        side = [(0.0, 0.055), (0.30, 0.03), (0.62, 0.0), (0.80, 0.055), (0.96, 0.10), (0.985, 0.30), (0.93, 0.52), (0.78, 0.71), (0.50, 0.87), (0.0, 1.0)]
        # Rounded corners, but not at its tip.
        for _ in range(3):
            pairs = list(zip(side, side[1:]))
            cut = [(a[0] + (b[0] - a[0]) * it, a[1] + (b[1] - a[1]) * it) for a, b in pairs for it in (0.25, 0.75)]
            side = [side[0], *cut, side[-1]]
        right = [(x * share, 0.47 + (y - 0.47) * share) for x, y in side]
        return [(cx + x * half, y0 + y * tall) for x, y in right + [(-x, y) for x, y in reversed(right[:-1])]]

    draw.polygon(shield(1.0), fill=GOLD)
    draw.polygon(shield(0.925), fill=NAVY)
    draw.polygon(shield(0.86), fill=GOLD)
    draw.polygon(shield(0.835), fill=NAVY)
    place = lambda x, y: (cx + x * half, y0 + y * tall)
    # The sun with its rays, half above the sea.
    sun, level = place(0.0, 0.60), y0 + 0.60 * tall
    for turn in range(15, 180, 25):
        way = (math.cos(math.radians(turn)), -math.sin(math.radians(turn)))
        aside = (-way[1], way[0])
        tip, foot = 0.60 * half, 0.36 * half
        draw.polygon([(sun[0] + way[0] * foot + s * aside[0] * 0.045 * half, sun[1] + way[1] * foot + s * aside[1] * 0.045 * half) for s in (-1, 1)] + [(sun[0] + way[0] * tip, sun[1] + way[1] * tip)], fill=YELLOW)
    draw.pieslice((sun[0] - 0.30 * half, sun[1] - 0.30 * half, sun[0] + 0.30 * half, sun[1] + 0.30 * half), 180, 360, fill=YELLOW)
    for number, (down, wide) in enumerate([(0.625, 0.62), (0.68, 0.54), (0.735, 0.42)]):
        wave = [place(-wide + 2 * wide * it / 40, down + 0.009 * math.sin(it * 0.9 + number)) for it in range(41)]
        draw.line(wave, fill=WHITE, width=int(0.045 * half), joint="curve")
    star = [place((0.17 if it % 2 == 0 else 0.07) * math.sin(math.pi * it / 5), 0.175 - 0.92 * half / tall * (0.17 if it % 2 == 0 else 0.07) * math.cos(math.pi * it / 5)) for it in range(10)]
    draw.polygon(star, fill=WHITE)


def main():
    sheet = Image.new("RGB", (SIDE * FINE, SIDE * FINE), NAVY)
    letters(sheet, (12, 12, 1012, 172), "POLISI", NAVY, WHITE, 0.74, 0.16)
    letters(sheet, (12, 196, 652, 336), "POLISI", WHITE, NAVY, 0.78, 0.14)
    letters(sheet, (676, 196, 1012, 336), "27", WHITE, NAVY, 0.92, 0.04)
    letters(sheet, (12, 360, 332, 440), "NW 27", NAVY, WHITE, 0.82, 0.04)
    letters(sheet, (356, 360, 676, 460), "27-1204", BLACK, YELLOW, 0.62, 0.05)
    letters(sheet, (700, 360, 1012, 420), "POLISI", BLACK, WHITE, 0.66, 0.16)
    letters(sheet, (12, 484, 332, 564), "NW 31", NAVY, WHITE, 0.82, 0.04)
    letters(sheet, (356, 484, 676, 584), "31-0486", BLACK, YELLOW, 0.62, 0.05)
    letters(sheet, (700, 444, 1012, 524), "NW 05", NAVY, WHITE, 0.82, 0.04)
    badge(sheet, (24, 624, 304, 984), WHITE)
    badge(sheet, (344, 624, 624, 984), NAVY)
    draw = ImageDraw.Draw(sheet)
    for index, colour in enumerate((WHITE, NAVY, YELLOW, BLACK)):
        draw.rectangle([it * FINE for it in (680 + 84 * index, 640, 680 + 84 * index + 83, 720)], fill=colour)
    sheet = sheet.resize((SIDE, SIDE), Image.LANCZOS)
    OUT.parent.mkdir(exist_ok=True)
    sheet.save(OUT, optimize=True)
    print(OUT, OUT.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
