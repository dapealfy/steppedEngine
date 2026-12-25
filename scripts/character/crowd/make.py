"""Makes the people of the crowd, with everything they wear:

    /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup \
        -P scripts/character/crowd/make.py -- assets/people/crowd [names]

Each outfit of each person becomes a file with all its corners and faces, and each
person a picture of their face. `prepare-assets people` turns them into what the game
loads. It needs the add-on MPFB for its data, see body.py.
"""

import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Vector

import body as B
import hair as H
import paint
import wear as W
from body import BONES, RANGES, smooth
from cast import CAST, OUTFITS

# What the surfaces are made of. Matches `stuff` in crowd.rs and crowd.wgsl.
FACE, SKIN, EYE, LASHES, HAIR, STRANDS, CURLS, TOP, TRIM, BELOW, SHOE, SOLE, LACES, CAP, PEAK, STRAP, FUR, CURLED = range(18)

# In how many directions a skirt is held, all around.
RIBS = 8


class Piece:
    """Some surface of a person with all that the game wants to know of it."""

    def __init__(self, places, faces, stuff, normals=None, uv=None, colour=None, weights=None, levels=(0, 4), solid=True):
        count = len(places)
        self.places = np.asarray(places, float)
        self.faces = faces
        self.stuff = np.broadcast_to(stuff, count).astype(int).copy()
        self.normals = W.Cloth(places, faces).normals() if normals is None else normals
        self.uv = np.zeros((count, 2)) if uv is None else uv
        self.colour = np.ones((count, 3)) if colour is None else colour
        self.weights = weights
        self.levels, self.solid = levels, solid


def split_by_stuff(cloth):
    """Corners belong to one stuff only, so those between two are doubled. Returns the
    vertex each corner was, too."""
    known, places, stuff, origin, faces = {}, [], [], [], []
    normals = cloth.normals()
    for face, kind in zip(cloth.faces, cloth.stuff):
        new = []
        for it in face:
            key = (it, int(kind))
            if key not in known:
                known[key] = len(places)
                places.append(cloth.places[it])
                stuff.append(int(kind))
                origin.append(it)
            new.append(known[key])
        faces.append(new)
    return np.array(places), faces, np.array(stuff), normals[origin], np.array(origin)


def rim_distance(cloth, places):
    """How far each place is from the closest sewn edge, in metres, up to six centimetres."""
    if not cloth.hems:
        return np.full(len(places), 0.06)
    shares = np.linspace(0.0, 1.0, 6, endpoint=False)[:, None, None]
    rims = [cloth.places[loop] for loop in cloth.hems]
    edge = np.concatenate([(it + shares * (np.roll(it, -1, 0) - it)).reshape(-1, 3) for it in rims])
    result = np.empty(len(places))
    for first in range(0, len(places), 2000):
        part = places[first : first + 2000]
        result[first : first + 2000] = np.sqrt(((part[:, None] - edge[None]) ** 2).sum(2).min(1))
    return np.minimum(result, 0.06)


def evened(weights, faces, rounds):
    """Weights without sudden steps from one vertex to the next."""
    edges = np.array([(f[i], f[(i + 1) % len(f)]) for f in faces for i in range(len(f))])
    edges = np.concatenate([edges, edges[:, ::-1]])
    degree = np.maximum(np.bincount(edges[:, 0], minlength=len(weights)), 1)[:, None]
    for _ in range(rounds):
        mean = np.zeros_like(weights)
        np.add.at(mean, edges[:, 0], weights[edges[:, 1]])
        weights = 0.5 * weights + 0.5 * mean / degree
    return weights


