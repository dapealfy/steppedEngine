"""What the people around him do."""

import numpy as np

import rigs
from act import Act, attached, held
from act import phone as in_hand
from body import RATE, Body
from craft import (
    at_times, backwards, balanced, circled, flowing, from_stand, gaze, homed, joined, like, mirrored, planted, ramp, reaches,
    travels, treads, worn,
)
from hands import hands
from puppet import above, breathe, breathing, facing, posed, rests
from rigs import SIDES, X, Y, Z, about, chain, mul, rot, unit
from sources import carried, clip, lent, recording, taken
from stock import at_ear, for_long, heading, seated, standing
from turns import between, ease, mixed, of_axes, soft, yaw

ACTS = {}


def act(make):
    ACTS[make.__name__.rstrip("_")] = make
    return make


def upright(body, share):
    """Takes away some of how far the back is bent."""
    straight = heading(body)
    body.trunk(
        pelvis=mixed(body["Hips"], straight, np.broadcast_to(share, (body.count,))),
        chest=mixed(body["Spine2"], straight, np.broadcast_to(share, (body.count,))),
    )
    return body


def chatting(rig, start, end, tempo=1.0):
    """The hands of somebody who talks a lot, left and right swapped so that he doesn't move
    like the one he talks to."""
    body = mirrored(carried(clip("rafael-stands"), rig, start, end, tempo))
    return homed(planted(upright(body, 0.6)), 0.5)


@act
def call(rig):
    body = homed(planted(carried(recording("40_11"), rig, 10.7, 25.35)), 1.0)
    # The free hand says what the mouth says.
    talks = like(body, standing(rig))
    says = chatting(rig, 0.4, 7.0)
    order = np.abs((np.arange(body.count) + 60) % (2 * says.count - 2) - (says.count - 1))
    talks.turns, talks.hips = says.turns[order].copy(), says.hips[order].copy()
    worn(body, talks, "LeftArm", "LeftForeArm", "LeftHand", "LeftFingers", "LeftTips", hangs=True)
    gaze(body, -14, 2)
    hands(body, "open", "Left")
    at_ear(body, "Right")
    body = circled(body, 0.95, 14.55, 0.9)
    body.down = treads(body)
    return Act(body, circle=True, holds=[in_hand(rig)])


@act
def welcome(rig):
    long = carried(clip("bobby-stands"), rig, 0.0, 4.9)
    at = np.interp(np.arange(round(3.7 * RATE) + 1) / RATE, (0, 1.05, 2.45, 3.7), (0, 1.45, 3.35, 4.75))
    body = homed(planted(at_times(long, at * RATE)))
    gaze(body, -6, 3)
    count = body.count
    share = ramp(count, (0, 0), (0.35, 0), (0.95, 1), (2.45, 1), (3.15, 0), (9, 0))
    wide = 1 + 0.16 * ramp(count, (0, 0), (0.9, 0), (1.25, 1), (1.7, 0), (2.0, 0.8), (2.5, 0), (9, 0))
    for side, left in SIDES:
        spot = body.at("Spine2") + rot(
            heading(body), np.array([0.455 * left, -0.035, 0.235]) * np.stack([wide, 0 * wide + 1, 0 * wide + 1], 1),
        )
        body.reach(side, spot, share, elbow=(0.30 * left, -1.0, -0.45))
        body.hand(side, points=(0.62 * left, 0.12, 0.76), palm=(-0.12 * left, 0.93, 0.30), share=share)
    # He leans back a little, with his head to one side.
    body.carry("Spine1", about(X, np.radians(-5 * share)))
    body.carry("Head", about(Z, np.radians(6 * share)))
    hands(body, "loose")
    hands(body, "open", share=share)
    return Act(from_stand(body, standing(rig), 0.4, 0.45))


@act
def sell(rig):
    first, second = chatting(rig, 0.2, 7.0, 1.12), chatting(rig, 11.7, 17.6, 1.2)
    body = joined(first, second, over=0.45)
    body = homed(planted(body, stature=False), 0.8)
    # Larger than he would do it for himself.
    calm = like(body, standing(rig))
    for side, _ in SIDES:
        hand = body.at(side + "Hand")
        rest = calm.at(side + "Hand")
        body.reach(side, hand + (hand - rest) * [0.22, 0.12, 0.25])
    gaze(body, -5, 3)
    body.carry("Head", about(Z, np.radians(3.0 * np.sin(np.arange(body.count) / RATE * 1.9))))
    hands(body, "open")
    body = circled(body, 0.75, (body.count - 2) / RATE, 0.7)
    body.down = np.ones((body.count, 2), bool)
    return Act(body, circle=True)


@act
def count(rig):
    body = standing(rig)
    n = body.count
    at = np.arange(n) / RATE
    # So many notes go by in one round.
    notes = 12
    beat = at * notes / (at[-1])
    phase = beat % 1
    push = np.where(phase < 0.45, 0.5 - 0.5 * np.cos(np.pi * phase / 0.45), 0.5 + 0.5 * np.cos(np.pi * (phase - 0.45) / 0.55))
    front = heading(body)
    chest = lambda it: body.at("Spine2") + rot(front, np.asarray(it, float))
    body.face(rot(front, np.array([0.05, -0.62, 1.0])), 0.9)
    body.nod(1.6 * push)
    money = held(rig, "money", "Left", (0.072, 0.150, 0.012), along=0.115, out=0.030, aside=0.012, turned=0.35)
    body.reach("Left", chest([0.115, -0.150, 0.235]), elbow=(0.5, -1, -0.2))
    body.hand("Left", points=rot(front, np.array([-0.62, 0.30, 0.72])), palm=rot(front, np.array([-0.45, 0.72, -0.52])))
    spot = chest([-0.085, -0.105, 0.300]) + rot(
        front, np.stack([-0.055 * push, 0.012 * np.sin(np.pi * push) - 0.030 * push, -0.020 * push], 1),
    )
    body.reach("Right", spot, elbow=(-0.55, -1, -0.15))
    body.hand("Right", points=rot(front, np.array([0.70, 0.10, 0.55])), palm=rot(front, np.array([0.35, -0.55, -0.70])))
    hands(body, "phone", "Left")
    hands(body, "pinch", "Right")
    return Act(body, circle=True, holds=[money])


