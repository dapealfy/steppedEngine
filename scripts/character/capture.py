"""Carries what people did in front of cameras over to a character:

    python3 -I scripts/character/capture.py assets/people/kupang.glb assets/downloads/moves

writes kupang-moves.glb beside him. It needs numpy, and none of Blender. The recordings
are fetched by scripts/fetch-moves.py.

His legs are longer than those of most performers, so their paths grow with them, and
everything gets slower as it does for bigger bodies. Feet that stood still stand still
again, his own way of holding himself is added, and he keeps what makes it human: when
the weight moves, how the chest answers the hips, how somebody brakes before they turn.

Every take holds, 60 times a second, where he is over the ground and which way he faces
(the node "Way"), and how all bones are turned. Beside that it says what it is good for
and when each foot is down.
"""

import sys
from multiprocessing import Pool
from pathlib import Path
from types import SimpleNamespace

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from glb import Glb, Skeleton  # noqa: E402
from recordings import RATE, Performer, Recording  # noqa: E402
from turns import (  # noqa: E402
    X, Y, Z, about, angle_about, back, between, chain, ease, hanging, mixed, mul, pitch, rot, soft, steady, twist_of, unit, yaw,
)

SIDES = (("Left", 1.0), ("Right", -1.0))
# How much further a heel may lift than it did, in radians.
HEELS_UP = 0.6
# How far the hips are ahead of the ankles while somebody just stands, in metres.
WEIGHT = 0.03
# A leg is never quite straight. The hips are seen a little too low for that, usually by so
# many metres, and so much of it is put right for whoever goes.
STRAIGHT = 0.998
# How far ahead of the leg a knee is at least while somebody stands, in metres.
KNEES = 0.03
LOW, RISES = 0.028, 0.85

# How he holds himself, in degrees and metres.
MANNER = dict(
    # Broad backs hold the arms away from the body, and the forearms hang down again.
    arms=8.0, forearms=1.5,
    # The chest leans forward a little more than most people's.
    chest=4.0,
    # How far the palms are turned to the thighs, and how far to his back they look then.
    palms=0.8, palms_back=28.0,
    # How much of the bending of the wrists is left while the arms hang.
    wrists=0.35,
    # How much further out the feet are, and how far their toes point outwards.
    apart=0.0, toes=5.0,
    # How much of the looking around is left.
    gaze=1.0,
    fingers="loose",
)
# How the fingers are bent: each at three joints, and how far they are spread.
FINGERS = dict(
    loose=(-3, [(22, 34, 18), (30, 40, 20), (36, 44, 22), (40, 46, 22)], (12, 14, 16)),
    runs=(-4, [(38, 56, 30), (44, 60, 32), (48, 62, 32), (50, 62, 32)], (20, 24, 28)),
)

# Metres a second. Match `WALK` and `RUN` in person.rs.
WALK, RUN = 1.45, 4.8


def take(kind, name, start=0.0, end=None, faster=1.0, longer=1.0, circle=False, **manner):
    return SimpleNamespace(kind=kind, name=name, start=start, end=end, faster=faster, longer=longer, circle=circle, manner=manner)


# By how much each foot of a performer has to go outwards. Some walk as if on a rope, and
# some stood with their feet together; he has 17 cm between his when he walks, and 12 when
# he runs.
WALKED = {"16": 0.047, "39": 0.015, "47": 0.02, "81": 0.075, "82": 0.057, "104": 0.003, "143": 0.025, "69": 0.03}
RAN = {"09": 0.035, "35": 0.02, "49": 0.03, "118": 0.02, "128": 0.01, "143": 0.01}
STOOD = {"40": 0.075, "41": 0.075, "81": 0.05}


def walk(name, start=0.0, end=None, faster=1.0, longer=1.0, **more):
    apart = WALKED[name.split("_")[0]]
    return take("go", name, start, end, faster, longer, gaze=0.6, apart=apart, **more)


def run(name, start=0.0, end=None, faster=1.0, longer=1.0, **more):
    apart = RAN.get(name.split("_")[0], 0.0)
    return take("go", name, start, end, faster, longer, gaze=0.6, apart=apart, fingers="runs", **more)


