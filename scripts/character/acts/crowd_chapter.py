"""What the people of the first chapter do: Ibu Komang in her yard, and Pak Gede behind the
window of the harbour. Their hands meet a board, a book or each other, so each act is made for
the body of whoever does it."""

from dataclasses import replace

import numpy as np

import rigs
from act import Act, Held, attached, gripped, held, lying
from body import RATE
from craft import at_times, flowing, homed, planted, ramp
from crowd_acts import act
from hands import hands
from jotting import tip
from puppet import along, laid
from rafael_acts import LIES, NIB, WRITES
from rigs import SIDES, X, Y, Z, Someone, about, back, chain, frame, mul, rot, unit
from sipping import sipping
from sources import carried, clip
from stock import heading, on_one_leg
from turns import between, mixed, of_axes, soft

# As in `CAST` of crates/assets/src/crowd/mix.rs.
KOMANG = Someone("female", size=0.90, build=0.90, lift=0.016)
GEDE = Someone("male", size=0.965, build=-0.45, lift=0.024)


def begins(body, seconds):
    """The first so many seconds of somebody who stands."""
    it = body.cut(0, seconds)
    it.down = np.ones((it.count, 2), bool)
    return it


@act
def crossed(_):
    """She stands with her arms crossed below her chest: the left hand lies on the right forearm,
    close to the elbow, and the right one is between her left arm and her body."""
    rig = rigs.crowd(KOMANG)
    body, full = on_one_leg(rig, 8.0)
    chest = body["Spine2"]
    middle = body.at("Spine2")
    at = lambda *it: middle + rot(chest, np.array(it, float) + np.stack([0 * full, 0.004 * full, 0.003 * full], 1))
    seen = lambda *it: rot(chest, np.array(it, float))
    # Her arms are short, and there is much to go around: the shoulders come along.
    for side, left in SIDES:
        body.carry(side + "Shoulder", about(seen(0, 1, 0), np.full(body.count, np.radians(-13.0 * left))))
    # Seen from the middle of her chest, which is 1.20 high. The left arm lies on the right one.
    folds = dict(
        Right=((0.012, -0.160, 0.238), (-0.190, -0.130, 0.160), (0.95, -0.02, -0.30), (-0.28, 0.25, -0.92)),
        Left=((-0.014, -0.104, 0.252), (0.190, -0.112, 0.160), (-0.94, -0.16, -0.30), (-0.22, -0.55, -0.80)),
    )
    for side, (wrist, elbow, points, palm) in folds.items():
        wrist = at(*wrist)
        body.reach(side, wrist, elbow=unit(at(*elbow) - (body.at(side + "Arm") + wrist) / 2))
        body.hand(side, points=seen(*points), palm=seen(*palm))
        body.roll(side)
    hands(body, "rests")
    turn = flowing(body.count, (0, 0), (2.4, -2.0), (5.2, 2.5), (8.0, 0))
    head = chain(about(Y, np.radians(turn)), about(X, np.array(np.radians(11.0))), about(Z, np.array(np.radians(3.0))))
    body.put("Neck", mixed(chest, head, 0.5), 0.9)
    body.put("Head", head, 0.92)
    return Act(body, circle=True)


