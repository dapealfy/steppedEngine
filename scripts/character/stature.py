"""Makes a character more solid than his model is, while he is exported: broader in the
shoulders, thicker in the arms and the neck, and with a shirt that hangs from the chest
and the shoulder blades instead of clinging to every hollow.

Everything here is in Blender's directions at rest: x to his left, y to his back, z up.
"""

import numpy as np

# How much thicker he gets around these bones, as a share of the distance from them.
THICKER = dict(Arm=0.09, ForeArm=0.07, Shoulder=0.03, Neck=0.10, Neck1=0.10, UpLeg=0.02, Leg=0.04)
# How far the arms move outwards, and what lies between them and the chest, in metres.
OUTWARDS = 0.011
BETWEEN = 0.006
ARM = ("Arm", "ForeArm", "Hand")
# The top of a shoulder stays where it is when the arm swings. How far along the upper arm,
# from its joint, everything goes along with it, and how much of that is left at the top.
SWINGS = (-0.075, 0.03)
STAYS = 0.3

# How far the upper and the lower lids go towards each other, in degrees.
LIDS = (5.0, 2.5)

# The shirt: the axis it hangs around, and how fast it may come closer to it going down.
MIDDLE = -0.026
CLOSER = 0.10
# How much of a hollow between two bulges the cloth bridges, and how far it stands off at most.
BRIDGED = 0.62
FARTHEST = 0.032


def side_of(name):
    """The side of a bone, 1 for the left one, and its name without it."""
    name = name.split(":")[-1]
    for word, side in (("Left", 1), ("Right", -1)):
        if name.startswith(word):
            return side, name[len(word) :]
    return 0, name


def aside(name):
    """How far a bone moves outwards, as metres along x."""
    side, name = side_of(name)
    if name.startswith(ARM):
        return side * OUTWARDS
    return side * BETWEEN if name == "Shoulder" else 0.0


def broaden(places, whole, bones):
    """Moves corners along with what they hang on. `bones` are the ends of all bones."""
    weights = whole / np.maximum(whole.sum(axis=1, keepdims=True), 1e-9)
    moved = np.zeros_like(places)
    for index, (name, start, end) in enumerate(bones):
        share = weights[:, index : index + 1]
        if not share.any():
            continue
        thicker = THICKER.get(side_of(name)[1], 0.0)
        if thicker:
            way = (end - start) / np.linalg.norm(end - start)
            off = places - start
            moved += share * thicker * (off - way * (off @ way)[:, None])
        moved[:, 0] += share[:, 0] * aside(name)
    return places + moved


def calm_eyes(places, eyes):
    """Closes the lids a little, which are wide open in the model, as if he were startled.
    `eyes` are the middles of both eyes. A lid slides around the eye."""
    places = places.copy()
    for middle in eyes:
        off = places - middle
        far, up = np.linalg.norm(off, axis=1), np.degrees(np.arctan2(off[:, 2], -off[:, 1]))
        near = np.clip((0.027 - far) / 0.007, 0, 1) * np.clip(1 - (off[:, 0] / 0.0165) ** 2, 0, 1)
        upper = np.clip(up / 8, 0, 1) * np.clip((52 - up) / 34, 0, 1)
        lower = np.clip(-up / 8, 0, 1) * np.clip((46 + up) / 27, 0, 1)
        turn = np.radians((LIDS[1] * lower - LIDS[0] * upper) * near * near * (3 - 2 * near))
        sin, cos = np.sin(turn), np.cos(turn)
        # Upwards is from ahead, which is against y, to z.
        places[:, 1] = middle[1] + off[:, 1] * cos + off[:, 2] * sin
        places[:, 2] = middle[2] + off[:, 2] * cos - off[:, 1] * sin
    return places


def rest_shoulders(places, whole, bones):
    """Gives a part of what the arms move to the shoulders."""
    names = [name.split(":")[-1] for name, _, _ in bones]
    for side in ("Left", "Right"):
        arm, shoulder = names.index(side + "Arm"), names.index(side + "Shoulder")
        name, start, end = bones[arm]
        along = (places - start - np.array([aside(name), 0, 0])) @ ((end - start) / np.linalg.norm(end - start))
        share = np.clip((along - SWINGS[0]) / (SWINGS[1] - SWINGS[0]), 0, 1)
        goes = whole[:, arm] * (1 - STAYS) * (1 - share * share * (3 - 2 * share))
        whole[:, arm] -= goes
        whole[:, shoulder] += goes


