"""Makes the head of everybody ready for the game: cut off in the middle of the neck, with
all the hair that falls from it, at rest, hung on the bones, and with a new picture whose
lower part shows the skin of the rest of the body in the layout that all bodies share.
Underwear and hair are painted over with skin there.

    Blender -b --factory-startup -P scripts/character/npcs/heads.py -- CACHE OUT european-m-short ...

writes `OUT/head-NAME.part` and `OUT/head-NAME.png`.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import match as M
import models
import surface as F
from basis import HEAD, OVER, SIDE, Basis, bones_of, unposed
from clothes import openness
from match import COUNT, NAMES, TALL, smooth

SKIN, HAIR, CLOTH = 0, 1, 2
# Who did not look straight ahead: by how many degrees they have to turn to their left.
TURNED = {"southeastasian-m-long": 15.0}
# The main character's face: from eye to eye, from there down to the mouth and to the chin, and
# across the cheekbones. Tripo makes heads larger than his, and some much larger. So that all
# get about as large as his, faces have to be this much of it: there is more skull behind them.
FACE = np.array([0.0704, 0.0735, 0.130, 0.1495])
LARGE = {"male": 0.925, "female": 0.91}
# Hair that stands off the skull further than this gets closer to it, by this much of the rest.
PUFFY, CLOSER = 0.030, 0.40
# What faces each of these ways makes up a piece of a head's picture.
WAYS = ((0, 0, 1), (0, 0, -1), (1, 0, 0), (-1, 0, 0), (0, 1, 0.2))


def grey(light):
    return light @ np.array([0.30, 0.55, 0.15], np.float32)


def look(light):
    """Colours as eyes compare them: how bright, how red and how blue."""
    root = np.cbrt(np.maximum(light, 0.0))
    return np.stack([0.40 * np.cbrt(grey(light)), root[..., 0] - root[..., 1], root[..., 2] - root[..., 1]], -1)


class Person:
    """One of the models from Tripo, with where the shared body lies on it."""

    def __init__(self, name, cache, basis, under=None):
        self.name, self.basis, self.under = name, basis, under
        self.model = models.known("people", name, os.path.join(cache, "people"))
        self.target = M.Target(self.model, TALL)
        held = np.load(os.path.join(cache, "match", f"{name}.npz"))
        self.now, self.sure = held["now"], held["sure"]
        self.at, self.turn, self.size, self.own_joints = held["at"], held["turn"], float(held["size"]), held["rest"]
        self.picture = F.Picture(self.model.picture, 5)
        # One place for each corner that lies at the same spot.
        own, self.first = F.welded(self.model.places)
        self.faces = own[self.model.faces]
        self.whole = (self.faces[:, 0] != self.faces[:, 1]) & (self.faces[:, 1] != self.faces[:, 2]) & (self.faces[:, 2] != self.faces[:, 0])
        self.places = self.target.places[self.first]
        self.count = len(self.places)
        self.bind()
        self.sort()

    def bind(self):
        """Where each place lies on the shared body, and how far off it."""
        from mathutils.bvhtree import BVHTree

        triangles = self.basis.triangles
        self.body = BVHTree.FromPolygons(self.now.tolist(), triangles.tolist())
        found, index = F.closest(self.body, self.places, 0.6)
        self.corners = triangles[index]
        self.share = M.weights_in(found, *(self.now[self.corners[:, it]] for it in range(3)))
        normals = M.normals_of(self.now, triangles)
        side = self.of(normals)
        gap = self.places - found
        self.out = np.linalg.norm(gap, axis=1) * np.sign(np.einsum("ij,ij->i", gap, side))

    def of(self, values):
        """What the shared body has of something, at the closest place."""
        share = self.share if values.ndim == 1 else self.share[..., None]
        return (share * values[self.corners]).sum(1)

    def sort(self):
        """Tells skin, hair and underwear apart."""
        # Its colour as the mean over all corners there.
        light = self.picture.at(self.model.uv, np.full(len(self.model.uv), 4.0))
        own, _ = F.welded(self.model.places)
        colour = np.stack([np.bincount(own, light[:, it], self.count) for it in range(3)], 1) / np.bincount(own, minlength=self.count)[:, None]
        self.colour = colour
        seen = look(colour)
        weights = self.basis.weights
        part = lambda *names: self.of(weights[:, bones_of(*names)].sum(1))
        head, limbs = part("Head"), part("ForeArm", "Hand", "LeftLeg", "RightLeg", "Foot")
        joint = self.of(self.basis.places)
        crown = self.basis.places[:, 1].max()
        near = np.abs(self.out) < 0.006
        self.skin = np.median(seen[(limbs > 0.9) & near], 0)
        face = (head > 0.9) & near & (joint[:, 2] > self.basis.neck[2] + 0.055) & (joint[:, 1] < crown - 0.10)
        self.face_skin = np.median(seen[face], 0)
        self.hair = np.median(seen[(head > 0.9) & (joint[:, 1] > crown - 0.055)], 0)
        self.cloth = np.median(seen[(part("Hips") > 0.5) & near], 0)
        away = lambda middle: np.linalg.norm(seen - middle, axis=1)
        to_skin, to_hair, to_cloth = np.minimum(away(self.skin), away(self.face_skin)), away(self.hair), away(self.cloth)
        above = self.of(self.basis.above) * (self.of(self.basis.own_neck.astype(float)) > 0.5) - 9.0 * (self.of(self.basis.own_neck.astype(float)) <= 0.5)
        on_head = above > -0.01
        kind = np.full(self.count, SKIN)
        # What stands far off the head is hair, too, also if it is as fair as the skin: but for
        # nose, mouth and chin. And all of them have hair on the back of the head.
        neck, base = self.basis.neck, self.basis.joints[NAMES.index("Head")]
        front = (np.abs(joint[:, 0]) < 0.05) & (joint[:, 2] > neck[2] + 0.085) & (joint[:, 1] < crown - 0.105)
        back = (joint[:, 2] < base[2] - 0.020) & (joint[:, 1] > base[1] + 0.035)
        hairy = np.where(on_head, (to_hair < 0.80 * to_skin) | (self.out > 0.020) & ~front | back, (self.out > 0.010) & (part("Arm", "Hand", "Fingers", "Tips") < 0.8))
        # Below the chin, hair lies on the skin, too, and is told from it by its colour.
        falls = ~on_head & (to_hair < 0.55 * to_skin) & (self.out > 0.0015) & (joint[:, 1] > 0.66 * crown) & (part("Arm", "Hand", "Fingers", "Tips") < 0.6)
        # Single strands beside the face often have its colour. They are thin, which ears and
        # the sides of the nose are, too, but further off the head than those.
        self.thin = self.thickness() < 0.013 + 0.5 * np.clip(self.out - 0.004, 0.0, 0.012)
        ear = (np.abs(joint[:, 0]) > 0.060) & (np.abs(joint[:, 1] - base[1] - 0.043) < 0.045) & (joint[:, 2] < base[2] + 0.050)
        strand = on_head & self.thin & (self.out > np.where(ear, 0.012, np.where(front, 0.009, 0.0035)))
        kind[hairy | falls | strand] = HAIR
        kind[(kind == SKIN) & ~on_head & (to_cloth < 0.7 * to_skin) & (limbs < 0.5)] = CLOTH
        if self.under is not None:
            # Where most of them wear something, dark things close to the skin are no hair.
            kind[~on_head & (self.of(self.under) > 0.15) & (self.out < 0.012) & (to_skin > np.minimum(to_cloth, to_hair))] = CLOTH
        faces = self.faces[self.whole]
        for _ in range(3):
            much = F.softened((kind == HAIR).astype(float), faces, 2, 0.6)
            kind = np.where(kind == CLOTH, CLOTH, np.where(much > 0.5, HAIR, SKIN))
        mine = faces[(kind[faces] == HAIR).all(1)]
        piece = F.together(mine, self.count)
        size = np.bincount(piece[mine[:, 0]], minlength=self.count)
        # Whatever is hair hangs together with what grows on the head.
        grows = np.bincount(piece[on_head & (kind == HAIR)], minlength=self.count) > 20
        self.kind = np.where((kind == HAIR) & ((size[piece] < 60) | ~grows[piece]), SKIN, kind)
        self.above = above

    def thickness(self):
        """How far it is from each place through the inside to the other side."""
        from mathutils.bvhtree import BVHTree

        faces = self.faces[self.whole]
        tree = BVHTree.FromPolygons(self.places.tolist(), faces.tolist())
        inwards = -M.normals_of(self.places, faces)
        hits = (tree.ray_cast(at, way, 0.05) for at, way in zip((self.places + 0.0008 * inwards).tolist(), inwards.tolist()))
        return np.array([0.05 if it[3] is None else it[3] for it in hits])

    def rested(self, weights, places=None):
        places = self.places if places is None else places
        return unposed(places, weights, self.at, self.turn, self.size, self.own_joints, self.basis.joints)


def underwear(cache, sex, basis):
    """Where the shared body is covered on the models from Tripo: on how many of them, as a
    share, a little wider than it is."""
    path = os.path.join(cache, f"under-{sex}.npy")
    if not os.path.exists(path):
        total, names = np.zeros(COUNT), [it for it in models.PEOPLE if f"-{sex[0]}-" in it]
        for name in names:
            person = Person(name, cache, basis)
            found, index = F.closest(person.target.tree, person.now, 0.008)
            own = person.model.faces[index]
            inner = M.weights_in(found, *(person.target.places[own[:, it]] for it in range(3)))
            seen = look(person.picture.at((inner[..., None] * person.model.uv[own]).sum(1), np.full(COUNT, 4.0)))
            away = lambda middle: np.linalg.norm(seen - middle, axis=1)
            total += (index >= 0) & (away(person.cloth) < 0.6 * np.minimum(away(person.skin), away(person.face_skin))) & (basis.above < -0.02)
        share = F.grown(total / len(names) > 0.25, basis.triangles, 2)
        np.save(path, F.softened(np.asarray(share, float), basis.triangles, 2))
    return np.load(path)


def body_picture(person):
    """The skin of everything below the neck, in the layout that all share."""
    basis = person.basis
    face, share = F.drawn(basis.uv, (SIDE, SIDE))
    face, share = face[HEAD:], share[HEAD:]
    known = face >= 0
    corners = basis.kept[face[known]]
    much = np.concatenate([1.0 - share[known].sum(1, keepdims=True), share[known]], 1)
    places = (much[..., None] * person.now[corners]).sum(1)
    tree, model = person.target.tree, person.model

    def colours(places):
        found, index = F.closest(tree, places, 0.08)
        own = model.faces[index]
        inner = M.weights_in(found, *(person.target.places[own[:, it]] for it in range(3)))
        uv = (inner[..., None] * model.uv[own]).sum(1)
        return person.picture.at(uv, np.full(len(uv), 2.0)), np.where(index < 0, 9.0, np.linalg.norm(found - places, axis=1))

    hands = basis.weights[:, bones_of("Hand", "Fingers", "Tips", "Foot", "Toe")].sum(1) > 0.5
    arms = basis.weights[:, bones_of("Arm", "Hand", "Fingers", "Tips")].sum(1) > 0.6

    def is_skin(light, away, hand, arm):
        seen = look(light)
        off = np.minimum(np.linalg.norm(seen - person.skin, axis=1), np.linalg.norm(seen - person.face_skin, axis=1))
        other = np.minimum(np.linalg.norm(seen - person.cloth, axis=1), np.linalg.norm(seen - person.hair, axis=1) + 0.015)
        return hand | ((away < 0.009) & (off < 0.12) & (off < 0.8 * other)) | (arm & (off < 0.8 * other))

    # The colour of the skin all over, evened out from where it shows.
    light, away = colours(person.now[:COUNT])
    good = is_skin(light, away, hands, arms).astype(float)
    good[basis.is_inner] = 0.0
    even = basis.evener.spread(light, good * 4.0, 1.0, rounds=160)
    light, away = colours(places)
    good = is_skin(light, away, hands[corners].any(1), arms[corners].all(1))
    smooth_skin = (much[..., None] * even[corners]).sum(1)
    # Around whatever is no skin, a few pixels more, and then softly.
    bad = np.zeros(face.shape, np.float32)
    bad[known] = ~good
    for _ in range(5):
        bad = np.maximum.reduce([bad, np.roll(bad, 1, 0), np.roll(bad, -1, 0), np.roll(bad, 1, 1), np.roll(bad, -1, 1)])
    for _ in range(4):
        bad = (bad * 2 + np.roll(bad, 1, 0) + np.roll(bad, -1, 0) + np.roll(bad, 1, 1) + np.roll(bad, -1, 1)) / 6.0
    result = np.zeros((*face.shape, 3), np.float32)
    patch = bad[known][:, None]
    grain = np.random.default_rng(5).normal(1.0, 0.018, len(patch))[:, None]
    result[known] = light * (1.0 - patch) + smooth_skin * grain * patch
    return F.filled(result, known), float(good.mean())


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    cache, out, names = words[0], words[1], [it for it in words[2:] if it != "--show"]
    os.makedirs(out, exist_ok=True)
    for name in names:
        sex = "male" if "-m-" in name else "female"
        basis = Basis(cache, sex)
        basis.is_inner = ~np.isin(np.arange(COUNT), np.unique(basis.kept))
        person = Person(name, cache, basis, underwear(cache, sex, basis))
        chest, neck, head = (NAMES.index(it) for it in ("Spine2", "Neck", "Head"))
        hair = person.kind == HAIR
        # Bones: skin follows them as the shared body does. Hair is part of the head, and
        # further down it lies on the shoulders.
        weights = person.of(basis.weights)
        weights /= weights.sum(1, keepdims=True)
        high = person.of(basis.places)[:, 1]
        chin = basis.neck[1] + 0.03
        first = person.rested(np.eye(len(NAMES))[np.full(person.count, head)])
        low = smooth(chin + 0.05, chin - 0.12, first[:, 1])
        fallen = np.zeros_like(weights)
        fallen[:, chest], fallen[:, neck], fallen[:, head] = 0.45 * low, 0.15 * low, 1.0 - 0.60 * low
        # A beard does not fall: it stays on the skin that it grows on.
        joint = basis.joints[head]
        beard = hair & (person.out < 0.008) & (np.abs(first[:, 0]) < 0.066) & (first[:, 2] > joint[2] + 0.045)
        beard &= (first[:, 1] > chin - 0.05) & (first[:, 1] < joint[1] + 0.055)
        # How far skin belongs to the head, and not to the neck any more.
        head_much = weights[:, head] / np.maximum(weights.sum(1), 1e-9)
        both = F.softened(np.stack([hair & ~beard, hair], 1).astype(float), person.faces[person.whole], 2)
        # How much of it is hair that falls, and how much of it has the colour of hair.
        share, tinted = both[:, :1], both[:, 1]
        weights = weights * (1.0 - share) + fallen * share
        rest = person.rested(weights)
        # Its neck ends exactly on the shared one.
        shared = person.rested(basis.weights, person.now)
        off = person.of(basis.places - shared)
        along = (rest - basis.neck - 0.42 * (basis.joints[head] - basis.joints[neck])) @ basis.way
        rest += off * smooth(0.060, 0.005, along)[:, None]
        head_much = head_much * smooth(0.005, 0.030, along)
        if name in TURNED:
            angle = np.radians(TURNED[name]) * np.maximum(smooth(0.0, 0.07, along), hair)
            own = rest - basis.joints[head]
            rest[:, 0] += (np.cos(angle) - 1.0) * own[:, 0] + np.sin(angle) * own[:, 2]
            rest[:, 2] += (np.cos(angle) - 1.0) * own[:, 2] - np.sin(angle) * own[:, 0]
        # What belongs to the head.
        faces = person.faces
        is_hair = person.kind[faces] == HAIR
        kept = person.whole & (is_hair.all(1) | (person.above[faces] > -OVER).all(1))
        piece = F.together(faces[kept], person.count)[faces[:, 0]]
        size = np.bincount(piece[kept], minlength=person.count)
        kept &= size[piece] > 60
        inner, tris = F.used(faces[kept], person.count)
        source = np.flatnonzero(kept)
        rest, weights, share, tinted, low, off_body, above, high = (it[inner] for it in (rest, weights, share[:, 0], tinted, low, person.out, person.above, high))
        # The face stays in one piece, and is painted the largest.
        middle = basis.joints[head] + [0.0, 0.055, 0.0]
        x, y, view, deep = from_front(rest, tris, person.model.uv[person.model.faces[source]], person.picture, middle + [0.0, 0.0, 0.0])
        eyes, mouth, sure = features(view, x, y, middle)
        spot = lambda values, at, wide, high: values[(np.abs(y - at[1]) < high)[:, None] & (np.abs(x - at[0]) < wide)[None]]
        ahead = [float(np.median(spot(deep, it, 0.003, 0.003))) for it in (*eyes, mouth)]
        # Dark lids and brows are no hair on the head. Strands that hang in front of the face are.
        for (a, b), deep in zip(eyes, ahead):
            up = rest[:, 1] - b
            far = np.hypot((rest[:, 0] - a) / 0.026, up / np.where(up > 0.0, 0.031, 0.017))
            other = 1.0 - smooth(1.3, 0.95, far) * (np.abs(rest[:, 2] - deep + 0.013) < 0.027)
            share, tinted = share * other, tinted * other
        # As large as the main character's head is.
        size = LARGE[sex] / measured(rest, share, eyes, mouth, ahead)
        rest, off_body = resized(basis, rest, tris, share, head_much[inner], off_body, size, chin)
        base = basis.joints[head]
        (*eyes, mouth), ahead = zip(*[((base[0] + (a - base[0]) * size, base[1] + (b - base[1]) * size), base[2] + (deep - base[2]) * size) for (a, b), deep in zip((*eyes, mouth), ahead)])
        normals = M.normals_of(rest, tris)
        open_ = F.softened(openness(rest, normals, tris, [(basis.places, basis.kept)], rays=24), tris, 2)
        a, b, c = (rest[tris[:, it]] for it in range(3))
        centre = (a + b + c) / 3.0
        even = F.softened(rest, tris, 12, 0.6)
        facing = np.cross(even[tris[:, 1]] - even[tris[:, 0]], even[tris[:, 2]] - even[tris[:, 0]])
        facing /= np.maximum(np.linalg.norm(facing, axis=1, keepdims=True), 1e-12)
        front = (facing[:, 2] > 0.12) & (np.abs(centre[:, 0]) < 0.078) & (centre[:, 1] > basis.joints[head][1] - 0.045) & (centre[:, 2] > middle[2] + 0.015) & (share[tris].mean(1) < 0.75)
        front = largest(tris, filled_in(tris, front))
        larger = np.where(front, 2.1, 1.0) * np.where(share[tris].mean(1) > 0.5, 0.80, 1.15)
        uv, pieces = F.flattened(rest, tris, (SIDE, HEAD), larger=larger, ways=WAYS, set_apart=front, least=110, smooth=30, even=True)
        model = person.model
        light, face, inside = F.seen(uv, model.uv, model.faces[source], person.picture, (SIDE, HEAD), 2)
        known = face >= 0
        seen = look(light[known])
        to_hair, to_skin = np.linalg.norm(seen - person.hair, axis=1), np.minimum(np.linalg.norm(seen - person.skin, axis=1), np.linalg.norm(seen - person.face_skin, axis=1))
        corner = tris[face[known]]
        s = inside[known]
        mine = tinted[corner[:, 0]] * (1.0 - s.sum(1)) + tinted[corner[:, 1]] * s[:, 0] + tinted[corner[:, 2]] * s[:, 1]
        # Strands that Tripo gave the colour of the face, or none at all, get that of all the hair.
        loose = np.maximum(person.thin[inner], rest[:, 1] < eyes[0][1] + 0.02).astype(float)
        light[known] = evened(light[known], seen, smooth(0.70, 0.95, mine) * (loose[corner[:, 0]] * (1.0 - s.sum(1)) + loose[corner[:, 1]] * s[:, 0] + loose[corner[:, 2]] * s[:, 1]), mine > 0.9)
        much = np.zeros(face.shape, np.float32)
        much[known] = np.clip(np.maximum(smooth(0.35, 0.75, mine), smooth(0.05, 0.5, mine) * smooth(1.1, 0.6, to_hair / np.maximum(to_skin, 1e-6))), 0.0, 1.0)
        half = lambda it: 0.25 * (it[::2, ::2] + it[1::2, ::2] + it[::2, 1::2] + it[1::2, 1::2])
        cover = half(known.astype(np.float32))
        both = half(np.concatenate([light, much[..., None]], 2) * known[..., None]) / np.maximum(cover, 1e-6)[..., None]
        both = F.filled(both, cover >= 0.25)
        lower, bare = body_picture(person)
        pixels = np.concatenate([both, np.concatenate([lower, np.zeros((*lower.shape[:2], 1), np.float32)], 2)])
        F.save(os.path.join(out, f"head-{name}.png"), np.concatenate([F.shown(pixels[..., :3]), 255.0 * pixels[..., 3:]], 2))
        key = np.concatenate([tris.reshape(-1, 1), np.round(uv.reshape(-1, 2) * 16384)], 1).astype(np.int64)
        _, first, corner = np.unique(key, axis=0, return_index=True, return_inverse=True)
        who = tris.reshape(-1)[first]
        # Hair swings a little further down.
        weights = np.concatenate([weights, np.zeros((len(weights), 1))], 1)
        moved = 0.30 * low * share
        weights[:, head] -= moved
        weights[:, -1] += moved
        order, most = F.four(np.maximum(weights, 0.0)[who])
        # How far hair lies above the shared body, and over which of its places.
        nearest = person.corners[inner][np.arange(len(inner)), person.share[inner].argmax(1)]
        heavier = person.of(basis.heavier)[inner] * (1.0 - share)[:, None] + 0.7 * share[:, None] * low[:, None] * F.softened(person.of(basis.heavier)[inner], tris, 20)
        strands = share > 0.5
        mean = lambda chosen: F.shown(np.median(person.colour[inner][chosen], 0)).round().astype(int).tolist() if chosen.any() else [60, 45, 35]
        header = dict(
            eyes=[[*it, deep] for it, deep in zip(eyes, ahead)], mouth=[*mouth, ahead[2]],
            name=name, kind="head", sex=sex, size=[SIDE, HEAD], tall=float(rest[:, 1].max()), hair=mean(strands & (low < 0.3)),
            skin=F.shown(np.median(person.colour[(np.abs(person.out) < 0.004) & (person.kind == SKIN)], 0)).round().astype(int).tolist(),
            bones=[dict(name="Swing", parent="Head", at=[float(x) for x in middle + [0.0, -0.05, -0.06]])],
        )
        uv = uv * [1.0, HEAD / SIDE]
        F.write(
            os.path.join(out, f"head-{name}.part"), header,
            dict(
                places=rest[who].astype(np.float32), normals=normals[who].astype(np.float32), uv=uv.reshape(-1, 2)[first].astype(np.float32),
                bones=order, weights=most, openness=open_[who].astype(np.float32), heavier=heavier[who].astype(np.float32),
                corners=corner.reshape(-1).astype(np.uint32), hair=share[who].astype(np.float32),
                place=nearest[who].astype(np.uint32), off=np.where(strands & (high < chin + 0.06), off_body, -1.0)[who].astype(np.float32),
            ),
        )
        shown_area = F.areas(uv.reshape(-1, 2), np.arange(len(tris) * 3).reshape(-1, 3)).sum() * SIDE / HEAD
        print(f"{name}: {len(tris)} triangles, {len(who)} corners, {pieces.max() + 1} pieces fill {shown_area:.2f}, face {front.sum()} triangles, hair {strands.mean():.2f}, made {size:.2f} times as large, skin seen {bare:.2f}, hair {header['hair']}, skin {header['skin']}", flush=True)
        if "--show" in sys.argv:
            show(os.path.join(out, f"face-{name}.png"), view, x, y, eyes, mouth)


def measured(rest, share, eyes, mouth, ahead):
    """How large a face is, compared to the main character's."""
    skin = rest[share < 0.4]
    middle, level, front = 0.5 * (eyes[0][0] + eyes[1][0]), 0.5 * (eyes[0][1] + eyes[1][1]), 0.5 * (ahead[0] + ahead[1])
    # Down from the mouth until the skin goes back to the neck.
    below = (np.abs(skin[:, 0] - mouth[0]) < 0.014) & (skin[:, 1] < mouth[1] - 0.02) & (skin[:, 1] > mouth[1] - 0.085) & (skin[:, 2] > ahead[2] - 0.040)
    chin = float(skin[below, 1].min())
    # Across the cheekbones, ahead of the ears.
    cheeks = (np.abs(skin[:, 1] - level + 0.022) < 0.005) & (skin[:, 2] > front - 0.055) & (np.abs(skin[:, 0] - middle) < 0.092)
    ratios = np.array([np.hypot(eyes[0][0] - eyes[1][0], eyes[0][1] - eyes[1][1]), level - mouth[1], level - chin, np.ptp(skin[cheeks, 0])]) / FACE
    # Without the two that differ the most.
    return float(np.sort(ratios)[1:3].mean())