@act
def fingers(_):
    """She counts on the fingers of her left hand, which comes out of her crossed arms for it: the
    elbow stays on the other hand. Then it goes back there."""
    rig = rigs.crowd(KOMANG)
    calm = crossed(rig).body
    body = begins(calm, 4.5)
    count = body.count
    chest = body["Spine2"].copy()
    seen = lambda *it: rot(chest, np.array(it, float))
    # When each finger is up. The hand falls a little with every one of them, and swings back.
    beats = (0.42, 1.70, 3.00)
    falls = sum(ramp(count, (-9, 0), (at - 0.24, -0.35), (at - 0.02, 1.0), (at + 0.16, 0.55), (at + 0.50, 0), (99, 0)) for at in beats)
    falls = falls + 0.35 * sum(ramp(count, (-9, 1), (at - 0.24, 1), (at - 0.02, 0), (99, 0)) for at in beats[:1])
    up = ramp(count, (0, 0), (0.06, 0), (0.44, 1), (3.62, 1), (4.28, 0), (99, 0))
    gives = ramp(count, (0, 0), (3.30, 0), (3.52, 1), (3.72, 1), (4.10, 0), (99, 0))
    # The body goes along: a little to the side of that hand, and a nod for each.
    body.carry("Spine2", chain(about(Y, np.radians(2.5 * up)), about(X, np.radians(1.0 * falls))))
    elbow = calm.at("LeftForeArm")[:count]
    turned = mul(about(rot(chest, X), np.radians(9.0 * falls - 6.0 * gives)), about(rot(chest, Y), np.radians(-7.0 * gives)))
    lower = rot(turned, seen(-0.22, 0.90, 0.40))
    wrist = body.at("LeftForeArm") * 0 + elbow + unit(lower) * rig.fore
    # On its way it goes out around the other forearm.
    out = 4 * up * (1 - up)
    rest = calm.at("LeftHand")[:count]
    path = rest + (wrist - rest) * up[:, None] + rot(chest, np.stack([0.010 * out, 0 * out, 0.045 * out], 1))
    body.reach("Left", path, elbow=unit(elbow - (body.at("LeftArm") + path) / 2))
    points, palm = rot(turned, seen(-0.10, 0.98, 0.16)), rot(turned, seen(-0.62, -0.02, -0.78))
    body.hand("Left", points=points, palm=palm, share=up)
    body.roll("Left")
    # The hand closes on its way up. Then each finger comes up quickly, a moment before the hand
    # has fallen.
    hands(body, "hook", "Left", ramp(count, (0, 0), (0.05, 0), (0.24, 1), (99, 1)))
    for shape, at in zip(("one", "two", "three"), beats):
        hands(body, shape, "Left", ramp(count, (0, 0), (at - 0.18, 0), (at - 0.03, 1), (99, 1)))
    hands(body, "open", "Left", ramp(count, (0, 0), (3.36, 0), (3.56, 1), (99, 1)))
    hands(body, "rests", "Left", ramp(count, (0, 0), (3.80, 0), (4.20, 1), (99, 1)))
    body.nod(3.0 * np.maximum(falls, 0) - 3.0 * gives)
    body.carry("Head", about(Z, np.radians(-3.0 * gives)))
    return Act(body, marks=[(name, at) for name, at in zip(("one", "two", "three"), beats)])


# How the book lies in her arm: where the middle of its back is, seen from the middle of her chest,
# and how far it leans towards her and is turned to the left, in degrees.
BOOK, LEANS, ASKEW = np.array([-0.012, -0.085, 0.335]), 14.0, 4.0

# How much further than his the hand that writes lies down, in degrees.
LOWER = 5.0


def with_a_book(rig, seconds, name):
    """She stands with a school notebook that lies open on her left forearm and hand. Gives the
    body, the book, and where a place on the book is in the world."""
    body, full = on_one_leg(rig, seconds)
    chest = body["Spine2"]
    front = heading(body)
    middle = body.at("Spine2") + rot(front, BOOK + np.stack([0 * full, 0.003 * full, 0.002 * full], 1))
    # One reads it from +z of its own frame, so it is turned around, and it leans.
    turn = mul(front, mul(about(Y, np.array(np.pi + np.radians(ASKEW))), about(X, np.array(np.radians(LEANS)))))
    on = lambda *it: middle + rot(turn, np.array(it, float))
    seen = lambda *it: rot(turn, np.array(it, float))
    # The tips of her fingers and her thumb carry it below the fold, and her forearm below the
    # left page. In between the palm is hollow.
    body.touch(
        "Left", on(0.012, -0.001, 0.004), seen(0.904, -0.070, -0.422), seen(0.063, 0.998, -0.030),
        elbow=rot(chest, np.array([0.45, -0.90, -0.10])), along=0.066, out=0.055,
    )
    body.roll("Left")
    hands(body, "flat", "Left")
    book = attached(rig, name, "LeftHand", body, 0, turn[0], middle[0], (0.300, 0.006, 0.204))
    return body, book


