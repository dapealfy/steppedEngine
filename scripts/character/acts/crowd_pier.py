"""What the men on the pier do: Rusli, who shouts at everybody, and Lex, who sits at its end and
has the noise. Each act is made for the body of the one who does it."""

from functools import lru_cache

import numpy as np

import rigs
from act import Act, attached
from body import RATE
from craft import flowing, planted, ramp
from crowd_acts import SITS, act
from hands import hands
from puppet import along, breathe, breathing, facing
from rigs import SIDES, X, Y, Z, Someone, about, back, chain, mul, rot, unit
from skin import skin_of
from stock import for_long, seated, standing
from turns import mixed, of_axes

# As in `CAST` of crates/assets/src/crowd/mix.rs.
LEX = Someone("male", size=1.03, build=-0.1, lift=0.0)
RUSLI = Someone("male", size=1.01, build=0.8, lift=0.0)

# The bollard that Lex sits on: how far its middle is behind him, and how high its head is so far
# from its middle.
BEHIND = 0.35
HEAD = ((0.0, 0.494), (0.07, 0.492), (0.09, 0.484), (0.11, 0.476), (0.13, 0.471), (0.15, 0.461), (0.17, 0.451), (0.24, 0.443), (0.26, 0.430))

# The cassette player: half as wide, as high and as thick as it is, and where on it the key is that
# he presses, seen from its middle: to its right, up and out of its front.
PLAYER = np.array([0.065, 0.1185, 0.024])
KEY = np.array([-0.010, -0.0925, 0.024])
# Where the end of the index is while the others are bent, seen from the wrist of somebody of
# size 1: along the hand, towards the thumb and out of the palm.
INDEX = np.array([0.2067, 0.0310, 0.0563])


def upon(body, sink=0.016):
    """Puts somebody who sits down onto the head of the bollard. The feet stay where they are."""
    skin = skin_of(body.rig)
    places = skin.at(body, skin.of(*SITS))
    far = np.hypot(places[..., 0], places[..., 2] + BEHIND)
    need = np.where(far < HEAD[-1][0], np.interp(far, *zip(*HEAD)) - places[..., 1], -np.inf).max(1) - sink
    stood = [(side, body.at(side + "Foot"), body[side + "Foot"].copy()) for side, _ in SIDES]
    body.hips[:, 1] += need
    for side, place, turn in stood:
        body.step(side, place, turn)


def across_lap(body, ahead):
    """Where something lies that lies across both thighs, so far ahead: how it is turned, with its
    top to his left and its front up, and where its middle is."""
    skin = skin_of(body.rig)
    places = skin.at(body.cut(0, 2 / RATE), skin.of("LeftUpLeg", "RightUpLeg"))[0]
    below = places[(np.abs(places[:, 0]) < PLAYER[1]) & (np.abs(places[:, 2] - ahead) < PLAYER[0])]
    highest = lambda slope: (below[:, 1] - slope * (below[:, 2] - ahead)).max()
    slope = min(np.linspace(-0.5, 0.5, 101), key=highest)
    face = unit(np.array([0, 1.0, -slope]))
    # Cloth and flesh give way a little.
    return of_axes(np.cross(X, face), X, face), np.array([0, highest(slope) - 0.004, ahead]) + face * PLAYER[2]


@lru_cache(None)
def on_bollard(seconds):
    """Lex on his bollard, with the cassette player across his lap and a hand on each end of it.
    Gives the body, how the player is turned and where it is."""
    rig = rigs.crowd(LEX)
    count = round(seconds * RATE) + 1
    full = breathing(count, 4.0)
    body = seated(rig, count, -0.335, 15 - 1.1 * full, facing(0, 3), ((0.150, 0.045, 13), (-0.135, -0.005, -11)))
    upon(body)
    turn, middle = across_lap(body, -0.040)
    on = lambda *it: middle + rot(turn, np.array(it, float))
    way = lambda *it: rot(turn, np.array(it, float))
    # Their fingers go over the edge that is further away from him.
    for side, left, spot, over in zip(("Left", "Right"), (1, -1), ((0.030, 0.082), (0.022, -0.068)), ((0.93, -0.30, 0.02), (0.90, 0.40, 0.02))):
        body.touch(side, on(*spot, PLAYER[2]), way(*over), way(0, 0, -1), elbow=(0.62 * left, -0.35, -0.70), out=0.046)
        body.roll(side)
    hands(body, "rests")
    return body, turn, middle


def player(body, turn, middle):
    """The cassette player on his thigh. Its own middle is at its lower end."""
    return attached(body.rig, "cassetteplayer", "LeftUpLeg", body, 0, turn, middle - rot(turn, Y) * PLAYER[1], tuple(2 * PLAYER))


@act
def perches(_):
    """He sits on a bollard, a cassette player across his lap and both hands on it, and looks out
    to sea."""
    body, *lies = on_bollard(8.0)
    body = body.copy()
    body.down = np.ones((body.count, 2), bool)
    turn = flowing(body.count, (0, 0), (2.6, -2.2), (5.6, 1.8), (8.0, 0))
    body.carry("Head", about(Y, np.radians(turn)))
    return Act(body, circle=True, holds=[player(body, *lies)])


