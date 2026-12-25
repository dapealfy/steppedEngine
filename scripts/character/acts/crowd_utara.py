"""What Lex does in the old cinema: he claps once and listens to it, praises a hole in the roof,
shows what he wants to make of the hall, shakes hands on it and takes the money. All of it is made
for his body."""

from functools import lru_cache

import numpy as np

import deal
import rigs
from act import Act
from body import RATE
from craft import flowing, from_stand, planted, ramp
from crowd_acts import act, pocketed
from crowd_pier import LEX
from hands import hands
from puppet import along, breathe, breathing, facing
from rigs import SIDES, X, Y, Z, about, rot, unit
from stock import on_one_leg, standing
from turns import mixed

# When his hands meet, and until when he listens: the hall answers for four seconds.
CLAPS, LISTENS = 1.02, 5.1


@lru_cache(None)
def easy(seconds):
    """How he stands: the weight on his left leg, his hands hanging."""
    return on_one_leg(rigs.crowd(LEX), seconds, "Left", 0.8)


def stands(seconds):
    body, full = easy(seconds)
    down = body.down
    body = body.copy()
    body.down = down
    hands(body, "loose")
    return body, full


def looks(body, turn, up, share=0.92):
    """Where his face points: to the left and up, in degrees over time."""
    head = facing(turn, -np.asarray(up, float))
    body.put("Neck", mixed(body["Spine2"], head, 0.5), share)
    body.put("Head", head, share)


def leaning(body, turn=0.0, back=0.0, aside=0.0):
    """Turns his chest to the left, leans it back and to the right, and the pelvis a third as far."""
    feet = tuple((body.at(side + "Foot")[0], body[side + "Foot"].copy()) for side, _ in SIDES)
    pelvis = facing(0.3 * np.asarray(turn), -0.2 * np.asarray(back), 0)
    chest = facing(turn, -np.asarray(back, float), aside)
    down = body.down
    body.trunk(pelvis=rigs.mul(pelvis, body["Hips"]), chest=rigs.mul(chest, body["Spine2"]))
    for (side, _), (place, sole) in zip(SIDES, feet):
        body.step(side, place, sole)
    body.down = down


@act
def claps(_):
    """He raises his hands, claps once, leaves them in the air where they are, and listens to it with
    his face up, turning after the echo. Then they sink."""
    seconds = 6.6
    body, full = stands(seconds)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    listens = ramp(count, (0, 0), (CLAPS + 0.10, 0), (CLAPS + 0.95, 1), (LISTENS, 1), (LISTENS + 0.9, 0), (99, 0))
    leaning(body, curve((0, 0), (1.6, 0), (2.8, 7), (4.4, -6), (5.6, 0)), 3.0 * listens, 0)
    breathe(body, curve((0, 0), (0.75, 1), (CLAPS, 0.55), (1.7, 0.8), (4.6, 0.7), (5.4, 0)), chest=3.0)
    calm = body.copy()
    # Half of the way between the palms, in front of his breastbone, and how far apart they are.
    apart = curve(
        (0, 0.30), (0.45, 0.30), (0.74, 0.46), (CLAPS - 0.035, 0.05), (CLAPS, 0.0), (CLAPS + 0.05, 0.004), (CLAPS + 0.22, 0.10),
        (1.75, 0.20), (3.4, 0.23), (LISTENS, 0.25), (seconds, 0.34),
    )
    high = curve((0, 0.98), (0.45, 1.20), (0.74, 1.31), (CLAPS, 1.27), (1.5, 1.265), (3.4, 1.245), (LISTENS, 1.215), (seconds, 0.98))
    ahead = curve((0, 0.24), (0.74, 0.35), (CLAPS, 0.37), (3.4, 0.355), (LISTENS, 0.34), (seconds, 0.24))
    raised = ramp(count, (0, 0), (0.05, 0), (0.62, 1), (LISTENS - 0.15, 1), (LISTENS + 1.05, 0), (99, 0))
    for side, left in SIDES:
        # The right hand comes from a little above, and its fingers lie across the left palm.
        over = 0.012 if side == "Right" else -0.012
        spot = np.stack([left * (0.5 * apart) + 0.01, high + over, ahead], 1)
        points = unit(np.stack([0 * high - 0.10 * left, 0 * high + (0.62 if side == "Right" else 0.80), 0 * high + 0.72], 1))
        body.touch(side, spot, points, (-left, 0.0, 0.02), raised, elbow=(0.62 * left, -0.75, -0.25), along=0.082, out=0.020)
    hands(body, "flat", share=ramp(count, (0, 0), (0.3, 0), (0.62, 1), (CLAPS + 0.05, 1), (1.9, 0.25), (99, 0)))
    hands(body, "open", share=0.8 * ramp(count, (0, 0), (CLAPS + 0.1, 0), (1.9, 1), (LISTENS, 1), (LISTENS + 0.9, 0), (99, 0)))
    turn = curve((0, 0), (CLAPS, 0), (1.55, 2), (2.7, 17), (3.3, 17), (4.35, -15), (4.8, -14), (5.7, 0), (seconds, 0))
    up = curve((0, 0), (0.70, -5), (CLAPS, -4), (1.75, 19), (3.3, 22), (4.6, 15), (5.7, 0), (seconds, 0))
    looks(body, turn, up)
    return Act(from_stand(body, calm_of(calm), 0.25, 0.45), marks=[("claps", CLAPS), ("rests", LISTENS)])


