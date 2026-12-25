"""What Rafael does in the old cinema: he goes down the aisle and counts the seats that are whole,
shakes hands with Lex, and lays his half of the rent into his hand."""

import numpy as np

import deal
from act import Act
from body import RATE, Body
from craft import flowing, planted, ramp, travels
from crowd_utara import meets
from hands import hands
from puppet import along, breathing, facing
from rafael_acts import act
from rigs import SIDES, X, Y, Z, about, mul, rot, unit
from sources import taken
from stock import for_long, standing
from turns import mixed

# Seconds at which he points at a row, to his left (1) and to his right (-1).
ROWS = ((0.95, 1), (1.75, -1), (2.60, 1), (3.40, -1), (4.30, 1), (5.10, -1))


def walking(rig, name, rounds):
    """So many rounds of a walk of his, straight ahead."""
    one = taken(rig, name, "go", True)
    count, step = one.count - 1, one.hips[-1] - one.hips[0]
    body = Body(rig, count * rounds + 1)
    order = np.arange(body.count)
    body.turns = one.turns[order % count].copy()
    body.hips = one.hips[order % count] + (order // count)[:, None] * step * [1, 0, 1]
    return body


@act
def seats(rig):
    """He walks slowly down an aisle and counts the rows on both sides of it: a finger goes to the
    left and to the right, and his head goes before it."""
    body = walking(rig, "81_01", 5)
    count = body.count
    long = (count - 1) / RATE
    clock = [(at, side) for at, side in ROWS if at < long - 0.6]
    counts = ramp(count, (0, 0), (0.15, 0), (0.75, 1), (long - 0.75, 1), (long - 0.05, 0), (99, 0))
    # From one row to the next, and there it waits for a moment.
    corners = [(0, 0.0)]
    for at, side in clock:
        corners += [(at - 0.16, 0.94 * side), (at + 0.16, 1.0 * side)]
    aside = flowing(count, *corners, (long, 0.0), (99, 0.0))
    early = flowing(count, *[(max(at - 0.14, 0) if at < 99 else at, it) for at, it in corners], (long, 0.0), (99, 0.0))
    dips = sum(np.exp(-(((np.arange(count) / RATE - at) / 0.085) ** 2)) for at, _ in clock)
    body.carry("Spine1", about(Y, np.radians(5.0 * aside * counts)))
    body.carry("Spine2", about(Y, np.radians(6.0 * aside * counts)))
    shoulder = body.at("RightArm")
    # The forearm swings around an elbow that stays beside him. Further to his left it is in front of
    # his chest.
    turn = np.radians(-8 + 40 * aside)
    ahead = np.stack([np.sin(turn), 0 * turn, np.cos(turn)], 1)
    elbow = shoulder + [-0.035, -0.225, 0.070]
    spot = elbow + rig.fore * unit(ahead + (0.20 - 0.10 * dips)[:, None] * Y)
    body.reach("Right", spot, counts, elbow=(-0.40, -1.0, -0.10))
    body.hand("Right", points=unit(ahead + (0.06 - 0.22 * dips)[:, None] * Y), palm=unit(np.array([0.30, -0.95, 0.0])), share=counts)
    hands(body, "loose")
    hands(body, "one", "Right", ramp(count, (0, 0), (0.25, 0), (0.65, 1), (long - 0.65, 1), (long - 0.15, 0), (99, 0)))
    head = facing(30 * early, 9 + 2 * dips)
    body.put("Neck", mixed(body["Spine2"], head, 0.5), 0.9 * counts)
    body.put("Head", head, 0.9 * counts)
    return Act(body, marks=[("counts", at) for at, _ in clock], way=travels(body))


@act
def deals(rig):
    """He shakes hands with Lex, who stands 0.94 m ahead and does the same."""
    body = for_long(standing(rig), deal.LASTS)
    count, seconds = body.count, deal.LASTS
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    leans = curve((0, 0), (deal.MEETS, 1), (deal.PARTS, 0.9), (seconds, 0))
    trunk(body, 9.0 * leans, 4.0 * leans)
    hands(body, "loose")
    meets(body, body.copy(), seconds)
    head = facing(0 * leans, curve((0, 2), (0.55, 13), (0.95, 9), (1.4, 0), (seconds, 1)))
    body.put("Neck", mixed(body["Spine2"], head, 0.5), 0.9)
    body.put("Head", head, 0.9)
    return Act(body, marks=[("meets", deal.MEETS), *(("shakes", it) for it in deal.SHAKES), ("parts", deal.PARTS)])


def trunk(body, turn, ahead):
    """Turns the chest to the left and leans it forward, over feet that stay where they are."""
    down = np.ones((body.count, 2), bool)
    body.carry("Spine", about(X, np.radians(0.5 * ahead)))
    body.carry("Spine1", about(Y, np.radians(0.5 * turn)))
    body.carry("Spine2", mul(about(Y, np.radians(0.5 * turn)), about(X, np.radians(0.5 * ahead))))
    body.down = down


@act
def gives(rig):
    """He takes money out of the pocket of his trousers and holds it out to somebody 0.94 m ahead, who
    takes it at 1.62."""
    seconds = 3.2
    body = for_long(standing(rig), seconds)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    leans = ramp(count, (0, 0), (0.70, 0), (deal.OFFERS, 1), (deal.ALONE, 1), (seconds - 0.2, 0), (99, 0))
    trunk(body, 10.0 * leans, 5.0 * leans)
    hands(body, "loose")
    calm = body.copy()
    hips = body.at("Hips")[0]
    pocket = hips + [-0.178, -0.085, 0.075], unit(np.array([0.28, -0.94, 0.12])), unit(np.array([0.80, 0.25, -0.50]))
    drawn = hips + [-0.215, 0.075, 0.120], unit(np.array([0.25, -0.75, 0.60])), unit(np.array([0.85, 0.05, -0.35]))
    # The money lies between his fingers and his thumb, and sticks out ahead of them.
    way, face = unit(np.array([0.16, 0.03, 1.0])), unit(np.array([0.45, 0.88, 0.0]))
    face = unit(face - way * (face @ way))
    there = deal.GIVEN - way * (0.110 + 0.055)
    wrist, points, palm = along(
        calm, "Right", count, (0,), (0.42, *pocket), (0.52, *pocket), (OUT_, *drawn), (deal.OFFERS, there, way, face), (deal.TAKES, there, way, face),
        (deal.ALONE, there + [0, -0.008, -0.010], way, face), (seconds - 0.25,), (99,),
    )
    body.reach("Right", wrist, elbow=(-0.55, -0.80, -0.50))
    body.hand("Right", points=points, palm=palm)
    hands(body, "pinch", "Right", ramp(count, (0, 0), (0.40, 0), (0.55, 1), (deal.TAKES + 0.05, 1), (deal.ALONE, 0), (99, 0)))
    hands(body, "open", "Right", ramp(count, (0, 0), (deal.TAKES + 0.05, 0), (deal.ALONE, 1), (2.1, 1), (2.8, 0), (99, 0)))
    head = facing(curve((0, 0), (0.45, -7), (0.8, -4), (1.4, 0), (seconds, 0)), curve((0, 2), (0.40, 16), (0.75, 14), (1.40, 9), (1.75, 1), (seconds, 1)))
    body.put("Neck", mixed(body["Spine2"], head, 0.5), 0.9)
    body.put("Head", head, 0.9)
    return Act(body, marks=[("draws", OUT_), ("offers", deal.OFFERS), ("gives", deal.TAKES)])


OUT_ = deal.OUT