def pocketed(body, side, share=1.0, deep=0.0):
    """A hand in the front pocket of his trousers, with the elbow out."""
    left = 1.0 if side == "Left" else -1.0
    way = body["Hips"]
    spot = body.at("Hips") + rot(way, np.array([0.178 * left, -0.045 - deep, 0.075]))
    body.reach(side, spot, share, elbow=rot(way, np.array([0.85 * left, 0.0, -0.55])))
    body.hand(
        side, points=rot(way, np.array([-0.28 * left, -0.94, 0.12])), palm=rot(way, np.array([-0.80 * left, 0.25, -0.50])),
        share=share,
    )


@act
def sneer(rig):
    body = carried(clip("bobby-stands"), rig, 17.35, 19.75, 0.62)
    body = homed(planted(body), 0.5)
    n = body.count
    there = np.concatenate([np.arange(n), np.arange(n - 2, -1, -1)])
    whole = Body(rig, len(there))
    whole.turns, whole.hips, whole.down = body.turns[there].copy(), body.hips[there].copy(), np.ones((len(there), 2), bool)
    body, n = whole, len(there)
    second = np.arange(n) / RATE
    # More weight on the left leg, and the chin up; once he laughs without opening his mouth.
    feet = [(body.at(s + "Foot").copy(), body[s + "Foot"].copy()) for s, _ in SIDES]
    body.hips = body.hips + np.array([0.035, -0.006, 0]) + 0.012 * np.sin(2 * np.pi * second / second[-1])[:, None] * X
    body.trunk(pelvis=mul(about(Z, np.radians(3.5)), body["Hips"]), chest=mul(about(Z, np.radians(-3.0)), body["Spine2"]))
    for (side, _), (place, turn) in zip(SIDES, feet):
        body.step(side, place, turn)
    laugh = ramp(
        n, (0, 0), (2.4, 0), (2.7, 1), (3.5, 1), (4.0, 0), (99, 0),
    ) * (0.5 - 0.5 * np.cos(2 * np.pi * (second - 2.4) * 4.2))
    body.carry("Spine1", about(X, np.radians(1.6 * laugh)))
    up = flowing(n, (0, 3.0), (1.6, 6.0), (2.6, 1.0), (3.6, 3.0), (5.2, 7.0), (second[-1], 3.0))
    side_ = flowing(n, (0, 6.0), (1.8, 11.0), (3.2, -2.0), (5.0, 2.0), (second[-1], 6.0))
    tilt = flowing(n, (0, -5.0), (2.2, -9.0), (4.2, -3.0), (second[-1], -5.0))
    head = chain(about(Y, np.radians(side_)), about(X, np.radians(-up)), about(Z, np.radians(tilt)))
    body.put("Neck", mixed(body["Spine2"], head, 0.5))
    body.put("Head", head)
    for side, _ in SIDES:
        pocketed(body, side)
    hands(body, "rests")
    return Act(body, circle=True)


@act
def offer(rig):
    stand = standing(rig)
    body = for_long(stand, 2.7)
    count = body.count
    share = ramp(count, (0, 0), (0.15, 0), (0.95, 1), (1.75, 1), (2.6, 0), (9, 0))
    # He bends towards whoever it is for.
    body.carry("Spine", about(X, np.radians(5 * share)))
    body.carry("Spine1", about(Y, np.radians(9 * share)))
    body.carry("Spine2", about(X, np.radians(4 * share)))
    balanced(body, body.down)
    planted(body, body.down, stature=False)
    chest = lambda it: body.at("RightArm") + np.asarray(it, float)
    path = flowing(
        count, (0, (-0.06, -0.42, 0.10)), (0.45, (0.02, -0.33, 0.28)), (0.95, (0.10, -0.24, 0.43)), (1.75, (0.10, -0.235, 0.435)),
        (2.6, (-0.05, -0.44, 0.10)), (9, (-0.05, -0.44, 0.10)),
    )
    body.reach("Right", chest([0, 0, 0]) + path, share, elbow=(-0.55, -0.9, -0.2))
    body.hand("Right", points=(0.22, 0.10, 1.0), palm=(0.45, 0.85, -0.10), share=share)
    body.face((0, -0.10, 1), 0.8 * share)
    hands(body, "loose")
    hands(body, "pinch", "Right", ramp(count, (0, 1), (1.55, 1), (1.75, 0), (9, 0)))
    hands(body, "open", "Right", ramp(count, (0, 0), (1.55, 0), (1.75, 1), (2.1, 1), (2.6, 0), (9, 0)))
    return Act(from_stand(body, stand, 0.3, 0.4), marks=[("gives", 1.55)])


def barring(rig, seconds):
    """A doorman: his feet apart, one hand around the other wrist in front of his belt."""
    body = for_long(standing(rig), seconds)
    body = planted(body, body.down, places=((0.235, 0.0, 0.21), (-0.235, 0.0, -0.21)), stature=False)
    body.hips = body.hips + [0, 0, -0.012]
    body = planted(body, body.down, places=((0.235, 0.0, 0.21), (-0.235, 0.0, -0.21)), stature=False)
    return body


def folded(body, share=1.0):
    way = body["Hips"]
    front = lambda it: body.at("Hips") + rot(way, np.asarray(it, float))
    body.reach("Left", front([0.055, -0.035, 0.195]), share, elbow=rot(way, np.array([0.9, -0.2, -0.45])))
    body.hand(
        "Left", points=rot(way, np.array([-0.62, -0.72, 0.18])), palm=rot(way, np.array([-0.25, -0.05, -0.95])), share=share,
    )
    body.reach("Right", front([-0.060, -0.005, 0.225]), share, elbow=rot(way, np.array([-0.9, -0.2, -0.45])))
    body.hand("Right", points=rot(way, np.array([0.80, -0.55, 0.05])), palm=rot(way, np.array([0.05, -0.15, -0.98])), share=share)


@act
def bar(rig):
    body = barring(rig, 6.7)
    # He looks past whoever wants to come in, now to one side and now to the other.
    turn = flowing(body.count, (0, 0), (1.2, 4), (2.3, 4), (3.4, -9), (4.6, -9), (5.6, 0), (6.7, 0))
    head = chain(about(Y, np.radians(turn)), about(X, np.radians(-3.0)))
    body.put("Neck", mixed(body["Spine2"], head, 0.5), 0.85)
    body.put("Head", head, 0.85)
    folded(body)
    hands(body, "loose", "Left")
    hands(body, "rests", "Right")
    return Act(body, circle=True)


