"""Makes the clothes that fit.py has put onto the shared bodies ready for the game: at
rest, hung on the bones, with skirts on ribs, with a new picture each, and with a note of
how much of its own fabric's colour every pixel shows, so that they can be dyed.

    Blender -b --factory-startup -P scripts/character/npcs/clothes.py -- CACHE OUT [--large] m-jeans ...

writes `OUT/NAME.part` and `OUT/NAME.png`, and for the people of the story `CACHE/cast/NAME-cut.part`. With
--large the pictures are as fine as the player's own skin, and all of them come from the models of the clothes:
../wardrobe/tailor.py makes clothes for him out of those.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import fit as T
import match as M
import surface as F
from basis import Basis, bones_of
from match import COUNT, NAMES, TALL, smooth

import wear as W

RIBS = 8
# What is printed or worked finely gets a whole picture, everything else half of one.
FINE = (
    "m-hawaiian-shirt", "m-plaid-shirt", "m-batik-shirt", "m-tee-sunset", "m-football-jersey",
    "f-maxi-dress", "f-kebaya-sarong", "f-wrap-dress", "f-sundress-floral", "f-kaftan", "f-ruffle-dress", "f-modest-dress", "f-jumpsuit",
)
# The colour of the fabric that can be dyed, where that is not the most common one, and how
# far others may be from it.
FABRIC = {}
# Where Tripo painted shadows in another colour: whatever is as dark as the fabric is fabric.
SHADED = ("f-wrap-dress", "m-shirt-long")
# Shirts whose two fronts lie over each other, and are held together by buttons.
BUTTONED = ("m-linen-shirt", "m-shirt-long", "m-plaid-shirt", "m-hawaiian-shirt", "m-batik-shirt", "f-shirt-sleeveless", "m-feather-shirt", "m-watchman-shirt")
# Tripo scribbled something on the back of these that looks like stains.
SCRIBBLED = ("m-football-jersey",)
# Where Tripo left the armpits grey or dark, which shows once an arm goes up.
ARMPITS = (
    "m-hawaiian-shirt", "m-football-jersey", "m-raglan", "m-polo", "m-linen-shirt", "m-shirt-long", "m-denim-shirt",
    "m-tee-crew", "m-tee-oversized", "m-tee-sunset", "m-tee-vneck",
)
# Those made of plain cloth in two colours, whose seams would show the old one once they are dyed.
PANELS = ("m-football-jersey", "m-raglan", "m-polo", "m-tank-top", "m-tee-striped", "f-bikini-sport:0", "f-bikini-sport:1")
# What the people of the story wear, which cast_cloth.py paints from finer models.
WOVEN = ("m-feather-shirt", "m-rider-jacket", "f-vest-blouse", "m-watchman-shirt", "m-club-polo")
# How much some of it shines, from cotton to silk.
SHINES = {"m-feather-shirt": 0.5, "m-rider-jacket": 0.4, "f-vest-blouse": 0.15, "m-watchman-shirt": 0.05, "m-club-polo": 0.05}
# What has a lining that is crumpled so much in its collar that it would come out through it.
LINED = ("m-rider-jacket",)
# What keeps the inside of its collar, whose edge would be torn without it.
COLLARS = ("m-watchman-shirt", "m-club-polo", "m-batik-shirt")
# Whose collar has holes in its outside, through which the wrong side of its inside is seen.
TANGLED = ("m-batik-shirt",)
# What Tripo tore below the right arm. There it gets its left side once more.
MIRRORED = ("f-vest-blouse",)
# A woman's top that hangs over what she wears below, as those of men do.
OUTSIDE = ("f-vest-blouse",)
# What hangs down from the shoulders without being a skirt.
LOOSE = ("f-kaftan",)
# Whose straps lie on the shoulders instead of standing above them.
STRAPS = ("f-maxi-dress", "f-jumpsuit", "f-mini-dress", "f-sundress-floral", "f-ruffle-dress", "f-swimsuit", "f-bikini-sport:0", "f-bikini-tropical:0", "m-tank-top", "f-crop-top")


def openness(places, normals, triangles, others=(), rays=32, reach=0.35, start=0.0015):
    """How much of all that lies in front of each corner is open."""
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree

    trees = [BVHTree.FromPolygons(places.tolist(), triangles.tolist())]
    trees += [BVHTree.FromPolygons(p.tolist(), t.tolist()) for p, t in others]
    index = np.arange(rays) + 0.5
    high = np.sqrt(1.0 - index / rays)
    turn = np.pi * (1.0 + 5**0.5) * index
    flat = np.sqrt(1.0 - high * high)
    way = np.stack([flat * np.cos(turn), flat * np.sin(turn), high], 1)
    result = np.ones(len(places))
    for it in range(len(places)):
        n = normals[it]
        side = np.array([1.0, 0.0, 0.0]) if abs(n[0]) < 0.8 else np.array([0.0, 1.0, 0.0])
        u = np.cross(n, side)
        u /= max(np.linalg.norm(u), 1e-9)
        v = np.cross(n, u)
        ways = way @ np.stack([u, v, n])
        at = Vector(places[it] + n * start)
        shut = 0.0
        for one in ways.tolist():
            for tree in trees:
                hit = tree.ray_cast(at, one, reach)
                if hit[0] is not None:
                    # What is far away darkens less.
                    shut += 1.0 - 0.6 * hit[3] / reach
                    break
        result[it] = 1.0 - shut / rays
    return result


def interpolated(basis, triangles, tree, places, values):
    """What the closest place on the skin has of something."""
    found, index = F.closest(tree, places, 0.5)
    corners = triangles[index]
    share = M.weights_in(found, *(basis.at_rest[corners[:, it]] for it in range(3)))
    return [(share[..., None] * it[corners]).sum(1) if it.ndim > 1 else (share * it[corners]).sum(1) for it in values], found, index, share


def pulled(basis, triangles, tree, places, faces, most=0.007):
    """Lays straps onto the shoulders: whatever is above the chest comes down to the skin."""
    armpit = basis.joints[NAMES.index("LeftArm")][1] - 0.055
    for _ in range(2):
        found, index = F.closest(tree, places, 0.3)
        gap = places - found
        far = np.linalg.norm(gap, axis=1)
        wish = np.minimum(far, most * np.tanh(far / most) + 0.12 * far)
        much = smooth(armpit - 0.02, armpit + 0.03, places[:, 1])
        move = gap * ((wish / np.maximum(far, 1e-6) - 1.0) * much)[:, None]
        places = places + F.softened(move, faces, 6, 0.6)
    return places


def tucked(cache, basis, triangles, places, faces, outer):
    """Lays the hem of a woman's top against her skin, as whatever she wears below goes over
    it: from the highest waist down, and less and less above that."""
    from mathutils.bvhtree import BVHTree

    arms = basis.weights[:, bones_of("Arm", "Hand", "Fingers", "Tips")].sum(1)
    waist = 0.0
    for it in T.BELOW:
        if it[0] == "f":
            legs = (np.load(os.path.join(cache, "fitted", f"{it}.npz"))["high"] >= 0.0) & (arms < 0.5)
            waist = max(waist, float(np.quantile(basis.places[legs, 1], 0.97)))
    body = triangles[(arms[triangles] < 0.5).all(1)]
    found, index = F.closest(BVHTree.FromPolygons(basis.places.tolist(), body.tolist()), places, 0.6)
    a, b, c = (basis.places[body[index][:, it]] for it in range(3))
    side = np.cross(b - a, c - a)
    side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-12)
    much = 1.0 - smooth(waist + 0.004, waist + 0.070, places[:, 1])
    lies = found + side * (0.0022 + 0.0014 * outer)[:, None]
    move = np.where((np.linalg.norm(places - found, axis=1) > 0.0036)[:, None], lies - places, 0.0) * much[:, None]
    return places + move


def folds(places, faces, kept, deep=0.012):
    """Faces inside of narrow folds between others that stay, such as where both legs of
    trousers meet, or the two fronts of a shirt. Without them one could look in there."""
    edges = np.linalg.norm(places[faces[:, 1]] - places[faces[:, 0]], axis=1)
    rounds = int(np.ceil(deep / np.median(edges)))
    on = np.zeros(len(places), bool)
    on[faces[kept]] = True
    # What is wide enough opens again as far as it was.
    shut = ~F.grown(~F.grown(on, faces, rounds), faces, rounds)
    return ~kept & shut[faces].all(1), on


def evened(places, normals, open_, wide=0.034, deep=0.025):
    """Lights the crease between the two fronts of a shirt like the cloth around it. Its walls
    face sideways and backwards, which looks like a row of dark teeth as soon as the shirt is
    drawn coarser."""
    from mathutils.kdtree import KDTree

    good = (normals[:, 2] > 0.55) & (open_ > 0.55) & (np.abs(places[:, 0]) < 2.0 * wide) & (places[:, 2] > 0.0)
    tree = KDTree(int(good.sum()))
    for it in np.flatnonzero(good).tolist():
        tree.insert(places[it], it)
    tree.balance()
    normals, open_ = normals.copy(), open_.copy()
    for it in np.flatnonzero((np.abs(places[:, 0]) < wide) & (places[:, 2] > 0.0)).tolist():
        near = [one[1] for one in tree.find_n(places[it], 36)]
        if places[it, 2] < np.median(places[near, 2]) - deep:
            continue
        around = normals[near].mean(0)
        around /= max(np.linalg.norm(around), 1e-9)
        much = float(smooth(0.86, 0.45, float(around @ normals[it])))
        new = normals[it] * (1.0 - much) + around * much
        length = np.linalg.norm(new)
        normals[it] = new / length if length > 0.2 else around
        open_[it] += 0.7 * much * max(float(open_[near].mean()) - open_[it], 0.0)
    return normals, open_


def by_edges(faces):
    """A number for each face that all share which hang together by whole edges."""
    ends = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
    order = np.lexsort((ends[:, 1], ends[:, 0]))
    who, same = np.tile(np.arange(len(faces)), 3)[order], (ends[order][1:] == ends[order][:-1]).all(1)
    a, b, label = who[1:][same], who[:-1][same], np.arange(len(faces))
    while True:
        lower, new = np.minimum(label[a], label[b]), label.copy()
        np.minimum.at(new, a, lower)
        np.minimum.at(new, b, lower)
        new = new[new]
        if (new == label).all():
            return label
        label = new


def lining(places, faces, sides, low, reach=0.02):
    """Which faces above some height face away from the body, but lie behind the cloth that one
    sees, or hang together with such. `sides` says where away from the body is."""
    from mathutils.bvhtree import BVHTree

    corners = places[faces]
    flat, middles = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0]), corners.mean(1)
    away = sides[faces].mean(1)
    away /= np.maximum(np.linalg.norm(away, axis=1, keepdims=True), 1e-9)
    out = np.flatnonzero(np.einsum("ij,ij->i", flat, away) > 0.0)
    piece = by_edges(faces[out])
    tree = BVHTree.FromPolygons(places.tolist(), faces[out].tolist())
    high = np.flatnonzero((middles[out][:, 1] > low) & (piece != np.bincount(piece).argmax()))
    start = middles[out] + 0.0003 * away[out]
    behind = np.array([tree.ray_cast(start[it].tolist(), away[out[it]].tolist(), reach)[0] is not None for it in high])
    size = F.areas(places, faces)[out]
    hidden = np.bincount(piece[high], size[high] * behind, len(out)) > 0.5 * np.bincount(piece[high], size[high], len(out))
    result = np.zeros(len(faces), bool)
    result[out[high]] = hidden[piece[high]]
    return result


def skirt_bones(basis, places, faces):
    """The bones of a skirt: ribs all around that hang from the hips and bend once."""
    at = {name: basis.joints[index] for index, name in enumerate(NAMES)}
    top = at["LeftUpLeg"][1] + 0.035
    low = places[:, 1].min()
    bend = 0.5 * (top + low) if top - low < 0.42 else at["LeftLeg"][1] + 0.04
    bones = []
    for part, height in (("Rib", top), ("Hem", bend)):
        points = W.slices(places, faces, height)
        # Sleeves are none of it.
        points = points[np.abs(points[:, 0]) < 0.30]
        middle = np.array([0.0, 0.5 * (points[:, 2].min() + points[:, 2].max())])
        angles = 2 * np.pi * np.arange(RIBS) / RIBS
        far = W.outline(points, middle, angles) - 0.006
        for index in range(RIBS):
            parent = "Hips" if part == "Rib" else f"Rib{index}"
            bones.append((f"{part}{index}", parent, [float(far[index] * np.sin(angles[index])), float(height), float(middle[1] + far[index] * np.cos(angles[index]))]))
    return bones, dict(ribs=RIBS, top=float(top), bend=float(bend), low=float(low))


def skirt_weights(places, weights, skirt, bones, arms):
    """Below the hips cloth follows the ribs, each place the two that are closest."""
    first = len(NAMES) + 1
    middle = np.mean([it[2][2] for it in bones[: skirt["ribs"]]])
    turn = np.arctan2(places[:, 0], places[:, 2] - middle) / (2 * np.pi) * skirt["ribs"]
    left = np.floor(turn).astype(int)
    share = turn - left
    free = smooth(skirt["top"] + 0.045, skirt["top"] - 0.075, places[:, 1]) * (1.0 - smooth(0.2, 0.6, arms))
    lower = smooth(skirt["bend"] + 0.05, skirt["bend"] - 0.05, places[:, 1])
    weights = weights * (1.0 - free)[:, None]
    rows = np.arange(len(places))
    for rib, much in ((left % skirt["ribs"], 1.0 - share), ((left + 1) % skirt["ribs"], share)):
        weights[rows, first + rib] += free * much * (1.0 - lower)
        weights[rows, first + skirt["ribs"] + rib] += free * much * lower
    return weights


def bound(basis, body, triangles, places, faces, arm=None):
    """Which bones move each place of a garment: those of the skin below it. Beside the body
    the closest skin is often the wrong one, such as the inside of an arm for the side of a
    dress. So arms and the rest are searched apart, and what lies between both goes with the
    cloth around it. Also tells what belongs to a sleeve, unless that is known, and what is
    on the outer side, from 0 to 1."""
    from mathutils.bvhtree import BVHTree

    share = lambda *parts: basis.weights[:, bones_of(*parts)].sum(1)[triangles].mean(1) > 0.5
    of_arm, of_hand = share("Arm", "Hand", "Fingers", "Tips"), share("Hand", "Fingers", "Tips")
    cloth = BVHTree.FromPolygons(places.tolist(), faces.tolist()) if arm is None else None
    found = []
    for some in (triangles[~of_arm], triangles[of_arm & ~of_hand]):
        if len(some) == 0:
            found.append((np.full(len(places), 9.0), np.zeros((len(places), basis.weights.shape[1])), np.zeros_like(places)))
            continue
        at, index = F.closest(BVHTree.FromPolygons(body.tolist(), some.tolist()), places, 2.5)
        a, b, c = (body[some[index][:, it]] for it in range(3))
        side = np.cross(b - a, c - a)
        side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-12)
        far = np.linalg.norm(places - at, axis=1)
        way = (places - at) / np.maximum(far, 1e-9)[:, None]
        away = np.where((far > 0.004)[:, None] & (np.einsum("ij,ij->i", way, side) > 0.0)[:, None], way, side)
        if cloth is not None:
            # Cloth has an inner side. Every other layer in between belongs to something else.
            far = far + 0.06 * np.maximum(layers(cloth, places, -way, far) - 1, 0)
        found.append((far, (M.weights_in(at, a, b, c)[..., None] * basis.weights[some[index]]).sum(1), away))
    if arm is None:
        arm = sleeved(places, faces, *((it[0], it[2]) for it in found))
    normals = M.normals_of(places, faces)
    away = np.where(arm[:, None], found[1][2], found[0][2])
    outer = F.softened((np.einsum("ij,ij->i", away, normals) > 0.0).astype(float), faces, 2, 0.6)
    return np.where(arm[:, None], found[1][1], found[0][1]), arm, outer


def layers(cloth, places, ways, fars):
    """How much cloth lies between each place and something so far away."""
    result = np.zeros(len(places), int)
    for index, (at, way, far) in enumerate(zip(places, ways, (fars - 0.0008).tolist())):
        # Those further away than a sleeve is wide are not in question.
        gone = 0.0008
        while far < 0.25 and gone < far and result[index] < 4:
            hit = cloth.ray_cast((at + way * gone).tolist(), way.tolist(), far - gone)
            if hit[0] is None:
                break
            result[index] += 1
            gone += hit[3] + 0.0004
    return result


def sleeved(places, faces, rest, arms):
    """What belongs to a sleeve, from how far away the body and the arms are, and which way."""
    between = np.einsum("ij,ij->i", rest[1], arms[1]) < -0.2
    lead = F.softened(np.where(between, 0.0, rest[0] - arms[0]), faces, 300, 0.9, between)
    arm = F.softened(lead, faces, 10, 0.6) > 0.0

    def parts(chosen):
        """The connected parts of what is chosen, and how large each place's own one is."""
        whole = faces[chosen[faces].all(1)]
        piece = F.together(whole, len(places))
        size = np.bincount(piece[whole[:, 0]], F.areas(places, whole), len(places))
        return piece, size[piece]

    if arm.any():
        size = parts(arm)[1]
        arm &= size > 0.3 * size[arm].max()
        # Nor may a spot in the middle of a sleeve stay behind.
        piece, size = parts(~arm)
        mixed = faces[arm[faces].any(1) & ~arm[faces].all(1)].reshape(-1)
        beside = np.isin(piece, np.unique(piece[mixed[~arm[mixed]]]))
        arm |= ~arm & beside & (size < 0.02 * size[~arm].max())
    return arm


