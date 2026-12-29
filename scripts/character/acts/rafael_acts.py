"""What Rafael does."""

import numpy as np

import crowd_acts
import rigs
from act import Act, Held
from act import phone as in_hand
from body import RATE, Body, between_all, partly
from craft import (
    at_times, backwards, begun, circled, flowing, from_stand, gaze, homed, joined, like, mirrored, necked, planted, ramp, reaches,
    slower, tiptoe, treads, turned, worn,
)
from hands import hands
from puppet import above, breathe, breathing, facing, lying, posed, rests, swung
from rigs import SIDES, X, Y, Z, about, back, chain, frame, mul, rot, unit
from signature import tip
from sources import carried, clip, recording, taken
from stock import at_ear, carrying, heading, on_head, seated, standing
from turns import between, mixed, soft, steady

ACTS = {}


def act(make):
    ACTS[make.__name__.rstrip("_")] = make
    return make


@act
def phone(rig):
    body = standing(rig)
    hands(body, "loose")
    at_ear(body, "Right")
    return Act(body, circle=True, holds=[in_hand(rig)])


def reading(body, phone, share=1.0):
    """He holds the phone in front of him and looks at it."""
    ahead = rot(body["Hips"], Z)
    body.face(rot(body["Spine2"], np.array([-0.10, -0.60, 1.0])), 0.92 * np.asarray(share))
    place = body.at("Spine2") + rot(body["Hips"], np.array([-0.055, 0.045, 0.335]))
    phone.bring(
        body, place, up=ahead * 0.74 + 0.66 * Y, face=0.70 * Y - ahead * 0.66 + 0.12 * X, share=share, elbow=(-0.4, -1, -0.15),
    )
    hands(body, "phone", "Right", share)


@act
def read(rig):
    body, phone = standing(rig), in_hand(rig)
    hands(body, "loose")
    reading(body, phone)
    swiping(body, (0.9, 2.1, 4.6))
    return Act(body, circle=True, holds=[phone])


def swiping(body, times):
    """Now and then the thumb goes up over the glass."""
    swipes = sum(ramp(body.count, (0, 0), (at, 0), (at + 0.18, 1), (at + 0.5, 0), (99, 0)) for at in times)
    for joint, much in (("1", 0.10), ("2", 0.20), ("3", 0.22)):
        name = "RightHandThumb" + joint
        axis = rot(body["RightHand"], np.cross(body.rig.points["Right"], body.rig.palm["Right"]))
        body.put(name, mul(about(axis, swipes * much), body[name]))


@act
def lower(rig):
    """The phone goes from in front of him into the pocket of his trousers."""
    count = round(2.3 * RATE) + 1
    stand, phone = standing(rig), in_hand(rig)
    body = Body(rig, count)
    body.turns[:], body.hips[:] = stand.turns[:count], stand.hips[:count]
    body.down = np.ones((count, 2), bool)
    hands(body, "loose")
    calm = body.copy()
    reading(body, phone)
    # The eyes stay on it for a moment, then he looks down at the pocket, and up.
    ready = body.copy()
    body.mix(calm, ramp(count, (0, 0), (0.25, 0), (1.0, 1), (9, 1)))
    start = ready.at("RightHand")
    at = lambda it: body.at("Hips") + rot(body["Hips"], np.array(it, float))
    corners = [
        (0.0, start), (0.25, start), (0.62, at((-0.27, 0.13, 0.26))), (0.92, at((-0.245, 0.10, 0.07))),
        (1.30, at((-0.188, -0.060, 0.035))), (1.45, at((-0.188, -0.060, 0.035))), (1.85, at((-0.265, 0.06, 0.0))),
        (2.3, calm.at("RightHand")),
    ]
    path = flowing(count, *[(second, spot[min(round(second * RATE), count - 1)]) for second, spot in corners])
    share = ramp(count, (0, 1), (1.6, 1), (2.15, 0), (9, 0))
    body.reach("Right", path, share, elbow=(-0.75, -0.15, -0.65))
    inside = mul(frame((0.10, -0.98, 0.10), (0.95, 0.10, 0.10)), back(rig.hands["Right"]))
    before = mul(frame((0.15, -0.80, 0.55), (0.80, -0.10, -0.40)), back(rig.hands["Right"]))
    held = ready["RightHand"]
    turns = (0, held[0]), (0.25, held[15]), (0.92, before), (1.30, inside), (1.55, inside), (2.3, calm["RightHand"][-1])
    body.put("RightHand", swung(count, *turns))
    body.roll("Right")
    hands(body, "phone", "Right", ramp(count, (0, 1), (1.30, 1), (1.6, 0), (9, 0)))
    looks = ramp(count, (0, 0), (0.35, 0), (0.75, 1), (1.05, 1), (1.6, 0), (9, 0))
    body.face(unit(rot(body["Spine2"], np.array([-0.42, -0.80, 0.75]))), 0.75 * looks)
    # From then on it is in the pocket.
    phone.seconds = (0.0, 1.35)
    return Act(body, marks=[("away", 1.35)], holds=[phone])


# How high the seat of the bench is, whose middle is 0.30 m behind where he stands.
SEAT = 0.44
SITS = ("Hips", "LeftUpLeg", "RightUpLeg")


def leaning(body, share=1.0):
    """Both elbows on the thighs, just above the knees, and the hands hang between them."""
    for side, left in SIDES:
        knee, hip = body.at(side + "Leg"), body.at(side + "UpLeg")
        thigh = unit(knee - hip)
        # The elbow lies on top of the thigh; the forearm goes on over the knee, inwards.
        elbow = knee - thigh * 0.075 + np.array([0.0, 0.088, 0])
        shoulder = body.at(side + "Arm")
        wrist = np.stack([0.035 * left + 0 * knee[:, 0], knee[:, 1] - 0.055 - 0.02 * left, knee[:, 2] + 0.165 + 0.02 * left], 1)
        body.reach(side, wrist, share, elbow=unit(elbow - (shoulder + wrist) / 2))
        body.hand(side, points=(-0.45 * left, -0.85, 0.30), palm=(-0.80 * left, 0.15, -0.55), share=share)
    return body


@act
def sit(rig):
    count = 8 * RATE + 1
    full = breathing(count, 4.0)
    body = seated(rig, count, -0.36, 40 - 1.2 * full, facing(0, 22), ((0.17, 0.02, 9), (-0.17, -0.02, -11)))
    rests(body, SEAT, SITS)
    leaning(body)
    hands(body, "loose")
    return Act(body, circle=True)


@act
def sit_read(rig):
    """As in `sit`, but he holds a phone in front of him and reads."""
    body, phone = sit(rig).body, in_hand(rig)
    count = body.count
    knee, hip = body.at("RightLeg"), body.at("RightUpLeg")
    thigh = unit(knee - hip)
    place = np.array([-0.075, 0.795, 0.245]) + np.stack(
        [0 * knee[:, 0], 0.004 * np.sin(2 * np.pi * np.arange(count) / (count - 1)), 0 * knee[:, 0]], 1,
    )
    body.face(np.array([-0.06, -0.86, 1.0]), 0.92)
    # That elbow lies on the thigh, a little further back than before.
    rests_at = knee - thigh * 0.135 + np.array([0.0, 0.088, 0])
    shoulder = body.at("RightArm")
    phone.bring(
        body, place, up=np.array([0.10, 0.62, 0.78]), face=np.array([0.10, 0.78, -0.62]),
        elbow=unit(rests_at - (shoulder + place) / 2),
    )
    hands(body, "phone", "Right")
    swiping(body, (1.1, 2.9, 5.6))
    return Act(body, circle=True, holds=[phone])


def sitting_down(rig):
    """The way down to the bench, on the feet as they stand while he sits."""
    body = turned(carried(clip("bench"), rig, 2.62, 4.9), 0)
    homed(body, 1.6)
    seat = sit(rig).body
    for side, _ in SIDES:
        body[side + "Foot"], body[side + "ToeBase"] = seat[side + "Foot"][:1], seat[side + "ToeBase"][:1]
    # As far down and back as the bench is, in the time that it takes there.
    high = body.hips[:, 1]
    low = np.clip((high[0] - high) / (high[0] - high[90:].min()), 0, 1)[:, None]
    first = np.array([0, high[0], -0.02])
    aside = (body.hips - body.hips[0]) * [0.3, 0, 0]
    body.hips = first + aside + (seat.hips[0] - first) * np.concatenate([low, low, low**0.8], 1)
    body.down = np.ones((body.count, 2), bool)
    ankles = [seat.at(side + "Foot")[0] for side, _ in SIDES]
    reaches(body, [np.tile(it, (body.count, 1)) for it in ankles], body.down)
    for (side, left), ankle in zip(SIDES, ankles):
        body.step(side, ankle, seat[side + "Foot"][0], knee=(0.25 * left, 0.2, 1))
    return body, seat


@act
def sit_down(rig):
    body, seat = sitting_down(rig)
    hands(body, "loose")
    body.mix(like(body, seat), ramp(body.count, (0, 0), (0.95, 0), (1.9, 1), (9, 1)))
    body = body.cut(0, 1.95)
    body.down = np.ones((body.count, 2), bool)
    return Act(from_stand(body, standing(rig), 0.45, 0), marks=[("sits", 1.05)])


