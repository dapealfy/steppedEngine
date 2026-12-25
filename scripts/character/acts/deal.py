"""What two people do together in the old cinema: a handshake, and money that goes from one hand to
the other. Both stand face to face, so far apart, and everything meets halfway: whoever makes one
of the two takes the times and the places from here, and both have to begin at once."""

import numpy as np

from act import attached
from body import RATE
from craft import flowing, ramp
from rigs import Y, about, mul
from turns import of_axes, unit

APART = 0.94

# The handshake: when the hands meet, when each shake is at its lowest, and when they let go.
MEETS, SHAKES, PARTS, LASTS = 0.86, (1.12, 1.50, 1.90), 2.36, 3.3
# How high the middle of both palms is.
HIGH = 1.035


def clasped(count):
    """Where the palms are while they hold each other: straight ahead, and how high over time."""
    down = [(MEETS, 0.012)]
    for before, low in zip((MEETS, *SHAKES), SHAKES):
        down += [((before + low) / 2 + 0.02, 0.016), (low, -0.030 if low != SHAKES[-1] else -0.016)]
    down += [(PARTS, 0.0), (99, 0.0)]
    high = HIGH + flowing(count, (0, 0.0), *down)
    return np.stack([0 * high, high, 0 * high + APART / 2], 1)


def holds(count):
    """How far the hands are around each other."""
    return ramp(count, (0, 0), (MEETS - 0.10, 0), (MEETS + 0.10, 1), (PARTS - 0.06, 1), (PARTS + 0.16, 0), (99, 0))


# The money: when it is out of his pocket, when both have it, and when the other one has it alone.
OUT, OFFERS, TAKES, ALONE = 0.72, 1.40, 1.62, 1.86
# Where its middle is then: ahead of whoever gives it, as high as this, and to his right.
GIVEN = np.array([-0.035, 1.085, 0.475])
# How it lies there: where its other end points, and where its front looks. It is so wide, long and
# thick.
WAY = unit(np.array([0.16, 0.0, 1.0]))
FACE = unit(np.cross(WAY, unit(np.cross([0.45, 0.88, 0.0], WAY))))
SIZE = (0.065, 0.145, 0.009)
# From the wrist to the middle of the money, along the fingers and out of the palm: it lies on the
# first two joints of the fingers, below the thumb.
ALONG, ABOVE = 0.150, 0.026


def money(rig, body, seconds, other=False):
    """The notes in the hand of whoever gives them, or of the `other` one, from one second to another.
    Both have them at the same place when they change hands."""
    turn, place = of_axes(np.cross(WAY, FACE), WAY, FACE), GIVEN
    if other:
        turn, place = mul(about(Y, np.array(np.pi)), turn), GIVEN * [-1, 1, -1] + [0, 0, APART]
    return attached(rig, "money.large", "RightHand", body, round(TAKES * RATE), turn, place, SIZE, seconds)