def without_strips(places, faces, arm, joints, wide=0.028, low=0.17):
    """Narrow strips of cloth that hang between a sleeve and the body go with the sleeve,
    when they are further below the armpit than `low`."""
    if not arm.any() or arm.all():
        return arm
    edges = np.unique(np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1), axis=0)
    long = np.linalg.norm(places[edges[:, 0]] - places[edges[:, 1]], axis=1)

    def far(chosen, most):
        """How far away the closest of the chosen places is along the cloth, up to `most`."""
        away = np.where(chosen, 0.0, 9.0)
        while True:
            before = away.copy()
            np.minimum.at(away, edges[:, 0], before[edges[:, 1]] + long)
            np.minimum.at(away, edges[:, 1], before[edges[:, 0]] + long)
            away[away > most] = 9.0
            if (away == before).all():
                return away

    inner = far(arm, wide) > wide
    strip = ~arm & (far(inner, 1.35 * wide) > 1.35 * wide)
    ball = np.where(places[:, :1] > 0.0, joints[0], joints[1])
    return arm | strip & (ball[:, 1] - places[:, 1] > low)


def parted(places, faces, source, arm, joints, outer, low=0.17):
    """Cuts sleeves off the body wherever Tripo has let both grow together below the armpit,
    and closes what that leaves open on either side. Also tells which faces are new, and
    how much was cut."""
    from mathutils.kdtree import KDTree

    middle = places[faces].mean(1)
    ball = np.where(middle[:, :1] > 0.0, joints[0], joints[1])
    cut = arm[faces].any(1) & ~arm[faces].all(1) & (ball[:, 1] - middle[:, 1] > low)
    area = F.areas(places, faces)[cut].sum()
    if area < 0.0004:
        return places, faces, source, arm, np.zeros(len(faces), bool), 0.0

    def rim(some):
        ways = set(map(tuple, np.concatenate([some[:, [0, 1]], some[:, [1, 2]], some[:, [2, 0]]]).tolist()))
        return {it for it in ways if it[::-1] not in ways}

    whole = faces[~cut]
    follow = {}
    for a, b in rim(whole) - rim(faces):
        follow.setdefault(b, []).append(a)
    loops = []
    while follow:
        path = [next(iter(follow))]
        while path[-1] in follow:
            ahead = follow[path[-1]].pop()
            if not follow[path[-1]]:
                del follow[path[-1]]
            if ahead in path:
                loops.append(path[path.index(ahead):])
                path = path[: path.index(ahead) + 1]
            else:
                path.append(ahead)
    # A rim runs along the sleeve and back along the body. Each closes by itself, and what
    # is left between their ends is the new armpit.
    holes = []
    for loop in loops:
        turns = [it for it in range(len(loop)) if arm[loop[it]] != arm[loop[it - 1]]]
        if not turns:
            holes.append((loop, True))
            continue
        loop = loop[turns[0]:] + loop[: turns[0]]
        starts = [it - turns[0] for it in turns] + [len(loop)]
        runs = [loop[a:b] for a, b in zip(starts, starts[1:])]
        holes += [(run, True) for run in runs]
        holes.append(([it for run in runs for it in ((run[0], run[-1]) if len(run) > 1 else run)], False))
    more, patches, own = [], [], []
    count = len(places)
    for hole, fine in holes:
        if len(hole) < 3:
            continue
        new, tris = patch(places[hole], fine)
        number = np.concatenate([hole, count + np.arange(len(new))]).astype(int)
        more.append(new)
        own.append(np.full(len(new), arm[hole[0]]))
        patches.append(number[tris])
        count += len(new)
    if not patches:
        # Only a few threads hung between them.
        return places, faces, source, arm, np.zeros(len(faces), bool), 0.0
    patches = np.concatenate(patches)
    places = np.concatenate([places, *more])
    arm = np.concatenate([arm, *own])
    # The new cloth looks like what is next to it on the outer side: the inner one is grey.
    tree = KDTree(len(whole))
    for index in np.flatnonzero(outer[whole].mean(1) > 0.5).tolist():
        tree.insert(places[whole[index]].mean(0), index)
    tree.balance()
    of = [tree.find(it)[1] for it in places[patches].mean(1).tolist()]
    source = np.concatenate([source[~cut], source[~cut][of]])
    return places, np.concatenate([whole, patches]), source, arm, np.arange(len(source)) >= len(whole), float(area)