def calm_of(body):
    """The same posture as a circle that `from_stand` can go on with."""
    body.down = np.ones((body.count, 2), bool)
    return body


@act
def airs(_):
    """He glances up at the hole in the roof, and one hand says that it belongs there."""
    seconds = 2.6
    body, _ = stands(seconds)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    leaning(body, curve((0, 0), (0.8, -6), (1.5, -6), (seconds, 0)), curve((0, 0), (0.8, 2.5), (1.5, 2.5), (seconds, 0)))
    calm = body.copy()
    shoulder = body.at("RightArm")[0]
    wrist, points, palm = along(
        calm, "Right", count, (0,), (0.16,),
        (0.66, shoulder + [-0.13, -0.06, 0.33], (-0.10, 0.80, 0.55), (0.35, 0.60, -0.70)),
        (0.96, shoulder + [-0.23, 0.02, 0.32], (-0.42, 0.78, 0.40), (0.20, 0.72, -0.62)),
        (1.35, shoulder + [-0.24, 0.00, 0.31], (-0.46, 0.72, 0.44), (0.20, 0.74, -0.60)),
        (2.35,), (99,),
    )
    body.reach("Right", wrist, elbow=(-0.55, -0.85, -0.25))
    body.hand("Right", points=points, palm=palm)
    hands(body, "open", "Right", ramp(count, (0, 0), (0.25, 0), (0.70, 1), (1.45, 1), (2.2, 0), (99, 0)))
    # He is back with whoever asked before his hand is down.
    looks(body, curve((0, 0), (0.55, -9), (1.05, -9), (1.65, 1), (seconds, 0)), curve((0, 0), (0.55, 27), (1.05, 26), (1.65, 0), (seconds, 0)))
    return Act(body, marks=[("points", 0.96)])