def resized(basis, rest, tris, share, much, off, size, chin):
    """Makes a head `size` times as large around the joint that it turns on, and draws hair
    that stands far off closer. Also tells again how far hair lies above the body."""
    from mathutils.bvhtree import BVHTree

    base = basis.joints[NAMES.index("Head")]
    much = np.maximum(much, share)[:, None]
    rest = base + (rest - base) * (1.0 - (1.0 - size) * much)
    # The skull, as the shared body has it, goes on downwards as a tube.
    skull = basis.places[(basis.weights[:, NAMES.index("Head")] > 0.9) & (basis.places[:, 1] > base[1] + 0.09)]
    low, high = skull.min(0), skull.max(0)
    axes = np.array([0.5 * (high[0] - low[0]), high[1] - base[1] - 0.11, 0.5 * (high[2] - low[2])])
    middle = np.array([0.0, base[1] + 0.11, 0.5 * (high[2] + low[2])])
    away = rest - middle
    away[:, 1] = np.maximum(away[:, 1], 0.0)
    far = np.linalg.norm(away, axis=1)
    over = far * (1.0 - 1.0 / np.maximum(np.linalg.norm(away / axes, axis=1), 1.0))
    closer = CLOSER * np.maximum(over - PUFFY, 0.0) * share
    rest = rest - away * (closer / np.maximum(far, 1e-9))[:, None]
    # Hair that lies on shoulders, chest or back stays on them.
    tree = BVHTree.FromPolygons(basis.places.tolist(), basis.triangles.tolist())
    normals = M.normals_of(basis.places, basis.triangles)
    lies = np.flatnonzero((share > 0.3) & (rest[:, 1] < chin + 0.05))
    least = np.clip(off[lies], 0.002, 0.012) * smooth(chin + 0.05, chin, rest[lies, 1])
    for _ in range(3):
        found, index = F.closest(tree, rest[lies], 0.3)
        own = basis.triangles[index]
        inner = M.weights_in(found, *(basis.places[own[:, it]] for it in range(3)))
        side = (inner[..., None] * normals[own]).sum(1)
        side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
        above = np.einsum("ij,ij->i", rest[lies] - found, side)
        push = np.zeros_like(rest)
        push[lies] = side * np.maximum(least - above, 0.0)[:, None]
        rest = rest + np.maximum(share, 0.0)[:, None] * F.softened(push, tris, 1, 0.5)
    off = off.copy()
    off[lies] = np.where(above < 0.2, above, off[lies])
    return rest, off