@act
def presses(_):
    """He looks down at it, presses a key with one finger, and looks up again."""
    seconds, down = 4.0, 1.10
    calm, turn, middle = on_bollard(seconds)
    body, rig = calm.copy(), calm.rig
    count = body.count
    body.down = np.ones((count, 2), bool)
    bows = ramp(count, (0, 0), (0.05, 0), (0.72, 1), (1.55, 1), (2.55, 0), (99, 0))
    body.carry("Spine2", about(X, np.radians(5.0 * bows)))
    # From the wrist to the end of the index, while the hand points down at the key.
    points, palm = unit(rot(turn, np.array([0.55, 0.56, -0.60]))), rot(turn, np.array([-0.30, -0.36, -0.88]))
    palm = unit(palm - points * (palm @ points))
    thumb = -np.cross(palm, points)
    reach = (points * INDEX[0] + thumb * INDEX[1] + palm * INDEX[2]) * rig.who.size
    key = middle + rot(turn, KEY)
    over = lambda up, aside=0.0: (key + rot(turn, np.array([aside, 0, up])) - reach, points, palm)
    wrist, points, palm = along(
        calm, "Right", count, (0,), (0.22,), (0.78, *over(0.030, -0.006)), (down - 0.10, *over(0.024)), (down, *over(-0.002)), (down + 0.16, *over(-0.003)),
        (down + 0.32, *over(0.028)), (down + 1.02,), (99,),
    )
    body.reach("Right", wrist, elbow=(-0.62, -0.35, -0.70))
    body.hand("Right", points=points, palm=palm)
    body.roll("Right")
    hands(body, "rests")
    hands(body, "one", "Right", ramp(count, (0, 0), (0.24, 0), (0.62, 1), (down + 0.40, 1), (down + 0.85, 0), (99, 0)))
    nod = flowing(count, (0, 0), (0.10, 0), (0.62, 34), (1.50, 34), (2.45, -5), (3.2, -4), (seconds, 0))
    aside = flowing(count, (0, 0), (0.10, 0), (0.62, -8), (1.50, -8), (2.45, 1), (seconds, 0))
    head = facing(aside, 3 + nod)
    body.put("Neck", mixed(body["Spine2"], head, 0.5))
    body.put("Head", head)
    return Act(body, marks=[("presses", down)], holds=[player(calm, turn, middle)])


# How long he shouts, when he points at somebody, and when his arm is out to the side each time he
# waves them along.
BAWLS, POINTS, OUT = 6.7, (0.66, 1.08), (1.98, 2.70, 3.42)


def on_hip(body, side):
    """The back of a wrist on his hip, the fingers behind it and the elbow out."""
    left = 1.0 if side == "Left" else -1.0
    way = body["Hips"]
    at = lambda *it: rot(way, np.array(it, float) * [left, 1, 1])
    body.reach(side, body.at("Hips") + at(0.262, 0.045, 0.012), elbow=at(0.93, -0.05, -0.32))
    body.hand(side, points=at(-0.42, -0.30, 0.86), palm=at(-0.86, -0.28, -0.42))
    body.roll(side)


