"""Writes what all men share, and all women: the skin below the neck, and the shoes.

    Blender -b --factory-startup -P scripts/character/npcs/rest.py -- CACHE OUT female

writes `OUT/body-female.part` and `OUT/shoes-female-trainers.part` and the like.
"""

import os
import sys
from types import SimpleNamespace

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils.bvhtree import BVHTree

import match as M
import surface as F
from basis import Basis, bones_of
from clothes import openness
from match import COUNT, NAMES, smooth

import wear as W

UPPER, SOLE, LACES = 0, 1, 2
KINDS = ("trainers", "thong", "strap")
# How far above the cut through the neck the skin of the body ends.
REACHES = 0.024


def split(tris, uv):
    """Corners that have one place in the picture each: which place each one is, and the
    corners of all triangles."""
    key = np.concatenate([tris.reshape(-1, 1), np.round(uv.reshape(-1, 2) * 16384)], 1).astype(np.int64)
    _, first, corner = np.unique(key, axis=0, return_index=True, return_inverse=True)
    return tris.reshape(-1)[first], first, corner.reshape(-1).astype(np.uint32)


def pulled_up(basis, places):
    """The skin below the neck, whose upper edge goes on below that of the head. The edges of
    heads have notches of up to 11 mm, through which one would look into the neck."""
    sides = np.sort(np.concatenate([basis.kept[:, [0, 1]], basis.kept[:, [1, 2]], basis.kept[:, [2, 0]]]), 1)
    sides, often = np.unique(sides, axis=0, return_counts=True)
    edge = np.unique(sides[often == 1])
    edge = edge[(basis.own_neck[edge] > 0) & (basis.above[edge] > -0.012)]
    tree = BVHTree.FromPolygons(basis.places.tolist(), basis.triangles.tolist())
    goal = basis.places[edge] + (REACHES - basis.above[edge])[:, None] * basis.way
    found, face = F.closest(tree, goal, 0.05)
    way = basis.normals[basis.triangles[face]].mean(1)
    places = places.copy()
    places[edge] = found - 0.0035 * way / np.linalg.norm(way, axis=1, keepdims=True)
    return places


def body(basis, out):
    inner, tris = F.used(basis.kept, COUNT)
    places, normals = basis.places, basis.normals
    open_ = F.softened(openness(places, normals, basis.triangles, rays=32), basis.triangles, 2)
    # Arms hang down in the street, and legs move: they shade the trunk less than now.
    open_ = 0.25 + 0.75 * open_
    who, first, corners = split(basis.kept, basis.uv)
    order, much = F.four(basis.weights[who])
    # At the neck it lies a little deeper than the head, which reaches over it.
    places = places - normals * (0.0014 * basis.own_neck * smooth(-0.016, -0.004, basis.above))[:, None]
    places = pulled_up(basis, places)
    joints = [dict(name=name, parent=NAMES[M.PARENTS[it]] if M.PARENTS[it] >= 0 else "", at=[float(x) for x in basis.joints[it]]) for it, name in enumerate(NAMES)]
    # How thick the legs are: close to the hip, above the knee, below it and at the foot.
    thick = []
    for bone, spots in (("UpLeg", (0.12, 0.92)), ("Leg", (0.25, 0.88))):
        start, end = basis.joints[NAMES.index("Left" + bone)], basis.joints[NAMES.index("LeftLeg" if bone == "UpLeg" else "LeftFoot")]
        own = basis.weights[:, NAMES.index("Left" + bone)] > 0.5
        for spot in spots:
            middle = start + spot * (end - start)
            near = own & (np.abs(places[:, 1] - middle[1]) < 0.02)
            flat = places[near][:, [0, 2]]
            thick.append(float(0.25 * (np.ptp(flat[:, 0]) + np.ptp(flat[:, 1]))))
    low = basis.joints[NAMES.index("LeftHand")][1]
    trunk = (np.abs(places[:, 1] - low) < 0.05) & (basis.weights[:, bones_of("Arm", "Hand", "Fingers", "Tips")].sum(1) < 0.3)
    header = dict(name=basis.sex, kind="body", sex=basis.sex, bones=joints, tall=float(places[:, 1].max()), thigh=thick[:2], shin=thick[2:], wide=float(np.abs(places[trunk][:, 0]).max()))
    F.write(
        os.path.join(out, f"body-{basis.sex}.part"), header,
        dict(
            places=places[who].astype(np.float32), normals=normals[who].astype(np.float32), uv=basis.uv.reshape(-1, 2)[first].astype(np.float32),
            bones=order, weights=much, openness=open_[who].astype(np.float32), heavier=basis.heavier[who].astype(np.float32),
            corners=corners, place=who.astype(np.uint32), all=places.astype(np.float32), faces=basis.triangles.astype(np.uint32),
        ),
    )
    print(f"{basis.sex}: {len(tris)} triangles, {len(who)} corners, feet from {places[:, 1].min():.3f}, thighs {header['thigh']}, shins {header['shin']}, wide {header['wide']:.3f}")