@act
def round_(rig):
    long = 2.9
    body = barring(rig, long)
    count = body.count
    share = ramp(count, (0, 0), (0.15, 0), (0.62, 1), (1.85, 1), (2.6, 0), (9, 0))
    jab = ramp(count, (0, 0), (0.55, 0), (0.78, 1), (1.02, 0.25), (1.28, 1), (1.75, 0.85), (2.1, 0), (9, 0))
    away = ramp(count, (0, 0), (0.35, 0), (0.75, 1), (1.3, 1), (1.75, 0), (9, 0))
    head = chain(about(Y, np.radians(-34 * away)), about(X, np.radians(-3.0 - 3 * jab)), about(Z, np.radians(4 * jab)))
    body.carry("Spine1", about(Y, np.radians(-7 * share)))
    body.put("Neck", mixed(body["Spine2"], head, 0.5), 0.9)
    body.put("Head", head, 0.9)
    folded(body)
    # The fist beside his shoulder, with the thumb over it to the side and the back.
    spot = body.at("RightArm") + np.stack([-0.13 - 0.085 * jab, -0.055 + 0.045 * jab, 0.235 - 0.075 * jab], 1)
    body.reach("Right", spot, share, elbow=(-0.45, -1.0, 0.05))
    body.hand("Right", points=(-0.30, 0.90, 0.30), palm=(0.42, 0.10, 0.90), share=share)
    hands(body, "loose", "Left")
    hands(body, "rests", "Right", 1 - share)
    hands(body, "thumb", "Right", share)
    return Act(body, marks=[("points", 0.78)])


CHAIR = 0.41
SITS = ("Hips", "LeftUpLeg", "RightUpLeg")


@act
def chair(rig):
    count = 9 * RATE + 1
    full = breathing(count, 4.5)
    look = flowing(count, (0, 0), (1.4, -14), (3.0, -16), (4.3, 6), (6.4, 10), (7.8, 0), (9, 0))
    nod = flowing(count, (0, 6), (1.4, 3), (3.0, 4), (4.3, 9), (6.4, 5), (9, 6))
    body = seated(rig, count, -0.33, 6 - 1.2 * full, facing(look, nod), ((0.19, 0.05, 14), (-0.19, 0.03, -14)))
    rests(body, CHAIR, SITS)
    knees(body)
    hands(body, "rests")
    return Act(body, circle=True)


def knees(body, share=1.0):
    """A hand on each knee, fingers over it."""
    for side, left in SIDES:
        thigh = unit(body.at(side + "Leg") - body.at(side + "UpLeg"))
        top = unit(Y - thigh * (thigh * Y).sum(-1, keepdims=True))
        spot = body.at(side + "Leg") - thigh * 0.115 + top * 0.110 - np.array([0.012 * left, 0, 0])
        body.reach(side, spot, share, elbow=(0.75 * left, -0.25, -0.6))
        body.hand(side, points=thigh - top * 0.30 - np.array([0.18 * left, 0, 0]), palm=-top - thigh * 0.25, share=share)


@act
def rise(rig):
    """Out of the chair, with his hands on its arms."""
    sits, stand = chair(rig).body, standing(rig)
    down = carried(clip("bench"), rig, 2.62, 4.75)
    body = homed(backwards(down), (down.count - 10) / RATE)
    count = body.count
    # Forward first and then up, as fast as somebody of his weight does it.
    high = body.hips[:, 1]
    share = np.clip((high - high[:40].mean()) / (high[-1] - high[:40].mean()), 0, 1)[:, None]
    body.hips = sits.hips[0] + (stand.hips[0] - sits.hips[0]) * np.concatenate([share, share, share**0.75], 1)
    body.down = np.ones((count, 2), bool)
    begins = like(body, sits)
    body.mix(begins, ramp(count, (0, 1), (0.15, 1), (0.85, 0), (9, 0)))
    ankles = [sits.at(side + "Foot")[0] for side, _ in SIDES]
    reaches(body, [np.tile(it, (count, 1)) for it in ankles], body.down)
    for (side, left), ankle in zip(SIDES, ankles):
        body.step(side, ankle, sits[side + "Foot"][0], knee=(0.25 * left, 0.2, 1))
    knees(body, ramp(count, (0, 1), (0.25, 1), (0.62, 0), (9, 0)))
    # He pushes himself up on the arms of the chair.
    share = ramp(count, (0, 0), (0.25, 0), (0.65, 1), (1.22, 1), (1.62, 0), (9, 0))
    for side, left in SIDES:
        body.touch(
            side, (0.247 * left, 0.668, -0.155), (-0.05 * left, -0.10, 1), (0.05 * left, -1, 0), share,
            elbow=(0.55 * left, 0.25, -0.85), along=0.065, out=0.022,
        )
    gaze(body, -14, 2)
    hands(body, "rests", share=ramp(count, (0, 1), (1.2, 1), (1.6, 0), (9, 0)))
    hands(body, "loose", share=ramp(count, (0, 0), (1.2, 0), (1.6, 1), (9, 1)))
    return Act(from_stand(body, stand, 0, 0.6), marks=[("off", 1.05)])


def patting(rig, side):
    """Twice on the cheek of somebody who stands 0.62 m ahead of him, and then he turns his
    back on him."""
    left = 1.0 if side == "Left" else -1.0
    stand = standing(rig)
    body = for_long(stand, 2.1)
    count = body.count
    share = ramp(count, (0, 0), (0.15, 0), (0.62, 1), (1.55, 1), (2.05, 0), (9, 0))
    far = flowing(
        count, (0, 0.10), (0.60, 0.075), (0.80, 0.0), (0.88, 0.0), (1.06, 0.10), (1.24, 0.0), (1.42, 0.0), (1.75, 0.10),
        (9, 0.10),
    )
    body.carry("Spine", about(X, np.radians(5 * share)))
    body.carry("Spine1", about(Y, np.radians(-9 * left * share)))
    body.carry("Spine2", about(X, np.radians(4 * share)))
    planted(body, body.down, stature=False)
    cheek = np.array([0.088 * left, 1.572, 0.56]) + np.stack([left * far, -0.25 * far, -0.30 * far], 1)
    points = np.stack([(2.0 * far - 0.20) * left, 0.62 + 0 * far, 0.76 + 0 * far], 1)
    body.touch(side, cheek, points, (-0.93 * left, -0.12, -0.25), share, elbow=(0.45 * left, -1.0, 0.0))
    head = chain(
        about(Y, np.array(np.radians(-2.0 * left))), about(X, np.radians(-4.0 * share)), about(Z, np.radians(-8.0 * left * share)),
    )
    body.put("Neck", mixed(body["Spine2"], head, 0.5), 0.9 * share)
    body.put("Head", head, 0.9 * share)
    hands(body, "loose")
    hands(body, "rests", side, share)
    turns = taken(rigs.rafael(), "39_11", "go", False)
    # Wherever that take begins and ends: around the moment when he is half way round.
    half = np.argmax(np.abs(np.unwrap(yaw(rot(turns["Hips"], Z)))) > np.pi / 2) / RATE
    away = homed(lent(turns.cut(half - 0.51, half + 1.11), rig))
    if side == "Left":
        away = mirrored(away)
    # Back from him while he turns, with his arms close.
    away.hips = away.hips - [0, 0, 0.14]
    near = ramp(away.count, (0, 0.9), (0.55, 0.9), (1.1, 0), (9, 0))
    for it, _ in SIDES:
        worn(away, like(away, stand), it + "Arm", it + "ForeArm", it + "Hand", share=near)
    hands(away, "loose")
    body = joined(body.cut(0, 1.98), away, over=0.36)
    body = planted(body, treads(body), stature=False)
    from_stand(body, stand, 0.2, 0.5)
    return Act(body, marks=[("pats", 0.84), ("pats", 1.30), ("turns", 1.8)], way=travels(body))


