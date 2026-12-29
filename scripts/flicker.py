#!/usr/bin/env python3
"""Finds what flickers in a run of frames that the window drew one after the other, and says
how much. The frames come from the game itself:

    PLAY_RATE=30 PLAY_HANDS="frames/|1.5|W 3" terrain-studio --screenshot last.png --world island \
        --play --ride --sun 285,-12 --eye 1040,+2.2,-2249 --target 1105,+1,-2257

keeps every frame from 1.5 s on in frames/ (see crates/app/src/play/hands.rs). Then

    scripts/flicker.py frames/ [--part 0.3,0.4,0.7,0.9] [--heat heat.png] [--strips strips.png]

The picture is cut into squares, and each square is as bright in a frame as its pixels are on
average, from 0 to 255. Three numbers come of that:

    change  how much a square differs from the frame before. Motion does that, too.
    jump    how far a square is off the middle of the frame before and the frame after. What moves
            evenly through a square adds little to it, what is there in one frame and gone in the
            next adds all of it.
    turns   how much of that goes to and fro with every single frame for a third of a second or
            longer, as something does that is only drawn in every other one. Motion hardly ever
            does that.

It prints them for the whole picture, or the part of it that --part names in shares of its width
and height, then for every frame, so that one sees a single one that stands out, and the squares
that jump most. --heat writes the first frame with those squares marked, the brighter the more
they jump, and --strips the worst of them cut out of eight frames in a row, side by side.
With --by turns both go by what goes to and fro instead.
Needs numpy and PIL: /usr/bin/python3 on a Mac has both."""

import argparse
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

# Pixels along each side of a square.
SQUARE = 16
# A square that jumps by more than this is seen to flicker, in steps of 255.
SEEN = 1.5
# For so many frames something has to go to and fro to count as that.
LASTS = 8
# So many frames of each of the worst squares are shown, and so many pixels around it.
ROW = 8
AROUND = 72


def brightness(frame):
    return frame[..., 0] * 0.2126 + frame[..., 1] * 0.7152 + frame[..., 2] * 0.0722


def squares(light, side):
    high, wide = light.shape[0] // side, light.shape[1] // side
    return light[: high * side, : wide * side].reshape(high, side, wide, side).mean(axis=(1, 3))


def measured(run):
    """Change, jump and turns of every square, the first two for every frame as well."""
    change = np.abs(np.diff(run, axis=0))
    off = run[1:-1] - 0.5 * (run[:-2] + run[2:])
    jump = np.abs(off)
    # What goes up in one frame and down in the next, for eight frames in a row. Something that
    # passes through a square once does that to two such rows at most, so the third counts.
    signs = np.where(np.arange(len(off)) % 2 == 0, 1.0, -1.0)[:, None, None]
    rows = [np.abs((off * signs)[begin : begin + LASTS].mean(axis=0)) for begin in range(0, max(len(off) - LASTS, 0) + 1, LASTS // 2)]
    turns = np.sort(np.stack(rows), axis=0)[::-1][min(2, len(rows) - 1)]
    return change, jump, turns


def worst(score, count, apart):
    """The squares with the highest score, none of them close to another one."""
    found = []
    for at in np.argsort(score, axis=None)[::-1]:
        y, x = divmod(int(at), score.shape[1])
        if all(abs(y - other[0]) > apart or abs(x - other[1]) > apart for other in found):
            found.append((y, x))
            if len(found) == count:
                break
    return found


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("folder", type=Path)
    parser.add_argument("--part", default="0,0,1,1", help="left, top, right and bottom as shares of the picture")
    parser.add_argument("--square", type=int, default=SQUARE)
    parser.add_argument("--heat", type=Path)
    parser.add_argument("--strips", type=Path)
    parser.add_argument("--worst", type=int, default=6)
    parser.add_argument("--by", choices=["jump", "turns"], default="jump")
    parser.add_argument("--frames", default="", help="FIRST,LAST of the run, if not all of it")
    parser.add_argument("--quiet", action="store_true", help="only the first line")
    args = parser.parse_args()
    files = sorted(args.folder.glob("*.png"))
    if args.frames:
        first, last = (int(it) for it in args.frames.split(","))
        files = files[first : last + 1]
    if len(files) < 4:
        sys.exit(f"{args.folder} has {len(files)} frames, and it takes four")
    frames = [np.asarray(Image.open(it).convert("RGB")) for it in files]
    high, wide = frames[0].shape[:2]
    left, top, right, bottom = (float(it) for it in args.part.split(","))
    side = args.square
    box = (int(left * wide) // side, int(top * high) // side, max(int(right * wide) // side, 1), max(int(bottom * high) // side, 1))
    run = np.stack([squares(brightness(it.astype(np.float32)), side) for it in frames])
    run = run[:, box[1] : box[3], box[0] : box[2]]
    change, jump, turns = measured(run)
    each = jump.mean(axis=0)
    seen = 100.0 * (each > SEEN).mean()
    print(
        f"{len(files)} frames, {run.shape[2]} x {run.shape[1]} squares: change {change.mean():.2f}, jump {each.mean():.3f}, "
        f"turns {turns.mean():.3f}, {seen:.1f} % of the squares jump by more than {SEEN}, the worst by {each.max():.1f}"
    )
    if args.quiet:
        return
    print("frame  change   jump")
    for index in range(len(jump)):
        print(f"{index + 1:5d}  {change[index].mean():6.2f}  {jump[index].mean():5.2f}")
    score = each if args.by == "jump" else turns
    found = worst(score, args.worst, AROUND // side)
    print(f"the squares with the most {args.by}, in pixels from the left and from the top:")
    for y, x in found:
        at = ((box[0] + x) * side + side // 2, (box[1] + y) * side + side // 2)
        print(f"  {at[0]:5d} {at[1]:5d}: jump {each[y, x]:5.2f}, turns {turns[y, x]:5.2f}, as bright as {run[:, y, x].mean():5.1f}")
    if args.heat:
        shown = frames[0].astype(np.float32) * 0.6
        heat = np.clip(score / (4.0 * SEEN), 0.0, 1.0)
        heat = np.kron(heat, np.ones((side, side), dtype=np.float32))
        part = shown[box[1] * side : box[1] * side + heat.shape[0], box[0] * side : box[0] * side + heat.shape[1]]
        part += heat[..., None] * np.array([255.0, 60.0, 200.0]) * 0.8
        Image.fromarray(np.clip(shown, 0, 255).astype(np.uint8)).save(args.heat)
        print(args.heat)
    if args.strips:
        size = 2 * AROUND
        sheet = Image.new("RGB", (ROW * (size + 2), len(found) * (size + 2)))
        for line, (y, x) in enumerate(found):
            middle = ((box[0] + x) * side + side // 2, (box[1] + y) * side + side // 2)
            corner = (min(max(middle[0] - AROUND, 0), wide - size), min(max(middle[1] - AROUND, 0), high - size))
            # The eight frames in which it jumps most.
            sums = np.convolve(jump[:, y, x], np.ones(min(ROW - 2, len(jump))), mode="valid")
            begin = int(np.argmax(sums))
            for column in range(min(ROW, len(frames) - begin)):
                cut = frames[begin + column][corner[1] : corner[1] + size, corner[0] : corner[0] + size]
                sheet.paste(Image.fromarray(cut), (column * (size + 2), line * (size + 2)))
            ImageDraw.Draw(sheet).text((4, line * (size + 2) + 2), f"{middle[0]},{middle[1]} from frame {begin}", fill=(255, 255, 0))
        sheet.save(args.strips)
        print(args.strips)


if __name__ == "__main__":
    main()
