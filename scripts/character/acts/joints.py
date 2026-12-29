"""How far the joints of a body go, as crates/play/src/limits.rs has it: its table is read from
there, so that there is only one. An elbow or a knee that an act has put where no joint can have
it is swung around the line from its shoulder to its hand, or from its hip to its foot, to a side
where it can be. Hands and feet stay as they are."""

import re

import numpy as np

from rigs import ROOT, SIDES, X, Y, Z, about, back, frame, mul, rot, unit
from turns import between, ease, mixed, soft, twist_of

RANGE = re.compile(r"range\(Kind::(\w+), " + r", ".join([r"\[([-\d.]+), ([-\d.]+)\]"] * 3) + r"\)")
RANGES = {
    it[0]: np.radians(np.array(it[1:], float)).reshape(3, 2)
    for it in RANGE.findall((ROOT / "crates" / "play" / "src" / "limits.rs").read_text())
}
# The joints of arms and legs: what the bone is called, the one before it, the one after it.
JOINTS = dict(
    Arm=("Shoulder", "Shoulder", "ForeArm"), ForeArm=("Elbow", "Arm", "Hand"), Hand=("Wrist", "ForeArm", None),
    UpLeg=("Hip", None, "Leg"), Leg=("Knee", "UpLeg", "Foot"), Foot=("Ankle", "Leg", "ToeBase"),
)
LIMBS = (("Arm", "ForeArm", "Hand"), ("UpLeg", "Leg", "Foot"))
# A limb is only swung if its elbow or its knee is further out than that, or its wrist or its
# ankle, in degrees.
WRUNG, BENT = 8.0, 40.0
# In how many directions an elbow or a knee may look, and how much it costs to go on to another.
WAYS, HASTE = 90, 14.0
wrapped = lambda it: (it + np.pi) % (2 * np.pi) - np.pi


class Joint:
    """One joint of somebody."""

    def __init__(self, rig, side, limb):
        kind, before, after = JOINTS[limb]
        self.left, self.name, self.before = 1.0 if side == "Left" else -1.0, side + limb, side + before if before else "Hips"
        after = side + after if after else side + ("HandMiddle1" if rig.fine else "Fingers")
        seen = lambda it: unit(np.asarray(it, float) * [self.left, 1, 1])
        along, comes = seen(rig.way(self.name, after)), seen(rig.at(self.name) - rig.at(self.before))
        zero, first, second = dict(Knee=(-Y, X, Z), Ankle=(Z, -X, Y)).get(kind, (-Y, -X, Z))
        if kind == "Ankle":
            along = unit(along * [1, 0, 1])
        self.frame = between(-Y, comes) if kind in ("Knee", "Elbow", "Wrist", "Ankle") else np.array([0.0, 0, 0, 1])
        self.least, self.most = RANGES[kind].T
        self.half = (self.least + self.most) / 2
        self.middle = rot(about(first, self.half[0]), rot(about(second, self.half[1]), zero))
        self.first = unit(first - self.middle * (first @ self.middle))
        second = second - self.middle * (second @ self.middle)
        self.second = unit(second - self.first * (second @ self.first))
        self.undo = mul(self.frame, back(between(rot(back(self.frame), along), self.middle)))
        self.outwards = 1.0 if kind == "Ankle" else -1.0

    def angles(self, moved):
        """How far it swings ahead and aside and how far it is twisted, for turns against the bone before."""
        moved = moved * ([1, 1, 1, 1] if self.left > 0 else [1, -1, -1, 1])
        off = mul(back(self.frame), mul(moved, self.undo))
        twist = 2 * np.arctan2(off[..., :3] @ self.middle, off[..., 3])
        swing = mul(off, back(about(self.middle, twist)))
        swing = swing * np.where(swing[..., 3:] < 0, -1, 1)
        long = np.linalg.norm(swing[..., :3], axis=-1)
        swing = swing[..., :3] * np.where(long > 1e-9, 2 * np.arctan2(long, swing[..., 3]) / np.maximum(long, 1e-9), 2)[..., None]
        return np.stack(
            [self.half[0] + swing @ self.first, self.half[1] + swing @ self.second, self.outwards * wrapped(twist)], -1,
        )

    def turn(self, angles):
        """The other way round: the turn against the bone before that has these angles."""
        swing = self.first * (angles[..., :1] - self.half[0]) + self.second * (angles[..., 1:2] - self.half[1])
        long = np.linalg.norm(swing, axis=-1)
        swing = about(swing / np.maximum(long, 1e-9)[..., None], long)
        off = mul(swing, about(self.middle, self.outwards * angles[..., 2]))
        moved = mul(self.frame, mul(off, back(self.undo)))
        return moved * ([1, 1, 1, 1] if self.left > 0 else [1, -1, -1, 1])

    def shares(self, angles):
        """How much of its way it has gone in its swing and in its twist: at the end of it that is 1."""
        share = 2 * (angles - self.half) / (self.most - self.least)
        return (share[..., :2] ** 4).sum(-1) ** 0.25, np.abs(share[..., 2])

    def beyond(self, angles):
        """How far beyond what it can do that is."""
        over = np.maximum(np.maximum(self.least - angles, angles - self.most), 0)
        swung = 1 - np.minimum(1 / np.maximum(self.shares(angles)[0], 1e-9), 1)
        over[..., :2] = np.maximum(over[..., :2], swung[..., None] * np.abs(angles[..., :2] - self.half[:2]))
        return over.max(-1)

    def costs(self, moved):
        """Nothing for whatever is easy, and then more and more."""
        cost = lambda it: np.where(it < 1, (np.maximum(it - 0.8, 0) / 0.2) ** 2, 1 + 10 * (it - 1))
        return sum(cost(it) for it in self.shares(self.angles(moved)))

    def of(self, body):
        return mul(back(body[self.before]), body[self.name])