@act
def pat(rig):
    return patting(rig, "Right")


@act
def pat_left(rig):
    """The same on the other cheek, for a camera on that side."""
    return patting(rig, "Left")


@act
def light(rig):
    """The cigarette is between his lips already. The lighter is in his left hand, and the
    right one keeps the wind away and takes the cigarette afterwards."""
    stand = standing(rig)
    body = for_long(stand, 6.2)
    count = body.count
    bows = ramp(count, (0, 0), (0.25, 0), (0.95, 1), (2.45, 1), (3.1, 0), (99, 0))
    draws = ramp(count, (0, 0), (1.55, 0), (2.45, 1), (3.3, 1), (4.9, 0), (99, 0))
    body.carry("Spine", about(X, np.radians(5 * bows)))
    body.carry("Spine1", about(X, np.radians(6 * bows)))
    breathe(body, draws, chest=4.5, shoulders=5.0)
    planted(body, body.down, stature=False)
    up = flowing(count, (0, -0.02), (0.9, -0.30), (2.4, -0.28), (3.0, 0.02), (3.6, 0.22), (4.7, 0.15), (5.6, -0.02), (9, -0.02))
    aside = flowing(count, (0, 0.0), (0.9, 0.16), (2.4, 0.16), (3.4, -0.15), (4.6, -0.25), (6.2, 0.0), (9, 0.0))
    body.face(np.stack([aside, up, np.ones(count)], 1), 0.95)
    head = lambda it: body.at("Head", np.asarray(it, float))
    seen = lambda it: rot(body["Head"], np.asarray(it, float))
    # The flame at the tip of it.
    tip = head([0.022, 0.0, 0.222])
    raised = ramp(count, (0, 0), (0.1, 0), (0.80, 1), (2.35, 1), (3.0, 0), (99, 0))
    strikes = 0.012 * np.sin(2 * np.pi * np.clip((np.arange(count) / RATE - 1.0) / 0.24, 0, 2)) * (np.arange(count) / RATE < 1.5)
    body.touch(
        "Left", tip + seen([0.020, -0.075, 0.0]) + strikes[:, None] * Y, seen([-0.40, 0.85, 0.10]), seen([-0.72, -0.25, -0.62]),
        raised, elbow=(0.6, -1, 0.1), along=0.07, out=0.035,
    )
    takes = ramp(count, (0, 0), (2.42, 0), (2.62, 1), (99, 1))
    around = tip + seen([-0.055, -0.020, 0.020]) * (1 - takes[:, None]) + (seen([-0.062, -0.022, -0.022])) * takes[:, None]
    body.touch(
        "Right", around, seen([0.12, 0.90, 0.30]) * (1 - takes[:, None]) + seen([0.62, 0.72, -0.10]) * takes[:, None],
        seen([0.80, 0.0, -0.60]), ramp(count, (0, 0), (0.15, 0), (0.90, 1), (2.85, 1), (3.75, 0), (99, 0)), elbow=(-0.6, -1, 0.1),
        along=0.09, out=0.030,
    )
    # Afterwards the hand with the cigarette hangs a little away from him.
    low = ramp(count, (0, 0), (3.0, 0), (3.9, 1), (99, 1))
    hang = body.at("RightArm") + np.array([-0.085, -0.415, 0.155])
    body.reach("Right", hang, low * 0.85, elbow=(-0.5, -0.5, -0.7))
    hands(body, "loose")
    hands(body, "fist", "Left", ramp(count, (0, 0), (0.1, 0), (0.6, 0.55), (3.0, 0.55), (3.6, 0), (99, 0)))
    hands(body, "cup", "Right", ramp(count, (0, 0), (0.1, 0), (0.6, 1), (2.42, 1), (2.6, 0), (99, 0)))
    hands(body, "smokes", "Right", ramp(count, (0, 0), (2.42, 0), (2.62, 1), (99, 1)))
    k, gone = round(1.8 * RATE), 2.63
    turn = mul(body["Head"][k], turned_to([0.08, -0.12, 1.0]))
    lips = attached(rig, "cigarette", "Head", body, k, turn, head([0.012, 0.006, 0.166])[k], (0.008, 0.080, 0.008), (0.0, gone))
    k = round(gone * RATE)
    turn, place = lips.now(body, k)
    fingers = attached(rig, "cigarette", "RightHand", body, k, turn, place, lips.size, (gone, 1e6))
    lighter = held(rig, "lighter", "Left", (0.022, 0.072, 0.012), along=0.080, out=0.030, aside=0.030, turned=1.35)
    lighter.seconds = (0.45, 3.0)
    return Act(
        from_stand(body, stand, 0.2, 0), marks=[("flame", 1.45), ("out", 2.3), ("takes", gone), ("smoke", 3.35)],
        holds=[lips, fingers, lighter],
    )


def turned_to(way):
    """A turn that takes y along a way, for things that are long."""
    return between(Y, unit(np.asarray(way, float)))


