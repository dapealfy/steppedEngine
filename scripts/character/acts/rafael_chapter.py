"""What Rafael does in the first chapter: he eats at Ibu Komang's table and pays at two others."""

from dataclasses import replace

import numpy as np

from act import Act, Held, attached, gripped, lying
from body import RATE
from craft import flowing, planted, ramp
from hands import hands
from puppet import along, breathe, breathing, facing, laid, rests
from rafael_acts import NIB, SITS, WRITES, act
from rigs import X, Y, Z, about, chain, rot, unit
from sipping import sipping
from stock import for_long, seated, standing
from turns import back, mixed, of_axes

# Ibu Komang's table: how high it is, and where the edge is at which he sits. The stool has
# its middle at z = -0.30.
TABLE, EDGE, STOOL = 0.75, 0.16, 0.44
# The middle of his plate on it, and how high above the table the food lies.
PLATE = np.array([0.0, TABLE, 0.37])
# His mouth, seen from the head.
MOUTH = np.array([0.0, 0.043, 0.128])


def leaning_on(body, side, wrist, height, out):
    """Where the elbow of an arm whose wrist is there has to go to be so high. It keeps to
    the side that `out` points to."""
    rig = body.rig
    shoulder = body.at(side + "Arm")
    way = np.broadcast_to(np.asarray(wrist, float), shoulder.shape) - shoulder
    far = np.linalg.norm(way, axis=1)
    ahead = way / far[:, None]
    along = np.clip((rig.upper**2 + far**2 - rig.fore**2) / (2 * far), -rig.upper, rig.upper)
    wide = np.sqrt(rig.upper**2 - along**2)
    up = unit(Y - ahead * ahead[:, 1:2])
    aside = np.cross(ahead, up)
    need = (height - shoulder[:, 1] - ahead[:, 1] * along) / np.maximum(wide * up[:, 1], 1e-4)
    angle = np.arccos(np.clip(need, -0.999, 0.999))
    sign = np.sign((aside * np.asarray(out, float)).sum(1).mean())
    return up * np.cos(angle)[:, None] + aside * (sign * np.sin(angle))[:, None]


def at_table(rig, count, lean, head, full):
    """He sits on the stool with his feet below the table."""
    body = seated(rig, count, -0.295, lean, head, ((0.165, 0.045, 9), (-0.150, -0.035, -12)))
    rests(body, STOOL, SITS)
    breathe(body, full, chest=1.6, shoulders=2.0)
    return body


def forearm_down(body, side="Left", wrist=(0.132, EDGE + 0.025), points=(-0.96, 0.25, -0.04), palm=(-0.25, -0.96, 0.10)):
    """A forearm lies on the edge of the table, and the hand between it and the plate."""
    # Its heel and the tips of the fingers touch the table, and the knuckles are above both.
    wrist = np.array([wrist[0], TABLE + 0.030, wrist[1]])
    # Its elbow is outside of the table, to that side, about as high as the wrist.
    left = 1.0 if side == "Left" else -1.0
    body.reach(side, wrist, elbow=leaning_on(body, side, wrist, TABLE + 0.030, (left, 0, 0)))
    body.hand(side, points=points, palm=palm)
    body.roll(side)
    hands(body, "loose", side)
    hands(body, "flat", side, 0.72)
    laid(body, side, TABLE)
    return body


def spoon_of(rig, name="spoon"):
    """A spoon as he holds it: it leans against the root of the index like a pen, and its
    hollow looks to where the thumb is."""
    along, out = rig.points["Right"], rig.palm["Right"]
    thumb = -np.cross(out, along)
    seen = lambda it: it[0] * along + it[1] * thumb + it[2] * out
    up, face = -seen(WRITES), seen((0.0, 1.0, 0.0))
    face = unit(face - up * (face @ up))
    place = rig.at("RightHand") + seen(NIB) - 0.005 * up - 0.004 * face
    return Held(name, "RightHand", of_axes(np.cross(up, face), up, face), place, (0.042, 0.190, 0.012))


# From the middle of a spoon to that of its bowl.
BOWL = 0.065


def brought(body, spoon, bowl, handle, hollow, elbow):
    """Moves the right hand so that the bowl of the spoon is there, its handle points that way,
    and its hollow looks up as far as `hollow` says."""
    handle = unit(handle)
    spoon.bring(body, bowl + handle * BOWL, handle, hollow, elbow=elbow)
    hands(body, "pen", "Right")