class Maker:
    def __init__(self, base, name, seed):
        self.name, self.seed = name, seed
        self.person = person = CAST[name]
        self.woman = person["sex"] == "female"
        shares = B.build(
            base, person["sex"], person["years"], person["origin"], person["muscle"], person["weight"], 0.5,
            cup=person.get("cup", 0.5), details=person["details"],
        )
        self.body = B.Body(base, shares, person["tall"])
        self.tailor = W.Tailor(self.body, self.woman)
        self.shoemaker = W.Shoemaker(self.tailor)
        self.head = H.Head(self.tailor, person.get("high", 0.0), person.get("temples", 0.0), seed)
        self.hair = person["style"](self.head)
        self.base = base
        self.names = [it for it, _ in BONES]
        self.skin()

    def skin(self):
        """The body with its colours, the head with its picture."""
        base, body = self.base, self.body
        first_body = W.Cloth(base.places[:13380] * 0.1, base.faces_of("body")[0])
        self.flat = first_body.places
        flat_normals = first_body.normals()
        faces, faces_uv = base.faces_of("body")
        uv = np.zeros((13380, 2))
        for face, corners in zip(faces, faces_uv):
            uv[face] = base.uv[corners]
        # Where skin is worn or stretched: elbows, knees, knuckles.
        wear = np.zeros(13380)
        joints = {name: base.places[base.groups[name]].mean(0) * 0.1 for name in base.groups if name.startswith("joint")}
        for side in "lr":
            for joint, reach, much in ((f"joint-{side}-elbow", 0.045, 0.6), (f"joint-{side}-knee", 0.065, 0.55)):
                away = np.linalg.norm(self.flat - joints[joint], axis=1)
                wear = np.maximum(wear, much * smooth(reach, 0.3 * reach, away))
            for finger in range(1, 6):
                for joint in (1, 2, 3):
                    away = np.linalg.norm(self.flat - joints[f"joint-{side}-finger-{finger}-{joint}"], axis=1)
                    wear = np.maximum(wear, 0.6 * smooth(0.013, 0.004, away) * smooth(-0.2, 0.3, flat_normals[:, 1]))
        self.colours = paint.tone(self.person, self.flat, uv, flat_normals, wear, self.seed, fine=False)
        # The head is everything above the base of the neck.
        is_head = np.array([self.flat[face][:, 1].min() > 0.575 for face in faces])
        self.head_faces = [face for face, yes in zip(faces, is_head) if yes]
        self.rest_faces = [face for face, yes in zip(faces, is_head) if not yes]
        own = np.unique(np.concatenate([np.array(face) for face in self.head_faces]))
        turned = -np.ones(13380, int)
        turned[own] = np.arange(len(own))
        head_uv = paint.unroll(self.flat[own])
        places, uvs, origin = list(own), [tuple(it) for it in head_uv], {}
        self.face_faces = []
        for face in self.head_faces:
            corners = [int(turned[it]) for it in face]
            u = head_uv[corners, 0]
            if u.max() - u.min() > 0.5:
                # Behind the head the picture ends on both sides.
                for index, corner in enumerate(corners):
                    if head_uv[corner, 0] < 0.5:
                        if corner not in origin:
                            origin[corner] = len(places)
                            places.append(own[corner])
                            uvs.append((head_uv[corner, 0] + 1.0, head_uv[corner, 1]))
                        corners[index] = origin[corner]
            self.face_faces.append(corners)
        self.face_vertices, self.face_uv = np.array(places), np.array(uvs)
        self.flat_normals, self.first_uv, self.wear = flat_normals, uv, wear

    def paint(self, folder):
        triangles = np.array([[f[0], f[i], f[i + 1]] for f in self.face_faces for i in range(1, len(f) - 1)])
        # The inside of the mouth and the sockets of the eyes come first and are painted over.
        depth = self.flat[self.face_vertices[triangles]].mean(1)
        away = np.linalg.norm(depth - H.MIDDLE, axis=1)
        triangles = triangles[np.argsort(away)]
        vertices = self.face_vertices[triangles]
        # Not on the lining behind the lips and the lids.
        colour = paint.picture(
            self.person, vertices, self.face_uv[triangles], self.flat, self.first_uv[vertices], self.flat_normals, self.wear, self.seed
        )
        paint.save(colour, os.path.join(folder, f"{self.name}.png"))

    def dressed(self, outfit):
        """Everything of the outfit but the shoes, draped, the lowest layer first."""
        t, s = self.tailor, self.tailor.scale
        layers = []
        # How far every vertex of the skin lies below cloth, in metres, where that is known.
        self.covered = np.full(len(t.skin.places), -1.0)
        below, top = outfit.get("below"), outfit["top"]
        if below == "long":
            wide = 0.060 if self.woman else 0.068
            ease = (0.002, 0.006, 0.008) if self.woman else (0.003, 0.009, 0.013)
            cloth = t.legs(0.070, ease=ease, wide=wide * s)
            pins = smooth(t.waist - 0.03, t.waist - 0.01, cloth.places[:, 1])
            layers.append((W.drape(cloth, [t.skin], pins=pins, mass=0.06, fold=1.2, frames=32), BELOW))
        elif below == "short":
            hem = t.crotch - 0.115 * s if self.woman else t.knee + 0.035 * s
            cloth = t.legs(hem, ease=(0.002, 0.008, 0.014) if self.woman else (0.003, 0.012, 0.020), wide=(0.091 if self.woman else 0.098) * s)
            pins = smooth(t.waist - 0.03, t.waist - 0.01, cloth.places[:, 1])
            layers.append((W.drape(cloth, [t.skin], pins=pins, mass=0.05, fold=1.0, frames=28), BELOW))
        under = [t.skin] + [it for it, _ in layers]
        if top in ("tee", "shirt"):
            if self.woman:
                loose = dict(ease=0.012, hem_ease=0.020, sleeve_ease=0.013, hug=0.55, hem=t.crotch + 0.035 * s, sleeve=0.45)
            else:
                loose = dict(ease=0.022, hem_ease=0.030, sleeve_ease=0.020, sleeve=0.62)
            if top == "shirt":
                loose.update(ease=loose["ease"] + 0.004, hem_ease=loose["hem_ease"] + 0.006, sleeve_ease=loose["sleeve_ease"] + 0.006, neck=(0.012, -0.050), hug=1.0 if not self.woman else 0.8)
            cloth = t.top(**loose)
            pins = np.zeros(len(cloth.places))
            pins[W.neck_loop(cloth)] = 1.0
            cloth = W.drape(cloth, under, pins=pins, mass=0.035, fold=0.45 if top == "tee" else 0.8, frames=34)
            cloth.soften(2, 0.4)
            cloth.stuff[:] = TOP
            W.fold(cloth, only=lambda at: at[1] < t.neck - 0.10)
            if top == "tee":
                W.binding(cloth, TRIM)
            else:
                W.collar(cloth, TRIM, s)
            layers.append((cloth, None))
        elif top in ("dress", "mini"):
            if top == "mini":
                cloth = t.dress(t.crotch - 0.135 * s, flare=0.040)
            elif outfit.get("long"):
                cloth = t.dress(t.knee - 0.255 * s, flare=0.085, sleeve=0.42, neck=(-0.010, -0.075), ease=0.010)
            else:
                cloth = t.dress(t.knee - 0.105 * s, flare=0.090)
            pins = smooth(t.neck - 0.12, t.neck - 0.07, cloth.places[:, 1])
            cloth = W.drape(cloth, under, pins=pins, mass=0.028, fold=0.18, frames=40)
            cloth.soften(2, 0.4)
            cloth.stuff[:] = TOP
            low, places = cloth.places[:, 1].min(), t.skin.places
            W.fold(cloth)
            layers.append((cloth, None))
            # Nobody sees thighs under a skirt, but a leg that moves would show through it.
            legs = np.minimum(places[:, 1] - low - 0.10 * s, t.waist - places[:, 1])
            self.covered = np.where(t.arms(places) < 0.3, legs, -1.0)
        elif top == "bikini":
            cloth, self.covered = W.swimwear(t, TOP)
            layers.append((cloth, None))
        result = []
        for cloth, stuff in layers:
            if stuff is not None:
                cloth.stuff[:] = stuff
                W.fold(cloth, only=lambda at: at[1] < t.crotch)
            result.append(cloth)
        return result

    def skirt(self, outfit, cloth):
        """The bones of a skirt: ribs all around that hang from the hips and bend once."""
        t, s = self.tailor, self.tailor.scale
        top = t.hips + 0.035 * s
        low = cloth.places[:, 1].min()
        bend = 0.5 * (top + low) if top - low < 0.42 else t.knee + 0.04 * s
        bones, names = [], []
        ring = lambda height: W.slices(cloth.places, cloth.faces, height)
        for part, height in (("Rib", top), ("Hem", bend)):
            points = ring(height)
            middle = np.array([0.0, 0.5 * (points[:, 2].min() + points[:, 2].max())])
            angles = 2 * np.pi * np.arange(RIBS) / RIBS
            far = W.outline(points, middle, angles) - 0.006
            for index in range(RIBS):
                parent = "Hips" if part == "Rib" else f"Rib{index}"
                bones.append((f"{part}{index}", parent, np.array([far[index] * np.sin(angles[index]), height, middle[1] + far[index] * np.cos(angles[index])])))
                names.append(f"{part}{index}")
        return bones, dict(ribs=RIBS, top=float(top), bend=float(bend), low=float(low))

    def skirt_weights(self, places, weights, skirt, bones):
        """Below the hips cloth follows the ribs, each place the two that are closest."""
        first = len(self.names) + 1
        middle = np.mean([it[2][2] for it in bones[: skirt["ribs"]]])
        turn = np.arctan2(places[:, 0], places[:, 2] - middle) / (2 * np.pi) * skirt["ribs"]
        left = np.floor(turn).astype(int)
        share = turn - left
        free = smooth(skirt["top"] + 0.045, skirt["top"] - 0.075, places[:, 1])
        lower = smooth(skirt["bend"] + 0.05, skirt["bend"] - 0.05, places[:, 1])
        weights = weights * (1.0 - free)[:, None]
        rows = np.arange(len(places))
        for rib, much in ((left % skirt["ribs"], 1.0 - share), ((left + 1) % skirt["ribs"], share)):
            weights[rows, first + rib] += free * much * (1.0 - lower)
            weights[rows, first + skirt["ribs"] + rib] += free * much * lower
        return weights

    def look(self, outfit):
        t, person = self.tailor, self.person
        cloths = self.dressed(outfit)
        extra = [("Swing", "Head", self.hair.tie if hasattr(self.hair, "tie") else self.head.middle + [0.0, -0.05, -0.06])]
        skirt = None
        if outfit["top"] in ("dress", "mini"):
            ribs, skirt = self.skirt(outfit, cloths[-1])
            extra += ribs
        count = len(BONES) + len(extra)
        wider = lambda weights: np.concatenate([weights, np.zeros((len(weights), count - weights.shape[1]))], 1)
        own = wider(self.body.skin_weights())
        pieces = []
        # The head, the rest of the body, the eyes and the lashes.
        face = self.face_vertices
        normals = t.skin.normals()
        pieces.append(Piece(t.skin.places[face], self.face_faces, FACE, normals[face], self.face_uv % 1.0001, self.colours[face], own[face]))
        rest = W.Cloth(t.skin.places, [face for face in self.rest_faces if self.covered[face].min() < 0.011])
        used = np.unique(np.concatenate([np.array(it) for it in rest.faces]))
        turned = -np.ones(len(rest.places), int)
        turned[used] = np.arange(len(used))
        pieces.append(Piece(rest.places[used], [[int(turned[it]) for it in f] for f in rest.faces], SKIN, normals[used], None, self.colours[used], own[used]))
        for side in ("left", "right"):
            first, last = RANGES[f"{side} eye"]
            places = self.body.places[first : last + 1]
            faces = [[it - first for it in f] for f in self.base.faces_of(f"{side} eye")[0]]
            middle = 0.5 * (places.min(0) + places.max(0))
            radius = 0.5 * np.ptp(places[:, 1])
            # Where each place is as seen from in front, which is where the iris is painted.
            uv = 0.5 + (places - middle)[:, :2] / (2.0 * radius)
            pieces.append(Piece(places, faces, EYE, None, np.clip(uv, 0.0, 1.0), np.tile(person["eyes"], (len(places), 1)), own[first : last + 1], levels=(0, 2)))
            first, last = RANGES[f"{side} lashes"]
            faces, corners = self.base.faces_of(f"{side} lashes")
            uv = np.zeros((last - first + 1, 2))
            for f, c in zip(faces, corners):
                uv[np.array(f) - first] = self.base.uv[c]
            low, high = uv.min(0), uv.max(0)
            uv = (uv - low) / (high - low)
            much = 1.0 if self.woman else 0.45
            pieces.append(Piece(self.body.places[first : last + 1], [[it - first for it in f] for f in faces], LASHES, None, uv, np.tile([much, 0.0, 0.0], (len(uv), 1)), own[first : last + 1], levels=(0, 0), solid=False))
        # What they wear.
        for cloth in cloths:
            places, faces, stuff, normal, origin = split_by_stuff(cloth)
            weights = wider(evened(t.follows(cloth.places), cloth.faces, 5))
            if skirt:
                weights = self.skirt_weights(cloth.places, weights, skirt, extra[1:])
            elif stuff[0] == TOP and outfit["top"] in ("tee", "shirt"):
                # The hem goes along with the legs, but not all of the way.
                for side in ("Left", "Right"):
                    leg = self.names.index(side + "UpLeg")
                    held = 0.08 * weights[:, leg]
                    weights[:, leg] -= held
                    weights[:, 0] += held
            edge = rim_distance(cloth, places) / 0.06
            colour = np.stack([edge, np.zeros(len(edge)), np.zeros(len(edge))], 1)
            pieces.append(Piece(places, faces, stuff, normal, None, colour, weights[origin]))
        # Shoes lift them off the ground.
        feet, lift = outfit["feet"], 0.0
        if feet == "trainers":
            shoes, lift = self.shoemaker.trainers((SHOE, SOLE, LACES))
        elif feet == "thongs":
            shoes, lift = self.shoemaker.sandals((STRAP, SOLE), kind="thong")
        elif feet == "sandals":
            shoes, lift = self.shoemaker.sandals((STRAP, SOLE), kind="strap")
        if feet != "bare":
            places, faces, stuff, normal, _ = split_by_stuff(shoes)
            weights = np.zeros((len(places), count))
            for side, sign in (("Left", 1.0), ("Right", -1.0)):
                mine = places[:, 0] * sign > 0.0
                foot, toe = self.body.joints[side + "Foot"][0], self.body.joints[side + "ToeBase"][0]
                along = (places - toe) @ ((toe - foot) * [1, 0, 1]) / np.linalg.norm((toe - foot) * [1, 0, 1])
                share = smooth(-0.022, 0.022, along)
                weights[mine, self.names.index(side + "Foot")] = 1.0 - share[mine]
                weights[mine, self.names.index(side + "ToeBase")] = share[mine]
            pieces.append(Piece(places, faces, stuff, normal, None, None, weights))
        # Hair, and what presses it down.
        cap = None
        if outfit.get("cap"):
            cap = W.cap(t, (CAP, PEAK))
            places, faces, stuff, normal, _ = split_by_stuff(cap)
            weights = np.zeros((len(places), count))
            weights[:, self.names.index("Head")] = 1.0
            pieces.append(Piece(places, faces, stuff, normal, None, None, weights))
        pieces += self.hair_pieces(cap, cloths, count, skirt is not None)
        return pieces, extra, skirt, lift, outfit

    def hair_pieces(self, cap, cloths, count, _):
        person, hair, head = self.person, self.hair, self.head
        middle = head.middle
        head_bone, swing, chest = self.names.index("Head"), len(self.names), self.names.index("Spine2")
        neck = self.names.index("Neck")
        tree = cap.tree() if cap is not None else None
        rim = cap.places[:40, 1].mean() if cap is not None else 0.0
        chin = self.tailor.neck + 0.03

        # How far out the clothes stand around the neck, and how high, all the way round.
        root = self.tailor.at["Neck"]
        near = np.concatenate([it.places for it in cloths])
        near = near[(near[:, 1] > root[1] - 0.075) & (np.abs(near[:, 0]) < 0.12)]
        turns = np.radians(np.arange(-180, 181, 12))
        reach, height = np.zeros(len(turns)), np.full(len(turns), -9.0)
        if len(near):
            turn = np.arctan2(near[:, 0], near[:, 2] - root[2])
            for index, it in enumerate(turns):
                own = np.abs((turn - it + np.pi) % (2 * np.pi) - np.pi) < np.radians(10)
                if own.any():
                    height[index] = near[own][:, 1].max()
                    high = own & (near[:, 1] > height[index] - 0.045)
                    reach[index] = np.hypot(near[high][:, 0], near[high][:, 2] - root[2]).max()

        def around_collar(places, room):
            """Hair that falls down goes outside of a collar, not into it."""
            turn = np.arctan2(places[:, 0], places[:, 2] - root[2])
            far = np.maximum(np.hypot(places[:, 0], places[:, 2] - root[2]), 1e-6)
            top, wide = np.interp(turn, turns, height), np.interp(turn, turns, reach) + room
            much = smooth(top + 0.050, top + 0.008, places[:, 1]) * smooth(top - 0.10, top - 0.05, places[:, 1])
            new = far + np.maximum(wide - far, 0.0) * much
            places[:, 0] *= new / far
            places[:, 2] = root[2] + (places[:, 2] - root[2]) * new / far

        # Only hair that falls down lies on what they wear.
        falls = hasattr(hair, "falls") or hasattr(hair, "tie")
        clothed = [it.tree() for it in cloths if falls and it.places[:, 1].max() > chin - 0.2]

        def pressed(places, room=0.012):
            places = places.copy()
            if tree is not None:
                for index, place in enumerate(places):
                    way = place - middle
                    far = np.linalg.norm(way)
                    if place[1] < rim - 0.012 or far < 1e-6:
                        continue
                    found, _, _, away = tree.ray_cast(Vector(middle), Vector(way / far), 0.4)
                    if found is not None and far > away - 0.005:
                        places[index] = middle + way / far * max(away - 0.005, 0.02)
            if not clothed:
                return places
            if hasattr(hair, "falls"):
                around_collar(places, room)
            return W.off(W.Cloth(places, []), clothed, room, edges=False, most=0.045).places

        def weights_of(places, tail):
            weights = np.zeros((len(places), count))
            low = smooth(chin + 0.05, chin - 0.12, places[:, 1])
            if tail is not None:
                free = smooth(0.0, 0.05, np.linalg.norm(places - hair.tie, axis=1)) * tail
                weights[:, swing] = free
                weights[:, head_bone] = 1.0 - free
            else:
                weights[:, chest] = 0.45 * low
                weights[:, neck] = 0.15 * low
                weights[:, swing] = 0.30 * low
                weights[:, head_bone] = 1.0 - 0.90 * low
            return weights

        def is_tail(places):
            if not hasattr(hair, "tie"):
                return None
            # Behind where it is tied.
            return ((places - middle) @ (hair.tie - middle) / np.linalg.norm(hair.tie - middle) > np.linalg.norm(hair.tie - middle) - 0.012).astype(float)

        pieces = []
        curly = hair.curly > 0.0
        for ribbons, levels in ((hair.ribbons, (0, 0)), (hair.fewer, (1, 1))):
            places = pressed(ribbons.places)
            tint = np.stack([ribbons.luck, np.zeros(len(places)), np.zeros(len(places))], 1)
            pieces.append(Piece(places, ribbons.faces, CURLS if curly else STRANDS, ribbons.normals, ribbons.uv, tint, weights_of(places, is_tail(places)), levels, solid=False))
        places = pressed(hair.under.places, 0.008)
        tint = np.full((len(places), 3), 0.5)
        pieces.append(Piece(places, hair.under.faces, CURLED if curly else HAIR, None, hair.under_uv, tint, weights_of(places, is_tail(places)), (0, 4)))
        furs = list(hair.fur)
        if person.get("beard"):
            furs.append(H.beard(head, person["beard"], 0.0085 if person["beard"] == "full" else 0.0045, 5 if person["beard"] == "full" else 3))
        for fur in furs:
            weights = np.zeros((len(fur.places), count))
            weights[:, head_bone] = 1.0
            places = fur.places if tree is None else pressed(fur.places)
            pieces.append(Piece(places, fur.faces, FUR, fur.normals, None, fur.tint, weights, (0, 1), solid=False))
        return pieces


