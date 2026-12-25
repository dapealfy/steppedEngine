"""Gives the people of the story arms of their own, down to fingers that bend one by one. They are
those of the player's character, which cast_arms.py has taken over, as long and as heavy as theirs,
and with a skin of their own.

    python cast_hands.py CACHE OUT bobby ...

reads `CACHE/basis-SEX.npz`, `CACHE/cast/arm.npz` and the picture of the skin of their body that
cast_heads.py has painted, `OUT/cast-NAME.png`. It writes `OUT/hands-NAME.part`, `OUT/hands-NAME-colour.png`,
whose alpha says how much each place shines, and `OUT/hands-NAME-bumps.png`. The bones of their fingers
follow after all others, see crates/render/src/crowd/fingers.rs.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np
from scipy import ndimage
from scipy.spatial import cKDTree

import surface as F
from basis import Basis
from cast_paint import GREY, noise, read_picture
from match import NAMES, normals_of, smooth

SIZE = (2048, 1024)
FINGERS = ("Thumb", "Index", "Middle", "Ring", "Pinky")
# The first number of a bone that only these arms have, and how many of them each side has: three for
# each finger, and two that turn the lower arm along with the hand.
FIRST, MORE = 64, 17
# How heavy each is, as mix.rs has it. How large their hands are and how thick their fingers, how much one
# sees veins and hair, how old their skin is, and how many spots it has. Nobody needs their arms where
# they are inside of sleeves, which end there on the way from the shoulder over 1 at the elbow to 2 at
# the wrist.
PEOPLE = {
    "bobby": dict(build=1.0, size=1.0, thick=1.10, veins=0.25, hair=0.30, years=0.35, spots=0.15, sleeves=0.65),
    "udin": dict(build=-0.55, size=0.98, thick=0.94, veins=0.55, hair=0.15, years=0.0, spots=0.0, sleeves=1.65),
    "tini": dict(build=0.95, size=0.96, thick=0.98, veins=0.35, hair=0.0, years=0.7, spots=0.4, sleeves=0.87),
    "nyoman": dict(build=-0.5, size=0.98, thick=0.98, veins=1.0, hair=0.15, years=1.0, spots=0.9, sleeves=0.69),
    "togar": dict(build=0.75, size=1.06, thick=1.12, veins=0.55, hair=0.7, years=0.1, spots=0.1, sleeves=0.73),
    "gede": dict(build=-0.45, size=1.0, thick=0.95, veins=1.0, hair=0.2, years=0.9, spots=0.8, sleeves=0.63),
    "komang": dict(build=0.9, size=1.0, thick=1.06, veins=0.55, hair=0.0, years=0.65, spots=0.35, sleeves=0.60),
    "kadek": dict(build=-0.6, size=0.98, thick=0.92, veins=0.45, hair=0.1, years=0.0, spots=0.0, sleeves=1.65),
    "lex": dict(build=-0.1, size=1.03, thick=1.02, veins=0.75, hair=0.55, years=0.6, spots=0.5, sleeves=0.80, bands=True),
    "rusli": dict(build=0.8, size=1.04, thick=1.12, veins=0.80, hair=0.35, years=0.55, spots=0.45, sleeves=0.30),
}

# The bands around a wrist, from the hand up: how broad each is, how loose, and where its ends hang out.
# Then their colours, and how those are spread, and where in the picture their strips begin.
BANDS = (
    (0.0075, 0.0022, 21), (0.0050, 0.0012, 6), (0.0125, 0.0016, 0), (0.0080, 0.0008, 29), (0.0060, 0.0014, 14), (0.0045, 0.0004, 2),
    (0.0090, 0.0010, 24), (0.0055, 0.0008, 0), (0.0110, 0.0005, 0), (0.0070, 0.0009, 10), (0.0050, 0.0006, 18), (0.0075, 0.0003, 32),
)
PATTERNS = (
    ((186, 74, 104), (222, 190, 176), "edges"), ((52, 122, 132), (196, 200, 180), "zigzag"), ((206, 198, 178), (120, 108, 150), "paper"),
    ((44, 46, 54), (176, 160, 120), "blocks"), ((214, 162, 62), (70, 54, 44), "dots"), ((150, 52, 46), (206, 176, 92), "stripes"),
    ((74, 62, 118), (188, 172, 196), "blocks"), ((104, 146, 92), (214, 190, 86), "stripes"), ((196, 104, 58), (220, 200, 170), "paper"),
    ((56, 82, 142), (206, 206, 200), "zigzag"), ((128, 92, 62), (72, 48, 34), "stripes"), ((112, 166, 172), (206, 88, 78), "blocks"),
)
STRIPS = 772
# From here up no sleeve hides where an arm begins.
BARE = 0.45

unit = lambda it: it / np.maximum(np.linalg.norm(it, axis=-1, keepdims=True), 1e-12)
dot = lambda a, b: np.einsum("...i,...i->...", a, b)


def frame(along, across):
    """The matrix whose columns are `along`, what is closest to `across`, and what stands on both."""
    x = unit(np.asarray(along, float))
    y = unit(across - x * dot(x, across))
    return np.stack([x, y, np.cross(x, y)], 1)


def onto(start, end):
    """The shortest turn from one direction to another."""
    axis, c = np.cross(start, end), dot(start, end)
    k = np.array([[0.0, -axis[2], axis[1]], [axis[2], 0.0, -axis[0]], [-axis[1], axis[0], 0.0]])
    return np.eye(3) + k + k @ k / (1.0 + c)


def around(axis, angle, ways):
    """Some directions, each turned by its own angle around the same axis."""
    c, s = np.cos(angle)[:, None], np.sin(angle)[:, None]
    return ways * c + np.cross(axis, ways) * s + axis * dot(ways, axis)[:, None] * (1.0 - c)


class Bones:
    """An arm as a line with a bend: where a place is along it, from 0 at the shoulder over 1 at the
    elbow to 2 at the wrist, and which place on the line that is."""

    def __init__(self, shoulder, elbow, wrist):
        self.joints = [shoulder, elbow, wrist]
        self.upper, self.lower = unit(elbow - shoulder), unit(wrist - elbow)
        self.long = np.linalg.norm(elbow - shoulder), np.linalg.norm(wrist - elbow)
        self.bend = unit(self.upper + self.lower)

    def share(self, places):
        """How far a place belongs to the lower arm."""
        return smooth(-0.045, 0.045, (places - self.joints[1]) @ self.bend)

    def __call__(self, places):
        much = self.share(places)
        first = (places - self.joints[0]) @ self.upper / self.long[0]
        second = (places - self.joints[1]) @ self.lower / self.long[1]
        line = (1.0 - much)[:, None] * (self.joints[0] + (first * self.long[0])[:, None] * self.upper)
        line += much[:, None] * (self.joints[1] + (second * self.long[1])[:, None] * self.lower)
        way = unit((1.0 - much)[:, None] * self.upper + much[:, None] * self.lower)
        return (1.0 - much) * first + much * (1.0 + second), line, way

    def thickness(self, places):
        """How far an arm reaches to all sides of the line, for each part of it: its middle there and
        its radius."""
        along, line, way = self(places)
        aside = unit(np.cross(way, [0.0, 0.0, 1.0]))
        ahead = np.cross(aside, way)
        flat = np.stack([dot(places - line, aside), dot(places - line, ahead)], 1)
        steps = np.arange(0.28, 2.05, 0.06)
        middle, radius = [], []
        for it in steps:
            near = flat[np.abs(along - it) < 0.06]
            low, high = np.quantile(near, 0.01, 0), np.quantile(near, 0.99, 0)
            middle.append(0.5 * (low + high))
            radius.append(0.5 * np.sqrt(np.prod(high - low)))
        middle, radius = (ndimage.gaussian_filter1d(np.array(it), 1.2, axis=0, mode="nearest") for it in (middle, radius))
        return steps, middle, radius


class Arm:
    """The left arm of the player's character."""

    def __init__(self, cache):
        held = np.load(os.path.join(cache, "cast", "arm.npz"))
        self.names = [str(it) for it in held["names"]]
        self.places, self.normals, self.faces = held["places"], held["normals"], held["faces"].astype(int)
        self.weights, self.joints, self.openness = held["weights"], held["joints"], held["openness"].astype(float)
        self.uv, self.old, self.picture = held["uv"], held["old"], held["picture"]
        hand, elbow = self.at("LeftHand"), self.at("LeftForeArm")
        # His hand bends a little above where its bone begins.
        self.wrist = hand - 0.022 * unit(hand - elbow)
        self.bones = Bones(self.at("LeftArm"), elbow, self.wrist)
        self.points = unit(self.at("LeftHandMiddle1") - hand)
        across = np.cross(self.at("LeftHandIndex1") - hand, self.at("LeftHandPinky1") - hand)
        self.palm = unit(across * -np.sign(across[0]))
        self.palm = unit(self.palm - self.points * dot(self.palm, self.points))
        self.of_fingers = np.stack([self.weights[:, self.names.index(it)] for it in self.finger_names()], 1)

    @staticmethod
    def finger_names():
        return [f"LeftHand{finger}{joint}" for finger in FINGERS for joint in (1, 2, 3)]

    def at(self, name):
        return self.joints[self.names.index(name)]


