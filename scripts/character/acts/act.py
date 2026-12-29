"""One thing that an actor does, ready to be written."""

from dataclasses import dataclass, field

import numpy as np

from body import RATE, STILL, Body
from craft import mended, treads
from joints import eased
from puppet import above
from rigs import back, mul, rot, unit
from turns import of_axes


@dataclass
class Held:
    """Something in a hand: which bone it hangs on, and how it lies there while the bones
    are at rest. Its own frame has its middle at 0, y up along it, and z out of its face."""

    name: str
    bone: str
    turn: np.ndarray
    place: np.ndarray
    # How wide, high and thick it is.
    size: tuple
    # From when until when it is there.
    seconds: tuple = (0.0, 1e6)

    def now(self, body, moment):
        """How it is turned and where it is at a moment."""
        rig, bone = body.rig, body.rig.index[self.bone]
        turn = body.turns[moment, bone]
        place = body.at(self.bone)[moment] + rot(turn, self.place - rig.place[bone])
        return mul(turn, self.turn), place

    def hand(self, rig, middle, up, face):
        """How the hand is when the thing is there, points `up` and turns its `face`: where its
        wrist is, where it points and where its palm looks."""
        up = unit(np.asarray(up, float))
        face = np.asarray(face, float)
        face = unit(face - up * (face @ up))
        turn, side = mul(of_axes(np.cross(up, face), up, face), back(self.turn)), self.bone.replace("Hand", "")
        return np.asarray(middle, float) - rot(turn, self.place - rig.at(self.bone)), rot(turn, rig.points[side]), rot(turn, rig.palm[side])

    def bring(self, body, middle, up, face, share=1.0, elbow=None):
        """Moves the hand so that the thing is there, points `up` and turns its `face`."""
        up, face = (np.broadcast_to(np.asarray(it, float), (body.count, 3)) for it in (up, face))
        up = unit(up)
        face = unit(face - up * (face * up).sum(-1, keepdims=True))
        hand = mul(of_axes(np.cross(up, face), up, face), back(self.turn))
        side = self.bone.replace("Hand", "")
        wrist = middle - rot(hand, self.place - body.rig.at(self.bone))
        body.reach(side, wrist, share, elbow)
        body.put(self.bone, hand, share)
        body.roll(side)


def attached(rig, name, bone, body, moment, turn, place, size, seconds=(0.0, 1e6)):
    """Something that goes along with a bone, given how it is turned and where it is at one
    moment of a movement."""
    undo = back(body.turns[moment, rig.index[bone]])
    at_rest = rig.at(bone) + rot(undo, np.asarray(place, float) - body.at(bone)[moment])
    return Held(name, bone, unit(mul(undo, turn)), at_rest, size, seconds)


def lying(rig, name, body, place, size, first, last, bone="LeftFoot", at=0.0, turn=STILL):
    """Something that lies on a table or a board from one second to another. It goes along with a
    foot, which stands still, or with the hand that pushes it, as that is at the second `at`."""
    return attached(rig, name, bone, body, round(at * RATE), turn, place, size, (first, last))


def phone(rig, side="Right"):
    """A phone in the palm as the game puts one there, see `phone_in_hand` in crowd/hand.rs:
    slanted towards the thumb, with its glass outwards."""
    left = 1.0 if side == "Left" else -1.0
    wrist = rig.at(side + "Hand")
    fingers = unit(rig.at(side + ("HandMiddle1" if rig.fine else "Fingers")) - wrist)
    if rig.fine:
        across = rig.at(side + "HandThumb1") - wrist
        across = unit(across - fingers * (across @ fingers))
    else:
        across = np.cross(rig.palm[side], fingers) * left
    out = np.cross(fingers, across) * left
    up = fingers * 0.81 + across * 0.58
    middle = wrist + fingers * (rig.knuckle + 0.006) + across * 0.010 + out * 0.027
    return Held("phone", side + "Hand", unit(of_axes(np.cross(up, out), up, out)), middle, (0.074, 0.152, 0.008))


def held(rig, name, side, size, along=0.0, out=0.0, aside=0.0, turned=0.0, faces=1.0):
    """Puts something into a hand: its middle so far from the wrist along the fingers, out
    of the palm and towards the thumb. It points along the fingers, or is `turned` towards
    the thumb by so many radians, and its face looks out of the palm, or into it."""
    left = 1.0 if side == "Left" else -1.0
    points, palm = rig.points[side], rig.palm[side]
    thumb = np.cross(palm, points) * left
    up = points * np.cos(turned) + thumb * np.sin(turned)
    face = palm * faces
    place = rig.at(side + "Hand") + points * along + palm * out + thumb * aside
    return Held(name, side + "Hand", of_axes(np.cross(up, face), up, face), place, size)


def gripped(rig, name, side, up, face, at, size):
    """How something lies in a hand, told in the axes of the hand: along it, towards the thumb and
    out of the palm. Its y points along `up`, its front looks along `face`, and `at` is where its
    origin is, seen from the wrist."""
    along, out = rig.points[side], rig.palm[side]
    axes = np.stack([along, np.cross(out, along) * (1.0 if side == "Left" else -1.0), out])
    up, face, at = (np.asarray(it, float) @ axes for it in (up, face, at))
    up = unit(up)
    face = unit(face - up * (face @ up))
    return Held(name, side + "Hand", of_axes(np.cross(up, face), up, face), rig.at(side + "Hand") + at, size)


@dataclass
class Act:
    body: Body
    circle: bool = False
    # Moments on which something else hangs: a name and a second.
    marks: list = field(default_factory=list)
    # Where the ground is that they are seen from, and how far it is turned to the left.
    way: tuple = None
    down: np.ndarray = None
    holds: list = field(default_factory=list)
    name: str = ""
    # Whether it has blows in it, which may stop a bone at once.
    rough: bool = False

    def __post_init__(self):
        count = self.body.count
        down = getattr(self.body, "down", None)
        if not self.rough:
            mended(self.body, self.circle)
            # Soles give way by as much as they do when he just stands. Those of a body of
            # somebody's own already stand on the ground.
            above(self.body, feet=("Left", "Right"), sink=0.006 if self.body.rig.who else 0.026)
        if self.way is None:
            self.way = np.zeros((count, 3)), np.zeros(count)
        if self.down is None:
            self.down = treads(self.body) if down is None else down
        assert len(self.down) == count, "the treads don't fit"
        # No elbow, no knee and no ankle is where no joint could have it.
        eased(self.body, self.circle, self.down)
        for name, second in self.marks:
            assert 0 <= round(second * RATE) < count, name