def shoes(basis, out, kind):
    joints = {name: (basis.joints[it],) for it, name in enumerate(NAMES)}
    # The ground is where their feet end.
    ground = basis.places[:, 1].min()
    skin = basis.places - [0.0, ground, 0.0]
    maker = W.Shoemaker(SimpleNamespace(body=SimpleNamespace(joints=joints), skin=SimpleNamespace(places=skin), scale=1.0))
    made, lift = maker.trainers((UPPER, SOLE, LACES)) if kind == "trainers" else maker.sandals((UPPER, SOLE), kind=kind)
    made.tidy()
    tris = np.array([[f[0], f[i], f[i + 1]] for f in made.faces for i in range(1, len(f) - 1)])
    stuff = np.array([made.stuff[it] for it, f in enumerate(made.faces) for i in range(1, len(f) - 1)])
    places = made.places + [0.0, ground, 0.0]
    normals = M.normals_of(places, tris)
    weights = np.zeros((len(places), len(NAMES)))
    for side, sign in (("Left", 1.0), ("Right", -1.0)):
        foot, toes = NAMES.index(side + "Foot"), NAMES.index(side + "ToeBase")
        own = places[:, 0] * sign > 0.0
        ahead = basis.joints[toes] - basis.joints[foot]
        ahead = ahead * [1, 0, 1] / np.linalg.norm(ahead[[0, 2]])
        share = smooth(-0.022, 0.022, (places - basis.joints[toes]) @ ahead)
        weights[own, foot], weights[own, toes] = 1.0 - share[own], share[own]
    open_ = openness(places, normals, tris, [(basis.places, basis.kept)], rays=32)
    if kind != "trainers":
        open_ = np.maximum(open_, 0.35)
    # Corners between two kinds of stuff belong to one of them each.
    who, first, corners = split(tris, np.repeat(np.stack([stuff, stuff], 1)[:, None] / 8.0, 3, 1))
    order, much = F.four(weights[who])
    # Which places of the skin nobody sees.
    high = np.full(COUNT, -1.0)
    if kind == "trainers":
        feet = basis.weights[:, bones_of("Foot", "Toe", "LeftLeg", "RightLeg")].sum(1) > 0.5
        high[feet & (skin[:, 1] < 0.075)] = 0.004
    header = dict(name=f"{basis.sex}-{kind}", kind="shoes", sex=basis.sex, lift=float(lift - ground), feet=kind)
    F.write(
        os.path.join(out, f"shoes-{basis.sex}-{kind}.part"), header,
        dict(
            places=places[who].astype(np.float32), normals=normals[who].astype(np.float32), uv=np.zeros((len(who), 2), np.float32),
            bones=order, weights=much, openness=open_[who].astype(np.float32), heavier=np.zeros((len(who), 3), np.float32),
            corners=corners, stuff=stuff[first // 3].astype(np.uint8), high=high.astype(np.float32),
        ),
    )
    print(f"{basis.sex} {kind}: {len(tris)} triangles, {len(who)} corners, lift {1000 * (lift - ground):.0f} mm, from {places[:, 1].min():.3f} to {places[:, 1].max():.3f}")


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    cache, out, sex = words
    os.makedirs(out, exist_ok=True)
    basis = Basis(cache, sex)
    body(basis, out)
    for kind in KINDS:
        shoes(basis, out, kind)


if __name__ == "__main__":
    main()