class Hands:
    """The arms of somebody in the story."""

    def __init__(self, cache, name):
        with open(os.path.join(HERE, "cast.json")) as file:
            self.sex = json.load(file)[name]["sex"]
        self.name, self.its = name, PEOPLE[name]
        self.arm, self.basis = Arm(cache), Basis(cache, self.sex)
        joints = [self.basis.joints[NAMES.index(it)] for it in ("LeftArm", "LeftForeArm", "LeftHand", "LeftFingers")]
        self.bones, self.wrist, self.points = Bones(*joints[:3]), joints[2], unit(joints[3] - joints[2])
        # The hand is turned as acts for the crowd expect it, with its palm towards the leg.
        arm = self.arm
        self.turn = frame(self.points, np.array([-1.0, 0.0, 0.0])) @ frame(arm.points, arm.palm).T
        self.size = self.its["size"] * (0.93 if self.sex == "female" else 1.05)
        self.places = self.fitted(arm.places)
        self.joints = self.hand(np.array([arm.at(it) for it in arm.finger_names()]))
        self.normals = normals_of(self.places, arm.faces)

    def hand(self, places):
        """Where places on his hand go."""
        return self.wrist + self.size * (places - self.arm.wrist) @ self.turn.T

    def fitted(self, places):
        """His arm on their bones, as thick as the arm of the body that it takes the place of."""
        his, own = self.arm.bones, self.bones
        turns = onto(his.upper, own.upper), onto(his.lower, own.lower)
        # All that the hand is turned further than that turns the lower arm along.
        aside = unit(np.cross(own.lower, [1.0, 0.0, 0.0]))
        after = self.turn @ turns[1].T @ aside
        after = unit(after - own.lower * dot(after, own.lower))
        twist = np.arctan2(dot(np.cross(aside, after), own.lower), dot(aside, after))
        alone = []
        for part, way, own_way in ((0, his.upper, own.upper), (1, his.lower, own.lower)):
            off = places - his.joints[part]
            along = off @ way
            off = (off - along[:, None] * way) @ turns[part].T
            if part:
                off = around(own_way, twist * smooth(0.05, 1.0, along / his.long[1]), off)
            alone.append(own.joints[part] + (along * own.long[part] / his.long[part])[:, None] * own_way + off)
        much = his.share(places)[:, None]
        placed = (1.0 - much) * alone[0] + much * alone[1]
        # As thick as theirs.
        body = self.basis.places + self.its["build"] * self.basis.heavier
        arms = self.basis.weights[:, [NAMES.index(it) for it in ("LeftArm", "LeftForeArm", "LeftHand")]].sum(1) > 0.5
        steps, goal_middle, goal = own.thickness(body[arms])
        _, middle, radius = own.thickness(placed)
        along, line, way = own(placed)
        side = unit(np.cross(way, [0.0, 0.0, 1.0]))
        ahead = np.cross(side, way)
        flat = np.stack([dot(placed - line, side), dot(placed - line, ahead)], 1)
        of = lambda it: np.stack([np.interp(along, steps, it[:, k]) for k in range(2)], 1)
        larger = np.interp(along, steps, goal / radius)
        print(f"{self.name}: arms {np.round(1000 * goal[[1, 7, 14, 20, 27]]).tolist()} mm thick instead of {np.round(1000 * radius[[1, 7, 14, 20, 27]]).tolist()}, "
              f"the lower one turned by {np.degrees(twist):.0f} degrees", flush=True)
        flat = of(goal_middle) + (flat - of(middle)) * larger[:, None]
        placed = placed + flat[:, :1] * side + flat[:, 1:] * ahead - (dot(placed - line, side)[:, None] * side + dot(placed - line, ahead)[:, None] * ahead)
        # What is inside of sleeves is a little thinner, so that it stays there.
        inside = smooth(self.its["sleeves"] + 0.01, self.its["sleeves"] - 0.09, along)
        placed -= (0.009 * inside)[:, None] * unit(placed - line)
        if self.its["sleeves"] < BARE:
            placed += self.shoulder(along)[:, None] * (self.on_skin(placed, along, body) - placed)
        beyond = (places - self.arm.wrist) @ his.lower
        much = smooth(-0.045, 0.012, beyond)[:, None]
        return (1.0 - much) * placed + much * self.hand(self.thicker(places))

    @staticmethod
    def shoulder(along):
        """How much a bare arm is still that of the shared body, which goes on above it."""
        return smooth(0.56, 0.37, along)

    def on_skin(self, places, along, body):
        """The same places, but on the skin of the shared body, and further up a little below that."""
        from cast_worn import Ground

        near = self.basis.weights[:, [NAMES.index(it) for it in ("LeftArm", "LeftForeArm")]].sum(1) > 0.25
        ground = Ground([(body, self.basis.triangles[near[self.basis.triangles].all(1)])])
        deep, places = 0.0004 + 0.0040 * smooth(0.27, 0.19, along), places.copy()
        for _ in range(4):
            high, out, _ = ground(places)
            places -= (high + deep)[:, None] * out
        return places

    def of_body(self, values):
        """What the shared body has close to each place of a bare arm."""
        body = self.basis.places + self.its["build"] * self.basis.heavier
        far, near = cKDTree(body).query(self.places, k=6)
        much = 1.0 / (far + 0.003) ** 2
        return np.einsum("nk,nkx->nx", much / much.sum(1, keepdims=True), values[near])

    def thicker(self, places):
        """His hand with thicker fingers, or thinner ones."""
        arm, much = self.arm, self.its["thick"] - 1.0
        result = places.copy()
        for index, name in enumerate(arm.finger_names()):
            joint = arm.at(name)
            following = arm.at(name[:-1] + str(int(name[-1]) + 1)) if name[-1] != "3" else 2 * joint - arm.at(name[:-1] + "2")
            way = unit(following - joint)
            off = places - joint
            off -= (off @ way)[:, None] * way
            result += (much * arm.of_fingers[:, index])[:, None] * off
        palm = 1.0 - arm.of_fingers.sum(1)
        off = places - arm.wrist
        off -= (off @ arm.points)[:, None] * arm.points
        return result + (0.5 * much * palm)[:, None] * off

    def held(self):
        """Which four bones hold each place, and how much."""
        arm = self.arm
        shares = np.zeros((len(arm.places), FIRST + MORE))
        lower = arm.bones.share(arm.places)
        beyond = (arm.places - arm.wrist) @ arm.bones.lower
        hand = smooth(-0.022, 0.018, beyond)
        along = (arm.places - arm.bones.joints[1]) @ arm.bones.lower / arm.bones.long[1]
        twist = 2.0 * np.clip((along - 0.10) / 0.82, 0.0, 1.0)
        shares[:, NAMES.index("LeftArm")] = 1.0 - lower
        shares[:, NAMES.index("LeftForeArm")] = lower * np.maximum(1.0 - twist, 0.0)
        shares[:, FIRST + 15] = lower * (1.0 - np.abs(twist - 1.0))
        shares[:, FIRST + 16] = lower * np.maximum(twist - 1.0, 0.0)
        shares *= (1.0 - hand)[:, None]
        shares[:, NAMES.index("LeftHand")] += hand
        fingers = arm.of_fingers.sum(1)
        shares *= (1.0 - fingers)[:, None]
        shares[:, FIRST : FIRST + 15] += arm.of_fingers
        if self.its["sleeves"] < BARE:
            much = self.shoulder(self.bones(self.places)[0])[:, None]
            shares *= 1.0 - much
            shares[:, : len(NAMES)] += much * self.of_body(self.basis.weights)
        bones = np.argsort(-shares, 1)[:, :4]
        much = np.take_along_axis(shares, bones, 1)
        much /= much.sum(1, keepdims=True)
        return np.where(much > 0.0, bones, 0), much

    def banded(self, seed=8):
        """The bands of all the festivals that somebody has been to, around the left wrist: for each how
        broad it is, its places, normals, where they are in its strip of the picture, and triangles."""
        luck, arm = np.random.default_rng(seed), self.arm
        back = -self.bones.lower
        near = self.places[np.abs((self.places - self.wrist) @ back - 0.04) < 0.09]
        steps = 34
        turn = 2.0 * np.pi * np.arange(steps) / steps
        result, up_to = [], 0.004
        for wide, loose, tails in BANDS:
            lean = luck.normal(0.0, 0.07 + 12.0 * loose, 2)
            side = unit(np.cross(back, [0.0, 0.0, 1.0]))
            axis = unit(back + lean[0] * side + lean[1] * np.cross(back, side))
            side = unit(np.cross(axis, [0.0, 0.0, 1.0]))
            ahead = np.cross(side, axis)
            middle = self.wrist + (up_to + 0.5 * wide) * back
            up_to += wide * luck.uniform(0.62, 0.95) + 0.0004
            # Around the arm it is as wide as that is in all directions, and what is loose hangs to one side.
            its = near[np.abs((near - middle) @ axis) < 0.5 * wide + 0.004] - middle
            flat = np.stack([its @ side, its @ ahead], 1)
            ways = np.stack([np.cos(turn), np.sin(turn)], 1)
            reach = ndimage.gaussian_filter1d((flat @ ways.T).max(0), 1.6, mode="wrap") + 0.0012 + luck.uniform(0.0, 0.0005)
            hangs = luck.uniform(0.0, 2.0 * np.pi)
            reach += loose * (1.0 + np.cos(turn - hangs))
            slope = 0.5 * (np.roll(reach, -1) - np.roll(reach, 1)) / (turn[1] - turn[0])
            line = middle + (reach * np.cos(turn) - slope * np.sin(turn))[:, None] * side + (reach * np.sin(turn) + slope * np.cos(turn))[:, None] * ahead
            line += (0.0016 * loose / 0.002 * np.sin(2.0 * turn + hangs))[:, None] * axis
            out = unit(ways[:, :1] * side + ways[:, 1:] * ahead)
            # Flat, with edges that are a little round.
            rim = np.array([[-0.5, 0.0], [-0.46, 0.5], [0.46, 0.5], [0.5, 0.0], [0.3, -0.45], [-0.3, -0.45]])
            around_, across = np.meshgrid(np.arange(steps + 1), np.arange(len(rim) + 1), indexing="ij")
            a, c = around_.ravel() % steps, across.ravel() % len(rim)
            places = line[a] + (rim[c, 0] * wide)[:, None] * axis + (rim[c, 1] * 0.0011)[:, None] * out[a]
            normals = unit(np.where(np.abs(rim[c, :1]) == 0.5, np.sign(rim[c, :1]), 0.3 * np.sign(rim[c, :1])) * axis + np.sign(rim[c, 1:]) * out[a])
            rows = np.arange((steps + 1) * (len(rim) + 1)).reshape(steps + 1, -1)
            p, q, r, s = rows[:-1, :-1].ravel(), rows[1:, :-1].ravel(), rows[1:, 1:].ravel(), rows[:-1, 1:].ravel()
            faces = np.concatenate([np.stack([p, q, r], 1), np.stack([p, r, s], 1)])
            uv = np.stack([0.95 * around_.ravel() / steps, np.clip(rim[c, 0] + 0.5, 0.03, 0.97)], 1)
            pieces = [(places, normals, uv, faces)]
            if tails:
                pieces += self.tails(line[tails], out[tails], axis, wide, luck)
            count, whole = 0, [[], [], [], []]
            for it in pieces:
                for own, value in zip(whole, (*it[:3], it[3] + count)):
                    own.append(value)
                count += len(it[0])
            places, normals, uv, faces = (np.concatenate(it) for it in whole)
            # Triangles look the same way as the normals of their corners.
            a, b, c = (places[faces[:, it]] for it in range(3))
            wrong = dot(np.cross(b - a, c - a), normals[faces].sum(1)) < 0.0
            faces[wrong] = faces[wrong][:, ::-1]
            result.append((places, normals, uv, faces, middle))
        return result

    def tails(self, at, out, axis, wide, luck):
        """What holds a woven band together: a small sleeve of plastic, and the two ends that hang out of it."""
        import cast_things as T

        ahead = unit(np.cross(axis, out))
        line = at + 0.0016 * out + np.linspace(-0.0042, 0.0042, 3)[:, None] * ahead
        places, faces = T.tube(line, 8, (0.0021, min(0.5 * wide, 0.0036)), up=out)
        # Its colour is at the end of the strip.
        pieces = [(places, normals_of(places, faces), np.tile([0.995, 0.5], (len(places), 1)), faces)]
        for sign in (1.0, -1.0):
            long, t = luck.uniform(0.016, 0.030), np.linspace(0.0, 1.0, 5)[:, None]
            line = at + 0.0014 * out + (0.0035 + long * t) * ahead * 1.0 + (0.0014 * sign - 0.25 * long * t * sign * luck.uniform(0.2, 1.0)) * axis
            line = line + (0.0016 + 0.35 * long * t**1.6 * luck.uniform(0.3, 1.0)) * out
            places, faces = T.tube(line, 4, (0.0005, 0.36 * wide), up=out)
            uv = np.stack([np.full(len(places), 0.90) + 0.05 * np.clip((places - at) @ ahead / 0.03, 0.0, 1.0), np.clip(0.5 + (places - at) @ axis / wide, 0.08, 0.92)], 1)
            pieces.append((places, normals_of(places, faces), uv, faces))
        return pieces

    def write(self, out):
        """Both arms, the right one a mirror image of the left one with the same picture."""
        arm = self.arm
        seen = (arm.bones(arm.places)[0][arm.faces] > self.its["sleeves"] - 0.11).any(1)
        faces, uv = arm.faces[seen].reshape(-1), arm.uv[seen].reshape(-1, 2)
        keys = np.concatenate([faces[:, None], np.round(uv * 65536.0).astype(int)], 1)
        _, first, corners = np.unique(keys, axis=0, return_index=True, return_inverse=True)
        which, uv = faces[first], uv[first]
        corners = corners.reshape(-1, 3)
        bones, weights = self.held()
        other = [NAMES.index(it.replace("Left", "Right")) for it in NAMES] + [0] * (FIRST - len(NAMES)) + list(range(FIRST + MORE, FIRST + 2 * MORE))
        count, mirror = len(which), np.array([-1.0, 1.0, 1.0])
        # Hands hang close to the body at rest, but hardly ever in a film.
        both = lambda left, right, kind: np.concatenate([left, right]).astype(kind)
        lists = dict(
            places=both(self.places[which], self.places[which] * mirror, "<f4"), normals=both(self.normals[which], self.normals[which] * mirror, "<f4"),
            uv=both(uv, uv, "<f4"), bones=both(bones[which], np.array(other)[bones[which]], "u1"), weights=both(weights[which], weights[which], "<f4"),
            openness=np.tile(np.maximum(arm.openness[which], 0.6), 2).astype("<f4"), heavier=np.zeros((2 * count, 3), "<f4"),
            corners=both(corners, corners[:, ::-1] + count, "<u4"),
        )
        if self.its.get("bands"):
            # They go with the skin that they lie on, each as a whole.
            tree, add = cKDTree(self.places), {key: [value] for key, value in lists.items()}
            shares = np.zeros((len(arm.places), FIRST + 2 * MORE))
            np.add.at(shares, (np.arange(len(shares))[:, None], bones), weights)
            total = 2 * count
            for index, (places, normals, uv, faces, middle) in enumerate(self.banded()):
                mean = shares[tree.query_ball_point(middle, 0.036)].mean(0)
                four = np.argsort(-mean)[:4]
                much = np.where(mean[four] > 0.02, mean[four], 0.0)
                x, y, wide, high = strip(index)
                many = len(places)
                own = dict(
                    places=places, normals=normals, uv=(np.array([x, y]) + uv * [wide, high]) / SIZE, bones=np.tile(np.where(much > 0.0, four, 0), (many, 1)),
                    weights=np.tile(much / much.sum(), (many, 1)), openness=np.full(many, 0.85), heavier=np.zeros((many, 3)), corners=faces + total,
                )
                for key, value in own.items():
                    add[key].append(value.astype(lists[key].dtype))
                total += many
            lists = {key: np.concatenate(value) for key, value in add.items()}
        names = arm.finger_names()
        rows = [dict(name=it, parent="LeftHand" if it[-1] == "1" else names[index - 1], at=at.round(5).tolist()) for index, (it, at) in enumerate(zip(names, self.joints))]
        header = dict(name=self.name, kind="hands", sex=self.sex, size=list(SIZE), bones=rows)
        F.write(os.path.join(out, f"hands-{self.name}.part"), header, lists)
        print(f"{self.name}: two arms of {len(corners)} triangles and {count} corners each", flush=True)