def evened(light, seen, may, hair):
    """Colours, without those that hardly any of the hair has, where they `may` change."""
    if hair.sum() < 1000:
        return light
    middle = np.median(seen[hair, 1:], 0)
    away = np.linalg.norm(seen[:, 1:] - middle, axis=1)
    usual = max(np.percentile(away[hair], 80), 0.018)
    low, high, most = np.percentile(seen[hair, 0], [20, 70, 93])
    odd = np.maximum(smooth(1.1 * usual, 2.0 * usual, away), smooth(most, most + 0.05, seen[:, 0])) * may
    tone = np.median(light[hair], 0)
    bright = grey(light)
    wanted = np.clip(bright, (low / 0.40) ** 3, (high / 0.40) ** 3)[:, None] * tone / grey(tone)
    return light + (wanted - light) * odd[:, None].astype(np.float32)


STEP = 0.0005


def from_front(places, faces, uv, picture, middle, wide=0.17, high=0.24):
    """What one sees of a face from in front, `STEP` metres for each pixel: its light, and
    how far ahead each place is. Columns go to the left of the person."""
    from mathutils.bvhtree import BVHTree

    tree = BVHTree.FromPolygons(places.tolist(), faces.tolist())
    x = middle[0] + (np.arange(int(wide / STEP)) + 0.5) * STEP - wide / 2
    y = middle[1] - (np.arange(int(high / STEP)) + 0.5) * STEP + high / 2
    found, index = np.zeros((len(y) * len(x), 3)), np.full(len(y) * len(x), -1)
    # Every second one is enough: colours are taken in between.
    for row in range(0, len(y)):
        for column in range(0, len(x)):
            hit = tree.ray_cast((x[column], y[row], middle[2] + 0.5), (0.0, 0.0, -1.0), 0.6)
            if hit[2] is not None:
                found[row * len(x) + column], index[row * len(x) + column] = hit[0], hit[2]
    own = faces[index]
    share = M.weights_in(found, *(places[own[:, it]] for it in range(3)))
    at = (share[..., None] * uv[index]).sum(1)
    light = picture.at(at, np.full(len(at), 1.5)) * (index >= 0)[:, None]
    return x, y, light.reshape(len(y), len(x), 3), np.where(index >= 0, found[:, 2], -9.0).reshape(len(y), len(x))