def mirrored(places, faces, source, outer, count):
    """What is on the left side of somebody, on both of them. The faces on the right have the numbers
    of those on the left, plus `count`."""
    kept = places[faces][:, :, 0].mean(1) > 0.0
    middle = np.zeros(len(places), bool)
    middle[np.intersect1d(faces[kept], faces[~kept])] = True
    held, faces = F.used(faces[kept], len(places))
    places, outer, middle = places[held], outer[held], middle[held]
    places[middle, 0] = 0.0
    other = np.where(middle, 0, len(held)) + np.arange(len(held))
    return (
        np.concatenate([places, places * [-1.0, 1.0, 1.0]]), np.concatenate([faces, other[faces][:, [0, 2, 1]]]),
        np.concatenate([source[kept], source[kept] + count]), np.concatenate([outer, outer]),
    )


def patch(rim, fine, wide=0.018):
    """Cloth that closes a hole with such a rim: places inside it, and triangles that count
    the rim's places first."""
    from mathutils import Vector
    from mathutils.geometry import delaunay_2d_cdt

    middle = rim.mean(0)
    after = np.roll(rim, -1, 0)
    up = np.cross(rim - middle, after - middle).sum(0)
    up /= max(np.linalg.norm(up), 1e-12)
    side = np.cross(up, [0.0, 1.0, 0.0] if abs(up[1]) < 0.8 else [1.0, 0.0, 0.0])
    side /= np.linalg.norm(side)
    flat = np.stack([(rim - middle) @ side, (rim - middle) @ np.cross(up, side)], 1)
    points = [Vector(it) for it in flat.tolist()]
    if fine:
        low, high = flat.min(0), flat.max(0)
        step = max(wide, float((high - low).max()) / 40)
        grid = np.stack(np.meshgrid(*(np.arange(a + 0.5 * step, b, step) for a, b in zip(low, high))), -1).reshape(-1, 2)
        near = np.linalg.norm(grid[:, None] - flat[None], axis=2).min(1) if len(grid) else np.zeros(0)
        points += [Vector(it) for it in grid[near > 0.45 * step].tolist()]
    edges = [(it, (it + 1) % len(rim)) for it in range(len(rim))]
    at, _, tris, old, _, _ = delaunay_2d_cdt(points, edges, [], 1, 1e-7)
    tris = np.array([it for it in tris if len(it) == 3], int).reshape(-1, 3)
    # Back to the numbers of the rim, and only those of the others that are needed.
    number = np.full(len(at), -1)
    for index, it in enumerate(old):
        known = [one for one in it if one < len(rim)]
        if known:
            number[index] = known[0]
    inner = [it for it in np.unique(tris) if number[it] < 0]
    number[inner] = len(rim) + np.arange(len(inner))
    tris = number[tris]
    tris = tris[(tris[:, 0] != tris[:, 1]) & (tris[:, 1] != tris[:, 2]) & (tris[:, 2] != tris[:, 0])]
    spread = np.array([[at[it][0], at[it][1]] for it in inner]).reshape(-1, 2)
    whole = np.concatenate([rim, middle + spread @ np.stack([side, np.cross(up, side)])])
    if len(inner) and len(tris):
        loose = np.concatenate([np.zeros(len(rim)), np.ones(len(inner))])
        whole = F.softened(whole, tris, 160, 0.8, loose)
    return whole[len(rim):], tris


