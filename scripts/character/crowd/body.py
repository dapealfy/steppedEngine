"""Bodies of all kinds of people, worked out from numbers alone.

Everything comes from the base mesh of MakeHuman, its shapes and its bones, as the
Blender add-on MPFB brings them along (all of that is CC0). Nothing here needs
Blender itself.

Places are in metres, as the game has them: y up, z ahead, x to the left of the
person. The soles stand on y = 0.
"""

import gzip
import json
import os

import numpy as np

DATA = os.environ.get("MPFB_DATA") or os.path.expanduser(
    "~/Library/Application Support/Blender/5.3/extensions/user_default/mpfb/data"
)

# Which vertices are what, from the first to the last. The mesh has more than a body:
# shapes that clothes and hair can be made from.
RANGES = {
    "body": (0, 13379),
    "left eye": (14598, 14669),
    "right eye": (14670, 14741),
    "left lashes": (14742, 14866),
    "right lashes": (14867, 14991),
    "tights": (15328, 18001),
    "skirt": (18002, 18721),
    "hair": (18722, 19149),
}

# The bones of everybody in the crowd, each behind its parent. Fingers move together:
# the four of them bend at the knuckles and in the middle. Matches `BONES` in crowd.rs.
BONES = [
    ("Hips", None),
    ("Spine", "Hips"),
    ("Spine1", "Spine"),
    ("Spine2", "Spine1"),
    ("Neck", "Spine2"),
    ("Head", "Neck"),
    ("LeftShoulder", "Spine2"),
    ("LeftArm", "LeftShoulder"),
    ("LeftForeArm", "LeftArm"),
    ("LeftHand", "LeftForeArm"),
    ("LeftFingers", "LeftHand"),
    ("LeftTips", "LeftFingers"),
    ("RightShoulder", "Spine2"),
    ("RightArm", "RightShoulder"),
    ("RightForeArm", "RightArm"),
    ("RightHand", "RightForeArm"),
    ("RightFingers", "RightHand"),
    ("RightTips", "RightFingers"),
    ("LeftUpLeg", "Hips"),
    ("LeftLeg", "LeftUpLeg"),
    ("LeftFoot", "LeftLeg"),
    ("LeftToeBase", "LeftFoot"),
    ("RightUpLeg", "Hips"),
    ("RightLeg", "RightUpLeg"),
    ("RightFoot", "RightLeg"),
    ("RightToeBase", "RightFoot"),
]


def smooth(low, high, value):
    share = np.clip((np.asarray(value, float) - low) / (high - low), 0.0, 1.0)
    return share * share * (3.0 - 2.0 * share)


class Base:
    """The mesh, the shapes and the bones that every body is made from."""

    def __init__(self):
        places, corners, faces, faces_uv, groups = [], [], [], [], []
        group = None
        for line in open(f"{DATA}/3dobjs/base.obj"):
            words = line.split()
            if not words:
                continue
            if words[0] == "v":
                places.append([float(it) for it in words[1:4]])
            elif words[0] == "vt":
                corners.append([float(it) for it in words[1:3]])
            elif words[0] == "g":
                group = words[1]
            elif words[0] == "f":
                pairs = [it.split("/") for it in words[1:]]
                faces.append([int(it[0]) - 1 for it in pairs])
                faces_uv.append([int(it[1]) - 1 for it in pairs])
                groups.append(group)
        self.places = np.array(places)
        self.uv = np.array(corners)
        self.faces, self.faces_uv = faces, faces_uv
        self.rig = json.load(open(f"{DATA}/rigs/standard/rig.mixamo.json"))["bones"]
        weights = json.load(open(f"{DATA}/rigs/standard/weights.mixamo.json"))["weights"]
        self.names = [name.split(":")[1] for name in self.rig]
        self.weights = np.zeros((len(places), len(self.names)))
        for index, name in enumerate(self.rig):
            pairs = np.array(weights.get(name, []) or np.zeros((0, 2)))
            self.weights[pairs[:, 0].astype(int), index] = pairs[:, 1]
        self.weights /= np.maximum(self.weights.sum(1, keepdims=True), 1e-9)
        groups = json.load(open(f"{DATA}/mesh_metadata/basemesh_vertex_groups.json"))
        self.groups = {
            name: np.concatenate([np.arange(first, last + 1) for first, last in spans])
            for name, spans in groups.items()
        }
        self.shapes = {}

    def faces_of(self, kind):
        """The faces of a part, with their corners in the picture of its skin."""
        first, last = RANGES[kind]
        chosen = [it for it, face in enumerate(self.faces) if first <= face[0] <= last]
        return [self.faces[it] for it in chosen], [self.faces_uv[it] for it in chosen]

    def shape(self, name):
        """How far a shape moves each vertex, or None if there is no such shape."""
        if name not in self.shapes:
            path = f"{DATA}/targets/{name}.target.gz"
            if not os.path.isfile(path):
                self.shapes[name] = None
                return None
            rows = [line.split() for line in gzip.open(path, "rt") if line.strip() and line[0] != "#"]
            rows = np.array(rows, float).reshape(-1, 4)
            self.shapes[name] = (rows[:, 0].astype(int), rows[:, 1:4])
        return self.shapes[name]

    def moved(self, shares):
        """The mesh with so much of each shape."""
        places = self.places.copy()
        for name, share in shares:
            shape = self.shape(name)
            if shape is None:
                raise KeyError(name)
            places[shape[0]] += share * shape[1]
        return places