class Skin:
    """The picture of an arm. Everything on it is found where it lies on his."""

    def __init__(self, hands, out):
        self.hands, self.arm, self.its = hands, hands.arm, hands.its
        arm = self.arm
        face, share = F.drawn(arm.uv, SIZE)
        self.known = known = face >= 0
        self.own, s = face[known], share[known]
        much = np.concatenate([1.0 - s.sum(1, keepdims=True), s], 1)
        self.of = lambda values: np.einsum("nk,nk...->n...", much, values[arm.faces[self.own]])
        self.at, self.side = self.of(arm.places), unit(self.of(arm.normals))
        self.light = F.Picture(arm.picture).at(np.einsum("nk,nkx->nx", much, arm.old[self.own]).astype(np.float32), np.ones(len(self.at))).astype(float)
        self.fingers = self.of(arm.of_fingers)
        # How many metres one pixel is wide.
        tri = hands.places[arm.faces]
        size = np.linalg.norm(np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0]), axis=1)
        flat = arm.uv * SIZE
        u, v = flat[:, 1] - flat[:, 0], flat[:, 2] - flat[:, 0]
        self.metre = np.sqrt(size / np.maximum(np.abs(u[:, 0] * v[:, 1] - u[:, 1] * v[:, 0]), 1e-9))[self.own]
        self.high, self.shines = np.zeros(len(self.at)), np.zeros(len(self.at))
        self.goal = self.tone(out)
        self.above = self.of(hands.of_body(self.skin_of_body(out))) if self.its["sleeves"] < BARE else None

    def tone(self, out):
        """The colour that the arms of their body have."""
        basis = self.hands.basis
        picture = F.linear(read_picture(os.path.join(out, f"cast-{self.hands.name}.png"))[:, :, :3]).astype(float)
        lower = NAMES.index("LeftForeArm")
        mine = (basis.weights[basis.kept][:, :, lower] > 0.8).all(1)
        uv = basis.uv[mine].mean(1)
        side = len(picture)
        spots = picture[np.clip((uv[:, 1] * side).astype(int), 0, side - 1), np.clip((uv[:, 0] * side).astype(int), 0, side - 1)]
        return np.median(spots, 0)

    def skin_of_body(self, out):
        """The colour of the shared body at each of its corners."""
        basis = self.hands.basis
        picture = F.linear(read_picture(os.path.join(out, f"cast-{self.hands.name}.png"))[:, :, :3]).astype(float)
        side, result = len(picture), np.tile(self.goal, (len(basis.places), 1))
        spot = np.clip((basis.uv.reshape(-1, 2) * side).astype(int), 0, side - 1)
        result[basis.kept.reshape(-1)] = ndimage.uniform_filter(picture, (5, 5, 0))[spot[:, 1], spot[:, 0]]
        return result

    def flat(self, values, soft):
        """Some numbers, evened out over so many pixels of the picture."""
        picture = np.zeros((*self.known.shape, 1))
        picture[self.known, 0] = values
        return ndimage.gaussian_filter(F.filled(picture, self.known)[..., 0], soft)[self.known]

    def painted(self):
        its, light = self.its, self.light
        fingers = self.fingers.sum(1)
        on_hand = smooth(-0.03, 0.02, (self.at - self.arm.wrist) @ self.arm.bones.lower)
        palm = np.maximum(smooth(-0.15, 0.45, self.side @ self.arm.palm) * on_hand, 0.0)
        back = (1.0 - palm) * on_hand
        lower = (self.at - self.arm.bones.joints[1]) @ self.arm.bones.lower / self.arm.bones.long[1]
        # His skin, with all its shades, in the colour of theirs.
        grey = light @ GREY
        own = np.median(light[(on_hand < 0.1) & (lower > 0.1)], 0)
        level = np.clip(grey / (own @ GREY), 0.3, 1.8)
        coarse = self.flat(level, 14.0)
        fine = np.clip(level / coarse, 0.4, 1.5)
        years = its["years"]
        colour = self.goal * (coarse ** 0.7)[:, None] * (fine ** (0.9 + 0.5 * years))[:, None]
        # Blood shows in palms and at the knuckles.
        colour *= 1.0 + palm[:, None] * (np.array([1.16, 1.06, 1.05]) - 1.0)
        names = self.arm.finger_names()
        knuckles = np.zeros(len(light))
        for index, name in enumerate(names):
            if name.startswith("LeftHandThumb1"):
                continue
            far = np.linalg.norm(self.at - self.arm.at(name), axis=1)
            knuckles = np.maximum(knuckles, smooth(0.0185 if name[-1] == "1" else 0.0135, 0.006, far))
        knuckles *= smooth(0.0, 0.5, -(self.side @ self.arm.palm)) * back
        colour *= 1.0 + (0.8 * knuckles * (0.55 + 0.45 * noise(self.at * 900.0, 5)))[:, None] * (np.array([0.86, 0.72, 0.68]) - 1.0)
        # Blotches, as no skin is of one colour.
        for finest, much, seed in ((55.0, 0.10, 1), (160.0, 0.08, 2), (600.0, 0.07, 3)):
            it = noise(self.at * finest, seed) - 0.5
            colour *= 1.0 + 2.0 * much * it[:, None] * np.array([0.8, 1.0, 1.1])
        if its["spots"]:
            spots = smooth(0.80, 0.90, noise(self.at * 170.0 + 9.0, 7)) * smooth(0.35, 0.6, noise(self.at * 30.0, 8))
            colour *= 1.0 - (its["spots"] * spots * (1.0 - palm))[:, None] * np.array([0.36, 0.46, 0.50])
        if self.above is not None:
            # It begins in the colour of the skin that it goes on from.
            colour += self.hands.shoulder(self.of(self.hands.bones(self.hands.places)[0]))[:, None] * (self.above - colour)
        self.veins(colour, palm, on_hand, lower)
        # What is drawn into his skin lies in it, too.
        self.high += 0.00022 * (0.7 + 0.8 * years) * np.clip(fine - 1.0, -0.6, 0.3)
        self.hairs(colour, palm, on_hand, lower)
        self.nails(colour)
        self.shines = np.maximum(self.shines, 0.10 * palm)
        return np.clip(colour, 0.0, 1.0)

    def veins(self, colour, palm, on_hand, lower):
        """They run down the arm and over the back of the hand, and fork."""
        much = self.its["veins"]
        way = self.arm.bones.lower
        along = self.at @ way
        flat = self.at - along[:, None] * way
        wind = np.stack([noise(self.at * 28.0, 21), noise(self.at * 28.0, 22), noise(self.at * 28.0, 23)], 1) - 0.5
        spots = (flat + 0.016 * wind) * 42.0 + (along * 7.0)[:, None] * way
        ridge = 1.0 - np.abs(2.0 * noise(spots, 24) - 1.0)
        there = smooth(0.42, 0.62, noise(self.at * 16.0, 25)) * (1.0 - palm) * smooth(0.12, 0.4, lower) * (1.0 - 0.9 * smooth(0.1, 0.5, self.fingers.sum(1)))
        # They lie on the back of the hand, and on both sides of the arm.
        vein = smooth(0.80, 0.97, ridge) * there
        self.high += 0.00085 * much * vein * (0.5 + 0.5 * on_hand)
        colour *= 1.0 + (much * vein)[:, None] * (np.array([0.86, 0.93, 0.98]) - 1.0)

    def hairs(self, colour, palm, on_hand, lower):
        """Fine dark hairs on the outside of the lower arm."""
        much = self.its["hair"]
        if not much:
            return
        luck = np.random.default_rng(31)
        outside = smooth(-0.35, 0.35, -(self.side @ self.arm.palm)) * smooth(0.02, 0.25, lower) * (1.0 - palm)
        outside *= 1.0 - 0.88 * on_hand
        outside *= 1.0 - smooth(0.05, 0.3, self.fingers.sum(1))
        rows, columns = np.nonzero(self.known)
        chance = outside * self.metre**2 * 1.0e6
        begin = np.flatnonzero(luck.random(len(chance)) < np.clip(0.55 * much * chance, 0.0, 1.0))
        # In the picture down the arm is another way in each place.
        number = np.full(self.known.shape, -1)
        number[rows, columns] = np.arange(len(rows))
        below = self.at @ self.arm.bones.lower
        ahead = self.at[:, 2]
        def slope(values):
            picture = np.zeros((*self.known.shape, 1))
            picture[self.known, 0] = values
            picture = ndimage.gaussian_filter(F.filled(picture, self.known)[..., 0], 2.0)
            return np.stack([np.gradient(picture, axis=1)[self.known], np.gradient(picture, axis=0)[self.known]], 1)
        way = unit(slope(below) + 0.5 * slope(ahead))
        ink = np.zeros(self.known.shape)
        at = np.stack([columns[begin], rows[begin]], 1) + luck.random((len(begin), 2))
        long = luck.uniform(0.003, 0.008, len(begin)) / self.metre[begin]
        turn = luck.normal(0.0, 0.28, len(begin))
        bend = luck.normal(0.0, 0.35, len(begin))
        base = way[begin]
        for step in np.linspace(0.0, 1.0, 14):
            angle = turn + bend * step
            c, s = np.cos(angle), np.sin(angle)
            own = np.stack([base[:, 0] * c - base[:, 1] * s, base[:, 0] * s + base[:, 1] * c], 1)
            spot = at + (long * step)[:, None] * own
            i, j = np.floor(spot[:, 0] - 0.5).astype(int), np.floor(spot[:, 1] - 0.5).astype(int)
            p, q = spot[:, 0] - 0.5 - i, spot[:, 1] - 0.5 - j
            for dx, dy, share in ((0, 0, (1 - p) * (1 - q)), (1, 0, p * (1 - q)), (0, 1, (1 - p) * q), (1, 1, p * q)):
                inside = (i + dx >= 0) & (i + dx < SIZE[0]) & (j + dy >= 0) & (j + dy < SIZE[1])
                np.maximum.at(ink, (j[inside] + dy, i[inside] + dx), (share * (1.0 - 0.7 * step))[inside])
        ink = np.clip(ink[self.known], 0.0, 1.0)
        colour += (0.50 * ink)[:, None] * (np.array([0.012, 0.009, 0.008]) - colour)

    def nails(self, colour):
        """Nails, each with its half moon, its edge, and the skin around it."""
        arm = self.arm
        for index, finger in enumerate(FINGERS):
            second, third = arm.at(f"LeftHand{finger}2"), arm.at(f"LeftHand{finger}3")
            mine = arm.of_fingers[:, 3 * index + 2] > 0.6
            way = unit(third - second)
            for _ in range(3):
                far = (arm.places[mine] - third) @ way
                way = unit(arm.places[mine][far > np.quantile(far, 0.93)].mean(0) - third)
            long = np.quantile((arm.places[mine] - third) @ way, 0.998)
            up = unit(THUMB if finger == "Thumb" else -arm.palm)
            up = unit(up - way * dot(up, way))
            across = np.cross(way, up)
            middle = np.abs((arm.places[mine] - third) @ way / long - 0.62) < 0.15
            aside = (arm.places[mine][middle] - third) @ across
            left, right = aside.min(), aside.max()
            near = self.fingers[:, 3 * index + 2] > 0.5
            off = self.at[near] - third
            a, b = off @ way / long, (off @ across - 0.5 * (left + right)) / (0.5 * (right - left))
            begin, end, wide = NAILS[finger]
            u, v = (a - 0.5 * (begin + end)) / (0.5 * (end - begin)), b / wide
            # Round towards the finger, and straighter at its edge.
            far = (np.abs(u) ** np.where(u < 0.0, 2.4, 3.5) + np.abs(v) ** 3.0) ** (1.0 / 2.8)
            is_up = smooth(0.0, 0.25, self.side[near] @ up)
            # Softer than two pixels, or its edge would have steps.
            nail, rim = smooth(1.08, 0.88, far) * is_up, smooth(1.34, 1.10, far) * smooth(0.88, 1.04, far) * is_up
            own = colour[near]
            tone = np.array([0.52, 0.30, 0.235]) * (0.62 + 0.55 * np.clip((self.goal @ GREY) / 0.20, 0.4, 1.3))
            pink = 0.16 * tone + 0.84 * self.goal * np.array([1.14, 1.02, 1.05])
            moon = smooth(-0.40, -0.85, u + 0.25 * v * v)
            edge = smooth(0.80, 0.90, u - 0.10 * v * v)
            pink = pink + (0.08 * moon)[:, None] * (np.array([0.55, 0.42, 0.36]) - pink) + (0.32 * edge)[:, None] * (np.array([0.58, 0.48, 0.39]) - pink)
            own = own + (0.88 * nail)[:, None] * (pink - own)
            own *= 1.0 - rim[:, None] * np.array([0.18, 0.27, 0.29])
            colour[near] = own
            self.high[near] = self.high[near] * (1.0 - nail) + 0.00025 * nail
            self.shines[near] = np.maximum(self.shines[near], 0.75 * nail)

    def bumps(self):
        """The slopes of all that stands out, as crowd.wgsl reads them."""
        picture = np.zeros((*self.known.shape, 1))
        picture[self.known, 0] = self.high
        picture = ndimage.gaussian_filter(F.filled(picture, self.known)[..., 0], 0.8)
        slope = -np.stack([np.gradient(picture, axis=1)[self.known], np.gradient(picture, axis=0)[self.known]], 1) / self.metre[:, None]
        # At the edges of the pieces the picture goes on with something else.
        slope *= ndimage.binary_erosion(self.known, iterations=2)[self.known][:, None]
        return slope / np.sqrt(1.0 + (slope**2).sum(1, keepdims=True))

    def save(self, out):
        colours, relief = np.zeros((*self.known.shape, 4)), np.zeros((*self.known.shape, 3))
        colours[self.known, :3], colours[self.known, 3], relief[self.known, :2] = self.painted(), self.shines, self.bumps()
        colours, relief = F.filled(colours, self.known), F.filled(relief, self.known)
        if self.its.get("bands"):
            woven(colours, relief)
        name = os.path.join(out, f"hands-{self.hands.name}")
        F.save(f"{name}-colour.png", np.concatenate([F.shown(np.clip(colours[..., :3], 0.0, 1.0)), 255.0 * np.clip(colours[..., 3:], 0.0, 1.0)], 2))
        F.save(f"{name}-bumps.png", np.concatenate([127.5 + 127.5 * np.clip(relief[..., :2], -1.0, 1.0), relief[..., 2:]], 2))