def directions(count):
    """Spread evenly over half a ball, more of them close to its top."""
    index = np.arange(count) + 0.5
    high = np.sqrt(1.0 - index / count)
    turn = np.pi * (1.0 + 5**0.5) * index
    side = np.sqrt(1.0 - high**2)
    return np.stack([side * np.cos(turn), side * np.sin(turn), high], 1)


def openness(pieces, rays=28, reach=0.45):
    """How much of the sky every vertex sees past the rest of the person, and which
    faces nobody ever sees."""
    first, places, faces = 0, [], []
    for piece in pieces:
        if piece.solid:
            places.append(piece.places)
            faces += [[it + first for it in face] for face in piece.faces]
            first += len(piece.places)
    everything = W.Cloth(np.concatenate(places), faces).tree()
    around = directions(rays)
    for piece in pieces:
        normals = piece.normals
        across = np.cross(normals, np.where(np.abs(normals[:, 1:2]) < 0.9, [[0.0, 1.0, 0.0]], [[1.0, 0.0, 0.0]]))
        across /= np.maximum(np.linalg.norm(across, axis=1, keepdims=True), 1e-9)
        other = np.cross(normals, across)
        starts = piece.places + normals * 0.0016
        seen = np.zeros(len(starts))
        for way in around:
            aims = across * way[0] + other * way[1] + normals * way[2]
            for index in range(len(starts)):
                hit = everything.ray_cast(starts[index], aims[index], reach)
                seen[index] += 1.0 if hit[0] is None else (hit[3] / reach) ** 1.5 * 0.7
        piece.openness = seen / rays