@act
def stand_up(rig):
    body = backwards(sit_down(rig).body)
    body.down = np.ones((body.count, 2), bool)
    return Act(body, marks=[("off", 0.9)])


def talking(rig):
    body = homed(planted(carried(clip("rafael-stands"), rig, 0.0, 7.2)), 1.0)
    body.nod(8)
    return hands(body, "open")


@act
def talk(rig):
    """With one hand, because there is a bag in the other one."""
    return Act(circled(carrying(talking(rig)), 0.75, 6.75, 0.7), circle=True)


@act
def talk_both(rig):
    return Act(circled(talking(rig), 0.75, 6.75, 0.7), circle=True)


def pleading(rig):
    body = carried(clip("rafael-stands"), rig, 11.6, 20.4)
    # Not quite as deep down as he bent for it.
    body.trunk(pelvis=mixed(body["Hips"], heading(body), 0.45), chest=mixed(body["Spine2"], heading(body), 0.45))
    body = homed(planted(body), 1.0)
    gaze(body, -8, 3)
    return hands(body, "begs")


@act
def plead(rig):
    """With one hand, because there is a bag in the other one."""
    return Act(circled(carrying(pleading(rig)), 1.0, 8.4, 0.8), circle=True)


@act
def plead_both(rig):
    return Act(circled(pleading(rig), 1.0, 8.4, 0.8), circle=True)


@act
def take(rig):
    stand = standing(rig)
    body = homed(planted(carried(clip("rafael-stands"), rig, 20.35, 24.3)))
    count, low = body.count, 1.55
    # Both arms just hang, except for what they have to do.
    for side in ("Left", "Right"):
        early = 1 if side == "Left" else ramp(count, (0, 1), (0.55, 1), (1.15, 0), (9, 0))
        worn(body, like(body, stand), side + "Arm", side + "ForeArm", side + "Hand", share=early, hangs=True)
    # Down to the ground with it, with the knees and not with the back alone.
    down = ramp(count, (0.5, 0), (low - 0.1, 1), (low + 0.25, 1), (2.75, 0), (9, 0))
    feet = [(body.at(s + "Foot").copy(), body[s + "Foot"].copy()) for s, _ in SIDES]
    body.hips = body.hips + down[:, None] * [0, -0.20, -0.02]
    for (side, _), (place, turn) in zip(SIDES, feet):
        body.step(side, place, turn)
    spot = np.array([-0.10, 0.115, 0.34])
    path = flowing(
        count, (0.9, (-0.25, 0.62, 0.16)), (low - 0.12, spot + [0, 0.035, 0]), (low, spot), (low + 0.12, spot),
        (low + 0.6, (-0.20, 0.62, 0.30)), (9, (-0.20, 0.62, 0.30)),
    )
    share = ramp(count, (0.75, 0), (low - 0.25, 1), (low + 0.35, 1), (low + 0.85, 0), (9, 0))
    body.reach("Right", path, share, elbow=(-0.8, 0.5, -0.3))
    body.hand("Right", points=(0.12, -0.88, 0.42), palm=(0.55, -0.35, -0.75), share=share)
    # The other hand leans on the knee.
    knee = body.at("LeftLeg") + rot(body["LeftUpLeg"], np.array([0.035, -0.02, 0.10])) - [0, 0.09, 0]
    leans = ramp(count, (0.6, 0), (1.15, 1), (low + 0.35, 1), (low + 0.95, 0), (9, 0))
    body.reach("Left", knee, leans, elbow=(1.0, -0.1, -0.25))
    body.hand("Left", points=(-0.50, -0.55, 0.65), palm=rot(body["LeftUpLeg"], -Z), share=leans)
    shows = ramp(count, (low + 0.5, 0), (low + 1.35, 1), (3.95, 1))
    hands(body, "loose")
    hands(body, "open", "Right", ramp(count, (0.8, 0), (low - 0.35, 1), (low - 0.02, 1), (low + 0.1, 0), (9, 0)))
    hands(body, "pinch", "Right", ramp(count, (low - 0.04, 0), (low + 0.1, 1), (low + 0.6, 1), (low + 1.2, 0), (9, 0)))
    reading(body, in_hand(rig), shows)
    phone = in_hand(rig)
    phone.seconds = (low + 0.08, 1e6)
    return Act(from_stand(body, stand, 0.4, 0), marks=[("holds", low + 0.08)], holds=[phone])


@act
def search(rig):
    body = homed(planted(carried(recording("40_10"), rig, 18.15, 22.35)), 0.5)
    hands(body, "loose")
    hands(body, "flat", "Right", ramp(body.count, (0, 0), (1.05, 0), (1.45, 0.9), (2.85, 0.9), (3.35, 0), (9, 0)))
    down = body.down
    carrying(body).down = down
    tiptoe(body, 0.055 * ramp(body.count, (0, 0), (1.55, 0), (2.0, 1), (2.7, 1), (3.1, 0), (9, 0)))
    return Act(from_stand(body, standing(rig), 0.4, 0.45, 0.8))


def waiting(rig):
    body = homed(planted(carried(recording("40_10"), rig, 23.3, 39.75)), 1.0)
    return hands(body, "loose")


@act
def wait(rig):
    """He has a bag in his left hand, runs the other one through his hair, turns round, looks
    down the road, and leans on one leg."""
    body = carrying(begun(circled(waiting(rig), 1.0, 16.4, 0.9), 6.6))
    through_hair(body, 0.3)
    return Act(body, circle=True)


@act
def pace(rig):
    """The same with empty hands, as somebody waited who was recorded: hands on his hips, a
    look at his watch."""
    return Act(circled(waiting(rig), 1.0, 16.4, 0.9), circle=True)


def through_hair(body, since):
    """The right hand goes up, over the hair from the forehead to the neck, stays there for a
    moment and comes down again."""
    count, long = body.count, 3.75
    at = np.arange(count) / RATE - since
    # The way up and down is somebody's own.
    did = carried(recording("81_18"), body.rig, 0.4, 6.2)
    own = at_times(did, (np.interp(at, (0, 0.60, 0.80, 0.95, 2.80, long), (0.50, 1.02, 2.60, 2.80, 5.05, 5.95)) - 0.4) * RATE)
    clock = lambda *corners: ramp(
        count, (0, corners[0][1]), *[(since + second, value) for second, value in corners], (99, corners[-1][1]),
    )
    flows = lambda *corners: flowing(count, *[(since + second, value) for second, value in corners])
    worn(body, own, "RightArm", "RightForeArm", "RightHand", share=clock((0, 0), (0.35, 1), (long - 0.55, 1), (long, 0)))
    body.nod(clock((0.35, 0), (1.0, 13), (1.7, 11), (2.4, -3), (3.2, 0)))
    ways = flows(
        (0.95, (-0.32, 0.62, 0.85)), (1.30, (-0.32, 1.0, 0.25)), (1.62, (-0.32, 0.85, -0.60)), (1.95, (-0.30, 0.20, -1.0)),
        (2.25, (-0.30, -0.35, -1.0)), (2.50, (-0.38, -0.22, -1.0)), (2.75, (-0.34, -0.36, -1.0)), (3.0, (-0.42, -0.30, -1.0)),
    )
    points = flows(
        (0.95, (0.25, 0.85, -0.35)), (1.30, (0.25, 0.10, -1.0)), (1.62, (0.35, -0.60, -0.75)), (1.95, (0.75, -0.65, -0.10)),
        (2.25, (1.0, -0.30, 0.10)), (3.0, (1.0, -0.30, 0.15)),
    )
    elbow = flows((0.95, (-0.80, -0.35, 0.50)), (1.62, (-0.85, 0.10, 0.55)), (2.25, (-1.0, 0.10, 0.35)), (3.0, (-1.0, 0.0, 0.40)))
    seen = lambda it: rot(body["Head"], it)
    touches = clock((0.66, 0), (0.98, 1), (2.72, 1), (3.05, 0))
    body.touch(
        "Right", on_head(body, ways), seen(points), seen(-ways), touches, elbow=rot(body["Spine2"], elbow), along=0.080,
        out=0.020,
    )
    hands(body, "loose", "Right")
    hands(body, "rests", "Right", clock((0.3, 0), (0.8, 1), (2.8, 1), (3.4, 0)))
    return body


@act
def still(rig):
    body = standing(rig)
    # He looks at one thing only.
    body.face([0, -0.07, 1], 0.85)
    fists = ramp(body.count, (0, 0.15), (3.4, 0.95), (5.0, 1.0), (6.7, 0.15))
    hands(body, "loose")
    hands(body, "fist", share=fists)
    return Act(body, circle=True)


# While he kneels: where his left knee and ankle are. The right ones are on the other side.
KNEE, HEEL = np.array([0.235, 0.058, 0.10]), np.array([0.205, 0.078, -0.385])
# The soles look up then, and the toes point back.
BACK = facing(0, 166)


