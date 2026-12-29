#!/usr/bin/env python3
"""Draws what is written on the helicopters that fly tourists around the island, those of Langit Heli
Tours, an invented firm, as assets/cars/langit.png. It needs Pillow, and Syncopate, which
scripts/banners/kit.py has fetched. The picture is kept in the repository, so it only has to run
again to change it. crates/assets/src/garage/charter.rs knows where on it everything is.

Its alpha says how much of the paint of the helicopter shows: all of it at 255, and at 0 only the
colour that is drawn here."""

import math
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parent.parent.parent
FONT = ROOT / "assets/downloads/fonts/Syncopate-Bold.ttf"
OUT = ROOT / "assets/cars/langit.png"
SIDE = 512
# Everything is drawn this many times larger first, for smooth edges.
FINE = 4
WHITE, INK, GOLD, RED = (240, 241, 239), (30, 33, 39), (222, 160, 42), (190, 26, 24)


def letters(sheet, box, words, ground, ink, high, gap=0.05):
    """Words in the middle of a box, with letters as high as a share of it."""
    x0, y0, x1, y1 = (it * FINE for it in box)
    draw = ImageDraw.Draw(sheet)
    # A margin of the same colour, so that nothing else shines in from afar.
    draw.rectangle((x0 - 4 * FINE, y0 - 4 * FINE, x1 + 4 * FINE, y1 + 4 * FINE), fill=ground)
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
    scale = min((y1 - y0) * high / (low - top), (x1 - x0) * 0.97 / line.width)
    line = line.resize((int(line.width * scale), int(line.height * scale)), Image.LANCZOS)
    at = ((x0 + x1 - line.width) // 2, (y0 + y1 - line.height) // 2)
    sheet.paste(Image.new("RGB", line.size, ink), at, line)


def feathers(sheet, shows, box):
    """The sign of the firm: a wing of three feathers in front of the sun. Around it one sees the paint."""
    x0, y0, x1, y1 = (it * FINE for it in box)
    draw = ImageDraw.Draw(sheet)
    draw.rectangle((x0, y0, x1, y1), fill=WHITE)
    size = x1 - x0
    small = lambda it, r=0.0: 0.46 + (it - 0.5) * 0.86 + r * 0.86
    round_ = lambda cx, cy, r: (x0 + small(cx, -r) * size, y0 + small(cy, -r) * size, x0 + small(cx, r) * size, y0 + small(cy, r) * size)
    solid = Image.new("L", sheet.size, 0)
    ImageDraw.Draw(solid).ellipse(round_(0.66, 0.34, 0.20), fill=255)
    draw.ellipse(round_(0.66, 0.34, 0.20), fill=GOLD)
    for cx, cy, r in [(0.30, 0.10, 0.62), (0.20, 0.17, 0.52), (0.12, 0.25, 0.42)]:
        # Each of them is what one circle leaves of another, and a thin line of paint parts it from the next.
        whole, bite, edge = (Image.new("L", sheet.size, 0) for _ in range(3))
        ImageDraw.Draw(whole).ellipse(round_(cx + 0.16, cy + 0.16, r), fill=255)
        ImageDraw.Draw(edge).ellipse(round_(cx + 0.16, cy + 0.16, r + 0.022), fill=255)
        ImageDraw.Draw(bite).ellipse(round_(cx + 0.055, cy + 0.035, r * 1.06), fill=255)
        inside = Image.new("L", sheet.size, 0)
        ImageDraw.Draw(inside).rectangle((x0, y0, x1, y1), fill=255)
        feather, rim = (ImageChops.multiply(ImageChops.subtract(it, bite), inside) for it in (whole, edge))
        solid = ImageChops.lighter(ImageChops.subtract(solid, rim), feather)
        sheet.paste(Image.new("RGB", sheet.size, WHITE), (0, 0), rim)
    shows.paste(ImageChops.invert(solid).crop((x0, y0, x1 + 1, y1 + 1)), (x0, y0))


def warning(sheet, box):
    """Stripes that keep people away from the rotor at its tail."""
    x0, y0, x1, y1 = (it * FINE for it in box)
    draw = ImageDraw.Draw(sheet)
    draw.rectangle((x0 - 4 * FINE, y0 - 4 * FINE, x1 + 4 * FINE, y1 + 4 * FINE), fill=WHITE)
    band, high = (x1 - x0) / 6, y1 - y0
    own = Image.new("RGB", (x1 - x0, y1 - y0), WHITE)
    pen = ImageDraw.Draw(own)
    for it in range(-2, 7, 2):
        pen.polygon([(it * band, high), ((it + 1) * band, high), ((it + 1) * band + high * 0.6, 0), (it * band + high * 0.6, 0)], fill=RED)
    sheet.paste(own, (x0, y0))


def main():
    sheet = Image.new("RGB", (SIDE * FINE, SIDE * FINE), WHITE)
    # How much of the paint of the helicopter one sees.
    shows = Image.new("L", sheet.size, 0)
    letters(sheet, (8, 8, 504, 88), "LANGIT", WHITE, INK, 0.92, 0.12)
    letters(sheet, (8, 104, 504, 152), "HELI TOURS", WHITE, INK, 0.80, 0.30)
    letters(sheet, (8, 168, 248, 200), "DANGER", RED, WHITE, 0.70, 0.12)
    warning(sheet, (264, 168, 504, 200))
    feathers(sheet, shows, (16, 224, 272, 480))
    draw = ImageDraw.Draw(sheet)
    for index, colour in enumerate((WHITE, INK, GOLD, RED)):
        draw.rectangle([it * FINE for it in (288 + 52 * index, 400, 288 + 52 * index + 51, 480)], fill=colour)
    sheet = sheet.resize((SIDE, SIDE), Image.LANCZOS).convert("RGBA")
    sheet.putalpha(shows.resize((SIDE, SIDE), Image.LANCZOS))
    OUT.parent.mkdir(exist_ok=True)
    sheet.save(OUT, optimize=True)
    # The same on red paint, to look at.
    if (look := ROOT / "target").is_dir():
        red = ImageChops.multiply(sheet.convert("RGB"), Image.new("RGB", sheet.size, (168, 22, 24)))
        Image.composite(red, sheet.convert("RGB"), sheet.getchannel("A")).save(look / "langit-seen.png")
    print(OUT, OUT.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
