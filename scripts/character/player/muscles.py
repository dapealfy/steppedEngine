"""Makes Rafael stronger than the user's model came: a man who lifts seriously, and no comic figure. Every muscle
is a dome on his skin with a place, a length, a width and a height in millimetres; where two of them meet there is
a groove, as on a real arm. What relief the model has already stands out a little more.

`PLAYER_BULK` in front of the command says how much of it he gets: 0 leaves him as he came, and without it he gets 1,
what stands here and what he is in the game: 38 cm around the upper arms and 105 around the chest, at 1.78 m and with a
waist of 74. The user saw 1, 1.25 and 1.5 beside each other and chose 1.

The bones stay where they are, and so do his head, his face, his hands, his feet, his waist, his elbows and his
knees: joints do not grow. His arms have to hang down close to his trunk, so nothing grows on their inside and at the
hips behind his hands. Under his arms, though, he gets broad (SIDES), and armpits.py brings his armpits down after that.
"""

import numpy as np

unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))

# On a limb: how far along the bone the belly is (0 to 1), on which side of it in degrees, how far it reaches up and
# down along the bone and to each side in metres, and how high it is in millimetres.
# The upper arm: 45 is ahead, 135 away from the trunk, 225 behind, and 315 lies against the trunk.
UPPER_ARM = [
    (0.10, 130, 0.100, 0.110, 0.066, 18.0),  # the shoulder, at its side
    (0.08, 68, 0.085, 0.100, 0.050, 11.0),  # ahead
    (0.06, 196, 0.085, 0.098, 0.052, 16.0),  # behind
    (0.58, 42, 0.088, 0.072, 0.042, 15.0),  # the biceps
    (0.44, 200, 0.080, 0.085, 0.036, 15.5),  # the triceps, its outer head
    (0.52, 243, 0.090, 0.088, 0.034, 13.5),  # and its long one
    (0.62, 118, 0.055, 0.055, 0.024, 6.0),  # between the two
]
# The forearm: 0 looks at the trunk, 90 back, 180 away from it, and 270 ahead.
FOREARM = [
    (0.25, 208, 0.082, 0.125, 0.050, 8.5),
    (0.28, 105, 0.080, 0.115, 0.042, 7.0),
    (0.27, 292, 0.078, 0.120, 0.042, 6.5),
]
# The thigh: 0 is ahead, 90 away from the other leg, 180 behind.
THIGH = [
    (0.42, 12, 0.150, 0.150, 0.060, 13.0),
    (0.52, 68, 0.140, 0.125, 0.050, 6.5),
    (0.80, 312, 0.075, 0.055, 0.036, 9.0),
    (0.50, 188, 0.150, 0.140, 0.055, 12.0),
    (0.40, 262, 0.090, 0.110, 0.045, 4.5),
]
# The lower leg, in the same way.
SHIN = [
    (0.28, 200, 0.105, 0.115, 0.036, 8.5),
    (0.25, 158, 0.095, 0.105, 0.036, 7.5),
    (0.46, 235, 0.080, 0.090, 0.026, 4.0),
    (0.46, 122, 0.080, 0.090, 0.026, 4.0),
    (0.28, 48, 0.090, 0.130, 0.022, 3.0),
]
# On the trunk, seen from ahead (-1) or from behind (1): the place to his side and up, how far it reaches to the
# middle and to the side, how far down and up, by how many degrees its outer end is higher, its height, and how flat
# it is: 2 is as round as a ball, and more is a plate with firm edges. The front gets far less than the back: with as
# much on both he looks as if he wore armour, or pushed his chest out.
TRUNK = [
    (-1, 0.092, 1.345, 0.084, 0.096, 0.094, 0.084, 10, 5.5, 4.0),  # the chest
    (-1, 0.095, 1.374, 0.076, 0.086, 0.074, 0.060, 8, 5.0, 2.8),  # and what fills it up to the collar bones
    (1, 0.105, 1.235, 0.062, 0.050, 0.140, 0.110, -14, 14.0, 2.4),  # the broad back
    (1, 0.120, 1.350, 0.070, 0.066, 0.065, 0.065, 0, 15.0, 2.4),  # over the shoulder blade
    (1, 0.046, 1.380, 0.042, 0.066, 0.130, 0.095, 0, 15.5, 2.4),  # between the blades
    (1, 0.036, 1.110, 0.026, 0.028, 0.130, 0.130, 0, 6.0, 2.0),  # along the spine
    (1, 0.078, 0.890, 0.066, 0.070, 0.085, 0.090, 0, 10.0, 2.4),  # the buttocks
]
# The sides of the trunk below the arms, where the broad muscle of the back stands out: on which side of him (0 is ahead,
# 90 to his left, 180 behind), how high up, how far it reaches to the front and to the back in degrees, how far down
# and up, its height, and how flat it is. It is what makes him broad under the arms and leaves his waist narrow.
SIDES = [
    (112, 1.268, 58, 56, 0.175, 0.080, 15.0, 2.2),
]
# From the neck to the shoulder: from where to where, how wide, and how high at either end.
NECK_TO_SHOULDER = ((0.046, 0.024, 1.478), (0.145, 0.006, 1.438), 0.060, 15.5, 14.0)
# The neck at its front, its sides and its back.
NECK = (3.0, 8.5, 8.5)
# How sharply domes that meet are kept apart: with 1 they would add up.
APART = 3.0
# How much further the relief that he has stands out, and how wide a hill of it may be, in metres.
RELIEF, HILL = 0.25, 0.017