@act
def eat(rig):
    """Three spoonfuls, quickly, for he has not eaten for two days: he scoops, comes a little
    towards the spoon, and chews while it goes for the next one."""
    # When the spoon goes into the rice each time, and how long he takes until the next one.
    turns = ((0.0, 2.7), (2.7, 3.1), (5.8, 2.6))
    seconds = sum(it[1] for it in turns)
    count = round(seconds * RATE) + 1
    at = np.arange(count) / RATE
    full = breathing(count, seconds / 3)
    # Everything goes round, so what comes after the end is its beginning.
    around = lambda corners: flowing(
        count, *[(second + shift * seconds, value) for shift in (-1, 0, 1) for second, value in corners]
    )
    timed = lambda *corners: around([(start + part * long, value) for start, long in turns for part, value in corners])
    comes = timed((0.0, 0.0), (0.20, 0.15), (0.40, 1.0), (0.50, 1.0), (0.68, 0.10))
    chews = timed((0.0, 0.0), (0.46, 0.0), (0.56, 1.0), (0.90, 1.0))
    nods = 0.7 * chews * np.sin(2 * np.pi * 1.55 * at)
    body = at_table(rig, count, 25 + 5.0 * comes - 0.5 * full, facing(-1.5 * comes, 33 - 9 * comes + nods), full)
    forearm_down(body)
    spoon = spoon_of(rig)
    mouth = body.at("Head", MOUTH)
    # Over the plate everything counts from its middle, and at his lips from there.
    asides = ((-0.052, 0.0), (-0.030, 0.016), (-0.044, -0.014))
    bowls, handles, hollows, shares = [], [], [], []
    for (start, long), (x, z) in zip(turns, asides):
        spot = PLATE + [x, 0, z]
        for part, place, handle, hollow, share in (
            (0.00, spot + [-0.012, 0.036, -0.030], (-0.62, 0.62, -0.50), (0.45, 0.80, 0.30), 0),
            (0.08, spot + [0.004, 0.022, -0.012], (-0.64, 0.58, -0.50), (0.45, 0.80, 0.30), 0),
            (0.17, spot + [0.034, 0.026, 0.006], (-0.74, 0.50, -0.45), (0.38, 0.90, 0.20), 0),
            (0.25, spot + [0.026, 0.078, -0.020], (-0.88, 0.20, -0.40), (0.10, 1.0, 0.05), 0),
            (0.40, (-0.012, -0.008, 0.050), (-0.84, 0.02, 0.52), (0.0, 1.0, 0.0), 1),
            (0.45, (0.0, 0.0, 0.006), (-0.78, 0.02, 0.62), (0.0, 1.0, 0.0), 1),
            (0.50, (0.0, 0.004, 0.006), (-0.78, 0.10, 0.62), (0.0, 1.0, 0.10), 1),
            (0.56, (-0.022, -0.012, 0.062), (-0.84, 0.10, 0.50), (0.0, 1.0, 0.10), 1),
            (0.76, spot + [-0.020, 0.062, -0.026], (-0.80, 0.40, -0.42), (0.35, 0.85, 0.2), 0),
            (0.88, spot + [-0.022, 0.044, -0.034], (-0.64, 0.60, -0.50), (0.45, 0.80, 0.30), 0),
        ):
            second = start + part * long
            bowls.append((second, np.asarray(place, float)))
            handles.append((second, unit(np.asarray(handle, float))))
            hollows.append((second, unit(np.asarray(hollow, float))))
            shares.append((second, float(share)))
    share = around(shares)[:, None]
    plate = around([(second, it if far == 0 else PLATE + [-0.05, 0.12, 0.0]) for (second, it), (_, far) in zip(bowls, shares)])
    lips = around([(second, it if far == 1 else np.array([-0.03, -0.02, 0.08])) for (second, it), (_, far) in zip(bowls, shares)])
    bowl = plate + (mouth + lips - plate) * share
    lifted = timed((0.0, 0.0), (0.22, 0.2), (0.42, 1.0), (0.50, 1.0), (0.74, 0.0))[:, None]
    elbow = np.array([-0.80, -0.55, -0.25]) + lifted * np.array([-0.05, 0.12, 0.10])
    brought(body, spoon, bowl, around(handles), around(hollows), elbow)
    # It is full from when it leaves the rice until it comes out of his mouth.
    holds, marks, last = [], [], 0.0
    for start, long in turns:
        scoops, bites = start + 0.15 * long, start + 0.47 * long
        holds += [spoon_for(rig, "spoon", last, scoops), spoon_for(rig, "spoon.full", scoops, bites)]
        marks += [("scoops", scoops), ("bites", bites)]
        last = bites
    holds.append(spoon_for(rig, "spoon", last, seconds))
    return Act(body, circle=True, marks=marks, holds=holds)


def spoon_for(rig, name, first, last):
    """The same spoon with or without rice in it, from one second to another."""
    it = spoon_of(rig, name)
    # One moment after the other has gone, or there would be two of them.
    it.seconds = (first + (1 / RATE if first > 0 else 0), last)
    return it


@act
def looks_up(rig):
    """As in `eat`, but he has stopped: the spoon leans on the edge of the plate, his hand rests
    beside it, and he looks up at whoever stands on the other side of the table."""
    seconds = 5.0
    count = round(seconds * RATE) + 1
    at = np.arange(count) / RATE
    full = breathing(count, seconds)
    # Nobody holds his head like a stone, not even while he waits for an answer.
    drifts = np.sin(2 * np.pi * at / seconds + 0.8)
    body = at_table(rig, count, 21.5 - 0.7 * full, facing(-1.0 + 0.5 * drifts, -7.0 + 0.4 * drifts), full)
    forearm_down(body)
    spoon = spoon_of(rig)
    brought(body, spoon, PLATE + [-0.052, 0.026, -0.052], (-0.70, 0.47, -0.58), (0.32, 0.90, 0.24), (-0.80, -0.62, -0.20))
    return Act(body, circle=True, holds=[spoon])


def with_nothing(rig, count, seconds):
    """He sits at the table with both forearms on its edge and nothing in his hands."""
    at = np.arange(count) / RATE
    full = breathing(count, seconds)
    drifts = np.sin(2 * np.pi * at / seconds + 0.8)
    body = at_table(rig, count, 20.0 - 0.7 * full, facing(-1.0 + 0.5 * drifts, -7.0 + 0.4 * drifts), full)
    forearm_down(body)
    return forearm_down(body, "Right", wrist=(-0.200, EDGE + 0.030), points=(0.90, 0.25, 0.36), palm=(0.20, -0.96, 0.18))


@act
def table(rig):
    """The table is empty in front of him, and he looks up at whoever stands behind it."""
    seconds = 6.0
    return Act(with_nothing(rig, round(seconds * RATE) + 1, seconds), circle=True)


# A wad of notes in his left hand: it lies along four fingers that are nearly straight, and the
# thumb holds it at its near end. In the axes of the hand, see `gripped`.
WAD = dict(up=(0.926, -0.096, 0.366), face=(-0.372, -0.054, 0.927), at=(0.149, 0.007, 0.058), size=(0.065, 0.145, 0.009))
WAD_HAND = dict(bend=((-6, 11, 7), (-6, 13, 7), (-4, 15, 8), (0, 19, 9)), spread=0, thumb=(0.224, 0.511, 0.561), across=0.847)
# Some of them in the right one: it is above them, with the thumb at their near edge and the
# fingers at the far one, and holds them a little right of their middle.
PICK = dict(up=(-0.078, 0.004, -0.997), face=(0.925, -0.373, -0.073), at=(0.124, 0.068, 0.069), size=(0.145, 0.005, 0.065))
PICK_HAND = dict(bend=((-6, 17, 10), (-4, 17, 10), (-4, 19, 10), (-2, 21, 11)), spread=1, thumb=(0.028, -0.180, -0.130), across=0.194)
# Where the middle of the three piles is on the table at first, how far he pushes them, and how
# far they are from each other, as in belongings.rs.
PILES, PUSHED, APART = np.array([0.0, TABLE, 0.280]), 0.150, 0.165


