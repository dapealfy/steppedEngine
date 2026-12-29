"""The marks of his face when he rests: where the balls of his eyes lie, and how high his lips meet."""

import numpy as np

from hairline import SHIFT
from places import BODY, WORK

if BODY == 'meshy':
    found = np.load(WORK + '/meshy.npz')
    LIPS = float(found['lips'][2])
else:
    # The middle of the left ball in Tripo's head as the first steps have it, a little further back and to the
    # left than he rests. The right one lies as in a mirror.
    EYE = np.array([0.0352, -0.0415, 1.6355])
    LIPS = 1.5618


def eyeball(K, side):
    """One ball of his eyes, 'L' or 'R', where it lies when he rests: its corners, its middle and how large it is."""
    corners = K[f'eye{side}_v'].astype('f8')
    middle, size = (corners.min(0) + corners.max(0)) / 2, (corners.max(0) - corners.min(0)).max() / 2
    if BODY == 'meshy':
        # Behind the eye that Meshy modelled as a part of his skin, where its iris is painted: there the ball
        # comes out of it by a third of a millimetre.
        at = found['eyes'][0 if side == 'L' else 1] + [0, size - 0.0003, 0] - SHIFT
    else:
        at = EYE * [1 if side == 'L' else -1, 1, 1] - SHIFT
    return corners - middle + at, at, size