def writes(body, path, turn):
    """The right hand holds a pen whose tip goes along `path`, on something that is turned so.
    The wrist goes along the line, and the fingers and its own bending do the rest."""
    rig, count = body.rig, body.count
    small = rig.knuckle / rigs.rafael().knuckle
    around = lambda it: np.concatenate([it[-91:-1], it, it[1:91]])
    slow = soft(around(path), 0.22 * RATE)[90:-90]
    # From him who stands before a paper to whoever reads it: its left is -x, and ahead -z. Her
    # hand is broader than his, so it lies down a little further until it touches the paper.
    lower = about(np.array([0.6, 0.0, -0.8]), np.array(np.radians(LOWER)))
    lies = [rot(turn, rot(lower, it * [-1, 1, -1])) for it in LIES]
    whole = mul(frame(*lies), back(rig.hands["Right"]))
    along, out = rig.points["Right"], rig.palm["Right"]
    thumb = -np.cross(out, along)
    seen = lambda it: it[0] * along + it[1] * thumb + it[2] * out
    nib = seen(NIB) * small
    arm = rot(whole, nib)
    whole = mul(between(arm, unit(arm + path - slow)), whole)
    body.reach("Right", path - rot(whole, nib), elbow=rot(body["Spine2"], np.array([-0.60, -0.78, -0.15])))
    body.put("RightHand", whole)
    body.roll("Right")
    hands(body, "pen", "Right")
    way = seen(WRITES)
    return Held("pen", "RightHand", between(Y, -way), rig.at("RightHand") + nib - way * 0.070, (0.009, 0.140, 0.009))


def looking(body, at, up, person):
    """Her head goes with the pen, and up to somebody as far as `up` says."""
    eyes = body.at("Head", np.array([0, 0.09, 0.09]))
    pen = unit(soft(np.concatenate([at[-91:-1], at, at[1:91]]), 0.35 * RATE)[90:-90] - eyes)
    chest = body["Spine2"]
    # Most of the way down is done by the eyes.
    down = unit(pen * [1, 0.62, 1])
    ahead = np.broadcast_to(unit(np.asarray(person, float)), down.shape)
    body.face(unit(down + (ahead - down) * up[:, None]), 0.92)
    body.put("Neck", mixed(chest, body["Head"], 0.45), 0.7)


@act
def jots(_):
    """She writes "Rafael Saja" into her notebook, stroke by stroke as it appears there, and then
    she looks up at him."""
    rig = rigs.crowd(KOMANG)
    seconds, begins, ends = 9.0, 1.2, 5.4
    body, book = with_a_book(rig, seconds, "notebook")
    count = body.count
    at = np.arange(count) / RATE
    turn, middle = book.now(body, slice(None))
    first, last = tip(np.array([0.0, 1.0]))
    hovers = first + [0.012, 0.030, 0.004]
    # Before and after she writes, in the frame of the book.
    before = flowing(count, (0, hovers), (0.55, hovers), (begins - 0.12, first + [0, 0.010, 0]), (begins, first), (99, first))
    after = flowing(
        count, (0, last), (ends, last), (ends + 0.22, last + [0.006, 0.016, 0.0]), (ends + 0.9, hovers + [0.02, 0.006, 0.006]),
        (seconds - 1.0, hovers + [0.02, 0.006, 0.006]), (seconds, hovers), (99, hovers),
    )
    on_paper = np.where(
        (at < begins)[:, None], before, np.where((at > ends)[:, None], after, tip((at - begins) / (ends - begins))),
    )
    path = middle + rot(turn, on_paper)
    pen = writes(body, path, turn)
    looking(body, path, ramp(count, (0, 0), (ends + 0.35, 0), (ends + 0.95, 1), (seconds - 1.3, 1), (seconds - 0.6, 0), (99, 0)), (0.0, -0.17, 1.0))
    return Act(body, circle=True, marks=[("writes", begins), ("written", ends)], holds=[book, pen])


