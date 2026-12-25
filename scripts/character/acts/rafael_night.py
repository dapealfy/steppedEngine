"""What Rafael does in the night in which he gets rid of Bobby's car, and in his room after it."""

from dataclasses import replace
from functools import lru_cache

import numpy as np

import rigs
from act import Act, attached, gripped, lying
from body import RATE, Body
from craft import at_times, flowing, from_stand, like, planted, ramp, worn
from hands import hands
from puppet import along, breathe, breathing, facing, laid, posed, rests
from rafael_acts import SITS, act
from rafael_chapter import END, END_FREE, END_HAND, PICK, PICK_HAND, WAD, WAD_HAND
from rigs import SIDES, X, Y, Z, about, back, chain, mul, rot, unit
from skin import skin_of
from stock import for_long, on_one_leg, standing
from turns import mixed, of_axes

# The lid of the boot, as a cut along the car: how far each corner is in front of the end of its
# bumper, and how high, while the car rolls. It is Bobby's, measured on its model.
LID = np.array([(0.236, 0.700), (0.246, 0.786), (0.262, 0.808), (0.268, 0.842), (0.284, 0.861), (0.322, 0.865), (0.400, 0.880), (0.520, 0.888), (0.800, 0.905)])
# Where that end is, ahead of him.
BUMPER = 0.63
# The car goes that many metres in the first second, and four times as many in two.
GOES = 1.556


def on_ball(body, side, ball, out, heel):
    """A foot whose ball is at a place, pointing so far to the left, and whose heel is so far up,
    in degrees."""
    out, heel = np.radians(out), np.radians(np.maximum(heel, 0))
    turn = mul(about(Y, np.broadcast_to(out, (body.count,))), about(X, np.broadcast_to(heel, (body.count,))))
    left = 1.0 if side == "Left" else -1.0
    body.step(side, ball - rot(turn, body.rig.ball), turn, knee=(0.18 * left, 0.1, 1))
    body.toes(side, np.clip(heel, 0, 0.9))


def outline(line):
    """How far places are from something whose outline is that line, a cut along z: less than
    nothing inside of it."""
    a, b = line[:-1], line[1:]
    long = np.linalg.norm(b - a, axis=1)
    along = (b - a) / long[:, None]
    out = np.stack([-along[:, 1], along[:, 0]], 1)

    def far(places):
        from_a = places[..., None, [2, 1]] - a
        on = np.clip((from_a * along).sum(-1), 0, long)
        off = np.linalg.norm(from_a - on[..., None] * along, axis=-1)
        nearest = off.argmin(-1)[..., None]
        inside = np.take_along_axis((from_a * out).sum(-1), nearest, -1) < 0
        return np.where(inside, -1, 1)[..., 0] * np.take_along_axis(off, nearest, -1)[..., 0]

    return far


FINGERS = ("Index", "Middle", "Ring", "Pinky")


def laid_down(one, side, far, bend, sink=0.0015, **shape):
    """The shape of a hand whose fingers lie on something: each bends at its root until it is there,
    and the thumb comes over to it. `one` has a single moment in which the palm is already there,
    and `far` says how far places are from that thing."""
    skin, bend = skin_of(one.rig), [list(it) for it in bend]
    ends = lambda name: skin.of(*[f"{side}Hand{name}{joint}" for joint in (2, 3)])
    lift = 0.0

    def least(name):
        one.grip(side, bend=bend, lift=lift, **shape)
        return far(skin.at(one, ends(name))[0]).min() < -sink

    for number, name in enumerate(FINGERS):
        low, high = -12.0, 75.0
        for _ in range(11):
            bend[number][0] = (low + high) / 2
            low, high = (low, bend[number][0]) if least(name) else (bend[number][0], high)
    low, high = -0.8, 0.4
    for _ in range(11):
        lift = (low + high) / 2
        low, high = (low, lift) if least("Thumb") else (lift, high)
    return dict(bend=bend, lift=lift, **shape)


def against(body, side, far, off, bend, share=1.0, moment=0, sink=0.003, **shape):
    """Lays a hand flat against something `off` further away: the palm comes out of it, or goes to
    it, until only its skin gives way, and then the fingers. `moment` is one in which it lies there
    with its whole share."""
    rig, skin = body.rig, skin_of(body.rig)
    palm = skin.of(side + "Hand", *[f"{side}Hand{it}1" for it in FINGERS])
    away = unit(-rot(body[side + "Hand"], rig.palm[side]) * [0, 1, 1])
    found = dict(bend=bend, **shape)
    for _ in range(4):
        body.grip(side, share, **found)
        least = far(skin.at(body, palm) - off[:, None]).min(1)
        body.reach(side, body.at(side + "Hand") - away * ((least + sink) * share)[:, None])
        found = laid_down(at_times(body, np.array([moment])), side, lambda places: far(places - off[moment]), bend, **shape)
    body.grip(side, share, **found)