@act
def shutter(rig):
    body = homed(planted(carried(clip("crowd"), rig, 9.05, 14.6)))
    count, grips, up = body.count, 1.55, 3.55
    share = ramp(count, (0, 0), (0.75, 0), (grips - 0.08, 1), (4.15, 1), (4.9, 0), (99, 0))
    # It is stuck at first, then it runs.
    high = flowing(count, (0, 0.50), (grips, 0.50), (1.95, 0.56), (2.5, 1.02), (3.0, 1.62), (up, 2.06), (4.0, 2.08), (99, 2.08))
    tilt = np.clip((high - 0.9) / 0.7, 0, 1)
    for side, left in SIDES:
        spot = np.stack([0 * high + 0.27 * left, high, 0 * high + 0.40], 1)
        # His palms are below it all the way: they look ahead first, and back in the end.
        points = np.stack([0 * tilt - 0.12 * left, -0.75 + 1.20 * tilt, 0.70 + 0.15 * tilt], 1)
        palm = np.stack([0 * tilt, 0.70 + 0.20 * tilt, 0.70 - 1.15 * tilt], 1)
        elbow = np.stack([(0.75 - 0.45 * tilt) * left, 0 * tilt - 0.6, -0.3 + 1.0 * tilt], 1)
        body.touch(side, spot, points, palm, share, elbow=elbow)
    gaze(body, -40, 14)
    hands(body, "loose")
    hands(body, "hook", share=share * (1 - tilt))
    hands(body, "flat", share=share * tilt)
    return Act(from_stand(body, standing(rig), 0.4, 0.5), marks=[("grips", grips), ("up", up)])


@act
def greet(rig):
    """He holds up a sign for somebody who comes out of the airport, and looks for them."""
    body = standing(rig)
    count, at = body.count, np.arange(body.count) / (body.count - 1)
    wave = lambda times, first=0.0: np.sin(2 * np.pi * (times * at + first))
    # Now and then he lifts it, so that it can be seen over the heads.
    lifts = ramp(count, (0, 0), (2.4, 0), (3.1, 1), (4.7, 1), (5.5, 0), (9, 0))
    front = heading(body)
    middle = np.stack([0.012 * wave(1), 1.27 + 0.055 * lifts + 0.006 * wave(2, 0.2), 0.36 + 0.02 * lifts], 1)
    sign = chain(
        front, about(Y, np.radians(5 * wave(1, 0.3))), about(X, np.radians(-9 + 5 * lifts)),
        about(Z, np.radians(2.5 * wave(1, 0.6))),
    )
    for side, left in SIDES:
        spot = middle + rot(sign, np.array([0.193 * left, -0.060, -0.012]))
        body.touch(
            side, spot, rot(sign, np.array([-0.10 * left, 0.35, 0.93])), rot(sign, np.array([-0.96 * left, -0.10, -0.05])),
            elbow=rot(front, np.array([0.45 * left, -1, -0.25])), along=0.080, out=0.022,
        )
    hands(body, "cup")
    board = attached(rig, "sign", "RightHand", body, 0, sign[0], middle[0], (0.40, 0.28, 0.004))
    return Act(body, circle=True, holds=[board])


@act
def hug(rig):
    """A step towards somebody who faces him 0.78 m ahead and does the same, and two arms
    around them: the left one goes over the shoulder, the right one below the arm."""
    stand = standing(rig)
    body = for_long(stand, 4.3)
    count, at = body.count, np.arange(round(4.3 * RATE) + 1) / RATE
    near = ramp(count, (0, 0), (0.05, 0), (0.85, 1), (3.30, 1), (4.10, 0), (99, 0))
    opens = ramp(count, (0, 0), (0.1, 0), (0.70, 1), (3.3, 1), (3.95, 0), (99, 0))
    close = ramp(count, (0, 0), (0.62, 0), (1.17, 1), (3.0, 1), (3.5, 0), (99, 0))
    sway = np.sin(2 * np.pi * np.clip((at - 1.15) / 1.8, 0, 1)) * close
    feet = {side: (body.at(side + "Foot").copy(), body[side + "Foot"].copy()) for side, _ in SIDES}
    body.carry("Spine", about(X, np.radians(6 * close)))
    body.carry("Spine1", chain(about(X, np.radians(6 * close)), about(Z, np.radians(-3 * close + 2 * sway))))
    ahead = np.array([0, 0, 0.19]) * near[:, None]
    body.hips = body.hips + ahead + np.stack([0.012 * sway, -0.012 * close - 0.02 * near, 0.045 * close], 1)
    # The left foot goes first, and last when he steps back.
    paces = dict(Left=(0.25, (0.12, 0.50), (3.52, 3.90)), Right=(0.10, (0.50, 0.84), (3.18, 3.52)))
    body.down = np.ones((count, 2), bool)
    for foot, (side, _) in enumerate(SIDES):
        far, goes, comes = paces[side]
        place, turn = feet[side]
        lift, heel = 0 * at, 0 * at
        for (begin, end), way in ((goes, 1), (comes, -1)):
            share = np.clip((at - begin) / (end - begin), 0, 1)
            lift = lift + 0.045 * np.sin(np.pi * share) ** 2
            # The heel comes up first, and down first.
            heel = heel + way * 14 * np.sin(2 * np.pi * share) * (share < 1)
            body.down[(at > begin) & (at < end), foot] = False
        path = ramp(count, (0, 0), (goes[0], 0), (goes[1], far), (comes[0], far), (comes[1], 0), (99, 0))
        body.step(side, place + np.stack([0 * path, lift, path], 1), mul(turn, about(X, np.radians(heel))))
    down = body.down
    pats = 0.045 * np.abs(np.sin(np.pi * np.clip((at - 1.5) / 0.32, 0, 3)))
    wide = {"Left": np.array([0.50, 1.42, 0.32]), "Right": np.array([-0.50, 1.22, 0.33])}
    behind = {"Left": np.array([0.015, 1.40, 0.525]), "Right": np.array([-0.005, 1.17, 0.535])}
    for side, left in SIDES:
        path = ahead + wide[side] + (behind[side] - wide[side]) * close[:, None]
        path = path + np.stack([0 * close, 0 * close, 0.16 * np.sin(np.pi * close) + (pats if side == "Right" else 0 * pats)], 1)
        points = np.stack(
            [(0.55 - 1.45 * close) * left, 0.25 - (0.35 if side == "Left" else -0.05) * close, 0.80 - 0.55 * close], 1,
        )
        palm = np.stack([-0.60 * left * (1 - close), 0.10 + 0 * close, 0.55 - 1.55 * close], 1)
        body.touch(side, path, points, palm, opens, elbow=(0.9 * left, 0.25 if side == "Left" else -0.55, 0.0))
    # His chin comes to lie over the other one's right shoulder.
    head = chain(about(Y, np.radians(-14 * close)), about(X, np.radians(4 * close)), about(Z, np.radians(-13 * close)))
    body.put("Neck", mixed(body["Spine2"], head, 0.6), 0.9 * np.maximum(opens, close))
    body.put("Head", head, 0.9 * np.maximum(opens, close))
    hands(body, "loose")
    hands(body, "rests", share=opens)
    body.down = down
    return Act(from_stand(body, stand, 0.1, 0.2), marks=[("holds", 1.17), ("lets go", 3.0)])