@act
def book(_):
    """The same before she writes: the pen is ready above the page, and she looks at him."""
    rig = rigs.crowd(KOMANG)
    body, book = with_a_book(rig, 8.0, "notebook.blank")
    count = body.count
    turn, middle = book.now(body, slice(None))
    sway = np.sin(2 * np.pi * np.arange(count) / (count - 1))[:, None]
    path = middle + rot(turn, tip(np.array([0.0])) + [0.030, 0.036, 0.010] + sway * [0.002, 0.001, 0.001])
    pen = writes(body, path, turn)
    looking(body, path, np.ones(count), (0.0, -0.17, 1.0))
    return Act(body, circle=True, holds=[book, pen])


@act
def tosses(_):
    """She throws him the key: from below, a small swing out of the shoulder and the elbow, and
    the hand opens in front of her."""
    rig = rigs.crowd(KOMANG)
    throws, seconds = 0.72, 1.7
    body = begins(on_one_leg(rig, 8.0)[0], seconds)
    count = body.count
    wind = ramp(count, (0, 0), (0.44, 1), (throws + 0.04, -1), (1.05, -0.9), (seconds, 0), (99, 0))
    leans = ramp(count, (0, 0), (0.44, 0.7), (throws, 1), (1.05, 0.8), (seconds, 0), (99, 0))
    body.carry("Spine", about(X, np.radians(3.5 * leans)))
    body.carry("Spine1", about(Y, np.radians(-6.0 * wind)))
    body.hips = body.hips + np.stack([0 * wind, -0.004 * leans, -0.010 * wind], 1)
    planted(body, body.down, stature=False)
    # Her arms hang beside her, not in her clothes.
    for side, left in SIDES:
        body.carry(side + "Arm", about(Z, np.full(count, np.radians(5.0 * left))))
    wrist, points, palm = along(
        body, "Right", count, (0,), (0.08,), (0.47, (-0.262, 0.874, -0.055), (0.0, -0.94, -0.33), (0.80, 0.10, 0.45)),
        (0.63, (-0.246, 0.842, 0.090), (0.02, -0.97, 0.22), (0.55, 0.20, 0.80)),
        (throws, (-0.212, 0.888, 0.272), (0.05, -0.62, 0.78), (0.36, 0.72, 0.58)),
        (0.83, (-0.184, 1.018, 0.378), (0.08, 0.10, 0.99), (0.30, 0.94, -0.10)),
        (0.98, (-0.174, 1.120, 0.392), (0.10, 0.45, 0.89), (0.30, 0.82, -0.45)),
        (1.14, (-0.180, 1.095, 0.378), (0.10, 0.30, 0.95), (0.42, 0.85, -0.25)), (seconds - 0.04,), (99,),
    )
    body.reach("Right", wrist, elbow=(-0.40, -0.60, -0.70))
    body.hand("Right", points=points, palm=palm)
    body.roll("Right")
    hands(body, "loose")
    hands(body, "hook", "Right", ramp(count, (0, 1), (throws - 0.04, 1), (throws + 0.06, 0), (99, 0)))
    hands(body, "open", "Right", ramp(count, (0, 0), (throws - 0.04, 0), (throws + 0.06, 1), (1.1, 1), (seconds, 0), (99, 0)))
    body.face((0.0, -0.20, 1.0), 0.9)
    body.nod(-2.5 * ramp(count, (0, 0), (0.44, -0.6), (throws, 1), (1.1, 0), (99, 0)))
    # Her fingers are around its ring, and the rest looks out below the little one.
    key = replace(held(rig, "key", "Right", (0.03, 0.07, 0.01), along=0.056, out=0.030, aside=0.004, turned=np.pi / 2), seconds=(0.0, throws))
    return Act(body, marks=[("throws", throws)], holds=[key])


# The board of the window at the harbour: how high it is above his floor, and how far from him
# its edge.
BOARD, NEAR = 1.036, 0.36