def blurred(values, wide, high):
    """The mean over a box of so many pixels around each."""
    for axis, size in ((1, wide), (0, high)):
        values = np.apply_along_axis(lambda it: np.convolve(np.pad(it, size, mode="edge"), np.ones(2 * size + 1) / (2 * size + 1), mode="valid"), axis, values)
    return values


def features(light, x, y, middle):
    """Where the eyes and the mouth are: the eyes as x and y each, the line between the
    lips as x and y."""
    bright = np.cbrt(grey(light)).astype(float)
    px = lambda metres: int(round(metres / STEP))
    # An iris is darker than the white on both of its sides, and than the lid below it.
    disc, beside = blurred(bright, px(0.0040), px(0.0035)), blurred(bright, px(0.0020), px(0.0020))
    shift = lambda it, column, row: np.roll(np.roll(it, column, 1), row, 0)
    whites = np.minimum(shift(beside, px(0.0095), 0), shift(beside, -px(0.0095), 0))
    below = shift(beside, 0, -px(0.012))
    score = (whites - disc) + 0.35 * np.minimum(below - disc, 0.25)
    row_ok = (y > middle[1] - 0.010) & (y < middle[1] + 0.068)
    best = None
    for tilt in range(-px(0.004), px(0.004) + 1, 2):
        for apart in np.arange(0.0285, 0.0425, 0.001):
            a, b = shift(score, -px(apart), tilt), shift(score, px(apart), -tilt)
            both = np.minimum(a, b) + 0.5 * (a + b)
            both[~row_ok] = -9.0
            both[:, np.abs(x - middle[0]) > 0.014] = -9.0
            row, column = np.unravel_index(both.argmax(), both.shape)
            value = both[row, column] - 4.0 * abs(apart - 0.0350) - 0.02 * abs(tilt)
            if best is None or value > best[0]:
                best = (value, row, column, apart, tilt)
    _, row, column, apart, tilt = best
    # shift() moves the picture, so a place on the left is looked up on the right.
    eyes = [(float(x[column] + apart), float(y[row] + tilt * STEP)), (float(x[column] - apart), float(y[row] - tilt * STEP))]
    # Between what was found and the darkest spot close to it.
    for index, (a, b) in enumerate(eyes):
        near = np.where((np.abs(y - b) < 0.005)[:, None] & (np.abs(x - a) < 0.003)[None], disc, 9.0)
        row, column = np.unravel_index(near.argmin(), near.shape)
        eyes[index] = (0.5 * (a + float(x[column])), 0.5 * (b + float(y[row])))
    between, level = 0.5 * (eyes[0][0] + eyes[1][0]), 0.5 * (eyes[0][1] + eyes[1][1])
    # The lips meet in a dark line that runs from side to side.
    line = blurred(bright, px(0.013), 1)
    around = 0.5 * (shift(line, 0, px(0.0055)) + shift(line, 0, -px(0.0055)))
    found = around - line
    found[~((y < level - 0.052) & (y > level - 0.090))] = -9.0
    found = found - 6.0 * np.abs(y - (level - 0.069))[:, None]
    found[:, np.abs(x - between) > 0.006] = -9.0
    row, column = np.unravel_index(found.argmax(), found.shape)
    return eyes, (float(x[column]), float(y[row])), float(best[0])