def knelt(body, high, knee=KNEE, heel=HEEL):
    """Puts somebody on both knees, with the joints of the hips so high above the ground, and
    as far behind the knees as the thighs are long."""
    rig, count = body.rig, body.count
    high = np.broadcast_to(np.asarray(high, float), (count,))
    aside = knee[0] - rig.at("LeftUpLeg")[0]
    behind = np.sqrt(np.maximum(rig.thigh**2 - aside**2 - (high - knee[1]) ** 2, 1e-4))
    middle = np.stack([0 * high, high, knee[2] - behind], 1)
    joints = (rig.at("LeftUpLeg") + rig.at("RightUpLeg")) / 2 - rig.at("Hips")
    body.hips = middle - rot(body["Hips"], joints)
    for side, left in SIDES:
        folded(body, side, knee * [left, 1, 1], heel * [left, 1, 1])
    body.down = np.zeros((count, 2), bool)
    return body


def folded(body, side, knee, heel):
    """One leg with its knee and its instep on the ground."""
    hip = body.at(side + "UpLeg")
    upper = unit(knee - hip)
    knee = hip + upper * body.rig.thigh
    lower = np.broadcast_to(unit(heel - knee), upper.shape)
    body.leg(side, upper, lower, unit(upper - lower))
    left = 1.0 if side == "Left" else -1.0
    body.sole(side, mul(about(Y, np.array(np.radians(-6.0 * left))), BACK))
    body.toes(side, -0.15)


def on_thighs(body, share=1.0, along=0.66):
    """Both hands lie on the thighs, with the fingers inwards and the elbows out."""
    for side, left in SIDES:
        hip, knee = body.at(side + "UpLeg"), body.at(side + "Leg")
        way = unit(knee - hip)
        up = unit(np.cross(np.cross(way, Y), way))
        spot = hip + (knee - hip) * along + up * 0.082 - np.array([0.012 * left, 0, 0])
        body.touch(side, spot, way * 0.80 - X * 0.62 * left, -up, share, elbow=(0.95 * left, 0.10, -0.45), along=0.075, out=0.020)
    return body


@act
def spent(rig):
    body = necked(carried(clip("kneel"), rig, 16.4, 25.4))
    homed(body, 4)
    count = body.count
    # Four breaths, deep and fast, and the back goes along with them.
    full = breathing(count, 1.9)
    body.trunk(chest=mul(about(rot(body["Spine2"], X), np.radians(-5.0 * full + 2.0)), body["Spine2"]))
    breathe(body, full, chest=3.0, shoulders=6.0)
    knelt(body, 0.285 + 0.004 * full)
    on_thighs(body)
    hands(body, "rests")
    body = circled(body, 0.7, 0.7 + 4 * 1.9, 0.7)
    body.down = np.zeros((body.count, 2), bool)
    return Act(body, circle=True)


def trembling(count, much, seed):
    """How far a hand that cannot be held still is off its place."""
    at = np.arange(count) / RATE
    first = np.random.default_rng(seed).uniform(0, 2 * np.pi, (3, 3))
    waves = [np.sin(2 * np.pi * often * at[:, None] + first[k]) for k, often in enumerate((6.3, 8.1, 10.4))]
    return much * (0.5 * waves[0] + 0.35 * waves[1] + 0.25 * waves[2])


@act
def hands_(rig):
    """He raises them in front of him and looks at them, inside and outside. Then he gets up,
    slowly, with a hand on his knee, and off the one who lies below him."""
    kneels, stand = spent(rig).body, standing(rig)
    count, rises = round(8.2 * RATE) + 1, 4.55
    body = Body(rig, count)
    order = np.arange(count) % (kneels.count - 1)
    body.turns, body.hips = kneels.turns[order].copy(), kneels.hips[order].copy()
    # The way up as somebody did it, only slower, from one knee to both feet.
    up = necked(mirrored(slower(carried(clip("kneel"), rig, 6.45, 7.85), 1.55)))
    turned(up, -np.arctan2(*rot(up["Hips"][-1], Z)[[0, 2]]))
    late = np.clip(np.arange(count) - round(rises * RATE), 0, up.count - 1)
    share = ramp(count, (0, 0), (3.75, 0), (rises + 0.25, 1), (99, 1))
    for name in ("Hips", "Spine", "Spine1", "Spine2", "Neck", "Head"):
        body[name] = between_all(body[name], up[name][late], share)
    for side, _ in SIDES:
        for bone, name in enumerate(rig.names):
            if name.startswith(side) and "Leg" not in name and "Foot" not in name and "Toe" not in name:
                body.turns[:, bone] = between_all(body.turns[:, bone], up.turns[late, bone], share)
    # The left hip comes up with its leg, over the one who lies there.
    over_ = np.radians(flowing(count, (0, 0), (4.95, 0), (5.45, 20), (5.95, 17), (6.45, 0), (99, 0)))
    for name, part in (("Hips", 1.0), ("Spine", 0.55), ("Spine1", 0.2)):
        body[name] = mul(about(Z, part * over_), body[name])
    # He gets off to the right: over onto that foot, and up on it.
    joints = (rig.at("LeftUpLeg") + rig.at("RightUpLeg")) / 2 - rig.at("Hips")
    start = kneels.hips[0] + rot(kneels["Hips"][0], joints)
    path = flowing(
        count, (0, start), (3.7, start), (4.25, (0.01, 0.375, 0.02)), (4.8, (-0.10, 0.405, 0.03)), (5.35, (-0.33, 0.52, 0.05)),
        (5.80, (-0.54, 0.72, 0.05)), (6.25, (-0.655, 0.875, 0.04)), (6.7, (-0.650, 0.905, 0.02)), (7.3, (-0.565, 0.915, 0.0)),
        (7.8, (-0.582, 0.915, -0.005)), (99, (-0.580, 0.915, -0.005)),
    )
    path[:, 1] += (body.hips[:, 1] - kneels.hips[0, 1]) * ramp(count, (0, 1), (3.7, 1), (4.2, 0), (99, 0))
    body.hips = path - rot(body["Hips"], joints)
    # The right foot goes out first. The left one follows over the one who lies there.
    ways = dict(
        Left=(5.20, 6.45, (0.13, 0.36, -0.34), (-0.12, 0.44, -0.26), (-0.36, 0.26, -0.10), (-0.455, rig.ankle, -0.015)),
        Right=(4.35, 4.98, (-0.27, 0.22, -0.22), (-0.44, 0.24, -0.08), (-0.62, 0.16, 0.04), (-0.705, rig.ankle, 0.055)),
    )
    for side, left in SIDES:
        begin, end, *spots = ways[side]
        knee, heel = KNEE * [left, 1, 1], HEEL * [left, 1, 1]
        folded(body, side, knee, heel)
        bent_ = [body[side + it].copy() for it in ("UpLeg", "Leg", "Foot", "ToeBase")]
        toes = np.array([0.19 * left, 0.172, -0.300])
        along = [begin + (end - begin) * it for it in (0.30, 0.55, 0.80)]
        ankle = flowing(
            count, (0, heel), (begin - 0.35, heel), (begin, toes), *zip(along, spots[:3]), (end, spots[3]), (99, spots[3]),
        )
        tilt = flowing(
            count, (0, 166.0), (begin - 0.35, 166.0), (begin, 82.0), (along[1], 42.0), (along[2], 14.0), (end, 0.0), (99, 0.0),
        )
        goes = ramp(count, (0, 0), (begin - 0.35, 0), (begin, 1), (99, 1))
        body.step(side, ankle, facing(9 * left, tilt), knee=(0.30 * left, 0.45, 1.0))
        # The toes bend while he is on them.
        body.toes(
            side, flowing(count, (0, -0.15), (begin - 0.35, -0.15), (begin, 1.30), (along[0], 0.45), (along[1], 0.1), (99, 0.0)),
        )
        for it, was in zip(("UpLeg", "Leg", "Foot", "ToeBase"), bent_):
            body[side + it] = between_all(was, body[side + it], goes)
    second = np.arange(count) / RATE
    body.down = np.stack([second > 6.45, second > 4.98], 1)
    # Both hands on the thighs, then in front of his eyes.
    lifts = ramp(count, (0, 0), (0.15, 0), (1.0, 1), (3.15, 1), (3.85, 0), (99, 0))
    on_thighs(body, ramp(count, (0, 1), (0.1, 1), (0.6, 0), (3.2, 0), (3.85, 1), (4.2, 1), (4.7, 0), (99, 0)))
    over = ramp(count, (0, 0), (2.0, 0), (2.55, 1), (99, 1))
    for seed, (side, left) in enumerate(SIDES):
        spot = body.at("Hips") + np.array([0.105 * left, 0.325 + 0.02 * left, 0.285]) + trembling(count, 0.0045, seed)
        points = unit(np.array([-0.38 * left, 0.62, 0.62]) + trembling(count, 0.035, seed + 9))
        inside = np.array([-0.30 * left, 0.55, -0.80]) + trembling(count, 0.035, seed + 5)
        # They turn as a forearm does: the thumbs come past his face towards each other.
        palm = rot(about(points, left * np.radians(172) * over), inside)
        body.touch(side, spot, points, palm, lifts, elbow=(0.55 * left, -1, -0.1))
    # His eyes go from one hand to the other.
    both = (body.at("LeftHand") + body.at("RightHand")) / 2 + np.stack(
        [flowing(count, (0, 0), (1.0, 0.10), (1.9, -0.12), (2.9, 0.02), (99, 0)), 0.05 + 0 * lifts, 0 * lifts], 1,
    )
    body.face(unit(both - body.at("Head", np.array([0, 0.08, 0.08]))), 0.85 * lifts)
    # The right hand pushes on the knee until he is up.
    knee = body.at("RightLeg") + rot(body["RightUpLeg"], np.array([0.0, 0.03, 0.095]))
    pushes = ramp(count, (0, 0), (4.60, 0), (5.10, 1), (5.75, 1), (6.25, 0), (99, 0))
    body.touch(
        "Right", knee, (0.55, -0.35, 0.75), rot(body["RightUpLeg"], -Z), pushes, elbow=(-0.9, 0.1, -0.5), along=0.075, out=0.018,
    )
    hands(body, "rests")
    hands(body, "begs", share=lifts)
    hands(body, "loose", share=ramp(count, (0, 0), (5.6, 0), (6.4, 1), (99, 1)))
    body = from_stand(body, stand, 0, 1.5)
    goes = ramp(count, (0, 0), (4.9, 0), (6.35, 1), (99, 1))[:, None]
    return Act(body, marks=[("looks", 0.95), ("rises", rises)], way=(goes * [-0.58, 0, 0.02], 0 * goes[:, 0]))