@act
def presents(_):
    """His arm goes over the hall from his left to his right, slowly, as if it were full."""
    seconds = 4.6
    body, _ = stands(seconds)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    leaning(body, curve((0, 0), (0.95, 15), (2.75, -17), (3.2, -17), (seconds, 0)), curve((0, 0), (0.95, 1.5), (2.9, 2.5), (seconds, 0)))
    calm = body.copy()
    raised = ramp(count, (0, 0), (0.12, 0), (0.95, 1), (3.15, 1), (4.35, 0), (99, 0))
    # How far to his left the arm points, seen from the shoulder.
    way = np.radians(curve((0, 34), (0.95, 40), (1.35, 34), (2.75, -42), (3.2, -46), (seconds, -40)))
    out = np.stack([np.sin(way), 0 * way + 0.02, np.cos(way)], 1)
    reach = curve((0, 0.40), (0.95, 0.43), (1.7, 0.47), (2.75, 0.50), (seconds, 0.44))
    body.reach("Right", calm.at("RightArm") + reach[:, None] * out - 0.10 * Y, raised, elbow=(-0.35, -1.0, -0.05))
    side = np.cross(Y, out)
    # The palm is open to them, and turns up at the end.
    turns = curve((0, 0.35), (1.4, 0.40), (2.9, 0.85), (seconds, 0.8))[:, None]
    body.hand("Right", points=unit(out + 0.14 * Y - 0.12 * side), palm=unit(turns * Y + (1 - turns) * side), share=raised)
    hands(body, "open", "Right", raised)
    looks(body, curve((0, 0), (0.80, 27), (1.2, 27), (2.75, -30), (3.15, -30), (4.1, 0), (seconds, 0)), curve((0, 0), (0.8, 5), (2.7, 6), (3.9, 0), (seconds, 0)))
    return Act(body, marks=[("begins", 0.95), ("ends", 2.75)])


@act
def heart(_):
    """He lays a hand on his heart, looks down at it for a moment, and lifts his shoulders."""
    seconds = 4.2
    body, _ = stands(seconds)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    leaning(body, 0.0 * np.arange(count), curve((0, 0), (0.9, -2.0), (2.0, -1.0), (2.45, 2.0), (seconds, 0)), curve((0, 0), (2.4, 3), (seconds, 0)))
    shrugs = ramp(count, (0, 0), (1.95, 0), (2.35, 1), (2.70, 1), (3.20, 0), (99, 0))
    for side, left in SIDES:
        body.carry(side + "Shoulder", about(Z, np.radians(8.0 * left * shrugs)))
    on = ramp(count, (0, 0), (0.12, 0), (0.80, 1), (2.75, 1), (3.75, 0), (99, 0))
    chest = body["Spine2"]
    spot = body.at("Spine2") + rot(chest, np.array([0.055, 0.075, 0.128]))
    # It does not go straight there, or it would come through his ribs.
    spot = spot + (np.sin(np.pi * on) * 0.10)[:, None] * Z
    body.touch("Right", spot, rot(chest, unit(np.array([0.90, 0.34, 0.12]))), rot(chest, np.array([0.05, 0.0, -1.0])), on, elbow=(-0.80, -0.62, 0.10))
    hands(body, "flat", "Right", on)
    # The other one turns its palm out with the shoulders.
    wrist = body.at("LeftHand")
    body.reach("Left", wrist + shrugs[:, None] * [0.05, 0.10, 0.12], elbow=(0.55, -0.7, -0.45))
    body.hand("Left", points=unit(np.array([0.35, -0.45, 0.80])), palm=unit(np.array([-0.15, 0.85, 0.50])), share=0.8 * shrugs)
    hands(body, "open", "Left", shrugs)
    looks(body, curve((0, 0), (0.85, 5), (1.5, 5), (2.2, 0), (seconds, 0)), curve((0, 0), (0.85, -17), (1.5, -17), (2.25, 3), (2.8, 3), (seconds, 0)))
    return Act(body, marks=[("lies", 0.80), ("shrugs", 2.35)])


def meets(body, calm, seconds):
    """The right hand of a handshake: see deal.py. It is for both of them."""
    count = body.count
    there = ramp(count, (0, 0), (0.10, 0), (deal.MEETS, 1), (deal.PARTS + 0.04, 1), (seconds - 0.12, 0), (99, 0))
    # Down, forward and in, with the thumb up all the way.
    body.touch(
        "Right", deal.clasped(count) + (1 - there)[:, None] * [-0.04, 0.0, -0.05], unit(np.array([0.13, -0.10, 1.0])), unit(np.array([1.0, 0.10, -0.10])),
        there, elbow=(-0.45, -0.95, -0.40), along=0.086, out=0.014,
    )
    hands(body, "flat", "Right", 0.7 * ramp(count, (0, 0), (0.2, 0), (0.6, 1), (deal.MEETS, 1), (deal.MEETS + 0.2, 0), (99, 0)))
    hands(body, "cup", "Right", deal.holds(count))