@act
def lays(rig):
    """He pays with small notes: three times the right hand takes some of them from the left one
    and lays them down, the smallest on his left. Then both hands push them across."""
    seconds = 7.0
    count = round(seconds * RATE) + 1
    laying, takes = (1.60, 2.85, 4.10), 0.62
    starts, ends = 5.00, 5.75
    calm = with_nothing(rig, count, seconds)
    full = breathing(count, seconds / 2)
    looks = ramp(count, (0, 0), (0.6, 1), (ends - 0.1, 1), (ends + 0.6, 0), (99, 0))
    lean = ramp(count, (0, 20), (0.9, 25), (starts, 25), (ends, 30), (ends + 0.2, 30), (seconds - 0.1, 20), (99, 20))
    # He goes with the hand that lays: to the left for the first one, to the right for the last.
    turn = flowing(count, (0, 0), (0.7, 3), (laying[0], 11), (laying[1] - takes, 4), (laying[1], 4), (laying[2] - takes, 3), (laying[2], -3), (starts, 0), (99, 0))
    eyes = flowing(count, (0, 0), (0.8, 5), (laying[0], 14), (laying[1] - takes, 4), (laying[1], 0), (laying[2] - takes, 2), (laying[2], -14), (starts, 0), (99, 0))
    head = facing(-1.0 * (1 - looks) + eyes * looks, -7.0 + 45.0 * looks)
    body = at_table(rig, count, lean - 0.5 * full, head, full)
    body.carry("Spine1", about(Y, np.radians(turn)))
    body.put("Head", head)

    # The left hand comes up from his lap with all of it, and keeps it above the edge.
    money = gripped(rig, "money.3", "Left", **WAD)
    slants = ((-0.96, 0.02, 0.26), (0.0, 0.93, -0.36))
    keeps = lambda *it: money.hand(rig, it, *slants)
    # There the right hand takes from it. When that has to go past it, it makes room.
    above, aside_ = (0.050, 0.872, 0.150), ((0.145, 0.856, 0.070), (0.085, 0.866, 0.120))
    note = gripped(rig, "note", "Right", **PICK)
    # Both hands lie flat on the piles while they push, each on two of them.
    ahead = np.array([0.0, 0.0, PUSHED])
    pushes = {
        "Left": (np.array([0.104, TABLE + 0.083, 0.124]), (-0.02, -0.05, 1.0), (0.0, -1.0, -0.05)),
        "Right": (np.array([-0.104, TABLE + 0.083, 0.124]), (0.02, -0.05, 1.0), (0.0, -1.0, -0.05)),
    }
    pushed = lambda side, far, up=0.0: (pushes[side][0] + ahead * far + [0, up, 0], *pushes[side][1:])
    last = [(starts - 0.35, 0.0, 0.035), (starts, 0.0, 0.0), (ends, 1.0, 0.0), (ends + 0.12, 1.0, 0.0), (ends + 0.40, 0.75, 0.03)]
    first = laying[2] - takes
    left = along(
        calm, "Left", count, (0,), (0.17, (0.160, 0.836, 0.080), (-0.80, 0.10, 0.40), (-0.10, -0.95, 0.0)),
        (0.46, *keeps(0.080, 0.690, 0.060)), (laying[0] - takes - 0.06, *keeps(*above)), (laying[0] - takes + 0.04, *keeps(*above)),
        (laying[0] - 0.22, *keeps(*aside_[0])), (laying[0] + 0.20, *keeps(*aside_[0])), (laying[1] - takes - 0.06, *keeps(*above)),
        (laying[1] - takes + 0.04, *keeps(*above)), (laying[1] - 0.20, *keeps(*aside_[1])), (laying[1] + 0.20, *keeps(*aside_[1])),
        (first - 0.06, *keeps(*above)), (first + 0.02, *keeps(*above)),
        (first + 0.45, (0.165, 0.850, 0.050), (-0.25, 0.05, 1.0), (-0.70, -0.70, 0.0)),
        *[(at, *pushed("Left", far, up)) for at, far, up in last], (seconds - 0.30,), (99,),
    )
    # From the wad to its place on the table. In between it is lifted a little.
    slanted = ((0.0, 0.93, -0.36), (0.0, 0.36, 0.93))
    flat = ((0.0, 1.0, 0.0), (0.0, 0.0, 1.0))
    holds_it = lambda place, slants: note.hand(rig, place, *slants)
    wad = np.array(above) + [0, 0.004, -0.001]
    corners = [(0,), (0.10,)]
    for aside, at in zip((APART, 0.0, -APART), laying):
        spot = PILES + [aside, 0, 0]
        corners += [
            (at - takes - 0.16, *holds_it(wad + [-0.010, 0.030, -0.010], slanted)), (at - takes, *holds_it(wad, slanted)),
            (at - takes + 0.20, *holds_it(wad + (spot - wad) * [0.22, 0, 0.30] + [0, 0.024, 0], slanted)),
            (at - 0.13, *holds_it(spot + [0, 0.034, -0.004], flat)), (at, *holds_it(spot, flat)), (at + 0.08, *holds_it(spot, flat)),
            (at + 0.24, *holds_it(spot + [0, 0.045, -0.010], flat)),
        ]
    corners += [(at, *pushed("Right", far, up)) for at, far, up in last] + [(seconds - 0.25,), (99,)]
    right = along(calm, "Right", count, *corners)
    for side, (wrist, points, palm), elbow in (("Left", left, (0.80, -0.58, -0.20)), ("Right", right, (-0.80, -0.55, -0.20))):
        body.reach(side, wrist, elbow=elbow)
        body.hand(side, points=points, palm=palm)
        body.roll(side)
        hands(body, "loose", side)
        much = ramp(count, (0, 0.72), (0.08, 0.72), (0.40, 0), (starts - 0.35, 0), (starts - 0.05, 0.85), (ends + 0.2, 0.85), (seconds - 0.3, 0.72), (99, 0.72))
        hands(body, "flat", side, much)
    body.grip("Left", ramp(count, (0, 0), (0.2, 0), (0.44, 1), (first + 0.05, 1), (first + 0.4, 0), (99, 0)), **WAD_HAND)
    # It keeps this shape from one pile to the next, only a little wider while it is empty.
    picks = ramp(count, (0, 0), (laying[0] - takes - 0.25, 0), (laying[0] - takes - 0.02, 1), (laying[2] + 0.08, 1), (laying[2] + 0.35, 0), (99, 0))
    body.grip("Right", picks, **PICK_HAND)
    for side in ("Left", "Right"):
        laid(body, side, TABLE + 0.004, ramp(count, (0, 0), (starts - 0.1, 0), (starts - 0.04, 1), (ends + 0.12, 1), (ends + 0.25, 0), (99, 0)))
        laid(body, side, TABLE, ramp(count, (0, 1), (0.10, 1), (0.16, 0), (seconds - 0.30, 0), (seconds - 0.24, 1), (99, 1)))

    lies = lambda name, bone, at, place, first, last: lying(
        rig, name, body, place, (0.48, 0.006, 0.070), first + 1 / RATE, last, bone, at
    )
    holds, before = [], 0.46
    for number, (aside, at, after) in enumerate(zip((APART, 0.0, -APART), laying, (*laying[1:], starts)), 1):
        holds.append(replace(money, name=f"money.{4 - number}", seconds=(before + (1 / RATE if number > 1 else 0), at - takes)))
        holds.append(lies(f"note.{number}", "RightHand", at, PILES + [aside, 0, 0], at - takes, at))
        holds.append(lies("notes" if number == 3 else f"notes.{number}", "LeftFoot", at, PILES, at, after))
        before = at - takes
    holds += [lies("notes", "RightHand", starts, PILES, starts, ends), lies("notes", "LeftFoot", ends, PILES + ahead, ends, 1e6)]
    return Act(body, marks=[*(("lays", at) for at in laying), ("pushes", starts)], holds=holds)