def lays(body, side, spots, points, palms, elbow, most=14.0):
    """Lays a hand somewhere, and turns it on its palm until the wrist is hardly bent sideways:
    that is what a hand does which is free to."""
    for again in range(4):
        body.touch(side, spots, points, palms, elbow=elbow)
        if again == 3:
            break
        points, palm = (rot(body[side + "Hand"], it[side]) for it in (body.rig.points, body.rig.palm))
        fore = unit(body.at(side + "Hand") - body.at(side + "ForeArm"))
        aside = np.degrees(np.arctan2((np.cross(points, fore) * palm).sum(-1), (points * fore).sum(-1)))
        points = rot(about(palm, np.radians(aside - most * np.tanh(aside / most))), points)


# The fingers of a hand that lies around the other forearm, and across the back of the other hand:
# bent by as much as brings each of them onto the skin and no further.
AROUND_ARM = dict(bend=((14, 15, 8), (20, 22, 12), (16, 18, 10), (12, 14, 8)), spread=1, thumb=(-0.45, -0.40, 0.15), across=-0.1)
ACROSS_BACK = dict(bend=((13, 14, 7), (20, 22, 11), (31, 34, 17), (40, 43, 22)), spread=2, thumb=(0.30, 0.40, 0.0), across=-0.9)


@act
def wash(rig):
    """He washes his hands in the sea, on his knees: palm on palm in the water, the back of the
    left one, in again, the back of the right one and up along that forearm. The edge of the
    floor is 0.16 m ahead of him, and the water 0.12 m below it."""
    count = 8 * RATE + 1
    # Somebody on his knees who rubs his hands: what back and head do with it all by themselves.
    did = circled(necked(carried(clip("kneel"), rig, 26.3, 35.0)), 0.6, 8.6, 0.6)

    def life(name, share):
        turns = steady(did[name])
        return partly(mul(turns, back(unit(turns.mean(0)))), np.full(count, share))

    # How far his back leans: his arms are short, so it goes down with them twice.
    lean = flowing(
        count, (0, 51), (0.20, 52), (1.05, 80), (1.7, 78), (2.3, 79), (3.15, 57), (3.6, 55), (3.95, 57), (4.85, 79), (5.25, 78),
        (6.25, 46), (6.8, 44), (7.3, 45), (8.0, 51),
    )
    # How the hands go along each other: none of the strokes is like the other.
    rub = flowing(
        count, (0, 0), (0.7, 0), (1.02, 0.5), (1.40, -1), (1.82, 1), (2.22, -0.8), (2.6, 0.4), (3.1, -0.7), (3.75, 1.3), (4.2, 0.2),
        (4.82, 0.5), (5.12, -0.9), (5.5, 0.6), (5.9, 0), (99, 0),
    )
    # The forearm that he washes last comes across, and he turns with it.
    turns = ramp(count, (5.25, 0), (6.25, 1), (6.9, 1), (7.8, 0), (99, 0))
    body = posed(
        rig, count, (0, 0.3, 0),
        mul(life("Hips", 0.8), facing(1.0 * rub, 24 + 0.72 * (lean - 50), 0)),
        mul(life("Spine2", 0.8), facing(2.2 * rub - 9 * turns, lean, 1.4 * rub + 2 * turns)),
        mul(life("Head", 0.5), facing(-9 * turns, 74 + 0.42 * (lean - 50), 0)),
    )
    breathe(body, breathing(count, 8 / 3, first=0.5), chest=2.6, shoulders=4.0)
    # From so near one sees whether his knees lie on the stone.
    knee, heel = KNEE - 0.013 * Y, HEEL - 0.013 * Y
    knelt(body, 0.271 - 0.0004 * (lean - 45), knee, heel)
    # The weight goes from one knee to the other, slowly.
    body.hips[:, 0] += flowing(count, (0, 0.002), (1.2, 0.011), (2.9, -0.004), (4.6, 0.008), (6.6, -0.013), (8.0, 0.002))
    for side, left in SIDES:
        folded(body, side, knee * [left, 1, 1], heel * [left, 1, 1])
        # The shoulders go along with the arms.
        body.carry(side + "Shoulder", about(rot(body["Spine2"], Y), np.radians(-(14 + 0.55 * (lean - 50)) * left)))

    def way(*corners):
        return [flowing(count, *((it[0], it[1 + k]) for it in corners)) for k in range(3)]

    def toward(first, second, share):
        return [a + (b - a) * share[:, None] for a, b in zip(first, second)]

    def on(hand, spots, points, palms):
        """The same, seen from one of his hands: towards its fingers, towards its thumb, and out
        of its back."""
        ahead, out = rot(body[hand + "Hand"], rig.points[hand]), -rot(body[hand + "Hand"], rig.palm[hand])
        axes = np.stack([ahead, np.cross(ahead, out) * (1 if hand == "Left" else -1), out], 1)
        seen = lambda it: np.einsum("ij,ijk->ik", np.broadcast_to(np.asarray(it, float), (count, 3)), axes)
        return [body.at(hand + "Hand") + ahead * 0.085 + seen(spots), seen(points), seen(palms)]

    # Where the middle of a palm is, where the fingers point and where the palm looks: of the
    # left hand while the right one washes it, and then of the right one.
    left_one = way(
        (0.00, (0.010, 0.140, 0.285), (-0.42, -0.50, 0.75), (-0.75, -0.62, -0.10)),
        (0.60, (0.045, 0.000, 0.300), (-0.20, -0.82, 0.52), (-0.92, -0.25, -0.15)),
        (1.05, (0.000, -0.108, 0.275), (-0.10, -0.94, 0.25), (-0.97, 0.05, -0.20)),
        (2.30, (0.000, -0.105, 0.280), (-0.10, -0.94, 0.25), (-0.97, 0.05, -0.20)),
        (3.10, (0.015, 0.090, 0.300), (-0.58, -0.38, 0.72), (-0.28, -0.90, -0.30)),
        (3.90, (0.010, 0.080, 0.300), (-0.58, -0.38, 0.72), (-0.28, -0.90, -0.30)),
        (4.45, (0.080, -0.015, 0.300), (-0.25, -0.85, 0.40), (-0.75, -0.30, -0.60)),
        (7.25, (0.080, 0.180, 0.290), (-0.45, -0.50, 0.74), (-0.70, -0.65, -0.20)),
        (8.00, (0.010, 0.140, 0.285), (-0.42, -0.50, 0.75), (-0.75, -0.62, -0.10)),
    )
    left_one[0] = left_one[0] - unit(left_one[1]) * (0.020 * rub)[:, None]
    right_one = way(
        (3.90, (-0.050, 0.110, 0.300), (0.40, -0.60, 0.65), (0.50, -0.70, -0.40)),
        (4.45, (-0.065, -0.020, 0.295), (0.20, -0.90, 0.30), (0.60, -0.30, -0.70)),
        (4.85, (-0.005, -0.100, 0.275), (0.22, -0.93, 0.22), (0.45, -0.15, -0.88)),
        (5.25, (-0.005, -0.098, 0.280), (0.22, -0.93, 0.22), (0.45, -0.15, -0.88)),
        (6.20, (0.035, 0.205, 0.300), (0.84, -0.25, 0.45), (0.05, -0.80, -0.60)),
        (6.80, (0.035, 0.210, 0.295), (0.84, -0.25, 0.45), (0.10, -0.80, -0.60)),
        (7.10, (0.028, 0.200, 0.292), (0.76, -0.34, 0.53), (0.45, -0.68, -0.58)),
        (7.40, (0.020, 0.180, 0.290), (0.60, -0.44, 0.65), (0.80, -0.36, -0.48)),
        (7.70, (0.013, 0.155, 0.287), (0.48, -0.48, 0.72), (0.92, 0.12, -0.25)),
        (8.00, (0.010, 0.140, 0.285), (0.42, -0.50, 0.75), (0.75, 0.62, 0.10)),
    )
    # The right hand on the left one: palm on palm, around the thumb onto the back, along it to
    # the fingers, and off again.
    washes = way(
        (0.00, (0, 0, -0.028), (0.85, -0.40, 0), (0, 0, 1)),
        (0.50, (0, 0.020, -0.080), (0.90, -0.30, 0), (0, 0.1, 1)),
        (0.92, (0, 0, -0.028), (0.97, -0.10, 0), (0, 0, 1)),
        (2.20, (0, 0, -0.028), (0.97, -0.10, 0), (0, 0, 1)),
        (2.68, (0, 0.085, 0), (0.90, 0, 0.3), (0, -1, 0)),
        (3.15, (0, 0, 0.026), (0.35, -0.94, 0), (0, 0, -1)),
        (3.90, (0.015, 0, 0.026), (0.50, -0.86, 0), (0, 0, -1)),
        (4.32, (0, 0.080, 0.050), (0.90, -0.20, 0), (0, -0.5, -0.8)),
        (7.60, (0, 0, -0.060), (0.85, -0.40, 0), (0, 0, 1)),
        (8.00, (0, 0, -0.028), (0.85, -0.40, 0), (0, 0, 1)),
    )
    washes[0] = washes[0] + X * (0.040 * rub)[:, None]
    elbow = flowing(
        count, (0, (0.80, 0.10, -0.55)), (5.3, (0.80, 0.10, -0.55)), (6.1, (0.90, 0.35, 0.05)), (7.1, (0.90, 0.35, 0.05)),
        (8.0, (0.80, 0.10, -0.55)),
    )
    # First the right hand washes the left one, then the other way round.
    other = ramp(count, (3.90, 0), (4.60, 1), (7.00, 1), (7.85, 0), (99, 0))
    lays(body, "Left", *left_one, elbow)
    lays(body, "Right", *toward(on("Left", *washes), right_one, other), (-0.80, 0.10, -0.55))
    # The left hand on the back of the right one, then along that forearm nearly to the elbow,
    # and down again.
    covers = on("Right", X * (0.026 * rub)[:, None] + [-0.026, 0.004, 0.026], (0.45, -0.90, 0), (0, 0, -1))
    wrist = body.at("RightHand")
    along = unit(body.at("RightForeArm") - wrist)
    outside = np.array([0.30, 0.80, 0.50])
    outside = unit(outside - along * (outside * along).sum(-1, keepdims=True))
    across = unit(0.8 * np.cross(outside, along) + 0.5 * along)
    far = flowing(count, (5.25, -0.080), (5.85, -0.030), (6.55, 0.120), (7.15, 0), (99, 0))
    # A forearm is thicker towards the elbow.
    thick = np.interp(far, [0, 0.12], [0.046, 0.054])
    strokes = [wrist + along * far[:, None] + outside * thick[:, None] + across * 0.012, across, -outside]
    lays(body, "Left", *toward(left_one, toward(covers, strokes, ramp(count, (5.25, 0), (5.85, 1), (99, 1))), other), elbow)
    hands(body, "rests")
    body.grip("Left", other, **AROUND_ARM)
    body.grip("Right", ramp(count, (2.70, 0), (3.20, 1), (3.90, 1), (4.35, 0), (99, 0)), **ACROSS_BACK)
    return Act(body, circle=True, marks=[("dips", 0.88), ("dips", 4.68)])