# Lying on his face: the soles look up and the toes point back.
INSTEP = facing(0, 164)


def struck_down(rig):
    """Somebody's whole weight hits him from behind. His head flies back, one foot still
    comes forward, his hands do not catch him any more, and he lies flat on his face."""
    count = round(1.9 * RATE) + 1
    at = np.arange(count) / RATE
    hips = flowing(
        count, (0, (0, 0.93, 0.0)), (0.06, (0, 0.93, 0.07)), (0.15, (0.01, 0.90, 0.24)), (0.28, (0.025, 0.73, 0.48)),
        (0.42, (0.02, 0.43, 0.66)), (0.54, (0.01, 0.21, 0.755)), (0.66, (0.0, 0.14, 0.79)), (9, (0.0, 0.14, 0.80)),
    )
    pelvis = facing(
        flowing(count, (0, 0), (0.2, 7), (0.5, 3), (9, 2)),
        flowing(count, (0, 0), (0.07, -7), (0.15, 5), (0.28, 34), (0.42, 67), (0.54, 86), (0.68, 91), (9, 90)),
    )
    chest = facing(
        flowing(count, (0, 0), (0.12, -6), (0.3, -10), (0.5, -4), (9, -3)),
        flowing(
            count, (0, 0), (0.07, -17), (0.15, -7), (0.28, 27), (0.42, 62), (0.53, 80), (0.64, 95), (0.80, 87), (1.0, 90),
            (9, 90),
        ),
    )
    lies = flowing(count, (0, 0), (0.07, -30), (0.16, -14), (0.28, 12), (0.42, 40), (0.54, 66), (0.63, 92), (0.76, 86), (9, 90))
    aside = flowing(count, (0, 0), (0.36, 0), (0.62, 62), (0.9, 70), (9, 70))
    head = mul(about(Z, np.radians(aside)), about(X, np.radians(lies)))
    body = posed(rig, count, hips, pelvis, chest, head)
    # Nothing of him goes into the ground, and in the end he lies on it.
    trunk = ("Hips", "Spine", "Spine1", "Spine2", "Neck", "Head")
    rests(body, 0.0, trunk, share=ramp(count, (0, 0), (0.45, 0), (0.58, 1), (9, 1)), sink=0.010)
    stand = standing(rig)
    stood = {side: stand.at(side + "Foot")[0] for side, _ in SIDES}
    ankles = dict(
        Left=flowing(
            count, (0, stood["Left"]), (0.14, (0.11, 0.10, 0.0)), (0.40, (0.13, 0.16, -0.01)), (0.62, (0.15, 0.085, -0.05)),
            (9, (0.15, 0.080, -0.05)),
        ),
        Right=flowing(
            count, (0, stood["Right"]), (0.05, stood["Right"]), (0.13, (-0.12, 0.20, 0.10)), (0.24, (-0.12, 0.10, 0.36)),
            (0.36, (-0.13, 0.13, 0.31)), (0.56, (-0.17, 0.11, 0.05)), (0.72, (-0.19, 0.080, -0.02)), (9, (-0.19, 0.080, -0.02)),
        ),
    )
    tilt = dict(
        Left=flowing(count, (0, 0), (0.05, 6), (0.16, 42), (0.34, 86), (0.6, 158), (9, 164)),
        Right=flowing(count, (0, 0), (0.05, 14), (0.13, 48), (0.24, 16), (0.36, 70), (0.6, 158), (9, 164)),
    )
    for side, left in SIDES:
        # The right knee slides out to the side before that leg lies straight.
        out = 0.20 * left if left > 0 else flowing(
            count, (0, -0.2), (0.34, -0.2), (0.48, -2.6), (0.75, -2.6), (1.0, -0.8), (9, -0.8),
        )
        out_ = np.degrees(yaw(rot(stand[side + "Foot"][0], Z)))
        points = flowing(count, (0, out_), (0.08, out_), (0.45, -8 * left), (9, -8 * left))
        body.step(
            side, ankles[side], facing(points, tilt[side]),
            knee=np.stack(np.broadcast_arrays(out, flowing(count, (0, 0.0), (0.4, 0.0), (0.6, 0.25), (9, 0.1)), 1.0), -1),
        )
        body.toes(side, 0.0)
    hung = {side: body.at(side + "Arm") + np.array([0.05 * left, -0.49, 0.03]) for side, left in SIDES}
    hangs = body.copy()
    flat = ramp(count, (0, 0), (0.12, 0), (0.42, 1), (9, 1))[:, None]
    # The left hand is first on the ground, and slides on.
    path = flowing(
        count, (0, hung["Left"][0]), (0.08, (0.33, 0.95, -0.12)), (0.19, (0.36, 1.02, 0.30)), (0.32, (0.27, 0.68, 0.94)),
        (0.45, (0.24, 0.14, 1.22)), (0.52, (0.23, 0.014, 1.31)), (0.62, (0.26, 0.014, 1.33)), (0.88, (0.285, 0.014, 1.440)),
        (9, (0.285, 0.014, 1.440)),
    )
    points = np.array([0.1, -0.95, 0.25]) * (1 - flat) + np.array([-0.05, 0.0, 1.0]) * flat
    palm = np.array([-1.0, -0.1, 0.0]) * (1 - flat) + np.array([0.05, -1.0, 0.05]) * flat
    pole = flowing(
        count, (0, (0.55, 0.0, -0.8)), (0.16, (0.95, 0.15, -0.35)), (0.42, (0.95, 0.15, -0.25)), (0.56, (0.95, 0.25, -0.30)),
        (0.80, (1.0, -0.45, -0.25)), (9, (1.0, -0.45, -0.25)),
    )
    body.touch("Left", path, points, palm, elbow=pole, along=0.075, out=0.016)
    # The right one comes too late. It lands beside his shoulder, and is pushed out to the side.
    late = 0.035
    path = flowing(
        count, (0, hung["Right"][0]), (0.08 + late, (-0.33, 0.95, -0.12)), (0.19 + late, (-0.36, 1.06, 0.30)),
        (0.32 + late, (-0.32, 0.66, 0.90)), (0.45 + late, (-0.35, 0.16, 1.16)), (0.52 + late, (-0.37, 0.014, 1.25)),
        (0.62 + late, (-0.42, 0.014, 1.29)), (0.88 + late, (-0.54, 0.014, 1.30)), (9, (-0.54, 0.014, 1.30)),
    )
    points = np.array([-0.1, -0.95, 0.25]) * (1 - flat) + np.array([-0.82, 0.0, 0.57]) * flat
    palm = np.array([1.0, -0.1, 0.0]) * (1 - flat) + np.array([-0.05, -1.0, 0.05]) * flat
    pole = flowing(
        count, (0, (-0.55, 0.0, -0.8)), (0.16, (-0.95, 0.15, -0.35)), (0.42, (-0.95, 0.15, -0.45)), (0.56, (-0.95, 0.10, -0.60)),
        (0.80, (-1.0, -0.45, -0.70)), (9, (-1.0, -0.45, -0.70)),
    )
    body.touch("Right", path, points, palm, elbow=pole, along=0.075, out=0.016)
    for side, _ in SIDES:
        worn(body, hangs, side + "Arm", side + "ForeArm", side + "Hand", share=ramp(count, (0, 1), (0.02, 1), (0.20, 0), (9, 0)))
    hands(body, "loose")
    hands(body, "open", share=ramp(count, (0, 0), (0.08, 0), (0.2, 1), (9, 1)))
    above(body, feet=("Left", "Right"), arms=("Left", "Right"))
    body.down = np.stack([at < 0.12, at < 0.05], 1)
    return body