# One note, or a ticket, in his right hand: the thumb lies on its right end, the index below it,
# and the other fingers stay out of the way, so that it can be laid down.
SLIP = dict(up=(-0.491, 0.820, -0.293), face=(0.836, 0.351, -0.421), at=(0.107, 0.057, 0.123), size=(0.140, 0.003, 0.065))
SLIP_HAND = dict(
    bend=((16, 50, 25), (46, 37, 18), (60, 50, 28), (68, 56, 30)), spread=-2, thumb=(0.591, -0.058, 0.319), across=0.815, lift=0.089,
)
# The board of a window: how high it is, and how far from him its edge.
BOARD, NEAR = 1.036, 0.24
# Where the middle of the notes is on it.
BILLS = np.array([-0.055, BOARD, 0.430])


@act
def pays(rig):
    """He takes small notes out of his pocket, counts five of them onto the board of the window,
    one after the other, and looks up."""
    seconds = 4.7
    count = round(seconds * RATE) + 1
    laying, takes = (1.26, 1.82, 2.36, 2.90, 3.48), 0.27
    stand = standing(rig)
    body = stand.cut(0, seconds)
    body.down = np.ones((count, 2), bool)
    calm = body.copy()
    looks = ramp(count, (0, 0.6), (0.7, 1), (laying[-1] + 0.10, 1), (laying[-1] + 0.65, 0), (99, 0))
    # A little over the board, and closer to it with every note.
    leans = ramp(count, (0, 0.3), (0.9, 1), (laying[-1] + 0.1, 1), (seconds - 0.2, 0.55), (99, 0.55))
    for name, much in (("Spine", 3.0), ("Spine1", 4.0), ("Spine2", 4.0)):
        body.carry(name, chain(about(X, np.radians(much * leans)), about(Y, np.array(np.radians(-0.7)))))
    body.hips = body.hips + leans[:, None] * [0.008, -0.004, -0.010]
    planted(body, body.down, stature=False)

    # The left hand comes out of his pocket with them, and keeps them above the edge.
    money = gripped(rig, "money.small", "Left", **WAD)
    ahead, up = np.array([-0.88, 0.02, 0.47]), np.array([0.0, 0.93, -0.36])
    slants = ahead, up
    above = np.array([0.080, BOARD + 0.112, 0.262])
    at_hip = lambda *it: body.at("Hips")[0] + rot(body["Hips"][0], np.array(it, float))
    left = along(
        calm, "Left", count, (0, at_hip(0.188, -0.060, 0.035), (-0.10, -0.98, 0.10), (-0.95, 0.10, 0.10)),
        (0.10, at_hip(0.188, -0.055, 0.035), (-0.10, -0.98, 0.10), (-0.95, 0.10, 0.10)),
        (0.36, at_hip(0.275, 0.105, 0.030), (-0.15, -0.75, 0.55), (-0.90, 0.15, 0.0)),
        (0.56, (0.240, BOARD + 0.095, 0.105), (-0.50, -0.12, 0.80), (-0.40, 0.90, 0.0)),
        (0.80, *money.hand(rig, above, *slants)), (laying[-1] + 0.05, *money.hand(rig, above, *slants)),
        (seconds - 0.25, *money.hand(rig, above + [0.045, -0.050, -0.040], *slants)), (99, *money.hand(rig, above + [0.045, -0.050, -0.040], *slants)),
    )
    # The left hand pushes the first of them out for the right one, which lays it down with its
    # far end first.
    note = gripped(rig, "bill.1", "Right", **SLIP)
    slope = np.radians(17)
    out = up, np.cross(-ahead, up)
    down = ((np.sin(slope), np.cos(slope), 0.0), (0.0, 0.0, 1.0))
    wad, spot = above + [-0.048, 0.006, 0.010], BILLS + [0, 0.022, 0]
    goes = lambda place, way: note.hand(rig, place, *way)
    # Both hands come up behind the edge of the board and only then over it.
    corners = [
        (0,), (0.12,), (0.36, (-0.305, BOARD - 0.015, 0.050), (0.08, -0.72, 0.60), (0.92, -0.10, -0.20)),
        (0.56, (-0.275, BOARD + 0.100, 0.135), (0.30, -0.26, 0.90), (0.75, -0.60, -0.25)),
    ]
    corners += [(laying[0] - takes - 0.14, *goes(wad + [-0.045, 0.030, 0.0], out))]
    for at in laying:
        corners += [(at - takes, *goes(wad, out)), (at - 0.12, *goes(wad + (spot - wad) * [0.70, 0, 0.45] + [0, -0.012, 0], down)), (at, *goes(spot, down))]
        corners += [(at + 0.03, *goes(spot, down)), (at + 0.12, *goes(spot + [-0.040, 0.022, -0.020], down))]
    lies = lambda up: ((-0.185, BOARD + 0.086 + up, 0.255), (0.22, -0.16 + 0.6 * up, 0.96), (0.06, -0.98, -0.16))
    corners += [(laying[-1] + 0.36, *lies(0.075)), (laying[-1] + 0.62, *lies(0)), (99, *lies(0))]
    right = along(calm, "Right", count, *corners)
    for side, (wrist, points, palm), elbow in (("Left", left, (0.55, -0.62, -0.55)), ("Right", right, (-0.65, -0.62, -0.45))):
        body.reach(side, wrist, elbow=elbow)
        body.hand(side, points=points, palm=palm)
        body.roll(side)
        hands(body, "loose", side)
    body.grip("Left", ramp(count, (0, 0.6), (0.4, 1), (99, 1)), **WAD_HAND)
    body.grip("Right", ramp(count, (0, 0), (laying[0] - takes - 0.3, 0), (laying[0] - takes, 1), (laying[-1] + 0.04, 1), (laying[-1] + 0.30, 0), (99, 0)), **SLIP_HAND)
    hands(body, "flat", "Right", ramp(count, (0, 0), (laying[-1] + 0.08, 0), (laying[-1] + 0.36, 0.8), (99, 0.8)))
    laid(body, "Right", BOARD, ramp(count, (0, 0), (laying[-1] + 0.52, 0), (laying[-1] + 0.66, 1), (99, 1)))
    eyes = body.at("Head", np.array([0, 0.09, 0.09]))
    # Most of the way down is done by the eyes, and nearly all of the way from the one to the other.
    middle = (above + BILLS) / 2
    there = middle + 0.22 * (flowing(count, (0, above), *[it for at in laying for it in ((at - takes, above), (at, BILLS))], (99, BILLS)) - middle)
    way = unit(there - eyes) * [1, 0.70, 1]
    body.face(unit(way) * looks[:, None] + np.array([0.0, -0.03, 1.0]) * (1 - looks)[:, None], 0.92)

    holds = [replace(money, seconds=(0.12, 1e6))]
    for number, at in enumerate(laying, 1):
        name = "bills" if number == 5 else f"bills.{number}"
        after = laying[number] if number < 5 else 1e6
        holds.append(replace(note, name=f"bill.{number}", seconds=(at - takes, at)))
        holds.append(lying(rig, name, body, BILLS, (0.150, 0.005, 0.070), at + 1 / RATE, after, at=at))
    return Act(body, marks=[("lays", at) for at in laying], holds=holds)


