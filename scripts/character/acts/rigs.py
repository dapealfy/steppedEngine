"""The two skeletons that acts are made for: `rafael`, the player's character, and `crowd`,
the men in the streets. Both have the same names for their large bones, look along z with y
up and x to their left, and stand with their arms down. Only their fingers differ."""

import json
import struct
import sys
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "scripts" / "character"))
sys.dont_write_bytecode = True

from glb import Skeleton  # noqa: E402
from turns import X, Y, Z, about, back, chain, mul, of_axes, rot, unit, yaw  # noqa: E402

SIDES = (("Left", 1.0), ("Right", -1.0))
FINGERS = ("Index", "Middle", "Ring", "Pinky")


def frame(along, across):
    """The turn that takes x to `along`, and y as far towards `across` as that allows."""
    x = unit(np.asarray(along, float))
    y = np.asarray(across, float)
    y = unit(y - x * (y * x).sum(-1, keepdims=True))
    return of_axes(x, y, np.cross(x, y))


def index_of(path):
    """What is written at the end of a pack of the library, and where its blocks are."""
    with open(path, "rb") as file:
        file.seek(-8, 2)
        end = file.tell()
        length = struct.unpack("<Q", file.read(8))[0]
        file.seek(end - length)
        return json.loads(file.read(length))


@dataclass(frozen=True)
class Someone:
    """The body of one person in the crowd, as crates/assets/src/crowd/mix.rs has it: a man or a
    woman, how large and how heavy, and how high the shoes lift the feet."""

    sex: str
    size: float
    build: float
    lift: float


class Rig:
    """Bones, and where they are at rest. `turn` is how each one is turned then, which the
    game counts from for him and not for the crowd. `who` is whose body it is, if it is not the
    one that all men share."""

    def __init__(self, name, names, parents, turn, place, who=None):
        self.name, self.names, self.parents, self.who = name, names, parents, who
        self.index = {it: bone for bone, it in enumerate(names)}
        self.turn, self.place = np.asarray(turn, float), np.asarray(place, float)
        self.offset = np.array([self.place[b] - (self.place[p] if p >= 0 else 0) for b, p in enumerate(parents)])
        at, long = self.at, lambda a, b: float(np.linalg.norm(self.at(b) - self.at(a)))
        self.thigh, self.shin = long("LeftUpLeg", "LeftLeg"), long("LeftLeg", "LeftFoot")
        self.upper, self.fore = long("LeftArm", "LeftForeArm"), long("LeftForeArm", "LeftHand")
        self.leg, self.arm = self.thigh + self.shin, self.upper + self.fore
        self.ankle = float(at("LeftFoot")[1])
        self.half = float(at("LeftUpLeg")[0])
        self.heel, self.ball = np.array([0, -self.ankle, -0.055]), np.array([0, -self.ankle, 0.148])
        # How each hand lies at rest: where its fingers point, and where its palm looks.
        self.points, self.palm, self.hands, self.hinge, self.toes = {}, {}, {}, {}, {}
        for side, left in SIDES:
            knuckles = at(side + ("HandMiddle1" if self.fine else "Fingers"))
            self.points[side] = unit(knuckles - at(side + "Hand"))
            if self.fine:
                across = np.cross(at(side + "HandIndex1") - at(side + "Hand"), at(side + "HandPinky1") - at(side + "Hand"))
                palm = unit(across) * (-1.0 if across[0] * left > 0 else 1.0)
            else:
                palm = np.array([-left, 0.0, 0.0])
            self.palm[side] = unit(palm - self.points[side] * (palm @ self.points[side]))
            self.hands[side] = frame(self.points[side], self.palm[side])
            along = unit(at(side + "ForeArm") - at(side + "Arm"))
            self.hinge[side] = unit(-X - along * (-X @ along))
            foot = at(side + "ToeBase") - at(side + "Foot")
            self.toes[side] = float(yaw(foot))
        self.knuckle = long("LeftHand", "LeftHandMiddle1" if self.fine else "LeftFingers")

    @property
    def fine(self):
        """Whether every finger has bones of its own."""
        return "LeftHandIndex1" in self.index

    def at(self, name):
        return self.place[self.index[name]]

    def way(self, start, end):
        return self.at(end) - self.at(start)

    def fingers(self, side, bend, spread=0.0, thumb=(0.25, 0.3, 0.3), across=0.35, lift=0.0):
        """How the fingers of a hand are turned against the hand, for each of their bones, as
        turns since rest. `bend` holds the angles of three joints for each finger, the index
        first, in degrees, or one row for all of them. `thumb` bends the thumb, `across` brings
        it in front of the palm, and `lift` takes it away from there again, to where it finds
        room outside of fingers that are closed."""
        bend = np.radians(np.asarray(bend, float))
        bend = np.tile(bend, (4, 1)) if bend.ndim == 1 else bend
        left, turns = (1.0 if side == "Left" else -1.0), {}
        palm = self.palm[side]
        if not self.fine:
            axis = np.array([0.0, 0.0, -left])
            turns[side + "Fingers"] = about(axis, np.array(bend[:, 0].mean()))
            turns[side + "Tips"] = mul(turns[side + "Fingers"], about(axis, np.array(0.6 * (bend[:, 1] + bend[:, 2]).mean())))
            return turns
        for number, finger in enumerate(FINGERS):
            whole = about(palm, np.radians(np.array(spread * (1.5 - number) * left)))
            for joint in (1, 2, 3):
                a, b = (f"{side}Hand{finger}{min(joint, 2) + it}" for it in (0, 1))
                axis = unit(np.cross(self.way(a, b), palm))
                whole = mul(whole, about(axis, bend[number, joint - 1]))
                turns[f"{side}Hand{finger}{joint}"] = whole
        name = side + "HandThumb"
        toward = self.way(name + "1", side + "HandMiddle1") + 0.02 * palm
        axis = unit(np.cross(self.way(name + "2", name + "3"), toward))
        # Before it bends it comes around, in front of the palm.
        whole = about(self.points[side], np.array(across * -left))
        whole = mul(about(unit(np.cross(self.points[side], palm)), np.array(lift)), whole)
        for joint in (1, 2, 3):
            whole = mul(whole, about(axis, np.array(thumb[joint - 1], float)))
            turns[f"{name}{joint}"] = whole
        return turns