@act
def bawls(_):
    """The foreman stands with his legs apart and a hand on his hip. He shouts at somebody, points
    at them twice, waves them along to his right, once for every time he says it, and lets the
    arm fall against his thigh."""
    rig = rigs.crowd(RUSLI)
    count = round(BAWLS * RATE) + 1
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    places = ((0.255, 0.010, 0.26), (-0.250, -0.015, -0.30))
    body = planted(for_long(standing(rig), BAWLS), np.ones((count, 2), bool), places=places, stature=False)

    # How far his arm is out to the side: it goes there quickly and comes back more slowly.
    swings = [(1.28, 0.30), (OUT[0], 1.0)]
    for before, at in zip(OUT, OUT[1:]):
        swings += [(before + 0.08, 0.97), (at - 0.30, 0.02), (at, 1.0)]
    swings += [(OUT[-1] + 0.14, 0.97), (99, 0.97)]
    out = lambda ahead=0.0: flowing(count, *[(max(at - ahead, 0) if at < 99 else at, it) for at, it in swings])
    pointing = ramp(count, (0, 0), (0.12, 0), (0.58, 1), (1.24, 1), (1.70, 0), (99, 0))
    waving = ramp(count, (0, 0), (1.24, 0), (1.70, 1), (3.58, 1), (4.10, 0), (99, 0))
    raised = np.maximum(pointing, waving)
    # Each word goes through all of him: his chest comes forward with it.
    word = lambda at, long=0.13: np.exp(-(((np.arange(count) / RATE - at) / long) ** 2))
    words = sum(word(at) for at in (*POINTS, *(it - 0.06 for it in OUT))) + 0.7 * word(5.42) + word(5.86, 0.17)
    # Then he needs air for the next ones.
    air = curve((0, 0.35), (0.40, 0.45), (3.60, 0.0), (4.15, 0.0), (5.10, 1.0), (6.05, 0.1), (BAWLS, 0.35))

    # The trunk goes first, and the arm after it.
    aside = 15.0 * pointing + waving * (8.0 - 25.0 * out(0.09))
    leans = 0.028 * pointing - 0.034 * waving * out(0.12)
    pelvis = mixed(body["Hips"], facing(0.45 * aside, 0, 0), 0.75)
    chest = mixed(body["Spine2"], facing(aside, 1.5 + 4.5 * raised + 4.0 * words, 0.12 * aside), 0.80)
    body.trunk(pelvis=pelvis, chest=chest)
    # His weight is over the middle of his feet, and his legs are as good as straight.
    body.hips = np.stack([leans, body.hips[:, 1].mean() - 0.005 * words, 0.040 + 0.010 * raised + 0.012 * words], 1)
    body = planted(body, np.ones((count, 2), bool), places=places, stature=False)
    far = max(np.linalg.norm(body.at(side + "UpLeg") - body.at(side + "Foot"), axis=1).max() for side, _ in SIDES)
    body.hips[:, 1] += (0.994 * rig.leg - far) * 1.04
    body = planted(body, np.ones((count, 2), bool), places=places, stature=False)
    breathe(body, air, chest=3.5, shoulders=4.0)
    body.carry("RightShoulder", about(Z, np.radians(-9.0 * raised)))
    on_hip(body, "Left")

    # The right arm. At rest it hangs, a little away from a body that is as heavy as his.
    calm = body.copy()
    seen = lambda *it: np.stack(np.broadcast_arrays(*it), 1).astype(float)
    hangs = np.array([-0.125, -0.492, 0.060]), unit(np.array([0.10, -0.96, 0.26])), unit(np.array([0.95, 0.12, 0.10]))
    pushed = curve((0, 0), (0.30, 0.0), (0.52, 0.55), (POINTS[0], 1.0), (0.84, 0.35), (POINTS[1], 1.0), (1.30, 0.80))
    points_at = np.array([0.115, 0.055, 0.365]) + pushed[:, None] * np.array([0.060, -0.045, 0.118])
    swung = np.radians(48 - 112 * out())
    late = np.radians(52 - 126 * out(-0.055))
    elbow = np.array([-0.060, -0.185, 0.165]) + out()[:, None] * np.array([-0.165, 0.120, -0.045])
    waves = elbow + seen(np.sin(swung), 0.10 + 0.14 * out(), np.cos(swung)) * rig.fore * 0.97
    spot = hangs[0] + (points_at - hangs[0]) * pointing[:, None] * (1 - waving)[:, None] + (waves - hangs[0]) * waving[:, None]
    # It hits his thigh when he lets it fall, and comes away from it once.
    slaps = np.exp(-(((np.arange(count) / RATE - 4.34) / 0.10) ** 2))
    spot = spot + slaps[:, None] * np.array([-0.030, 0.012, 0.0]) + (words * (1 - raised))[:, None] * np.array([-0.030, 0.020, 0.050])
    body.reach("Right", body.at("RightArm") + spot, elbow=seen(-0.45 - 0.25 * waving, -0.85 + 0.35 * raised, -0.45 + 0.30 * waving))
    towards = lambda one, two, three: one + (two - one) * (pointing * (1 - waving))[:, None] + (three - one) * waving[:, None]
    points = towards(hangs[1], unit(np.array([0.34, -0.03 , 0.94])), seen(np.sin(late), 0.10 + 0.10 * out(-0.055), np.cos(late)))
    palm = towards(hangs[2], unit(np.array([0.50, -0.86, -0.20])), seen(np.cos(late), 0.10 + 0.45 * out(-0.055), -np.sin(late)))
    body.hand("Right", points=unit(points), palm=unit(palm))
    body.roll("Right")

    hands(body, "loose")
    hands(body, "rests", "Left")
    hands(body, "one", "Right", ramp(count, (0, 0), (0.22, 0), (0.55, 1), (1.30, 1), (1.62, 0), (99, 0)))
    hands(body, "open", "Right", ramp(count, (0, 0), (1.30, 0), (1.62, 1), (3.62, 1), (4.10, 0), (99, 0)))

    # He looks at whoever it is, then to where they are to go, and back at the others.
    turn = curve((0, 4), (0.45, 19), (1.45, 19), (2.05, 6), (2.60, 10), (3.40, -26), (4.05, -26), (4.80, -4), (5.35, 12), (6.1, 12), (BAWLS, 4))
    up = curve((0, 1), (0.50, -5), (1.40, -5), (2.6, -3), (4.0, -3), (4.7, 5), (5.35, -3), (6.0, -3), (BAWLS, 1))
    head = facing(turn, up + 4.0 * words, -4.0 * pointing + 3.0 * waving)
    body.put("Neck", mixed(body["Spine2"], head, 0.5), 0.92)
    body.put("Head", head, 0.92)
    return Act(body, circle=True, marks=[("points", it) for it in POINTS] + [("waves", it) for it in OUT])