@act
def pushes(rig):
    """He pushes a car with both hands on the lid of its boot. For two seconds nothing moves, then
    it gives way, he stumbles two steps after it and stands there."""
    rolls, lets_go, seconds = 2.10, 2.56, 6.2
    count = round(seconds * RATE) + 1
    at = np.arange(count) / RATE
    stand = standing(rig)
    car = GOES * np.maximum(at - rolls, 0) ** 2
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))

    # He leans into it twice, the second time with all he has, and follows as it goes.
    lean = curve((0, 57), (0.25, 58), (0.95, 62), (1.30, 65), (1.55, 61), (1.95, 66), (2.12, 66), (2.36, 64), (2.60, 50), (3.0, 24), (3.5, 9), (4.2, 4))
    high = curve((0, 0.822), (0.2, 0.820), (0.95, 0.765), (1.30, 0.752), (1.55, 0.765), (1.95, 0.742), (2.12, 0.742), (2.36, 0.758), (2.60, 0.800), (2.85, 0.835), (3.3, 0.885), (3.9, 0.916))
    gone = curve(
        (0, 0.100), (0.2, 0.098), (0.95, 0.092), (1.30, 0.108), (1.55, 0.085), (1.95, 0.122), (2.10, 0.128), (2.28, 0.175), (2.45, 0.275), (2.62, 0.405), (2.85, 0.545),
        (3.15, 0.630), (3.6, 0.665), (4.2, 0.660),
    )
    aside = curve((0, 0.010), (0.35, 0.035), (0.95, 0.004), (2.1, 0.0), (2.5, -0.030), (2.9, 0.030), (3.4, 0.045), (4.0, 0.010))
    # The nearer he is to giving all he has, the more everything trembles.
    strain = ramp(count, (0, 0), (0.95, 0.35), (1.30, 1), (1.55, 0.3), (1.95, 1), (2.10, 1), (2.22, 0), (99, 0))
    shake = lambda fast, first: np.sin(2 * np.pi * fast * at + first) * np.sin(2 * np.pi * 1.7 * at + 2 * first)
    head = curve((0, 38), (0.5, 48), (1.0, 70), (1.30, 80), (1.55, 72), (1.95, 84), (2.12, 82), (2.36, 58), (2.60, 34), (3.0, 16), (3.6, 10), (4.4, 11))
    body = posed(
        rig, count, np.stack([aside, high + 0.0012 * strain * shake(9.0, 0.4), gone], 1),
        facing(2.0 * strain, 0.74 * lean, 0), facing(3.0 * strain, lean + 0.35 * strain * shake(8.0, 1.0), 0), facing(0, head + 0.6 * strain * shake(7.0, 2.0), 0),
    )
    # Afterwards he is out of breath.
    full = np.where(at < 2.3, 0.3 * breathing(count, 1.3), breathing(count, 1.45, first=0.55))
    much = ramp(count, (0, 0.5), (2.2, 0.3), (2.9, 1), (4.4, 0.85), (6.2, 0.5))
    breathe(body, full * much, chest=4.2, shoulders=6.0)

    # His right foot goes back, and pushes with its ball. Later it is the first one that follows.
    ground = lambda *corners: curve(*[(second, (x, up, z)) for second, x, up, z in corners])
    right = ground(
        (0, -0.125, 0, 0.02), (0.14, -0.125, 0, 0.02), (0.36, -0.140, 0.055, -0.22), (0.56, -0.150, 0, -0.400), (2.20, -0.150, 0, -0.400), (2.40, -0.125, 0.085, 0.03),
        (2.58, -0.110, 0, 0.440), (3.10, -0.110, 0, 0.440), (3.32, -0.125, 0.045, 0.62), (3.52, -0.145, 0, 0.755),
    )
    left = ground((0, 0.120, 0, 0.235), (2.52, 0.120, 0, 0.235), (2.74, 0.120, 0.065, 0.55), (2.95, 0.135, 0, 0.805))
    on_ball(body, "Right", right, curve((0, -14), (0.56, -20), (2.2, -20), (2.58, -8), (3.1, -8), (3.52, -14)), curve(
        (0, 0), (0.10, 4), (0.36, 34), (0.56, 20), (0.95, 26), (1.30, 38), (1.55, 30), (1.95, 43), (2.10, 45), (2.26, 60), (2.42, 24), (2.56, 0), (3.0, 4), (3.14, 26), (3.34, 20), (3.52, 0),
    ))
    on_ball(body, "Left", left, curve((0, 10), (2.52, 10), (2.95, 14)), curve((0, 0), (2.30, 0), (2.50, 26), (2.72, 30), (2.93, 0)))
    body.down = np.ones((count, 2), bool)

    # Both hands lie over the edge of the lid, the heels against it and the fingers on top.
    on = ramp(count, (0, 1), (lets_go - 0.03, 1), (lets_go + 0.10, 0), (99, 0))
    lid, off = outline(LID), (BUMPER + car)[:, None] * Z
    for side, out in SIDES:
        body.carry(side + "Shoulder", about(rot(body["Spine2"], Y), np.radians(-out * 13 * ramp(count, (0, 1), (lets_go, 1), (3.1, 0), (99, 0)))))
        spot = np.stack([0 * car + out * 0.205, 0 * car + 0.885, BUMPER + 0.205 + car], 1)
        body.reach(side, spot, elbow=(0.75 * out, -0.55, -0.15))
        body.hand(side, (-0.13 * out, 0.42, 0.90), (0, -0.90, 0.42))
    hands(body, "flat")
    for side, _ in SIDES:
        against(body, side, lid, off, ((20, 6, 3), (20, 6, 3), (20, 7, 3), (20, 8, 4)), on, 90, spread=5, thumb=(0.25, 0.10, 0.05), across=-0.25)

    # Then they fall, swing a little and hang.
    hangs = like(body, stand)
    for side, out in SIDES:
        late = 0.0 if out > 0 else 0.05
        falls = ramp(count, (0, 0), (lets_go + 0.05 + late, 0), (3.30 + late, 1), (99, 1))
        worn(body, hangs, side + "Arm", side + "ForeArm", side + "Hand", share=falls, hangs=True)
        swings = curve((0, 0), (2.9, 0), (3.25 + late, 11), (3.62 + late, -5), (3.95 + late, 2), (4.3, 0))
        arm = about(X, np.radians(swings))
        for name in (side + "Arm",):
            body.carry(name, arm)
    hands(body, "loose", share=ramp(count, (0, 0), (lets_go, 0), (3.2, 1), (99, 1)))
    body = from_stand(body, stand, 0, 1.1)
    way = 0.655 * ramp(count, (0, 0), (rolls, 0), (3.5, 1), (99, 1))
    return Act(body, marks=[("rolls", rolls)], way=(way[:, None] * Z, 0 * way))