# The boot of a car that he bends over, seen from where he stands with his shins behind its bumper,
# at `komang.car -0.30 0 -2.56`: how high its sill is, and the tags on the bags. Each has a name,
# the place of its middle and a place that its front looks at. His hand takes it at a lower corner,
# so far to the right of its middle, and turned to its left by so many degrees: he takes the last
# one, which is far to his right, at its left end.
SILL = 0.705
TAGS = (
    ("tag.YOSEP", (0.16, 0.762, 0.63), (0.08, 4.0, -0.84), 0.041, 46),
    ("tag.ADI", (-0.18, 0.762, 0.61), (-0.20, 4.0, -0.84), 0.040, 6),
    ("tag.MARTEN", (-0.51, 0.762, 0.63), (-0.54, 4.0, -0.84), -0.037, -50),
)
TAG = (0.092, 0.051, 0.001)
# What he sees there last: the paper for which there was no bag.
PAPER = np.array([-0.63, 0.685, 0.53])


def upright(front):
    """How something is turned whose front looks there and whose upper end is up: its x, y and z."""
    front = unit(np.asarray(front, float))
    side = unit(np.cross(Y, front))
    return side, np.cross(front, side), front


def by_the_corner(rig, name, end, degrees):
    """A tag between thumb and index like a slip, see `SLIP`, but held at its lower edge, so far to
    the right of its middle, with the hand turned to its left by so many degrees."""
    front, tip = unit(np.array(SLIP["up"])), np.array([0.095, 0.034, 0.078])
    ahead = unit(X - front * front[0])
    # The axes of a right hand are the mirror image of those of the world.
    aside = -np.cross(front, ahead)
    turn = np.radians(degrees)
    up = np.cos(turn) * ahead - np.sin(turn) * aside
    right = -np.sin(turn) * ahead - np.cos(turn) * aside
    return gripped(rig, name, "Right", up=up, face=front, at=tip - end * right + 0.020 * up, size=TAG)