def armpits(basis, body):
    """Where both arms hang on the body, on the left and on the right."""
    result = []
    for side in ("Left", "Right"):
        both = np.minimum(basis.weights[:, NAMES.index(side + "Arm")], basis.weights[:, NAMES.index(side + "Shoulder")])
        result.append((body * both[:, None]).sum(0) / both.sum())
    return result


def dyed(light, known, wanted=None, reach=0.16, shaded=False):
    """The colour of the fabric, the picture without any noise in it, and how much of the
    fabric each pixel shows: 0 for what is printed on it, and otherwise how bright it is."""
    grey = lambda it: it @ np.array([0.30, 0.55, 0.15], np.float32)
    pixels = light[known]
    # Colours are compared as eyes do, and shadows on a fabric are still that fabric.
    look = lambda it: np.stack([0.55 * np.cbrt(grey(it)), np.cbrt(it[..., 0]) - np.cbrt(it[..., 1]), np.cbrt(it[..., 2]) - np.cbrt(it[..., 1])], -1)
    seen = look(pixels)
    chance = np.random.default_rng(1).choice(len(seen), min(len(seen), 24000), replace=False)
    sample = seen[chance]
    if wanted is None:
        # The colour that most others are close to.
        tests = sample[:: max(len(sample) // 500, 1)]
        near = (np.linalg.norm(sample[None] - tests[:, None], axis=2) < 0.055).sum(1)
        middle = tests[near.argmax()]
        for _ in range(6):
            own = np.linalg.norm(sample - middle, axis=1) < 0.075
            middle = sample[own].mean(0)
    else:
        middle = look(F.linear(np.array([wanted], np.float32)))[0]
    away = np.linalg.norm(seen - middle, axis=1)
    much = 1.0 - smooth(0.45 * reach, reach, away)
    base = np.median(pixels[away < 0.45 * reach], 0)
    if shaded:
        much = np.maximum(much, 1.0 - smooth(1.3, 2.2, grey(pixels) / max(grey(base), 1e-4)))
    whole = np.zeros(light.shape[:2], np.float32)
    whole[known] = much
    shade = np.ones(light.shape[:2], np.float32)
    shade[known] = grey(pixels) / max(grey(base), 1e-4)
    shade = np.clip(calmed(shade, whole)[known], 0.0, 1.9)
    result = np.zeros(light.shape[:2], np.float32)
    result[known] = much * shade
    # The fabric itself has one hue only: noise in it would show in another colour.
    plain = shade[:, None] * base
    light = light.copy()
    light[known] = pixels + (0.94 * much)[:, None] * (plain - pixels)
    return base, light, result, float((much > 0.5).mean())


def around(it, reach, times=1):
    """The mean of all pixels up to `reach` away, and that of those means, so many times."""
    it = it.astype(np.float32)
    for axis in (0, 1) * times:
        total = np.cumsum(np.pad(it, [(reach + 1, reach) if at == axis else (0, 0) for at in range(it.ndim)]), axis, np.float64)
        ahead, behind = ([slice(None)] * it.ndim for _ in range(2))
        ahead[axis], behind[axis] = slice(2 * reach + 1, None), slice(None, -2 * reach - 1)
        it = ((total[tuple(ahead)] - total[tuple(behind)]) / (2 * reach + 1)).astype(np.float32)
    return it


def grown(it, far):
    """What is marked, and everything up to so many pixels away from it."""
    for _ in range(far):
        it = it | np.roll(it, 1, 0) | np.roll(it, -1, 0) | np.roll(it, 1, 1) | np.roll(it, -1, 1)
    return it


def mixed(light, known, much, base):
    """The picture, and how much fabric it shows, with seams between the fabric and cloth of
    another colour that are a mixture of both. Tripo lets one shine onto the other there,
    and a red shirt that is white now had thin red lines all around it."""
    grey = np.array([0.30, 0.55, 0.15], np.float32)
    fabric = known & (much > 0.9)
    light, much, left = light.copy(), much.copy(), known & ~fabric
    for far in (9, 4):
        near = grown(fabric, far)
        other = known & (much < 0.05) & ~near
        count, own = around(other, far, 3), around(fabric, far, 3)
        colour = around(light * other[..., None], far, 3) / np.maximum(count, 1e-6)[..., None]
        tone = around((light @ grey) * fabric, far, 3) / np.maximum(own, 1e-6) / (base @ grey)
        way = tone[..., None] * base - colour
        long = np.maximum((way**2).sum(-1), 1e-9)
        share = np.clip(((light - colour) * way).sum(-1) / long, 0.0, 1.0)
        both = colour + share[..., None] * way
        fits = left & near & (count > 0.02) & (own > 0.02) & (((light - both) ** 2).sum(-1) < 0.04 * long)
        light[fits], much[fits] = both[fits], (share * tone)[fits]
        left &= ~fits
    return light, much


def raised(places, arms, joints, turn=1.9):
    """Where cloth goes when both arms are raised to the side. `arms` says how far it follows them."""
    result = places.copy()
    for side, joint in zip((1.0, -1.0), joints):
        (x, y, z), much = np.moveaxis(places - joint, -1, 0), arms * (side * places[..., 0] > 0.0)
        c, s = np.cos(turn), side * np.sin(turn)
        result += much[..., None] * np.stack([x * c - y * s - x, x * s + y * c - y, 0.0 * z], -1)
    return result


def plainer(light, much, face, rest, arms, joints, base, panels=False):
    """The picture, and how much fabric it shows, with plain cloth in the armpits. An arm that
    hangs hides them, so Tripo left them grey or smeared something there, and once the arm
    goes up all of it is stretched to many times its size. Of `panels` in two colours each
    keeps its own."""
    known, at, middle = face >= 0, np.maximum(face, 0), rest.mean(1)
    size = lambda it: np.linalg.norm(np.cross(it[:, 1] - it[:, 0], it[:, 2] - it[:, 0]), axis=1)
    near = np.min([np.linalg.norm(middle - it, axis=1) for it in joints], 0)
    wide = (size(raised(rest, arms, joints)) > 1.6 * size(rest)) & (near < 0.27) & (middle[:, 1] < joints[0][1] + 0.02)
    on = known * np.clip(1.6 * around(grown(known & wide[at], 7), 3, 3) - 0.3, 0.0, 1.0)
    light, much, sleeve = light.copy(), much.copy(), arms.mean(1) > 0.5
    for which in (False, True):
        mine = known & (sleeve == which)[at]
        beside = mine & (on < 0.02) & (near < 0.30)[at]
        fabric = beside & (much > 0.5)
        if beside.sum() < 200:
            continue
        # The colour of most cloth beside it, which may be another one than that of the fabric.
        if fabric.sum() > 0.35 * beside.sum():
            tone = float(np.median(much[fabric]))
            colour = tone * base
        else:
            tone, colour = 0.0, np.median(light[beside & ~fabric], 0)
        if panels:
            # Whatever most of what is around it is, and clearly so.
            other = beside & (much < 0.05)
            plain = np.median(light[other], 0) if other.sum() > 200 else tone * base
            like = known & (much < 0.05) & (np.abs(np.cbrt(np.maximum(light, 0.0)) - np.cbrt(plain)).max(-1) < 0.09)
            near_it, near_other = (around(it, 6, 2) for it in (known & (much > 0.85), like))
            own = near_it > near_other
            tone = np.where(own, float(np.median(much[fabric])) if fabric.any() else 1.0, 0.0)
            colour = np.where(own[..., None], tone[..., None] * base, plain)
        share = np.where(mine, on, 0.0).astype(np.float32)
        light += share[..., None] * (colour - light)
        much += share * (tone - much)
    return light, much


def wiped(light, face, triangles, reach=28):
    """The picture without small spots low on the back whose colour is not that of the back."""
    facing = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])
    facing /= np.maximum(np.linalg.norm(facing, axis=1, keepdims=True), 1e-12)
    known, centre = face >= 0, triangles.mean(1)
    low, high = centre[:, 1].min(), centre[:, 1].max()
    back = known & ((facing[:, 2] < -0.35) & (np.abs(centre[:, 0]) < 0.21) & (centre[:, 1] < low + 0.70 * (high - low)))[face]
    plain = np.median(light[back], 0)
    same = known & (np.abs(np.cbrt(np.maximum(light, 0.0)) - np.cbrt(plain)).max(-1) < 0.06)
    count, light = np.maximum(around(known, reach), 1e-6), light.copy()
    # From their edges inwards, and never into what is not surrounded.
    for _ in range(8):
        spot = back & ~same & (around(same, reach) > 0.55 * count)
        light[spot] = plain
        same |= spot
    return light


