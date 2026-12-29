#!/usr/bin/env python3
"""Draws the two words that stand on the screen when it is over with him, assets/endings/died.png and arrested.png:

    scripts/endings/words.py [FOLDER]

They are Anton, the face of the game's titles (crates/app/fonts), but nobody has printed them cleanly: a cut goes
through all of YOU DIED, below which it has slipped aside, and ARRESTED is a stencil whose paint has worn off. White is
where a letter is. The game colours them, and sees the world through them.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[2]
FONT = "crates/app/fonts/Anton-Regular.ttf"
# How large the pictures are, how much is left free around the letters, and how much finer they are drawn at first.
WIDE, HIGH = 2048, 512
RIM = 40
FINER = 3


def noise(shape, grain, seed):
    """Soft noise from 0 to 1 whose spots are about so many pixels wide and high."""
    dice = np.random.default_rng(seed)
    small = dice.random((max(shape[0] // grain[1], 2) + 2, max(shape[1] // grain[0], 2) + 2)).astype(np.float32)
    image = Image.fromarray(small).resize((shape[1], shape[0]), Image.BICUBIC)
    return np.clip(np.asarray(image), 0, 1)


def letters(text, apart, word):
    """The text as a picture that it fills, with so much space between two letters and between two words, as shares of
    how high a letter is. With it where every letter begins and ends."""
    font = ImageFont.truetype(str(ROOT / FONT), 900)
    left, top, right, bottom = font.getbbox("H")
    tall = bottom - top
    places, x = [], 0.0
    for letter in text:
        if letter == " ":
            x += word * tall
            continue
        box = font.getbbox(letter)
        places.append((letter, x - box[0], (x, x + box[2] - box[0])))
        x += box[2] - box[0] + apart * tall
    wide = x - apart * tall
    picture = Image.new("L", (int(wide) + 1, tall + 40), 0)
    draw = ImageDraw.Draw(picture)
    for letter, at, _ in places:
        draw.text((at, 20 - top), letter, font=font, fill=255)
    size = ((WIDE - 2 * RIM) * FINER, (HIGH - 2 * RIM) * FINER)
    scale = min(size[0] / wide, size[1] / tall)
    picture = picture.resize((int(wide * scale), int((tall + 40) * scale)), Image.LANCZOS)
    whole = Image.new("L", (WIDE * FINER, HIGH * FINER), 0)
    corner = ((whole.width - picture.width) // 2, (whole.height - picture.height) // 2)
    whole.paste(picture, corner)
    spans = [(corner[0] + a * scale, corner[0] + b * scale) for _, _, (a, b) in places]
    return np.asarray(whole, np.float32) / 255, spans


def worn(ink, seed, much):
    """Paint that has come off here and there, most of it at its edges."""
    chips = 0.55 * noise(ink.shape, (26, 22), seed) + 0.30 * noise(ink.shape, (9, 9), seed + 1) + 0.15 * noise(ink.shape, (4, 4), seed + 2)
    soft = np.asarray(Image.fromarray((ink * 255).astype(np.uint8)).resize((ink.shape[1] // 12, ink.shape[0] // 12), Image.BOX).resize((ink.shape[1], ink.shape[0]), Image.BICUBIC), np.float32) / 255
    edge = 1 - np.clip(2 * soft - 1, 0, 1)
    stays = chips > much[0] + (much[1] - much[0]) * edge
    # Long scratches from one side to the other.
    lines = noise(ink.shape, (900, 3), seed + 3) * noise(ink.shape, (260, 60), seed + 4)
    return ink * stays * (lines < 0.74)


def cut(ink, rises, thick, slips):
    """A cut from its left to its right, rising so far, and what is below that has slipped to the right and down."""
    high, wide = ink.shape
    x, y = np.meshgrid(np.arange(wide), np.arange(high))
    rough = (noise((1, wide), (30, 1), 11)[0] - 0.5) * 7 * FINER + (noise((1, wide), (8, 1), 12)[0] - 0.5) * 3 * FINER
    line = high * 0.545 - rises * high * (x / wide - 0.5) + rough[None, :]
    lower = np.roll(np.roll(ink, slips[0] * FINER, 1), slips[1] * FINER, 0)
    # It is thickest in its middle and runs out at both ends.
    gap = thick * FINER * (0.35 + 0.65 * np.sin(np.pi * np.clip(x / wide, 0, 1)))
    return np.where(y < line - gap, ink, np.where(y > line + gap, lower, 0))


def finished(ink):
    picture = Image.fromarray((np.clip(ink, 0, 1) * 255).astype(np.uint8)).resize((WIDE, HIGH), Image.LANCZOS)
    points = np.asarray(picture).copy()
    # Nothing is left at its rim, which the game stretches over the rest of the screen.
    points[:2], points[-2:], points[:, :2], points[:, -2:] = 0, 0, 0, 0
    return Image.fromarray(points)


def died():
    ink, _ = letters("YOU DIED", 0.035, 0.24)
    return finished(cut(worn(ink, 3, (0.13, 0.36)), 0.30, 5.0, (15, 5)))


def arrested():
    ink, spans = letters("ARRESTED", 0.045, 0.24)
    ink = ink.copy()
    # Where the bridges of the stencil are in every letter, as a share of its width.
    bridges = {"A": 0.5, "R": 0.54, "E": 0.56, "S": 0.5, "T": 0.5, "D": 0.54}
    tall = ink.shape[0]
    for letter, (left, right) in zip("ARRESTED", spans):
        middle, half = left + bridges[letter] * (right - left), 0.0085 * tall
        ink[:, int(middle - half):int(middle + half)] = 0
    return finished(worn(ink, 21, (0.17, 0.40)))


def main():
    folder = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "assets/endings"
    folder.mkdir(parents=True, exist_ok=True)
    for name, picture in (("died", died()), ("arrested", arrested())):
        picture.save(folder / f"{name}.png", optimize=True)
        print(f"{name}.png  {picture.width} x {picture.height}  {(folder / f'{name}.png').stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