# A pen in the right hand, seen from its wrist along the fingers, towards the thumb and out
# of the palm: which way it points and where its tip is.
NIB, WRITES = np.array([0.130, 0.039, 0.104]), unit(np.array([0.491, -0.027, 0.871]))
# How the hand lies on the paper with it: where the fingers point, and where the palm looks.
LIES = np.array([0.313, 0.118, 0.943]), np.array([0.475, -0.879, -0.048])


@act
def sign(rig):
    """He reads for a moment, writes his name on the form, stroke by stroke as it appears
    there, and lifts the pen again."""
    seconds, begins, ends = 7.0, 1.7, 5.3
    body = at_times(standing(rig), np.linspace(0, standing(rig).count - 1, round(seconds * RATE) + 1))
    count = body.count
    at = np.arange(count) / RATE
    # He leans over the counter, on his left hand.
    for name, much in (("Spine", 5), ("Spine1", 8), ("Spine2", 7)):
        body.carry(name, chain(about(X, np.array(np.radians(much))), about(Y, np.array(np.radians(-2.0)))))
    body.hips = body.hips + [0.012, -0.006, -0.012]
    planted(body, np.ones((count, 2), bool), stature=False)
    hovers = np.array([-0.045, 1.075, 0.470])
    start, end = tip(np.array([0.0, 1.0]))
    path = flowing(
        count, (0, hovers), (0.7, hovers + [0.004, 0.003, 0.004]), (begins - 0.18, start + [0.002, 0.012, -0.002]),
        (begins, start), (99, start),
    )
    late = flowing(
        count, (0, end), (ends, end), (ends + 0.25, end + [-0.012, 0.020, -0.006]), (seconds - 0.5, hovers), (99, hovers),
    )
    path = np.where((at < begins)[:, None], path, np.where((at > ends)[:, None], late, tip((at - begins) / (ends - begins))))
    # The wrist goes along the line, and the fingers and the wrist's own bending do the rest.
    slow = soft(np.concatenate([path[-91:-1], path, path[1:91]]), 0.22 * RATE)[90:-90]
    points, palm = LIES
    turn = mul(frame(points, palm), back(rig.hands["Right"]))
    along, out = rig.points["Right"], rig.palm["Right"]
    thumb = -np.cross(out, along)
    seen = lambda it: it[0] * along + it[1] * thumb + it[2] * out
    arm = rot(turn, seen(NIB))
    bends = between(np.broadcast_to(arm, (count, 3)), unit(arm + path - slow))
    whole = mul(bends, turn)
    body.reach("Right", path - rot(whole, seen(NIB)), elbow=(-0.75, -0.75, -0.35))
    body.put("RightHand", whole)
    body.roll("Right")
    body.touch(
        "Left", (0.080, 1.043, 0.405), (-0.42, -0.10, 0.90), (0.10, -1.0, -0.05), elbow=(0.85, -0.55, -0.35), along=0.085,
        out=0.014,
    )
    # His eyes go along with the pen.
    eyes = body.at("Head", np.array([0, 0.09, 0.09]))
    looks = unit(soft(np.concatenate([path[-91:-1], path, path[1:91]]), 0.35 * RATE)[90:-90] - eyes)
    body.face(looks * [1, 0.72, 1], 0.95)
    hands(body, "loose")
    hands(body, "pen", "Right")
    hands(body, "flat", "Left")
    way = seen(WRITES)
    pen = Held("pen", "RightHand", between(Y, -way), rig.at("RightHand") + seen(NIB) - way * 0.070, (0.009, 0.140, 0.009))
    return Act(body, circle=True, marks=[("writes", begins), ("written", ends)], holds=[pen])


# How far ahead of his own place somebody lies in `down` over whom he kneels.
OVER = -0.80
# When he hits, in seconds of `beat`.
BLOWS = (0.93, 2.13, 3.43, 4.73, 6.23)