def bent_down(rig, seconds):
    """The back of somebody who picks something up from the ground, at such seconds of the clip:
    pelvis, chest and head since he stood upright, and how far his hips have moved."""
    first, upright = 20.2, 23.5
    whole = homed(planted(carried(clip("rafael-stands"), rig, first, 24.6)))
    body, up = at_times(whole, (np.asarray(seconds, float) - first) * RATE), round((upright - first) * RATE)
    return (*(mul(body[name], back(whole[name][up])) for name in ("Hips", "Spine2", "Head")), body.hips - whole.hips[up])


# How a folded shirt lies on his open right hand, see `gripped`: on the heel of it, the thumb and
# the tip of the little finger. The hand comes from his right, below the middle of it.
SHIRT = dict(up=(-0.294, -0.056, 0.954), face=(0.570, 0.820, 0.220), at=(0.125, -0.005, 0.072), size=(0.244, 0.042, 0.310))


@act
def ducks(_):
    """He looks for something on the floor beside him: a hand on the board, he turns to his right
    and bends down until hardly more than his cap can be seen, and comes up with a folded shirt."""
    rig = rigs.crowd(GEDE)
    seconds, found, touches, puts = 5.0, 2.30, 3.95, 4.20
    body, _ = on_one_leg(rig, seconds)
    count = body.count
    feet = [(side, body.at(side + "Foot").copy(), body[side + "Foot"].copy()) for side, _ in SIDES]
    calm = body.copy()
    # Down as he comes up in the clip, only backwards; and he takes his time.
    clock = flowing(
        count, (0, 23.45), (0.12, 23.40), (0.75, 22.62), (1.45, 22.05), (1.90, 21.97), (found, 22.02), (2.75, 22.32), (3.30, 22.75),
        (3.85, 23.35), (4.2, 23.5), (99, 23.5),
    )
    pelvis, chest, head, off = bent_down(rig, clock)
    aside = flowing(count, (0, 0), (0.10, 0), (0.95, 0.85), (1.45, 1.0), (found, 1.0), (3.45, 0.30), (3.95, 0), (99, 0))
    turned = lambda degrees: about(Y, np.radians(-degrees * aside))
    body.trunk(pelvis=chain(turned(28), pelvis, calm["Hips"]), chest=chain(turned(48), chest, calm["Spine2"]))
    # Over the board he leans forward a little, to lay it down and with both hands on the edge.
    over = ramp(count, (0, 0), (3.20, 0), (touches, 1), (99, 1))
    body.carry("Spine", about(X, np.radians(4.0 * over)))
    body.carry("Spine1", about(X, np.radians(5.0 * over)))
    body.hips = calm.hips + rot(turned(40), off * [1, 1, 0.9])
    for side, place, turn in feet:
        body.step(side, place, turn)
    # He looks into the box, then at what he has found, and then at whoever wants it.
    looks = flowing(count, (0, 0), (1.2, 0), (1.55, 7), (1.95, -8), (found, 3), (3.0, 0), (99, 0))
    nods = ramp(count, (0, 0), (3.10, 0), (3.60, 22), (puts, 22), (puts + 0.45, 0), (99, 0))
    head = chain(about(Y, np.radians(-52 * aside + looks)), about(X, np.radians(nods)), head)
    body.put("Neck", mixed(body["Spine2"], head, 0.5))
    body.put("Head", head)

    # The left hand is on the board all the time.
    leans = (0.170, BOARD + 0.084, 0.375), (-0.10, -0.12, 0.98), (-0.05, -0.98, -0.10)
    wrist, points, palm = along(
        calm, "Left", count, (0,), (0.24, (0.276, 1.010, 0.120), (-0.05, -0.62, 0.70), (-0.80, -0.50, -0.20)),
        (0.42, (0.225, BOARD + 0.120, 0.235), (-0.10, -0.08, 0.98), (-0.30, -0.93, -0.10)),
        (0.62, *leans), (99, *leans),
    )
    body.reach("Left", wrist, elbow=(0.85, -0.45, -0.35))
    body.hand("Left", points=points, palm=palm)
    # The right one goes down into the box and feels around in there.
    box = np.array([-0.40, 0.40, 0.22])
    shirt = gripped(rig, "shirt", "Right", **SHIRT)
    # It touches the board with its far corner first. Then the hand comes out from below it.
    spot, corner, slope = np.array([-0.110, BOARD, 0.555]), unit(np.array([0.82, 0.0, 0.57])), np.radians(19)
    tilted = lambda angle: about(np.cross(Y, corner), np.array(float(angle)))
    lies = lambda angle: spot + [0, 0.188 * np.sin(angle), 0]
    carries = lambda place, yaw=0.0, angle=0.0: shirt.hand(
        rig, place, rot(tilted(angle), Y), rot(tilted(angle), np.array([np.sin(np.radians(yaw)), 0.0, np.cos(np.radians(yaw))])),
    )
    flat, under = lies(slope), carries(lies(slope), 0.0, slope)
    rests_ = (-0.295, BOARD + 0.080, 0.365), (0.10, -0.12, 0.98), (0.05, -0.98, -0.10)
    wrist, points, palm = along(
        calm, "Right", count, (0,), (0.25,), (0.95, (-0.36, 0.64, 0.14), (0.10, -0.90, 0.42), (0.90, 0.10, -0.20)),
        (1.45, box, (0.05, -0.92, 0.35), (0.90, 0.10, -0.20)), (1.70, box + [-0.05, -0.03, 0.05], (-0.10, -0.85, 0.50), (0.90, 0.10, -0.10)),
        (1.98, box + [0.03, 0.01, 0.03], (0.10, -0.80, 0.55), (0.80, 0.40, -0.10)), (found, *carries(box + [0.10, -0.02, 0.12], -40)),
        (3.10, *carries((-0.260, 0.980, 0.240), -25)), (3.60, *carries((-0.180, 1.185, 0.400), -5)), (touches, *under),
        (puts, under[0] - corner * 0.215 + [-0.02, 0.022, 0], under[1], under[2]),
        (puts + 0.22, (-0.335, BOARD + 0.122, 0.325), (0.25, 0.04, 0.95), (0.75, -0.60, 0.05)), (puts + 0.50, *rests_), (99, *rests_),
    )
    body.reach("Right", wrist, elbow=(-0.80, -0.40, -0.45))
    body.hand("Right", points=points, palm=palm)
    body.roll("Right")
    hands(body, "loose")
    hands(body, "flat", "Left", ramp(count, (0, 0), (0.25, 0), (0.60, 0.9), (99, 0.9)))
    hands(body, "flat", "Right", ramp(count, (0, 0), (1.75, 0), (found - 0.02, 1), (99, 1)))
    # His fingers reach lower than those of the body which all of them share, see `laid`.
    laid(body, "Left", BOARD + 0.013, ramp(count, (0, 0), (0.46, 0), (0.60, 1), (99, 1)))
    laid(body, "Right", BOARD + 0.006, ramp(count, (0, 0), (puts + 0.38, 0), (puts + 0.52, 1), (99, 1)))
    holds = [replace(shirt, seconds=(found, touches))]
    # It sinks as the hand makes room, a little with every moment.
    first, last = round(touches * RATE) + 1, round(puts * RATE)
    for moment in range(first, last + 1):
        angle = slope * (0.5 + 0.5 * np.cos(np.pi * (moment - first + 1) / (last - first + 1)))
        until = 1e6 if moment == last else moment / RATE
        holds.append(lying(rig, "shirt", body, lies(angle), SHIRT["size"], moment / RATE, until, turn=tilted(angle)))
    return Act(body, marks=[("up", found), ("puts", puts)], holds=holds)