@act
def struck(rig):
    return Act(from_stand(struck_down(rig), standing(rig), 0.12, 0), marks=[("lands", 0.58)], rough=True)


@act
def down(rig):
    """He lies as he has fallen, and nothing moves any more."""
    fallen = struck_down(rig)
    body = Body(rig, 2 * RATE + 1)
    body.turns[:], body.hips[:] = fallen.turns[-1], fallen.hips[-1]
    body.down = np.zeros((body.count, 2), bool)
    return Act(body, circle=True)


# With a hoe: its handle goes through the origin of its own frame and up along y, and its blade is
# at the lower end, on the side of z, and leans towards the hands.
HOE = (0.17, 1.07, 0.26)
# How far above its lower end the right hand and the left hand have it.
GRIPS = dict(Right=0.62, Left=0.95)


def hoeing(body, spots, dips, asides=0.0, grips=GRIPS):
    """Both hands hold a hoe: its handle passes through `spots`, where the left one has it, and
    from there it points ahead and `dips` degrees down, and `asides` degrees to the left. Where
    an arm is too short for that, the hoe comes to the hand. Returns how it is turned, and where
    its lower end is."""
    count = body.count
    dips, asides = (np.radians(np.broadcast_to(np.asarray(it, float), (count,))) for it in (dips, asides))
    down = np.stack([np.sin(asides) * np.cos(dips), -np.sin(dips), np.cos(asides) * np.cos(dips)], 1)
    side = unit(np.cross(Y, np.stack([np.sin(asides), 0 * dips, np.cos(asides)], 1)))
    # Its blade is below the handle, on the side of whoever holds it.
    up, face = -down, np.cross(side, down)
    turn = of_axes(np.cross(up, face), up, face)
    foot = np.broadcast_to(np.asarray(spots, float), (count, 3)) + down * grips["Left"]
    for _ in range(6):
        missed = np.zeros((2, count, 3))
        for hand, (name, left) in enumerate(SIDES):
            spot = foot + up * grips[name]
            # The palm comes from its own side, the left one more from above, and the handle
            # runs across it at a slant.
            palm = unit(-left * side + (0.55 if left > 0 else -0.25) * face)
            points = np.cross(palm, down)
            # The steeper the handle goes down, the more it lies along the left forearm, and along
            # that hand with it: no wrist bends as far as it would take to hold it across.
            slant = 0.42 + (0.75 * ease(dips / np.radians(50))[:, None] if left > 0 else 0.0)
            points = unit(0.90 * points * np.sign((points * face).sum(-1, keepdims=True)) + slant * down)
            body.touch(name, spot, points, palm, elbow=(0.85 * left, -0.35, -0.55), along=0.074, out=0.034)
            missed[hand] = body.at(name + "Hand") + rot(body[name + "Hand"], body.rig.points[name] * 0.074 + body.rig.palm[name] * 0.034) - spot
        foot = foot + soft(0.75 * missed.sum(0), 3)
    hands(body, "grasp")
    return turn, foot


def carries_hoe(rig, body, turn, foot, moment=0, seconds=(0.0, 1e6)):
    return attached(rig, "hoe", "RightHand", body, moment, turn[moment], foot[moment], HOE, seconds)


# Somebody who stands and swings something heavy: the left foot is ahead.
STANCE = dict(Left=((0.135, 0.15), 14), Right=((-0.165, -0.17), -26))


def stands_wide(rig, count, hips, pitch, turns=0.0):
    """Both feet stay where they are, and the trunk bends over them: the hips so and so far, and
    half of it follows further up."""
    pitch, turns = (np.broadcast_to(np.asarray(it, float), (count,)) for it in (pitch, turns))
    body = posed(rig, count, hips, facing(0.4 * turns, 0.62 * pitch), facing(turns, pitch))
    for side, left in SIDES:
        (x, z), points = STANCE[side]
        body.step(side, np.array([x, rig.ankle, z]), facing(points, 0), knee=(0.42 * left, 0.0, 1.0))
        body.toes(side, 0.0)
    body.down = np.ones((count, 2), bool)
    return body