# The parcel, as wide, high and deep as it is with its string, and how it lies on his right hand:
# he has the hand below its middle, and his fingers point to its far left corner.
PARCEL = (0.31, 0.13, 0.22)
UNDER, SLANT = 0.100, np.radians(44)


@lru_cache(None)
def below(side):
    """A flat hand with something on it: the shape of its fingers, and how far the ground of that
    is above the wrist, out of the palm."""
    rig = rigs.rafael()
    one, skin, wrist = Body(rig, 1), skin_of(rig), rig.at(side + "Hand")
    out = lambda places: (places - wrist) @ rig.palm[side]
    high = out(skin.at(one, skin.of(side + "Hand", *[f"{side}Hand{it}1" for it in FINGERS]))[0]).max() - 0.003
    shape = laid_down(one, side, lambda places: high - out(places), ((0, 5, 3),) * 4, spread=6, thumb=(0.10, 0.10, 0.05), across=-0.35)
    return shape, high


def on_hand(rig, side="Right"):
    """The parcel on his flat hand, with its label away from him."""
    return gripped(rig, "parcel", side, up=(0, 0, 1), face=(np.cos(SLANT), np.sin(SLANT), 0), at=(UNDER, 0, below(side)[1]), size=PARCEL)


def looks(body, there, share=0.72, aside=0.0):
    """His head turns to a place, as seen from the chest, because he looks down and the way there
    has no left or right any more. It goes `share` of the way, and his eyes do the rest."""
    chest = body["Spine2"]
    way = rot(back(chest), unit(there - body.at("Head", np.array([0, 0.09, 0.09]))))
    left, up = np.arctan2(way[:, 0], way[:, 2]), np.arctan2(way[:, 1], np.hypot(way[:, 0], way[:, 2]))
    head = chain(chest, about(Y, share * left), about(X, -share * up), about(Z, np.radians(aside)))
    body.put("Neck", mixed(chest, head, 0.5))
    body.put("Head", head)


def has_parcel(body, hand=0.0, full=0.0):
    """He stands there with the parcel on his right hand, which is so far above where it usually
    is, and looks at it. Gives how the parcel lies there, and its pose."""
    much = np.zeros(body.count) + hand
    # What he has in front of him pulls him forward, so he leans back a little, and more so while
    # he lifts it.
    body.trunk(pelvis=body["Hips"], chest=chain(about(X, np.radians(4.0 - 30 * much)), about(Z, np.radians(1.5 + 0 * much)), body["Spine2"]))
    body.carry("RightShoulder", about(Z, np.radians(3.0 - 45 * much)))
    # The weight wants to stay where it is, so the hand tips a little when it turns round.
    tips = np.radians(np.clip(-0.9 * np.gradient(np.gradient(much)) * RATE**2, -6, 6))
    turn = mul(np.tile(about(Y, np.radians(3.0)), (body.count, 1)), about(X, tips))
    middle = np.stack([0 * much - 0.085, 1.070 + much + 0.004 * full, 0.340 - 0.12 * much], 1)
    return on_hand(body.rig), middle, turn


