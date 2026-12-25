"""Hot tea out of a glass: it waits in front of the chest, and once in a while it goes up for one
careful sip."""

import numpy as np

from act import Act
from craft import flowing
from hands import hands
from rigs import X, Y, Z, about, chain, rot, unit
from stock import on_one_leg
from turns import mixed

# The glass of crates/play/src/story/belongings.rs: how high it is, and how wide at its rim.
HIGH, RIM = 0.106, 0.036


def sipping(rig, glass, closes, mouth, sips, rest, side="Left", much=1.0, seconds=12.0):
    """He stands there with his glass and drinks once. `closes` puts the fingers of the right hand
    around it, `mouth` is where his lips meet as seen from the head, `sips` when they are on the
    rim, and `rest` where the foot of the glass is until then as seen from the middle of the chest."""
    body, _ = on_one_leg(rig, seconds, side, much)
    count = body.count
    # Seconds before and after the sip. All of it is over before the circle ends.
    timed = lambda *corners: flowing(count, (0, corners[0][1]), *[(sips + at, value) for at, value in corners], (seconds, corners[-1][1]))
    round_ = 2 * np.pi * np.arange(count) / (count - 1)

    # He bends to the glass rather than to lift it all the way: it is full, and it is hot.
    leans = timed((-1.6, 0.0), (-0.5, 0.7), (0.0, 1.0), (0.6, 0.9), (1.9, 0.0))
    for name, most in (("Spine", 1.6), ("Spine1", 2.4), ("Spine2", 3.0)):
        body.carry(name, about(X, np.radians(most * leans)))
    looks = 1.6 * np.sin(round_ + 0.6)
    nods = timed((-1.75, 1.0), (-1.05, 13.0), (-0.35, 14.0), (0.0, 11.0), (0.45, 6.0), (0.75, 8.0), (1.25, 11.0), (2.3, 1.0))
    head = chain(about(Y, np.radians(looks)), about(X, np.radians(nods + 0.4 * np.sin(2 * round_))))
    body.put("Neck", chain(mixed(body["Spine2"], head, 0.55), about(X, np.radians(5.0 * leans))), 0.9)
    body.put("Head", head, 0.94)

    # How far the glass leans towards him, how far its rim is from his lips and how far below them,
    # and how much of the way up it has done. He waits in front of it for a moment and blows.
    leaning, off, below, share = timed(
        (-1.75, (2, 0.045, 0.020, 0)), (-1.30, (4, 0.042, 0.018, 0.42)), (-0.80, (8, 0.038, 0.014, 1)), (-0.28, (14, 0.030, 0.012, 1)),
        (0.0, (26, -0.002, 0.004, 1)), (0.35, (34, -0.002, 0.004, 1)), (0.65, (32, -0.002, 0.004, 1)), (0.93, (14, 0.034, 0.012, 1)),
        (1.30, (6, 0.046, 0.024, 0.65)), (1.60, (4, 0.050, 0.030, 0.30)), (2.30, (2, 0.050, 0.030, 0)),
    ).T[:, :, None]
    # Seen from above, the way that he looks.
    way = unit(rot(body["Head"], Z) * [1, 0, 1])
    leaning = np.radians(leaning)
    up, near = np.cos(leaning) * Y - np.sin(leaning) * way, -np.cos(leaning) * way - np.sin(leaning) * Y
    lips = body.at("Head", mouth) + off * way - below * Y - HIGH * up - RIM * near
    waits = body.at("Spine2") + rest
    # The hand comes from ahead of him at the chest, and more from his side at the mouth.
    aside = np.radians(30 + 20 * share)
    front = np.sin(aside) * np.cross(Y, way) + np.cos(aside) * way
    hands(body, "loose")
    closes(body)
    glass.bring(body, waits + (lips - waits) * share, up, front, elbow=[-0.32, -0.90, -0.30] + share * [-0.10, 0.10, 0.0])
    return Act(body, circle=True, marks=[("sips", sips)], holds=[glass])
