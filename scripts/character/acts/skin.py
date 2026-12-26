"""The bodies that hang on the bones, coarse but complete: they tell where somebody touches
the ground, a seat, or himself. Read from the packs that the game loads."""

import json
import struct
from functools import lru_cache

import numpy as np

from rigs import ROOT, rot

PLAYER = np.dtype(
    [("place", "<f4", 3), ("normal", "<i2", 4), ("uv", "<u2", 2), ("bones", "u1", 4), ("weights", "u1", 4), ("look", "u1", 4)]
)
PASSER = np.dtype([*PLAYER.descr, ("heavier", "<i2", 3), ("off", "<i2")])
# How far a corner moves at most from a body of middle weight to the heaviest one, in metres.
HEAVIER = 0.1


# What the bodies wear here: a top, what is below it, a head and shoes.
WEARS = dict(
    male=("m-tee-crew", "m-chinos", "southeastasian-m-short", "trainers"),
    female=("f-vest-blouse", "f-linen-trousers", "tini", "strap"),
)


class Pack:
    def __init__(self, name):
        self.path = ROOT / "assets" / "library" / name
        with open(self.path, "rb") as file:
            file.seek(-8, 2)
            end = file.tell()
            length = struct.unpack("<Q", file.read(8))[0]
            file.seek(end - length)
            index = json.loads(file.read(length))
        self.about, self.blocks = index["about"], index["blocks"]

    def read(self, block, kind, start=0, count=None):
        at, long = self.blocks[block]
        size = np.dtype(kind).itemsize
        with open(self.path, "rb") as file:
            file.seek(at + start * size)
            return np.frombuffer(file.read(long - start * size if count is None else count * size), kind)


class Skin:
    """Points all over a body, and the bones that move them."""

    def __init__(self, rig, corners):
        self.rig = rig
        self.places = corners["place"].astype(float)
        if rig.who:
            self.places = (self.places + corners["heavier"] / 32767 * HEAVIER * rig.who.build) * rig.who.size
            self.places[:, 1] += rig.who.lift
        self.weights = corners["weights"] / np.maximum(corners["weights"].sum(1, keepdims=True), 1).astype(float)
        self.bones = np.where(self.weights > 0, corners["bones"], 0)
        # Skirts and ribs have bones of their own, which nothing here moves.
        self.bones = np.where(self.bones < len(rig.names), self.bones, 0)
        self.main = self.bones[np.arange(len(corners)), self.weights.argmax(1)]

    def of(self, *names):
        """Which points belong to these bones."""
        return np.isin(self.main, [self.rig.index[it] for it in names])

    def at(self, body, chosen=None, every=1):
        """Where the points are, for every so many moments."""
        chosen = slice(None) if chosen is None else chosen
        places, bones, weights = self.places[chosen], self.bones[chosen], self.weights[chosen]
        turns, joints = body.turns[::every], body.places()[::every]
        out = np.zeros((len(turns), len(places), 3))
        for slot in range(4):
            bone, much = bones[:, slot], weights[:, slot, None]
            if much.any():
                out += much * (joints[:, bone] + rot(turns[:, bone], places - self.rig.place[bone]))
        return out


def coarse(rig):
    """A body for a computer without the pack of the crowd: the soles as they stand on the ground,
    and points around arms, legs and trunk. It does for whoever stands on their feet and
    touches nothing but others; seats and tables need the real one."""
    places, bones = [], []

    def put(name, *spots):
        places.extend(np.asarray(it, float) for it in spots)
        bones.extend([rig.index[name]] * len(spots))

    for side in ("Left", "Right"):
        foot = rig.at(side + "Foot")
        for name, ahead in (("Foot", -0.055), ("Foot", 0.03), ("ToeBase", 0.12), ("ToeBase", 0.17)):
            put(side + name, *(foot * [1, 0, 1] + [x, 0, ahead] for x in (-0.035, 0.035)))
        for name, end, wide in (("UpLeg", "Leg", 0.075), ("Leg", "Foot", 0.05), ("Arm", "ForeArm", 0.045), ("ForeArm", "Hand", 0.035), ("Hand", "Fingers", 0.02)):
            a, b = rig.at(side + name), rig.at(side + end)
            put(side + name, *(a + (b - a) * k + [x, 0, z] for k in (0.1, 0.5, 0.9) for x, z in ((wide, 0), (-wide, 0), (0, wide), (0, -wide))))
    for name, wide, deep in (("Hips", 0.16, 0.11), ("Spine1", 0.15, 0.11), ("Spine2", 0.17, 0.12), ("Head", 0.08, 0.10)):
        put(name, *(rig.at(name) + [wide * np.sin(a), 0.06, deep * np.cos(a)] for a in np.linspace(0, 2 * np.pi, 12, endpoint=False)))
    corners = np.zeros(len(places), PASSER)
    corners["place"], corners["bones"][:, 0], corners["weights"][:, 0] = np.array(places), bones, 255
    # They are measured on somebody's own bones already.
    skin = Skin(rig, corners)
    skin.places = np.array(places)
    return skin


@lru_cache(None)
def skin_of(rig):
    if rig.name == "rafael":
        pack = Pack("people.pack")
        entry = pack.about[0]
        corners = pack.read(entry["corners"], PLAYER)
        level = entry["levels"][2]
        used = np.unique(pack.read(entry["indices"], "<u4", level["start"], level["end"] - level["start"]))
        used = used[(corners["look"][used, 0] < 10) | (corners["look"][used, 0] == 14)]
        return Skin(rig, corners[used])
    if not (ROOT / "assets" / "library" / "npcs.pack").is_file():
        return coarse(rig)
    pack = Pack("npcs.pack")
    wardrobe = pack.about["wardrobe"]
    names = [it["name"] for it in wardrobe["garments"]]
    sex = rig.who.sex if rig.who else "male"
    top, below, face, feet = WEARS[sex]
    top, below = names.index(top), names.index(below)
    attire = next(it for it in wardrobe["attires"] if it["sex"] == sex and it["top"] == top and it["below"] == below)
    head = next(it for it in wardrobe["heads"] if it["name"] == face)
    # The shoes are those that lift somebody as far as theirs do: whoever walks barefoot stands on
    # the skin of their feet.
    fits = lambda it: abs(it["lift"] - rig.who.lift) < 0.001 if rig.who else it["feet"] == feet
    shoes = next(it for it in wardrobe["shoes"] if it["sex"] == sex and fits(it))
    pieces = [attire["skin"], head["piece"], shoes["skin"], shoes["piece"]]
    pieces += [shown or wardrobe["garments"][it]["piece"] for shown, it in zip(attire["shown"], (top, below))]
    corners, used = pack.read(pack.about["corners"], PASSER), []
    for piece in pieces:
        start, end = piece["levels"][3]
        used.append(np.unique(pack.read(pack.about["indices"], "<u2", start, end - start).astype(int)) + piece["corners"])
    return Skin(rig, corners[np.concatenate(used)])
