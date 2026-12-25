"""Finds out where the bones of a model are: an average body with bones is posed like it
and then moulded onto its surface, so that every place on one belongs to a place on the
other.

Lengths are in metres, for somebody 1.75 m tall. Axes as in the game: y up, z ahead, x
to the left of the person.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "crowd"))

import body as B
from body import BONES, smooth

NAMES = [name for name, _ in BONES]
PARENTS = [NAMES.index(parent) if parent else -1 for _, parent in BONES]
TALL = 1.75
COUNT = 13380


def below(bone):
    """A bone and all that hang on it."""
    result = [bone]
    for index in range(bone + 1, len(NAMES)):
        if PARENTS[index] in result:
            result.append(index)
    return result


BELOW = [below(it) for it in range(len(NAMES))]


def normals_of(places, triangles):
    a, b, c = (places[triangles[:, it]] for it in range(3))
    flat = np.cross(b - a, c - a)
    result = np.stack([sum(np.bincount(triangles[:, corner], flat[:, axis], len(places)) for corner in range(3)) for axis in range(3)], 1)
    return result / np.maximum(np.linalg.norm(result, axis=1, keepdims=True), 1e-12)


def turns(way):
    """The rotation matrix of a turn around `way` by its length."""
    angle = np.linalg.norm(way)
    return np.eye(3) if angle < 1e-12 else B.rotation(way / angle, angle)


class Evener:
    """Spreads what is known at some corners of a mesh over all of it."""

    def __init__(self, triangles, count):
        edges = np.concatenate([triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]]])
        edges = np.unique(np.sort(edges, 1), axis=0)
        both = np.concatenate([edges, edges[:, ::-1]])
        both = both[np.argsort(both[:, 0], kind="stable")]
        self.edges, self.count, self.to = edges, count, both[:, 1]
        self.degree = np.bincount(both[:, 0], minlength=count).astype(float)
        self.starts = np.concatenate([[0], np.cumsum(np.bincount(both[:, 0], minlength=count))])
        self.has = self.degree > 0

    def around(self, values):
        """The sum over all neighbours of each corner."""
        gathered = np.concatenate([np.zeros((1, values.shape[1])), np.cumsum(values[self.to], 0)])
        return gathered[self.starts[1:]] - gathered[self.starts[:-1]]

    def spread(self, known, much, stiff, rounds=40, start=None):
        """The smoothest numbers that stay close to `known` where `much` of it counts."""
        much = much[:, None]
        diagonal = much + stiff * self.degree[:, None] + 1e-6
        apply = lambda it: much * it + stiff * (self.degree[:, None] * it - self.around(it)) + 1e-6 * it
        result = np.zeros_like(known) if start is None else start.copy()
        rest = much * known - apply(result)
        way = rest / diagonal
        old = (rest * way).sum(0)
        towards = way.copy()
        for _ in range(rounds):
            moved = apply(towards)
            step = old / np.maximum((towards * moved).sum(0), 1e-30)
            result += step * towards
            rest -= step * moved
            way = rest / diagonal
            new = (rest * way).sum(0)
            towards = way + towards * (new / np.maximum(old, 1e-30))
            old = new
        return result


class Average:
    """The body that is put into everybody: its skin at rest, its joints, and which bones
    each place follows."""

    def __init__(self, base, sex, places=None, joints=None):
        shares = B.build(base, sex, 28, dict(asian=0.34, african=0.33, caucasian=0.33), muscle=0.65, weight=0.56, height=0.5, proportions=0.6, cup=0.5)
        body = B.Body(base, shares, TALL)
        self.sex, self.body = sex, body
        faces, _ = base.faces_of("body")
        self.triangles = np.array([[f[0], f[i], f[i + 1]] for f in faces for i in range(1, len(f) - 1)])
        self.weights = body.skin_weights()[:COUNT]
        found = body.bones()
        self.joints = np.array([found[name][0] if np.ndim(found[name]) == 2 else found[name] for name in NAMES]) if joints is None else joints
        self.places = body.places[:COUNT].copy() if places is None else places
        self.evener = Evener(self.triangles, COUNT)
        self.kinds(base)

    def kinds(self, base):
        """Which places count: not the inside of the mouth, the nose and the eyes, and
        whether hair may grow there."""
        flat = base.places[:COUNT] * 0.1
        first = flat - [0.0, 0.0, 0.0]
        self.flat = first
        head = self.weights[:, [NAMES.index("Head")]].sum(1)
        self.is_head = head > 0.5
        # Skin that looks outwards: seen from far away, nothing lies in front of it.
        from mathutils.bvhtree import BVHTree

        tree = BVHTree.FromPolygons(self.places.tolist(), self.triangles.tolist())
        normals = normals_of(self.places, self.triangles)
        self.outside = np.ones(COUNT, bool)
        for it in np.flatnonzero(self.is_head):
            hit = tree.ray_cast((self.places[it] + normals[it] * 0.001).tolist(), normals[it].tolist(), 0.06)
            self.outside[it] = hit[0] is None


class Pose:
    """Where every bone of the average body is in somebody."""

    def __init__(self, average):
        self.rest = average.joints
        self.at = average.joints.copy()
        self.turn = np.tile(np.eye(3), (len(NAMES), 1, 1))
        self.size = 1.0

    def places(self, places, weights):
        """Where places at rest go, and what each bone alone would do with them."""
        alone = np.einsum("bij,nbj->nbi", self.turn, self.size * (places[:, None] - self.rest[None])) + self.at[None]
        return (weights[..., None] * alone).sum(1)


class Target:
    """The surface of a model, in metres and standing on the ground."""

    def __init__(self, model, tall):
        from mathutils.bvhtree import BVHTree

        self.places = model.places.astype(float) * tall
        self.places[:, 1] -= self.places[:, 1].min()
        self.faces = model.faces
        self.normals = model.normals.astype(float)
        self.tree = BVHTree.FromPolygons(self.places.tolist(), self.faces.tolist())
        self.flat = np.cross(self.places[self.faces[:, 1]] - self.places[self.faces[:, 0]], self.places[self.faces[:, 2]] - self.places[self.faces[:, 0]])
        self.flat /= np.maximum(np.linalg.norm(self.flat, axis=1, keepdims=True), 1e-12)

    def closest(self, places, far):
        """The closest place of the surface to each, which way it faces, and which face
        that is, or -1."""
        found = np.zeros_like(places)
        index = np.full(len(places), -1)
        find = self.tree.find_nearest
        for it, place in enumerate(places.tolist()):
            hit = find(place, far)
            if hit[2] is not None:
                found[it] = hit[0]
                index[it] = hit[2]
        normal = np.zeros_like(places)
        ok = index >= 0
        if ok.any():
            faces = self.faces[index[ok]]
            share = weights_in(found[ok], *(self.places[faces[:, it]] for it in range(3)))
            smooth_side = (share[..., None] * self.normals[faces]).sum(1)
            normal[ok] = smooth_side / np.maximum(np.linalg.norm(smooth_side, axis=1, keepdims=True), 1e-9)
        return found, normal, index


def weights_in(place, a, b, c):
    """How much each corner of a triangle has in a place on it."""
    u, v, w = b - a, c - a, place - a
    uu, uv, vv, wu, wv = (np.einsum("ij,ij->i", x, y) for x, y in ((u, u), (u, v), (v, v), (w, u), (w, v)))
    size = np.maximum(uu * vv - uv * uv, 1e-18)
    s, t = (vv * wu - uv * wv) / size, (uu * wv - uv * wu) / size
    share = np.clip(np.stack([1.0 - s - t, s, t], 1), 0.0, 1.0)
    return share / share.sum(1, keepdims=True)


# How freely each bone may turn, and be moved from where it belongs. Nobody bends their
# back much while they stand for a picture.
FREE_TURN = dict(Hips=1.0, Spine=0.3, Spine1=0.3, Spine2=0.3, Neck=0.7, Head=0.8, Shoulder=0.35, ForeArm=1.0, Arm=1.0, Hand=0.7, Fingers=0.4, Tips=0.3, UpLeg=1.0, Leg=0.8, Foot=0.8, ToeBase=0.5)
FREE_MOVE = dict(Hips=1.0, Spine=0.25, Spine1=0.25, Spine2=0.25, Neck=0.3, Head=0.3, Shoulder=0.25, ForeArm=0.35, Arm=0.35, Hand=0.35, Fingers=0.15, Tips=0.1, UpLeg=0.25, Leg=0.45, Foot=0.45, ToeBase=0.2)


def free(table, name):
    return next(much for key, much in table.items() if name.endswith(key))


def pose(average, target, counts, rounds=36, tell=False):
    """Poses the average body like a model. `counts` says how much each of its places
    does, from 0 to 1."""
    it = Pose(average)
    chosen = np.flatnonzero(counts > 0.0)
    chosen = chosen[:: max(len(chosen) // 4200, 1)]
    rest, weights = average.places[chosen], average.weights[chosen]
    held = np.stack([weights[:, BELOW[bone]].sum(1) for bone in range(len(NAMES))], 1)
    offset = np.zeros((len(NAMES), 3))
    turned = np.zeros((len(NAMES), 3))
    size = len(NAMES) * 6 + 1
    for step in range(rounds):
        share = step / (rounds - 1)
        far = 0.16 * (1.0 - share) ** 1.5 + 0.028
        everything = it.places(average.places, average.weights)
        normals = normals_of(everything, average.triangles)[chosen]
        now = everything[chosen]
        found, sides, index = target.closest(now, far)
        fits = np.einsum("ij,ij->i", normals, sides)
        gap = found - now
        # Whatever lies far off counts less and less.
        away = np.linalg.norm(gap, axis=1)
        own = counts[chosen] * (index >= 0) * smooth(0.35, 0.8, fits) / (1.0 + (away / (0.4 * far)) ** 2)
        rows, values, much = [], [], []
        # Against the surface it may slide, but not far.
        for way, strong in ((sides, 1.0), (None, 0.035)):
            for axis in range(1 if way is not None else 3):
                direction = way if way is not None else np.tile(np.eye(3)[axis], (len(now), 1))
                row = np.zeros((len(now), size))
                for bone in range(len(NAMES)):
                    arm = now - it.at[bone]
                    row[:, bone * 6 : bone * 6 + 3] = np.cross(arm, direction) * held[:, bone, None]
                    row[:, bone * 6 + 3 : bone * 6 + 6] = direction * held[:, bone, None]
                row[:, -1] = ((now - it.at[0]) * direction).sum(1)
                rows.append(row)
                values.append((gap * direction).sum(1))
                much.append(own * strong)
        rows, values, much = np.concatenate(rows), np.concatenate(values), np.concatenate(much)
        matrix = (rows * much[:, None]).T @ rows
        side = rows.T @ (values * much)
        total = own.sum()
        for bone, name in enumerate(NAMES):
            loose, moves = free(FREE_TURN, name), free(FREE_MOVE, name)
            # In parts of the whole: a turn by one radian weighs as much as so many metres off.
            for axis in range(3):
                spot = bone * 6 + axis
                stiff = total * (0.012 / loose) ** 2 * (0.2 if bone == 0 else 1.0)
                matrix[spot, spot] += stiff
                side[spot] -= stiff * turned[bone, axis]
                matrix[spot, spot] += total * 0.02**2 * (1.0 - share)
                spot += 3
                stiff = total * (0.10 / moves) ** 2 if bone else 1e-6 * total
                matrix[spot, spot] += stiff
                side[spot] -= stiff * offset[bone, axis]
        matrix[-1, -1] += total * 0.05**2
        side[-1] -= total * 0.05**2 * np.log(it.size)
        answer = np.linalg.solve(matrix, side)
        answer[:-1] = np.clip(answer[:-1], -0.25, 0.25)
        grown = np.exp(np.clip(answer[-1], -0.05, 0.05))
        root = it.at[0].copy()
        it.size *= grown
        it.at = root + (it.at - root) * grown
        for bone in range(len(NAMES)):
            turn, move = answer[bone * 6 : bone * 6 + 3], answer[bone * 6 + 3 : bone * 6 + 6]
            spin, middle = turns(turn), it.at[bone].copy()
            for other in BELOW[bone]:
                it.turn[other] = spin @ it.turn[other]
                it.at[other] = spin @ (it.at[other] - middle) + middle + move
            turned[bone] += turn
            offset[bone] += move
        if tell and step % 6 == 5:
            sure = own > 0.05
            print(f"  step {step + 1}: {1000 * np.sqrt((values[: len(now)][sure] ** 2).mean()):.1f} mm off, {sure.mean():.2f} of all places, size {it.size:.3f}")
    return it


def mould(average, target, places, counts, rounds=(3.0, 1.5, 0.8, 0.4, 0.2, 0.1, 0.05, 0.03, 0.03), far=0.05):
    """Moves the posed skin onto the surface of the model. Returns it, and how sure each
    place of it is."""
    now = places.copy()
    sure = np.zeros(len(now))
    for step, stiff in enumerate(rounds):
        normals = normals_of(now, average.triangles)
        found, sides, index = target.closest(now, far)
        fits = np.einsum("ij,ij->i", normals, sides)
        away = np.linalg.norm(found - now, axis=1)
        reach = far * (1.0 - 0.55 * step / len(rounds))
        sure = counts * (index >= 0) * smooth(0.45, 0.85, fits) * smooth(reach, 0.5 * reach, away)
        # Straight to the surface, rather than along it.
        gap = np.einsum("ij,ij->i", found - now, sides)[:, None] * sides
        gap = 0.75 * gap + 0.25 * (found - now)
        now = now + average.evener.spread(gap, sure, stiff)
    return now, sure
