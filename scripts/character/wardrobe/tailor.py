"""Makes the cuts of his clothes out of garments of the people in the streets: from the body that all men there share to
his own, out of his skin, onto his bones. What of his skin such a cut covers for good is left out in the game while he
wears it, so that nothing can come through; close to a hem the skin lies well below the cloth and moves with it.

    Blender -b --factory-startup --python-exit-code 1 -P scripts/character/wardrobe/tailor.py -- CACHE LARGE tee-crew ...

CACHE is where the scripts in ../npcs keep what they have worked out, and LARGE the folder into which
../npcs/clothes.py has written the garments with --large. What each cut is made of says cuts.json, and alter.py how it
differs from that. The mesh is written beside the list of his clothes, and what paint.py has to know of it, to make
pictures for it, to assets/downloads/wardrobe/cuts.

So that every top goes with everything that is worn below it, all of them keep the same distances at his hips: what is
worn below lies closer to the skin there than CLOSE, and ends where every top covers it; tops stay further away
than that, and end at the same height.
"""

import json
import os
import struct
import sys
from types import SimpleNamespace

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils.bvhtree import BVHTree

import alter
from wearer import HERE, ROOT, Body, closest, light, ramp, write

import fit as T
import match as M
import surface as F
from basis import Basis

MM = 0.001
# How far the inside of cloth stays away from the skin, and how much thicker it is than nothing.
ROOM, THICK = 4 * MM, 2.5 * MM
# At his hips: how far away the outside of what is worn below may lie, and how much more room tops leave there.
CLOSE, OVER = 9.5 * MM, 10 * MM
# How far below an open shirt that is what one wears below it.
BELOW = 2.5 * MM
# Where tops end, from where on their length changes for that, and where what is worn below ends under them.
HEM, FROM, WAIST = 0.880, 1.36, 0.985
# How far one can look into an opening, and how short the edge of one is at least: that of a leg, of a sleeve, around
# his neck and around both legs.
LINING, OPENING, CUFF, NECK, WIDE = 0.055, 0.25, 0.17, 0.30, 0.38
# The bones along his limbs, and those at their ends.
LIMBS = [(side + a, side + b) for side in ("Left", "Right") for a, b in (("Arm", "ForeArm"), ("ForeArm", "Hand"), ("UpLeg", "Leg"), ("Leg", "Foot"))]
# What the bones of fingers are called on him.
CALLED = {side + a: side + b for side in ("Left", "Right") for a, b in (("Fingers", "HandMiddle1"), ("Tips", "HandMiddle3"))}