def calmed(shade, much):
    """The same without most of the creases that Tripo paints on fabric: they are as wide
    as a finger, lie anywhere, and make it look like marble. The weave and large folds stay.
    `much` says where fabric is, from 0 to 1."""
    def blurred(it, wide):
        reach = int(3 * wide) + 1
        kernel = np.exp(-0.5 * (np.arange(-reach, reach + 1) / wide) ** 2).astype(np.float32)
        kernel /= kernel.sum()
        for axis in (0, 1):
            padded = np.moveaxis(np.pad(it, [(reach, reach) if a == axis else (0, 0) for a in (0, 1)]), axis, 0)
            total = np.zeros((padded.shape[0] - 2 * reach, padded.shape[1]), np.float32)
            for index, share in enumerate(kernel):
                total += share * padded[index : index + len(total)]
            it = np.moveaxis(total, 0, axis)
        return it

    tone = np.log(shade + 0.06)
    sure = much * much + 1e-5
    near, wide = (blurred(tone * sure, it) / blurred(sure, it) for it in (2.0, 26.0))
    middle = np.log(1.06)
    result = middle + 0.80 * (wide - middle) + 0.34 * (near - wide) + 0.62 * (tone - near)
    return np.maximum(np.exp(result) - 0.06, 0.0)


def kind_of(name):
    """Whether it is worn above the waist, below it, or all over."""
    if ":" in name:
        return "below" if name.endswith(":1") else "top"
    return "below" if name in T.BELOW else "top" if name in T.TOPS else "whole"