@act
def weighs(rig):
    """He has a parcel on his right hand and looks at it. Twice he lets it sink and lifts it
    again, as if it told him what is in it."""
    seconds = 5.0
    body, full = on_one_leg(rig, seconds, "Left", 0.7)
    lifted = flowing(body.count, (0, 0), (0.75, 0), (1.12, -0.058), (1.50, 0.022), (1.90, -0.050), (2.30, 0.016), (2.75, 0), (seconds, 0))
    box, middle, turn = has_parcel(body, lifted, full)
    looks(body, middle + 0.10 * Y)
    box.bring(body, middle, rot(turn, Y), rot(turn, Z), elbow=(-0.45, -0.85, -0.25))
    hands(body, "loose")
    body.grip("Right", **below("Right")[0])
    return Act(body, circle=True, holds=[box])


# Where he puts it down: the middle of its ground, seen from where he stands.
DOWN = np.array([-0.04, 0.60, 0.62])


@act
def puts(rig):
    """He puts the parcel down in front of him, as low as the floor of a boot and behind its sill:
    its left edge comes down first, and then he draws his hand out from under it, to his right."""
    meets, puts_, seconds = 1.12, 1.44, 3.0
    count = round(seconds * RATE) + 1
    at = np.arange(count) / RATE
    first, full = on_one_leg(rig, 5.0, "Left", 0.7)
    stand = standing(rig)
    body = for_long(first, seconds)
    box, begins, turned_ = has_parcel(body, 0.0, full[:count])
    calm = body.copy()
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))

    # Down to it from the hips, which go back for it, and with hardly bent knees: in front of
    # them there may be a bumper.
    over = curve((0, 0), (0.10, 0), (1.05, 73), (1.45, 75), (2.55, 4), (2.9, 0))
    yaw = curve((0, 0), (1.05, 9), (1.45, 4), (2.4, 0))
    aside = curve((0, 0), (0.5, 1), (1.05, 6), (1.45, 11), (2.3, 0))
    bent = lambda much: chain(about(Y, np.radians(yaw * much)), about(Z, np.radians(-aside * much)), about(X, np.radians(over * much)))
    body.trunk(pelvis=chain(bent(0.62), calm["Hips"]), chest=chain(bent(1.0), calm["Spine2"]))
    body.hips = calm.hips + np.stack([-0.002 * aside, -0.0011 * over, -0.0009 * over], 1)
    planted(body, body.down, stature=False)
    body.carry("RightShoulder", about(rot(body["Spine2"], Y), np.radians(0.24 * over)))

    # The pose of the parcel: it goes there, and turns around its left edge.
    wide = PARCEL[0] / 2
    tilt = np.radians(17.0) * curve((0, 0), (0.35, 0), (meets, 1), (puts_ - 0.05, 0.20), (puts_, 0))
    lies = DOWN + wide * np.stack([1 - np.cos(tilt), np.sin(tilt), 0 * at], 1)
    goes = ramp(count, (0, 0), (0.08, 0), (meets, 1), (99, 1))[:, None]
    middle = begins + (lies - begins) * goes + 0.05 * np.sin(np.pi * goes) * np.array([0, 0.4, 1.0])
    turn = mixed(turned_, about(Z, -tilt), ramp(count, (0, 0), (meets - 0.1, 1), (99, 1)))
    # His hand is below it until the last fingertip is out. Then it rises over the sill, and goes
    # home from there.
    out = ramp(count, (0, 0), (meets - 0.03, 0), (puts_ + 0.01, 1), (99, 1))
    back_ = out[:, None] * rot(turn, np.array([0.250, 0, 0.020]))
    rises = curve((0, 0), (puts_ - 0.02, 0), (puts_ + 0.34, 0.26), (puts_ + 0.9, 0.34))
    below_ = ramp(count, (0, 1), (puts_ + 0.32, 1), (puts_ + 1.05, 0), (99, 0))
    looks(body, middle + 0.06 * Y, 0.62)
    arm = body.copy()
    box.bring(arm, middle - back_ + rises[:, None] * [-0.15, 1, -0.30], rot(turn, Y), rot(turn, Z), elbow=(-0.55, -0.70, -0.30))
    # Empty, it hangs from the wrist.
    empty = ramp(count, (0, 0), (puts_ + 0.02, 0), (puts_ + 0.42, 1), (99, 1))
    arm.hand("Right", points=arm.at("RightHand") - arm.at("RightForeArm"), palm=(0.85, 0.10, 0.10), share=empty)
    for name in ("RightArm", "RightForeArm", "RightHand"):
        body.put(name, mixed(body[name], arm[name], below_))
    hands(body, "loose")
    body.grip("Right", 1 - empty, **below("Right")[0])

    # The other hand holds him up on his thigh.
    knee = body.at("LeftUpLeg") * 0.42 + body.at("LeftLeg") * 0.58 + rot(body["LeftUpLeg"], np.array([0.030, 0.02, 0.115]))
    leans = ramp(count, (0, 0), (0.15, 0), (0.85, 1), (1.50, 1), (2.25, 0), (99, 0))
    body.reach("Left", knee, leans, elbow=(0.9, 0.1, -0.35))
    body.hand("Left", points=(-0.45, -0.70, 0.55), palm=rot(body["LeftUpLeg"], -Z), share=leans)
    body = from_stand(body, stand, 0, 0.9)

    whole = lambda moment: (moment / RATE, moment / RATE)
    leaves, rests = round(meets * RATE), round(puts_ * RATE)
    holds = [replace(box, seconds=(0.0, leaves / RATE))]
    holds += [lying(rig, "parcel", body, middle[it], PARCEL, *whole(it), at=it / RATE, turn=turn[it]) for it in range(leaves + 1, rests)]
    holds.append(lying(rig, "parcel", body, DOWN, PARCEL, puts_, 1e6))
    return Act(body, marks=[("puts", puts_)], holds=holds)


