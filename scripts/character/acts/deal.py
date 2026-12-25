"""What two people do together in the old cinema: a handshake, and money that goes from one hand to
the other. Both stand face to face, so far apart, and everything meets halfway: whoever makes one
of the two takes the times and the places from here, and both have to begin at once."""

import numpy as np

from craft import flowing, ramp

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