def soft(values, sigma, round_):
    """Blurs along the first axis, which goes in a circle or has ends."""
    reach = int(3 * sigma + 1)
    kernel = np.exp(-0.5 * (np.arange(-reach, reach + 1) / sigma) ** 2)
    kernel /= kernel.sum()
    padded = np.concatenate([values[-reach:], values, values[:reach]]) if round_ else np.pad(values, ((reach, reach), (0, 0)), "edge")
    return sum(weight * padded[step : step + len(values)] for step, weight in enumerate(kernel))


def drape(places):
    """Lets a shirt hang. What it touches, looking down, is the outermost place at each
    height and in each direction; below a bulge the cloth falls almost straight."""
    x, y, z = places[:, 0], -(places[:, 1] - MIDDLE), places[:, 2]
    # y points forwards from here on, away from the axis.
    around, far = np.arctan2(x, y), np.hypot(x, y)
    turns, step = 90, 0.01
    low = z.min()
    count = int((z.max() - low) / step) + 1
    a = np.floor((around / (2 * np.pi) + 0.5) * turns).astype("i") % turns
    h = np.clip(((z - low) / step).astype("i"), 0, count - 1)
    outer = np.full((turns, count), np.nan)
    order = np.argsort(far)
    outer[a[order], h[order]] = far[order]
    known = ~np.isnan(outer)
    # Places without cloth lie between their neighbours around the body.
    for level in range(count):
        here = np.nonzero(known[:, level])[0]
        if len(here):
            outer[:, level] = np.interp(np.arange(turns), here, outer[here, level], period=turns)
    direction = (np.arange(turns) + 0.5) / turns * 2 * np.pi - np.pi
    sin, cos = np.sin(direction), np.cos(direction)
    bridged = outer.copy()
    for level in range(count):
        px, py = outer[:, level] * sin, outer[:, level] * cos
        for i in range(turns):
            for gap in range(2, 13):
                for before in range(1, gap):
                    p, q = (i - before) % turns, (i - before + gap) % turns
                    # Where the straight line between two neighbours crosses this direction.
                    across = (px[q] - px[p]) * cos[i] - (py[q] - py[p]) * sin[i]
                    if abs(across) > 1e-9:
                        t = -(px[p] * cos[i] - py[p] * sin[i]) / across
                        if 0 <= t <= 1:
                            reach = (px[p] + t * (px[q] - px[p])) * sin[i] + (py[p] + t * (py[q] - py[p])) * cos[i]
                            bridged[i, level] = max(bridged[i, level], reach)
    hung = outer + BRIDGED * (bridged - outer)
    # Not at the sides, where the arms come out.
    front = np.clip((np.abs(cos) - 0.35) / 0.3, 0, 1)
    front = front * front * (3 - 2 * front)
    for level in range(count - 2, -1, -1):
        hung[:, level] = np.maximum(hung[:, level], hung[:, level + 1] - CLOSER * step)
    more = np.clip(hung - outer, 0, FARTHEST) * front[:, None]
    # Above the chest the shirt lies on him.
    heights = low + (np.arange(count) + 0.5) * step
    more *= np.clip((1.385 - heights) / 0.04, 0, 1)[None]
    more = soft(soft(more, 1.0, True).T, 1.3, False).T
    u, v = (around / (2 * np.pi) + 0.5) * turns - 0.5, np.clip((z - low) / step - 0.5, 0, count - 1.001)
    i, j = np.floor(u).astype("i"), v.astype("i")
    s, t = u - i, v - j
    i, k = i % turns, (i + 1) % turns
    add = (more[i, j] * (1 - s) + more[k, j] * s) * (1 - t) + (more[i, j + 1] * (1 - s) + more[k, j + 1] * s) * t
    out = places.copy()
    out[:, 0] += add * np.sin(around)
    out[:, 1] -= add * np.cos(around)
    return out