# Bobby's watch across both hands: the pinch is so far from the middle of its case, and so far in
# front of its back. Each hand has it like the end of the ticket, two fingers behind it and the
# thumb on its front, but its fingers cross the bracelet at an angle.
WATCH, PINCH, INNER = (0.024, 0.19, 0.010), 0.052, 0.0032
ACROSS = np.radians(-46)
# While they turn it, the thumb is off and the fingers make room.
ROLLING = {**END_FREE, "bend": ((-9, 26, 13), (6, 14, 8), (13, 21, 10), (20, 27, 12))}


def by_bracelet(rig, side):
    """How the bracelet lies in one of his hands. Its y goes on from there to the other hand, and
    its front looks at the thumb."""
    up, face = unit(np.array(END["up"])), np.array(END["face"])
    face = unit(face - up * (face @ up))
    up = np.cos(ACROSS) * up + np.sin(ACROSS) * np.cross(face, up)
    return gripped(rig, "watch", side, up=up, face=face, at=END["at"], size=WATCH)


@act
def turns(rig):
    """He has the watch in both hands and looks at its face. Then his thumbs lift the edge that is
    nearer to him, it goes over, and he reads what is engraved on its back."""
    turns_, over, reads, seconds = 1.55, 2.20, 2.45, 5.4
    body, full = on_one_leg(rig, seconds, "Right", 0.6)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    body.trunk(pelvis=body["Hips"], chest=chain(about(X, np.radians(curve((0, 5), (2.3, 5), (3.1, 8)))), body["Spine2"]))

    # Its front, or later its back, looks up at his eyes. To read it he holds it a little higher.
    tilt = np.radians(curve((0, -33), (2.3, -33), (3.1, -40)))
    turned_ = np.pi * ramp(count, (0, 0), (turns_, 0), (over, 1), (99, 1))
    middle = np.stack([0 * full, curve((0, 1.205), (2.3, 1.205), (3.1, 1.232)) + 0.003 * full, curve((0, 0.345), (2.3, 0.345), (3.1, 0.332))], 1)
    lies = lambda roll: mul(about(X, tilt + roll), np.tile(of_axes(Z, X, Y), (count, 1)))
    # Its twelve is on his left. It is edgewise for a moment, and stands higher then.
    now = lies(turned_)
    centre = middle + (0.007 * np.sin(turned_))[:, None] * rot(lies(0 * tilt), Z)
    place = centre - rot(now, Z) * 0.0045

    opens = ramp(count, (0, 0), (turns_ - 0.15, 0), (turns_ + 0.10, 1), (over - 0.14, 1), (over + 0.10, 0), (99, 0))
    wrists = np.radians(curve((0, 0), (turns_ - 0.20, 0), (turns_ + 0.05, -9), (over - 0.12, 13), (over + 0.35, 0)))
    for side, out in SIDES:
        hand = lies(wrists)
        spot = middle + rot(hand, Y) * PINCH * out + rot(hand, Z) * ((INNER - 0.0045) - 0.011 * opens)[:, None]
        body.carry(side + "Shoulder", np.tile(about(rot(body["Spine2"][0], Y), np.radians(-out * 6)), (count, 1)))
        by_bracelet(rig, side).bring(body, spot, rot(hand, Y) * -out, rot(hand, Z), elbow=(0.42 * out, -0.90, -0.12))
    looks(body, middle, 0.74)
    hands(body, "loose")
    for side, _ in SIDES:
        body.grip(side, 1.0, **END_HAND)
        body.grip(side, opens, **ROLLING)

    first, last = round((turns_ - 0.15) * RATE), round((over + 0.12) * RATE)
    held = lambda moment, *seconds: attached(rig, "watch", "LeftHand", body, moment, now[moment], place[moment], WATCH, seconds)
    holds = [held(0, 0.0, first / RATE)]
    holds += [held(it, it / RATE, it / RATE) for it in range(first + 1, last)]
    holds.append(held(last, last / RATE, 1e6))
    return Act(body, marks=[("turns", turns_), ("reads", reads)], holds=holds)