# How he holds a ticket by its end, see `gripped`: the thumb lies on what is printed there, and
# the index is below it.
TICKET = dict(up=(0.936, 0.202, -0.287), face=(-0.314, 0.847, -0.428), at=(0.122, 0.065, 0.125), size=(0.150, 0.062, 0.002))
# Where the pad lies on the board, turned towards him: its middle, how high it is, and where the
# tickets are torn off. The stub is on his left.
PAD, THICK, TORN = np.array([0.060, BOARD, 0.500]), 0.0129, 0.0757


@act
def tears(_):
    """The left hand holds the stub of the pad down, the right one lifts the end of the topmost
    ticket, tears it off and pushes it across the board."""
    rig = rigs.crowd(GEDE)
    seconds, torn, lands, gone = 3.8, 1.12, 1.80, 2.50
    body, full = on_one_leg(rig, seconds)
    count = body.count
    calm = body.copy()
    leans = ramp(count, (0, 0), (0.60, 9), (lands - 0.2, 10), (gone - 0.05, 29), (gone + 0.12, 29), (gone + 0.75, 9), (99, 9))
    for name, share in (("Spine", 0.3), ("Spine1", 0.4), ("Spine2", 0.3)):
        body.carry(name, about(X, np.radians(leans * share)))
    push = ramp(count, (0, 0), (lands, 0), (gone, 1), (gone + 0.1, 1), (gone + 0.7, 0), (99, 0))
    body.carry("Spine1", about(Y, np.radians(17.0 * push)))
    body.hips = body.hips + np.stack([0 * leans, -0.0004 * leans, -0.0012 * leans], 1)
    planted(body, body.down, stature=False)

    # The end that he holds is higher than the other one, which hangs on the stub until it is
    # torn, and then lies on the board.
    ticket = gripped(rig, "ticket", "Right", **TICKET)
    skew = 5.0

    def slip(place, slope, yaw=skew):
        """Its middle is there, its end on his right is up by `slope`, and it is turned to the left
        by `yaw`, all in degrees."""
        turn = about(Y, np.array(np.radians(yaw)))
        far = rot(turn, np.array([np.cos(np.radians(slope)), -np.sin(np.radians(slope)), 0.0]))
        ahead = rot(turn, Z)
        return np.asarray(place, float), ahead, np.cross(-far, ahead)

    edge = PAD + rot(about(Y, np.array(np.radians(skew))), np.array([TORN, 0.0, 0.0])) + [0, THICK, 0]
    off = lambda slope: rot(about(Y, np.array(np.radians(skew))), np.array([-np.cos(np.radians(slope)), np.sin(np.radians(slope)), 0.0]))
    hangs = lambda slope: slip(edge + TORN * off(slope), slope)
    lies = lambda place, slope, yaw: slip(np.asarray(place) + [0, TORN * np.sin(np.radians(slope)) + 0.001, 0], slope, yaw)
    goes = lambda it: ticket.hand(rig, *it)
    start, end = np.array([-0.040, BOARD, 0.560]), np.array([-0.030, BOARD, 0.750])
    lifted = hangs(24)
    near = goes(lifted)
    pulls = slip(hangs(40)[0] + [-0.075, 0.045, -0.035], 30, 12)
    rests_ = (-0.255, BOARD + 0.084, 0.365), (0.10, -0.12, 0.98), (0.05, -0.98, -0.10)
    wrist, points, palm = along(
        calm, "Right", count, (0,), (0.10,), (0.38, (-0.285, 1.060, 0.150), (0.10, -0.45, 0.85), (0.75, -0.60, -0.10)),
        (0.62, near[0] + [-0.045, 0.030, -0.020], near[1], near[2]), (0.80, *near), (torn - 0.16, *goes(hangs(27))), (torn, *goes(hangs(40))),
        (torn + 0.13, *goes(pulls)), (lands, *goes(lies(start, 17, -8))), (lands + 0.04, *goes(lies(start, 17, -8))),
        (gone, *goes(lies(end, 14, -16))), (gone + 0.05, *goes(lies(end, 14, -16))),
        (gone + 0.22, goes(lies(end, 14, -16))[0] + [-0.050, 0.034, -0.050], (0.05, -0.16, 0.97), (0.45, -0.85, -0.10)),
        (gone + 0.55, (-0.262, BOARD + 0.125, 0.420), (0.08, -0.08, 0.98), (0.20, -0.96, -0.10)), (gone + 0.85, *rests_), (99, *rests_),
    )
    body.reach("Right", wrist, elbow=(-0.70, -0.60, -0.35))
    body.hand("Right", points=points, palm=palm)
    body.roll("Right")
    stub = edge + rot(about(Y, np.array(np.radians(skew))), np.array([0.012, 0.0, 0.0]))
    holds_it = stub + [0.075, 0.084, -0.142], (-0.36, -0.20, 0.91), (-0.10, -0.97, -0.25)
    wrist, points, palm = along(
        calm, "Left", count, (0,), (0.22, (0.276, 1.010, 0.120), (-0.05, -0.62, 0.70), (-0.80, -0.50, -0.20)),
        (0.40, (0.225, BOARD + 0.120, 0.235), (-0.20, -0.08, 0.98), (-0.30, -0.93, -0.10)), (0.62, *holds_it), (99, *holds_it),
    )
    body.reach("Left", wrist, elbow=(0.80, -0.55, -0.35))
    body.hand("Left", points=points, palm=palm)
    body.roll("Left")
    hands(body, "loose")
    hands(body, "flat", "Left", ramp(count, (0, 0), (0.25, 0), (0.60, 0.9), (99, 0.9)))
    hands(body, "pinch", "Right", ramp(count, (0, 0), (0.45, 0), (0.74, 1), (gone + 0.02, 1), (gone + 0.25, 0), (99, 0)))
    hands(body, "flat", "Right", ramp(count, (0, 0), (gone + 0.25, 0), (gone + 0.65, 0.9), (99, 0.9)))
    laid(body, "Left", BOARD + THICK + 0.013, ramp(count, (0, 0), (0.50, 0), (0.64, 1), (99, 1)))
    laid(body, "Right", BOARD + 0.008, ramp(count, (0, 0), (gone + 0.74, 0), (gone + 0.88, 1), (99, 1)))
    # His eyes stay with the ticket until it is over there, and then he looks at whoever takes it.
    eyes = body.at("Head", np.array([0, 0.09, 0.09]))
    there = flowing(count, (0, PAD), (torn + 0.1, PAD + [-0.03, 0.02, 0]), (lands, start), (gone, end), (99, end))
    up = ramp(count, (0, 0), (gone + 0.05, 0), (gone + 0.55, 1), (99, 1))
    down = unit(unit(there - eyes) * [1, 0.68, 1])
    begin = ramp(count, (0, 0), (0.45, 1), (99, 1))
    ahead = np.broadcast_to(unit(np.array([0.0, -0.02, 1.0])), down.shape)
    body.face(unit(ahead + (down - ahead) * (begin * (1 - up))[:, None]), 0.92)

    pad = lying(rig, "pad", body, PAD, (0.172, THICK, 0.062), 0.0, 1e6, turn=about(Y, np.array(np.pi + np.radians(skew))))
    # It falls flat where he lets go of it.
    turn, middle = ticket.now(body, round(gone * RATE))
    far = rot(turn, -X)
    _, ahead, up = slip(middle, 0, np.degrees(np.arctan2(-far[2], far[0])))
    lain = lying(rig, "ticket", body, middle * [1, 0, 1] + (BOARD + 0.002) * Y, TICKET["size"], gone + 1 / RATE, 1e6, turn=of_axes(np.cross(ahead, up), ahead, up))
    return Act(body, marks=[("tears", torn), ("pushes", lands)], holds=[pad, replace(ticket, seconds=(0.80, gone)), lain])


@act
def sips(_):
    """The same as Rafael's, for Pak Gede: he drinks sooner, so that they never do at once."""
    rig = rigs.crowd(GEDE)
    glass = gripped(
        rig, "glass", "Right", up=(0.461, 0.886, 0.052), face=(0.887, -0.460, -0.027), at=(0.0475, -0.0219, 0.0776), size=(0.072, 0.106, 0.072),
    )
    return sipping(rig, glass, lambda body: hands(body, "glass", "Right"), (0, 0.026, 0.127), 2.2, (-0.085, -0.080, 0.340))
