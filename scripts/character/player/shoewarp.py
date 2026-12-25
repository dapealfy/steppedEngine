"""Tripo's shoe is cut for a slimmer ankle: here the tongue goes forward and up, and the collar becomes a
little wider. The sole and the toe cap stay. For the left shoe where it stands.
"""

import numpy as np

ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))


def warp(p):
    p = np.array(p, 'f8')
    x, y, z = p.T
    high = ramp(z, 0.012, 0.072)
    f = ramp(0.046 - y, 0, 0.076) * (1 - ramp(-0.03 - y, 0, 0.135))
    g = 1 - ramp(-0.035 - y, 0, 0.09)
    middle = 0.146 + 0.002 * y
    return np.stack(
        [x + 0.0055 * high * g * np.clip((x - middle) / 0.022, -1, 1), y - 0.034 * high * f, z + 0.01 * high * f], 1
    )