# His bed at Komang's, seen from where he stands with his back to it: how far behind him its edge
# is, and how far to his right the middle of its length.
EDGE, MIDDLE = 0.20, 0.25
# The five heaps on it: how far to his right and behind him the middle of each is, and how far
# its notes are turned to his right.
HEAPS = ((0.300, 0.508, 92), (0.378, 0.458, 87), (0.455, 0.506, 94), (0.531, 0.455, 88), (0.607, 0.500, 93))
# How far each is turned when his hand has pulled them together.
AWRY = (109, 121, 112, 126, 115)
# How wide, high and deep a heap is, and how far the note on top is above its ground.
HEAP, ON_TOP = (0.140, 0.004, 0.066), 0.0050


def mattress(places):
    """How high the mattress is at these places. It is drawn as a net of corners, see `bed` in
    komang/room.rs, and sags a little in its middle."""
    u, v = np.meshgrid(np.arange(13) / 12, np.arange(21) / 20, indexing="ij")
    edge = (np.minimum(4 * u * (1 - u), 1) * np.minimum(6 * v * (1 - v), 1)) ** 0.25
    high = 0.32 + (0.125 - 0.012 * np.sin(3.1 * v)) * edge
    u = np.clip((-places[..., 2] - EDGE - 0.02) / 0.86, 0, 1) * 12
    v = np.clip((0.98 - MIDDLE - places[..., 0]) / 1.96, 0, 1) * 20
    a, b = np.minimum(u.astype(int), 11), np.minimum(v.astype(int), 19)
    u, v = u - a, v - b
    return (high[a, b] * (1 - v) + high[a, b + 1] * v) * (1 - u) + (high[a + 1, b] * (1 - v) + high[a + 1, b + 1] * v) * u


def on_mattress(right, behind, turned, tilt=0.0):
    """How a heap lies there, and where its ground has its middle: along the mattress, and so high
    that none of it is inside. `tilt` lifts the side that is nearer to him."""
    yaw = np.radians(-turned)
    ahead, along = np.array([np.sin(yaw), 0, np.cos(yaw)]), np.array([np.cos(yaw), 0, -np.sin(yaw)])
    middle = np.array([-right, 0, -behind])
    a, b = (it.ravel() for it in np.meshgrid(np.linspace(-0.5, 0.5, 9) * HEAP[0], np.linspace(-0.5, 0.5, 5) * HEAP[2]))
    spots = middle + a[:, None] * along + b[:, None] * ahead
    high = mattress(spots)
    level, slope_x, slope_z = np.linalg.lstsq(np.stack([0 * a + 1, spots[:, 0] - middle[0], spots[:, 2] - middle[2]], 1), high, rcond=None)[0]
    level += (high - level - slope_x * (spots[:, 0] - middle[0]) - slope_z * (spots[:, 2] - middle[2])).max()
    up = unit(np.array([-slope_x, 1, -slope_z]))
    front = unit(ahead - up * (ahead @ up))
    lies = mul(about(Z, np.array(tilt)), of_axes(np.cross(up, front), up, front))
    return lies, middle + Y * (level + 0.5 * HEAP[2] * np.sin(tilt))


def on_thigh(body, side, along_, turned, off):
    """Where a wrist is, where it points and where its palm looks when the hand lies on a thigh:
    so far along it from the hip to the knee, turned to the other one by so many degrees."""
    left = 1.0 if side == "Left" else -1.0
    hip, knee = body.at(side + "UpLeg"), body.at(side + "Leg")
    ahead = unit(knee - hip)
    up = rot(body[side + "UpLeg"], Z)
    up = unit(up - ahead * (up * ahead).sum(-1, keepdims=True))
    inwards = np.cross(up, ahead) * -left
    points = np.cos(np.radians(turned)) * ahead + np.sin(np.radians(turned)) * inwards
    return hip + (knee - hip) * along_ + up * off, points, -up