def without_hidden(piece, margin):
    """Leaves out faces that nobody sees, but not those close to where one might."""
    visible = piece.openness > 0.012
    edges = np.array([(f[i], f[(i + 1) % len(f)]) for f in piece.faces for i in range(len(f))])
    for _ in range(margin):
        grown = visible.copy()
        grown[edges[:, 0]] |= visible[edges[:, 1]]
        grown[edges[:, 1]] |= visible[edges[:, 0]]
        visible = grown
    faces = [face for face in piece.faces if visible[face].any()]
    if not faces:
        return None
    used = np.unique(np.concatenate([np.array(face) for face in faces]))
    turned = -np.ones(len(piece.places), int)
    turned[used] = np.arange(len(used))
    piece.faces = [[int(turned[it]) for it in face] for face in faces]
    for name in ("places", "normals", "uv", "colour", "weights", "stuff", "openness"):
        setattr(piece, name, getattr(piece, name)[used])
    return piece


def write(path, pieces, bones, header):
    arrays = {}
    lists = []
    first_vertex, first_corner = 0, 0
    triangles = []
    for piece in pieces:
        own = np.array([[f[0], f[i], f[i + 1]] for f in piece.faces for i in range(1, len(f) - 1)], np.uint32)
        triangles.append(own + first_vertex)
        lists.append(dict(levels=list(piece.levels), vertices=[first_vertex, len(piece.places)], corners=[first_corner, own.size]))
        first_vertex += len(piece.places)
        first_corner += own.size
    cat = lambda name: np.concatenate([getattr(it, name) for it in pieces])
    weights = cat("weights")
    order = np.argsort(-weights, axis=1)[:, :4]
    four = np.take_along_axis(weights, order, 1)
    four /= np.maximum(four.sum(1, keepdims=True), 1e-9)
    arrays["places"] = cat("places").astype("<f4")
    arrays["normals"] = cat("normals").astype("<f4")
    arrays["uv"] = cat("uv").astype("<f4")
    arrays["bones"] = order.astype("u1")
    arrays["weights"] = four.astype("<f4")
    arrays["colour"] = np.clip(cat("colour") * 255.0 + 0.5, 0, 255).astype("u1")
    arrays["stuff"] = cat("stuff").astype("u1")
    arrays["openness"] = np.clip(cat("openness"), 0.0, 1.0).astype("<f4")
    arrays["corners"] = np.concatenate(triangles).astype("<u4").ravel()
    data, places = b"", {}
    for name, array in arrays.items():
        raw = array.tobytes()
        places[name] = [len(data), len(raw)]
        data += raw + b"\0" * (-len(raw) % 4)
    header = dict(header, vertices=first_vertex, bones=bones, pieces=lists, arrays=places)
    text = json.dumps(header).encode()
    text += b" " * (-len(text) % 4)
    with open(path, "wb") as file:
        file.write(b"CROWD 1\n" + len(text).to_bytes(4, "little") + text + data)
    return first_vertex, first_corner // 3


