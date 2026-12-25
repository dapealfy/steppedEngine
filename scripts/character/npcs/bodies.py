"""One body for all men and one for all women: the mean of those that Tripo made, standing
at ease as the game wants it. All clothes are made for these two, so that everybody can
wear everything.

    Blender -b --factory-startup -P scripts/character/npcs/bodies.py -- CACHE female

writes `CACHE/body-female.npz` with the skin and the joints of that body, and for every
woman `CACHE/match/NAME.npz` with where that skin lies on her model.
"""

import os
import sys
from concurrent.futures import ThreadPoolExecutor

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import match as M
import models
from match import COUNT, NAMES, PARENTS, TALL, B, smooth

# How far beyond the skin a model may reach before that must be hair, in metres.
HAIR = 0.010


def counted(average):
    """How much each place of the average body does to pose it: the skin, and the face as
    one sees it from in front, but not the rest of the head, where hair grows."""
    normals = M.normals_of(average.places, average.triangles)
    head = average.joints[NAMES.index("Head")]
    counts = np.where(average.is_head, 0.0, 1.0)
    high = average.places[:, 1] - head[1]
    front = average.is_head & average.outside & (normals[:, 2] > 0.35) & (high < 0.13) & (np.abs(average.places[:, 0]) < 0.055)
    counts[front] = 0.6
    return counts


def bald(average, target, places, normals):
    """The same model without its hair below the head: whatever stands out from the body
    around the neck, the shoulders, the chest and the back."""
    from mathutils.bvhtree import BVHTree

    tree = BVHTree.FromPolygons(places.tolist(), average.triangles.tolist())
    high = places[:, 1].max()
    near = np.flatnonzero(target.places[:, 1] > 0.62 * high)
    out = np.zeros(len(target.places))
    for it in near:
        hit = tree.find_nearest(target.places[it].tolist(), 0.3)
        if hit[2] is None:
            out[it] = 0.3
            continue
        corner = average.triangles[hit[2]]
        away = target.places[it] - np.array(hit[0])
        out[it] = np.linalg.norm(away) if away @ normals[corner].mean(0) > 0.0 else 0.0
    # Arms are no hair, however far off they are.
    arms = average.weights[:, [index for index, name in enumerate(NAMES) if "Arm" in name or "Hand" in name or "Fingers" in name or "Tips" in name]].sum(1)
    held = np.zeros(len(target.places))
    for it in near:
        hit = tree.find_nearest(target.places[it].tolist(), 0.3)
        if hit[2] is not None:
            held[it] = arms[average.triangles[hit[2]]].mean()
    hair = (out > HAIR) & (held < 0.8)
    keep = ~hair[target.faces].any(1)
    from types import SimpleNamespace

    other = SimpleNamespace(places=target.places / TALL, normals=target.normals, faces=target.faces[keep])
    result = M.Target(other, TALL)
    # It stands where it stood.
    shift = target.places[:, 1].min() - result.places[:, 1].min()
    result.places[:, 1] += shift
    return result, hair


def rested(average, pose, places, joints):
    """Where moulded skin lies when they stand at ease with these joints."""
    matrix = np.einsum("nb,bij->nij", average.weights, pose.turn) * pose.size
    shift = average.weights @ (pose.at - pose.size * np.einsum("bij,bj->bi", pose.turn, average.joints))
    back = np.linalg.solve(matrix, (places - shift)[..., None])[..., 0]
    return back + average.weights @ (joints - average.joints)


def spans(average, pose):
    """From every joint's parent to it, as it is in somebody who stands at ease."""
    result = np.zeros((len(NAMES), 3))
    for bone, parent in enumerate(PARENTS):
        if parent >= 0:
            result[bone] = pose.turn[parent].T @ (pose.at[bone] - pose.at[parent]) / pose.size
    return result


def mirror(base):
    """The place on the other side of the body for each place of the skin."""
    from mathutils.kdtree import KDTree

    flat = base.places[:COUNT]
    tree = KDTree(COUNT)
    for index, it in enumerate(flat):
        tree.insert(it.tolist(), index)
    tree.balance()
    return np.array([tree.find((it * [-1.0, 1.0, 1.0]).tolist())[1] for it in flat])


OTHER = [NAMES.index(it.replace("Left", "#").replace("Right", "Left").replace("#", "Right")) for it in NAMES]


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    cache, sex = words[0], words[1]
    names = [it for it in models.PEOPLE if f"-{sex[0]}-" in it]
    base = B.Base()
    other = mirror(base)
    average = M.Average(base, sex)
    people = {it: models.known("people", it, os.path.join(cache, "people")) for it in names}
    targets = {it: M.Target(people[it], TALL) for it in names}
    for turn in range(2):
        counts = counted(average)
        shapes, sures, bones, sizes = [], [], [], []
        chosen = [it for it in names if it.endswith("short")] if turn == 0 else names
        kept = {}

        def one(name):
            target = targets[name]
            pose = M.pose(average, target, counts)
            posed = pose.places(average.places, average.weights)
            if turn:
                normals = M.normals_of(posed, average.triangles)
                target, _ = bald(average, target, posed, normals)
                pose = M.pose(average, target, counts, rounds=24)
                posed = pose.places(average.places, average.weights)
            now, sure = M.mould(average, target, posed, counts)
            return name, pose, now, sure

        for name, pose, now, sure in map(one, chosen):
            kept[name] = (pose, now, sure)
            bones.append(spans(average, pose))
            sizes.append(pose.size)
            shapes.append((pose, now))
            sures.append(sure)
        # The joints first, as they lie in most of them, and the same on both sides.
        span = np.median(bones, 0)
        joints = average.joints.copy()
        for bone, parent in enumerate(PARENTS):
            if parent >= 0:
                joints[bone] = joints[parent] + span[bone]
        flip = np.array([-1.0, 1.0, 1.0])
        joints = 0.5 * (joints + joints[OTHER] * flip)
        rest = np.array([rested(average, pose, now, joints) for pose, now in shapes])
        sure = np.array(sures) + 1e-4
        middle = np.median(rest, 0)
        near = sure * np.exp(-((np.linalg.norm(rest - middle, axis=2) / 0.02) ** 2))
        mean = (rest * near[..., None]).sum(0) / near.sum(0)[:, None]
        mean = 0.5 * (mean + mean[other] * flip)
        # Without the creases that so many different ones leave.
        known = np.clip(np.max(sure, 0), 0.0, 1.0)
        own = average.places + average.weights @ (joints - average.joints)
        places = own + average.evener.spread(mean - own, np.where(counts > 0, known, 0.0) + 0.02 * (counts == 0), 0.6)
        floor = places[:, 1].min()
        places[:, 1] -= floor
        joints[:, 1] -= floor
        print(f"{sex}, round {turn + 1}: {len(chosen)} people, {places[:, 1].max():.3f} m tall, size {np.mean(sizes):.3f}, off by {1000 * np.linalg.norm(rest - mean, axis=2)[sure > 0.5].mean():.1f} mm on average", flush=True)
        before = average
        average = M.Average(base, sex, places, joints)
    os.makedirs(os.path.join(cache, "match"), exist_ok=True)
    np.savez(os.path.join(cache, f"body-{sex}.npz"), places=places, joints=joints, weights=average.weights, triangles=average.triangles, other=other)
    for name, (pose, now, sure) in kept.items():
        # What they were matched with is the body of the round before.
        np.savez(os.path.join(cache, "match", f"{name}.npz"), now=now, sure=sure, at=pose.at, turn=pose.turn, size=pose.size, rest=before.joints)


if __name__ == "__main__":
    main()