def between(value, low, middle, high):
    """The names of the two shapes that a number from 0 to 1 lies between."""
    if value < 0.5:
        pair = [(low, 1.0 - value * 2.0), (middle, value * 2.0)]
    else:
        pair = [(middle, 2.0 - value * 2.0), (high, value * 2.0 - 1.0)]
    return [it for it in pair if it[1] > 1e-3]


def build(base, sex, years, origin, muscle=0.5, weight=0.5, height=0.5, proportions=0.6, cup=0.45, firm=0.6, details=()):
    """The shares of all shapes that make somebody up. `origin` says how much of their
    looks comes from Asia, Africa and Europe."""
    old = np.clip((years - 25.0) / 65.0, 0.0, 1.0)
    ages = [it for it in (("young", 1.0 - old), ("old", old)) if it[1] > 1e-3]
    shares = {}

    def add(name, share):
        if share > 1e-3:
            shares[name] = shares.get(name, 0.0) + share

    total = sum(origin.values())
    for age, by_age in ages:
        for place, much in origin.items():
            add(f"macrodetails/{place}-{sex}-{age}", by_age * much / total)
        for strong, by_muscle in between(muscle, "minmuscle", "averagemuscle", "maxmuscle"):
            for heavy, by_weight in between(weight, "minweight", "averageweight", "maxweight"):
                share = by_age * by_muscle * by_weight
                who = f"{sex}-{age}-{strong}-{heavy}"
                add(f"macrodetails/universal-{who}", share)
                for tall, by_height in between(height, "minheight", None, "maxheight"):
                    if tall:
                        add(f"macrodetails/height/{who}-{tall}", share * by_height)
                for fair, by_share in between(proportions, "uncommonproportions", None, "idealproportions"):
                    if fair:
                        add(f"macrodetails/proportions/{who}-{fair}", share * by_share)
                if sex != "female":
                    continue
                for size, by_size in between(cup, "mincup", "averagecup", "maxcup"):
                    for hold, by_hold in between(firm, "minfirmness", "averagefirmness", "maxfirmness"):
                        if (size, hold) != ("averagecup", "averagefirmness"):
                            add(f"breast/{who}-{size}-{hold}", share * by_size * by_hold)
    result = list(shares.items())
    for name, share in details:
        # What there is once on each side counts for both.
        if "/=" in name:
            result += [(name.replace("/=", "/l-"), share), (name.replace("/=", "/r-"), share)]
        else:
            result.append((name, share))
    return result


def rotation(axis, angle):
    axis = np.asarray(axis, float) / np.linalg.norm(axis)
    x, y, z = axis
    cross = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(angle) * cross + (1.0 - np.cos(angle)) * cross @ cross


