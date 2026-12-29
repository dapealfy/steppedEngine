"""How much room somebody's arms need beside their trunk, by their own mesh: skin and clothes as
they are. So arms hang as close as they can, however broad he is made."""

import json
import struct

import numpy as np

from turns import back, mul, rot, unit

KINDS = {5126: "<f4", 5125: "<u4", 5123: "<u2", 5121: "u1"}
WIDTHS = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}
SIDES = (("Left", 1.0), ("Right", -1.0))
# How large the cells are in which the outermost place of the trunk is looked for, in metres, and
# which corners of the trunk count: those between so many metres above the ground.
CELL = 0.025
TRUNK = (0.62, 1.21)


def corners(path):
    """Where the corners of all triangles of a file are at rest, and which bones move them."""
    data = open(path, "rb").read()
    size = struct.unpack("<I", data[12:16])[0]
    about, blob = json.loads(data[20 : 20 + size]), data[28 + size :]

    def read(index):
        item = about["accessors"][index]
        view = about["bufferViews"][item["bufferView"]]
        kind, width = np.dtype(KINDS[item["componentType"]]), WIDTHS[item["type"]]
        start = view.get("byteOffset", 0) + item.get("byteOffset", 0)
        return np.frombuffer(blob, kind, item["count"] * width, start).reshape(-1, width)

    parts = [it["attributes"] for it in about["meshes"][0]["primitives"] if it.get("mode", 4) == 4]
    at, joints, shares = (np.concatenate([read(it[name]) for it in parts]) for name in ("POSITION", "JOINTS_0", "WEIGHTS_0"))
    shares = shares.astype("f8")
    return at.astype("f8"), joints.astype(int), shares / np.maximum(shares.sum(1, keepdims=True), 1e-9)


class Room:
    """Finds how much air is left between an arm and the trunk."""

    def __init__(self, path, bones):
        self.bones = bones
        at, joints, shares = corners(path)
        share = lambda names: (shares * np.isin(joints, [bones.index[it] for it in names])).sum(1)
        body = share(["Hips", "Spine", "Spine1", "Spine2", "LeftUpLeg", "RightUpLeg"]) > 0.9
        body &= (at[:, 1] > TRUNK[0]) & (at[:, 1] < TRUNK[1])
        self.trunk, self.arms = {}, {}
        for side, left in SIDES:
            # The outermost corner of each cell is enough of the trunk.
            own = np.flatnonzero(body & (at[:, 0] * left > 0.02))
            own = own[np.argsort(-at[own, 0] * left)]
            own = own[np.unique(np.round(at[own, 1:] / (0.6 * CELL)).astype(int), axis=0, return_index=True)[1]]
            self.trunk[side] = (at[own], joints[own], shares[own])
            for part, tip in (("Arm", "ForeArm"), ("ForeArm", "Hand")):
                names = [side + part] if part == "Arm" else [it for it in bones.names if it.startswith((side + "ForeArm", side + "Hand"))]
                way = bones.way(side + part, side + tip)
                along = (at - bones.at(side + part)) @ unit(way)
                # The armpit always touches, so only the lower half of the upper arm counts.
                own = np.flatnonzero((share(names) > 0.9) & (along > (0.5 * np.linalg.norm(way) if part == "Arm" else 0.03)))
                own = own[:: max(len(own) // 500, 1)]
                self.arms[side + part] = (at[own], joints[own], shares[own])

    def placed(self, corners_, turns, places):
        """Where some corners are, for bones that have turned so much since they were at rest."""
        at, joints, shares = corners_
        out = 0.0
        for k in range(joints.shape[1]):
            bone = joints[:, k]
            out = out + shares[:, k, None] * (places[:, bone] + rot(turns[:, bone], at - self.bones.place[bone]))
        return out

    def left(self, side, part, turns, places):
        """For every moment, the least air between a part of an arm and the trunk beside it, in metres,
        and how far from the joint of that part this is. Where nothing of the trunk is beside it, there
        is more than enough."""
        out = dict(SIDES)[side]
        arm, trunk = self.placed(self.arms[side + part], turns, places), self.placed(self.trunk[side], turns, places)
        joint = places[:, self.bones.index[side + part]]
        cell = lambda it: (np.clip(np.round(it[:, 1] / CELL).astype(int), 0, 99), np.clip(np.round(it[:, 2] / CELL).astype(int) + 50, 0, 99))
        air, below = np.full(len(turns), 9.0), np.full(len(turns), 0.1)
        for moment in range(len(turns)):
            wide = np.full((100, 100), -9.0)
            np.maximum.at(wide, cell(trunk[moment]), out * trunk[moment][:, 0])
            if part == "Arm":
                # An elbow keeps to its side of him, also where it is ahead of his chest or behind his back.
                wide[:] = wide.max(1, keepdims=True)
            there = out * arm[moment][:, 0] - wide[cell(arm[moment])]
            least = there.argmin()
            if there[least] < 5:
                air[moment], below[moment] = there[least], np.linalg.norm(arm[moment][least] - joint[moment])
        return air, below


def since(bones, turn):
    """How far all bones have turned since they were at rest."""
    return mul(turn, back(bones.turn)[None])