def wrung(body):
    """For each joint of arms and legs how far it goes beyond what it can do, in degrees, at which
    moment, and its three angles then: the worst first."""
    found = []
    for side, _ in SIDES:
        for limb in JOINTS:
            joint = Joint(body.rig, side, limb)
            angles = joint.angles(joint.of(body))
            over = joint.beyond(angles)
            worst = int(over.argmax())
            found.append((float(np.degrees(over[worst])), side + limb, worst, np.degrees(angles[worst])))
    return sorted(found, key=lambda it: -it[0])


class Limb:
    """An arm or a leg, whose elbow or knee can swing around while both of its ends stay."""

    def __init__(self, body, side, names):
        self.body, self.side, self.names = body, side, names
        self.joints = [Joint(body.rig, side, it) for it in names]
        self.root, self.middle, self.end = (body.at(side + it) for it in names)
        self.upper, self.lower, self.last = (body[side + it].copy() for it in names)
        self.holds = body[self.joints[0].before].copy()
        self.ahead = unit(self.end - self.root)
        self.is_arm = names[0] == "Arm"

    def swung(self, angle):
        """Both bones, swung so far. The forearm takes half of how far the hand is rolled against it."""
        spin = about(self.ahead[:, None], angle)
        upper, lower = mul(spin, self.upper[:, None]), mul(spin, self.lower[:, None])
        if self.is_arm:
            rig, side = self.body.rig, self.side
            rest = rig.way(side + "ForeArm", side + "Hand")
            along = unit(rot(lower, rest))
            bare = mul(frame(along, rot(upper, rig.hinge[side])), back(frame(rest, rig.hinge[side])))
            twist = twist_of(mul(self.last[:, None], back(bare)), along)
            rolled = mul(about(along, 0.5 * wrapped(twist)), bare)
            lower = mixed(lower, rolled, ease(np.abs(wrapped(angle)) / np.radians(30)))
        return upper, lower

    def costs(self, angle):
        """What it costs an arm or a leg to be there, for each moment and each angle."""
        upper, lower = self.swung(angle)
        turns = mul(back(self.holds)[:, None], upper), mul(back(upper), lower), mul(back(lower), self.last[:, None])
        cost = sum(joint.costs(turn) * weight for joint, turn, weight in zip(self.joints, turns, (1.0, 1.0, 0.6)))
        # Where it was is as good as any place that is as easy.
        cost = cost + 0.4 * (1 - np.cos(angle))
        middle = self.root[:, None] + rot(about(self.ahead[:, None], angle), (self.middle - self.root)[:, None])
        thick = np.minimum(0.045 if self.is_arm else 0.060, np.maximum(self.middle[:, 1:2], 0.01))
        cost = cost + 30 * np.maximum(1 - middle[..., 1] / thick, 0)
        return cost + (self.within(middle) if self.is_arm else self.meets(middle))

    def within(self, elbow):
        """Elbow and forearm keep out of the trunk, or no further in it than they were."""
        body, cost = self.body, 0
        low, high = body.at("Hips"), body.at("Neck")
        turn = body["Spine1"]
        for spot, was, wide in (
            (elbow, self.middle, (0.205, 0.155)),
            ((elbow + self.end[:, None]) / 2, (self.middle + self.end) / 2, (0.190, 0.140)),
        ):
            def inside(it):
                way = high - low
                share = ((it - low[:, None]) * way[:, None]).sum(-1) / (way * way).sum(-1)[:, None]
                off = rot(back(turn)[:, None], it - low[:, None] - way[:, None] * share[..., None])
                far = np.hypot(off[..., 0] / wide[0], off[..., 2] / wide[1])
                return np.where((share > -0.1) & (share < 1.0), np.maximum(1 - far, 0), 0)

            cost = cost + 12 * np.maximum(inside(spot) - inside(was[:, None]) - 0.05, 0)
        return cost

    def meets(self, knee):
        """Two knees keep apart."""
        other = self.body.at(("Right" if self.side == "Left" else "Left") + "Leg")
        far = lambda it: np.linalg.norm(it - other[:, None], axis=-1)
        return 12 * np.maximum(1 - far(knee) / np.minimum(0.13, far(self.middle[:, None])), 0)

    def goes(self):
        """How far the elbow or the knee turns around by itself from moment to moment, as seen from the
        trunk."""
        rig, side = self.body.rig, self.side
        looks = rot(self.upper, rig.hinge[side] if self.is_arm else Z)
        ahead, looks = rot(back(self.holds), self.ahead), rot(back(self.holds), looks)
        looks = unit(looks - ahead * (looks * ahead).sum(-1, keepdims=True))
        went = rot(between(ahead[:-1], ahead[1:]), looks[:-1])
        by = np.arctan2((np.cross(went, looks[1:]) * ahead[1:]).sum(-1), (went * looks[1:]).sum(-1))
        return np.append(0.0, by)

    def ease(self, circle):
        """Finds the way through the whole act that is the easiest one, without any haste."""
        count = self.body.count
        grid = np.arange(WAYS) * 2 * np.pi / WAYS
        cost, goes = self.costs(np.broadcast_to(grid, (count, WAYS))), self.goes()
        moments = np.arange(count)
        if not circle:
            # It begins and ends as it did, for whatever comes before and after it.
            over = np.degrees([it.beyond(it.angles(it.of(self.body)))[[0, -1]] for it in self.joints])
            for end, far in zip((0, -1), over.T):
                if max(far[:2]) < WRUNG and far[2] < BENT:
                    cost[end] = cost[end] + 200 * (1 - np.cos(grid))
        else:
            # Around and around, and what counts is the one in the middle.
            moments = np.tile(np.arange(count - 1), 3)
            goes[0] = goes[-1]
        steps = grid[:, None] - grid[None]
        total, came = cost[moments[0]].copy(), []
        for moment in moments[1:]:
            ways = total[None] + HASTE * wrapped(steps + goes[moment]) ** 2
            came.append(ways.argmin(1))
            total = ways.min(1) + cost[moment]
        path = [int(total.argmin())]
        for it in reversed(came):
            path.append(int(it[path[-1]]))
        path = grid[np.array(path[::-1])]
        # As it is seen from the trunk that goes softly, whatever it did before.
        by = goes[moments]
        by[0] = 0.0
        was = np.cumsum(by)
        now = path[0] + np.append(0.0, np.cumsum(wrapped(np.diff(path) + by[1:])))
        angle = soft(now, 2.5) - was
        # Where it may stay it stays exactly. Far from there it is on its way, one way round or the other.
        moved, angle = soft((np.abs(wrapped(path)) > 1e-6).astype(float), 4), wrapped(angle)
        angle = angle * np.maximum(ease(moved * 3), ease(np.abs(angle) / np.radians(40) - 1))
        if circle:
            angle = angle[count - 1 : 2 * (count - 1)]
            angle = np.append(angle, angle[0])
        upper, lower = self.swung(angle[:, None])
        body, rig = self.body, self.body.rig
        for name, turn in zip(self.names, (upper[:, 0], lower[:, 0])):
            bone = rig.index[self.side + name]
            more = mul(turn, back(body.turns[:, bone]))
            # Whatever else hangs on it goes along.
            for it, parent in enumerate(rig.parents):
                if parent == bone and rig.names[it] not in (self.side + self.names[1], self.side + self.names[2]):
                    body.turns[:, it] = mul(more, body.turns[:, it])
            body.turns[:, bone] = turn
        return float(np.degrees(np.abs(angle).max()))


