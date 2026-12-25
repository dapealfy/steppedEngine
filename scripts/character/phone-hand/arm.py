"""The right arm of a lean, strong young man out of the base mesh of MakeHuman (CC0): its places, its
faces, its bones, and how much each place follows each bone.

Lengths are in metres. The axes at rest are those of the hand: the wrist is the origin, y points to the
knuckle of the middle finger, x to the side of the thumb, and z out of the palm: somebody who looks at
the palm of their own right hand sees x to the right, y up and z towards themselves, just as they see
the phone in it.
"""

import json
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "crowd"))

import body as B

FINGERS = ("thumb", "index", "middle", "ring", "little")
# The bones, each behind its parent, and what the base mesh calls them.
BONES = [
    ("forearm", None, ("lowerarm01.R", "lowerarm02.R", "upperarm01.R", "upperarm02.R")),
    ("wrist", "forearm", ("wrist.R",)),
    ("palm2", "wrist", ("metacarpal1.R",)),
    ("palm3", "wrist", ("metacarpal2.R",)),
    ("palm4", "wrist", ("metacarpal3.R",)),
    ("palm5", "wrist", ("metacarpal4.R",)),
    ("thumb1", "wrist", ("finger1-1.R",)),
    ("thumb2", "thumb1", ("finger1-2.R",)),
    ("thumb3", "thumb2", ("finger1-3.R",)),
]
for _number, _name in ((2, "index"), (3, "middle"), (4, "ring"), (5, "little")):
    for _joint in (1, 2, 3):
        _above = f"palm{_number}" if _joint == 1 else f"{_name}{_joint - 1}"
        BONES.append((f"{_name}{_joint}", _above, (f"finger{_number}-{_joint}.R",)))
NAMES = [it[0] for it in BONES]
PARENTS = [NAMES.index(it[1]) if it[1] else -1 for it in BONES]

# The finger tips: how much their back goes down (as a square, for 1 m), from where on beyond the last joint,
# how round they are across (as a square, too), how far to the side their middle is, and how much broader
# than on the mesh they are, and where that is.
TIPS = {
    "thumb": (6.0, 0.011, 34.0, 0.0009, 0.05, 0.0255), "index": (11.0, 0.009, 48.0, -0.0003, 0.13, 0.0250),
    "middle": (11.0, 0.009, 50.0, -0.0011, 0.11, 0.0245), "ring": (11.0, 0.009, 52.0, -0.0002, 0.10, 0.0250), "little": (14.0, 0.007, 62.0, -0.0004, 0.10, 0.0190),
}

unit = lambda it: it / np.maximum(np.linalg.norm(it, axis=-1, keepdims=True), 1e-12)
smooth = B.smooth


def read_grey(path):
    """A picture of the base mesh as numbers from 0 to 1, its first row at the top."""
    try:
        from PIL import Image

        return np.asarray(Image.open(path).convert("L"), float) / 255.0
    except ImportError:
        import bpy

        image = bpy.data.images.load(path)
        wide, high = image.size
        pixels = np.empty(wide * high * image.channels, np.float32)
        image.pixels.foreach_get(pixels)
        return pixels.reshape(high, wide, -1)[::-1, :, 0].astype(float)