def turn(a, b):
    """The turn from one way to another."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    x, y, z = np.cross(a, b)
    cross = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + cross + cross @ cross / (1 + a @ b)


class Way:
    """From the shared body to his: with the bones first, and then with the skin."""

    def __init__(self, basis, him):
        names = M.NAMES
        self.own = basis.joints
        self.at = np.array([him.bones.at(CALLED.get(it, it)) for it in names])
        self.turn = np.tile(np.eye(3), (len(names), 1, 1))
        for bone, ahead in LIMBS:
            a, b = names.index(bone), names.index(ahead)
            before, after = self.own[b] - self.own[a], self.at[b] - self.at[a]
            along = before / np.linalg.norm(before)
            longer = np.linalg.norm(after) / np.linalg.norm(before) - 1
            self.turn[a] = turn(before, after) @ (np.eye(3) + longer * np.outer(along, along))
        self.weights, self.first = basis.weights, self.bent(basis.places, basis.weights)
        ends = basis.weights[:, [it for it, name in enumerate(names) if any(part in name for part in ("Head", "Hand", "Fingers", "Tips", "Toe"))]].sum(1)
        body = SimpleNamespace(triangles=basis.triangles, evener=basis.evener)
        now, sure = M.mould(body, him, self.first, 1 - ramp(ends, 0.2, 0.8), far=0.06)
        self.more = now - self.first
        far = np.linalg.norm(self.more, axis=1)[sure > 0.5]
        print(f"his skin lies up to {far.max() / MM:.0f} mm away from the shared one, {far.mean() / MM:.0f} mm in the mean")

    def bent(self, places, weights):
        alone = np.einsum("bij,nbj->nbi", self.turn, places[:, None] - self.own[None]) + self.at[None]
        return (weights[..., None] * alone).sum(1)

    def __call__(self, places, weights, wide=0.03):
        """Where cloth goes: as the skin around it does that hangs on the same bones."""
        now = self.bent(places, weights)
        result = now.copy()
        for at in range(0, len(now), 512):
            some = slice(at, at + 512)
            far = ((now[some, None] - self.first[None]) ** 2).sum(2)
            other = (weights[some] ** 2).sum(1)[:, None] + (self.weights**2).sum(1)[None] - 2 * weights[some] @ self.weights.T
            off = far / (2 * wide**2) + other / (2 * 0.35**2)
            much = np.exp(off.min(1, keepdims=True) - off)
            result[some] += much @ self.more / much.sum(1, keepdims=True)
        return result


def bound(him, places, faces, sleeve):
    """The weights of all bones at cloth: those of the skin below it. Beside the body the closest skin is often that
    of an arm, so sleeves and the rest are searched apart."""
    of_arm = him.held_by("Arm", "Hand")[him.triangles].mean(1) > 0.5
    result = np.zeros((len(places), him.weights.shape[1]))
    for some, which in ((~of_arm, ~sleeve), (of_arm, sleeve)):
        if which.any():
            skin = him.triangles[some]
            found, index = F.closest(BVHTree.FromPolygons(him.places.tolist(), skin.tolist()), places[which], 0.5)
            corners = skin[index]
            share = M.weights_in(found, *(him.places[corners[:, it]] for it in range(3)))
            result[which] = (share[..., None] * him.weights[corners]).sum(1)
    result = F.softened(result, faces, 12, 0.6)
    return result / result.sum(1, keepdims=True)


def closer(him, places, faces):
    """What is worn below, close to his hips. Whatever lies on top of something else there still does."""
    found, index, side = him.near(places, 0.12)
    away = np.einsum("ij,ij->i", places - found, side)
    most = CLOSE + 40 * MM * (1 - ramp(places[:, 1], 0.84, 0.91))
    wanted = np.where(index >= 0, ROOM + (most - ROOM) * np.tanh(np.maximum(away - ROOM, 0) / (most - ROOM)), away)
    return places + side * F.softened(np.minimum(wanted - away, 0), faces, 4, 0.6)[:, None]


def edges_of(faces):
    """The edges that only one face has, as closed lines of places."""
    edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]).tolist()
    there = set(map(tuple, edges))
    ahead, lines = {}, []
    for a, b in edges:
        if (b, a) not in there:
            ahead.setdefault(a, []).append(b)
    while ahead:
        line = [next(iter(ahead))]
        while line:
            if line[-1] not in ahead:
                line.pop()
                continue
            then = ahead[line[-1]].pop()
            if not ahead[line[-1]]:
                del ahead[line[-1]]
            if then in line:
                start = line.index(then)
                lines.append(line[start:])
                del line[start + 1 :]
            else:
                line.append(then)
    return lines


def closed(places, line):
    """Faces that close such a line, beginning where its sides are closest, and how large they are together."""
    line, faces = list(line), []
    while len(line) > 2:
        there = places[line]
        it = int(((np.roll(there, -1, 0) - np.roll(there, 1, 0)) ** 2).sum(1).argmin())
        faces.append((line[(it + 1) % len(line)], line[it], line[it - 1]))
        del line[it]
    faces = np.array(faces)
    return faces, F.areas(places, faces).sum()


def unfolded(places, faces, fixed):
    """Cloth that lies crumpled on itself gets even there. What is `fixed` stays where it is."""
    for _ in range(4):
        flat = np.cross(places[faces[:, 1]] - places[faces[:, 0]], places[faces[:, 2]] - places[faces[:, 0]])
        flat /= np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-12)
        around = F.softened(M.normals_of(places, faces), faces, 6)
        wrong = np.einsum("ij,ij->i", flat, around[faces].mean(1)) < 0
        folds = F.grown(np.isin(np.arange(len(places)), faces[wrong]), faces, 1).astype(float)
        folds[fixed] = 0
        places = places + F.softened(folds, faces, 2)[:, None] * (F.softened(places, faces, 6) - places)
    return places


def sewn(him, places, faces, outer, sleeve):
    """The cloth without what lies crumpled on its inside, and with all slits closed: between the sleeves and the rest
    the garments are cut open. Returns the places, which faces stay, the new ones, and the lines around the openings
    that are left."""
    flat = np.cross(places[faces[:, 1]] - places[faces[:, 0]], places[faces[:, 2]] - places[faces[:, 0]])
    flat /= np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-12)
    outside = BVHTree.FromPolygons(places.tolist(), faces[outer[faces].mean(1) > 0.5].tolist())
    kept = np.ones(len(faces), bool)
    middle = places[faces].mean(1)
    for it in np.flatnonzero(outer[faces].max(1) <= 0.5):
        # Nothing goes that has no other cloth behind it: that would be a hole.
        kept[it] = outside.ray_cast((middle[it] - 0.2 * MM * flat[it]).tolist(), (-flat[it]).tolist(), 15 * MM)[0] is None
    more, openings, slits = [np.empty((0, 3), int)], [], []
    for line in edges_of(faces[kept]):
        long = np.linalg.norm(places[line] - np.roll(places[line], 1, 0), axis=1).sum()
        new, size = closed(places, line)
        arm, inner = (sleeve[line] > 0.5).mean(), abs(places[line, 0].mean()) < 0.1
        if arm >= 0.9:
            least = CUFF
        elif inner and places[line, 1].mean() > 1.4:
            least = NECK
        else:
            # Below his arms, where sleeves and the rest meet, and between his legs there are none.
            least = WIDE if arm > 0.1 or inner else OPENING
        if long > least and size > 0.15 * long**2 / (4 * np.pi):
            openings.append(line)
        else:
            more.append(new)
            slits += line if long > OPENING else []
    more = np.concatenate(more)
    places = unfolded(places, np.concatenate([faces[kept], more]), np.array(sum(openings, []), int))
    if slits:
        # The cloth is torn there, and gets even.
        away = closest(places, places[np.unique(slits)])[0]
        much = (1 - ramp(away, 8 * MM, 30 * MM))[:, None]
        places = places + much * (F.softened(places, np.concatenate([faces[kept], more]), 12) - places)
        found, index, side = him.near(places, 0.05)
        inside = np.maximum(ROOM + THICK - np.einsum("ij,ij->i", places - found, side), 0) * (index >= 0)
        places = places + side * (inside * much[:, 0])[:, None]
    return places, kept, more, openings


def lined(places, faces, sleeve, openings):
    """Which faces get an inner side of their own: all along the openings, into which one can look. Also how far each
    place is from an opening."""
    far, strip = np.full(len(places), 9.0), np.zeros(len(faces), bool)
    for line in openings:
        print(f"  an opening {np.linalg.norm(places[line] - np.roll(places[line], 1, 0), axis=1).sum():.2f} m around at {places[line].mean(0).round(2)}")
        away = closest(places, places[line])[0]
        near = (away < LINING) & ((sleeve > 0.5) == ((sleeve[line] > 0.5).mean() > 0.5))
        far = np.where(near, np.minimum(far, away), far)
        strip |= near[faces].all(1)
    return strip, far


def below(him, cloth, faces, weights, reach=0.10):
    """What a garment does to the skin below it: see `write`."""
    low, high = cloth.min(0) - reach, cloth.max(0) + 0.03
    near = np.flatnonzero(((him.places > low) & (him.places < high)).all(1) & (him.held_by("Hand", "Head") < 0.2))
    tree = BVHTree.FromPolygons(cloth.tolist(), faces.tolist())
    open_ = np.ones(len(him.places))
    open_[near] = light(him.places[near], him.normals[near], [tree])
    covered = open_ < 0.04
    # Beside what one can see there is skin for some centimetres, for when he moves.
    seen = F.grown(~covered & np.isin(np.arange(len(open_)), him.triangles), him.triangles, 5)
    gone = covered & ~seen
    # Where the cloth is thin the skin goes deeper, more and more from the hem on.
    rim = F.grown(open_ > 0.5, him.triangles, 1)
    some = np.flatnonzero(~gone & (open_ < 0.45))
    found, index = F.closest(tree, him.places[some], 0.06)
    gap = np.where(index >= 0, np.linalg.norm(him.places[some] - found, axis=1), 1.0)
    inside = ramp(closest(him.places[some], him.places[np.flatnonzero(rim)])[0], 4 * MM, 20 * MM)
    goes = np.zeros_like(him.places)
    goes[some] = -him.normals[some] * (np.clip(9 * MM - gap, 0, 6 * MM) * inside)[:, None]
    goes = F.softened(goes, him.triangles, 2)
    # There it goes along with the cloth, but not in something as wide as a sleeve.
    share = inside * (1 - ramp(gap, 9 * MM, 16 * MM))
    held = him.weights.copy()
    corners = faces[np.maximum(index, 0)]
    on = M.weights_in(found, *(cloth[corners[:, it]] for it in range(3)))
    held[some] += share[:, None] * ((on[..., None] * weights[corners]).sum(1) - held[some])
    # When he moves cloth slides over the skin, so what it covers at rest only loses a part of its light.
    keeps = 0.55 + 0.45 * F.softened(open_, him.triangles, 3)
    touched = np.flatnonzero(gone | (keeps < 0.99) | (np.linalg.norm(goes, axis=1) > 0.05 * MM))
    return him.exact[touched], goes[touched], keeps[touched], gone[touched], held[touched]


def main():
    cache, large, *names = sys.argv[sys.argv.index("--") + 1 :]
    cuts, him = {it["cut"]: it for it in json.load(open(os.path.join(HERE, "cuts.json")))}, Body()
    basis = Basis(cache, "male")
    way = Way(basis, him)
    for name in names:
        cut = cuts[name]
        path = os.path.join(large, cut["from"])
        it = part(path + ".part")
        # One place for the corners on both sides of a seam in the picture.
        own, first = F.welded(it["places"], 1e-6)
        faces = own[it["corners"]]
        places, normals = it["places"][first].astype(float), it["normals"][first].astype(float)
        weights = np.zeros((len(places), len(M.NAMES)))
        for bone, much in zip(it["bones"][first].T, it["weights"][first].T):
            # Its last bones are those of skirts, which nobody here wears.
            np.add.at(weights, (np.flatnonzero(bone < len(M.NAMES)), bone[bone < len(M.NAMES)]), much[bone < len(M.NAMES)])
        weights /= weights.sum(1, keepdims=True)
        sleeve = weights[:, [i for i, one in enumerate(M.NAMES) if "Arm" in one or "Hand" in one]].sum(1)
        smooth = normals - M.normals_of(places, faces)
        top = cut["sort"] in ("tee", "shirt")
        now, uv, open_ = way(places, weights), it["uv"][it["corners"]], it["openness"][first, 0].astype(float)

        def apart(high, now, faces, uv, smooth, sleeve, open_):
            """Everything with new places where a number passes zero, and without the faces that lie below that."""
            between, of, shares, new = alter.split(now, faces, high)
            now, smooth, sleeve, open_, high = (alter.longer(value, between) for value in (now, smooth, sleeve, open_, high))
            high[-len(between) or len(high) :] = 0
            kept = high[new].sum(1) > 0
            return now, new[kept], np.einsum("fij,fjk->fik", shares[kept], uv[of[kept]]), smooth, sleeve, open_

        if "ends" in cut:
            # Trousers that end above his knees.
            now, faces, uv, smooth, sleeve, open_ = apart(now[:, 1] - cut["ends"], now, faces, uv, smooth, sleeve, open_)
        if "wide" in cut:
            now = alter.widened(him, now, cut.get("ends", 0.08), cut["wide"], cut.get("straight", 0.0))
        if "pockets" in cut:
            now = alter.pocketed(now, M.normals_of(now, faces), cut["pockets"])
        if top:
            hem = np.quantile(now[sleeve < 0.3, 1], 0.01)
            now[:, 1] += (1 - sleeve) * np.clip((FROM - now[:, 1]) / (FROM - hem), 0, 1) * (HEM - hem)
            room = OVER * (1 - ramp(him.places[:, 1], 0.99, 1.05))
            if "slim" in cut:
                # A long shirt that ends higher now would stand off like a skirt.
                found, index, side = him.near(now, 0.2)
                away = np.einsum("ij,ij->i", now - found, side)
                over = np.maximum(away - cut["slim"], 0) * (index >= 0) * (1 - ramp(now[:, 1], 1.00, 1.16)) * (sleeve < 0.5)
                now = now - side * F.softened(0.85 * over, faces, 6, 0.6)[:, None]
        else:
            # The collar of his shoes goes into the legs of long trousers.
            room = 13 * MM * (1 - ramp(him.places[:, 1], 0.115, 0.19))
        now, outer, left = T.fit(him, now, faces, ROOM, THICK, below=room)
        if not top:
            now = closer(him, now, faces)
            kept = now[faces][:, :, 1].max(1) < WAIST
            faces, uv = faces[kept], uv[kept]
        now, kept, more, openings = sewn(him, now, faces, outer, sleeve)
        # How large a metre is in the picture, and what is new lies flat somewhere in it.
        dense = np.sqrt(F.areas(np.pad(uv.reshape(-1, 2), ((0, 0), (0, 1))), np.arange(3 * len(uv)).reshape(-1, 3)).sum() / F.areas(now, faces).sum())
        faces, uv = np.concatenate([faces[kept], more]), np.concatenate([uv[kept], alter.laid(now, more, uv[kept], dense)])
        flat, edge, layer = now, np.zeros(len(now), bool), np.zeros(len(faces), int)
        if "opens" in cut:
            (between, of, shares), flat, now, faces, edge = alter.opened(him, now, faces, outer, sleeve, cut["opens"])
            uv, layer = np.einsum("fij,fjk->fik", shares, uv[of]), layer[of]
            twice = lambda value: np.concatenate([alter.longer(value, between), alter.longer(value, between)[len(value) :]])
            smooth, sleeve, open_, outer = twice(smooth) * ~edge[:, None], twice(sleeve), twice(open_), twice(outer)
            openings = [line for line in edges_of(faces) if np.linalg.norm(now[line] - np.roll(now[line], 1, 0), axis=1).sum() > CUFF]
        # At his waist nobody looks into trousers: every top covers it.
        openings = [line for line in openings if top or now[line, 1].mean() < 0.95]
        if cut.get("over"):
            # Something is worn below the open front, of which only as much is there as one can see.
            low = below_front(cut["over"], now, faces)
            start = len(now)
            faces, layer = np.concatenate([faces, start + low["faces"]]), np.concatenate([layer, np.ones(len(low["faces"]), int)])
            now, flat = np.concatenate([now, low["places"]]), np.concatenate([flat, low["places"]])
            smooth, sleeve = np.concatenate([smooth, 0 * low["places"]]), np.concatenate([sleeve, np.zeros(len(low["places"]))])
            edge = np.concatenate([edge, np.zeros(len(low["places"]), bool)])
            open_ = np.concatenate([open_, np.ones(len(low["places"]))])
            uv = np.concatenate([uv, alter.laid(low["places"], low["faces"], uv, 0.9 * dense)])
        shell = layer == 0
        normals = M.normals_of(now, faces) + smooth
        normals /= np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)
        weights = bound(him, now, faces, sleeve > 0.5)
        found, index, side = him.near(now, 0.2)
        away = np.einsum("ij,ij->i", now - found, side)[np.unique(faces)] / MM
        print(f"{name}: {left} places still inside, from {now[np.unique(faces), 1].min():.3f} to {now[np.unique(faces), 1].max():.3f}, off the skin by {np.percentile(away, [0, 5, 50, 95, 100]).round(1)} mm")
        strip, far = lined(now, faces, sleeve, openings)
        strip &= shell
        tree = BVHTree.FromPolygons(now.tolist(), faces.tolist())
        if "opens" in cut:
            # One looks deeper into an open front, and light comes in there.
            strip |= shell & (closest(now, now[edge])[0][faces].max(1) < 0.13)
            some = np.unique(faces)
            open_[some] = light(now[some], normals[some], [tree, him.tree])
            open_ = F.softened(open_, faces, 2)
        used, inner = F.used(faces[strip][:, [0, 2, 1]], len(now))
        inside = now[used] - normals[used] * (2.2 * MM * ramp(far[used], 0, 8 * MM))[:, None]
        lit = F.softened(light(inside, -normals[used], [BVHTree.FromPolygons(now.tolist(), faces.tolist()), him.tree]), inner, 2)
        about = dict(places=now, flat=flat, normals=normals, faces=faces, uv=uv, layer=layer, open=open_, picture=picture(path + ".png"))
        about.update(lines(now, faces[shell], sleeve, openings, edge))
        folder = os.path.join(ROOT, "assets", "downloads", "wardrobe", "cuts")
        os.makedirs(folder, exist_ok=True)
        np.savez_compressed(os.path.join(folder, f"{name}.npz"), **{key: value.astype("f4") if value.dtype == float else value for key, value in about.items()})
        bare = below(him, now, faces, weights)
        faces, uv = np.concatenate([faces, len(now) + inner]), np.concatenate([uv, uv[strip][:, [0, 2, 1]]])
        now, normals, weights, open_ = np.concatenate([now, inside]), np.concatenate([normals, -normals[used]]), np.concatenate([weights, weights[used]]), np.concatenate([open_, lit])
        # Corners with one place in the picture each.
        key = np.concatenate([faces.reshape(-1, 1), np.round(uv.reshape(-1, 2) * 65536)], 1).astype(np.int64)
        _, one, corner = np.unique(key, axis=0, return_index=True, return_inverse=True)
        who = faces.reshape(-1)[one]
        cloth = ("skin", now[who], normals[who], uv.reshape(-1, 2)[one], open_[who], weights[who], corner.reshape(-1, 3))
        write(name, him.bones, [cloth], bare)


def below_front(name, places, faces):
    """What is worn below an open shirt, `name` being its cut: as much of its front as one sees, and a little more."""
    held = np.load(os.path.join(ROOT, "assets", "downloads", "wardrobe", "cuts", f"{name}.npz"))
    low, normals, own = held["places"].astype(float), held["normals"].astype(float), held["faces"]
    shirt = BVHTree.FromPolygons(places.tolist(), faces.tolist())
    front = low[:, 2] > -0.02

    def until(way, far):
        """How far it is to the shirt from each place of the front."""
        found = np.full(len(low), np.inf)
        for index in np.flatnonzero(front).tolist():
            hit = shirt.ray_cast(low[index], way[index], far)[3]
            found[index] = np.inf if hit is None else hit
        return found

    over = until(normals, 80 * MM)
    # Where the shirt is closer to the skin, this would lie on top of it.
    can = front & np.isinf(until(-normals, 30 * MM))
    seen = F.grown(can & np.isinf(over) & (held["sleeve"] < 0.3), own, 3) & can
    # What goes below the shirt keeps clear of it.
    low -= normals * np.maximum(BELOW - over, 0)[:, None]
    used, own = F.used(own[seen[own].all(1)], len(low))
    return dict(places=low[used], faces=own)


def lines(places, faces, sleeve, openings, edge):
    """How far each place is from the lines that a tailor would sew along: around the neck, the hem, the ends of sleeves
    and legs, the edges of an open front, and where sleeves begin, which is negative on their side."""
    found = {it: [] for it in ("neck", "hem", "cuff", "front")}
    for line in openings:
        line = np.array(line)
        around = np.stack([places[line], np.roll(places[line], -1, 0)], 1)
        fine = np.concatenate([around[:, 0] + share * (around[:, 1] - around[:, 0]) for share in np.linspace(0, 1, 5)[:-1]])
        if (sleeve[line] > 0.5).mean() > 0.5:
            found["cuff"].append(fine)
            continue
        # The edges of an open front, the hem and the neck are one line.
        own = np.tile(edge[line] & np.roll(edge[line], -1), 4)
        found["front"].append(fine[own])
        found["neck"].append(fine[~own & (fine[:, 1] > 1.2)])
        found["hem"].append(fine[~own & (fine[:, 1] <= 1.2)])
    far = {f"to_{it}": closest(places, np.concatenate(ends))[0] if ends and len(np.concatenate(ends)) else np.full(len(places), 9.0) for it, ends in found.items()}
    ends = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    a, b = sleeve[ends[:, 0]] - 0.5, sleeve[ends[:, 1]] - 0.5
    over = a * b < 0
    far["to_arm"] = np.full(len(places), 9.0)
    if over.sum() > 20:
        share = (a[over] / (a[over] - b[over]))[:, None]
        seam = places[ends[over, 0]] + share * (places[ends[over, 1]] - places[ends[over, 0]])
        far["to_arm"] = closest(places, seam)[0] * np.where(sleeve > 0.5, -1, 1)
    return dict(sleeve=sleeve, **far)


def part(path):
    """The lists of a garment that surface.py has written."""
    kinds = dict(places=("<f4", 3), normals=("<f4", 3), uv=("<f4", 2), bones=("u1", 4), weights=("<f4", 4), openness=("<f4", 1), corners=("<u4", 3))
    data = open(path, "rb").read()
    start = 12 + struct.unpack("<I", data[8:12])[0]
    lists = json.loads(data[12:start])["arrays"]
    return {name: np.frombuffer(data, kind, lists[name][1] // np.dtype(kind).itemsize, start + lists[name][0]).reshape(-1, wide) for name, (kind, wide) in kinds.items()}


def picture(path):
    """The picture that a garment came with, from the top down."""
    image = bpy.data.images.load(path)
    image.alpha_mode = "CHANNEL_PACKED"
    pixels = np.empty(len(image.pixels), "f4")
    image.pixels.foreach_get(pixels)
    wide, high = image.size
    return (pixels.reshape(high, wide, 4)[::-1, :, :3] * 255 + 0.5).astype("u1")


if __name__ == "__main__":
    main()
