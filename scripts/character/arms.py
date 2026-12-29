"""His arms. They swing as the performer's do, at every moment, and hang where his own body leaves
room for them. What is changed is the same for all of a take: how far an upper arm and a forearm point
out, which way the plane faces in which each swings, how far the elbows are bent and the palms turned.
So nothing of the swing itself is lost, and nothing is added. Only what would look like wings, and what
would go through him, is changed for a moment of its own.
"""

import numpy as np

from room import since
from turns import X, Y, Z, about, angle_about, back, between, chain, ease, hanging, mixed, mul, rot, soft, soft_turns, twist_of, unit, yaw

SIDES = (("Left", 1.0), ("Right", -1.0))
# How much further out an upper arm points in front of him than behind him, and how much further in a
# forearm, in degrees, from straight down to straight ahead. Everybody's elbows are closest to them at the
# back, and the thicker somebody's back is, the less so.
PLANES = dict(Arm=4.0, ForeArm=-15.0)
# How far such a plane is turned for that at most, in degrees.
TURNS = 15.0
# How far his forearms point out where they hang straight down, in degrees, over all of a take.
BESIDE = 2.0
# The air between an arm and what is beside it, in metres, and how far out an upper arm points at least and
# at most to have that for two thirds of a take, in degrees. Where that is not enough, as his hips come to
# the side past which a hand swings, an upper arm and a forearm point so much further out for a moment. A
# hand may touch the cloth.
AIR = dict(Arm=0.006, ForeArm=-0.004)
OUT, MORE = (9.0, 17.0), dict(Arm=4.0, ForeArm=11.0)
# How far from straight down an upper arm and a forearm point at most while he walks and while he runs or is
# in the air, in degrees, and how much is left of what goes beyond: whoever brakes hard throws his arms up,
# and that looks frightened.
RAISED = dict(Arm=(38.0, 60.0), ForeArm=(88.0, 113.0))
STILL = 0.15
# How far to the sides of that an upper arm and a forearm may go before it looks like open arms, in
# degrees, and how much is left of what goes beyond: on the ground, and high up in a leap.
OPEN = dict(Arm=8.0, ForeArm=9.0)
KEEPS = (0.15, 0.25)
# The collar bones of the recordings never move. They go along with an arm that swings, by so much of
# its way.
GIRDLE = 0.22
# How much of how a wrist bends and of how a palm turns is left, about its middle.
WRISTS, PALMS = 0.6, 0.6


def middle(it, share):
    """The mean of something over those moments that count."""
    return float((it * share).sum() / max(share.sum(), 1e-6))


def slope(along, it, share):
    """How much more something is for each step along something else, as far as it goes along that at all."""
    a, b = along - middle(along, share), it - middle(it, share)
    return middle(a * b, share) / (middle(a * a, share) + 0.01)