@act
def beat(rig):
    """He kneels over somebody and strikes down with his right hand, again and again, each
    time slower to lift it."""
    count = round(7.4 * RATE) + 1

    def over(rest, of):
        """What each blow does around its moment, slower from one to the next."""
        corners = [
            (blow + second, value) for blow, tired in zip(BLOWS, (0, 0.12, 0.25, 0.40, 0.55)) for second, value in of(tired)
        ]
        return flowing(count, (0, rest), *corners, (7.4, rest), (9, rest))

    # He pulls himself up for it, and falls into the blow with his chest and his shoulder.
    lean = over(
        40,
        lambda tired: (
            (-0.52, 39), (-0.21, 28 + 8 * tired), (-0.06, 47), (0.03, 57 - 4 * tired), (0.12, 57 - 4 * tired), (0.42, 45),
        ),
    )
    turn = over(-4, lambda tired: ((-0.52, -6), (-0.21, -33 + 10 * tired), (-0.06, 6), (0.03, 24), (0.12, 25), (0.42, 4)))
    high = over(
        0.368, lambda tired: ((-0.52, 0.368), (-0.21, 0.388 - 0.008 * tired), (0.06, 0.362), (0.16, 0.360), (0.42, 0.366)),
    )
    look = over(52, lambda tired: ((-0.52, 52), (-0.21, 45), (0.03, 60), (0.12, 61), (0.42, 54)))
    body = posed(rig, count, (0, 0.4, 0), facing(0.35 * turn, 0.62 * lean - 4), facing(turn, lean), facing(-3, look))
    breathe(body, breathing(count, 7.4 / 6), chest=2.5, shoulders=4.0)
    knelt(body, soft(high, 0.045 * RATE))
    # The left hand holds him down between the shoulders.
    body.touch(
        "Left", (0.085, 0.235, 0.505), (-0.45, -0.15, 0.88), (0.0, -1.0, -0.1), elbow=(0.9, 0.3, -0.45), along=0.075, out=0.02,
    )
    lifted = lambda tired: np.array([-0.35, 1.00 - 0.14 * tired, 0.14 + 0.06 * tired])
    fist = over(
        (-0.27, 0.56, 0.44),
        lambda tired: (
            (-0.52, (-0.28, 0.60, 0.40)), (-0.23, lifted(tired)), (-0.15, lifted(tired) + [0.03, -0.05, 0.07]),
            (-0.075, (-0.215, 0.675, 0.42)), (0.0, (-0.055, 0.300, 0.640)), (0.10, (-0.05, 0.285, 0.652)),
            (0.42, (-0.21, 0.47, 0.50)),
        ),
    )
    points = over(
        (0.10, -0.75, 0.65),
        lambda tired: (
            (-0.52, (0.10, -0.60, 0.75)), (-0.23, (0.15, 0.80, 0.25)), (-0.13, (0.22, 0.60, 0.70)), (-0.06, (0.30, -0.25, 0.85)),
            (0.0, (0.30, -0.80, 0.50)), (0.10, (0.30, -0.80, 0.50)), (0.42, (0.15, -0.75, 0.60)),
        ),
    )
    body.reach("Right", fist, elbow=(-0.95, 0.10, -0.55))
    body.hand("Right", points=points, palm=(0.75, 0.25, 0.10))
    hands(body, "rests", "Left")
    hands(body, "fist", "Right")
    return Act(body, circle=True, marks=[("blow", it) for it in BLOWS], rough=True)


# When somebody is hit by him, in seconds of `charge`, and how far ahead of him they stand.
HITS, STANDS = 0.77, 1.5


def back_of(other, count, side):
    """The place on somebody's back where he gets hold of them while they fall, and how that
    back is turned."""
    at = np.clip(np.arange(count) - round(HITS * RATE), 0, other.count - 1)
    spot = other.at("Spine2", (0.10 if side == "Left" else -0.10, 0.10, -0.125))[at] + [0, 0, STANDS]
    return spot, other["Spine2"][at]


@act
def charge(rig):
    """Two heavy steps, and he throws himself into the back of somebody who stands 1.5 m ahead
    of him. Both go down, and he comes to kneel over them."""
    runs_, falls = carried(clip("fight"), rig, 0.86, 1.62), mirrored(carried(clip("fight"), rig, 2.36, 3.02))
    homed(runs_, 0)
    turned(falls, -np.arctan2(*rot(falls["Hips"][0], Z)[[0, 2]]))
    # Shorter steps than on a run-up, and straight ahead: there is not much room.
    for it in (runs_, falls):
        it.hips[:, 2] = it.hips[0, 2] + (it.hips[:, 2] - it.hips[0, 2]) * 0.77
        it.hips[:, 0] = it.hips[0, 0] + (it.hips[:, 0] - it.hips[0, 0]) * 0.2
    over = 0.10
    falls.hips = falls.hips + (runs_.hips[runs_.count - round(over * RATE)] - falls.hips[0]) * [1, 0, 1]
    body = joined(runs_, falls, over=over)
    planted(body, treads(body), stature=False)
    body.hips[:, 2] -= body.hips[0, 2]
    # From there onto his knees, over the hips of the other one.
    ends = STANDS - OVER
    kneels = beat(rig).body
    late = Body(rig, round(0.80 * RATE) + 1)
    late.turns[:], late.hips[:] = kneels.turns[0], kneels.hips[0] + [0, 0, ends]
    down = body.down
    body = joined(body, late, over=0.50)
    count = body.count
    # He comes down on top of them, not beside or before them.
    place = flowing(
        count, (0.60, 0.50), (0.70, 0.66), (HITS, 0.80), (0.90, 1.14), (1.0, 1.43), (1.1, 1.73), (1.2, 2.00), (1.3, 2.18),
        (1.42, 2.285), (9, ends),
    )
    high = flowing(
        count, (0.60, 0.86), (HITS, 0.85), (0.90, 0.83), (1.0, 0.78), (1.1, 0.69), (1.2, 0.56), (1.3, 0.43), (1.38, 0.365),
        (1.48, 0.355), (1.63, 0.38),
    )
    middle = (body.at("LeftUpLeg") + body.at("RightUpLeg")) / 2
    share = ramp(count, (0, 0), (0.60, 0), (0.80, 1), (9, 1))
    body.hips[:, 1] += (high - middle[:, 1]) * share
    body.hips[:, 2] += (place - middle[:, 2]) * share
    # The chest goes ahead of everything, one shoulder first, and the head aside.
    lean = flowing(count, (0.50, 26), (0.66, 38), (HITS, 50), (0.95, 62), (1.15, 66), (1.32, 62), (1.45, 48), (1.63, 38), (9, 38))
    share = ramp(count, (0, 0), (0.45, 0), (0.70, 1), (1.38, 1), (1.62, 0), (9, 0))
    aside = flowing(count, (0.5, 0), (0.8, 14), (1.2, 10), (1.5, 0), (9, 0))
    body.trunk(
        pelvis=mixed(body["Hips"], facing(0.4 * aside, 0.66 * lean), share),
        chest=mixed(body["Spine2"], facing(aside, lean), share),
    )
    body.face(rot(facing(-1.6 * aside, 0.62 * lean), Z), share)
    for side, left in SIDES:
        foot = ramp(count, (0, 0), (1.16, 0), (1.36, 1), (9, 1))
        body.step(side, np.array([0.225 * left, 0.075, ends - 0.39]), body[side + "Foot"].copy(), share=foot)
    # Both hands into the back, and with it all the way down.
    other = crowd_acts.ACTS["struck"](rigs.crowd()).body
    grips = body.copy()
    for side, left in SIDES:
        spot, turn = back_of(other, count, side)
        grips.touch(
            side, spot, rot(turn, (-0.35 * left, 1.0, 0.1)), rot(turn, (0, 0.05, 1.0)), elbow=(0.95 * left, 0.05, -0.30),
            along=0.075, out=0.02,
        )
        lets_go = ((1.30, 1), (1.60, 0)) if left > 0 else ((1.18, 1), (1.48, 0))
        share = ramp(count, (0, 0), (0.42, 0), (HITS - 0.03, 1), *lets_go, (9, 0))
        worn(body, grips, side + "Arm", side + "ForeArm", side + "Hand", share=share)
    above(body, feet=("Left", "Right"), arms=("Left", "Right"))
    body.down = np.zeros((count, 2), bool)
    body.down[: round(0.62 * RATE)] = down[: round(0.62 * RATE)]
    hands(body, "loose")
    hands(body, "open", share=ramp(count, (0, 0), (0.45, 0), (0.70, 1), (1.3, 1), (1.6, 0), (9, 0)))
    hands(body, "rests", "Left", ramp(count, (0, 0), (1.3, 0), (1.6, 1), (9, 1)))
    hands(body, "fist", "Right", ramp(count, (0, 0), (1.2, 0), (1.5, 1), (9, 1)))
    from_stand(body, standing(rig), 0.22, 0)
    # The place that he is seen from goes along with him, and ends where he kneels.
    goes = body.hips[:, 2] - body.hips[0, 2]
    goes = goes * ends / goes[-1]
    goes = soft(np.pad(goes, 60, "edge"), 0.12 * RATE)[60:-60]
    goes = (goes - goes[0]) * ends / (goes[-1] - goes[0])
    way = np.stack([0 * goes, 0 * goes, goes], 1), 0 * goes
    return Act(body, marks=[("hit", HITS), ("lands", 1.36)], way=way, rough=True)