def leap(name, start, end=None, faster=1.0, longer=1.0, **more):
    apart = RAN.get(name.split("_")[0], 0.0)
    return take("leap", name, start, end, faster, longer, gaze=0.6, apart=apart, fingers="runs", **more)


def stand(name, start, end, faster=1.0, **more):
    return take("stand", name, start, end, faster, apart=STOOD.get(name.split("_")[0], 0.034), **more)


def circle(name, start, end, faster, longer, **more):
    """Steps that go round and round: from one landing of a foot to a later one of the same."""
    made = run if more.pop("runs", False) else walk
    return made(name, start, end, faster, longer, circle=True, **more)


# Recording, from where to where in seconds, how much faster, and how much longer the steps.
TAKES = [
    # Walking straight on, at 1.45 m/s.
    circle("81_01", 7.4, 8.6, 1.06, 1.05),
    circle("16_15", 1.1, 3.4, 1.15, 1.15),
    circle("143_32", 1.9, 3.1, 1.10, 1.10),
    # Setting off, stopping and turning at a walk.
    walk("81_01", 5.4, None, 1.10, 1.05),
    walk("81_18", 5.0, None, 1.10, 1.05),
    walk("82_08", 7.6, None, 1.20, 1.15),
    walk("143_32", 0.0, None, 1.15, 1.10),
    walk("143_29", 0.0, None, 1.25, 1.20),
    walk("143_38", 0.0, None, 1.20, 1.17),
    walk("39_11", 0.0, None, 1.15, 1.10),
    walk("16_17", 0.0, None, 1.20, 1.15),
    walk("16_18", 0.0, None, 1.20, 1.15),
    walk("16_19", 0.0, None, 1.20, 1.15),
    walk("16_20", 0.0, None, 1.20, 1.15),
    walk("16_33", 0.0, None, 1.08, 1.05),
    walk("16_34", 0.0, None, 1.08, 1.05),
    walk("47_01", 0.0, None, 1.20, 1.15),
    walk("104_39", 0.0, None, 1.25, 1.20),
    # Running straight on, at 4.8 m/s, and slower.
    circle("09_01", 0.35, 1.10, 1.12, 1.20, runs=True),
    circle("143_01", 0.86, 1.56, 1.15, 1.15, runs=True),
    circle("35_17", 0.28, 1.03, 1.08, 1.05, runs=True),
    run("128_03", 0.0, None, 1.10, 1.09),
    run("127_06", 0.0, None, 1.06, 1.05),
    run("09_01", 0.0, None, 1.12, 1.18),
    run("16_55", 0.0, None, 1.06, 1.05),
    # Setting off at a run.
    run("127_03", 0.0, None, 1.05, 1.04),
    run("127_04", 0.0, None, 1.05, 1.04),
    run("104_53", 0.0, None, 1.12, 1.08),
    run("104_54", 0.0, None, 1.08, 1.05),
    run("104_55", 0.15, 3.1, 1.12, 1.08),
    run("104_08", 0.0, None, 1.10, 1.10),
    run("143_03", 0.0, None, 1.20, 1.10),
    # Stopping.
    run("104_56", 0.0, None, 1.05),
    run("104_57", 0.0, None, 1.08, 1.05),
    run("104_10", 0.0, None, 1.10, 1.05),
    run("16_57", 0.0, None, 1.15, 1.08),
    run("16_08", 0.0, None, 1.15, 1.08),
    run("127_05", 0.0, None, 1.05),
    run("143_02", 0.0, None, 1.25, 1.15),
    # Turning.
    run("143_42", 0.0, None, 1.30, 1.15),
    run("143_04", 0.0, None, 1.25, 1.15),
    run("139_12", 0.0, None, 1.25, 1.15),
    run("16_41", 0.0, None, 1.20, 1.12),
    run("16_42", 0.0, None, 1.20, 1.12),
    run("16_43", 0.0, None, 1.20, 1.12),
    run("16_44", 0.0, None, 1.20, 1.12),
    run("16_51", 0.0, None, 1.15, 1.10),
    run("16_52", 0.0, None, 1.15, 1.10),
    run("16_53", 0.0, None, 1.15, 1.10),
    run("16_54", 0.0, None, 1.15, 1.10),
    run("127_09", 0.0, None, 1.12, 1.08),
    run("127_11", 0.0, None, 1.12, 1.08),
    run("127_15", 0.0, None, 1.12, 1.08),
    run("127_17", 0.0, None, 1.10, 1.05),
    run("127_18", 0.0, None, 1.10, 1.05),
    run("127_19", 0.0, None, 1.10, 1.05),
    run("127_20", 0.0, None, 1.10, 1.05),
    # Jumping: on the spot, ahead, and out of a run.
    leap("16_03", 0.9, 3.2),
    leap("16_05", 0.65, 2.5),
    leap("118_20", 1.55, 3.9),
    leap("127_21", 0.1, 2.3, 1.05, 1.05),
    leap("127_22", 0.1, 2.3, 1.05, 1.05),
    leap("127_25", 0.1, None, 1.05, 1.10),
    leap("127_26", 0.1, None, 1.05, 1.10),
    # The same with small strides, for somebody who only walks.
    leap("127_21", 0.1, 2.3, 1.0, 0.5),
    leap("127_22", 0.1, 2.3, 1.0, 0.5),
    # Standing.
    stand("82_08", 0.1, 7.6),
    stand("139_02", 0.2, 12.5),
    stand("41_11", 0.4, 2.6),
]