@act
def tags(rig):
    """He bends over the boot of a car, his left hand on its sill, and turns the names on three bags
    to the light, one after the other. Then he sees what lies beside them."""
    seconds = 8.6
    count = round(seconds * RATE) + 1
    turned, stays, sinks = (1.10, 2.75, 4.40), (0.45, 0.45, 1.05), (0.27, 0.27, 0.42)
    lifts = 0.36
    body = for_long(standing(rig), seconds)
    calm = body.copy()

    # The trunk goes to each of them before the hand does, and the weight goes along.
    follows = lambda first, *there: flowing(
        count, (0, first), *[it for at, long, to in zip(turned, stays, there) for it in ((at - 0.42, to), (at + long + 0.12, to))],
        (6.6, there[-1]), (7.8, there[-1] * 0.55), (99, there[-1] * 0.55),
    )
    over = flowing(count, (0, 38), (0.72, 62), (1.6, 63), (2.6, 62), (4.0, 66), (5.4, 66), (6.8, 59), (7.8, 55), (99, 55))
    yaw = follows(6.0, 23.0, 5.0, 0.0)
    aside = follows(0.0, -3.0, 2.0, 14.0)
    shift = follows(0.0, 0.034, -0.015, -0.075)
    bent = lambda much, share: chain(about(Y, np.radians(yaw * share)), about(Z, np.radians(aside * share)), about(X, np.radians(over * much)))
    body.trunk(pelvis=chain(bent(0.50, 0.35), calm["Hips"]), chest=chain(bent(1.0, 1.0), calm["Spine2"]))
    # The hand on the sill carries him, so that his hips don't have to go back much.
    body.hips = calm.hips + np.stack([shift, -0.0006 * over, -0.0002 * over], 1)
    planted(body, body.down, stature=False)
    body.carry("RightShoulder", about(rot(body["Spine2"], Y), np.radians(follows(8.0, 23.0, 20.0, 22.0))))

    names = [(by_the_corner(rig, name, *hold), np.array(at), upright(np.array(to) - at)) for name, at, to, *hold in TAGS]
    corners, holds, marks = [(0, (-0.235, 0.985, 0.300), (0.20, -0.45, 0.87), (0.80, -0.35, 0.0))], [], []
    for (tag, at, (side, up, front)), light, long, low in zip(names, turned, stays, sinks):
        lies = tag.hand(rig, at, up, front)
        # Up to his eyes a little, and its right end higher, because the other one hangs on its string.
        x, y, z = upright((-0.5 * at[0], 1.5, -1.0))
        slant = np.radians(9)
        shown = tag.hand(rig, at + [0, 0.055, -0.025], np.cos(slant) * y - np.sin(slant) * x, z)
        away = -0.045 * unit(lies[1] - front * (lies[1] @ front)) + 0.012 * front
        takes, down = light - lifts, light + long + low
        corners += [
            (takes - 0.11, lies[0] + 0.6 * away, lies[1], lies[2]), (takes, *lies), (takes + 0.03, *lies), (light, *shown), (light + long, *shown),
            (down, *lies), (down + 0.03, *lies), (down + 0.13, lies[0] + 0.7 * away, lies[1], lies[2]),
        ]
        place = lambda first, last, at=at, tag=tag, turn=of_axes(side, up, front): lying(rig, tag.name, body, at, TAG, first, last, turn=turn)
        holds += [place(0.0, takes), replace(tag, seconds=(takes + 1 / RATE, down)), place(down + 1 / RATE, 1e6)]
        marks.append(("turns", light))
    corners += [
        (6.55, (-0.440, 0.845, 0.380), (-0.10, -0.35, 0.93), (0.25, -0.95, -0.10)), (6.95, (-0.440, 0.845, 0.380), (-0.10, -0.35, 0.93), (0.25, -0.95, -0.10)),
        (7.8, (-0.290, SILL + 0.080, 0.290), (0.05, -0.20, 0.97), (0.05, -0.97, -0.20)), (99, (-0.290, SILL + 0.080, 0.290), (0.05, -0.20, 0.97), (0.05, -0.97, -0.20)),
    ]
    wrist, points, palm = along(calm, "Right", count, *corners)
    body.reach("Right", wrist, elbow=(-0.80, -0.50, -0.30))
    body.hand("Right", points=points, palm=palm)
    body.roll("Right")
    leans = (0.265, SILL + 0.080, 0.290), (-0.10, -0.20, 0.97), (-0.10, -0.97, -0.20)
    body.reach("Left", leans[0], elbow=(0.85, -0.35, -0.40))
    body.hand("Left", points=leans[1], palm=leans[2])
    body.roll("Left")
    hands(body, "loose")
    hands(body, "flat", "Left", 0.9)
    shut = [(0, 0)]
    for light, long, low in zip(turned, stays, sinks):
        shut += [(light - lifts - 0.13, 0.25), (light - lifts, 1), (light + long + low + 0.02, 1), (light + long + low + 0.14, 0.25)]
    body.grip("Right", ramp(count, *shut, (6.5, 0), (99, 0)), **SLIP_HAND)
    laid(body, "Left", SILL)

    eyes = body.at("Head", np.array([0, 0.09, 0.09]))
    looks = [(0, names[0][1])]
    for (_, at, _), light, long in zip(names, turned, stays):
        looks += [(light - 0.45, at), (light + long + 0.05, at + [0, 0.03, 0])]
    there = flowing(count, *looks[:-1], (5.35, looks[-1][1]), (5.95, PAPER), (99, PAPER))
    # He looks nearly straight down, where no way is left or right any more. So the head turns as
    # seen from the chest, and the eyes do the rest.
    chest = body["Spine2"]
    way = rot(back(chest), unit(there - eyes))
    aside, down = np.arctan2(way[:, 0], way[:, 2]), np.arctan2(way[:, 1], np.hypot(way[:, 0], way[:, 2]))
    head = chain(chest, about(Y, 0.72 * aside), about(X, -0.72 * down))
    body.put("Neck", mixed(chest, head, 0.5))
    body.put("Head", head)
    return Act(body, marks=marks, holds=holds)


# The ticket in his right hand, like a card: the thumb lies on its right end, and the side of the
# index is behind it. How the fingers are, how its right half sticks out past their ends, and what
# looks at the thumb. Its print is on that side.
CARD_HAND = dict(
    bend=((48, 61, 28), (40, 54, 26), (50, 60, 30), (56, 62, 32)), spread=-2, thumb=(0.094, -0.099, 0.689), across=0.199, lift=-0.054,
)
OUT, FRONT = unit(np.array([0.580, -0.123, 0.805])), unit(np.array([0.029, 0.991, 0.130]))
TIP, HALF, INSIDE = np.array([0.0926, 0.0424, 0.0541]), 0.075, 0.018
# Its other end in his left one: index and middle are flat behind it, and the thumb lies on its
# front. Where the ticket goes on, where its front looks, and where the two fingers touch it. The
# thumb lets go of it by itself.
END = dict(up=(0.877, 0.072, 0.474), face=(-0.480, 0.132, 0.867), at=(0.1363, 0.0319, 0.0741), size=(0.03, 0.03, 0.002))
END_HAND = dict(
    bend=((-4, 32, 17), (15, 19, 11), (19, 25, 12), (25, 31, 14)), spread=-2, thumb=(0.009, 0.617, 0.393), across=0.857, lift=0.015,
)
END_FREE = {**END_HAND, "thumb": (0.05, 0.15, 0.20), "across": 0.35, "lift": 0.0}
# Where he holds it up to read it, where its front looks then and where its upper edge is. He bends
# over it by so many degrees.
SPOT, READS, UPPER = np.array([0.0, 1.265, 0.360]), np.array([0.0, 0.5, -0.866]), np.array([0.0, 0.866, 0.5])
BENT = (("Spine", 1.5), ("Spine1", 2.5), ("Spine2", 2.5))
# The pocket on the left of his chest, seen from Spine2 while he stands upright: the middle of its
# edge, where that runs to on his left, the way down into it and the way out of its front.
POCKET = np.array([0.114, 0.007, 0.187])
EDGE_OF, INTO, OFF = np.array([0.882, -0.108, -0.458]), np.array([0.009, -0.969, 0.246]), np.array([0.470, 0.221, 0.854])
# His right hand flat on it, seen from there: its wrist, where it points and where its palm looks.
ON_IT = np.array([-0.118, 0.070, 0.0125]), np.array([0.853, -0.379, 0.360]), np.array([0.385, -0.011, -0.923])
ON_HAND = dict(
    bend=((13, 9, 5), (15, 10, 5), (15, 14, 6), (9, 10, 5)), spread=-3, thumb=(0.165, 0.076, 0.216), across=-0.141, lift=-0.440,
)


