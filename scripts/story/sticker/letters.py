"""The word STEPPED, drawn for this game: heavy, narrow capitals with the plate and the border around them.

Everything is measured in the height of the letters: x to the right from the left edge of the S, y down from
their upper edge, so that they stand on y = 1."""

import numpy as np

from .draw import FULL, distance, edge, outline

GAP = 0.03          # between two letters
SOFT = 0.012        # how round the corners are that look sharp
OVER = 0.012        # how far the round letters reach over the straight ones, so that they look as high
STEM, WALL = 0.195, 0.185
SLOT = 0.055        # the openings within S, P and D
RIM = 0.080         # how far the black plate reaches around the letters: well over the corners of the picture, too
FOOT = 0.060        # and how much further below them
BORDER = 0.080      # the white border around the plate
NOTCH = 0.058       # the corners of the plate behind each letter, which leave a notch between two of them


def letter_s():
    wide, out = 0.495, OVER
    inner, turn = SLOT / 2, SLOT / 2 * 1.25
    left, right = 0.224, 0.224 + SLOT
    upper = [
        (right, 0.333, SOFT), (wide - 0.01, 0.333, SOFT), (wide - 0.01, -out, 0.185, FULL), (0.006, -out, 0.19, FULL),
        (0.006, 0.40),
        ((0.006, 0.525), (0.062, 0.586), (0.165, 0.608)),
        ((0.236, 0.623), (wide - left, 0.632), (wide - left, 0.700)),
        (wide - left, 0.785 - turn),
    ]
    slot = [((wide - left, 0.785 - turn + turn * 1.33), (wide - right, 0.785 - turn + turn * 1.33), (wide - right, 0.785 - turn))]
    lower = [
        (wide - right, 0.682, SOFT), (0.0, 0.682, SOFT), (0.0, 1 + out, 0.205, FULL), (wide, 1 + out, 0.20, FULL),
        (wide, 0.60),
        ((wide, 0.465), (0.440, 0.410), (0.330, 0.390)),
        ((0.259, 0.377), (left, 0.368), (left, 0.300)),
        (left, 0.215 + turn),
        ((left, 0.215 + turn - turn * 1.33), (right, 0.215 + turn - turn * 1.33), (right, 0.215 + turn)),
    ]
    return [outline(*upper, *slot, *lower)], [], wide


def letter_t():
    wide, bar, stem = 0.435, 0.235, 0.22
    a, b = (wide - stem) / 2, (wide + stem) / 2
    corners = [(0, 0), (wide, 0), (wide, bar), (b, bar), (b, 1), (a, 1), (a, bar), (0, bar)]
    return [outline(*((x, y, SOFT) for x, y in corners))], [], wide


def letter_e():
    top, middle, foot = 0.362, 0.350, 0.368
    corners = [(0, 0), (top, 0), (top, 0.232), (STEM, 0.232), (STEM, 0.372), (middle, 0.372), (middle, 0.594),
               (STEM, 0.594), (STEM, 0.754), (foot, 0.754), (foot, 1), (0, 1)]
    return [outline(*((x, y, SOFT) for x, y in corners))], [], foot


def slot(top, bottom):
    """The opening of P and D: straight at the stem, round at the bow."""
    return outline((0, top, 0.006), (SLOT, top, 0.036), (SLOT, bottom, 0.036), (0, bottom, 0.006))


def letter_p():
    wide, deep = STEM + SLOT + WALL, 0.655
    bow = [(wide, 0, 0.165, FULL), (wide, deep, 0.170, FULL)]
    body = outline((0, 0, SOFT), *bow, (STEM, deep, SOFT), (STEM, 1, SOFT), (0, 1, SOFT))
    return [body], [slot(0.218, 0.436) + (STEM, 0)], wide


def letter_d():
    wide = STEM + SLOT + WALL - 0.01
    body = outline((0, 0, SOFT), (wide, 0, 0.18, FULL), (wide, 1, 0.18, FULL), (0, 1, SOFT))
    return [body], [slot(0.226, 0.768) + (STEM - 0.01, 0)], wide


def ground(name, bodies, at, wide):
    """What the plate has to cover behind a letter: S and D as they are, the others with what is open below."""
    if name in "SD":
        return bodies[0]
    shoulder = (at + wide, 0, 0.165, FULL) if name == "P" else (at + wide, 0, NOTCH)
    return outline((at, 0, NOTCH), shoulder, (at + wide, 1, NOTCH), (at, 1, NOTCH))


LETTERS = {"S": letter_s, "T": letter_t, "E": letter_e, "P": letter_p, "D": letter_d}


def word(text="STEPPED"):
    """The letters one after another: (name, where it begins, outlines, holes, how wide it is)."""
    placed, at = [], 0.0
    for name in text:
        bodies, holes, wide = LETTERS[name]()
        placed.append((name, at, [it + (at, 0) for it in bodies], [it + (at, 0) for it in holes], wide))
        at += wide + GAP
    return placed, at - GAP


def lowered(far, steps):
    """The distances to a shape that is also pulled down by that many rows."""
    done = 0
    while done < steps:
        step = min(done + 1, steps - done)
        far = far.copy()
        far[step:] = np.minimum(far[step:], far[:-step])
        done += step
    return far


def around(placed, x, y, cap):
    """How far each pixel lies from the ground of all letters, in pixels. x and y are in the height of the letters."""
    far = np.full((len(y), len(x)), np.inf, np.float32)
    reach = RIM + BORDER + 0.03
    for name, at, bodies, _, wide in placed:
        columns = slice(*np.searchsorted(x, (at - reach, at + wide + reach)))
        shape = ground(name, bodies, at, wide)
        far[:, columns] = np.minimum(far[:, columns], distance([shape], x[columns], y))
    return lowered(far, round(FOOT / (y[1] - y[0]))) * cap


def plate(far, cap):
    return edge(far - RIM * cap)


def border(far, cap):
    return edge(far - (RIM + BORDER) * cap)