class Arm:
    """The arm at rest."""

    def __init__(self, length=0.192, beyond=1.0):
        """`length` is the way from the crease of the wrist to the tip of the middle finger."""
        base = B.Base()
        shares = B.build(base, "male", 25, dict(asian=0.6, african=0.4), muscle=0.72, weight=0.40, height=0.55, proportions=0.8)
        places = base.moved(shares) * 0.1
        rig = json.load(open(os.path.join(B.DATA, "rigs", "standard", "rig.default.json")))
        rig = rig.get("bones", rig)
        weights = json.load(open(os.path.join(B.DATA, "rigs", "standard", "weights.default.json")))["weights"]

        def end(bone, which):
            rule = rig[bone][which]
            return places[base.groups[rule["cube_name"]] if rule["strategy"] == "CUBE" else rule["vertex_indices"]].mean(0)

        heads = np.array([end(own[0], "head") for _, _, own in BONES])
        tails = np.array([end(own[1] if name == "forearm" else own[0], "tail") for name, _, own in BONES])
        count = B.RANGES["body"][1] + 1
        follows = np.zeros((count, len(BONES)))
        for index, (_, _, own) in enumerate(BONES):
            for name in own:
                pairs = np.array(weights.get(name, []) or np.zeros((0, 2)))
                mine = pairs[:, 0] < count
                np.add.at(follows[:, index], pairs[mine, 0].astype(int), pairs[mine, 1])
        faces, corners = base.faces_of("body")
        elbow, wrist = heads[0], heads[1]
        places = places[:count]
        # Everything from just below the elbow on.
        along = (places - elbow) @ unit(wrist - elbow)
        own = (follows.sum(1) > 0.5) & (along > 0.0)
        kept = [it for it, face in enumerate(faces) if own[face].all()]
        faces, corners = np.array([faces[it] for it in kept]), np.array([corners[it] for it in kept])
        used = np.unique(faces)
        turned = np.full(count, -1)
        turned[used] = np.arange(len(used))
        self.faces = turned[faces]
        # The axes of the hand.
        at = lambda name: heads[NAMES.index(name)]
        up = unit(at("middle1") - wrist)
        side = at("index1") - at("little1")
        side = unit(side - up * (side @ up))
        frame = np.stack([side, up, np.cross(side, up)])
        turn = lambda it: (it - wrist) @ frame.T
        self.places, self.heads, self.tails = turn(places[used]), turn(heads), turn(tails)
        self.follows = follows[used] / follows[used].sum(1, keepdims=True)
        # The corner of the wrist lies about 12 mm beyond the joint.
        long = self.places[:, 1].max() - 0.012
        size = length / long
        self.places, self.heads, self.tails = self.places * size, self.heads * size, self.tails * size
        self.find_nails(base, corners)
        self.shape_tips()
        # The arm is a little longer than that of the mesh, far down where nobody looks.
        low = np.minimum(self.places[:, 1] + 0.12, 0.0)
        self.places[:, 1] += 0.10 * low

    def find_nails(self, base, corners):
        """The faces of the nails, which a picture that comes with the mesh shows, and for each finger the
        way its nail looks."""
        picture = read_grey(os.path.join(B.DATA, "textures", "mpfb_fingernails.jpg"))
        high, wide = picture.shape
        middle = base.uv[corners].mean(1)
        x, y = np.clip((middle[:, 0] * wide).astype(int), 0, wide - 1), np.clip(((1.0 - middle[:, 1]) * high).astype(int), 0, high - 1)
        self.on_nail = picture[y, x] > 0.5
        quads = self.places[self.faces]
        self.side = unit(np.cross(quads[:, 2] - quads[:, 0], quads[:, 3] - quads[:, 1]))
        self.nails = []
        for finger in FINGERS:
            mine = self.on_nail & (self.follows[self.faces].mean(1)[:, NAMES.index(finger + "3")] > 0.5)
            self.nails.append(np.flatnonzero(mine))

    def shape_tips(self):
        """On the mesh the tips are wedges with a flat back that end as high as their nails. On a real finger
        the back is round from side to side and goes down towards the tip, which is broad and blunt."""
        for finger, nails in zip(FINGERS, self.nails):
            falls, begin, round_, aside, broad, at = TIPS[finger]
            it = self.index(finger + "3")
            up, along = unit(self.side[nails].mean(0)), unit(self.tails[it] - self.heads[it])
            out = unit(up - along * (up @ along))
            frame = np.stack([np.cross(along, out), along, out], 1)
            mine = self.follows[:, it] > 0.5

            def shaped(places):
                u, v, w = ((places - self.heads[it]) @ frame).T
                u = u - aside
                down = falls * np.maximum(v - begin, 0.0) ** 2 + round_ * np.minimum(u * u, 0.0078**2) * smooth(-0.002, 0.003, w) * smooth(0.002, 0.010, v)
                wider = 1.0 + broad * np.exp(-0.5 * ((v - at) / 0.0045) ** 2)
                return self.heads[it] + np.stack([aside + u * wider, v, w - down], 1) @ frame.T

            self.places[mine] = shaped(self.places[mine])
            self.tails[it] = shaped(self.tails[it][None])[0]
        quads = self.places[self.faces]
        self.side = unit(np.cross(quads[:, 2] - quads[:, 0], quads[:, 3] - quads[:, 1]))

    def index(self, name):
        return NAMES.index(name)


if __name__ == "__main__":
    arm = Arm()
    print(len(arm.places), "places", len(arm.faces), "faces", "nails", [len(it) for it in arm.nails])
    for finger, own in zip(FINGERS, arm.nails):
        print(finger, "nail looks", unit(arm.side[own].mean(0)).round(2), "at", arm.places[arm.faces[own]].mean((0, 1)).round(4))
    for name, a, b in zip(NAMES, arm.heads, arm.tails):
        print(f"{name:8s}", a.round(4), "length", round(1000 * np.linalg.norm(b - a), 1))
