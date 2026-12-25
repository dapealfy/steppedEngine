#!/usr/bin/env python3
"""Draws the name of the game, STEPPED, as a sticker: the letters are windows on one sunrise.

    python3 scripts/story/logo.py              all files, in about a minute
    python3 scripts/story/logo.py --check      only puts the files together again and compares

It writes the layers into assets/story/logo, all of the same size, with straight alpha:

    border.png    the white border, and black where the plate lies on it
    sky.png       the sunrise, which goes on a quarter of the word further to both sides, so that it can drift
    clouds.png    the nearer clouds, just as wide
    figures.png   sea, mountain, hills, terraces and the black figures; these stay where the letters are
    plate.png     the black plate with holes in the shape of the letters
    letters.png   the letters in white, as a mask
    layers.json   where everything lies in them, and how they go together
    stepped.png   the finished logo, straight, on nothing
    stepped-dark.jpg   the same, tilted, on a dark blue evening

Everything is drawn from numbers in the folder `sticker`: no typeface, no photograph. Needs numpy only (and
`sips` of macOS for the one JPEG)."""

import argparse
import json
import sys
from pathlib import Path

import numpy as np

from sticker import land, letters, sunset
from sticker.draw import colour, coverage, edge, mix, over, smooth
from sticker.evening import evening
from sticker.files import read_png, write_jpg, write_png
from sticker.sheet import Sheet

OUT = Path(__file__).resolve().parents[2] / "assets/story/logo"
WHITE = ("#fdfcfb", "#e8e5e9")      # the border at its upper and at its lower edge
TILT = -4.0                         # degrees; less than zero is up on the right
LAYERS = ("border", "sky", "clouds", "figures", "plate", "letters")


def tinted(tint, cover):
    """One colour all over, so that no other one shines through at the edges when the layer is drawn smaller."""
    return np.concatenate([np.broadcast_to(tint, (*cover.shape, 3)), cover[..., None]], -1).astype(np.float32)


def spread(picture, steps=3):
    """Gives the empty pixels next to an edge the colour of that edge, and black to all the others."""
    tint, known = picture[..., :3].copy(), picture[..., 3] >= 0.5 / 255
    tint[~known] = 0
    for _ in range(steps):
        total, count = np.zeros_like(tint), np.zeros(known.shape, np.float32)
        for way in ((-1, 0), (1, 0), (0, -1), (0, 1)):
            there = np.roll(known, way, (0, 1))
            total += np.roll(tint, way, (0, 1)) * there[..., None]
            count += there
        fresh = ~known & (count > 0)
        tint[fresh] = total[fresh] / count[fresh][:, None]
        known = known | fresh
    tint[~known] = land.INK
    return np.concatenate([tint, picture[..., 3:]], -1)


def layers(sheet):
    """Every layer as numbers from 0 to 1."""
    bodies = [sheet.pixels(it) for _, _, outlines, _, _ in sheet.placed for it in outlines]
    holes = [sheet.pixels(it) for _, _, _, openings, _ in sheet.placed for it in openings]
    windows = coverage(bodies, sheet.width, sheet.height, holes=holes)
    far = letters.around(sheet.placed, sheet.x, sheet.y, sheet.cap)
    plate, border = letters.plate(far, sheet.cap), letters.border(far, sheet.cap)
    white = mix(colour(WHITE[0]), colour(WHITE[1]), smooth(-0.15, 1.2, sheet.y)[:, None, None])
    # Black begins well under the plate, so that nothing white shines through at the edges of the letters.
    core = edge(far - 0.35 * letters.RIM * sheet.cap)[..., None]
    return {
        "border": np.concatenate([mix(white, land.INK, core), border[..., None]], -1),
        "sky": sunset.sky_layer(sheet),
        "clouds": sunset.cloud_layer(sheet),
        "figures": spread(land.picture(sheet)),
        "plate": tinted(land.INK, plate * (1 - windows)),
        "letters": tinted(1.0, windows),
    }


def cut(sheet):
    """The rectangle in which the picture may be drawn: all of the letters, and nothing beyond the plate."""
    left, right = sheet.left, sheet.left + sheet.wide * sheet.cap
    top, bottom = (sheet.top + it * sheet.cap for it in (-letters.OVER, 1 + letters.OVER))
    return [int(np.floor(left)), int(np.floor(top)), int(np.ceil(right)), int(np.ceil(bottom))]


def stacked(it, rectangle):
    """The finished logo: one layer on the other, the picture only within the rectangle."""
    left, top, right, bottom = rectangle
    window = np.s_[top:bottom, left:right]
    result = it["border"].copy()
    for name in ("sky", "clouds", "figures"):
        result[window] = over(it[name][window], result[window])
    return over(it["plate"], result)