@act
def heaps(rig):
    """He sits on the edge of his bed and counts the last five notes onto five heaps on the
    mattress to his right, one onto each. He looks at them, and then he pulls them all together
    again and leaves his hand on them."""
    seconds, laying = 12.0, (0.83, 1.89, 2.97, 4.22, 5.66)
    takes = (0.25, 1.30, 2.36, 3.60, 5.02)
    pulls, pulled, pats = 9.10, 10.05, 10.66
    count = round(seconds * RATE) + 1
    full = breathing(count, 4.0)
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))

    # He turns to them from his hips and leans over, further for those that are further away.
    far = [(0, 0.15)]
    for number, (take, at) in enumerate(zip(takes, laying)):
        far += [(take, 0.12), (at, 0.30 + 0.12 * number)]
    far = curve(*far, (6.6, 0.20), (8.1, 0.20), (pulls - 0.12, 1.95), (pulls + 0.05, 1.95), (pulled, 0.55), (pats, 0.45), (11.4, 0.38))
    chest = facing(-44 - 9 * far, 15 + 15 * far - 0.8 * full, 9 + 8 * far)
    body = posed(rig, count, (0, 0.55, -0.36), facing(-13 - 5 * far, 1 + 2 * far, 2 + 12 * far), chest, facing(-70, 30))
    for side, left, (x, z, out) in zip(("Left", "Right"), (1, -1), ((0.150, 0.045, 3), (-0.200, -0.020, -20))):
        body.step(side, (x, rig.ankle, z), facing(out), knee=(0.20 * left - 0.08, 0.2, 1))
    body.down = np.ones((count, 2), bool)
    rests(body, 0.424, SITS, within=lambda places: places[..., 2] < -0.33)

    # Where the notes in his left hand are, above his right thigh, and how they are turned there.
    # When all are gone, that hand goes home to its own thigh.
    way = about(Y, np.radians(-42.0))
    wad = np.array([-0.120, 0.712, -0.125])
    money = gripped(rig, "money", "Left", **WAD)
    slants = tuple(rot(way, np.array(it)) for it in ((-0.96, 0.02, 0.26), (0.0, 0.93, -0.36)))
    calm = body.copy()
    empty = ramp(count, (0, 0), (laying[-1] - 0.38, 0), (laying[-1] + 0.60, 1), (99, 1))
    over = empty[:, None]
    has, lies_there = money.hand(rig, wad, *slants), on_thigh(calm, "Left", 0.76, 12, 0.124)
    wrist, points, palm = (a + (b - a) * over for a, b in zip(has, lies_there))
    elbow = np.array([0.75, -0.62, 0.10]) * (1 - over) + np.array([0.40, -0.20, -0.90]) * over
    body.reach("Left", wrist + np.array([0.02, 0.05, 0.02]) * np.sin(np.pi * over), elbow=elbow)
    body.hand("Left", points=unit(points), palm=unit(palm))
    body.roll("Left")

    # The right hand takes one note after the other and lays each onto its heap.
    note = gripped(rig, "bills.1.a", "Right", **PICK)
    lies = [on_mattress(*it) for it in HEAPS]
    slanted = tuple(rot(way, np.array(it)) for it in ((0.0, 0.93, -0.36), (0.0, 0.36, 0.93)))
    holds_it = lambda place, slants: note.hand(rig, place, *slants)
    from_ = wad + rot(way, np.array([0, 0.004, -0.001]))
    corners = [(0, *holds_it(from_ + [0, 0.026, 0], slanted))]
    for number, (take, at, (turn, spot)) in enumerate(zip(takes, laying, lies)):
        flat = rot(turn, Y), rot(turn, Z)
        spot = spot + flat[0] * ON_TOP
        corners += [(take - 0.09, *holds_it(from_ + [0, 0.022, 0], slanted))] if number else []
        corners += [
            (take, *holds_it(from_, slanted)), (take + 0.20, *holds_it(from_ + (spot - from_) * [0.25, 0, 0.25] + [0, 0.030, 0], slanted)),
            (at - 0.12, *holds_it(spot + [0.006, 0.032, 0], flat)), (at, *holds_it(spot, flat)), (at + 0.06, *holds_it(spot, flat)),
            (at + 0.17, *holds_it(spot + [0.026, 0.044, 0.006], flat)),
        ]
    resting = on_thigh(calm, "Right", 0.73, 12, 0.126)
    corners += [(second, *(it[round(second * RATE)] for it in resting)) for second in (6.65, 7.9)]
    # On its edge behind the last heap, its palm to him, and then it comes back with all of them.
    points, palm = unit(np.array([-0.42, -0.14, 0.90])), unit(np.array([0.90, -0.10, 0.42]))
    broom = lambda right, up=0.0: (np.array([-right, 0.476 + up, -0.500]) - points * 0.105 - palm * 0.020, points, palm)
    corners += [(8.60, *broom(0.650, 0.10)), (pulls - 0.12, *broom(0.690, 0.014)), (pulls, *broom(0.680)), (pulled, *broom(0.440)), (pulled + 0.06, *broom(0.440))]
    flat = unit(np.array([-0.88, -0.14, -0.45])), unit(np.array([-0.10, -0.98, 0.10]))
    corners += [(pulled + 0.30, np.array([-0.262, 0.552, -0.470]), *flat), (pats, np.array([-0.262, 0.500, -0.470]), *flat), (99, np.array([-0.262, 0.500, -0.470]), *flat)]
    wrist, points, palm = along(calm, "Right", count, *corners)
    body.reach("Right", wrist, elbow=(-0.36, -0.40, -0.74))
    body.hand("Right", points=points, palm=palm)
    body.roll("Right")

    hands(body, "loose")
    body.grip("Left", 1 - empty, **WAD_HAND)
    hands(body, "rests", "Left", empty)
    body.grip("Right", ramp(count, (0, 1), (laying[-1] + 0.10, 1), (laying[-1] + 0.45, 0), (99, 0)), **PICK_HAND)
    hands(body, "rests", "Right", ramp(count, (0, 0), (6.0, 0), (6.6, 1), (7.95, 1), (8.4, 0), (99, 0)))
    hands(body, "flat", "Right", ramp(count, (0, 0), (8.2, 0), (8.7, 1), (99, 1)))
    laid(body, "Right", 0.434, ramp(count, (0, 0), (pulls - 0.12, 0), (pulls, 1), (pulled + 0.04, 1), (pulled + 0.16, 0), (99, 0)))
    laid(body, "Right", 0.449, ramp(count, (0, 0), (pats - 0.16, 0), (pats, 1), (99, 1)))

    # His eyes are ahead of the hand, and go over all of them when he is done.
    there = [(0, lies[0][1])]
    for take, at, (_, spot) in zip(takes, laying, lies):
        there += [(take, from_ + (spot - from_) * 0.55), (at - 0.25, spot), (at + 0.10, spot)]
    there += [(6.4, lies[4][1]), (7.9, lies[0][1]), (8.6, lies[3][1]), (pulls, lies[4][1]), (pulled, lies[1][1]), (99, lies[0][1])]
    looks(body, flowing(count, *there), 0.66)

    # What his hand meets goes along with it, slides onto the next heap and takes that along too.
    first, last, end = round(pulls * RATE) - 6, round(pulled * RATE), round((pats + 0.06) * RATE)
    hand = body.at("RightHand") + rot(body["RightHand"], rig.points["Right"] * 0.105 + rig.palm["Right"] * 0.034)
    front = np.minimum.accumulate(-hand[first : last + 1, 0])
    right = np.array([it[0] for it in HEAPS])
    where = np.minimum(right, front[:, None] - [0.114, 0.094, 0.074, 0.054, 0.035])
    onto = np.clip((0.068 - np.diff(where, axis=1)) / 0.046, 0, 1)
    onto = np.concatenate([0 * onto[:, :1], onto], 1)
    holds = [replace(money, seconds=(0.0, takes[-1]))]
    # Each has a name of its own: the game knows by it where a thing was a moment ago, and what it is.
    holds += [replace(note, name=f"bills.1.{own}", seconds=(take, at - 1 / RATE)) for own, take, at in zip("abcde", takes, laying)]
    for number, (own, (at, behind, turned)) in enumerate(zip("abcde", HEAPS)):
        moves = right[number] - where[:, number]
        goes = int(np.argmax(moves > 1e-4))
        much = np.clip(moves / 0.10, 0, 1)
        much = much * much * (3 - 2 * much)
        now = lambda it, flat=1.0: on_mattress(
            where[it, number], behind + (HEAPS[0][1] - behind) * 0.8 * much[it], turned + (AWRY[number] - turned) * much[it],
            np.radians(14.5) * onto[it, number] * flat,
        )
        pieces = [("LeftFoot", 0, now(0), (0.0, (first + goes - 1) / RATE))]
        pieces += [("RightHand", first + it, now(it), ((first + it) / RATE, (first + it + 1) / RATE)) for it in range(goes, last - first, 2)]
        pieces.append(("LeftFoot", last, now(-1), ((last + 1) / RATE, (end - 6) / RATE)))
        pieces += [("LeftFoot", it, now(-1, 1 - 0.075 * (it - end + 6)), (it / RATE, it / RATE)) for it in range(end - 5, end)]
        pieces.append(("LeftFoot", end, now(-1, 0.55), (end / RATE, 1e6)))
        for bone, moment, (turn, spot), (from_, to) in pieces:
            holds.append(attached(rig, f"bills.5.{own}", bone, body, moment, turn, spot, HEAP, (from_, to)))
            if to >= laying[number]:
                holds.append(attached(rig, f"bills.1.{own}", bone, body, moment, turn, spot + rot(turn, Y) * ON_TOP, HEAP, (max(from_, laying[number]), to)))
    return Act(body, marks=[("lays", it) for it in laying] + [("sweeps", pulls), ("swept", pulled)], holds=holds)