@act
def tackle(rig):
    """The same at the end of a run: a stride at full speed, and then into the back of
    somebody who stands 3.1 m ahead."""
    late, runs_ = charge(rig).body, taken(rig, "09_01", "go", True)
    hits, further = 0.54, 1.60
    count = late.count - round((HITS - hits) * RATE)
    at = np.arange(count) / RATE
    # Both have the right foot on the ground at this moment.
    meets, stands, long = 0.42, 0.13, runs_.count - 1
    runs_.hips = runs_.hips - (runs_.hips[-1] - runs_.hips[0]) * (np.arange(long + 1) / long)[:, None]
    phase = (stands * RATE + (at - meets) * RATE * 0.955) % long
    body = at_times(runs_, phase)
    falls = at_times(late, np.where(at < hits, HITS - (hits - at) * 1.12, HITS + at - hits) * RATE)
    body.mix(falls, ramp(count, (0, 0), (0.32, 0), (0.50, 1), (9, 1)))
    middle = lambda it: (it.at("LeftUpLeg") + it.at("RightUpLeg")) / 2
    then = middle(falls)[:, 2] + further
    gets = np.interp(hits, at, then)
    # He is as fast as he runs until he hits, and then as heavy as both of them.
    before = flowing(
        count, (0, 0), (0.1, 0.46), (0.2, 0.92), (0.3, 1.38), (meets, gets - 0.40), (hits, gets), (hits + 0.1, gets + 0.26),
    )
    goes = np.where(at < hits, before, then)
    goes = np.concatenate([4.6 * np.arange(-60, 0) / RATE, goes, np.full(60, goes[-1])])
    goes = soft(goes, 2.5)[60:-60]
    aside = middle(body)[:, 0] * (1 - ramp(count, (0, 0), (0.2, 0), (0.5, 1), (9, 1)))
    body.hips = body.hips + np.stack([-aside, 0 * at, goes - middle(body)[:, 2]], 1)
    hands(body, "loose", share=ramp(count, (0, 1), (0.2, 1), (0.45, 0), (9, 0)))
    # The last step, from which he jumps.
    spot = flowing(
        count, (0, (-0.085, rig.ankle, 1.86)), (0.44, (-0.085, 0.085, 1.86)), (0.50, (-0.095, 0.155, 1.90)),
        (0.58, (-0.20, 0.21, 2.02)), (9, (-0.20, 0.21, 2.02)),
    )
    body.step(
        "Right", spot, facing(-6, flowing(count, (0, -8), (0.37, 0), (0.43, 8), (0.50, 42), (0.58, 60), (9, 60))),
        ramp(count, (0, 0), (0.26, 0), (0.37, 1), (0.50, 1), (0.60, 0), (9, 0)),
    )
    above(body, feet=("Left", "Right"), sink=0.024)
    body.down = np.zeros((count, 2), bool)
    body.down[(at > 0.36) & (at < 0.45), 1] = True
    ends = STANDS + further - OVER
    # Beyond the beginning he comes on as fast as he runs.
    wide = np.concatenate([4.6 * np.arange(-60, 0) / RATE, goes, np.full(60, goes[-1])])
    along = soft(wide, 0.05 * RATE)[60:-60]
    along = (along - along[0]) * ends / (along[-1] - along[0])
    return Act(
        body, marks=[("hit", hits), ("lands", 1.36 - HITS + hits)], way=(np.stack([0 * along, 0 * along, along], 1), 0 * along),
        rough=True,
    )


# He lies along the bench on his back, his head on a bag to the left of where he sat.
LIES_AT = -0.245
# How he gets there, in seconds: when he is on his back, and when his arm and his legs lie
# as they stay.
ON_BACK, SETTLED = 2.5, 3.7


def over_time(at, *corners):
    """Like `flowing`, for a movement that has a clock of its own."""
    fine = flowing(round((SETTLED + 1) * RATE) * 4 + 1, *[(second * 4, value) for second, value in corners])
    spot = np.clip(np.asarray(at, float) * 4 * RATE, 0, len(fine) - 1.001)
    low = spot.astype(int)
    share = (spot - low).reshape((-1,) + (1,) * (fine.ndim - 1))
    return fine[low] * (1 - share) + fine[low + 1] * share


def on_bench(rig, clock, head=None, breath=0.0):
    """Between sitting on a bench and lying on it: `clock` says for each moment how far he
    has come, and `head` the same for his head, if that goes before the rest."""
    clock = np.asarray(clock, float)
    count, head = len(clock), clock if head is None else np.asarray(head, float)
    turn = lambda at, ups, fronts: lying(over_time(at, *ups), over_time(at, *fronts))
    chest = turn(
        clock,
        (
            (0, (0, 0.88, 0.47)), (0.5, (0.22, 0.93, 0.28)), (1.0, (0.52, 0.85, 0.04)), (1.5, (0.76, 0.64, -0.06)),
            (2.0, (0.93, 0.36, -0.04)), (ON_BACK, (0.980, 0.20, 0)), (3.0, (0.988, 0.155, 0)), (9, (0.988, 0.155, 0)),
        ),
        (
            (0, (0, -0.47, 0.88)), (0.5, (0.10, -0.28, 0.95)), (1.0, (0.0, 0.0, 1)), (1.5, (-0.22, 0.35, 0.89)),
            (2.0, (-0.22, 0.80, 0.55)), (ON_BACK, (-0.15, 0.97, 0.18)), (3.0, (-0.12, 0.99, 0.05)), (9, (-0.12, 0.99, 0.05)),
        ),
    )
    pelvis = turn(
        clock,
        (
            (0, (0, 0.995, 0.09)), (0.5, (0.08, 0.99, -0.02)), (1.0, (0.28, 0.94, -0.16)), (1.5, (0.58, 0.80, -0.16)),
            (2.0, (0.86, 0.50, -0.08)), (ON_BACK, (0.985, 0.17, 0)), (3.0, (1, 0.03, 0)), (9, (1, 0.03, 0)),
        ),
        (
            (0, (0, -0.09, 0.995)), (0.5, (-0.05, 0.02, 0.99)), (1.0, (-0.30, 0.27, 0.91)), (1.5, (-0.50, 0.50, 0.70)),
            (2.0, (-0.45, 0.80, 0.40)), (ON_BACK, (-0.17, 0.98, 0.12)), (3.0, (-0.03, 1, 0.0)), (9, (-0.03, 1, 0.0)),
        ),
    )
    looks = turn(
        head,
        (
            (0, (0, 0.93, 0.37)), (0.4, (0.10, 0.95, 0.25)), (1.0, (0.40, 0.91, 0.05)), (1.5, (0.70, 0.71, 0.0)),
            (2.0, (0.88, 0.48, 0)), (ON_BACK, (0.92, 0.39, 0)), (3.2, (0.935, 0.355, 0.03)), (9, (0.935, 0.355, 0.03)),
        ),
        (
            (0, (0, -0.37, 0.93)), (0.4, (0.55, -0.32, 0.75)), (1.0, (0.45, -0.25, 0.85)), (1.5, (0.05, 0.10, 0.99)),
            (2.0, (-0.25, 0.65, 0.70)), (ON_BACK, (-0.38, 0.92, 0.12)), (3.2, (-0.35, 0.91, 0.22)), (9, (-0.35, 0.91, 0.22)),
        ),
    )
    middle = over_time(
        clock, (0, (0, 0.55, -0.36)), (0.5, (0.0, 0.56, -0.35)), (1.0, (0.01, 0.57, -0.33)), (1.5, (0.0, 0.57, -0.31)),
        (2.0, (-0.03, 0.56, -0.28)), (ON_BACK, (-0.055, 0.55, LIES_AT)), (9, (-0.055, 0.55, LIES_AT)),
    )
    body = posed(rig, count, middle, pelvis, chest, looks)
    limbs_on_bench(body, clock)
    rests(
        body, SEAT, ("Hips", "Spine", "Spine1", "Spine2", "LeftUpLeg", "RightUpLeg", "LeftShoulder", "RightShoulder"), sink=0.016,
    )
    if np.any(breath):
        breathe(body, breath, chest=3.4, shoulders=4.0)
    return body


def limbs_on_bench(body, clock):
    """What arms and legs do meanwhile: a hand holds him while the legs come up, and then it
    lies down on his belly."""
    ankles = dict(
        Left=over_time(
            clock, (0, (0.17, 0.076, 0.02)), (0.65, (0.17, 0.076, 0.02)), (0.85, (0.11, 0.12, 0.07)), (1.10, (-0.10, 0.26, 0.20)),
            (1.55, (-0.50, 0.52, 0.16)), (2.0, (-0.78, 0.63, -0.03)), (2.45, (-0.885, 0.545, -0.17)), (2.85, (-0.88, 0.55, -0.17)),
            (3.2, (-0.850, 0.72, -0.21)), (3.55, (-0.848, 0.660, -0.310)), (9, (-0.848, 0.660, -0.310)),
        ),
        Right=over_time(
            clock, (0, (-0.17, 0.076, -0.02)), (0.50, (-0.17, 0.076, -0.02)), (0.70, (-0.24, 0.13, 0.05)), (1.0, (-0.45, 0.36, 0.12)),
            (1.45, (-0.74, 0.62, -0.04)), (1.95, (-0.87, 0.56, -0.24)), (2.35, (-0.890, 0.545, -0.305)), (9, (-0.890, 0.545, -0.305)),
        ),
    )
    flat = dict(Left=facing(9), Right=facing(-11))
    up = dict(Left=lying((0.90, 0.40, 0.05), (-0.42, 0.90, -0.02)), Right=lying((0.90, 0.38, -0.12), (-0.38, 0.86, -0.34)))
    share = over_time(clock, (0, 0.0), (0.6, 0.0), (1.2, 0.45), (2.0, 0.95), (2.4, 1.0), (9, 1.0))
    for side, left in SIDES:
        knee = over_time(
            clock, (0, (0.25 * left, 0.2, 1)), (0.6, (0.25 * left, 0.2, 1)), (1.2, (-0.25, 0.75, 0.75)), (1.8, (0.0, 1, 0.3)),
            (2.4, (0, 1, 0.12 * left)), (9, (0, 1, 0.12 * left)),
        )
        turn = mixed(np.broadcast_to(flat[side], (body.count, 4)), np.broadcast_to(up[side], (body.count, 4)), share)
        body.step(side, ankles[side], turn, knee=knee)
        body.toes(side, 0.0)
    return body


