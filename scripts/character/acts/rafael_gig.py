"""What Rafael does for the first night in the old cinema, while the player has him: he brushes a
poster onto a wall, and he pulls the cord of a generator."""

import numpy as np

import rigs
from act import Act, held
from craft import flowing, ramp
from hands import hands
from puppet import along, facing
from rafael_acts import act
from rigs import SIDES, mul, unit
from stock import for_long, standing
from turns import mixed

# The wall is so far ahead of him, and the middle of the poster so high. His wrist stays so far
# in front of the wall: the bristles reach the rest of the way.
WALL, POSTER, BRISTLES = 0.62, 1.45, 0.20
# The handle of the cord: to his left, how high, and ahead of him. He has it from one second to
# another, and it is as far out as it goes at the third.
HANDLE = np.array([-0.12, 0.60, 0.56])
GRIPS, PULLS, OUT, BACK = 0.46, 0.60, 0.92, 1.46


def bent(body, down, lean, turn=0.0, sink=0.26, ahead=0.07):
    """He goes down in his knees and leans forward over feet that stay where they are: `down` is
    how far, from 0 to 1, `lean` his chest in degrees, and `turn` how far that turns to the left."""
    feet = tuple((body.at(side + "Foot")[0], body[side + "Foot"].copy()) for side, _ in SIDES)
    body.hips = body.hips + down[:, None] * [0.0, -sink, ahead]
    pelvis = mul(facing(0.3 * np.asarray(turn), 0.35 * lean), body["Hips"])
    chest = mul(facing(turn, lean), body["Spine2"])
    body.trunk(pelvis=pelvis, chest=chest)
    for (side, _), (place, sole) in zip(SIDES, feet):
        body.step(side, place, sole)
    body.down = np.ones((body.count, 2), bool)


def looks(body, turn, down):
    head = mul(facing(turn, down), body["Spine2"])
    body.put("Neck", mixed(body["Spine2"], head, 0.5), 0.9)
    body.put("Head", head, 0.9)


@act
def pastes(rig):
    """He brushes paste over a poster on a wall 0.62 m ahead of him, once down its middle and once
    across, with a wide brush in his right hand, and looks at it. He has the brush himself."""
    seconds = 2.4
    body = for_long(standing(rig), seconds)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    there = ramp(count, (0, 0), (0.10, 0), (0.55, 1), (1.80, 1), (seconds - 0.1, 0), (99, 0))
    bent(body, 0.0 * there, 5.0 * there, curve((0, 0), (0.6, -6), (1.2, -3), (1.6, 7), (seconds, 0)))
    hands(body, "loose")
    calm = body.copy()
    plane = WALL - BRISTLES
    # The bristles lie along his fingers, which point at the wall and a little up, palm down.
    points, palm = unit(np.array([0.0, 0.30, 0.95])), unit(np.array([0.0, -0.95, 0.30]))
    across, aside = unit(np.array([0.45, 0.20, 0.87])), unit(np.array([-0.25, -0.93, 0.27]))
    spot = lambda x, y: np.array([x, y, plane])
    wrist, points, palm = along(
        calm, "Right", count, (0,), (0.15,),
        (0.58, spot(-0.07, POSTER + 0.20), points, palm), (0.98, spot(-0.07, POSTER - 0.24), points, palm),
        (1.22, spot(-0.20, POSTER + 0.02), across, aside), (1.56, spot(0.08, POSTER + 0.02), across, aside), (1.74, spot(0.06, POSTER - 0.02), across, aside),
        (seconds - 0.12,), (99,),
    )
    body.reach("Right", wrist, elbow=(-0.55, -0.80, -0.25))
    body.hand("Right", points=points, palm=palm)
    hands(body, "grasp", "Right")
    looks(body, curve((0, 0), (0.6, 3), (1.3, 6), (1.6, -4), (seconds, 0)), curve((0, 2), (0.55, -2), (0.98, 12), (1.3, 4), (1.75, 4), (seconds, 2)))
    brush = held(rig, "brush", "Right", (0.084, 0.225, 0.02), along=0.095, out=0.030, turned=np.pi)
    return Act(body, marks=[("down", 0.58), ("across", 1.22), ("done", 1.74)], holds=[brush])


@act
def yanks(rig):
    """He bends down to a generator whose side is 0.67 m ahead of him, takes the handle of its cord
    with his right hand, pulls it up and back along his side with his whole body, and lets it run
    back in."""
    seconds = 2.0
    body = for_long(standing(rig), seconds)
    count = body.count
    curve = lambda *corners: flowing(count, *corners, (99, corners[-1][1]))
    down = curve((0, 0), (0.05, 0), (GRIPS, 1), (PULLS, 1.0), (OUT, 0.42), (1.12, 0.5), (BACK, 0.9), (1.60, 0.85), (seconds - 0.04, 0), (seconds, 0))
    turn = curve((0, 0), (GRIPS, 10), (PULLS, 12), (OUT, -18), (1.12, -14), (BACK, 9), (seconds, 0))
    bent(body, down, 45.0 * down, turn)
    hands(body, "loose")
    calm = body.copy()
    grips, palm = unit(np.array([0.0, -0.75, 0.66])), unit(np.array([0.0, -0.66, -0.75]))
    high, back = unit(np.array([0.0, -0.30, 0.95])), unit(np.array([0.0, -0.95, -0.30]))
    pulled = np.array([-0.33, 1.02, 0.02])
    wrist, points, palm = along(
        calm, "Right", count, (0,), (0.10,), (GRIPS, HANDLE, grips, palm), (PULLS, HANDLE, grips, palm), (OUT, pulled, high, back),
        (1.04, pulled + [0.0, 0.0, 0.03], high, back), (BACK, HANDLE + [0.0, 0.02, 0.0], grips, palm), (1.58, HANDLE, grips, palm), (seconds - 0.08,), (99,),
    )
    body.reach("Right", wrist, elbow=(-0.40, -0.25, -0.90))
    body.hand("Right", points=points, palm=palm)
    hands(body, "fist", "Right", ramp(count, (0, 0), (GRIPS - 0.14, 0), (GRIPS, 1), (1.58, 1), (1.72, 0), (99, 0)))
    # His other hand steadies him on his knee.
    knee = body.at("LeftLeg")
    rests = ramp(count, (0, 0), (0.12, 0), (GRIPS, 1), (1.6, 1), (seconds - 0.05, 0), (99, 0)) * np.clip(down * 1.4, 0, 1)
    body.reach("Left", knee + [0.03, 0.09, 0.06], rests, elbow=(0.85, -0.30, -0.40))
    hands(body, "rests", "Left", rests)
    looks(body, 0.0 * down, 14.0 * down)
    return Act(body, marks=[("grips", GRIPS), ("pulls", PULLS), ("out", OUT), ("back", BACK)])
