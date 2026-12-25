"""Somebody in movement: how every bone is turned at each moment, and where the hips are.
Turns count from the relaxed stand, in the world, so that the same words do the same to both
skeletons. Hands and feet can be sent to places, and the rest follows."""

import numpy as np

from rigs import SIDES, X, Y, Z, about, back, frame, mul, rot, unit
from turns import mixed, soft, soft_turns, steady, twist_of

RATE = 60
STILL = np.array([0.0, 0, 0, 1])
TRUNK = ("Hips", "Spine", "Spine1", "Spine2", "Neck", "Head")


def bent(first, second, reach):
    """The angle at the root of a limb of two bones that has to reach so far, between the
    first bone and the way there."""
    reach = np.clip(reach, abs(first - second) + 1e-4, first + second - 1e-4)
    return np.arccos(np.clip((first**2 + reach**2 - second**2) / (2 * first * reach), -1, 1))


def swung_to(pole, wish, ahead, share):
    """Turns where an elbow or a knee looks towards `wish`, around the way from its root to its
    end. It goes around and never straight across, where it would flip from one side to the
    other. A limb that is straight says little about where it looks, so that the moments
    around it count as well."""
    pole = soft(pole, 3) + 0.004 * unit(wish)
    pole, wish = unit(pole - ahead * (pole * ahead).sum(-1, keepdims=True)), unit(wish)
    angle = np.arctan2((np.cross(pole, wish) * ahead).sum(-1), (pole * wish).sum(-1))
    angle = np.unwrap(angle)
    angle = angle - 2 * np.pi * np.round((angle * share).sum() / max(share.sum(), 1e-6) / (2 * np.pi))
    return rot(about(ahead, angle * share), pole)


def between_all(first, second, share):
    """Mixes turns moment by moment, the same way round all the time."""
    return mul(partly(mul(second, back(first)), share), first)


def partly(turn, share):
    """As much of a turn as `share` says, the same way round all the time: which way is the
    shorter one may change on the way."""
    turn, share = steady(turn), np.broadcast_to(np.asarray(share, float), (len(turn),))
    turn = turn * (-1 if (turn[:, 3] * share * (1.05 - share)).sum() < 0 else 1)
    long = np.linalg.norm(turn[:, :3], axis=-1)
    angle = 2 * np.arctan2(long, turn[:, 3])
    axis = np.where(long[:, None] > 1e-6, turn[:, :3] / np.maximum(long, 1e-6)[:, None], X)
    return about(axis, angle * share)