def lain(rig, clock, head=None, breath=0.0):
    body = on_bench(rig, clock, head, breath)
    limbs_on_bench(body, clock)
    # The left hand holds him up, next to the bag, and then goes over his belly.
    belly = body.at("Spine", (0.02, -0.02, 0.166))
    path = over_time(
        clock, (0, (0.33, 0.62, -0.10)), (0.40, (0.375, 0.452, -0.18)), (1.55, (0.375, 0.452, -0.18)), (2.0, (0.30, 0.52, 0.04)),
        (2.5, (0.17, 0.72, 0.00)), (3.05, (0.11, 0.75, -0.18)), (9, (0.11, 0.75, -0.18)),
    )
    lies = over_time(clock, (0, 0.0), (2.3, 0.0), (3.1, 1.0), (9, 1.0))[:, None]
    points = over_time(
        clock, (0, (0.5, -0.3, 0.8)), (0.4, (0.75, 0.0, 0.66)), (1.7, (0.75, 0.0, 0.66)), (2.3, (-0.2, 0.2, 0.3)),
        (3.0, (-0.45, 0.27, -0.85)), (9, (-0.45, 0.27, -0.85)),
    )
    palm = over_time(
        clock, (0, (-0.1, -0.9, 0)), (0.4, (0, -1, 0)), (1.7, (0, -1, 0)), (2.3, (-0.5, -0.8, -0.2)),
        (3.0, (-0.10, -0.98, -0.10)), (9, (-0.10, -0.98, -0.10)),
    )
    elbow = over_time(
        clock, (0, (0.6, -0.5, -0.4)), (0.6, (0.7, 0.2, -0.6)), (1.6, (0.8, -0.2, 0.3)), (2.2, (-0.1, -0.5, 0.8)),
        (3.0, (-0.25, -0.75, 0.60)), (9, (-0.25, -0.75, 0.60)),
    )
    body.touch("Left", path * (1 - lies) + belly * lies, points, palm, elbow=elbow, along=0.075, out=0.030)
    # The right one stays on the edge of the seat until he is down, and lies beside him then.
    path = over_time(
        clock, (0, (-0.24, 0.62, -0.02)), (0.45, (-0.25, 0.452, -0.11)), (1.0, (-0.23, 0.455, -0.11)),
        (1.6, (-0.20, 0.60, -0.10)), (2.2, (-0.12, 0.64, -0.34)), (2.8, (-0.095, 0.466, -0.405)), (9, (-0.095, 0.466, -0.405)),
    )
    points = over_time(
        clock, (0, (0, -0.5, 0.85)), (0.45, (0.05, -0.15, 1)), (1.0, (-0.1, -0.15, 1)), (1.6, (-0.8, 0.1, 0.5)),
        (2.4, (-0.98, -0.1, 0.05)), (9, (-0.97, -0.05, 0.10)),
    )
    palm = over_time(
        clock, (0, (0.2, -0.9, -0.2)), (0.45, (0, -1, -0.1)), (1.0, (0, -1, -0.1)), (1.6, (0.2, -0.95, 0.1)),
        (2.4, (0, -0.80, 0.60)), (9, (0.05, -0.97, 0.20)),
    )
    elbow = over_time(
        clock, (0, (-0.7, -0.3, -0.5)), (1.0, (-0.6, 0.2, -0.8)), (1.6, (-0.3, 0.3, -0.9)), (2.4, (0, -0.75, -0.40)),
        (9, (0, -0.75, -0.40)),
    )
    body.touch("Right", path, points, palm, elbow=elbow, along=0.075, out=0.020)
    hands(body, "loose")
    hands(body, "flat", "Left")
    # He begins as he sits, with his elbows on his thighs.
    seat = like(body, sit(rig).body)
    return body.mix(seat, 1 - over_time(clock, (0, 0.0), (0.55, 1.0), (9, 1.0)))


@act
def sleep(rig):
    """He lies on the bench on his back and breathes slowly, one hand on his belly."""
    count = round(9.6 * RATE) + 1
    clock = np.full(count, SETTLED)
    return Act(lain(rig, clock, breath=breathing(count, 4.8)), circle=True)


@act
def lie_down(rig):
    """He sits down on the bench, looks at his bag, and lies down on his back with a sigh."""
    sits = sit_down(rig).body
    count = round(4.5 * RATE) + 1
    clock = flowing(
        count, (0, 0), (0.30, 0), (0.85, 0.50), (1.40, 1.12), (1.90, 1.72), (2.40, 2.28), (2.80, 2.62), (3.35, 3.08),
        (4.2, SETTLED), (9, SETTLED),
    )
    early = np.append(clock[round(0.12 * RATE) :], [SETTLED] * round(0.12 * RATE))
    # Everything comes out of him once he lies.
    sigh = flowing(count, (0, 0), (2.3, 0), (3.0, 1.15), (3.25, 1.15), (4.35, 0), (9, 0))
    body = joined(sits, lain(rig, clock, early, sigh), over=0.2)
    body.down = np.zeros((body.count, 2), bool)
    since = sits.count - round(0.2 * RATE)
    body.down[: since + round(0.7 * RATE)] = True
    lies = since / RATE + float(np.interp(ON_BACK, clock, np.arange(count))) / RATE
    return Act(body, marks=[("sits", 1.05), ("lies", round(lies, 2))])


def wiping(body, share, down):
    """A hand goes over the face, from the brow to the chin as `down` says."""
    seen = lambda it: rot(body["Head"], np.asarray(it, float))
    spot = body.at("Head") + rot(body["Head"], np.array([-0.012, 0.060, 0.128]) - down[:, None] * np.array([0, 0.105, -0.004]))
    body.touch(
        "Right", spot, seen((0.50, 0.80, 0.02)), seen((0.05, 0.05, -1)), share, elbow=(-0.55, -0.9, 0.15), along=0.095, out=0.022,
    )
    hands(body, "flat", "Right", 0.8 * share)


@act
def wake(rig):
    """He lifts his head, pushes himself up and swings his legs down. For a moment he sits
    there and wipes his face, and then he gets on his feet."""
    count = round(3.3 * RATE) + 1
    clock = flowing(
        count, (0, SETTLED), (0.55, SETTLED), (1.0, 3.0), (1.40, 2.45), (1.85, 1.72), (2.25, 1.05), (2.65, 0.45), (3.1, 0),
        (9, 0),
    )
    early = np.append(clock[round(0.28 * RATE) :], [0] * round(0.28 * RATE))
    up = lain(rig, clock, early, flowing(count, (0, 0), (0.5, 0.9), (1.1, 0.3), (1.6, 0), (9, 0)))
    pause = Body(rig, round(1.7 * RATE) + 1)
    seat = sit(rig).body
    pause.turns[:], pause.hips[:] = seat.turns[: pause.count], seat.hips[: pause.count]
    # He bows his head into the hand.
    share = ramp(pause.count, (0, 0), (0.05, 0), (0.50, 1), (1.05, 1), (1.55, 0), (9, 0))
    pause.nod(16 * share)
    wiping(pause, share, ramp(pause.count, (0, 0), (0.50, 0), (1.10, 1), (9, 1)))
    rises = stand_up(rig).body
    body = joined(up, pause, rises, over=0.2)
    since = up.count + pause.count - 2 * round(0.2 * RATE)
    body.down = np.zeros((body.count, 2), bool)
    body.down[round(2.7 * RATE) :] = True
    return Act(body, marks=[("sits", 2.75), ("off", round(since / RATE + 0.9, 2))])


@act
def floored(rig):
    """He has been struck down from behind and lies on his face, as he fell. He breathes, and once
    his left hand closes around the earth below it."""
    fallen = crowd_acts.struck_down(rig)
    body = Body(rig, 9 * RATE + 1)
    count = body.count
    body.turns[:], body.hips[:] = fallen.turns[-1], fallen.hips[-1]
    # What he lies on is below his chest, so his back comes up, and his shoulders with it.
    full = breathing(count, 3.0)
    arms = [(side, body.at(side + "Hand").copy(), body[side + "Hand"].copy()) for side, _ in SIDES]
    head = body["Head"].copy()
    side_ = rot(body["Spine2"], X)
    body.carry("Spine1", about(side_, np.radians(-1.5 * full)))
    body.carry("Spine2", about(side_, np.radians(0.7 * full)))
    body.put("Head", head)
    for side, place, turn in arms:
        body.reach(side, place)
        body.put(side + "Hand", turn)
    hands(body, "rests")
    closes = ramp(count, (0, 0), (5.0, 0), (6.1, 1), (7.6, 1), (8.6, 0), (99, 0))
    hands(body, "grasp", "Left", closes)
    body.down = np.zeros((count, 2), bool)
    return Act(body, circle=True, marks=[("closes", 5.0)])