def show(path, view, x, y, eyes, mouth):
    """A picture of the face with marks where its eyes and its mouth were found."""
    pixels = F.shown(view).copy()
    for at, wide, colour in ((eyes[0], 0.015, (0, 255, 0)), (eyes[1], 0.015, (0, 255, 0)), (mouth, 0.024, (255, 0, 255))):
        row = np.abs(y - at[1]) < STEP
        pixels[row[:, None] & (np.abs(x - at[0]) < wide)[None] & (np.abs(x - at[0]) > wide - 0.006)[None]] = colour
        pixels[(np.abs(y - at[1]) < 0.0010)[:, None] & (np.abs(x - at[0]) < 0.0010)[None]] = colour
    F.save(path, pixels)


def filled_in(faces, chosen):
    """Faces between chosen ones are chosen, too."""
    pairs, _ = F.neighbours(faces)
    chosen = chosen.astype(float)
    for _ in range(6):
        total = np.bincount(pairs[:, 0], chosen[pairs[:, 1]], len(faces)) + np.bincount(pairs[:, 1], chosen[pairs[:, 0]], len(faces))
        count = np.maximum(np.bincount(pairs.ravel(), minlength=len(faces)), 1)
        chosen = 0.4 * chosen + 0.6 * total / count
    return chosen > 0.5


def largest(faces, chosen):
    """The largest piece of all that is chosen."""
    if not chosen.any():
        return chosen
    pairs, _ = F.neighbours(faces)
    pairs = pairs[chosen[pairs].all(1)]
    own = np.arange(len(faces))
    while True:
        lower = np.minimum(own[pairs[:, 0]], own[pairs[:, 1]])
        new = own.copy()
        np.minimum.at(new, pairs[:, 0], lower)
        np.minimum.at(new, pairs[:, 1], lower)
        new = new[new]
        if (new == own).all():
            break
        own = new
    size = np.bincount(own[chosen], minlength=len(faces))
    return chosen & (own == size.argmax())


if __name__ == "__main__":
    main()
