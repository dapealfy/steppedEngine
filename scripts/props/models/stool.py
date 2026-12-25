"""A stool of thin plastic, as stands in front of every food stall of the islands: four legs that are the corners
of one shell, and a seat with a hole to lift it by. It is light grey, for the game to dye. Its seat is 0.44 m high.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine  # noqa: E402
from parts import clouds, mixed, net, smooth  # noqa: E402
from shape import begin  # noqa: E402

HIGH, TOP, FOOT, THICK = 0.44, 0.142, 0.178, 0.004


def ring(count, corner=5.0):
    """A square with round corners, as places around the middle, and how far each is along its side from -1 to 1."""
    turn = np.linspace(0, 2 * np.pi, count, endpoint=False) + np.pi / count
    cos, sin = np.cos(turn), np.sin(turn)
    far = (np.abs(cos) ** corner + np.abs(sin) ** corner) ** (-1 / corner)
    at = np.stack([cos * far, sin * far], 1)
    return at, np.abs(at).min(1)


def shell(count, rows, inside):
    """Its sides. Between the legs they end in an arch."""
    at, aside = ring(count)
    legs = 0.70
    arch = 0.315 * np.clip(1 - (aside / legs) ** 6, 0, 1) ** (1 / 3) * (aside < legs)
    share = np.linspace(0, 1, rows)[:, None]
    high = arch + (HIGH - 0.012 - arch) * share
    out = FOOT + (TOP - FOOT) * (high / HIGH) ** 0.8 + 0.010 * smooth(0.33, 0.345, high) - (THICK if inside else 0)
    points = np.concatenate([at[None] * out[..., None], high[..., None]], -1).reshape(-1, 3)
    faces = net(rows, count, True)
    return points, faces[:, ::-1] if inside else faces


def seat(count, rings, below):
    at, _ = ring(count)
    share = np.linspace(0.10, 1, rings)[:, None]
    out = (TOP + 0.008) * share
    # Its edge is round, its middle a little lower, and around the hole it goes down.
    high = HIGH - 0.006 * (1 - share**2) - 0.012 * smooth(0.93, 1.0, share) - 0.006 * smooth(0.17, 0.10, share) - (THICK if below else 0)
    points = np.concatenate([at[None] * out[..., None], np.broadcast_to(high, (rings, count))[..., None]], -1).reshape(-1, 3)
    faces = net(rings, count, True)
    return points, faces if below else faces[:, ::-1]


def main():
    out = begin()
    model = Fine()
    for make, fine, few in ((shell, (560, 220), (32, 4)), (seat, (420, 90), (24, 3))):
        for other in (False, True):
            at, faces = make(*fine, other)
            scratches = clouds(at, (0.05, 0.004, 0.05), 3, 7) + clouds(at, (0.004, 0.05, 0.05), 3, 8)
            grime = np.clip(0.55 * smooth(0.10, 0.0, at[:, 2]) + 0.25 * smooth(0.2, 1.0, clouds(at, 0.05, 5, 3)), 0, 1)
            # Only what is bright takes the whole dye.
            colour = mixed(np.full(3, 224.0) * (1 + 0.02 * clouds(at, 0.08, 3, 1))[:, None], (120, 108, 92), 0.3 * grime)
            model.add(at, faces, colour * (0.9 if other else 1.0), 0.42 + 0.3 * grime + 0.1 * smooth(0.5, 1.2, scratches), 0.0, make(*few, other))
    model.save(out)


if __name__ == "__main__":
    main()