def folding(rig, degrees):
    """The ticket with its right half in his right hand, while the other one has come over to it by
    so many degrees."""
    way = np.radians(degrees)
    name = "ticket" if degrees == 0 else "ticket.folded" if degrees >= 180 else f"ticket.{degrees}"
    return gripped(
        rig, name, "Right", up=np.cross(FRONT, OUT), face=np.cos(way) * FRONT - np.sin(way) * OUT,
        at=TIP + (HALF - INSIDE) * OUT, size=(2 * HALF, 0.062, 0.002),
    )


def on_shirt(body, places, ways=()):
    """Where something on his shirt is, given as seen from Spine2 while he stands upright, and
    where some ways point there. The cloth goes half with the chest and half with what is below."""
    rig = body.rig
    spot = rig.at("Spine2") + np.asarray(places, float)
    at = sum(share * (body.at(it) + rot(body[it], spot - rig.at(it))) for it, share in (("Spine2", 0.55), ("Spine1", 0.45)))
    turn = mixed(body["Spine1"], body["Spine2"], 0.55)
    return (at, *(rot(turn, np.asarray(way, float)) for way in ways))


@act
def ticket(rig):
    """He has the ticket in both hands and looks at it. It is how `stows` begins, for as long as
    somebody says something."""
    body = standing(rig)
    for name, much in BENT:
        body.carry(name, about(X, np.full(body.count, np.radians(much))))
    planted(body, body.down, stature=False)
    # Hands that hold something up go along with the breath, and a little less than the chest.
    spot = SPOT + 0.7 * (body.at("Spine2") - body.at("Spine2")[0])
    eyes = body.at("Head", np.array([0, 0.09, 0.09]))
    body.put("Neck", mixed(body["Spine2"], down_at(body, spot, eyes, 0.60), 0.5))
    body.put("Head", down_at(body, spot, eyes, 0.60))
    hands(body, "loose")
    paper, right = folding(rig, 0), np.cross(UPPER, READS)
    paper.bring(body, spot, UPPER, READS, elbow=(-0.55, -0.80, -0.20))
    body.grip("Right", **CARD_HAND)
    behind = spot - 0.034 * right - 0.001 * READS
    gripped(rig, "end", "Left", **END).bring(body, behind, 0.78 * right + 0.63 * UPPER, READS, elbow=(0.60, -0.75, -0.25))
    body.grip("Left", **END_HAND)
    return Act(body, circle=True, holds=[paper])


def down_at(body, place, eyes, nods):
    """The head of somebody who looks down at something close to his chest: his eyes do the rest."""
    chest = body["Spine2"]
    way = rot(back(chest), unit(place - eyes))
    to_left, to_below = np.arctan2(way[:, 0], way[:, 2]), np.arctan2(way[:, 1], np.hypot(way[:, 0], way[:, 2]))
    return chain(chest, about(Y, 0.40 * to_left), about(X, -nods * to_below))