class Character:
    """Whom the moves are for."""

    # Which joint of a recording moves each of his bones.
    BONES = ("Arm", "ForeArm", "Hand", "UpLeg", "Leg", "Foot")

    def __init__(self, path):
        self.bones = bones = Skeleton(path)
        self.thigh = np.mean([np.linalg.norm(bones.way(side + "UpLeg", side + "Leg")) for side, _ in SIDES])
        self.shin = np.mean([np.linalg.norm(bones.way(side + "Leg", side + "Foot")) for side, _ in SIDES])
        # How high the ankle is above the sole, and two places on that, away from the ankle.
        self.ankle = bones.at("LeftFoot")[1]
        self.heel, self.ball = np.array([0, -self.ankle, -0.055]), np.array([0, -self.ankle, 0.148])
        self.palms = {}
        for side, left in SIDES:
            across = np.cross(bones.way(side + "Hand", side + "HandIndex1"), bones.way(side + "Hand", side + "HandPinky1"))
            # Towards the thighs, for arms that hang.
            self.palms[side] = unit(across) * (-1.0 if (across @ X) * left > 0 else 1.0)
        self.hands = {name: self.bent_fingers(*how) for name, how in FINGERS.items()}

    def bent_fingers(self, spread, bends, thumb):
        """The turns of all bones at rest, but for the fingers."""
        bones, turns = self.bones, self.bones.turns.copy()

        def bend(name, turn):
            bone = bones.index[name]
            turns[bone] = chain(back(bones.turn[bones.parents[bone]]), turn, bones.turn[bone])

        for side, left in SIDES:
            palm = self.palms[side]
            for number, finger in enumerate(("Index", "Middle", "Ring", "Pinky")):
                name = f"{side}Hand{finger}"
                for joint in (1, 2, 3):
                    way = bones.way(name + str(min(joint, 2)), name + str(min(joint, 2) + 1))
                    turn = about(unit(np.cross(way, palm)), np.radians(bends[number][joint - 1]))
                    if joint == 1:
                        turn = mul(about(palm, np.radians(spread * (1.5 - number) * left)), turn)
                    bend(name + str(joint), turn)
            name = side + "HandThumb"
            toward = bones.way(name + "1", side + "HandMiddle1") + 0.02 * palm
            axis = unit(np.cross(bones.way(name + "2", name + "3"), toward))
            for joint in (1, 2, 3):
                bend(name + str(joint), about(axis, np.radians(thumb[joint - 1])))
        return turns


def spans(mask):
    """Where a mask is set: from, and up to but without."""
    steps = np.diff(np.concatenate([[0], mask.astype(int), [0]]))
    return list(zip(np.nonzero(steps == 1)[0].tolist(), np.nonzero(steps == -1)[0].tolist()))


def tidy(mask, gap, least):
    """Without short gaps, and then without short pieces."""
    out = mask.copy()
    for start, end in spans(~out):
        if end - start <= gap and start > 0 and end < len(out):
            out[start:end] = True
    for start, end in spans(out):
        if end - start < least and start > 0 and end < len(out):
            out[start:end] = False
    return out


