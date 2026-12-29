"""Carries what people did in front of cameras over to a character:

    python3 -I scripts/character/capture.py assets/people/kupang.glb assets/downloads/moves

writes kupang-moves.glb beside him. It needs numpy, and none of Blender. The recordings
are fetched by scripts/fetch-moves.py.

His legs are longer than those of most performers, so their paths grow with them, and
everything gets slower as it does for bigger bodies. Feet that stood still stand still
again, he holds himself in his own way in what lasts longer than a step, and he keeps what
makes it human: when the weight moves, how the chest answers the hips, when an arm is where
and how far its elbow bends, how somebody brakes before they turn. His arms hang as close to
his trunk as his own mesh leaves room for.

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
from arms import SIDES, Arms  # noqa: E402
from glb import Glb, Skeleton  # noqa: E402
from recordings import RATE, Performer, Recording  # noqa: E402
from room import Room  # noqa: E402
from rounds import KEEPS_TIME, REPEATS, landings, level, linked, mirrored, quickened, spans, told  # noqa: E402
from turns import (  # noqa: E402
    X, Y, Z, about, back, between, chain, ease, hanging, mixed, mul, pitch, rot, soft, steady, unit, yaw,
)

# How much further a heel may lift than it did, in radians.
HEELS_UP = 0.6
# How far the hips are ahead of the ankles while somebody just stands, and before and after they go
# somewhere, in metres: his shoulders are ahead of them.
WEIGHT = (0.0, 0.05)
# A leg is never quite straight.
STRAIGHT = 0.9992
# The hips are seen too low for the legs: as they are, everybody creeps along with bent knees.
# Whoever walks has them as high as it takes for the knee that carries him to be bent by so many
# degrees while the foot is below him. For whoever runs it is so much of what they are seen too low
# while the performer stands, which is usually so many metres.
CARRIES = 9.0
LOW, RISES = 0.028, 0.85
# A knee that is less than about so far ahead of its leg points between hips and foot, in metres.
STRAIGHTENS = 0.06
# How far away from its foot a knee points at most, in degrees.
TWISTS = 24.0

# How he holds himself, in degrees and metres.
MANNER = dict(
    # His shoulders hang a little ahead of him.
    ahead=5.0,
    # How much more his elbows are bent than the performer's.
    elbows=6.0,
    # How far the palms look to his back while the arms hang, instead of to the thighs.
    palms_back=12.0,
    # How much further out the feet are, and how far their toes point outwards.
    apart=0.0, toes=7.0,
    # How much of the looking around is left.
    gaze=1.0,
    # How much of how the hips drop at each step is left.
    drops=1.0,
    fingers="loose",
)
# How far his pelvis and his chest lean ahead while he stands, walks and runs, in degrees, in what
# lasts longer than a step: he goes a little bent forward, with his back round and his chest at ease.
PELVIS = (3.0, 5.0, 12.0)
CHEST = (5.0, 11.0, 21.0)
# How far the line from his hips to the middle of his shoulders does, and at least, however he brakes.
LINE = (5.5, 10.5, 19.0)
LEAST = 4.0
# How far his chin is below level then, and by how much he nods at most.
CHIN, NODS = 3.0, 6.0
# Whoever gets faster leans into it, and comes up as he brakes: so much of what it takes not to fall
# over, and so many degrees at most, back and ahead.
LEANS = 0.4
BOWS = (-0.5, 5.0)
# How the fingers are bent: each at three joints, and how far they are spread.
FINGERS = dict(
    loose=(-3, [(48, 64, 34), (53, 68, 36), (56, 72, 38), (58, 74, 40)], (20, 28, 32)),
    runs=(-4, [(60, 80, 45), (64, 84, 48), (66, 86, 48), (68, 86, 48)], (26, 38, 44)),
)

# So many moments are left off at both ends of a take: what is smoothed has no neighbours there, and a
# knee would leap by up to 28 degrees.
ENDS = 3

# Metres a second. Match `WALK` and `RUN` in person.rs.
WALK, RUN = 1.55, 4.8


def take(kind, name, start=0.0, end=None, faster=1.0, longer=1.0, links=(), pace=None, beat=None, quick=False, sways=1.0, **manner):
    how = dict(faster=faster, longer=longer, circle=bool(links), links=links, pace=pace, beat=beat, quick=quick, sways=sways)
    return SimpleNamespace(kind=kind, name=name, start=start, end=end, manner=manner, **how)


# By how much each foot of a performer has to go outwards. Some walk as if on a rope, and
# some stood with their feet together; he has 10 cm between his ankles when he walks, and 12
# when he runs.
WALKED = {"07": 0.0, "16": 0.047, "35": 0.02, "39": 0.02, "47": 0.02, "81": 0.075, "82": 0.057, "104": 0.003, "143": 0.025, "69": 0.03, "91": 0.035}
RAN = {"09": 0.035, "35": 0.02, "49": 0.03, "118": 0.02, "128": 0.01, "143": 0.01}
STOOD = {"40": 0.075, "41": 0.075, "81": 0.05}


def walk(name, start=0.0, end=None, faster=1.0, longer=1.0, **more):
    apart = WALKED[name.split("_")[0]]
    return take("go", name, start, end, faster, longer, **{"gaze": 0.6, "apart": apart, **more})


def run(name, start=0.0, end=None, faster=1.0, longer=1.0, **more):
    apart = RAN.get(name.split("_")[0], 0.0)
    return take("go", name, start, end, faster, longer, gaze=0.6, apart=apart, elbows=0.0, fingers="runs", **more)


def leap(name, start, end=None, faster=1.0, longer=1.0, **more):
    apart = RAN.get(name.split("_")[0], 0.0)
    return take("leap", name, start, end, faster, longer, gaze=0.6, apart=apart, fingers="runs", **more)


def stand(name, start, end, faster=1.0, **more):
    # His arms just hang, or he would hold his hands in front of him.
    return take("stand", name, start, end, faster, gaze=0.5, apart=STOOD.get(name.split("_")[0], 0.034), elbows=-4.0, **more)


def circle(links, pace, beat=None, runs=False, **more):
    """Steps that go round and round, so many metres and steps a second: strides out of one or several
    recordings of somebody, each from one landing to a later one. A ~ in front of a name swaps left and
    right. Whoever runs only gets faster while a foot is down."""
    return (run if runs else walk)(links[0][0].lstrip("~"), links=links, pace=pace, beat=beat, quick=runs, **more)


# The steps of his walk, one after the other: from those with calm arms to those with the widest ones and
# back. From when to when a foot lands, in seconds.
WALKS = [
    ("07_09", 0.10, 2.21), ("07_10", 0.13, 2.19), ("07_11", 0.22, 2.36), ("07_08", 0.25, 2.75),
    ("07_07", 0.62, 2.97), ("07_01", 0.48, 2.11), ("07_02", 0.10, 2.27), ("07_06", 0.83, 2.54),
]
# His run. Only one stride and a half of each of these were filmed, so half of them come with left and
# right swapped.
RUNS = [
    ("09_01", 0.36, 1.11), ("09_02", 0.29, 1.05), ("09_01", 0.36, 0.72),
    ("~09_02", 0.29, 1.05), ("~09_01", 0.36, 1.11), ("~09_02", 0.29, 0.67),
]
# Recording, from where to where in seconds, how much faster, and how much longer the steps.
TAKES = [
    # Walking straight on: thirty steps of one man, no two of which are the same.
    circle(WALKS, WALK, 1.92, sways=0.7, drops=0.65, gaze=1.0),
    # Slower, with something heavy in his hands: `LOADED` in crates/play/src/lib.rs.
    circle([("35_11", 0.82, 3.08)], 1.16),
    # Setting off, stopping and turning at a walk.
    walk("81_01", 5.4, None, 1.10, 1.05),
    walk("81_18", 5.7, None, 1.10, 1.05),
    walk("82_08", 7.6, None, 1.20, 1.15),
    walk("143_32", 0.0, None, 1.15, 1.10),
    walk("91_02", 2.4, 6.2, 1.05, 1.02),
    walk("16_31", 0.0, 2.6, 1.10, 1.08),
    walk("16_32", 0.4, 3.0, 1.10, 1.08),
    walk("143_29", 0.0, None, 1.25, 1.20),
    # In between his chest was seen turned aside by 50 degrees.
    walk("143_38", 0.0, 10.3, 1.20, 1.17),
    walk("143_38", 11.4, None, 1.20, 1.17),
    walk("39_11", 3.0, None, 1.15, 1.10),
    walk("16_17", 0.0, None, 1.20, 1.15),
    walk("16_18", 0.0, None, 1.20, 1.15),
    walk("16_19", 0.0, None, 1.20, 1.15),
    walk("16_20", 0.0, None, 1.20, 1.15),
    walk("16_33", 0.0, None, 1.08, 1.05),
    walk("16_34", 0.1, None, 1.08, 1.05),
    walk("47_01", 0.0, None, 1.20, 1.15),
    walk("104_39", 0.0, None, 1.25, 1.20),
    # Running straight on, at 4.8 m/s, and slower.
    circle(RUNS, RUN, runs=True, faster=1.08),
    circle([("143_01", 0.86, 1.56)], 4.15, runs=True),
    circle([("35_17", 0.28, 1.03)], 3.55, runs=True),
    run("128_03", 0.0, None, 1.10, 1.09),
    run("127_06", 0.0, None, 1.06, 1.05),
    run("09_01", 0.0, None, 1.12, 1.18),
    run("16_55", 0.0, None, 1.06, 1.05),
    # Setting off at a run, from a moment before they do: whoever is told to run does not stand there.
    run("127_03", 0.75, None, 1.05, 1.04),
    run("127_04", 1.15, None, 1.05, 1.04),
    run("104_53", 0.35, None, 1.12, 1.08),
    run("104_54", 0.1, None, 1.08, 1.05),
    run("104_55", 1.25, 3.1, 1.12, 1.08),
    run("104_08", 0.35, None, 1.10, 1.10),
    run("143_03", 1.7, None, 1.20, 1.10),
    # Stopping.
    run("104_56", 0.0, None, 1.05),
    run("104_57", 0.0, None, 1.08, 1.05),
    run("104_10", 0.0, None, 1.10, 1.05),
    run("16_57", 0.0, None, 1.15, 1.08),
    run("16_08", 0.0, None, 1.15, 1.08),
    run("143_02", 0.0, None, 1.25, 1.15),
    # Turning.
    run("143_42", 0.0, None, 1.30, 1.15),
    run("143_04", 0.0, None, 1.25, 1.15),
    # Without how he sets off, which is not straight ahead.
    run("139_12", 2.6, None, 1.25, 1.15),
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


class Fit:
    """One take, carried over."""

    def __init__(self, character, performer, seen, longer, manner, kind, rounds=0, room=None):
        """`rounds` tells after how many moments steps that go round and round begin again."""
        self.character, self.seen, self.count = character, seen, len(seen.turns)
        self.manner = {**MANNER, **manner}
        self.kind, self.stands = kind, kind == "stand"
        self.grows = (character.thigh + character.shin) / seen.leg
        self.longer, self.rounds = longer, rounds
        middle = self.grows * longer * level(0.5 * (seen.at("LeftUpLeg") + seen.at("RightUpLeg")))
        self.pace = np.linalg.norm(np.gradient(soft(middle, 6), axis=0), axis=1) * RATE
        self.walks, self.runs = np.clip(self.pace / WALK, 0, 1), np.clip((self.pace - WALK) / (RUN - WALK), 0, 1)
        gains = np.zeros(self.count) if rounds else soft(np.gradient(self.pace) * RATE, 0.1 * RATE)
        self.bows = np.clip(LEANS * np.degrees(np.arctan(gains / 9.81)), *BOWS)
        self.turn = np.zeros((self.count, len(character.bones.names), 4))
        self.trunk(performer)
        self.legs(performer)
        # How much of a leap this is: 1 high up in the air.
        self.aloft = soft((~self.down.any(1)).astype("f8"), 0.06 * RATE) if kind == "leap" else np.zeros(self.count)
        Arms(self, room)
        self.settle()

    def lasting(self, it, seconds):
        """What of something lasts longer than so many seconds. Steps that go round and round have no ends:
        for a few of them that is their mean, and for many what lasts longer than two strides."""
        if self.rounds > 5 * RATE:
            return soft(it, 1.2 * RATE)
        return np.full(self.count, np.mean(it)) if self.rounds else soft(it, seconds * RATE)

    def set(self, bone, turn):
        """`turn` is how far a bone has turned since he was at rest."""
        self.turn[:, self.character.bones.index[bone]] = mul(turn, self.character.bones.turn[self.character.bones.index[bone]])

    def held(self, turn, lean, nods=90.0, gaze=1.0, drops=1.0):
        """A part of the trunk that leans ahead by so many degrees and to neither side, in what lasts longer
        than a step or two. What happens within a step is the performer's and stays: how the chest nods
        and rocks over each leg, and how the hips drop and turn."""
        flat, long = about(Y, self.face), 1.5 if self.stands else 0.5
        own = mixed(np.array([0, 0, 0, 1.0]), mul(back(flat), turn), gaze)
        ahead, aside = -pitch(rot(own, Z)), pitch(rot(own, X))
        goal = np.radians(lean) + np.clip(ahead - self.lasting(ahead, long), -np.radians(nods), np.radians(nods))
        lasts = self.lasting(aside, long)
        return chain(flat, about(X, goal - ahead), about(-Z, lasts + (1 - drops) * (aside - lasts)), own)

    def trunk(self, performer):
        seen, manner = self.seen, self.manner
        hips, chest, head = (
            chain(seen.turn(part), about(-Z, performer.body[part][1]), about(X, performer.body[part][0])) for part in Performer.BODY
        )
        self.face = soft(np.unwrap(yaw(rot(hips, Z) + rot(chest, Z))), 0.15 * RATE)
        line = None
        if self.kind == "leap":
            # Whoever jumps bends and stretches with all of his body, from how he stands.
            self.hips, self.chest = (mul(it, about(X, np.radians(lean[0]))) for it, lean in ((hips, PELVIS), (chest, CHEST)))
            head = self.held(head, CHIN, 2 * NODS, manner["gaze"])
        else:
            goal = lambda stand, walk, run: stand + self.walks * (walk - stand) + self.runs * (run - walk) + self.bows
            self.hips, self.chest = self.held(hips, goal(*PELVIS), drops=manner["drops"]), self.held(chest, goal(*CHEST))
            head, line = self.held(head, CHIN, NODS, manner["gaze"]), np.radians(goal(*LINE))
        spine = self.stacked([mixed(self.hips, self.chest, 0.4), mixed(self.hips, self.chest, 0.75)], line)
        for bone, turn in dict(
            Hips=self.hips, Spine=spine[0], Spine1=spine[1], Spine2=self.chest, Neck=mixed(self.chest, head, 0.45), Head=head
        ).items():
            self.set(bone, turn)

    def stacked(self, spine, lean):
        """The two lower bones of his spine bent so that his shoulders are over his hips. His spine begins
        higher above them than those of the recordings, so a pelvis that drops at each step would throw
        his shoulders aside. In what lasts longer than a step they are so far ahead, and within a step
        they go as far aside and ahead of the hips as the performer's. Whoever jumps has no such goal. But
        nobody leans back."""
        seen, bones, flat = self.seen, self.character.bones, about(Y, self.face)
        middle = lambda at, part: 0.5 * (at("Left" + part) + at("Right" + part))
        slant = lambda line: (np.arctan2(line[:, 0], line[:, 1]), np.arctan2(line[:, 2], line[:, 1]))
        ways = [bones.way("Hips", "Spine"), bones.way("Spine", "Spine1"), bones.way("Spine1", "Spine2"), middle(bones.at, "Arm") - bones.at("Spine2")]
        now = lambda: slant(rot(back(flat), sum(rot(turn, way) for turn, way in zip((self.hips, *spine, self.chest), ways))))
        if lean is None:
            aside, ahead = now()
        else:
            step = lambda it: it - self.lasting(it, 0.5)
            aside, ahead = (step(it) for it in slant(rot(back(flat), middle(seen.at, "Arm") - middle(seen.at, "UpLeg"))))
            ahead = lean + ahead
        ahead = np.maximum(ahead, np.radians(LEAST))
        lever = (ways[1] + ways[2])[1] / sum(ways)[1]
        for _ in range(3):
            left, forward = now()
            bend = chain(flat, about(Z, (left - aside) / lever), about(X, (ahead - forward) / lever), back(flat))
            spine = [mul(bend, it) for it in spine]
        return spine

    def places(self, some):
        """Where all joints are at some moments, seen from the ground below his hips."""
        bones, turn = self.character.bones, self.turn[some]
        out = np.zeros((len(turn), len(bones.names), 3))
        for bone, parent in enumerate(bones.parents):
            out[:, bone] = self.place[some] * Y if parent < 0 else out[:, parent] + rot(turn[:, parent], bones.places[bone])
        return out

    def joints(self, *names):
        """Where some joints are at every moment, seen from the ground below his hips."""
        places = self.places(slice(None))
        return [places[:, self.character.bones.index[it]] for it in names]

    def turned(self, names, turn):
        """Turns bones on, in the world."""
        for name in names:
            bone = self.character.bones.index[name]
            self.turn[:, bone] = mul(turn, self.turn[:, bone])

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
        self.down = np.zeros((self.count, 2), bool)
        feet = {side: self.foot(side, left, *performer.feet[side]) for side, left in SIDES}
        longest = STRAIGHT * (character.thigh + character.shin)
        # Before the first step and after the last one he stands there.
        stood = soft(1 - np.clip(self.pace / (0.4 * WALK), 0, 1), 0.15 * RATE)
        if self.kind != "leap" and not self.rounds:
            # Many are seen to stand there as if they were about to go, or to fall. He has his weight above
            # his feet. That comes first: it changes how far the legs reach.
            ankles = 0.5 * (feet["Left"][0] + feet["Right"][0])
            ahead = rot(about(Y, self.face), Z)
            off = WEIGHT[0 if self.stands else 1] - ((self.middle - ankles) * ahead).sum(-1)
            more = (np.full(self.count, np.median(off)) if self.stands else stood * soft(off, 0.1 * RATE))[:, None] * ahead
            at, self.middle = at + more, self.middle + more
        hips = {side: at + rot(self.hips, joints[side]) for side, _ in SIDES}
        # How much higher the hips may be until each leg is as straight as that.
        far = lambda long, side: np.sqrt(np.maximum(long**2 - (level(hips[side] - feet[side][0]) ** 2).sum(-1), 0.2)) - (hips[side] - feet[side][0])[:, 1]
        slack = np.minimum(*(far(longest, side) for side, _ in SIDES))
        rises = RISES * self.grows * (performer.low or LOW)
        if self.kind == "go" and np.percentile(self.pace, 90) < 1.6 * WALK:
            # The leg that carries him alone tells how high they are, while it is below him.
            bent = np.sqrt(character.thigh**2 + character.shin**2 + 2 * character.thigh * character.shin * np.cos(np.radians(CARRIES)))
            below = lambda side: np.linalg.norm(level(hips[side] - feet[side][0]), axis=1) < 0.14
            alone = [far(bent, side)[self.down[:, foot] & ~self.down[:, 1 - foot] & below(side) & (self.pace > 0.5 * WALK)] for foot, (side, _) in enumerate(SIDES)]
            alone = np.concatenate(alone)
            if len(alone) > 6:
                rises = np.clip(np.percentile(alone, 30), 0.5 * rises, 0.055)
        # Who stands there does so on straight legs: many performers stop with their knees bent.
        at[:, 1] += np.median(slack) if self.stands else rises + soft(stood * np.clip(slack - rises, 0, 0.06), 0.1 * RATE)
        # Legs that are too short lift the heel of the foot that is left behind, and what
        # that doesn't help brings the hips down, smoothly.
        drop, reach = np.zeros(self.count), {}
        for side, (ankle, turn) in feet.items():
            hip = at + rot(self.hips, joints[side])
            behind = (level(rot(turn, Z)) * (hip - ankle)).sum(-1) > 0
            # No leg snaps straight for a moment, as one would that is left on the ground too long.
            reach[side] = soft(np.minimum(np.linalg.norm(ankle - hip, axis=1), longest), 2)
            low, high = np.zeros(self.count), np.full(self.count, HEELS_UP)
            ball = ankle + rot(turn, character.ball)
            lifted = lambda more: mul(turn, about(X, more))
            for _ in range(12):
                half = 0.5 * (low + high)
                far = np.linalg.norm(ball - rot(lifted(half), character.ball) - hip, axis=1) > reach[side]
                low, high = np.where(far, half, low), np.where(far, high, half)
            far = np.linalg.norm(ankle - hip, axis=1) > reach[side] + 1e-4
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
            away = np.clip(away, abs(thigh - shin) + 0.02, np.minimum(reach[side], thigh + shin - 1e-4)[:, None])
            # Knees point where the performer's do, seen from the line between his hip and his ankle, and never
            # back. A leg that is nearly straight does not show it: then between where hips and foot face.
            aside = lambda it, way: it - way * (it * way).sum(-1, keepdims=True)
            line = unit(seen.at(side + "Foot") - seen.at(side + "UpLeg"))
            knees = rot(between(line, way), soft(aside(seen.at(side + "Leg") - seen.at(side + "UpLeg"), line), 2))
            ahead = unit(aside(rot(self.hips, Z) + rot(turn, Z), way))
            across = np.cross(way, ahead)
            part = lambda it, axis: (it * axis).sum(-1)
            aims = np.arctan2(part(knees, across), np.maximum(part(knees, ahead), 0) + STRAIGHTENS)
            # A knee doesn't point far away from its foot, as far as one can tell where a foot points: not if
            # its toes hang down.
            sole = aside(rot(turn, Z), way)
            clear = np.clip(part(sole, ahead), 0, 1)
            points, most = np.arctan2(part(sole, across), clear + 0.3 * (1 - clear) ** 2), np.radians(TWISTS) / np.maximum(clear, 0.3)
            aims = points + most * np.tanh((aims - points) / most)
            knees = np.cos(aims)[:, None] * ahead + np.sin(aims)[:, None] * across
            hinge = np.cross(knees, way)
            along = (thigh**2 - shin**2 + away**2) / (2 * away)
            knee = hip + way * along + knees * np.sqrt(np.maximum(thigh**2 - along**2, 0))
            for bone, tip, now in (("UpLeg", "Leg", knee - hip), ("Leg", "Foot", hip + way * away - knee)):
                self.set(side + bone, mul(hanging(now, np.cross(now, hinge)), back(hanging(bones.way(side + bone, side + tip), Z))))
            self.set(side + "Foot", turn)
            # Toes stay flat while the heel lifts, and hang along in the air.
            high = (ankle + rot(turn, character.ball))[:, 1]
            lifted = np.clip(-pitch(rot(turn, Z)), 0.10, 1.05) - 0.10
            self.set(side + "ToeBase", mul(turn, about(X, -0.10 - soft(lifted * ease(1 - high / 0.05), 2))))

    def foot(self, side, left, back_, roll, low, points):
        """Where an ankle is and how the foot is turned. What touches the ground stays put."""
        seen, manner, character = self.seen, self.manner, self.character
        turn = chain(seen.turn(side + "Foot"), about(-Z, roll), about(X, back_))
        turn = mul(about(Y, np.radians(left * manner["toes"]) - points), turn)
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
        elif self.rounds:
            # Straight ahead and evenly. How his hips go from side to side above that is his, and stays.
            line = np.arange(self.count)[:, None] * (self.middle[self.rounds] - self.middle[0]) * Z / self.rounds
            self.way = level(np.mean((self.middle - line)[: self.rounds], 0)) + line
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

def cut(fit, some):
    """Only some moments of a take."""
    for name in ("way", "face", "hips_at", "turns", "down"):
        setattr(fit, name, getattr(fit, name)[some])
    fit.count = len(fit.way)
    return fit


def carry(it, character, performer, recordings, room=None):
    grows = (character.thigh + character.shin) / recordings[it.name].leg
    # Longer legs swing slower.
    tempo = it.faster / np.sqrt(grows)
    if not it.circle:
        piece = recordings[it.name].between(it.start, it.end, tempo)
        fit = cut(Fit(character, performer, piece, it.longer, it.manner, it.kind, room=room), slice(ENDS, -ENDS))
        fit.air = fit.air and tuple(at - ENDS for at in fit.air)
        return fit
    # Nothing is left to correct about what `told` returns, or left and right could not be swapped.
    low = np.mean([foot[2] for foot in performer.feet.values()])
    plain = SimpleNamespace(body=dict.fromkeys(performer.body, (0.0, 0.0)), feet=dict.fromkeys(performer.feet, (0.0, 0.0, low, 0.0)), low=performer.low)
    links, downs = [], []
    for name, start, end in it.links:
        recording = told(recordings[name.lstrip("~")], performer)
        recording = mirrored(recording) if name.startswith("~") else recording
        own = tempo
        for _ in range(2):
            piece = recording.between(0, None, own)
            down = Fit(character, plain, piece, it.longer, it.manner, it.kind).down
            first, last = landings(down, np.array([start, end]) / own * RATE)
            steps = sum(first <= lands < last for side in down.T for lands, _ in spans(side)) * RATE / (last - first)
            own *= ((it.beat or steps) / steps) ** KEEPS_TIME
        links.append((piece, first, last, down))
        downs.append(down[first:last].any(1))
    # The pace of the recording that he has it from, before it all grows with his legs.
    pace = it.pace / grows / it.longer
    even, length = linked(links, None if it.quick else pace, it.sways)
    if it.quick:
        even, length = quickened(even, length, np.concatenate(downs), pace)
    fit = Fit(character, plain, even, it.longer, it.manner, it.kind, rounds=length, room=room)
    # One round from the middle, and the first moment of the next.
    cut(fit, slice(REPEATS // 2 * length, (REPEATS // 2 + 1) * length + 1))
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
    room = Room(path, character.bones)
    own = lambda it: {name: recordings[name] for name in {it.name, *(link[0].lstrip("~") for link in it.links)}}
    jobs = [(it, character, performers[it.name.split("_")[0]], own(it), room) for it in takes]
    with Pool(4) as pool:
        done = list(zip(takes, pool.starmap(carry, jobs, chunksize=1)))
    for it, fit in done:
        print(describe(it, fit))
    out = path.with_name(path.stem + "-moves.glb")
    write(out, character, done)
    print(f"{len(done)} takes, {sum(fit.count for _, fit in done) / RATE:.0f} s, in {out} ({out.stat().st_size / 1e6:.1f} MB)")


if __name__ == "__main__":
    main()