def widest(maker, pieces):
    """Half of how broad somebody is where their hands hang, with all that they wear."""
    tall = maker.body.top()
    most = 0.0
    for piece in pieces:
        if piece.stuff[0] in (SKIN, TOP, BELOW):
            level = (piece.places[:, 1] > 0.43 * tall) & (piece.places[:, 1] < 0.53 * tall)
            # Hands and arms do not count.
            own = level & (piece.weights[:, 7:12].sum(1) + piece.weights[:, 13:18].sum(1) < 0.2)
            if own.any():
                most = max(most, float(np.abs(piece.places[own, 0]).max()))
    return most


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    folder, chosen = words[0], words[1:]
    os.makedirs(folder, exist_ok=True)
    base = B.Base()
    for seed, name in enumerate(CAST, 1):
        wanted = [it for it in chosen if it.split(":")[0] == name]
        if chosen and not wanted:
            continue
        for thing in list(bpy.data.objects):
            bpy.data.objects.remove(thing)
        started = time.time()
        maker = Maker(base, name, seed)
        maker.paint(folder)
        print(f"{name}: body, hair and face in {time.time() - started:.1f} s", flush=True)
        for number, outfit in enumerate(OUTFITS[name]):
            if wanted and all(":" in it for it in wanted) and f"{name}:{number}" not in wanted:
                continue
            started = time.time()
            pieces, extra, skirt, lift, _ = maker.look(outfit)
            openness(pieces)
            margins = {SKIN: 2, BELOW: 2, HAIR: 9, STRANDS: 9, CURLS: 9, CURLED: 9, FUR: 9}
            pieces = [it for it in (without_hidden(piece, margins.get(int(piece.stuff[0]), 1)) for piece in pieces) if it]
            own = maker.body.bones()
            bones = [dict(name=it, parent=parent or "", at=np.asarray(own[it][0]).tolist()) for it, parent in BONES]
            bones += [dict(name=it, parent=parent, at=np.asarray(at).tolist()) for it, parent, at in extra]
            for piece in pieces:
                piece.places[:, 1] += lift
            for bone in bones:
                bone["at"][1] += lift
            measure = lambda joint, share: float(leg_radius(maker, joint, share))
            header = dict(
                person=name, sex=maker.person["sex"], outfit=outfit, lift=lift, tall=maker.body.top() + lift, skirt=skirt,
                skin=maker.person["skin"], hair=maker.person["hair"], eyes=maker.person["eyes"],
                thigh=[measure("UpLeg", 0.25), measure("UpLeg", 0.95)], shin=[measure("Leg", 0.25), measure("Leg", 0.95)],
                wide=widest(maker, pieces),
            )
            if skirt:
                for part in ("top", "bend", "low"):
                    skirt[part] += lift
            count = write(os.path.join(folder, f"{name}-{number}.look"), pieces, bones, header)
            print(f"{name}-{number}: {count[0]} corners, {count[1]} triangles in {time.time() - started:.1f} s", flush=True)


def leg_radius(maker, joint, share):
    """How thick a leg is, so far down one of its bones."""
    body = maker.body
    a = body.joints["Left" + joint][0]
    b = body.joints["LeftLeg" if joint == "UpLeg" else "LeftFoot"][0]
    at = a + (b - a) * share
    faces = [face for face in maker.tailor.torso_faces if maker.tailor.skin.places[face][:, 0].mean() > 0.0]
    points = W.slices(maker.tailor.skin.places, faces, at[1])
    return 0.5 * np.mean([np.ptp(points[:, 0]), np.ptp(points[:, 2])])


main()