def level(v):
    return v * np.array([1.0, 0, 1])


class Fit:
    """One take, carried over."""

    def __init__(self, character, performer, seen, longer, manner, kind):
        self.character, self.seen, self.count = character, seen, len(seen.turns)
        self.manner = {**MANNER, **manner}
        self.kind, self.stands = kind, kind == "stand"
        self.grows = (character.thigh + character.shin) / seen.leg
        self.longer = longer
        bones = character.bones
        self.turn = np.zeros((self.count, len(bones.names), 4))
        self.trunk(performer)
        self.arms()
        self.legs(performer)
        self.settle()

    def set(self, bone, turn):
        """`turn` is how far a bone has turned since he was at rest."""
        self.turn[:, self.character.bones.index[bone]] = mul(turn, self.character.bones.turn[self.character.bones.index[bone]])

    def trunk(self, performer):
        seen, manner = self.seen, self.manner
        right = {
            part: mul(about(-Z, performer.body[part][1]), about(X, performer.body[part][0])) for part in Performer.BODY
        }
        self.hips = mul(seen.turn("Hips"), right["Hips"])
        self.chest = chain(seen.turn("Spine1"), right["Spine1"], about(X, np.radians(manner["chest"])))
        head = chain(seen.turn("Head"), right["Head"], about(X, np.radians(1.5)))
        ahead = np.unwrap(yaw(rot(self.hips, Z) + rot(self.chest, Z)))
        self.face = soft(ahead, 0.15 * RATE)
        head = mixed(about(Y, self.face), head, manner["gaze"])
        for bone, turn in dict(
            Hips=self.hips,
            Spine=mixed(self.hips, self.chest, 0.4),
            Spine1=mixed(self.hips, self.chest, 0.75),
            Spine2=self.chest,
            Neck=mixed(self.chest, head, 0.45),
            Head=head,
        ).items():
            self.set(bone, turn)

    def arms(self):
        seen, manner, bones = self.seen, self.manner, self.character.bones
        ahead, up = rot(self.chest, Z), rot(self.chest, Y)
        for side, left in SIDES:
            own = mul(back(seen.turn("Spine1")), seen.turn(side + "Shoulder"))
            self.set(side + "Shoulder", mul(self.chest, own))
            arm, fore, hand = (seen.turn(side + it) for it in ("Arm", "ForeArm", "FingerBase"))
            rest = lambda a, b: unit(seen.rest[seen.index[side + b]] - seen.rest[seen.index[side + a]])
            upper, lower = rest("Arm", "ForeArm"), rest("ForeArm", "Hand")
            hangs = ease((-(rot(arm, upper) * up).sum(-1) - 0.55) / 0.35)
            arm = mul(about(ahead, np.radians(manner["arms"]) * left * hangs), arm)
            closer = about(ahead, np.radians(manner["forearms"]) * left * hangs)
            fore, hand = mul(closer, fore), mul(closer, hand)
            # The forearm takes half of the turning of the hand.
            twist = twist_of(mul(back(fore), hand), lower)
            straight = mul(fore, about(lower, twist))
            fore = mul(fore, about(lower, 0.5 * twist))
            hand = mixed(hand, straight, hangs * (1 - manner["wrists"]))
            # From where they are at rest to where the T begins.
            lift = {
                bone: between(bones.way(side + bone, side + tip), out)
                for bone, tip, out in (("Arm", "ForeArm", upper), ("ForeArm", "Hand", lower), ("Hand", "HandMiddle1", lower))
            }
            inward = np.radians(manner["palms_back"])
            wanted = rot(self.chest, np.array([-left * np.cos(inward), 0, -np.sin(inward)]))
            along = rot(fore, lower)
            off = angle_about(along, rot(mul(hand, lift["Hand"]), self.character.palms[side]), wanted)
            off = np.clip(off, -1.9, 1.9) * hangs * manner["palms"]
            fore, hand = mul(about(along, 0.5 * off), fore), mul(about(along, off), hand)
            for bone, turn in (("Arm", arm), ("ForeArm", fore), ("Hand", hand)):
                self.set(side + bone, mul(turn, lift[bone]))

    def turn_since(self, bone):
        """How far a bone has turned since he was at rest."""
        index = self.character.bones.index[bone]
        return mul(self.turn[:, index], back(self.character.bones.turn[index]))

    def grown(self, places, low):
        """Everything grows from the ground with the length of the legs."""
        wide = self.grows * self.longer
        return np.stack([wide * places[:, 0], self.character.ankle + self.grows * (places[:, 1] - low), wide * places[:, 2]], 1)

    def legs(self, performer):
        seen, character, bones = self.seen, self.character, self.character.bones
        low = np.mean([it[2] for it in performer.feet.values()])
        self.middle = self.grown(0.5 * (seen.at("LeftUpLeg") + seen.at("RightUpLeg")), low)
        joints = {side: bones.at(side + "UpLeg") - bones.at("Hips") for side, _ in SIDES}
        at = self.middle - rot(self.hips, 0.5 * (joints["Left"] + joints["Right"]))
        self.pace = np.linalg.norm(np.gradient(soft(level(self.middle), 6), axis=0), axis=1) * RATE
        self.down = np.zeros((self.count, 2), bool)
        feet = {side: self.foot(side, left, *performer.feet[side]) for side, left in SIDES}
        longest = STRAIGHT * (character.thigh + character.shin)
        hips = {side: at + rot(self.hips, joints[side]) for side, _ in SIDES}
        slack = longest - np.maximum(*(np.linalg.norm(hips[side] - feet[side][0], axis=1) for side, _ in SIDES))
        at[:, 1] += np.median(slack) if self.stands else RISES * self.grows * (performer.low or LOW)
        if self.stands:
            # Many stand there as if they were about to go. Whoever has time has their
            # weight above their feet.
            ankles = 0.5 * (feet["Left"][0] + feet["Right"][0])
            ahead = rot(about(Y, self.face), Z)
            at += (WEIGHT - np.median(((self.middle - ankles) * ahead).sum(-1))) * ahead
        # Legs that are too short lift the heel of the foot that is left behind, and what
        # that doesn't help brings the hips down, smoothly.
        drop = np.zeros(self.count)
        for side, (ankle, turn) in feet.items():
            hip = at + rot(self.hips, joints[side])
            behind = (level(rot(turn, Z)) * (hip - ankle)).sum(-1) > 0
            low, high = np.zeros(self.count), np.full(self.count, HEELS_UP)
            ball = ankle + rot(turn, character.ball)
            lifted = lambda more: mul(turn, about(X, more))
            for _ in range(12):
                half = 0.5 * (low + high)
                far = np.linalg.norm(ball - rot(lifted(half), character.ball) - hip, axis=1) > longest
                low, high = np.where(far, half, low), np.where(far, high, half)
            far = np.linalg.norm(ankle - hip, axis=1) > longest
            more = soft(np.where(far & behind, high, 0), 1.5)
            feet[side] = (ball - rot(lifted(more), character.ball), lifted(more))
        for side, (ankle, _) in feet.items():
            hip = at + rot(self.hips, joints[side])
            across = np.linalg.norm(level(hip - ankle), axis=1)
            drop = np.maximum(drop, hip[:, 1] - ankle[:, 1] - np.sqrt(np.maximum(longest**2 - across**2, 0.2)))
        self.drop = drop.max()
        widest = np.max([np.roll(np.pad(drop, 4), it)[4:-4] for it in range(-3, 4)], axis=0)
        at[:, 1] -= soft(widest, 2.5)
        self.place = at
        self.ankles = {side: ankle for side, (ankle, _) in feet.items()}
        for side, (ankle, turn) in feet.items():
            hip = at + rot(self.hips, joints[side])
            thigh, shin = (np.linalg.norm(bones.way(side + a, side + b)) for a, b in (("UpLeg", "Leg"), ("Leg", "Foot")))
            away = np.linalg.norm(ankle - hip, axis=1, keepdims=True)
            way = (ankle - hip) / away
            away = np.clip(away, abs(thigh - shin) + 0.02, thigh + shin - 1e-4)
            # They point where the knee is, and for a straight leg where the thigh faces.
            aside = lambda it: it - way * (it * way).sum(-1, keepdims=True)
            knees = aside(seen.at(side + "Leg") - seen.at(side + "UpLeg")) + 0.1 * aside(rot(seen.turn(side + "UpLeg"), Z))
            # In 79_94 they are bent the wrong way: never behind where hips and foot face.
            ahead = unit(aside(rot(self.hips, Z) + rot(turn, Z)))
            behind = np.maximum(KNEES - (knees * ahead).sum(-1, keepdims=True), 0) if self.stands else 0
            knees = unit(knees + behind * ahead)
            hinge = np.cross(knees, way)
            along = (thigh**2 - shin**2 + away**2) / (2 * away)
            knee = hip + way * along + knees * np.sqrt(np.maximum(thigh**2 - along**2, 0))
            for bone, tip, now in (("UpLeg", "Leg", knee - hip), ("Leg", "Foot", hip + way * away - knee)):
                self.set(side + bone, mul(hanging(now, np.cross(now, hinge)), back(hanging(bones.way(side + bone, side + tip), Z))))
            self.set(side + "Foot", turn)
            # Toes stay flat while the heel lifts, and hang along in the air.
            high = (ankle + rot(turn, character.ball))[:, 1]
            lifted = np.clip(-pitch(rot(turn, Z)), 0.10, 1.05) - 0.10
            self.set(side + "ToeBase", mul(turn, about(X, -0.10 - soft(lifted * ease(1 - high / 0.05), 1.2))))

    def foot(self, side, left, back_, roll, low):
        """Where an ankle is and how the foot is turned. What touches the ground stays put."""
        seen, manner, character = self.seen, self.manner, self.character
        turn = chain(seen.turn(side + "Foot"), about(-Z, roll), about(X, back_))
        turn = mul(about(Y, np.radians(left * manner["toes"])), turn)
        out = unit(level(rot(self.hips, X)))
        ankle = self.grown(seen.at(side + "Foot"), low) + soft(out, 10) * left * manner["apart"]
        tilt = np.degrees(pitch(rot(turn, Z)))
        points = [ankle + rot(turn, it) for it in (character.heel, character.ball)]
        touches = np.zeros(self.count, bool)
        for point in points:
            speed = np.linalg.norm(np.gradient(point, axis=0), axis=1) * RATE
            touches |= (speed < 0.35 + 0.13 * self.pace) & (point[:, 1] < 0.045)
        touches = np.ones(self.count, bool) if self.stands else tidy(touches, 3, 4)
        shift = np.full((self.count, 3), np.nan)
        for start, end in spans(touches):
            # It stands where its ball is while the heel is down or lifts. Before that,
            # it comes down on the heel.
            flat = np.arange(start, end)
            flat = flat[tilt[start:end] < 4] if (tilt[start:end] < 4).any() else flat
            keep = level(np.median(points[1][flat], 0))
            now = turn[start:end]
            on_ball = keep - rot(now, character.ball)
            on_heel = keep + rot(about(Y, yaw(rot(now, Z))), character.heel - character.ball) - rot(now, character.heel)
            shift[start:end] = np.where(tilt[start:end, None] > 0, on_heel, on_ball) - ankle[start:end]
        for start, end in spans(np.isnan(shift[:, 0])):
            if start == 0 and end == self.count:
                shift[:] = 0
            elif start == 0 or end == self.count:
                shift[start:end] = shift[end] if start == 0 else shift[start - 1]
            else:
                share = ease((np.arange(start, end) - start + 1) / (end - start + 1))[:, None]
                shift[start:end] = shift[start - 1] * (1 - share) + shift[end] * share
        ankle = ankle + shift
        lowest = np.min([(ankle + rot(turn, it))[:, 1] for it in (character.heel, character.ball)], axis=0)
        ankle[:, 1] += np.maximum(0, -lowest)
        self.down[:, int(side == "Right")] = touches
        return ankle, turn

    def flight(self):
        """From when to when he is in the air for longest."""
        return max(spans(~self.down.any(1)), key=lambda it: it[1] - it[0])

    def settle(self):
        """Tells the way over the ground from what the body does on it."""
        bones = self.character.bones
        if self.stands:
            # Whoever stands is where their feet are.
            middle = np.median(0.5 * (self.ankles["Left"] + self.ankles["Right"]), 0)
            toes = [np.median(yaw(rot(self.turn_since(side + "Foot"), Z))) for side, _ in SIDES]
            ahead = np.mean(toes)
            self.way = np.tile(level(middle) + 0.04 * np.array([np.sin(ahead), 0, np.cos(ahead)]), (self.count, 1))
            self.face = np.full(self.count, ahead)
        else:
            self.way = level(soft(self.middle, 0.2 * RATE))
        self.air = self.flight() if self.kind == "leap" else None
        if self.air:
            # In the air he goes the way of everything that is thrown.
            since = np.clip(np.arange(self.count) - self.air[0], 0, self.air[1] - self.air[0]) / RATE
            self.way[:, 1] = 0.5 * 9.81 * since * ((self.air[1] - self.air[0]) / RATE - since)
        own = about(Y, -self.face)
        self.hips_at = rot(own, self.place - self.way)
        turns = np.tile(self.character.hands[self.manner["fingers"]], (self.count, 1, 1))
        for bone, parent in enumerate(bones.parents):
            if "Hand" not in bones.names[bone][:-1]:
                turns[:, bone] = mul(own, self.turn[:, bone]) if parent < 0 else mul(back(self.turn[:, parent]), self.turn[:, bone])
        self.turns = steady(unit(turns))