def strip(index):
    """Where the picture of arms has room for that of a band: its first pixel, and how many."""
    return 6 + 88 * (index % 2), STRIPS + 32 * (index // 2), 82, 26


def woven(colours, relief, seed=17):
    """Bands of cloth and of paper that have been worn in every shower for ten years: their colours, faded
    towards that of dust, with patterns that one can no longer make out."""
    luck = np.random.default_rng(seed)
    for index, (own, second, kind) in enumerate(PATTERNS):
        x, y, wide, high = strip(index)
        i, j = np.meshgrid(np.arange(-3, high + 3), np.arange(-3, wide + 3), indexing="ij")
        s, t = np.clip((j + 0.5) / wide, 0.0, 1.0), np.clip((i + 0.5) / high, 0.0, 1.0)
        first, other = (F.linear(np.array(it, np.float32)).astype(float) for it in (own, second))
        turn = s * {"edges": 1, "zigzag": 14, "dots": 16, "blocks": 9, "stripes": 1, "paper": 1}[kind]
        if kind == "edges":
            much = smooth(0.30, 0.40, np.abs(t - 0.5))
        elif kind == "zigzag":
            much = smooth(0.16, 0.08, np.abs(t - 0.5 - 0.26 * (4.0 * np.abs(turn % 1.0 - 0.5) - 1.0)))
        elif kind == "dots":
            much = smooth(0.34, 0.22, np.hypot(turn % 1.0 - 0.5, 1.3 * (t - 0.5)))
        elif kind == "blocks":
            # As letters look that nobody can read any more.
            much = (np.random.default_rng(seed + index).random(200)[(turn * 4.0).astype(int)] > 0.42) * smooth(0.27, 0.20, np.abs(t - 0.5)) * 0.8
        elif kind == "stripes":
            much = smooth(0.10, 0.06, np.abs(np.abs(t - 0.5) - 0.20))
        else:
            much = 0.5 * smooth(0.10, 0.06, np.abs(t - 0.75))
        colour = first + much[..., None] * (other - first)
        dust = F.linear(np.array([158.0, 148.0, 130.0], np.float32)).astype(float)
        worn = np.clip(0.36 + 0.16 * ndimage.gaussian_filter(luck.normal(size=i.shape), 2.0) / 0.14 + 0.25 * smooth(0.38, 0.5, np.abs(t - 0.5)), 0.0, 0.7)
        colour = colour + worn[..., None] * (dust - colour)
        threads = 0.0 if kind == "paper" else 1.0
        colour *= (1.0 + 0.10 * threads * ((i + j) % 2 * 2 - 1) + 0.05 * luck.normal(size=i.shape))[..., None]
        # The sleeve that holds it, of grey plastic.
        end = s > 0.975
        colour[end] = F.linear(np.array([92.0, 92.0, 94.0], np.float32))
        window = (slice(y - 3, y + high + 3), slice(x - 3, x + wide + 3))
        colours[window] = np.concatenate([np.clip(colour, 0.0, 1.0), np.where(end, 0.45, 0.22 if kind == "paper" else 0.0)[..., None]], 2)
        relief[window] = 0.0


# Where the nail of his thumb looks, and where each nail begins and ends on the way from the last joint
# to the tip, and how wide it is compared to its finger.
THUMB = np.array([0.0, 0.2, 1.0])
NAILS = {"Thumb": (0.50, 0.99, 0.72), "Index": (0.48, 0.97, 0.70), "Middle": (0.48, 0.97, 0.70), "Ring": (0.48, 0.97, 0.70), "Pinky": (0.48, 0.97, 0.70)}


def main():
    cache, out, names = sys.argv[1], sys.argv[2], sys.argv[3:]
    for name in names:
        hands = Hands(cache, name)
        hands.write(out)
        skin = Skin(hands, out if os.path.exists(os.path.join(out, f"cast-{name}.png")) else os.environ["HEADS"])
        skin.save(out)
        print(f"{name}: skin {F.shown(skin.goal).round().tolist()}, {1000 * np.median(skin.metre):.2f} mm to a pixel", flush=True)


if __name__ == "__main__":
    main()
