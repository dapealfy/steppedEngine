"""The body that all men share, and the one that all women share, as the game needs it:
at rest, with the way its picture is laid out, how it changes when somebody is heavier,
how the people from Tripo stood on average, and shoes for its feet.

    Blender -b --factory-startup -P scripts/character/npcs/basis.py -- CACHE female

reads what bodies.py has written and writes `CACHE/basis-female.npz`.
"""

import glob
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import match as M
import surface as F
from match import COUNT, NAMES, TALL, B, smooth

# The picture of a person: the head lies in its upper part, the body in the lower one.
SIDE = 1024
HEAD = 576
# How far head and body reach over each other at the neck, on each side of the cut.
OVER = 0.012


class Basis:
    """What the other scripts need to know about the shared body."""

    def __init__(self, cache, sex):
        held = np.load(os.path.join(cache, f"basis-{sex}.npz"))
        for name in held.files:
            setattr(self, name, held[name])
        self.sex = sex
        self.evener = M.Evener(self.triangles, COUNT)

    def legs_together(self):
        """The same pose, but with legs as at rest, which is how skirts hang."""
        hips = NAMES.index("Hips")
        for bone in bones_of("Leg", "Foot", "Toe"):
            self.turn[bone] = self.turn[hips]
            self.at[bone] = self.at[hips] + self.size * self.turn[hips] @ (self.joints[bone] - self.joints[hips])
        return self

    def posed(self, places, weights):
        """Where places at rest go when they stand as the people from Tripo did."""
        alone = np.einsum("bij,nbj->nbi", self.turn, self.size * (places[:, None] - self.joints[None])) + self.at[None]
        return (weights[..., None] * alone).sum(1)

    def rested(self, places, weights):
        """The way back."""
        return unposed(places, weights, self.at, self.turn, self.size, self.joints, self.joints)


def unposed(places, weights, at, turn, size, own, joints):
    """Where something lies at rest that bones moved: from their joints `own` to `at`, with
    the joints at `joints` afterwards."""
    matrix = np.einsum("nb,bij->nij", weights, turn) * size
    shift = weights @ (at - size * np.einsum("bij,bj->bi", turn, own))
    back = np.linalg.solve(matrix, (places - shift)[..., None])[..., 0]
    return back + weights @ (joints - own)


def mean_turn(turns):
    u, _, v = np.linalg.svd(np.mean(turns, 0))
    return u @ np.diag([1.0, 1.0, np.sign(np.linalg.det(u @ v))]) @ v


def bones_of(*parts):
    return [index for index, name in enumerate(NAMES) if any(it in name for it in parts)]