# How often a circle is repeated while it is carried over, so that it has no ends.
ROUNDS = 5


def rounded(piece, start, end, blend):
    """Makes the steps between two moments go on for ever, straight ahead and evenly. The
    last moments turn into those before the first ones."""
    middle = level(0.5 * (piece.at("LeftUpLeg") + piece.at("RightUpLeg")))
    face = np.unwrap(yaw(rot(piece.turn("Hips"), Z) + rot(piece.turn("Spine1"), Z)))
    face = soft(face, 0.2 * RATE)
    length = end - start
    share = (np.arange(start - blend, end) - start) / length
    way = middle[end] - middle[start]
    root = middle[start] + share[:, None] * way
    # Where he goes counts, not where he looks.
    turned = -yaw(way) - (face[end] - face[start]) * (share - 0.5)
    own = about(Y, turned)[:, None]
    turns = mul(own, piece.turns[start - blend : end])
    places = rot(own, piece.places[start - blend : end] - root[:, None])
    fade = ease((np.arange(blend) + 1) / (blend + 1))
    turns[-blend:] = mixed(turns[-blend:], turns[:blend], np.repeat(fade[:, None], turns.shape[1], 1))
    places[-blend:] += (places[:blend] - places[-blend:]) * fade[:, None, None]
    out = object.__new__(Recording)
    out.__dict__.update(piece.__dict__)
    out.turns = np.tile(turns[blend:], (ROUNDS, 1, 1))
    out.places = np.tile(places[blend:], (ROUNDS, 1, 1))
    out.places[..., 2] += (np.arange(ROUNDS * length) / length * np.linalg.norm(way))[:, None]
    return out, length


