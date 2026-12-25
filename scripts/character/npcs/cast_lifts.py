"""How far cloth that hangs over trousers goes along with the thighs below it.

Where a shirt hangs down from a belly, a thigh that comes up is not what was behind it before. If the
shirt moved only as the trousers there do, the thigh would come out through it. So whatever would be hit
follows the thigh instead, just as far as it has to. Which way that is comes from trying it out."""

import numpy as np
from scipy.spatial import cKDTree

from match import NAMES, PARENTS, smooth

THIGHS = [NAMES.index(it) for it in ("LeftUpLeg", "RightUpLeg")]
# How far thighs come up, how far the trunk leans over them, and how far they go apart, in degrees.
BENT = ((25, 0, 0), (25, 15, 8), (50, 0, 0), (50, 25, 12), (50, 25, -6), (70, 10, 0), (70, 35, 12), (70, 35, -6))
# How far away from them cloth stays, in metres.
AWAY = 0.006


def product(a, b):
    """One quaternion after another."""
    axis = a[..., 3:] * b[..., :3] + b[..., 3:] * a[..., :3] + np.cross(a[..., :3], b[..., :3])
    return np.concatenate([axis, a[..., 3:] * b[..., 3:] - (a[..., :3] * b[..., :3]).sum(-1, keepdims=True)], -1)


def turned(q, ways):
    return ways + 2.0 * np.cross(q[..., :3], np.cross(q[..., :3], ways) + q[..., 3:] * ways)


def about(forward=0.0, aside=0.0):
    """The turn by some degrees to the front and to the left."""
    a, b = np.radians(forward) / 2, np.radians(aside) / 2
    return product(np.array([0.0, 0.0, np.sin(b), np.cos(b)]), np.array([np.sin(a), 0.0, 0.0, np.cos(a)]))


class Pose:
    """Where bones are after some turns. It mixes them as crowd.wgsl does, as dual quaternions."""

    def __init__(self, joints, count, turns):
        self.turns, places = np.tile([0.0, 0.0, 0.0, 1.0], (count, 1)), np.tile(joints[0], (count, 1))
        rest = places.copy()
        rest[: len(NAMES)] = joints
        for bone, (name, parent) in enumerate(zip(NAMES, PARENTS)):
            own = turns.get(name, self.turns[bone])
            if parent >= 0:
                places[bone] = places[parent] + turned(self.turns[parent], joints[bone] - joints[parent])
                own = product(self.turns[parent], own)
            self.turns[bone] = own
        shift = places - turned(self.turns, rest)
        self.shifts = 0.5 * product(np.concatenate([shift, np.zeros((count, 1))], 1), self.turns)

    def __call__(self, places, weights, ways=None):
        much = np.where(self.turns[weights.argmax(1)] @ self.turns.T < 0.0, -weights, weights)
        real, dual = much @ self.turns, much @ self.shifts
        long = np.linalg.norm(real, axis=1, keepdims=True)
        real, dual = real / long, dual / long
        shift = 2.0 * (real[:, 3:] * dual[:, :3] - dual[:, 3:] * real[:, :3] + np.cross(real[:, :3], dual[:, :3]))
        moved = turned(real, places) + shift
        return moved if ways is None else (moved, turned(real, ways))


class Thighs:
    """Trousers below the hem of what hangs over them, in all of these poses."""

    def __init__(self, joints, places, normals, weights):
        self.held = []
        for bend, lean, wide in BENT:
            for left, right in ((1, 1), (1, 0), (0, 1)):
                turns = dict(
                    LeftUpLeg=about(-bend * left, wide * left), RightUpLeg=about(-bend * right, -wide * right),
                    Spine=about(0.5 * lean), Spine1=about(0.5 * lean),
                )
                pose = Pose(joints, weights.shape[1], turns)
                there, ways = pose(places, weights, normals)
                self.held.append((pose, cKDTree(there), there, ways))

    def reach(self, places, weights):
        """How far, in metres, each place would have to go to be out of them wherever they are."""
        worst = np.full(len(places), -1.0)
        for pose, tree, there, ways in self.held:
            moved = pose(places, weights)
            far, near = tree.query(moved, workers=2)
            out = np.einsum("ij,ij->i", moved - there[near], ways[near])
            beside = np.sqrt(np.maximum(far**2 - out**2, 0.0))
            worst = np.maximum(worst, np.where(beside < 0.020, AWAY - out, -1.0))
        return worst


def lifted(places, weights, thighs, top):
    """Weights with which cloth gives way to thighs. `top` is how high the trousers go up."""
    side = smooth(-0.05, 0.05, places[:, 0])[:, None]
    toward = np.zeros_like(weights)
    toward[:, THIGHS] = np.concatenate([side, 1.0 - side], 1)
    along = lambda much: weights + much[:, None] * (toward - weights)
    steps = np.linspace(0.0, 0.7, 15)
    reach = np.stack([thighs.reach(places, along(np.full(len(places), it))) for it in steps], 1)
    clear = reach <= 0.0
    least = steps[np.where(clear.any(1), clear.argmax(1), reach.argmin(1))]
    # All of the cloth around such a place goes along a little, so that it stays smooth.
    far, near = cKDTree(places).query(places, k=120, distance_upper_bound=0.035, workers=2)
    there = near < len(places)
    near, share = np.where(there, near, 0), np.where(there, np.exp(-((far / 0.014) ** 2)), 0.0)
    even = lambda it: (share * it[near]).sum(1) / share.sum(1)
    much, fades = least, smooth(top + 0.02, top - 0.04, places[:, 1])
    for turn in range(12):
        much = even(even(much)) * fades
        hit = thighs.reach(places, along(much)) > 0.001
        if not hit.any():
            break
        much = np.where(hit, np.maximum(least, much) + 0.02, much)
    print(f"{(least > 0.0).sum()} places of {len(places)} give way to thighs, by up to {100 * much.max():.0f} %", flush=True)
    return along(much)