def masked(it):
    """The same in another way, for letters that appear one by one: the picture through the mask of the letters."""
    picture = over(it["figures"], over(it["clouds"], it["sky"]))
    window, border = it["letters"][..., 3:], it["border"]
    ground = mix(border[..., :3], land.INK, np.clip(it["plate"][..., 3:] + window, 0, 1))
    return np.concatenate([mix(ground, picture[..., :3], window), border[..., 3:]], -1)


def described(sheet):
    """What the game has to know about the layers, in pixels from their upper left corner."""
    def across(value):
        return round(float(value * sheet.cap + sheet.left), 1)

    def down(value):
        return round(float(value * sheet.cap + sheet.top), 1)

    def around(reach):
        top, bottom = -letters.OVER - reach, 1 + letters.OVER + letters.FOOT + reach
        return [across(-reach), down(top), across(sheet.wide + reach), down(bottom)]

    def bounds(outlines):
        points = np.concatenate(outlines)
        (left, top), (right, bottom) = points.min(0), points.max(0)
        return [across(left), down(top), across(right), down(bottom)]

    return {
        "size": [sheet.width, sheet.height],
        "rectangles": "left, top, right, bottom",
        "cut": cut(sheet),
        "plate": around(letters.RIM),
        "sticker": around(letters.RIM + letters.BORDER),
        "letters": [{"letter": name, "at": bounds(outlines)} for name, _, outlines, _, _ in sheet.placed],
        "sun": {"at": [across(sunset.SUN[0]), down(sunset.SUN[1])], "radius": round(sunset.DISC * sheet.cap, 1)},
        "horizon": down(sunset.HORIZON),
        "tilt": TILT,
        "ink": [round(float(it) * 255) for it in land.INK],
        "from_below": ["border", "sky", "clouds", "figures", "plate"],
        "how": "Draw them on each other in this order; sky, clouds and figures only within `cut`, which the plate covers on all "
               "sides. Or mix(ink, picture, letters.a) for letters that appear one by one. figures and plate stay together.",
        "drift": {"sky": 0.0006, "clouds": 0.004, "how": "Parts of the width of the layers in a second, to the left or right."},
    }


def check(folder):
    """How far the finished logo is from its layers, put together again in both ways."""
    it = {name: read_png(folder / f"{name}.png") for name in (*LAYERS, "stepped")}
    about = json.loads((folder / "layers.json").read_text())
    assert {picture.shape[1::-1] for picture in it.values()} == {tuple(about["size"])}, "the layers differ in size"
    # With a pixel of room, because the game draws the picture at any size.
    (left, top, right, bottom), room = about["cut"], round(about["size"][0] / 2400)
    around = np.s_[top - room:bottom + room, left - room:right + room, 3]
    assert (it["plate"][around] + it["letters"][around]).min() > 0.99, "the picture looks out from under the plate"
    seen = it["stepped"][..., 3] > 0
    for name, result in (("on each other", stacked(it, about["cut"])), ("through the mask", masked(it))):
        far = np.abs(result - it["stepped"])[seen] * 255
        print(f"put together {name}: {far.max():.0f} of 255 off at most, {far.mean():.2f} on average")
        assert far.max() < 3, "the layers do not fit on each other"
    print(f"all files: {sum(path.stat().st_size for path in folder.iterdir()) / 1e6:.2f} MB")


def main():
    options = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    options.add_argument("--out", type=Path, default=OUT)
    options.add_argument("--scale", type=float, default=1.0, help="smaller for a quick look, together with --out")
    options.add_argument("--check", action="store_true", help="only look at the files that are there")
    options = options.parse_args()
    if not options.check:
        options.out.mkdir(parents=True, exist_ok=True)
        sheet = Sheet(options.scale)
        # What is written has only 256 steps, so the logo is put together from that as well.
        it = {name: np.round(np.clip(picture, 0, 1) * 255) / 255 for name, picture in layers(sheet).items()}
        it["stepped"] = spread(stacked(it, cut(sheet)))
        for name, picture in it.items():
            write_png(options.out / f"{name}.png", picture)
        size = round(2400 * options.scale), round(1350 * options.scale)
        write_jpg(options.out / "stepped-dark.jpg", evening(it["stepped"], TILT, *size))
        (options.out / "layers.json").write_text(json.dumps(described(sheet), indent=2) + "\n")
    check(options.out)


if __name__ == "__main__":
    sys.exit(main())