class Skin:
    """A mesh whose corners take after their neighbours."""

    def __init__(self, places, triangles):
        self.p, self.t, self.n = places, triangles, len(places)
        self.e = np.unique(np.sort(np.concatenate([triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]]]), 1), axis=0)
        self.many = np.maximum(np.bincount(self.e.ravel(), minlength=self.n), 1)[:, None]
        self.side = np.median(np.linalg.norm(places[self.e[:, 0]] - places[self.e[:, 1]], axis=1))

    def even(self, x, wide):
        """Evens numbers out over so many metres."""
        x = x.reshape(self.n, -1)
        a, b = self.e.T
        # Once at least: with 0 it is half of the way to the middle of the neighbours.
        for _ in range(max(1, int(round(2 * (wide / self.side) ** 2)))):
            x = 0.5 * x + 0.5 * np.stack([np.bincount(a, x[b, c], self.n) + np.bincount(b, x[a, c], self.n) for c in range(x.shape[1])], 1) / self.many
        return x

    def normals(self):
        p, t = self.p, self.t
        f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
        return unit(np.stack([sum(np.bincount(t[:, a], f[:, c], self.n) for a in range(3)) for c in range(3)], 1))


def dome(along, across, flat=2.0):
    """How high a belly is at places given in shares of its length and width."""
    return np.maximum(1 - (along**2 + across**2) ** (flat / 2), 0) ** 1.25


def around(p, a, b, ahead):
    """Places as seen from a bone: how far along it they are (0 to 1), on which side of it, in degrees, and how far
    off. `ahead` is where 0 degrees is, and from there it goes on towards the outside."""
    way = b - a
    long = np.linalg.norm(way)
    way = way / long
    ahead = unit(ahead - way * (ahead @ way))
    out = np.cross(way, ahead)
    out = out if out[0] * a[0] > 0 else -out
    q = p - a
    along = q @ way
    return along / long, np.degrees(np.arctan2(q @ out, q @ ahead)), np.linalg.norm(q - along[:, None] * way, axis=1), long


def bellies(muscles, along, angle, off, long):
    """The domes of a limb, each to the power of APART."""
    total = np.zeros(len(along))
    for at, side, up, down, wide, high in muscles:
        length = (along - at) * long
        turn = np.radians((angle - side + 180) % 360 - 180)
        total += (high * dome(length / np.where(length < 0, up, down), turn * np.clip(off, 0.03, 0.09) / wide)) ** APART
    return total