def rafael():
    bones = Skeleton(ROOT / "assets" / "people" / "kupang.glb")
    return Rig("rafael", bones.names, bones.parents, bones.turn, bones.place)


@lru_cache(None)
def crowd(who=None):
    """The body that all men share. The game makes it larger or smaller for each of them, and
    only turns the bones as an act says. So an act in which hands meet a table, or each other on
    a broad body, is made for the body of whoever does it, which is `who`."""
    pack = ROOT / "assets" / "library" / "npcs.pack"
    if pack.is_file():
        bodies = index_of(pack)["about"]["wardrobe"]["bodies"]
        bones = bodies[1 if who and who.sex == "female" else 0]["bones"]
    elif who and who.sex == "female":
        raise FileNotFoundError(f"{pack}, which knows the bodies of women")
    else:
        # The acts that are there already hang on the bones of the men.
        men = Skeleton(ROOT / "assets" / "people" / "acts" / "crowd.glb")
        above = [None if it < 0 else it for it in men.parents]
        bones = [dict(name=it, at=at, parent=on) for it, at, on in zip(men.names, men.place, above)]
    still = np.tile([0.0, 0, 0, 1], (len(bones), 1))
    place = np.array([it["at"] for it in bones], float)
    if who:
        place = place * who.size + who.lift * Y
    return Rig(
        "crowd", [it["name"] for it in bones], [-1 if it["parent"] is None else it["parent"] for it in bones], still, place,
        who,
    )


__all__ = [
    "SIDES", "Someone", "X", "Y", "Z", "Rig", "about", "back", "chain", "crowd", "frame", "mul", "rafael", "rot", "unit",
]