def carry(it, character, performer, recording):
    grows = (character.thigh + character.shin) / recording.leg
    # Longer legs swing slower.
    tempo = it.faster / np.sqrt(grows)
    if not it.circle:
        return Fit(character, performer, recording.between(it.start, it.end, tempo), it.longer, it.manner, it.kind)
    piece = recording.between(0, None, tempo)
    down = Fit(character, performer, piece, it.longer, it.manner, it.kind).down
    wanted, found = np.array([it.start, it.end]) / tempo * RATE, []
    for foot in down.T:
        landings = np.array([start for start, _ in spans(foot) if start > 0])
        near = landings[np.abs(landings - wanted[:, None]).argmin(1)]
        found.append((np.abs(near - wanted).sum(), *near))
    _, start, end = min(it for it in found if it[1] < it[2])
    even, length = rounded(piece, start, end, min(start, int(0.4 * (end - start)), int(0.35 * RATE)))
    fit = Fit(character, performer, even, it.longer, it.manner, it.kind)
    # One round from the middle, and the first moment of the next.
    middle = slice(ROUNDS // 2 * length, (ROUNDS // 2 + 1) * length + 1)
    fit.count = length + 1
    for name in ("way", "face", "hips_at", "turns", "down"):
        setattr(fit, name, getattr(fit, name)[middle])
    fit.way, fit.face = fit.way - fit.way[0], fit.face - np.mean(fit.face)
    return fit


def describe(it, fit):
    """What a take does: its speed and facing at twelve moments, and its steps."""
    at = np.linspace(0, fit.count - 1, 12).astype(int)
    speed = np.linalg.norm(np.gradient(fit.way, axis=0), axis=1) * RATE
    face = np.degrees(fit.face - fit.face[0])
    going = speed > 0.5
    steps = sum(1 for foot in (0, 1) for start, _ in spans(fit.down[:, foot]) if start > 0 and going[start])
    speeds, faces = " ".join(f"{it:.1f}" for it in speed[at]), " ".join(f"{it:4.0f}" for it in face[at])
    rate = steps / max(going.sum() / RATE, 0.1)
    if it.kind == "leap":
        rate = (fit.air[1] - fit.air[0]) / RATE
        return f"{it.name:7}{it.kind:6} {fit.count / RATE:5.1f} s  {speeds}  | in the air from {fit.air[0] / RATE:.2f} s for {rate:.2f} s"
    if fit.stands:
        return f"{it.name:7}{it.kind:6} {fit.count / RATE:5.1f} s"
    return f"{it.name:7}{'circle' if it.circle else '':6} {fit.count / RATE:5.1f} s  {speeds}  | {faces}  | {rate:.1f} steps a second, hips {fit.drop * 100:.1f} cm lower"


def write(path, character, takes):
    glb, bones = Glb(), character.bones
    for name, turn, place in zip(bones.names, bones.turns, bones.places):
        glb.json["nodes"].append(dict(name=name, translation=place.tolist(), rotation=turn.tolist()))
    for bone, parent in enumerate(bones.parents):
        if parent >= 0:
            glb.json["nodes"][parent].setdefault("children", []).append(bone)
    way = len(bones.names)
    glb.json["nodes"].append(dict(name="Way", children=[0]))
    glb.json["scenes"].append(dict(nodes=[way]))
    whole = lambda turns: np.round(np.clip(turns, -1, 1) * 32767).astype("<i2")
    once = glb.add(np.zeros(1, "f"))
    for it, fit in takes:
        clock = glb.add((np.arange(fit.count) / RATE).astype("f"))
        samplers, channels = [], []

        def track(node, path_, output, times=clock):
            channels.append(dict(sampler=len(samplers), target=dict(node=node, path=path_)))
            samplers.append(dict(input=times, output=output, interpolation="LINEAR"))

        track(way, "translation", glb.add(fit.way.astype("f")))
        track(way, "rotation", glb.add(whole(steady(about(Y, fit.face))), normalized=True))
        track(0, "translation", glb.add(fit.hips_at.astype("f")))
        for bone in range(len(bones.names)):
            turns = fit.turns[:, bone]
            if np.abs(turns - turns[0]).max() < 1e-5:
                track(bone, "rotation", glb.add(whole(turns[:1]), normalized=True), once)
            else:
                track(bone, "rotation", glb.add(whole(turns), normalized=True))
        extras = dict(kind=it.kind, circle=it.circle, down=[spans(fit.down[:, foot]) for foot in (0, 1)])
        if fit.air:
            extras["air"] = fit.air
        glb.json["animations"].append(dict(name=it.name, channels=channels, samplers=samplers, extras=extras))
    glb.write(path)


def load(job):
    return Recording(*job)


def main():
    path, folder = Path(sys.argv[1]).resolve(), Path(sys.argv[2]).resolve()
    chosen = sys.argv[3:]
    character = Character(path)
    takes = [it for it in TAKES if not chosen or it.name in chosen]
    who = {it.name.split("_")[0] for it in takes}
    names = sorted(it.stem for it in folder.glob("*.bvh") if it.stem.split("_")[0] in who)
    with Pool() as pool:
        recordings = dict(zip(names, pool.map(load, [(folder, name) for name in names])))
    performers = {it: Performer([recording for recording in recordings.values() if recording.who == it]) for it in who}
    done = []
    for it in takes:
        fit = carry(it, character, performers[it.name.split("_")[0]], recordings[it.name])
        print(describe(it, fit), flush=True)
        done.append((it, fit))
    out = path.with_name(path.stem + "-moves.glb")
    write(out, character, done)
    print(f"{len(done)} takes, {sum(fit.count for _, fit in done) / RATE:.0f} s, in {out} ({out.stat().st_size / 1e6:.1f} MB)")


if __name__ == "__main__":
    main()