def painted(name, size, out, model, source, uv, rest, tris, arms, basis):
    """Writes the picture of a garment. Returns the colour of its fabric, and how much of it that is."""
    light, face, _ = F.seen(uv, model.uv, source, F.Picture(model.picture), size, 2)
    known = face >= 0
    if name in SCRIBBLED:
        light = wiped(light, face, rest[tris])
    base, light, much, part = dyed(light, known, *FABRIC.get(name, ()), shaded=name in SHADED)
    if name in PANELS:
        light, much = mixed(light, known, much, base)
    if name in ARMPITS:
        joints = basis.joints[[NAMES.index("LeftArm"), NAMES.index("RightArm")]]
        light, much = plainer(light, much, face, rest[tris], arms[tris], joints, base, name in PANELS)
    # Both at half the size again, as light.
    half = lambda it: 0.25 * (it[::2, ::2] + it[1::2, ::2] + it[::2, 1::2] + it[1::2, 1::2])
    cover = half(known.astype(np.float32))
    both = half(np.concatenate([light, much[..., None]], 2) * known[..., None]) / np.maximum(cover, 1e-6)[..., None]
    both = F.filled(both, np.minimum(cover * 1.001, 1.0) >= 0.25)
    pixels = np.concatenate([F.shown(both[..., :3]), 255.0 * np.clip(both[..., 3:] / 2.0, 0.0, 1.0)], 2)
    F.save(os.path.join(out, f"{name.replace(':', '-')}.png"), pixels)
    return base, part


def wrong_sides(places, faces, chosen, kept, body, rays=24, reach=0.35):
    """Which of the chosen faces are seen from behind, and which only from in front. `body` is what is below
    the cloth."""
    from mathutils import Vector
    from mathutils.bvhtree import BVHTree

    trees = [BVHTree.FromPolygons(p.tolist(), t.tolist()) for p, t in ((places, faces[kept]), body)]
    middle, flat = places[faces].mean(1), np.cross(places[faces[:, 1]] - places[faces[:, 0]], places[faces[:, 2]] - places[faces[:, 0]])
    flat /= np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-12)
    index = np.arange(rays) + 0.5
    turn, high = np.pi * (1.0 + 5**0.5) * index, 1.0 - 2.0 * index / rays
    ways = np.stack([np.sqrt(1.0 - high * high) * np.cos(turn), np.sqrt(1.0 - high * high) * np.sin(turn), high], 1)

    def open_from(at, side):
        ahead = ways * np.where(ways @ side < 0.0, -1.0, 1.0)[:, None]
        begin = Vector(middle[at] + 0.0005 * side)
        return np.mean([all(tree.ray_cast(begin, one, reach)[0] is None for tree in trees) for one in ahead.tolist()])

    here = np.flatnonzero(chosen & kept)
    behind = np.array([open_from(at, -flat[at]) for at in here])
    ahead = np.array([open_from(at, flat[at]) for at in here])
    seen = np.isin(faces, faces[here[behind > 0.10]]).any(1) & chosen & kept
    seen[here[ahead > 0.30]] = False
    return np.flatnonzero(seen), here[(ahead > 0.40) & (behind < 0.05)]