@act
def dig(rig):
    """He digs with a hoe, two strokes that are not quite the same, and gets his breath back."""
    strokes, corners = ((0.0, 0.0, 1.0), (2.62, 7.0, 1.06)), []
    # When, how far the trunk bends, the hips, the left hand on the handle, and how far that dips.
    stroke = (
        (0.00, 13, (0.00, 0.905, -0.03), (0.05, 1.02, 0.25), -60),
        (0.14, 20, (0.00, 0.890, -0.05), (0.05, 1.02, 0.30), -42),
        (0.27, 46, (0.01, 0.820, -0.10), (0.04, 0.85, 0.32), 0),
        (0.37, 68, (0.02, 0.735, -0.16), (0.04, 0.615, 0.250), 36),
        (0.52, 74, (0.02, 0.710, -0.18), (0.04, 0.590, 0.240), 37),
        (0.92, 72, (0.01, 0.715, -0.19), (0.07, 0.610, 0.170), 39),
        (1.32, 68, (0.00, 0.730, -0.19), (0.10, 0.650, 0.110), 41),
        (1.66, 48, (0.00, 0.805, -0.14), (0.10, 0.760, 0.150), 16),
        (2.05, 25, (0.00, 0.880, -0.07), (0.07, 0.940, 0.215), -26),
        (2.62, 13, (0.00, 0.905, -0.03), (0.05, 1.020, 0.250), -60),
    )
    for since, aside, slower_ in strokes:
        for at, pitch, hips, hand, dip in stroke[: -1 if since == 0 else None]:
            corners.append((since + at * slower_, pitch, hips, hand, dip, aside if 0.2 < at < 1.5 else 0.5 * aside))
    # He waits a moment before the last one goes over into the first.
    end = corners[-1][0] + 0.45
    corners[-1] = (*corners[-1][:5], 0.0)
    corners.append((end, *corners[0][1:]))
    count = round(end * RATE) + 1
    over = lambda k: flowing(count, *[(it[0], it[k]) for it in corners])
    asides = over(5)
    body = stands_wide(rig, count, over(2), over(1), 0.8 * asides)
    # Both hands nearer to each other than for a blow, so that he gets down to the earth with it.
    near = dict(GRIPS, Right=0.70)
    second = np.arange(count) / RATE
    # Between two strokes he breathes hard.
    breathe(body, breathing(count, end / 3.0, 1.0), chest=2.6, shoulders=3.0)
    turn, foot = hoeing(body, over(3), over(4), asides - 2.0, near)
    body.face(np.stack([0.05 + np.radians(asides) * 0.6, flowing(count, *[(it[0], -0.55 - 0.012 * it[1]) for it in corners]), np.ones(count)], 1), 0.85)
    hits = [since + 0.37 * slower_ for since, _, slower_ in strokes]
    # The ground stops the blade at once, and that runs up into his shoulders.
    for hit in hits:
        since = second - hit
        shake = np.where(since > 0, np.exp(-since / 0.07) * np.sin(2 * np.pi * since / 0.11), 0)
        body.carry("Spine2", about(X, np.radians(-1.3 * shake)))
    turn, foot = hoeing(body, over(3), over(4), asides - 2.0, near)
    return Act(body, circle=True, marks=[("hits", it) for it in hits], holds=[carries_hoe(rig, body, turn, foot)], rough=True)


@act
def fells(rig):
    """He has come up behind somebody without a sound, with the hoe in both hands, and swings it
    at the back of their head."""
    # When, how far the trunk bends, the hips, the left hand on the handle, how far that dips and
    # points to the left, and how far the trunk turns there.
    corners = (
        (0.00, 7, (0.00, 0.915, -0.05), (0.09, 1.00, 0.20), -16, -34, -10),
        (0.22, 3, (-0.02, 0.905, -0.08), (0.07, 1.10, 0.20), -48, -34, -14),
        (0.60, -8, (-0.04, 0.905, -0.10), (0.03, 1.42, 0.20), -101, -16, -16),
        (0.80, -9, (-0.03, 0.900, -0.08), (0.03, 1.44, 0.22), -106, -14, -15),
        (0.93, 6, (0.01, 0.890, -0.02), (0.03, 1.40, 0.34), -52, -8, -5),
        (1.02, 20, (0.03, 0.870, 0.04), (0.03, 1.22, 0.40), -6, -3, 2),
        (1.12, 32, (0.03, 0.850, 0.06), (0.03, 1.00, 0.38), 24, 0, 6),
        (1.35, 36, (0.03, 0.850, 0.05), (0.04, 0.94, 0.34), 34, 0, 7),
    )
    count = round(1.35 * RATE) + 1
    over = lambda k: flowing(count, *[(it[0], it[k]) for it in corners])
    body = stands_wide(rig, count, over(2), over(1), over(6))
    body.face(np.stack([0 * over(4), flowing(count, (0, -0.02), (0.9, -0.06), (1.2, -0.5), (9, -0.5)), 0 * over(4) + 1], 1), 0.95)
    turn, foot = hoeing(body, over(3), over(4), over(5))
    return Act(body, marks=[("hits", 1.02)], holds=[carries_hoe(rig, body, turn, foot)], rough=True)


@act
def leans(rig):
    """He has dug, and telephones: his left hand rests on the end of the hoe, which stands beside
    him on its foot, 0.30 to his left and 0.27 ahead."""
    body = for_long(standing(rig), 9.0)
    count = body.count
    second = np.arange(count) / RATE
    whole = second[-1]
    # Some of his weight is on that hand, and goes a little to and fro.
    sway = np.sin(2 * np.pi * second / whole * 2) + 0.4 * np.sin(2 * np.pi * second / whole * 5 + 1)
    body.hips = body.hips + (0.028 + 0.006 * sway)[:, None] * X - 0.012 * Y
    body.trunk(
        pelvis=mul(about(Z, np.radians(3.0 + 0.5 * sway)), body["Hips"]), chest=mul(about(Z, np.radians(-5.0 - 0.9 * sway)), body["Spine2"]),
    )
    planted(body, body.down, stature=False)
    # He nods as he promises something, and looks out over the rice.
    nods = sum(np.exp(-(((second - at) / 0.16) ** 2)) * much for at, much in ((1.1, 1.0), (1.5, 0.7), (3.7, 0.8), (6.0, 1.0), (6.45, 0.6)))
    aside = 0.10 + 0.16 * np.sin(2 * np.pi * second / whole + 0.6)
    body.face(np.stack([aside, -0.05 - 0.13 * nods, np.ones(count)], 1), 0.9)
    body.carry("Head", about(Z, np.radians(-5.0)))
    at_ear(body, "Right")
    end = np.array([0.30, 1.072, 0.27])
    body.touch("Left", end, (-0.35, -0.10, 1.0), (0.05, -1.0, -0.05), elbow=(0.9, -0.5, -0.5), along=0.060, out=0.018)
    hands(body, "cup", "Left")
    return Act(body, circle=True, holds=[in_hand(rig)])