def shaped(base, sex, weight, muscle):
    shares = B.build(base, sex, 28, dict(asian=0.34, african=0.33, caucasian=0.33), muscle=muscle, weight=weight, height=0.5, proportions=0.6, cup=0.5)
    body = B.Body(base, shares, TALL)
    found = body.bones()
    joints = np.array([found[name][0] if np.ndim(found[name]) == 2 else found[name] for name in NAMES])
    return body, body.places[:COUNT].copy(), joints


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    cache, sex = words[0], words[1]
    base = B.Base()
    held = np.load(os.path.join(cache, f"body-{sex}.npz"))
    places, joints, weights, triangles = (held[it] for it in ("places", "joints", "weights", "triangles"))
    weights = weights / weights.sum(1, keepdims=True)

    # Fingers come from the body that everything began with: the mean of so many hands
    # has none that are clean.
    body, own, own_joints = shaped(base, sex, 0.56, 0.65)
    hands = smooth(0.30, 0.97, weights[:, bones_of("Hand", "Fingers", "Tips")].sum(1))[:, None]
    places = places + hands * (own + weights @ (joints - own_joints) - places)

    # How they stood in front of Tripo.
    poses = [np.load(it) for it in sorted(glob.glob(os.path.join(cache, "match", f"*-{sex[0]}-*.npz")))]
    turn = np.array([mean_turn([it["turn"][bone] for it in poses]) for bone in range(len(NAMES))])
    at = np.mean([it["at"] for it in poses], 0)
    size = float(np.mean([it["size"] for it in poses]))

    # Heavier: the same skeleton with more on it. The base mesh knows only people of some
    # weight, so this goes further, and adds a belly.
    _, light, light_joints = shaped(base, sex, 0.5, 0.5)
    _, more, more_joints = shaped(base, sex, 1.0, 0.5)
    heavier = 2.0 * (more - light - weights @ (more_joints - light_joints))
    normals = M.normals_of(places, triangles)
    of = lambda *parts: weights[:, bones_of(*parts)].sum(1)
    trunk = of("Hips", "Spine") + 0.5 * of("UpLeg")
    waist = 0.5 * (joints[NAMES.index("Spine")][1] + joints[NAMES.index("Hips")][1])
    hump = lambda middle, wide: np.exp(-(((places[:, 1] - middle) / wide) ** 2))
    man = sex == "male"
    front = np.clip(normals[:, 2], 0.0, 1.0) ** 0.7
    belly = trunk * front * hump(waist + (0.055 if man else 0.02), 0.13 if man else 0.12) * np.exp(-((places[:, 0] / 0.17) ** 4))
    heavier[:, 2] += (0.062 if man else 0.040) * belly
    heavier[:, 1] -= 0.010 * belly
    sides = trunk * np.abs(normals[:, 0]) * hump(waist, 0.12)
    heavier[:, 0] += np.sign(places[:, 0]) * (0.020 if man else 0.024) * sides
    heavier = F.softened(heavier, triangles, 10)
    ends = of("Hand", "Fingers", "Tips", "Foot", "Toe")
    heavier *= (1.0 - smooth(0.2, 0.9, ends))[:, None]

    # The cut goes through the middle of the neck, across it.
    neck, head = joints[NAMES.index("Neck")], joints[NAMES.index("Head")]
    way = (head - neck) / np.linalg.norm(head - neck)
    above = (places - neck - 0.42 * (head - neck)) @ way
    own_neck = weights[:, bones_of("Neck", "Head")].sum(1) > 0.3
    is_head = own_neck & (above > OVER)
    kept = triangles[~is_head[triangles].any(1)]
    # Without what lies inside of the mouth and the like.
    piece = F.together(kept, COUNT)
    largest = np.bincount(piece[kept[:, 0]]).argmax()
    kept = kept[piece[kept[:, 0]] == largest]

    # Its picture: the layout of the base mesh, whose five pieces are the trunk, the arms
    # and the legs. Hands are seen from close by, and what clothes cover mostly is not.
    faces, corners = base.faces_of("body")
    known = {}
    for face, corner in zip(faces, corners):
        for i in range(1, len(face) - 1):
            known[face[0], face[i], face[i + 1]] = (corner[0], corner[i], corner[i + 1])
    corner = np.array([known[tuple(it)] for it in kept.tolist()])
    flat = base.uv[corner] * [1.0, -1.0]
    _, piece = np.unique(F.together(corner, len(base.uv))[corner[:, 0]], return_inverse=True)
    count = piece.max() + 1
    # Where each piece goes, in pixels of the lower part: the trunk with the legs over most
    # of it, and hands and feet, which are small, larger beside it.
    spots = {"trunk": (3, 3, 742, SIDE - HEAD - 3)}
    for column, side in enumerate(("Left", "Right")):
        first = 750 + 137 * column
        spots[side + "Hand"] = (first, 3, first + 133, 226)
        spots[side + "Foot"] = (first, 232, first + 133, SIDE - HEAD - 3)
    uv = np.zeros((len(kept), 3, 2))
    for it in range(count):
        mine = kept[piece == it]
        share = lambda *parts: weights[mine][:, :, bones_of(*parts)].sum(2).mean()
        side = "Left" if places[mine][..., 0].mean() > 0.0 else "Right"
        kind = side + "Hand" if share("Arm", "Hand", "Fingers", "Tips") > 0.6 else side + "Foot" if share("Leg", "Foot", "Toe") > 0.8 else "trunk"
        left, top, right, low = spots[kind]
        own = flat[piece == it]
        if (np.ptp(own[..., 0]) > np.ptp(own[..., 1])) != (right - left > low - top):
            own = np.stack([-own[..., 1], own[..., 0]], -1)
        first, extent = own.reshape(-1, 2).min(0), np.ptp(own.reshape(-1, 2), 0)
        scale = np.array([(right - left) / extent[0], (low - top) / extent[1]])
        if kind != "trunk":
            scale[:] = scale.min()
        uv[piece == it] = (own - first) * scale + [left, top]
    uv = (uv + [0.0, HEAD]) / SIDE
    np.savez(
        os.path.join(cache, f"basis-{sex}.npz"),
        places=places, joints=joints, weights=weights, triangles=triangles, normals=normals, heavier=heavier,
        at=at, turn=turn, size=size, kept=kept, uv=uv, above=above, own_neck=own_neck, neck=neck, way=way, rest=joints,
    )
    share = F.areas(uv.reshape(-1, 2), np.arange(len(kept) * 3).reshape(-1, 3)).sum() / ((SIDE - HEAD) / SIDE)
    print(f"{sex}: {len(kept)} triangles below the neck, {piece.max() + 1} pieces fill {share:.2f} of their part, size {size:.3f}, heavier by up to {1000 * np.linalg.norm(heavier, axis=1).max():.0f} mm")


if __name__ == "__main__":
    main()