def plainest(model, source):
    """Which of some faces looks most like all of them do, in every corner of it, and which ones are only
    darker than that, as what lies in a fold is in Tripo's pictures."""
    corners = model.uv[source]
    spots = np.concatenate([corners, corners.mean(1, keepdims=True)], 1).reshape(-1, 2)
    light = F.Picture(model.picture).at(spots.astype(np.float32), np.ones(len(spots))).reshape(-1, 4, 3)
    usual = np.median(light[:, 3], 0)
    return np.abs(light - usual).max((1, 2)).argmin(), light.max((1, 2)) < 0.85 * usual.max()


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    large = "--large" in words
    cache, out, *names = (it for it in words if it != "--large")
    os.makedirs(out, exist_ok=True)
    from mathutils.bvhtree import BVHTree

    for name in names:
        sex = "male" if name[0] == "m" else "female"
        basis = Basis(cache, sex)
        skin = T.Skin(basis, T.covers(name), T.hangs(name))
        basis = skin.basis
        basis.at_rest = basis.places
        held = np.load(os.path.join(cache, "fitted", f"{name}.npz"))
        model = T.models.known("outfits", name.split(":")[0], os.path.join(cache, "outfits"))
        faces, source, on_outside = held["faces"], held["source"], held["outer"]
        places = held["places"] * TALL + [0.0, skin.floor * TALL, 0.0]
        if name in MIRRORED:
            places, faces, source, on_outside = mirrored(places, faces, source, on_outside, len(model.faces))
        body = skin.places * TALL + [0.0, skin.floor * TALL, 0.0]
        # Which bones move it, and how thick heavier people are there.
        weights, arm, outer = bound(basis, body, skin.triangles, places, faces)
        arm = without_strips(places, faces, arm, armpits(basis, body))
        places, faces, drawn, arm, new, cut = parted(places, faces, source, arm, armpits(basis, body), on_outside)
        if cut:
            weights, _, outer = bound(basis, body, skin.triangles, places, faces, arm)
        # Rather too much of the outer side than a hole in it.
        outer[: len(on_outside)] = np.maximum(outer[: len(on_outside)], on_outside)
        weights = F.softened(weights, faces, 8, 0.6)
        tree = BVHTree.FromPolygons(body.tolist(), skin.triangles.tolist())
        found, index = F.closest(tree, places, 0.6)
        corners = skin.triangles[index]
        share = M.weights_in(found, *(body[corners[:, it]] for it in range(3)))
        arms = weights[:, bones_of("Arm", "Hand", "Fingers", "Tips")].sum(1)
        heavier = F.softened((share[..., None] * basis.heavier[corners]).sum(1), faces, 30 if T.hangs(name) else 10, 0.6)
        legs = [index for index, it in enumerate(NAMES) if it.endswith("UpLeg") or it.endswith("Leg")]
        if T.hangs(name):
            # A skirt hangs from the hips. Its legs are none of its business.
            weights[:, 0] += weights[:, legs].sum(1)
            weights[:, legs] = 0.0
        elif name in T.TOPS or name == "f-kaftan":
            moved = (0.55 if name == "f-kaftan" else 0.12) * weights[:, legs]
            weights[:, legs] -= moved
            weights[:, 0] += moved.sum(1)
        weights = np.maximum(weights, 0.0)
        weights /= weights.sum(1, keepdims=True)
        rest = basis.rested(places, weights)
        # At rest it must be out of the body, too.
        still = T.Skin.__new__(T.Skin)
        still.places, still.triangles = basis.places, skin.triangles
        still.tree = BVHTree.FromPolygons(basis.places.tolist(), skin.triangles.tolist())
        still.flat = np.cross(*(basis.places[skin.triangles[:, it]] - basis.places[skin.triangles[:, 0]] for it in (1, 2)))
        still.flat /= np.maximum(np.linalg.norm(still.flat, axis=1, keepdims=True), 1e-12)
        if name in STRAPS:
            rest = pulled(basis, skin.triangles, still.tree, rest, faces)
        thin = T.KINDS[T.KIND[name]].get("thin", False)
        rest, _, left = T.fit(still, rest, faces, 0.002 if thin else 0.0045, 0.0015, rounds=3, even=8)
        if name in LOOSE:
            # Cloth that hangs freely keeps away from the legs, and more so from heavy ones.
            found, index = F.closest(still.tree, rest, 0.6)
            away = still.flat[index] * [1.0, 0.0, 1.0] * (smooth(1.02, 0.86, rest[:, 1]) * (arms < 0.5))[:, None]
            away = F.softened(away, faces, 12, 0.6)
            rest, heavier = rest + 0.010 * away, heavier + 0.016 * away
        if (sex == "male" or name in OUTSIDE) and name in T.TOPS:
            # It hangs over the trousers with some room for the legs to move.
            hem = np.quantile(rest[arms < 0.3, 1], 0.02)
            found, index = F.closest(still.tree, rest, 0.6)
            away = still.flat[index] * [1.0, 0.0, 1.0] * (smooth(hem + 0.15, hem + 0.01, rest[:, 1]) * (arms < 0.3))[:, None]
            rest = rest + 0.008 * F.softened(away, faces, 12, 0.6)
        if sex == "female" and name in T.TOPS and name not in OUTSIDE:
            rest = tucked(cache, basis, skin.triangles, rest, faces, outer)
        found, index = F.closest(still.tree, rest, 0.6)
        side = still.flat[index]
        off = np.linalg.norm(rest - found, axis=1) * np.where(np.einsum("ij,ij->i", rest - found, side) < 0.0, -1.0, 1.0)
        normals = M.normals_of(rest, faces)
        # What nobody can see goes: the inner side of the cloth, but for its edges.
        open_ = openness(rest, normals, faces, [(basis.places, basis.kept)], rays=24)
        open_ = F.softened(open_, faces, 2)
        kept = (outer[faces].mean(1) > 0.5) | (open_[faces].mean(1) > 0.45) | new
        if name in COLLARS:
            kept |= ((rest[:, 1] > basis.neck[1] - 0.050) & (arms < 0.3))[faces].all(1)
        if name in LINED:
            sides = np.where((off > 0.004)[:, None], rest - found, side)
            crumpled = lining(rest, faces, sides, basis.neck[1] - 0.045)
            print(f"{crumpled.sum()} faces of its lining taken out")
            kept &= ~crumpled
        # Folds would tie what lies on both sides of them together, so that it couldn't be
        # laid out flat any more. They get pieces of their own in the picture.
        apart = new.copy()
        if name in BUTTONED:
            fold = folds(rest, faces, kept)[0]
            kept, apart = kept | fold, apart | fold
            normals, open_ = evened(rest, normals, open_)
        if name in T.BELOW:
            fold, on = folds(rest, faces, kept)
            kept, apart = kept | fold, apart | fold
            # From far away a fold is lit like the cloth around it.
            inside = np.zeros(len(rest), bool)
            inside[faces[fold]] = True
            inside &= ~on
            around = F.softened(np.concatenate([normals * on[:, None], (open_ * on)[:, None]], 1), faces, 40, 0.9, inside)
            normals[inside] = around[inside, :3] / np.maximum(np.linalg.norm(around[inside, :3], axis=1, keepdims=True), 1e-9)
            open_[inside] = 0.5 * (open_[inside] + around[inside, 3])
        # A small spot in the middle of what is seen would be a hole.
        lost = F.together(faces[~kept], len(rest))[faces[:, 0]]
        size = np.bincount(lost[~kept], F.areas(rest, faces)[~kept], len(rest))
        spots = ~kept & (size[lost] < 0.0015)
        print(f"{name}: {spots.sum()} faces in {len(np.unique(lost[spots]))} spots stay, {1e4 * F.areas(rest, faces)[spots].sum():.0f} cm²", flush=True)
        if name not in LINED:
            kept |= spots
        kept &= F.areas(rest, faces) > 1e-10
        # Neither do crumbs matter.
        piece = F.together(faces[kept], len(rest))[faces[:, 0]]
        size = np.bincount(piece[kept], F.areas(rest, faces)[kept], len(rest))
        kept &= size[piece] > 0.00012
        if name in TANGLED:
            # Over the wrong side that is seen lies plain cloth, which faces the same way as the outside there.
            collar = ((rest[:, 1] > basis.neck[1] - 0.080) & (arms < 0.3))[faces].all(1)
            wrong, good = wrong_sides(rest, faces, collar, kept, (basis.places, basis.kept))
            print(f"{name}: {len(wrong)} faces of its collar covered, {1e4 * F.areas(rest, faces)[wrong].sum():.0f} cm²", flush=True)
            spots, own = np.unique(faces[wrong], return_inverse=True)
            middle = rest[faces[good]].mean(1)
            like = faces[good[[np.linalg.norm(middle - it, axis=1).argmin() for it in rest[spots]]], 0]
            faces = np.concatenate([faces, len(rest) + own.reshape(-1, 3)[:, [0, 2, 1]]])
            rest, normals = np.concatenate([rest, rest[spots] + 0.0006 * normals[like]]), np.concatenate([normals, normals[like]])
            weights, heavier, arms, off = (np.concatenate([it, it[spots]]) for it in (weights, heavier, arms, off))
            open_, outer = (np.concatenate([it, np.full(len(spots), much)]) for it, much in ((open_, 0.9), (outer, 1.0)))
            kept, apart = (np.concatenate([it, np.ones(len(wrong), bool)]) for it in (kept, apart))
            plain, dark = plainest(model, np.concatenate([model.faces, model.faces[:, [0, 2, 1]]])[drawn[good]])
            drawn = np.concatenate([drawn, np.full(len(wrong), drawn[good[plain]])])
            drawn[good[dark]] = drawn[good[plain]]
            # What else is seen through a hole lies as much in the light as the outside around it.
            beside = np.array([np.linalg.norm(rest[faces[wrong]].mean(1) - it, axis=1).min() < 0.02 for it in middle])
            lit = np.unique(faces[good[dark | beside]])
            open_[lit] = np.maximum(open_[lit], 0.9)
        inner, tris = F.used(faces[kept], len(rest))
        rest, normals, open_, weights, heavier, arms, off = (it[inner] for it in (rest, normals, open_, weights, heavier, arms, off))
        extra, skirt = [("Swing", "Head", [0.0, 0.0, 0.0])], None
        weights = np.concatenate([weights, np.zeros((len(weights), 1 + 2 * RIBS))], 1)
        if T.hangs(name):
            ribs, skirt = skirt_bones(basis, rest, tris[(arms[tris] < 0.5).all(1)])
            weights = skirt_weights(rest, weights, skirt, ribs, arms)
            extra += ribs
        # A new picture.
        woven = name in WOVEN and not large
        size = (2048, 2048) if large else (2048, 1024) if woven else (1024, 1024) if name in FINE else (1024, 512)
        source = np.concatenate([model.faces, model.faces[:, [0, 2, 1]]])[drawn[kept]]
        larger = np.where(outer[faces[kept]].mean(1) > 0.5, 1.0, 0.3)
        uv, pieces = F.flattened(rest, tris, size, larger=larger, set_apart=apart[kept] if apart[kept].any() else None, even=True)
        base, part = np.zeros(3), 0.0
        if woven:
            side = M.normals_of(model.places.astype(float), model.faces)
            np.savez(
                os.path.join(cache, "cast", f"{name}-laid.npz"), uv=uv, places=model.places[source], normals=side[source].astype(np.float32),
                rest=rest[tris].astype(np.float32), mirrored=drawn[kept] >= len(model.faces),
            )
        else:
            base, part = painted(name, size, out, model, source, uv, rest, tris, arms, basis)
        # Corners with one place in the picture each.
        key = np.concatenate([tris.reshape(-1, 1), np.round(uv.reshape(-1, 2) * 16384)], 1).astype(np.int64)
        _, first, corner = np.unique(key, axis=0, return_index=True, return_inverse=True)
        who = tris.reshape(-1)[first]
        order, much = F.four(weights[who])
        header = dict(
            name=name.replace(":", "-"), kind=kind_of(name), sex=sex, cut=T.KIND[name],
            size=size, shines=SHINES.get(name, 0.0), fabric=[float(it) for it in base], dyed=part, skirt=skirt,
            bones=[dict(name=it[0], parent=it[1], at=[float(x) for x in it[2]]) for it in extra],
        )
        # What only the people of the story wear gets its folds and its picture first.
        path = os.path.join(cache, "cast", f"{name}-cut.part") if woven else os.path.join(out, f"{name.replace(':', '-')}.part")
        F.write(
            path, header,
            dict(
                places=rest[who].astype(np.float32), normals=normals[who].astype(np.float32), uv=uv.reshape(-1, 2)[first].astype(np.float32),
                bones=order, weights=much, openness=open_[who].astype(np.float32), heavier=heavier[who].astype(np.float32),
                corners=corner.reshape(-1).astype(np.uint32), off=off[who].astype(np.float32), high=(held["high"] * TALL).astype(np.float32),
            ),
        )
        shown_area = F.areas(uv.reshape(-1, 2), np.arange(len(tris) * 3).reshape(-1, 3)).sum()
        print(f"{name}: {len(tris)} triangles, {len(who)} corners, {pieces.max() + 1} pieces fill {shown_area:.2f}, fabric {F.shown(base).round().astype(int).tolist()} on {part:.2f}, {left} inside at rest, {1e4 * cut:.0f} cm² cut from the sleeves", flush=True)


if __name__ == "__main__":
    main()