def turn_onto(a, b):
    """The smallest rotation that turns one direction onto another."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    axis = np.cross(a, b)
    if np.linalg.norm(axis) < 1e-9:
        return np.eye(3)
    return rotation(axis, np.arccos(np.clip(a @ b, -1.0, 1.0)))


def quaternion(turn):
    """Of a rotation matrix, the real part last."""
    m = turn
    trace = np.trace(m)
    if trace > 0.0:
        s = 2.0 * np.sqrt(trace + 1.0)
        return np.array([(m[2, 1] - m[1, 2]) / s, (m[0, 2] - m[2, 0]) / s, (m[1, 0] - m[0, 1]) / s, 0.25 * s])
    i = int(np.argmax(np.diag(m)))
    j, k = (i + 1) % 3, (i + 2) % 3
    s = 2.0 * np.sqrt(max(1.0 + m[i, i] - m[j, j] - m[k, k], 1e-12))
    result = np.zeros(4)
    result[i], result[3] = 0.25 * s, (m[k, j] - m[j, k]) / s
    result[j], result[k] = (m[j, i] + m[i, j]) / s, (m[k, i] + m[i, k]) / s
    return result


def times(a, b):
    """The product of quaternions."""
    av, aw, bv, bw = a[..., :3], a[..., 3:], b[..., :3], b[..., 3:]
    vector = aw * bv + bw * av + np.cross(av, bv)
    return np.concatenate([vector, aw * bw - (av * bv).sum(-1, keepdims=True)], -1)


def bend(places, weights, turns, moves):
    """Places that follow several bones: each turns by `turns` and then moves by
    `moves`. With dual quaternions, which keep the volume of a joint."""
    real = np.array([quaternion(it) for it in turns])
    # All in the same half, or they would cancel each other out.
    main = real[weights.argmax(1)]
    dual = 0.5 * times(np.concatenate([moves, np.zeros((len(moves), 1))], 1), real)
    signs = np.sign(main @ real.T + 1e-12) * weights
    a, b = signs @ real, signs @ dual
    length = np.linalg.norm(a, axis=1, keepdims=True)
    a, b = a / length, b / length
    v, w = a[:, :3], a[:, 3:]
    turned = places + 2.0 * np.cross(v, np.cross(v, places) + w * places)
    shift = 2.0 * (w * b[:, :3] - b[:, 3:] * v + np.cross(v, b[:, :3]))
    return turned + shift


class Body:
    """Somebody, standing at ease: arms down, elbows a little bent, legs together. All
    clothes are made for them as they stand like that, since they mostly will."""

    def __init__(self, base, shares, tall=None):
        self.base = base
        places = base.moved(shares) * 0.1
        self.joints = self.find_joints(places)
        self.places = places
        if tall:
            stands = self.top() - self.bottom()
            self.places = places * (tall / stands)
            self.joints = {name: it * (tall / stands) for name, it in self.joints.items()}
        self.relax()
        floor = self.bottom()
        self.places[:, 1] -= floor
        for name in self.joints:
            self.joints[name] = self.joints[name] - [0.0, floor, 0.0]

    def of(self, kind):
        first, last = RANGES[kind]
        return self.places[first : last + 1]

    def top(self):
        return self.of("body")[:, 1].max()

    def bottom(self):
        return self.of("body")[:, 1].min()

    def find_joints(self, places):
        joints = {}
        for name, bone in self.base.rig.items():
            ends = []
            for end in ("head", "tail"):
                rule = bone[end]
                if rule["strategy"] == "CUBE":
                    chosen = self.base.groups[rule["cube_name"]]
                else:
                    chosen = rule["vertex_indices"]
                ends.append(places[chosen].mean(0))
            joints[name.split(":")[1]] = np.array(ends)
        # Both sides are meant to be the same.
        for name in list(joints):
            if name.startswith("Left"):
                other = "Right" + name[4:]
                mirror = np.array([-1.0, 1.0, 1.0])
                mean = 0.5 * (joints[name] + joints[other] * mirror)
                joints[name], joints[other] = mean, mean * mirror
            elif not name.startswith("Right"):
                joints[name][:, 0] = 0.0
        return joints

    def relax(self, arm=20.0, ahead=2.0, elbow=17.0, stance=0.105, toes=7.0):
        """Lowers the arms and brings the legs together. Angles are in degrees, half
        the space between the ankles in metres."""
        names = self.base.names
        parent = {name.split(":")[1]: (it["parent"] or ":").split(":")[1] for name, it in self.base.rig.items()}
        own = {name: np.eye(3) for name in names}
        for side, sign in (("Left", 1.0), ("Right", -1.0)):
            shoulder = self.joints[side + "Arm"][0]
            hand = self.joints[side + "Hand"][0]
            bent = self.joints[side + "ForeArm"][0]
            down = np.radians(arm)
            wanted = np.array([sign * np.sin(down), -np.cos(down), np.sin(np.radians(ahead))])
            # The collar bone sinks a little with the arm.
            own[side + "Shoulder"] = rotation([0, 0, 1], -sign * np.radians(5.0))
            start = own[side + "Shoulder"] @ (bent - shoulder)
            upper = turn_onto(start, wanted) @ own[side + "Shoulder"]
            fore = upper @ (hand - bent)
            flex = np.radians(elbow)
            inner = np.array([sign * np.sin(down * 0.35), -np.cos(down) * np.cos(flex), np.sin(flex)])
            lower = turn_onto(fore, inner) @ upper
            # Palms towards the thighs, the thumb ahead: turn the forearm around itself.
            across = lower @ (self.joints[side + "HandIndex1"][0] - self.joints[side + "HandPinky1"][0])
            along = inner / np.linalg.norm(inner)
            flat = across - along * (across @ along)
            aim = np.array([-sign * 0.30, 0.0, 1.0])
            aim -= along * (aim @ along)
            twist = np.arctan2(np.cross(flat, aim) @ along, flat @ aim)
            own[side + "Arm"] = upper
            # Half of the twist sits in the forearm, the rest in the wrist.
            own[side + "ForeArm"] = rotation(along, 0.6 * twist) @ lower
            own[side + "Hand"] = rotation(along, twist) @ lower
            hold = own[side + "Hand"]
            # Fingers at rest are bent, the small one the most.
            knuckles = hold @ (self.joints[side + "HandPinky1"][0] - self.joints[side + "HandIndex1"][0])
            for finger, much in (("Index", 16.0), ("Middle", 21.0), ("Ring", 25.0), ("Pinky", 28.0)):
                for joint, share in (("1", 0.8), ("2", 1.1), ("3", 0.7)):
                    before = own[side + "Hand" + finger + str(int(joint) - 1)] if joint != "1" else hold
                    own[side + "Hand" + finger + joint] = rotation(knuckles, sign * np.radians(much * share)) @ before
            for joint in "123":
                own[side + "HandThumb" + joint] = hold
            hip, ankle = self.joints[side + "UpLeg"][0], self.joints[side + "Foot"][0]
            knee = self.joints[side + "Leg"][0]
            wanted = np.array([sign * stance, ankle[1], ankle[2]]) - hip
            leg = turn_onto(ankle - hip, wanted)
            own[side + "UpLeg"] = own[side + "Leg"] = leg
            foot = self.joints[side + "ToeBase"][0] - ankle
            now = np.arctan2(foot[0], foot[2])
            own[side + "Foot"] = own[side + "ToeBase"] = rotation([0, 1, 0], sign * np.radians(toes) - now)
            del knee
        # From each bone's own turn to where that takes it.
        done = {}

        def place(name):
            if name in done:
                return done[name]
            above = parent[name]
            head = self.joints[name][0]
            if above:
                turn, move = place(above)
                at = turn @ head + move
                if name not in own or (own[name] == np.eye(3)).all():
                    own[name] = turn if not name.startswith(("Left", "Right")) else own[name]
            else:
                at = head
            done[name] = (own[name], at - own[name] @ head)
            return done[name]

        for name in names:
            place(name)
        turns = np.array([done[name][0] for name in names])
        moves = np.array([done[name][1] for name in names])
        self.places = bend(self.places, self.base.weights, turns, moves)
        self.joints = {
            name: np.array([turns[it] @ end + moves[it] for end in self.joints[name]]) for it, name in enumerate(names)
        }
        self.soften()

    def soften(self, rounds=8):
        """Smooths the creases that this leaves in armpits and groins."""
        first, last = RANGES["body"]
        faces, _ = self.base.faces_of("body")
        count = last + 1
        edges = np.array([(f[i], f[(i + 1) % len(f)]) for f in faces for i in range(len(f))])
        edges = np.concatenate([edges, edges[:, ::-1]])
        degree = np.bincount(edges[:, 0], minlength=count)[:, None]
        places = self.places[:count]
        much = np.zeros(count)
        for side in ("Left", "Right"):
            for joint, reach in (("Arm", 0.11), ("UpLeg", 0.12)):
                at = self.joints[side + joint][0]
                if joint == "UpLeg":
                    at = at * [0.35, 1.0, 1.0] - [0.0, 0.05, 0.0]
                else:
                    at = at * [0.93, 1.0, 1.0] - [0.0, 0.05, 0.0]
                much = np.maximum(much, 1.0 - smooth(0.4 * reach, reach, np.linalg.norm(places - at, axis=1)))
        for _ in range(rounds):
            mean = np.zeros_like(places)
            np.add.at(mean, edges[:, 0], places[edges[:, 1]])
            places += (mean / degree - places) * (0.6 * much[:, None])
        self.places[:count] = places

    def bones(self):
        """Where the bones of the crowd begin and end."""
        found = {}
        for name, _ in BONES:
            side = name[:4] if name.startswith("Left") else name[:5]
            if name.endswith("Fingers") or name.endswith("Tips"):
                joint = "1" if name.endswith("Fingers") else "2"
                ends = [self.joints[f"{side}Hand{it}{joint}"] for it in ("Index", "Middle", "Ring", "Pinky")]
                found[name] = np.mean(ends, 0)
            else:
                found[name] = self.joints[name]
        return found

    def skin_weights(self):
        """How much each vertex follows each bone of the crowd."""
        names = [name for name, _ in BONES]
        result = np.zeros((len(self.places), len(names)))
        for index, name in enumerate(self.base.names):
            goes = name
            if "Hand" in name and not name.endswith("Hand"):
                side = "Left" if name.startswith("Left") else "Right"
                if "Thumb" in name:
                    goes = side + "Hand"
                else:
                    goes = side + ("Fingers" if name.endswith("1") else "Tips")
            result[:, names.index(goes)] += self.base.weights[:, index]
        return result
