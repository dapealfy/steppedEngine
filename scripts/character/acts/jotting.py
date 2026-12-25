"""How Ibu Komang writes "Rafael Saja" into her notebook: the strokes that crates/town/src/notebook.rs
draws, so that the pen is where the ink appears. Both read her letters from the same file."""

import json

import numpy as np

from rigs import ROOT
from signature import followed, smooth

# The page, where its lines begin and how far they are apart, how high a small letter is, on
# which line his name stands, and how far from the fold it begins. As in notebook.rs.
PAGE, TOP, PITCH, SMALL, LINE, START, LIFT = (0.148, 0.200), 0.022, 0.0094, 0.0056, 11, 0.024, 0.0004


def hers(x, y):
    """Her writing leans as well, but less."""
    return np.stack([x + 0.11 * y, y + 0.012 * x + 0.045 * np.sin(0.8 * x)], 1)


def strokes(text):
    letters = json.loads((ROOT / "assets" / "town" / "handwriting.json").read_text())
    lines, long = [], 0.0
    for letter in text:
        it = letters[letter]
        lines += [smooth(np.array(stroke).reshape(-1, 2) + [long, 0], leans=hers) for stroke in it["strokes"]]
        long += it["wide"]
    return lines


def high(aside):
    """How high the paper is so far from the fold."""
    far = np.abs(aside)
    return 0.0014 + 0.0052 * (1 - np.exp(-far / 0.0065)) * np.exp(-far / 0.075) + 0.0006 * (1 - np.exp(-far / 0.03))


def tip(written, text="Rafael Saja"):
    """Where the tip of the pen is as `written` goes from 0 to 1, in the frame of the notebook:
    x to the right of whoever reads it, y up from the paper, z towards them."""
    x, y, up = followed(strokes(text), written)
    aside, down = START + x * SMALL, TOP + PITCH * LINE - y * SMALL
    return np.stack([aside, high(aside) + LIFT + up, down - PAGE[1] / 2], -1)