@act
def deals(_):
    """He shakes hands with somebody 0.94 m ahead who does the same, and laughs."""
    seconds = deal.LASTS
    body, _ = stands(seconds)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    leaning(
        body, curve((0, 0), (deal.MEETS, 11), (deal.PARTS, 10), (seconds, 0)), curve((0, 0), (deal.MEETS, -5.5), (1.5, -4.5), (deal.PARTS, -4), (seconds, 0)),
    )
    meets(body, body.copy(), seconds)
    looks(body, 0 * np.arange(count), curve((0, 0), (0.55, -13), (0.90, -9), (1.35, 1), (1.8, 4), (seconds, 0)))
    return Act(body, marks=[("meets", deal.MEETS), *(("shakes", it) for it in deal.SHAKES), ("parts", deal.PARTS)])


@act
def pockets(_):
    """He takes money from somebody 0.94 m ahead, weighs it in his hand without counting it, and puts
    it into the pocket of his trousers."""
    seconds = 5.2
    body, _ = stands(seconds)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    leans = ramp(count, (0, 0), (0.75, 0), (deal.OFFERS, 1), (deal.ALONE, 1), (2.7, 0), (99, 0))
    leaning(body, 9.0 * leans, -4.5 * leans)
    calm = body.copy()
    # Seen from him the money is on the other side, and comes to him by its other end. His palm is
    # below it and looks up.
    spot, face = deal.GIVEN * [-1, 1, -1] + [0, 0, deal.APART], deal.FACE * [-1, 1, -1]
    way = deal.WAY
    face = unit(face - way * (face @ way))
    end = spot - way * (deal.ALONG + 0.035) - face * deal.ABOVE
    weighs = end + [-0.03, 0.055, -0.115]
    beat = lambda at: [(at, weighs + [0, 0.022, 0], way, face), (at + 0.15, weighs + [0, -0.006, 0], way, face)]
    wrist, points, palm = along(
        calm, "Right", count, (0,), (0.62,), (deal.OFFERS, end + [0, -0.030, -0.060], way, face), (deal.TAKES, end, way, face), (deal.ALONE, end + [0, 0.004, -0.012], way, face),
        (2.35, weighs, way, face), *beat(2.60), *beat(2.95), (3.35, weighs, way, face), (4.25,), (99,),
    )
    body.reach("Right", wrist, elbow=(-0.50, -0.90, -0.35))
    body.hand("Right", points=points, palm=palm)
    pocketed(body, "Right", ramp(count, (0, 0), (3.40, 0), (4.10, 1), (4.35, 1), (4.95, 0), (99, 0)), deep=0.045)
    has = ramp(count, (0, 0), (deal.TAKES - 0.06, 0), (deal.TAKES + 0.10, 1), (4.25, 1), (4.45, 0), (99, 0))
    hands(body, "open", "Right", ramp(count, (0, 0), (0.9, 0), (1.3, 1), (99, 1)) * (1 - has) * ramp(count, (0, 1), (4.2, 1), (4.6, 0), (99, 0)))
    hands(body, "pinch", "Right", 0.9 * has)
    # Only for a moment does he look at it. Then he believes it.
    looks(body, curve((0, 0), (3.5, 0), (4.0, -5), (seconds, 0)), curve((0, 0), (0.8, -4), (1.35, -20), (2.0, -21), (2.5, -23), (2.95, -20), (3.35, 1), (seconds, 0)))
    return Act(body, marks=[("takes", deal.TAKES), ("has", deal.ALONE), ("weighs", 2.75), ("stows", 4.25)], holds=[deal.money(body.rig, body, (deal.TAKES, 4.25), other=True)])
