"""Puts the clothes from Tripo onto the shared bodies: finds how large each is and where it
hangs, bends sleeves to the arms, widens skirts around both legs, and then moves whatever
is inside of the body, or of clothes below, out of there.

    Blender -b --factory-startup -P scripts/character/npcs/fit.py -- CACHE below m-jeans ...

writes `CACHE/fitted/NAME.npz`. What is worn below has to be done before tops are.
Lengths are in shares of how tall the people from Tripo are, 1.75 m.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import match as M
import models
import surface as F
from basis import Basis, bones_of
from match import TALL, smooth

BAND = 0.004

# Where garments of each kind begin and end: heights of their top and their hem. `focus`
# leaves the free part of a skirt out when their place is searched.
KINDS = dict(
    top=dict(tries=[(0.36, 0.86), (0.40, 0.87)]),
    long=dict(tries=[(0.38, 0.86), (0.42, 0.87)], sleeves=True),
    trousers=dict(tries=[(0.54, 0.585), (0.52, 0.60)], aim=0.006, floor=0.025),
    shorts=dict(tries=[(0.28, 0.59), (0.31, 0.60), (0.26, 0.58)]),
    dress_long=dict(spans=[(0.83, 0.05), (0.80, 0.08)], floor=0.03, skirt=True, focus=0.5),
    dress_knee=dict(spans=[(0.84, 0.27), (0.83, 0.33)], skirt=True, focus=0.45),
    dress_short=dict(spans=[(0.82, 0.36), (0.80, 0.40)], skirt=True, focus=0.4),
    suit_long=dict(spans=[(0.81, 0.05), (0.83, 0.04)], floor=0.03),
    robe_long=dict(spans=[(0.86, 0.05), (0.85, 0.08)], floor=0.03, sleeves=True, skirt=True, focus=0.45),
    dress_modest=dict(spans=[(0.86, 0.05), (0.85, 0.08)], floor=0.03, sleeves=True, skirt=True, focus=0.5),
    woman_top=dict(spans=[(0.84, 0.48), (0.84, 0.52)], sleeves=True),
    crop_top=dict(spans=[(0.81, 0.62), (0.80, 0.58)], aim=0.006),
    woman_trousers=dict(spans=[(0.60, 0.05), (0.62, 0.04)], aim=0.006, floor=0.03),
    woman_shorts=dict(spans=[(0.61, 0.44), (0.60, 0.42)], aim=0.007),
    skirt=dict(spans=[(0.62, 0.22), (0.61, 0.18)], skirt=True, focus=0.6, aim=0.006),
    kaftan=dict(spans=[(0.86, 0.40), (0.85, 0.36)], focus=0.5),
    swim=dict(spans=[(0.80, 0.44), (0.81, 0.45)], aim=0.003, deep=(0.8, 1.3), thin=True),
    swim_top=dict(tries=[(0.36, 0.80), (0.32, 0.79)], aim=0.003, deep=(0.8, 1.3), thin=True),
    swim_bottom=dict(tries=[(0.36, 0.57), (0.40, 0.58)], aim=0.003, deep=(0.8, 1.3), thin=True),
)

BELOW = {
    "m-chinos": "trousers", "m-jeans": "trousers", "m-joggers": "trousers", "m-cargo-shorts": "shorts", "m-board-shorts": "shorts",
    "f-jeans-dark": "woman_trousers", "f-linen-trousers": "woman_trousers", "f-denim-shorts": "woman_shorts", "f-midi-skirt": "skirt",
}
TOPS = {
    "m-shirt-long": "long", "m-linen-shirt": "long", "m-raglan": "long", "m-denim-shirt": "long",
    "m-batik-shirt": "top", "m-football-jersey": "top", "m-hawaiian-shirt": "top", "m-plaid-shirt": "top", "m-polo": "top", "m-tank-top": "top",
    "m-tee-crew": "top", "m-tee-oversized": "top", "m-tee-striped": "top", "m-tee-sunset": "top", "m-tee-vneck": "top",
    "f-tee-fitted": "woman_top", "f-blouse": "woman_top", "f-shirt-sleeveless": "woman_top", "f-crop-top": "crop_top",
    # What only the people of the story wear.
    "m-feather-shirt": "top", "m-rider-jacket": "long", "f-vest-blouse": "woman_top", "m-watchman-shirt": "top", "m-club-polo": "top",
}
WHOLE = {
    "f-maxi-dress": "dress_long", "f-jumpsuit": "suit_long", "f-kebaya-sarong": "robe_long", "f-modest-dress": "dress_modest",
    "f-mini-dress": "dress_short", "f-kaftan": "kaftan", "f-wrap-dress": "dress_knee", "f-sundress-floral": "dress_knee", "f-ruffle-dress": "dress_knee",
    "f-swimsuit": "swim", "f-bikini-sport:0": "swim_top", "f-bikini-sport:1": "swim_bottom", "f-bikini-tropical:0": "swim_top", "f-bikini-tropical:1": "swim_bottom",
}
KIND = {**BELOW, **TOPS, **WHOLE}
# How much of the arms clothes cover: whatever is further down is not in their way.
LONG = ("m-shirt-long", "m-linen-shirt", "m-raglan", "m-denim-shirt", "m-rider-jacket", "f-kebaya-sarong", "f-modest-dress")
SHORT = ("f-tee-fitted", "f-blouse", "f-vest-blouse", "f-wrap-dress", "f-kaftan") + tuple(it for it, kind in TOPS.items() if kind == "top" and it != "m-tank-top")


def covers(name):
    return "long" if name in LONG else "short" if name in SHORT else "none"


def hangs(name):
    """Whether it is a skirt, or has one."""
    return KINDS[KIND[name]].get("skirt", False)
# Files that hold the same garment twice, side by side: the better one is on the right.
TWICE = ("f-maxi-dress", "f-kebaya-sarong", "f-wrap-dress", "f-jeans-dark")


class Garment:
    """A garment as one surface without seams, standing on the ground around the middle.
    `corner` says which place each corner of the model has."""

    def __init__(self, name, cache):
        file, _, number = name.partition(":")
        model = models.known("outfits", file, os.path.join(cache, "outfits"))
        self.model, self.name = model, name
        own, first = F.welded(model.places)
        faces = own[model.faces]
        faces = faces[(faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 2] != faces[:, 0])]
        whole = np.flatnonzero((own[model.faces][:, 0] != own[model.faces][:, 1]) & (own[model.faces][:, 1] != own[model.faces][:, 2]) & (own[model.faces][:, 2] != own[model.faces][:, 0]))
        places = model.places[first].astype(float)
        if number or file in TWICE:
            piece = F.together(faces, len(places))
            large = [it for it in np.unique(piece) if (piece[faces[:, 0]] == it).sum() > 1200]
            middle = {it: 0.5 * (places[piece == it].min(0) + places[piece == it].max(0)) for it in large}
            # What lies within the reach of a large piece belongs to it, as buttons do.
            axis = 1 if number else 0
            groups = []
            for it in sorted(large, key=lambda it: middle[it][axis] * (-1.0 if number else 1.0)):
                for group in groups:
                    if abs(middle[group[0]][axis] - middle[it][axis]) < (0.10 if number else 0.12):
                        group.append(it)
                        break
                else:
                    groups.append([it])
            wanted = groups[int(number) if number else 0]
            low = np.min([places[piece == it].min(0) for it in wanted], 0) - 0.004
            up = np.max([places[piece == it].max(0) for it in wanted], 0) + 0.004
            mine = np.isin(piece, wanted)
            for it in np.unique(piece):
                if it not in large and (places[piece == it] > low).all() and (places[piece == it] < up).all():
                    mine |= piece == it
            kept = mine[faces[:, 0]]
            faces, whole = faces[kept], whole[kept]
            print(f"{name}: {len(groups)} copies or parts of {[int((np.isin(piece[faces[:, 0]], it)).sum()) for it in groups]} faces")
        inner, self.faces = F.used(faces, len(places))
        places = places[inner]
        low, up = places.min(0), places.max(0)
        self.places = places - [0.5 * (low[0] + up[0]), low[1], 0.5 * (low[2] + up[2])]
        # Which faces of the model these are.
        self.source = whole
        self.tall = np.ptp(self.places[:, 1])


class Skin:
    """The surface of the shared body as the people from Tripo stood, with so much of its
    arms, and with its legs together for skirts."""

    def __init__(self, basis, arms="long", skirt=False):
        from mathutils.bvhtree import BVHTree

        if skirt:
            basis.legs_together()
        self.basis = basis
        self.places = basis.posed(basis.places, basis.weights) / TALL
        self.floor = self.places[:, 1].min()
        self.places[:, 1] -= self.floor
        # Clothes have nothing to do with the head, nor with the inside of the mouth.
        off = {"long": ("Fingers", "Tips"), "short": ("ForeArm", "Hand", "Fingers", "Tips"), "none": ("Arm", "Hand", "Fingers", "Tips")}[arms]
        off = basis.weights[:, bones_of(*off)].sum(1) > (0.75 if arms == "none" else 0.5)
        self.triangles = basis.kept[~off[basis.kept].all(1)]
        self.tree = BVHTree.FromPolygons(self.places.tolist(), self.triangles.tolist())
        flat = np.cross(self.places[self.triangles[:, 1]] - self.places[self.triangles[:, 0]], self.places[self.triangles[:, 2]] - self.places[self.triangles[:, 0]])
        self.flat = flat / np.maximum(np.linalg.norm(flat, axis=1, keepdims=True), 1e-12)
        self.normals = M.normals_of(self.places, self.triangles)
        arms = basis.weights[:, bones_of("Arm", "Hand", "Fingers", "Tips")].sum(1)
        self.arm = arms

    def near(self, places, far):
        found, index = F.closest(self.tree, places, far)
        return found, index, np.where(index[:, None] >= 0, self.flat[index], 0.0)


def place(skin, garment, tries, deep=(0.85, 1.3), stretch=(0.9, 1.12), aim=0.010, floor=None, focus=0.0):
    """How large a garment is, how deep and how high it is stretched, and where it hangs."""
    top = garment.places[:, 1].max()
    chosen = garment.places[garment.places[:, 1] >= focus * top]
    chosen = chosen[:: max(len(chosen) // 900, 1)]

    def cost(q):
        s, dz, dy, oz, oy, ox = q
        at = np.stack([chosen[:, 0] * s + ox, chosen[:, 1] * s * dy + oy, chosen[:, 2] * s * dz + oz], 1)
        found, index, side = skin.near(at, 0.2)
        gap = at - found
        far = np.minimum(np.linalg.norm(gap, axis=1), 0.04)
        inside = np.einsum("ij,ij->i", gap, side) < 0.0
        off = np.where(index < 0, 0.0016, np.where(inside, 6.0 * far**2, (far - aim) ** 2)).mean()
        off += 0.002 * ((dz - 1.02) ** 2 + (dy - 1.0) ** 2)
        if floor is not None and oy < floor:
            off += 0.5 * (floor - oy) ** 2
        return off

    def search(q):
        best, step = cost(q), np.array([0.03, 0.06, 0.04, 0.012, 0.03, 0.008])
        for _ in range(70):
            moved = False
            for j in range(6):
                for sign in (1.0, -1.0):
                    t = q.copy()
                    t[j] += sign * step[j]
                    if j == 1 and not deep[0] <= t[1] <= deep[1] or j == 2 and not stretch[0] <= t[2] <= stretch[1]:
                        continue
                    if j == 0:
                        t[4] -= sign * step[0] * top * t[2]
                    now = cost(t)
                    if now < best:
                        best, q, moved = now, t, True
                        break
            if not moved:
                step *= 0.5
                if step[0] < 0.0012:
                    break
        return best, q

    found = [search(np.array([s, 1.02, 1.0, -0.012, y - top * s, 0.0])) for s, y in tries]
    return min(found, key=lambda it: it[0])


def bands(places, low, high):
    """Points by their height, as lists of where they are from above."""
    result = {}
    kept = places[(places[:, 1] >= low) & (places[:, 1] <= high)]
    key = np.round(kept[:, 1] / BAND).astype(int)
    for it in np.unique(key):
        result[it] = kept[key == it][:, [0, 2]]
    return result


def arm_at(points, sign):
    """Where the arm of one side is in such a slice: behind the widest gap."""
    if points is None:
        return None
    x = np.sort(points[:, 0] * sign)
    x = x[x > 0.035]
    if len(x) < 2:
        return None
    gaps = np.where(x[1:] > 0.06, x[1:] - x[:-1], 0.0)
    best = gaps.argmax()
    if gaps[best] < 0.008:
        return None
    at = 0.5 * (x[best] + x[best + 1])
    arm = points[points[:, 0] * sign > at]
    if len(arm) < 8:
        return None
    middle = lambda it: 0.5 * (it.min() + it.max())
    return at, middle(arm[:, 0] * sign), middle(arm[:, 1])


def sleeves(skin, places, faces):
    """Bends sleeves to where the arms are."""
    move = np.zeros_like(places)
    mine, theirs = bands(places, 0.40, 0.84), bands(skin.places, 0.40, 0.84)
    for sign in (1.0, -1.0):
        rows = []
        for key in sorted(mine, reverse=True):
            own, arm = arm_at(mine[key], sign), arm_at(theirs.get(key), sign)
            if own and arm:
                rows.append((key * BAND, arm[2] - own[2], arm[1] - own[1], own[0]))
        if len(rows) < 4:
            continue
        rows = np.array(rows)
        line = lambda column: np.polynomial.polynomial.Polynomial.fit(rows[:, 0], rows[:, column], 1)
        ahead, out = line(1), line(2)
        top, low, shoulder = rows[0, 0], rows[-1, 0], 0.81
        y, x = places[:, 1], places[:, 0] * sign
        gap = rows[np.abs(rows[:, 0][None] - y[:, None]).argmin(1), 3]
        at = np.clip(y, low, top)
        much = np.where(y <= top + 0.004, x > gap, np.clip((shoulder - y) / (shoulder - top), 0.0, 1.0) * np.clip((x - 0.06) / 0.035, 0.0, 1.0))
        much = np.where((y > shoulder) | (x < 0.05), 0.0, much)
        move[:, 2] += ahead(at) * much
        move[:, 0] += out(at) * much * sign
    return places + F.softened(move, faces, 24, 0.75)


def skirt(skin, places):
    """Widens a skirt until both legs have room in it, by moving all of it out as far as
    it lacks there. Its folds stay as large as they are."""
    ways, room, high = 48, 0.008, 0.52
    low = max(0.02, places[:, 1].min() - 0.01)
    mine, theirs = bands(places, low, high), bands(skin.places[skin.arm < 0.3], low, high)
    turns = np.arange(ways) / ways * 2 * np.pi
    middle, factor = {}, {}
    for key in sorted(mine):
        body = theirs.get(key, np.zeros((0, 2)))
        if len(body) < 10:
            continue
        # Angles count from ahead towards the left.
        z = 0.5 * (body[:, 1].min() + body[:, 1].max())
        middle[key] = z
        support = ((body[:, 1] - z)[:, None] * np.cos(turns) + body[:, 0][:, None] * np.sin(turns)).max(0)
        lean = np.cos(turns[:, None] - turns[None])
        hull = np.where(lean > 0.2, support[None] / np.maximum(lean, 0.2), 9.0).min(1)
        near = np.concatenate([mine[it] for it in range(key - 2, key + 3) if it in mine])
        index = np.round(np.arctan2(near[:, 0], near[:, 1] - z) / (2 * np.pi) * ways).astype(int) % ways
        away = np.hypot(near[:, 0], near[:, 1] - z)
        own = np.zeros(ways)
        for it in range(ways):
            here = np.sort(away[index == it])
            if len(here) > 2:
                own[it] = here[int(len(here) * 0.85)]
        for it in np.flatnonzero(own == 0.0):
            for step in range(1, 6):
                own[it] = max(own[(it + step) % ways], own[(it - step) % ways])
                if own[it]:
                    break
            own[it] = own[it] or 0.05
        factor[key] = np.clip(hull + room - own, 0.0, 0.09)
    keys = sorted(factor)
    if not keys:
        return places
    table = np.array([factor[it] for it in keys])
    edge = np.pad(table, ((2, 2), (0, 0)), mode="edge")
    wide = np.max([np.roll(edge[2 + i : 2 + i + len(keys)], j, 1) for i in range(-2, 3) for j in (-1, 0, 1)], 0)
    for _ in range(12):
        edge = np.pad(wide, ((1, 1), (0, 0)), mode="edge")
        wide = (2.0 * wide + edge[:-2] + edge[2:] + np.roll(wide, 1, 1) + np.roll(wide, -1, 1)) / 6.0
    y = places[:, 1]
    at = np.interp(y / BAND, keys, np.arange(len(keys)))
    first = np.minimum(at.astype(int), len(keys) - 1)
    after, rest = np.minimum(first + 1, len(keys) - 1), at - first
    z = np.array([middle[it] for it in keys])
    z = z[first] * (1 - rest) + z[after] * rest
    turn = np.arctan2(places[:, 0], places[:, 2] - z) / (2 * np.pi) % 1.0 * ways
    a = turn.astype(int) % ways
    s = turn - turn.astype(int)
    read = lambda row: wide[row, a] * (1 - s) + wide[row, (a + 1) % ways] * s
    much = read(first) * (1 - rest) + read(after) * rest
    much = much * np.clip(1.0 - (y - high) / 0.02, 0.0, 1.0)
    much[(y > 0.40) & (np.abs(places[:, 0]) > 0.15)] = 0.0
    way = np.stack([places[:, 0], places[:, 2] - z], 1)
    way *= (much / np.maximum(np.linalg.norm(way, axis=1), 0.02))[:, None]
    result = places.copy()
    result[:, 0] += way[:, 0]
    result[:, 2] += way[:, 1]
    return result


def outside(skin, places, faces):
    """Which corners of a garment are on its outer side: from 0 to 1."""
    normals = M.normals_of(places, faces)
    found, index, side = skin.near(places, 0.3)
    # Away from the skin, as long as the cloth is outside of the body.
    gap = places - found
    far = np.linalg.norm(gap, axis=1, keepdims=True)
    side = np.where((far > 0.004) & (np.einsum("ij,ij->i", gap, side)[:, None] > 0.0), gap / np.maximum(far, 1e-9), side)
    outer = np.where(index < 0, 1.0, np.einsum("ij,ij->i", side, normals) > 0.0).astype(float)
    return F.softened(outer, faces, 2, 0.6)


def fit(skin, places, faces, room=0.003, thick=0.0028, rounds=9, even=14, below=None):
    """Moves cloth out of the body. `below` is how thick other clothes lie on each place of
    the skin. Returns the cloth, and which corners are on its outer side."""
    now = places.copy()
    evener = M.Evener(faces, len(now))
    degree = np.maximum(evener.degree, 1.0)[:, None]
    # Once more when it is known for sure which side is which.
    for _ in range(2):
        outer = outside(skin, now, faces)
        for step in range(rounds):
            found, index, side = skin.near(now, 0.12)
            own = room + thick * outer
            if below is not None:
                own = own + below[skin.triangles[index]].mean(1) * (index >= 0)
            away = np.einsum("ij,ij->i", now - found, side)
            inside = (index >= 0) & (away < own)
            move = np.where(inside[:, None], found + side * own[:, None] - now, 0.0)
            left = int((inside & (away < 0.0)).sum())
            if step < rounds - 1:
                for _ in range(even):
                    around = evener.around(move) / degree
                    move = np.where(np.abs(around) > np.abs(move), around, 0.5 * (around + move))
            now += move
    return now, outside(skin, now, faces), left


def covered(skin, places, faces, outer, reach):
    """How far above each place of the skin the outer side of a garment lies, or -1 where
    there is none."""
    from mathutils.bvhtree import BVHTree

    kept = faces[outer[faces].mean(1) > 0.5]
    tree = BVHTree.FromPolygons(places.tolist(), kept.tolist())
    high = np.full(len(skin.places), -1.0)
    for it in np.unique(skin.triangles):
        start, way = skin.places[it] - 0.004 * skin.normals[it], skin.normals[it]
        # The furthest layer counts, as where a pocket lies on a shirt.
        at, far = start, 0.0
        for _ in range(4):
            hit = tree.ray_cast(at.tolist(), way.tolist(), reach + 0.004 - far)
            if hit[0] is None:
                break
            far += hit[3] + 1e-5
            high[it] = max(far - 0.004, 0.0)
            at = start + way * far
    return high


def main():
    words = sys.argv[sys.argv.index("--") + 1 :]
    cache, names = words[0], words[1:]
    os.makedirs(os.path.join(cache, "fitted"), exist_ok=True)
    skins = {}
    for name in names:
        sex = "male" if name[0] == "m" else "female"
        key = (sex, covers(name), hangs(name))
        if key not in skins:
            skins[key] = Skin(Basis(cache, sex), *key[1:])
        skin = skins[key]
        garment = Garment(name, cache)
        kind = dict(KINDS[KIND[name]])
        tries = kind.get("tries") or [((top - low) / garment.tall, top) for top, low in kind["spans"]]
        off, (s, dz, dy, oz, oy, ox) = place(skin, garment, tries, kind.get("deep", (0.85, 1.3)), aim=kind.get("aim", 0.010), floor=kind.get("floor"), focus=kind.get("focus", 0.0))
        places = garment.places * [s, s * dy, s * dz] + [ox, oy, oz]
        if kind.get("sleeves"):
            places = sleeves(skin, places, garment.faces)
        if kind.get("skirt"):
            places = skirt(skin, places)
        below = None
        if name in TOPS:
            # Room for whatever may be worn below.
            layers = [np.load(os.path.join(cache, "fitted", f"{it}.npz"))["high"] for it in BELOW if it[0] == name[0]]
            below = np.clip(np.max(layers, 0), 0.0, 0.0085)
            below = F.softened(below, skin.triangles, 3)
        thin = kind.get("thin")
        places, outer, left = fit(skin, places, garment.faces, *((0.0015, 0.002) if thin else (0.003, 0.0028)), below=below)
        high = covered(skin, places, garment.faces, outer, 0.028)
        np.savez(os.path.join(cache, "fitted", f"{name}.npz"), places=places, faces=garment.faces, outer=outer, high=high, source=garment.source, floor=skin.floor)
        print(f"{name}: {len(places)} places, size {s:.3f}, deep {dz:.2f}, high {dy:.2f}, off {off:.6f}, from {places[:, 1].max():.3f} to {places[:, 1].min():.3f}, {left} still inside, covers {(high >= 0).sum()} places", flush=True)


if __name__ == "__main__":
    main()
