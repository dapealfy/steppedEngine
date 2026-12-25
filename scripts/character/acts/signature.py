"""How Rafael writes his name: the strokes that crates/town/src/papers.rs draws on the form of
the scooter rental, so that the pen is where the ink appears."""

import numpy as np

# The middle of the form on the counter, for somebody who stands at 0 in front of it.
FORM = np.array([-0.04, 1.03, 0.50])
# How high the sheet is, how far the paper lies above the table, where the name begins, to the
# right and down from its upper left corner, and how high a small letter is.
HIGH, WIDE, LIFT, NAME, SMALL = 0.297, 0.21, 0.0045, (0.075, 0.1075), 0.0054
# How far the pen is in the air between two strokes, in small letters.
PAUSE = 0.7

STROKES = (
    ((0.22, 2.12), (0.13, 1.35), (0.04, 0.6), (0.0, -0.06)),
    (
        (0.02, 1.82), (0.34, 2.18), (0.82, 2.22), (1.12, 1.92), (1.04, 1.48), (0.66, 1.14), (0.20, 1.04), (0.54, 0.84), (0.86, 0.38),
        (1.16, 0.04), (1.46, 0.10), (1.72, 0.52), (2.02, 0.96), (2.28, 0.90), (2.02, 1.00), (1.74, 0.74), (1.66, 0.32), (1.84, 0.02),
        (2.12, 0.16), (2.32, 0.60), (2.38, 0.94), (2.34, 0.42), (2.48, 0.04), (2.72, 0.16), (3.00, 0.74), (3.26, 1.60), (3.28, 2.14),
        (3.08, 2.20), (2.98, 1.62), (2.92, 0.70), (2.84, -0.36), (2.68, -0.86), (2.52, -0.62),
    ),
    (
        (2.62, 0.86), (3.02, 0.90), (3.44, 0.94), (3.84, 0.98), (4.04, 0.88), (3.78, 1.00), (3.50, 0.74), (3.42, 0.32), (3.60, 0.02),
        (3.88, 0.18), (4.06, 0.60), (4.12, 0.92), (4.08, 0.40), (4.22, 0.04), (4.46, 0.14), (4.78, 0.48), (4.96, 0.82), (4.82, 1.02),
        (4.60, 0.80), (4.56, 0.34), (4.76, 0.02), (5.08, 0.16), (5.38, 0.90), (5.60, 1.80), (5.56, 2.24), (5.38, 2.10), (5.30, 1.30),
        (5.32, 0.40), (5.48, 0.02), (5.76, 0.16),
    ),
    ((7.02, 2.06), (6.94, 1.30), (6.86, 0.60), (6.80, -0.10)),
    ((6.74, 1.72), (7.06, 2.14), (7.56, 2.24), (7.92, 1.96), (7.86, 1.50), (7.48, 1.14), (6.98, 1.02)),
    (
        (7.92, 0.34), (8.22, 0.50), (8.44, 0.82), (8.30, 1.02), (8.08, 0.80), (8.04, 0.34), (8.24, 0.02), (8.56, 0.16), (8.88, 0.92),
        (9.10, 1.82), (9.06, 2.26), (8.88, 2.12), (8.80, 1.30), (8.82, 0.40), (8.98, 0.02), (9.22, 0.18), (9.52, 0.96), (9.74, 1.88),
        (9.70, 2.34), (9.52, 2.18), (9.44, 1.32), (9.46, 0.40), (9.62, 0.02), (9.90, 0.18), (10.18, 0.78), (10.46, 1.00), (10.20, 0.94),
        (10.02, 0.52), (10.16, 0.08), (10.50, 0.06), (10.78, 0.46), (10.72, 0.90), (10.46, 1.00), (10.62, 0.80), (11.00, 0.78), (11.46, 0.94),
    ),
)


def his(x, y):
    """His writing leans to the right and climbs a little."""
    return np.stack([x + 0.20 * y, y + 0.022 * x + 0.05 * np.sin(0.9 * x)], 1)


def smooth(places, steps=7, leans=his):
    """A soft line through some places."""
    line = leans(*np.array(places, float).T)
    ends = np.concatenate([line[:1], line, line[-1:]])
    out = [line[0]]
    for a, b, c, d in zip(ends, ends[1:], ends[2:], ends[3:]):
        for t in np.arange(1, steps + 1) / steps:
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * (b - c) + d - a) * t**3))
    return np.array(out)


def followed(lines, written, hop=0.006):
    """Where the tip of a pen is as `written` goes from 0 to 1 along some lines, in their own
    units, and how high it is. Between two of them it is a little above the paper."""
    places, far = [], [0.0]
    for index, line in enumerate(lines):
        places += [(*it, 0.0) for it in line]
        far += list(far[-1] + np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1)))
        if index + 1 < len(lines):
            for t in np.linspace(0, 1, 9)[1:]:
                places.append((*(line[-1] + (lines[index + 1][0] - line[-1]) * t), hop * 4 * t * (1 - t)))
                far.append(far[-1] + PAUSE / 8)
            # The next stroke begins where this one has led.
            places.pop()
            far.pop()
            far.append(far[-1] + PAUSE / 8)
    places, far = np.array(places), np.array(far)
    at = np.clip(written, 0, 1) * far[-1]
    return tuple(np.interp(at, far, places[:, k]) for k in range(3))


def tip(written):
    """Where the tip of the pen is as `written` goes from 0 to 1, for him who writes: x to his
    left, y up and z ahead."""
    x, y, up = followed([smooth(it) for it in STROKES], written)
    right, down = NAME[0] + x * SMALL, NAME[1] - y * SMALL
    return FORM + np.stack([WIDE / 2 - right, LIFT + up, HIGH / 2 - down], -1)