def heights(p, n, arm, joint):
    """How far out the skin goes on his left side, in metres. `arm` is how much of a place the arm holds."""
    x, y, z = p.T
    total = np.zeros(len(p))
    shoulder, elbow, wrist = joint("Arm"), joint("ForeArm"), joint("Hand")
    # The upper arm. Its inside lies against the trunk.
    along, angle, off, long = around(p, shoulder, elbow, wrist - elbow)
    free = 1 - ramp(np.cos(np.radians(angle - 315)), -0.05, 0.55)
    here = (1 - ramp(off, 0.100, 0.130)) * (1 - ramp(along, 0.90, 1.02)) * free
    total += bellies(UPPER_ARM, along, angle, off, long) * here
    # The forearm, down to where the wrist begins.
    along, angle, off, long = around(p, elbow, wrist, shoulder - elbow)
    lower = ramp(arm, 0.5, 0.9) * (1 - ramp(along, 0.70, 0.93)) * ramp(along, -0.16, 0.04) * (1 - ramp(off, 0.075, 0.095))
    # Its elbow points back, and so 0 lies on the other side there.
    total += bellies(FOREARM, along, angle, off, long) * lower
    # The legs.
    hip, knee, ankle = joint("UpLeg"), joint("Leg"), joint("Foot")
    trunk = 1 - ramp(arm, 0.25, 0.65)
    along, angle, off, long = around(p, hip, knee, np.array([0.0, -1.0, 0.0]))
    total += bellies(THIGH, along, angle, off, long) * trunk * (1 - ramp(along, 0.93, 1.04)) * ramp(x, 0.0, 0.03)
    along, angle, off, long = around(p, knee, ankle, np.array([0.0, -1.0, 0.0]))
    total += bellies(SHIN, along, angle, off, long) * trunk * (1 - ramp(along, 0.66, 0.84)) * ramp(along, 0.0, 0.10)
    # The trunk. What stands out in front and behind ends at its sides, and those have a muscle of their own.
    beside = np.degrees(np.arctan2(x, -(y + 0.01)))
    below = (1 - ramp(np.abs(beside - 88), 16, 34)) * (1 - ramp(z, 1.33, 1.38))
    for side, up, front, back, down, top, high, flat in SIDES:
        turn, rise = beside - side, z - up
        total += (high * dome(turn / np.where(turn < 0, front, back), rise / np.where(rise < 0, down, top), flat)) ** APART * trunk
    for face, to, up, inner, outer, down, top, tilt, high, flat in TRUNK:
        turn = np.radians(tilt)
        u, w = (x - to) * np.cos(turn) + (z - up) * np.sin(turn), (z - up) * np.cos(turn) - (x - to) * np.sin(turn)
        facing = ramp(n[:, 1] * face, 0.0, 0.45)
        total += (high * dome(u / np.where(u < 0, inner, outer), w / np.where(w < 0, down, top), flat) * facing) ** APART * trunk * (1 - below)
    a, b, wide, first, last = NECK_TO_SHOULDER
    a, b = np.array(a), np.array(b)
    share = np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
    far = np.linalg.norm(p - a - share[:, None] * (b - a), axis=1)
    total += ((first + (last - first) * share) * dome(far / wide, 0) * ramp(n[:, 2], -0.1, 0.4)) ** APART
    # The neck.
    turn = np.abs(np.degrees(np.arctan2(x, -(y - 0.0))))
    grows = np.interp(turn, [0, 35, 90, 180], [NECK[0], NECK[0], NECK[1], NECK[2]])
    total += (grows * ramp(z, 1.425, 1.470) * trunk * (1 - ramp(np.hypot(x, y - 0.005), 0.075, 0.105))) ** APART
    return total ** (1 / APART) * 0.001


def stronger(places, triangles, held, joints, names, much):
    """The same skin on a stronger man, and how far each corner went out, in metres. `held` is how much each bone
    holds of each corner, and `joints` where the bones rest."""
    if much <= 0:
        return places.copy(), np.zeros(len(places))
    skin = Skin(places, triangles)
    n = unit(skin.even(skin.normals(), 0.018))
    where = dict(zip(names, joints))
    arms = held[:, [i for i, it in enumerate(names) if "Arm" in it or "Hand" in it]].sum(1)
    high = np.zeros(len(places))
    for side, sign in (("Left", 1.0), ("Right", -1.0)):
        mirror = np.array([sign, 1.0, 1.0])
        own = places[:, 0] * sign > -0.02
        # Both sides are the same, and across the middle they go over into each other.
        half = heights(places[own] * mirror, n[own] * mirror, arms[own], lambda name: where[side + name] * mirror)
        high[own] += half * ramp(places[own, 0] * sign, -0.012, 0.012)
    # What stands out already does so more: hills of about a finger's width, but no wrinkles.
    hills = ((skin.even(places, 0.006) - skin.even(places, HILL)) * n).sum(1)
    high += RELIEF * np.clip(hills, -0.005, 0.005) * np.clip(high / 0.006, 0, 1)
    # His head begins below the chin and higher up at the back of the neck; hands and feet stay as they are.
    x, y, z = places.T
    chin = 1.522 + 0.35 * y
    stays = ramp(z, chin - 0.062, chin + 0.004) * (arms < 0.5)
    hand = held[:, [i for i, it in enumerate(names) if "Hand" in it]].sum(1)
    high *= (1 - stays) * (1 - ramp(hand, 0.02, 0.25)) * ramp(z, 0.10, 0.16)
    high = skin.even(high, 0.005)[:, 0] * much
    return places + n * high[:, None], high