class Arms:
    """Both arms of a take. `fit` holds how he is turned, and is told how his arms are."""

    def __init__(self, fit, room=None):
        self.fit, self.bones = fit, fit.character.bones
        flat = about(Y, yaw(rot(fit.chest, Z)))
        self.across, self.ahead = rot(flat, X), rot(flat, Z)
        for side, left in SIDES:
            self.swings(side, left)
            if room:
                self.hangs(room, side, left)
            self.hinges(side)

    def angles(self, way, left):
        """How far something that hangs points ahead of straight down, as the sine of it, and out in degrees."""
        return (way * self.ahead).sum(-1), np.degrees(np.arcsin(np.clip(left * (way * self.across).sum(-1), -1, 1)))

    def put(self, way, left, more):
        """The turn that makes something point further out, by so many degrees, without going ahead or back."""
        now = np.arcsin(np.clip((way * self.across).sum(-1), -1, 1))
        flat = unit(way - (way * self.across).sum(-1, keepdims=True) * self.across)
        then = now + left * np.radians(more)
        return between(way, np.cos(then)[:, None] * flat + np.sin(then)[:, None] * self.across)

    def lowered(self, part, way):
        """The turn that brings a part down that is up too high."""
        off = np.degrees(np.arccos(np.clip(-way[:, 1], -1, 1)))
        walks, runs = RAISED[part]
        most = walks + (runs - walks) * np.maximum(soft(self.fit.runs, 6), self.fit.aloft)
        beyond = (1 - STILL) * 3.0 * np.logaddexp(0, (off - most) / 3.0)
        return about(unit(np.cross(way, -Y) + 1e-6 * self.across), np.radians(beyond))

    def planes(self, part, way, left):
        """Turns the plane in which a part swings, the same at every moment."""
        ahead, out = self.angles(way, left)
        turn = np.clip(slope(ahead, out - PLANES[part] * ahead, self.share), -TURNS, TURNS)
        return rot(self.put(way, left, -turn * ahead * self.share), way)

    def closed(self, part, way, left):
        """What goes too far to the sides of its middle comes back."""
        _, out = self.angles(way, left)
        few, most, off = 2.0, OPEN[part], out - middle(out, self.share)
        beyond = few * (np.logaddexp(0, (off - most) / few) - np.logaddexp(0, (-off - most) / few))
        return rot(self.put(way, left, -(1 - KEEPS[0] - (KEEPS[1] - KEEPS[0]) * self.fit.aloft) * beyond), way)

    def bent(self, upper, lower):
        """How an upper arm and a forearm are turned that point there, seen from arms that hang straight
        down: an elbow is a hinge, and the upper arm is turned about its length to where the forearm
        goes. How they were filmed to be turned can't be used, because a straight arm does not show it
        and seems to spin."""
        aside = lambda it: it - upper * (it * upper).sum(-1, keepdims=True)
        bends = soft(aside(lower), 4) + 0.12 * np.cross(upper, self.across)
        hinge = np.cross(-upper, bends)
        return hanging(upper, bends), hanging(lower, np.cross(hinge, -lower))

    def swings(self, side, left):
        """How the arm goes on its own."""
        fit, seen, bones, manner = self.fit, self.fit.seen, self.bones, self.fit.manner
        rest = lambda a, b: unit(seen.rest[seen.index[side + b]] - seen.rest[seen.index[side + a]])
        upper, lower = rest("Arm", "ForeArm"), rest("ForeArm", "Hand")
        arm, fore = rot(seen.turn(side + "Arm"), upper), rot(seen.turn(side + "ForeArm"), lower)
        # How the hand is on the forearm: turned about it, and bent. Its markers tremble more than others.
        own = soft_turns(mul(back(self.bent(arm, fore)[1]), mul(seen.turn(side + "FingerBase"), hanging(lower, Z))), 3)
        twist = np.unwrap(twist_of(own, -Y))
        bend = mul(own, about(-Y, -twist))
        # What hangs on the upper arm comes down with it.
        down = self.lowered("Arm", arm)
        arm, fore = rot(down, arm), rot(down, fore)
        fore = rot(self.lowered("ForeArm", fore), fore)
        # An arm that is up has nothing to do with how it hangs.
        self.share = share = ease(((arm * -rot(fit.chest, Y)).sum(-1) - 0.05) / 0.35)
        arm, fore = (self.closed(part, self.planes(part, way, left), left) for part, way in (("Arm", arm), ("ForeArm", fore)))
        # An arm as thick as his is never straight: his elbows are bent more, by the same all the time.
        hinge = unit(np.cross(arm, fore) + 0.5 * np.cross(arm, self.ahead))
        fore = rot(about(hinge, np.radians(manner["elbows"]) * share), fore)
        # The forearms hang straight down beside him and come in towards the middle in front of him, over
        # all of the take.
        ahead, out = self.angles(fore, left)
        if share.sum() > 6:
            fore = rot(self.put(fore, left, (BESIDE - middle(out - PLANES["ForeArm"] * ahead, share)) * share), fore)
        swing = np.arctan2((arm * self.ahead).sum(-1), -arm[:, 1])
        girdle = -np.radians(manner["ahead"]) - GIRDLE * np.clip(swing, -0.9, 0.9) * share
        fit.set(side + "Shoulder", mul(fit.chest, about(Y, left * girdle)))
        above, below = self.bent(arm, fore)
        fit.set(side + "Arm", mul(above, self.rested(side, "Arm", "ForeArm")))
        fit.set(side + "ForeArm", mul(below, self.rested(side, "ForeArm", "Hand")))
        # The hand is in line with the forearm, and its palm to the thigh and a little to the back, over
        # all of the take. What it does beside that is the performer's.
        hand = self.rested(side, "Hand", "HandMiddle1")
        inward = np.radians(manner["palms_back"])
        wanted = rot(fit.chest, np.array([-left * np.cos(inward), 0, -np.sin(inward)]))
        off = angle_about(fore, rot(chain(below, about(-Y, twist), hand), fit.character.palms[side]), wanted)
        mean = np.arctan2(middle(np.sin(off), share), middle(np.cos(off), share))
        rest_ = np.angle(np.exp(1j * (off - mean)))
        twist = twist + (mean + (1 - PALMS) * np.clip(rest_, -1.2, 1.2)) * share
        fit.set(side + "Hand", chain(below, self.about_its_middle(bend), about(-Y, twist), hand))
        own = fit.character.hands[manner["fingers"]]
        for bone, name in enumerate(bones.names):
            if name.startswith(side + "Hand") and name != side + "Hand":
                fit.turn[:, bone] = mul(fit.turn[:, bones.parents[bone]], own[bone])

    def about_its_middle(self, bend):
        """A wrist that is straight on average and keeps some of what it does."""
        steady = bend * np.where(bend[:, 3:] < 0, -1.0, 1.0)
        mean = unit((steady * self.share[:, None]).sum(0) + np.array([0, 0, 0, 1e-6]))
        rest = mixed(np.array([0, 0, 0, 1.0]), mul(back(mean), steady), WRISTS)
        # A hand that does something with a raised arm goes on doing it.
        return mixed(steady, rest, self.share)

    def hangs(self, room, side, left):
        """The arm points out as far as it takes to have air beside him."""
        fit, bones, share = self.fit, self.bones, self.share
        some = np.arange(0, fit.count, 2 if fit.count < 900 else 3)
        weigh = share[some] > 0.5
        long = np.linalg.norm(bones.way(side + "Arm", side + "ForeArm"))

        def lacks(*parts):
            """How many degrees further out the first of these parts would have to point for all of them."""
            upright, places = back(about(Y, fit.face[some]))[:, None], fit.places(some)
            seen = mul(upright, since(bones, fit.turn[some])), rot(upright, places - places[:, :1]) + places[:, :1] * Y
            out = np.full(len(some), -30.0)
            for part in parts:
                free, below = room.left(side, part, *seen)
                lever = long if part != parts[0] else np.maximum(below, 0.1 if part == "Arm" else 0.18)
                out = np.maximum(out, np.degrees((AIR[part] - free) / lever))
            return out

        def turns(part, more):
            tip = "ForeArm" if part == "Arm" else "Hand"
            names = [side + part] if part == "Arm" else [it for it in bones.names if it.startswith((side + part, side + tip))]
            fit.turned(names, self.put(self.way(side, part, tip), left, more * share))

        # The same for all of the take.
        own = middle(self.angles(self.way(side, "Arm", "ForeArm"), left)[1], share)
        whole = least = OUT[0] - own
        turns("Arm", whole)
        for _ in range(3 if weigh.sum() > 5 else 0):
            more = np.clip(whole + np.percentile(lacks("Arm", "ForeArm")[weigh], 65), least, OUT[1] - own) - whole
            turns("Arm", more)
            whole += more
        # And for a moment, coming and going within a quarter of a second.
        for part, parts in (("Arm", ("Arm", "ForeArm")), ("ForeArm", ("ForeArm",))):
            extra = np.zeros(fit.count)
            for _ in range(3):
                wanted = np.interp(np.arange(fit.count), some, lacks(*parts)) + extra
                wanted = np.max([np.roll(np.pad(wanted, 8, "edge"), it)[8:-8] for it in range(-5, 6)], axis=0)
                wanted = soft(np.clip(wanted, 0, MORE[part]), 5)
                turns(part, wanted - extra)
                extra = wanted

    def way(self, side, part, tip):
        """Where a part points."""
        a, b = self.fit.joints(side + part, side + tip)
        return unit(b - a)

    def rested(self, side, part, tip):
        """From how a part is turned at rest to where it hangs straight down."""
        return back(hanging(self.bones.way(side + part, side + tip), Z))

    def hinges(self, side):
        """Turns both parts about their length: the upper arm to where the elbow bends now, and the forearm
        half of the way from there to the hand."""
        fit = self.fit
        above, below = self.bent(self.way(side, "Arm", "ForeArm"), self.way(side, "ForeArm", "Hand"))
        fit.set(side + "Arm", mul(above, self.rested(side, "Arm", "ForeArm")))
        fore, lower = mul(below, self.rested(side, "ForeArm", "Hand")), unit(self.bones.way(side + "ForeArm", side + "Hand"))
        twist = np.unwrap(twist_of(mul(back(fore), fit.turn_since(side + "Hand")), lower))
        twist -= 2 * np.pi * np.round(np.median(twist) / (2 * np.pi))
        fit.set(side + "ForeArm", mul(fore, about(lower, 0.5 * twist)))