def loose(body, side, down):
    """A foot in the air hangs from its shin and goes along with it, if something else has been said
    that no ankle can do."""
    foot, toes = side + "Foot", side + "ToeBase"
    joint = Joint(body.rig, side, "Foot")
    angles, much = joint.angles(joint.of(body)), np.radians(WRUNG)
    held = angles + soft(np.clip(angles, joint.least - much, joint.most + much) - angles, 1.5)
    # It lands as it has been said.
    share = ease(soft(1.0 - np.asarray(down, float), 3) * 2.2 - 1.1)
    turn = mixed(body[foot], mul(body[side + "Leg"], joint.turn(held)), share)
    bend = mul(back(body[foot]), body[toes])
    body[foot], body[toes] = turn, mul(turn, bend)


def eased(body, circle=False, down=None):
    """Swings elbows and knees to where joints allow them to be, and tells which ones."""
    done = []
    worst = lambda joints: [np.degrees(it.beyond(it.angles(it.of(body))).max()) for it in joints]
    for foot, (side, _) in enumerate(SIDES):
        for names in LIMBS:
            limb = Limb(body, side, names)
            was = worst(limb.joints)
            if max(was[:2]) > WRUNG or (limb.is_arm and was[2] > BENT):
                turns = body.turns.copy()
                by = limb.ease(circle)
                if sum(worst(limb.joints)) > sum(was) - WRUNG:
                    # That would not have helped.
                    body.turns[:] = turns
                else:
                    done.append((side + names[0], by))
        ankle = [Joint(body.rig, side, "Foot")]
        if down is not None and worst(ankle)[0] > WRUNG:
            loose(body, side, down[:, foot])
            done.append((side + "Foot", 0.0))
    return done
