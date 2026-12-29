"""Cuts the cars and the scooter out of the pictures that PLAY_PLATES makes, for the pages of the
workshop on his phone.

    PLAY_PLATES="FOLDER|Lebah=126,148,138" target/release/terrain-studio --screenshot last.png \
        --world island --play --sun 0,55 --eye -1100,+14,1840 --target -1020,+0,1770
    python3 scripts/phone/plates.py FOLDER [SHEET.png]

`NAME-a.png` shows one of them from its side and `NAME-b.png` the same view without it. What
differs between the two is the car, once the second one is as bright as the first: the camera of
the game gets used to what it looks at. Holes in it are closed, as one sees through its windows
what is behind. The result is `assets/bengkel/NAME.png`: the car as large as fits, standing on the
lower edge, and nothing around it. SHEET.png shows all of them on the grey of the phone.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

SIZE = (512, 256)
# How much of that the car may fill, and how much sharper it is cut out than it is kept.
FILLS = (0.94, 0.90)
FINE = 2
# Brightness that differs by more than this, of 255, belongs to the car.
DIFFERS = 12
# Pixels that the edge of the mask grows and shrinks to close gaps as thin as an aerial, and
# how high something has to be to stay: lines on the road that lie flat do not belong to it.
CLOSES = 2
STANDS = 11
# Notches in its outline that are narrower than this are closed: there it was as bright as what
# stands behind it.
NOTCH = 41


def as_bright(first, second, around):
    """The second picture with the brightness of the first, judged where the car is not."""
    out = np.empty_like(second)
    for channel in range(3):
        a, b = first[..., channel][around], second[..., channel][around]
        levels = np.arange(256)
        known = np.bincount(b, minlength=256) > 40
        sums = np.bincount(b, weights=a, minlength=256)
        counts = np.maximum(np.bincount(b, minlength=256), 1)
        curve = np.interp(levels, levels[known], (sums / counts)[known])
        out[..., channel] = np.clip(np.rint(curve[second[..., channel]]), 0, 255)
    return out


def filled(mask, seed):
    """The part of a mask that one gets to from a place in it."""
    picture = Image.fromarray((mask * 128).astype(np.uint8)).copy()
    ImageDraw.floodfill(picture, seed, 255)
    return np.asarray(picture) == 255


def largest(mask):
    """The largest thing in a mask that hangs together."""
    left = mask.copy()
    best = np.zeros_like(mask)
    most = 0
    for y in range(4, mask.shape[0], 8):
        for x in np.nonzero(left[y, ::8])[0] * 8:
            if left[y, x]:
                part = filled(left, (int(x), int(y)))
                left &= ~part
                if part.sum() > most:
                    best, most = part, part.sum()
    return best


def cut(first, second):
    a = np.asarray(first.convert("RGB")).astype(np.int16)
    b = np.asarray(second.convert("RGB")).astype(np.int16)
    high, wide = a.shape[:2]
    rough = np.abs(a - b).max(axis=2) > 60
    ys, xs = np.nonzero(rough)
    around = np.ones((high, wide), bool)
    around[max(ys.min() - 60, 0):ys.max() + 60, max(xs.min() - 60, 0):xs.max() + 60] = False
    b = as_bright(a, b.astype(np.uint8), around).astype(np.int16)
    differs = np.abs(a - b).max(axis=2) > DIFFERS
    # Without single pixels, with small gaps closed, and without what is flat and thin.
    picture = Image.fromarray((differs * 255).astype(np.uint8)).filter(ImageFilter.MedianFilter(5))
    picture = picture.filter(ImageFilter.MaxFilter(2 * CLOSES + 1)).filter(ImageFilter.MinFilter(2 * CLOSES + 1))
    mask = np.asarray(picture) > 0
    high = np.lib.stride_tricks.sliding_window_view(np.pad(mask, ((STANDS // 2, STANDS // 2), (0, 0))), STANDS, axis=0)
    upright = high.all(axis=2)
    stands = np.lib.stride_tricks.sliding_window_view(np.pad(upright, ((STANDS // 2, STANDS // 2), (0, 0))), STANDS, axis=0).any(axis=2)
    # The one thing that is left, and whatever it encloses.
    body = largest(mask & stands)
    outside = filled(np.pad(~body, 1, constant_values=True), (0, 0))[1:-1, 1:-1]
    return a.astype(np.uint8), across(across(~outside, np.any), np.all)


def across(mask, judge):
    """Whether any or all of a mask is set within half a notch to the left and right of each place."""
    padded = np.pad(mask, ((0, 0), (NOTCH // 2, NOTCH // 2)), constant_values=judge is np.all)
    return judge(np.lib.stride_tricks.sliding_window_view(padded, NOTCH, axis=1), axis=2)


def plate(first, second):
    colour, mask = cut(first, second)
    ys, xs = np.nonzero(mask)
    left, right, top, bottom = xs.min(), xs.max() + 1, ys.min(), ys.max() + 1
    scale = min(FILLS[0] * SIZE[0] / (right - left), FILLS[1] * SIZE[1] / (bottom - top))
    size = (max(round((right - left) * scale * FINE), 1), max(round((bottom - top) * scale * FINE), 1))
    solid = Image.fromarray((mask[top:bottom, left:right] * 255).astype(np.uint8)).resize(size, Image.LANCZOS)
    # Only what belongs to the car gives it its colour, so that no edge shines in that of the road.
    paint = colour[top:bottom, left:right].astype(np.float32) * mask[top:bottom, left:right, None]
    paint = np.asarray(Image.fromarray(paint.astype(np.uint8)).resize(size, Image.LANCZOS)).astype(np.float32)
    cover = np.asarray(solid).astype(np.float32)[..., None] / 255.0
    paint = np.clip(paint / np.maximum(cover, 0.02), 0, 255)
    fine = Image.fromarray(np.dstack([paint, cover * 255.0]).astype(np.uint8))
    whole = Image.new("RGBA", (SIZE[0] * FINE, SIZE[1] * FINE))
    whole.paste(fine, ((whole.width - fine.width) // 2, whole.height - fine.height - FINE))
    # Averaged with the colour weighed by how solid it is.
    pixels = np.asarray(whole).astype(np.float32)
    weighed = pixels[..., :3] * pixels[..., 3:]
    def small(it):
        return it.reshape(SIZE[1], FINE, SIZE[0], FINE, -1).mean(axis=(1, 3))
    alpha = small(pixels[..., 3:])
    rgb = small(weighed) / np.maximum(alpha, 1e-3)
    return Image.fromarray(np.dstack([rgb, alpha]).clip(0, 255).astype(np.uint8))


def main():
    folder = Path(sys.argv[1])
    out = Path(__file__).resolve().parents[2] / "assets/bengkel"
    out.mkdir(parents=True, exist_ok=True)
    made = []
    for first in sorted(folder.glob("*-a.png")):
        name = first.name[:-6]
        picture = plate(Image.open(first), Image.open(folder / f"{name}-b.png"))
        picture.save(out / f"{name}.png", optimize=True)
        made.append((name, picture))
    if len(sys.argv) > 2:
        across = 4
        sheet = Image.new("RGB", (SIZE[0] * across, SIZE[1] * -(-len(made) // across)), (232, 233, 238))
        for index, (name, picture) in enumerate(made):
            sheet.paste(picture, (SIZE[0] * (index % across), SIZE[1] * (index // across)), picture)
        sheet.save(sys.argv[2])
    print(f"{len(made)} pictures in {out}")


main()