@act
def stows(rig):
    """He looks at the ticket, folds it once, and puts it into the pocket on his chest, where his
    hand stays for a breath."""
    seconds = 5.0
    count = round(seconds * RATE) + 1
    folds, smooth, takes, dips, lets, lays, away = (0.38, 1.12), 1.46, 1.52, 2.10, 2.44, 2.74, 2.96
    body = for_long(standing(rig), seconds)
    calm = body.copy()
    looks = ramp(count, (0, 1), (away + 0.05, 1), (away + 0.75, 0), (99, 0))
    aside = ramp(count, (0, 0), (takes - 0.10, 0), (dips - 0.05, 1), (away + 0.20, 1), (away + 0.90, 0), (99, 0))
    for name, much in BENT:
        body.carry(name, chain(about(Y, np.radians(-1.2 * aside)), about(X, np.radians(much * (looks - 0.35 * aside)))))
    planted(body, body.down, stature=False)

    # The right hand holds the ticket up to him by its right end, and then puts it into the pocket
    # with the fold first.
    paper = folding(rig, 0)
    spot, front, up = SPOT, READS, UPPER
    cloth = on_shirt(body, POCKET, (EDGE_OF, INTO, OFF))
    # On its way into the pocket: how far its lowest corner is below the edge, how far it leans to
    # his left, and how far its upper end from him, in degrees, and how far it is off the edge.
    into_it = [
        (dips, (-0.012, 55, 25, 0.001)), (lets, (0.036, 52, 30, -0.003)), (lays, (0.045, 56, 16, -0.007)), (away, (0.098, 60, 15, -0.007)),
        (99, (0.098, 60, 15, -0.007)),
    ]
    deep, lean, tilt, off = flowing(count, (0, into_it[0][1]), *into_it).T
    lean, tilt = np.radians(lean)[:, None], np.radians(tilt)[:, None]
    at, edge, inwards, out = cloth
    below, face = np.cos(tilt) * inwards - np.sin(tilt) * out, np.cos(tilt) * out + np.sin(tilt) * inwards
    goes = np.cos(lean) * below + np.sin(lean) * edge
    fold = at + (deep[:, None] - 0.031 * np.sin(lean)) * below + (0.5 * HALF * np.sin(lean) - 0.018) * edge + off[:, None] * out
    along_fold = np.cross(face, goes)

    def slips(second, away=0.0):
        """The hand that holds it there, or so far away from him."""
        moment = round(second * RATE)
        wrist, *ways = paper.hand(rig, fold[moment], along_fold[moment], -face[moment])
        return (wrist + away * out[moment], *ways)

    def lies_on(second, up=0.0, off=0.0):
        """The hand flat on the pocket, or so far above that and off it."""
        spot, *axes = (it[min(round(second * RATE), count - 1)] for it in cloth)
        wrist, points, palm = (it @ np.array(axes) for it in (ON_IT[0] + [0, -up, off], *ON_IT[1:]))
        return spot + wrist, points, palm

    holds_it = paper.hand(rig, spot, up, front)
    corners = [
        (0, *holds_it), (smooth, *holds_it), (takes, *holds_it), (dips, *slips(dips)), (lets, *slips(lets)), (lets + 0.02, *slips(lets + 0.02)),
        (lets + 0.12, *slips(lets + 0.02, 0.038)), (lays - 0.08, *lies_on(lays, 0.058, 0.022)), (lays, *lies_on(lays, 0.050, 0.003)),
        (away, *lies_on(away)), (away + 0.60, *lies_on(away + 0.60)), (away + 0.74, *lies_on(away + 0.60, -0.012, 0.032)),
        (away + 1.16, (-0.180, 1.105, 0.290), (0.35, -0.50, 0.78), (0.80, -0.15, -0.40)), (seconds - 0.08,), (99,),
    ]
    wrist, points, palm = along(calm, "Right", count, *corners)
    elbow = flowing(
        count, (0, (-0.55, -0.80, -0.20)), (takes, (-0.55, -0.80, -0.20)), (dips, (-0.75, -0.55, 0.35)), (lets, (-0.75, -0.55, 0.35)),
        (lays, (-0.72, -0.68, 0.14)), (away + 0.6, (-0.72, -0.68, 0.14)), (away + 1.15, (-0.60, -0.70, -0.30)), (99, (-0.60, -0.70, -0.30)),
    )
    body.reach("Right", wrist, elbow=elbow)
    body.hand("Right", points=points, palm=palm)
    body.roll("Right")
    hands(body, "loose")
    body.grip("Right", ramp(count, (0, 1), (lets, 1), (lays - 0.02, 0), (99, 0)), **CARD_HAND)
    body.grip("Right", ramp(count, (0, 0), (lets + 0.04, 0), (lays, 1), (away + 0.68, 1), (away + 1.15, 0), (99, 0)), **ON_HAND)

    # The left hand has its fingers behind the other half, and turns it over like a page. Then it
    # smooths the fold.
    turned = ramp(count, (0, 0), (folds[0], 0), (folds[1], 180), (99, 180))
    way = np.radians(turned)[:, None]
    right = np.cross(up, front)
    half = -np.cos(way) * right + np.sin(way) * front
    press = np.sin(way) * right + np.cos(way) * front
    ahead = flowing(
        count, (0, (0.78, 0.63, 0.0)), (folds[0], (0.78, 0.63, 0.0)), (sum(folds) / 2, (0.05, 0.90, -0.45)), (folds[1], (0.86, 0.50, 0.0)),
        (smooth, (0.80, 0.60, 0)), (99, (0.80, 0.60, 0)),
    )
    ahead = ahead[:, :1] * right + ahead[:, 1:2] * up + ahead[:, 2:] * front
    ahead = unit(ahead - press * (ahead * press).sum(-1, keepdims=True))
    far = flowing(count, (0, 0.034), (folds[0], 0.034), (sum(folds) / 2, 0.042), (folds[1], 0.034), (folds[1] + 0.08, 0.034), (smooth, -0.018), (99, -0.018))[:, None]
    behind = spot + far * half - 0.001 * press
    pads = gripped(rig, "end", "Left", **END)
    down = along(
        calm, "Left", count, (0, (0.16, 1.15, 0.30), (-0.5, 0.4, 0.7), (-0.4, -0.5, 0.7)), (smooth, (0.16, 1.15, 0.30), (-0.5, 0.4, 0.7), (-0.4, -0.5, 0.7)),
        (smooth + 0.45, (0.225, 1.06, 0.260), (-0.25, -0.35, 0.90), (-0.80, -0.45, -0.05)), (smooth + 1.25,), (99,),
    )
    body.reach("Left", down[0], elbow=(0.60, -0.75, -0.25))
    body.hand("Left", points=down[1], palm=down[2])
    pads.bring(body, behind, ahead, press, ramp(count, (0, 1), (smooth - 0.06, 1), (smooth + 0.36, 0), (99, 0)), elbow=(0.60, -0.75, -0.25))
    body.grip("Left", ramp(count, (0, 1), (smooth, 1), (smooth + 0.4, 0), (99, 0)), **END_HAND)
    body.grip("Left", ramp(count, (0, 0), (folds[0] - 0.03, 0), (folds[0] + 0.14, 1), (smooth, 1), (smooth + 0.4, 0), (99, 0)), **END_FREE)

    # He looks at it, then down at the pocket, and up when it is in there.
    eyes = body.at("Head", np.array([0, 0.09, 0.09]))
    pocket = cloth[0][round(dips * RATE)]
    there = flowing(count, (0, spot), (takes + 0.05, spot), (dips - 0.10, pocket), (99, pocket))
    nods = flowing(count, (0, 0.60), (takes, 0.60), (dips - 0.1, 0.44), (99, 0.44))
    head = mixed(calm["Head"], down_at(body, there, eyes, nods), looks)
    body.put("Neck", mixed(body["Spine2"], head, 0.5))
    body.put("Head", head)

    holds, steps, first = [], np.round(turned / 5).astype(int) * 5, 0
    for moment in range(1, count + 1):
        if moment == count or steps[moment] != steps[first]:
            holds.append(replace(folding(rig, int(steps[first])), seconds=(first / RATE, (moment - 1) / RATE)))
            first = moment
    # From when he lets go it goes its own way behind the edge.
    holds[-1].seconds = holds[-1].seconds[0], lets
    turns = of_axes(np.cross(along_fold, face), along_fold, face)
    for moment in range(round(lets * RATE) + 1, round(away * RATE) + 1):
        at = moment / RATE
        holds.append(attached(rig, "ticket.folded", "Spine2", body, moment, turns[moment], fold[moment], (HALF, 0.062, 0.002), (at, at)))
    return Act(body, marks=[("away", away)], holds=holds)


# His right hand around a glass that is hot: the ends of the fingers hold it by its upper half, and
# the palm stays away from it. How it is in there, and where its foot is.
GLASS_HAND = dict(
    bend=((21.5, 35.5, 18.4), (22.6, 45.3, 23.7), (23.6, 55.0, 28.9), (25.6, 64.7, 34.2)), spread=-2.5, thumb=(-0.224, 0.438, 0.002),
    across=0.33, lift=0.88,
)
GLASS = dict(up=(0.542, 0.84, -0.013), face=(0.84, -0.542, 0.008), at=(0.0298, -0.020, 0.085), size=(0.072, 0.106, 0.072))


@act
def sips(rig):
    """He holds a glass of hot tea in front of his chest, and drinks one careful sip."""
    closes = lambda body: body.grip("Right", **GLASS_HAND)
    return sipping(rig, gripped(rig, "glass", "Right", **GLASS), closes, MOUTH, 4.4, (-0.075, -0.100, 0.340), side="Right", much=0.7)