class Body:
    def __init__(self, rig, count):
        self.rig, self.count = rig, count
        self.turns = np.tile(STILL, (count, len(rig.names), 1))
        self.hips = np.tile(rig.at("Hips"), (count, 1))

    # Reading.

    def __getitem__(self, name):
        return self.turns[:, self.rig.index[name]]

    def __setitem__(self, name, turn):
        self.turns[:, self.rig.index[name]] = turn

    def copy(self):
        it = Body(self.rig, self.count)
        it.turns, it.hips = self.turns.copy(), self.hips.copy()
        return it

    def cut(self, start, end):
        """The moments from `start` to `end`, both in seconds."""
        a, b = round(start * RATE), min(round(end * RATE) + 1, self.count)
        it = Body(self.rig, b - a)
        it.turns, it.hips = self.turns[a:b].copy(), self.hips[a:b].copy()
        return it

    def places(self):
        """Where each bone begins."""
        rig, place = self.rig, np.zeros((self.count, len(self.rig.names), 3))
        for bone, parent in enumerate(rig.parents):
            place[:, bone] = self.hips if parent < 0 else place[:, parent] + rot(self.turns[:, parent], rig.offset[bone])
        return place

    def at(self, name, off=(0.0, 0, 0)):
        """Where something is that hangs on a bone, so far from where the bone begins."""
        rig, bone = self.rig, self.rig.index[name]
        place = rot(self.turns[:, bone], np.asarray(off, float))
        while rig.parents[bone] >= 0:
            place = place + rot(self.turns[:, rig.parents[bone]], rig.offset[bone])
            bone = rig.parents[bone]
        return place + self.hips

    # Moving.

    def carry(self, name, turn):
        """Turns a bone by so much more, and everything that hangs on it."""
        rig, bone = self.rig, self.rig.index[name]
        hangs = {bone}
        for it, parent in enumerate(rig.parents):
            if parent in hangs:
                hangs.add(it)
        for it in hangs:
            self.turns[:, it] = mul(turn, self.turns[:, it])

    def put(self, name, turn, share=1.0):
        """Turns a bone to be so, and what hangs on it with it, or as much of the way as
        `share` says."""
        whole = mul(turn, back(self[name]))
        self.carry(name, partly(whole, np.broadcast_to(np.asarray(share, float), (self.count,))))

    def trunk(self, pelvis=None, belly=None, chest=None):
        """Pelvis and chest in the world, with the back bent evenly between them. Arms and
        head go along with the chest, legs stay as they are."""
        legs = {n: self[n].copy() for s, _ in SIDES for n in (s + "UpLeg", s + "Leg", s + "Foot", s + "ToeBase")}
        old = self["Spine2"].copy()
        pelvis = self["Hips"] if pelvis is None else pelvis
        chest = self["Spine2"] if chest is None else chest
        pelvis, chest = (np.broadcast_to(it, (self.count, 4)) for it in (pelvis, chest))
        more = mul(chest, back(old))
        for bone, name in enumerate(self.rig.names):
            if name not in TRUNK[:3] and name not in legs:
                self.turns[:, bone] = mul(more, self.turns[:, bone])
        self["Hips"] = pelvis
        self["Spine"] = mixed(pelvis, chest, 0.30)
        self["Spine1"] = mixed(pelvis, chest, 0.66)
        self["Spine2"] = chest
        for name, turn in legs.items():
            self[name] = turn

    def reach(self, side, place, share=1.0, elbow=None, keep=True):
        """Sends a wrist to a place. The elbow goes towards `elbow` seen from the shoulder,
        or stays on the side where it is. The hand keeps the way it is turned, or goes
        along with the forearm."""
        rig, count = self.rig, self.count
        share = np.broadcast_to(np.asarray(share, float), (count,))
        arm, fore, hand = side + "Arm", side + "ForeArm", side + "Hand"
        shoulder, was = self.at(arm), self.at(hand)
        place = np.broadcast_to(np.asarray(place, float), (count, 3))
        target = was + (place - was) * share[:, None]
        way = target - shoulder
        far = np.linalg.norm(way, axis=-1)
        # A little short of straight, and softly so.
        most = 0.995 * rig.arm
        far = np.where(far > 0.94 * most, most - 0.06 * most * np.exp(-(far - 0.94 * most) / (0.06 * most)), far)
        ahead = unit(way)
        old = self.at(fore) - shoulder
        pole = old - ahead * (old * ahead).sum(-1, keepdims=True)
        if elbow is not None:
            wish = np.broadcast_to(np.asarray(elbow, float), (count, 3))
            wish = wish - ahead * (wish * ahead).sum(-1, keepdims=True)
            pole = swung_to(pole, wish, ahead, share)
        pole = unit(pole)
        angle = bent(rig.upper, rig.fore, far)[:, None]
        upper = np.cos(angle) * ahead + np.sin(angle) * pole
        lower = unit(ahead * far[:, None] - upper * rig.upper)
        hinge = unit(np.cross(upper, lower))
        self.limb(side, upper, lower, hinge, None if keep else True)

    def limb(self, side, upper, lower, hinge, with_hand=None):
        """Turns the bones of an arm to point so, with the elbow bending around `hinge`."""
        rig, arm, fore, hand = self.rig, side + "Arm", side + "ForeArm", side + "Hand"
        fingers = [
            bone for bone, name in enumerate(rig.names) if name.startswith(side) and rig.parents[bone] >= 0
            and self.hangs(bone, rig.index[hand])
        ]
        held = back(self[fore])
        rest = frame(rig.way(arm, fore), rig.hinge[side])
        self[arm] = mul(frame(upper, hinge), back(rest))
        rest = frame(rig.way(fore, hand), rig.hinge[side])
        self[fore] = mul(frame(lower, hinge), back(rest))
        if with_hand:
            more = mul(self[fore], held)
            for bone in [rig.index[hand], *fingers]:
                self.turns[:, bone] = mul(more, self.turns[:, bone])
        self.roll(side)

    def hangs(self, bone, on):
        parents = self.rig.parents
        while bone >= 0:
            if parents[bone] == on:
                return True
            bone = parents[bone]
        return False

    def roll(self, side, share=0.5):
        """The forearm takes half of how far the hand is rolled against it, so that no
        wrist is wrung."""
        rig, fore, hand = self.rig, side + "ForeArm", side + "Hand"
        along = unit(rot(self[fore], rig.way(fore, hand)))
        # The forearm as it is without any roll, from its elbow.
        hinge = rot(self[side + "Arm"], rig.hinge[side])
        bare = mul(frame(along, hinge), back(frame(rig.way(fore, hand), rig.hinge[side])))
        twist = np.unwrap(twist_of(mul(self[hand], back(bare)), along))
        twist = twist - 2 * np.pi * np.round(np.median(twist) / (2 * np.pi))
        self[fore] = mul(about(along, share * twist), bare)

    def hand(self, side, points=None, palm=None, share=1.0):
        """Where the fingers of a hand point, and where its palm looks."""
        rig, name = self.rig, side + "Hand"
        points = rot(self[name], rig.points[side]) if points is None else np.broadcast_to(
            np.asarray(points, float), (self.count, 3),
        )
        palm = rot(self[name], rig.palm[side]) if palm is None else np.broadcast_to(np.asarray(palm, float), (self.count, 3))
        self.put(name, mul(frame(points, palm), back(rig.hands[side])), share)
        self.roll(side)

    def touch(self, side, spot, points, palm, share=1.0, elbow=None, along=0.085, out=0.028):
        """Lays a hand on a place: the middle of its palm comes there, and it points and looks
        as said."""
        count = self.count
        points = unit(np.broadcast_to(np.asarray(points, float), (count, 3)))
        palm = np.broadcast_to(np.asarray(palm, float), (count, 3))
        palm = unit(palm - points * (palm * points).sum(-1, keepdims=True))
        self.reach(side, np.asarray(spot, float) - points * along - palm * out, share, elbow)
        self.hand(side, points, palm, share)

    def grip(self, side, share=1.0, **shape):
        """The shape of the fingers, see `Rig.fingers`. Each joint goes there by itself: those of
        a finger together may turn by more than half a circle, and the short way to such a turn
        is the wrong way round."""
        share = np.broadcast_to(np.asarray(share, float), (self.count,))
        turns = {side + "Hand": STILL, **self.rig.fingers(side, **shape)}
        before = {name: self[name].copy() for name in turns}
        for name in list(turns)[1:]:
            holds = self.rig.names[self.rig.parents[self.rig.index[name]]]
            bends = mixed(mul(back(before[holds]), before[name]), mul(back(turns[holds]), turns[name]), share)
            self[name] = mul(self[holds], bends)

    def step(self, side, place, turn=None, share=1.0, knee=None):
        """Sends an ankle to a place, with the foot turned so, and bends the leg for it."""
        rig, count = self.rig, self.count
        share = np.broadcast_to(np.asarray(share, float), (count,))
        thigh, shin, foot = side + "UpLeg", side + "Leg", side + "Foot"
        hip, was = self.at(thigh), self.at(foot)
        target = was + (np.broadcast_to(np.asarray(place, float), (count, 3)) - was) * share[:, None]
        way = target - hip
        far = np.linalg.norm(way, axis=-1)
        # Softly up to its full length: a knee that locks jumps when it lets go.
        far = np.where(far > 0.985 * rig.leg, rig.leg * (0.9985 - 0.0135 * np.exp(-(far / rig.leg - 0.985) / 0.0135)), far)
        ahead = unit(way)
        old = self.at(shin) - hip
        pole = old - ahead * (old * ahead).sum(-1, keepdims=True)
        # A straight leg says nothing about its knee: then it is where the toes point.
        toes = rot(self[thigh], Z)
        toes = toes - ahead * (toes * ahead).sum(-1, keepdims=True)
        pole = pole + 0.02 * unit(toes)
        if knee is not None:
            wish = np.broadcast_to(np.asarray(knee, float), (count, 3))
            wish = wish - ahead * (wish * ahead).sum(-1, keepdims=True)
            pole = swung_to(pole, wish, ahead, share)
        pole = unit(pole)
        angle = bent(rig.thigh, rig.shin, far)[:, None]
        upper = np.cos(angle) * ahead + np.sin(angle) * pole
        lower = unit(ahead * far[:, None] - upper * rig.thigh)
        self.leg(side, upper, lower, pole)
        if turn is not None:
            self.sole(side, turn, share)

    def leg(self, side, upper, lower, pole):
        """Turns the bones of a leg to point so. `pole` is where the knee looks."""
        rig, thigh, shin, foot = self.rig, side + "UpLeg", side + "Leg", side + "Foot"
        # Both bend around the same axis, however far that is.
        hinge = unit(np.cross(pole, unit(upper * rig.thigh + lower * rig.shin)))
        for name, end, way in ((thigh, shin, upper), (shin, foot, lower)):
            self[name] = mul(frame(way, np.cross(way, hinge)), back(frame(rig.way(name, end), Z)))

    def sole(self, side, turn, share=1.0):
        """How a foot is turned in the world, with its toes. Unturned it stands flat and
        points straight ahead, more or less."""
        share = np.broadcast_to(np.asarray(share, float), (self.count,))
        bend = mul(back(self[side + "Foot"]), self[side + "ToeBase"])
        self[side + "Foot"] = mixed(self[side + "Foot"], np.broadcast_to(turn, (self.count, 4)), share)
        self[side + "ToeBase"] = mul(self[side + "Foot"], bend)

    def toes(self, side, bend):
        """How far the toes are bent up against the foot, in radians."""
        self[side + "ToeBase"] = mul(self[side + "Foot"], about(-X, np.broadcast_to(np.asarray(bend, float), (self.count,))))

    # What the head does.

    def nod(self, degrees, share=0.4):
        """Lowers the chin by so much, the neck by `share` of that."""
        turn = lambda name, part: about(
            rot(self[name], X), np.radians(np.broadcast_to(np.asarray(degrees, float), (self.count,)) * part),
        )
        self.carry("Neck", turn("Neck", share))
        self.carry("Head", turn("Head", 1 - share))

    def face(self, way, share=1.0):
        """Turns the head to look along `way`, and the neck half as far."""
        share = np.broadcast_to(np.asarray(share, float), (self.count,))
        way = unit(np.broadcast_to(np.asarray(way, float), (self.count, 3)))
        # Straight up on the shoulders again, and then where it should look.
        flat = np.hypot(way[:, 0], way[:, 2])
        turn = mul(about(Y, np.arctan2(way[:, 0], way[:, 2])), about(X, -np.arctan2(way[:, 1], flat)))
        neck = mixed(self["Spine2"], turn, 0.5)
        self.put("Neck", neck, share)
        self.put("Head", turn, share)

    # Over time.

    def smooth(self, seconds, names=None):
        for bone, name in enumerate(self.rig.names):
            if names is None or name in names:
                self.turns[:, bone] = soft_turns(self.turns[:, bone], seconds * RATE)
        if names is None:
            self.hips = soft(self.hips, seconds * RATE)

    def mix(self, other, share):
        """Becomes the other one, as far as `share` says. Every bone turns against its
        parent on the way, so that limbs keep their length."""
        share = np.broadcast_to(np.asarray(share, float), (self.count,))
        parents = self.rig.parents
        local = lambda it, bone: it.turns[:, bone] if parents[bone] < 0 else mul(
            back(it.turns[:, parents[bone]]), it.turns[:, bone],
        )
        turns = [between_all(local(self, bone), local(other, bone), share) for bone in range(len(parents))]
        for bone, parent in enumerate(parents):
            self.turns[:, bone] = turns[bone] if parent < 0 else mul(self.turns[:, parent], turns[bone])
        self.hips = self.hips + (other.hips - self.hips) * share[:, None]
        return self
