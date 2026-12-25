"""Finishes what only the people of the story wear: gives it the folds that cast_folds.py has found,
and paints the pictures of its colours and of its folds and seams.

    python cast_cloth.py CACHE OUT m-feather-shirt ...

reads `CACHE/cast/NAME-cut.part` and `NAME-laid.npz` from clothes.py, `NAME-folds.npz` if there is one,
and the fine model that Tripo made, `NAME-model.npz` from cast_thin.py. It writes `OUT/NAME.part`,
`OUT/NAME-colour.png`, whose alpha says how open each place is, and `OUT/NAME-bumps.png`.
"""

import json
import os
import struct
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np
from scipy import ndimage
from scipy.sparse import coo_matrix
from scipy.sparse.csgraph import connected_components, dijkstra
from scipy.spatial import cKDTree

import surface as F
from basis import Basis, bones_of
from cast_paint import GREY, Onto, bumps_of, noise, openness
from cast_folds import Net
from cast_lifts import Thighs, lifted
from cast_print import GROUND, WIDE, feathers
from match import NAMES, normals_of, smooth

SIZE = (2048, 1024)
ORANGE, BLACK, PALE, COAL = np.array([242, 106, 27]), np.array([20, 20, 22]), np.array([146, 182, 216]), np.array([29, 29, 32])
# What is cut out of the same cloth as something else, and only painted and finished on its own.
ALIKE = {"m-rider-jacket-old": "m-rider-jacket"}
# How far down the arm sleeves end whose hems would hang in points, in metres.
HEMS = {"m-feather-shirt": 0.166}
# Whose collar gets a band around its edge.
BOUND = ("m-rider-jacket", "m-rider-jacket-old")
# Which trousers each of them hangs over, and how heavy whoever wears both is, as mix.rs has it.
OVER = {
    "m-feather-shirt": ("m-chinos", 1.0), "m-rider-jacket": ("m-chinos", -0.55), "f-vest-blouse": ("f-linen-trousers", 0.95),
    "m-watchman-shirt": ("m-chinos", -0.45), "m-club-polo": ("m-chinos", 0.75), "m-rider-jacket-old": ("m-jeans", -0.6),
}
# Whose arms are in the sleeves, where wrists would come out through them.
ARMS = {"m-rider-jacket-old": "hands-kadek"}
LETTERS = os.path.join(HERE, "..", "..", "..", "assets", "town", "letters.json")


class Model:
    def __init__(self, held):
        self.places, self.normals = held["places"].astype(float), held["normals"].astype(float)
        self.uv, self.faces, self.picture = held["uv"], held["faces"], held["picture"]


class Part:
    """A garment as clothes.py has cut it."""

    KINDS = {"bones": ("u1", 4), "corners": ("<u4", 3), "openness": ("<f4", 0), "off": ("<f4", 0), "high": ("<f4", 0), "uv": ("<f4", 2), "weights": ("<f4", 4)}

    def __init__(self, path):
        with open(path, "rb") as file:
            data = file.read()
        long = struct.unpack("<I", data[8:12])[0]
        self.header, self.lists = json.loads(data[12 : 12 + long]), {}
        for name, (at, size) in self.header.pop("arrays").items():
            kind, wide = self.KINDS.get(name, ("<f4", 3))
            it = np.frombuffer(data[12 + long + at : 12 + long + at + size], kind)
            self.lists[name] = it.reshape(-1, wide) if wide else it


class Folds:
    """The net that cast_folds.py has hung on somebody: where it was stretched tight around them, and
    where it hangs."""

    # Metres that count as much as if one of two places were on an arm and the other were not.
    ARM = 0.08

    def __init__(self, path):
        held = np.load(path)
        self.build, self.faces = float(held["build"]), held["faces"].astype(int)
        self.places, self.hung = held["places"].astype(float), held["hung"].astype(float)
        self.arms, self.opening = held["arms"].astype(float), held["opening"].astype(float)
        self.normals, self.ways = normals_of(self.places, self.faces), normals_of(self.hung, self.faces)
        self.onto = Onto(self, np.zeros(len(self.places), bool))
        keys = np.concatenate([self.places, self.ARM * self.arms[:, None]], 1)
        self.onto.tree = cKDTree(keys[self.onto.corners])

    def __call__(self, places, arms):
        return self.onto(places, keys=np.concatenate([places, self.ARM * arms[:, None]], 1))

    def of(self, found, values):
        return self.onto.of(found, values.reshape(len(values), -1))

    def ways_of(self, found, values):
        it = self.of(found, values)
        return it / np.maximum(np.linalg.norm(it, axis=1, keepdims=True), 1e-9)


def turned(ways, start, end):
    """Some directions after the shortest turn that takes `start` to `end`."""
    axis, c = np.cross(start, end), np.einsum("ij,ij->i", start, end)[:, None]
    along = np.einsum("ij,ij->i", axis, ways)[:, None]
    return ways * c + np.cross(axis, ways) + axis * along / np.maximum(1.0 + c, 0.05)


def around_of(places):
    """How long a closed line through some places is."""
    return np.linalg.norm(places - np.roll(places, -1, 0), axis=1).sum()


def rims_of(corners):
    """Where cloth ends: closed lines, each as the numbers of its places in the order in which the
    faces go around."""
    faces = corners.reshape(-1, 3)
    faces = faces[(faces != np.roll(faces, 1, 1)).all(1)]
    edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    known = set(map(tuple, edges.tolist()))
    after = {}
    for start, end in known:
        if (end, start) not in known:
            after.setdefault(start, []).append(end)
    rims = []
    while after:
        begin = next(iter(after))
        line, seen, at = [begin], {begin: 0}, begin
        while at in after:
            to = after[at].pop()
            if not after[at]:
                del after[at]
            if to in seen:
                # Lines that touch each other are cut apart there.
                rims.append(np.array(line[seen[to] :]))
                for gone in line[seen[to] + 1 :]:
                    del seen[gone]
                line = line[: seen[to] + 1]
            else:
                seen[to] = len(line)
                line.append(to)
            at = to
    return [it for it in rims if len(it) > 2]


def spanned(places):
    """The triangles of the smallest skin over a closed line."""
    count = len(places)
    area = lambda a, b, c: np.linalg.norm(np.cross(places[b] - places[a], places[c] - places[a]))
    cost, best = np.zeros((count, count)), np.zeros((count, count), int)
    for wide in range(2, count):
        for a in range(count - wide):
            c = a + wide
            choices = [cost[a, b] + cost[b, c] + area(a, b, c) for b in range(a + 1, c)]
            cost[a, c], best[a, c] = min(choices), a + 1 + int(np.argmin(choices))
    result, left = [], [(0, count - 1)]
    while left:
        a, c = left.pop()
        if c - a > 1:
            b = best[a, c]
            result.append([a, b, c])
            left += [(a, b), (b, c)]
    return np.array(result)


def evenly(places, push, way):
    """How far some places move, and which way: all that lies on top of each other there goes as far."""
    apart, beside = cKDTree(places).query(places, k=200, distance_upper_bound=0.030, workers=2)
    there = beside < len(places)
    beside = np.where(there, beside, 0)
    most = np.where(there & (apart < 0.014), push[beside], 0.0).max(1)
    share = np.where(there, np.exp(-((apart / 0.015) ** 2)), 0.0)
    push = (share * most[beside]).sum(1) / share.sum(1)
    way = np.einsum("nk,nkx->nx", share, way[beside])
    return push, way / np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)


class Cloth:
    """A garment on its way into the game."""

    def __init__(self, cache, out, name):
        self.name, self.out = name, out
        cut = ALIKE.get(name, name)
        self.part = Part(os.path.join(cache, "cast", f"{cut}-cut.part"))
        self.part.header["name"] = name
        self.basis = Basis(cache, self.part.header["sex"])
        self.model = Model(np.load(os.path.join(cache, "cast", f"{cut}-model.npz")))
        held = np.load(os.path.join(cache, "cast", f"{cut}-laid.npz"))
        self.uv, self.tri, self.sides = held["uv"].astype(float), held["places"].astype(float), held["normals"].astype(float)
        if "mirrored" in held:
            # Both sides are the same one. What belongs to both lies in the middle.
            _, same = np.unique(np.round(held["rest"].reshape(-1, 3) * 20000).astype(np.int64), axis=0, return_inverse=True)
            same, other = same.reshape(-1), np.repeat(held["mirrored"], 3)
            both = np.minimum(np.bincount(same, other), np.bincount(same, ~other)) > 0
            self.tri.reshape(-1, 3)[both[same], 0] = 0.0
        face, share = F.drawn(self.uv, SIZE)
        self.known = known = face >= 0
        own, s = face[known], share[known]
        self.own = own
        self.share = much = np.concatenate([1.0 - s.sum(1, keepdims=True), s], 1)
        self.at = np.einsum("nk,nkx->nx", much, self.tri[own])
        n = np.einsum("nk,nkx->nx", much, self.sides[own])
        self.side = n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-9)
        # What faces the same way is looked for, as cloth has two sides that are close together.
        onto = Onto(self.model, np.zeros(len(self.model.places), bool))
        facing = 0.02
        onto.tree = cKDTree(np.concatenate([onto.scan.places[onto.corners], facing * onto.scan.normals[onto.corners]], 1))
        found = onto(self.at, keys=np.concatenate([self.at, facing * self.side], 1))
        self.light = F.Picture(self.model.picture).at(onto.of(found, self.model.uv).astype(np.float32), np.ones(len(self.at))).astype(float)
        fine = onto.of(found, self.model.normals)
        fine /= np.maximum(np.linalg.norm(fine, axis=1, keepdims=True), 1e-9)
        self.bumps = bumps_of(self.tri, self.uv, own, self.side, fine, smooth(0.012, 0.005, found[2]))
        if "mirrored" in held:
            # What comes from its other side is where it is seen, for all that follows.
            aside = np.where(held["mirrored"][own], -1.0, 1.0)
            self.at[:, 0] *= aside
            self.side[:, 0] *= aside
        # Seen from in front and from behind.
        self.is_back = self.side[:, 2] < 0.0
        self.shade = np.ones(len(self.at))
        self.inner, self.collar = np.zeros(len(self.at), bool), np.zeros(len(self.at), bool)
        path = os.path.join(cache, "cast", f"{cut}-folds.npz")
        if os.path.exists(path):
            self.hang(Folds(path))
        else:
            lists = self.part.lists
            weight = OVER[name][1] * lists["heavier"].astype(float)
            lists["places"] = (self.over(lists["places"] + weight, self.of_arms()) - weight).astype(np.float32)
        if name in ARMS:
            self.sleeved()

    def on(self, values):
        """What each pixel has of a list for the corners of its triangles."""
        corners = values[self.part.lists["corners"][self.own]].astype(float)
        return np.einsum("nk,nk...->n...", self.share, corners)

    def of_arms(self):
        """How far each corner goes along with an arm."""
        lists = self.part.lists
        return (np.isin(lists["bones"], bones_of("Arm", "Hand", "Fingers", "Tips")) * lists["weights"]).sum(1).astype(float)

    def over(self, worn, arms):
        """The same, outside of the trousers that it hangs over, and there it moves as they do. Else thighs
        would come out through it with each step."""
        name, build = OVER[self.name]
        lists, below = self.part.lists, Part(os.path.join(self.out, f"{name}.part")).lists
        dense = lambda it: np.stack([np.where(it["bones"] == bone, it["weights"], 0.0).sum(1) for bone in range(max(lists["bones"].max(), below["bones"].max()) + 1)], 1)
        trousers = below["places"] + build * below["heavier"].astype(float)
        top = np.quantile(trousers[:, 1], 0.995)
        rows = np.flatnonzero((worn[:, 1] < top + 0.06) & (arms < 0.3))
        far, near = cKDTree(trousers).query(worn[rows], k=12, workers=2)
        much = 1.0 / (far**2 + 1e-5)
        much /= much.sum(1, keepdims=True)
        mean = lambda it: np.einsum("nk,nkx->nx", much, it[near].astype(float))
        way = mean(below["normals"])
        way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)
        high = worn[rows, 1]
        push = np.maximum(0.010 - np.einsum("ij,ij->i", worn[rows] - mean(trousers), way), 0.0)
        push *= smooth(top + 0.04, top + 0.01, high) * (far[:, 0] < 0.08)
        push, way = evenly(worn[rows], push, way)
        result = worn.copy()
        result[rows] += push[:, None] * way
        weights = dense(lists)
        along = smooth(top + 0.05, top - 0.03, high)[:, None]
        weights[rows] += along * (mean(dense(below)) - weights[rows])
        seen = trousers[:, 1] < np.quantile(worn[arms < 0.3, 1], 0.03) + 0.02
        thighs = Thighs(self.basis.joints, trousers[seen], below["normals"][seen].astype(float), dense(below)[seen])
        low = rows[result[rows, 1] < top + 0.03]
        weights[low] = lifted(result[low], weights[low], thighs, top)
        lists["bones"], lists["weights"] = F.four(weights)
        print(f"{self.name}: up to {1000 * push.max():.0f} mm further out over {name}", flush=True)
        return result

    def sleeved(self, least=0.0035):
        """Lets its sleeves lie outside of the arms of whoever wears it."""
        lists, build = self.part.lists, OVER[self.name][1]
        arm = Part(os.path.join(self.out, f"{ARMS[self.name]}.part")).lists
        weight, skin = build * lists["heavier"].astype(float), arm["places"] + build * arm["heavier"].astype(float)
        worn, rows = lists["places"] + weight, np.flatnonzero(self.of_arms() > 0.5)
        far, near = cKDTree(skin).query(worn[rows], k=8, workers=2)
        much = 1.0 / (far**2 + 1e-6)
        much /= much.sum(1, keepdims=True)
        mean = lambda it: np.einsum("nk,nkx->nx", much, it[near].astype(float))
        way = mean(arm["normals"])
        way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)
        push = np.maximum(least - np.einsum("ij,ij->i", worn[rows] - mean(skin), way), 0.0) * (far[:, 0] < 0.012)
        push, way = evenly(worn[rows], push, way)
        worn[rows] += push[:, None] * way
        lists["places"] = (worn - weight).astype(np.float32)
        print(f"{self.name}: up to {1000 * push.max():.0f} mm further out over the arms", flush=True)

    def hang(self, folds):
        """Hangs it where the net hangs. What stands out from it stays: buttons, collar, seams."""
        lists, arms = self.part.lists, self.of_arms()
        weight = folds.build * lists["heavier"].astype(float)
        worn, sides = self.hemmed(lists["places"] + weight, arms), lists["normals"].astype(float)
        found = folds(worn, arms)
        flat, out = folds.of(found, folds.places), folds.ways_of(found, folds.normals)
        off = worn - flat
        high = np.einsum("ij,ij->i", off, out)
        # How it lies compared to all that is around it, and how much of that is no fold of its own.
        tree = cKDTree(np.concatenate([worn, 0.05 * arms[:, None]], 1))
        near = tree.query(np.concatenate([worn, 0.05 * arms[:, None]], 1), k=160, distance_upper_bound=0.032, workers=2)[1]
        there = near < len(worn)
        near = np.where(there, near, 0)
        mean = lambda it, much: (it[near] * much[..., None]).sum(1) / np.maximum(much.sum(1), 1e-9)[:, None]
        middle = mean(high[:, None], there.astype(float))[:, 0]
        opening = folds.of(found, folds.opening)[:, 0]
        buttoned = smooth(0.050, 0.030, np.abs(worn[:, 0])) * (worn[:, 2] > 0.02) * (arms < 0.3)
        firm = np.maximum(buttoned, smooth(0.085, 0.060, opening))
        stays = smooth(0.048, 0.014, opening)
        same, first = F.welded(lists["places"])
        faces = same[lists["corners"].astype(int)]
        if self.name in COLLARS:
            # A collar is stiff, and lies there as it does.
            collar = collar_of(worn, same, lists["corners"].astype(int), out, *COLLARS[self.name])
            self.collar = collar[self.own]
            stays[np.unique(lists["corners"][collar])] = 1.0
        aside = off - high[:, None] * out
        aside *= smooth(0.0015, 0.004, np.linalg.norm(aside, axis=1))[:, None]
        way = folds.ways_of(found, folds.ways)
        rises = 0.0015 + (0.35 + 0.65 * firm) * (high - middle)
        hung = folds.of(found, folds.hung) + rises[:, None] * way + turned(aside, out, way)
        worn_now = hung + stays[:, None] * (worn - hung)
        worn_now = self.over(worn_now, arms)
        # Corners at one place stay there.
        count = np.bincount(same)[:, None]
        worn_now = (np.stack([np.bincount(same, worn_now[:, it]) for it in range(3)], 1) / count)[same]
        normals = normals_of(worn_now[first], faces)[same]
        self.fold_bumps(folds, worn, sides, arms, out, firm, stays, worn_now, normals, near, there)
        print(f"{self.name}: hung {1000 * np.linalg.norm(worn_now - worn, axis=1).mean():.0f} mm away on average", flush=True)
        lists["places"], lists["normals"] = (worn_now - weight).astype(np.float32), normals.astype(np.float32)
        lists["openness"] = np.ones_like(lists["openness"])
        self.inner = np.einsum("ij,ij->i", self.on(sides), self.on(out)) < 0.0

    def hemmed(self, places, arms):
        """The same with sleeves that end evenly all around the arm."""
        if self.name not in HEMS:
            return places
        arm, result = Net.arm_of(self.basis), places.copy()
        across = np.cross(arm.way, [0.0, 0.0, 1.0])
        across /= np.linalg.norm(across)
        ways = np.radians(np.arange(-180, 180, 10))
        for side in ([1.0, 1.0, 1.0], [-1.0, 1.0, 1.0]):
            own = np.flatnonzero((arms > 0.35) & (places[:, 0] * side[0] > 0.0))
            off = places[own] * side - arm.shoulder
            down, turn = off @ arm.way, np.arctan2(off @ np.cross(across, arm.way), off @ across)
            near = lambda it: np.abs((turn - it + np.pi) % (2.0 * np.pi) - np.pi) < np.radians(9.0)
            ends = np.array([down[near(it)].max() for it in ways])
            ends = np.interp(turn, np.append(ways, np.pi), np.append(ends, ends[0]))
            much = np.clip((down - 0.030) / (ends - 0.030), 0.0, 1.0) * smooth(0.35, 0.65, arms[own])
            result[own] += (much * (HEMS[self.name] - ends))[:, None] * arm.way * side
        return result

    def fold_bumps(self, folds, worn, sides, arms, out, firm, stays, worn_now, normals, near, there):
        """How the finest folds and what Tripo has drawn stand out from the coarse cloth, and how much
        light gets into them."""
        lists = self.part.lists
        tri = worn[lists["corners"]]
        unit = lambda it: it / np.maximum(np.linalg.norm(it, axis=1, keepdims=True), 1e-9)
        at, side = self.on(worn), unit(self.on(sides))
        fine = bumped(tri, self.uv, self.own, side, self.bumps)
        found = folds(at, self.on(arms))
        flat, way = folds.ways_of(found, folds.normals), folds.ways_of(found, folds.ways)
        # The slope that it has on the whole gives way to that of the net.
        facing = np.einsum("ij,ij->i", sides, out)
        slope = sides / np.maximum(facing, 0.3)[:, None] - out
        alike = there * (facing[near] > 0.3)
        whole = (slope[near] * alike[..., None]).sum(1) / np.maximum(alike.sum(1), 1)[:, None]
        up = np.einsum("ij,ij->i", fine, flat)
        inner = up < 0.25
        own = fine / np.maximum(up, 0.25)[:, None] - flat - self.on(whole)
        firm, stays = self.on(firm)[:, None], self.on(stays)[:, None]
        good = unit(np.where(inner[:, None], turned(fine, flat, way), turned(unit(flat + (0.35 + 0.65 * firm) * own), flat, way)))
        good = unit(good + stays * (fine - good))
        now = unit(self.on(normals))
        self.bumps = bumps_of(worn_now[lists["corners"]], self.uv, self.own, now, good, 1.0, steep=(0.0, 0.2))
        # From every second pixel in each direction, as shade is soft.
        rows, columns = np.nonzero(self.known)
        some = (rows % 2 == 0) & (columns % 2 == 0)
        body = self.basis.places + folds.build * self.basis.heavier
        things, corners = np.concatenate([worn_now, body]), np.concatenate([lists["corners"].astype(int), self.basis.triangles + len(worn_now)])
        middle = worn_now.mean(0)
        place = self.on(worn_now)
        seen = openness(place[some], unit(0.5 * now + 0.5 * good)[some], things, corners, middle, 0.48, size=320, ways=64, start=0.002)
        seen = mended(place[some], seen, now[some], way[some])
        picture = np.zeros((self.known.shape[0] // 2, self.known.shape[1] // 2, 1))
        there = np.zeros(picture.shape[:2], bool)
        picture[rows[some] // 2, columns[some] // 2, 0], there[rows[some] // 2, columns[some] // 2] = seen, True
        picture = F.filled(picture, there)[..., 0]
        self.shade = ndimage.map_coordinates(picture, [0.5 * rows, 0.5 * columns], order=1, mode="nearest")
        self.worn, self.arms, self.now, self.hung = at, self.on(arms), now, worn_now

    def tilt(self, rows, ways, much):
        """Lets some pixels in front face another way, with z straight ahead out of the cloth."""
        out = self.now[rows]
        right = np.cross([0.0, 1.0, 0.0], out)
        right /= np.maximum(np.linalg.norm(right, axis=1, keepdims=True), 1e-9)
        up = np.cross(out, right)
        goal = ways[:, :1] * right + ways[:, 1:2] * up + ways[:, 2:] * out
        goal /= np.linalg.norm(goal, axis=1, keepdims=True)
        bumps = bumps_of(self.hung[self.part.lists["corners"]], self.uv, self.own[rows], out, goal, 1.0, steep=(0.0, 0.2))
        self.bumps[rows] += much[:, None] * (bumps - self.bumps[rows])

    def save(self, out):
        colours, relief = np.zeros((*self.known.shape, 4)), np.zeros((*self.known.shape, 2))
        colours[self.known, :3], colours[self.known, 3], relief[self.known] = np.clip(self.light, 0.0, 1.0), self.shade, self.bumps
        colours = F.filled(colours, self.known)
        F.save(os.path.join(out, f"{self.name}-colour.png"), np.concatenate([F.shown(colours[..., :3]), 255.0 * np.clip(colours[..., 3:], 0.0, 1.0)], 2))
        F.write(os.path.join(out, f"{self.name}.part"), self.part.header, self.part.lists)
        relief = F.filled(relief, self.known)
        flat = np.zeros((*self.known.shape, 1))
        F.save(os.path.join(out, f"{self.name}-bumps.png"), np.concatenate([127.5 + 127.5 * np.clip(relief, -1.0, 1.0), flat], 2))

    def around(self, values, wide):
        """The mean of some values, one for each pixel, over so many pixels of the picture."""
        plane = np.zeros(self.known.shape)
        plane[self.known] = values
        some = ndimage.gaussian_filter(self.known.astype(float), wide)
        return (ndimage.gaussian_filter(plane, wide) / np.maximum(some, 1e-6))[self.known]

    def patched(self, longest=0.24):
        """Closes small holes. Each gets a patch of the plain cloth that lies closest to it."""
        lists = self.part.lists
        places, corners, arms = lists["places"].astype(float), lists["corners"].astype(int), self.of_arms()
        same, first = F.welded(places, 1e-4)
        rims = [it for it in rims_of(same[corners]) if 0.015 < around_of(places[first[it]]) < longest and np.ptp(arms[first[it]]) < 0.5]
        if not rims:
            return
        tone, at, plain = np.cbrt(np.maximum(self.light, 0.0)), self.on(places), np.zeros(self.known.shape, bool)
        wide = np.sqrt(self.known.sum() / F.areas(places, corners).sum())
        height, width = self.known.shape
        rows, columns = np.nonzero(self.known)
        more, count = {name: [] for name in lists if len(lists[name]) == len(places)}, len(places)
        faces = []
        for rim in rims:
            own = first[rim]
            middle = places[own].mean(0)
            _, _, ways = np.linalg.svd(places[own] - middle)
            flat = (places[own] - middle) @ ways[:2].T * wide
            reach = np.linalg.norm(flat, axis=1).max() + 2.0
            # Cloth that looks the same as around the hole, and how many pixels there are on each side of it.
            beside = cKDTree(places[own]).query(at, distance_upper_bound=0.015, workers=2)[0] < 0.015
            plain[self.known] = np.abs(tone - np.median(tone[beside], 0)).max(1) < 0.10
            room = ndimage.distance_transform_edt(plain)[self.known]
            enough = min(reach, np.quantile(room, 0.98))
            spot = np.where(room >= enough, np.linalg.norm(at - middle, axis=1), np.inf).argmin()
            flat = flat * enough / reach + [columns[spot] + 0.5, rows[spot] + 0.5]
            for name in more:
                more[name].append(lists[name][own])
            more["uv"][-1] = (flat / [width, height]).astype(np.float32)
            faces.append(spanned(places[own])[:, ::-1] + count)
            count += len(own)
        for name, it in more.items():
            lists[name] = np.concatenate([lists[name], *it])
        lists["corners"] = np.concatenate([lists["corners"], *faces]).astype(np.uint32)
        print(f"{self.name}: {len(rims)} small holes closed", flush=True)

    def bound(self, front=(14.0, 7.0), deep=0.018):
        """Binds the edge of a stand-up collar in black: where the lining was taken out, it is torn. The
        band ends so many degrees to the left and the right of the middle, beside the zip."""
        lists = self.part.lists
        weight = OVER[self.name][1] * lists["heavier"].astype(float)
        worn, corners = lists["places"] + weight, lists["corners"].astype(int)
        shares = np.array([[i, j, 8 - i - j] for i in range(9) for j in range(9 - i)]) / 8.0
        high = np.quantile(worn[:, 1], 0.998)
        its = np.einsum("sk,fkx->fsx", shares, worn[corners[(worn[corners][:, :, 1] > high - 0.10).all(1)]]).reshape(-1, 3)
        its = its[(its[:, 1] > high - 0.055) & (np.abs(its[:, 0]) < 0.10)]
        behind = 0.5 * (its[:, 2].min() + its[:, 2].max())
        # How high it goes on each side, and how far out it lies there: more so further down.
        ways, step = np.arange(0, 360, 4), 4.0
        turn, far = np.degrees(np.arctan2(its[:, 0], its[:, 2] - behind)) % 360, np.hypot(its[:, 0], its[:, 2] - behind)
        near = [np.abs((turn - way + 180) % 360 - 180) < 0.75 * step for way in ways]
        evenly = lambda it: ndimage.gaussian_filter1d(it, 2.5, mode="wrap")
        top = np.array([np.quantile(its[it, 1], 0.995) for it in near])
        top = evenly(ndimage.maximum_filter1d(top, 5, mode="wrap"))
        out = []
        for way, it in enumerate(near):
            rows = np.flatnonzero(it)
            levels = top[way] - np.array([0.008, 0.013, 0.018, 0.023, 0.028])
            most = [np.quantile(far[rows][np.abs(its[rows, 1] - level) < 0.003], 0.97) if (np.abs(its[rows, 1] - level) < 0.003).any() else np.nan for level in levels]
            there = np.isfinite(most)
            out.append(np.polyfit(levels[there] - top[way], np.array(most)[there], 1) if there.sum() > 2 else [0.0, np.nan])
        slope, radius = np.array(out).T
        there = np.isfinite(radius)
        slope, radius = (evenly(np.interp(ways, ways[there], it[there], period=360)) for it in (np.clip(slope, -1.0, 0.4), radius))
        # All that would come out through the band goes behind it.
        rows = np.flatnonzero((worn[:, 1] > high - 0.06) & (np.abs(worn[:, 0]) < 0.11) & (self.of_arms() < 0.3))
        turn, far = np.degrees(np.arctan2(worn[rows, 0], worn[rows, 2] - behind)) % 360, np.hypot(worn[rows, 0], worn[rows, 2] - behind)
        beside = (turn > front[0] - 2) & (turn < 362 - front[1])
        rows, turn, far = rows[beside], turn[beside], far[beside]
        of = lambda it: np.interp(turn, np.append(ways, 360), np.append(it, it[0]))
        under = of(top) - worn[rows, 1]
        most = of(radius) - of(slope) * under - 0.0012 + 0.3 * np.maximum(under - deep + 0.002, 0.0)
        worn[rows] = (worn[rows] - [0.0, 0.0, behind]) * np.column_stack([np.minimum(most / far, 1.0), np.ones(len(rows)), np.minimum(most / far, 1.0)]) + [0.0, 0.0, behind]
        worn[rows, 1] = np.minimum(worn[rows, 1], of(top) - 0.001)
        lists["places"] = (worn - weight).astype(np.float32)
        # A band that is folded over the edge.
        line = np.radians(np.linspace(front[0], 360 - front[1], 84))
        at = lambda it: np.interp(np.degrees(line), np.append(ways, 360), np.append(it, it[0]))
        shape = np.array([[0.0016, -deep], [0.0024, -0.6 * deep], [0.0024, -0.003], [0.0008, 0.0008], [-0.0036, 0.0008], [-0.0054, -0.003], [-0.0060, -deep]])
        spread = at(radius)[:, None] + at(slope)[:, None] * shape[:, 1] + shape[:, 0]
        places = np.stack([np.sin(line)[:, None] * spread, at(top)[:, None] + shape[:, 1], behind + np.cos(line)[:, None] * spread], 2).reshape(-1, 3)
        wide = len(shape)
        row, side = (it.ravel() for it in np.meshgrid(np.arange(len(line) - 1), np.arange(wide - 1), indexing="ij"))
        a, b = row * wide + side, row * wide + side + 1
        faces = np.concatenate([np.stack([a, b, a + wide], 1), np.stack([b, b + wide, a + wide], 1)])
        ends = np.array([[0, it, it + 1] for it in range(1, wide - 1)])
        faces = np.concatenate([faces, ends[:, ::-1], ends + (len(line) - 1) * wide])
        normals = normals_of(places, faces)
        outward = places - [0.0, 0.0, behind]
        if np.einsum("ij,ij->i", normals, outward)[np.arange(len(places)) % wide < 2].mean() < 0.0:
            faces, normals = faces[:, ::-1], -normals
        # It moves like the collar, and is as black as the darkest large piece of cloth.
        far, near = cKDTree(worn).query(places, k=8)
        much = 1.0 / (far + 0.002) ** 2
        much /= much.sum(1, keepdims=True)
        dense = np.stack([np.where(lists["bones"] == bone, lists["weights"], 0.0).sum(1) for bone in range(lists["bones"].max() + 1)], 1)
        mean = lambda it: np.einsum("nk,nk...->n...", much, it[near].astype(float))
        bones, weights = F.four(mean(dense))
        dark = np.zeros(self.known.shape, bool)
        dark[self.known] = np.cbrt(self.light @ GREY) < 0.30
        room = ndimage.distance_transform_edt(dark)
        spot = np.array(np.unravel_index(room.argmax(), room.shape))[::-1]
        uv = spot + 0.5 + 2.0 * np.stack([np.arange(len(places)) // wide % 2, np.arange(len(places)) % wide - 3.0], 1)
        own = dict(
            places=places - OVER[self.name][1] * mean(lists["heavier"]), normals=normals, uv=uv / self.known.shape[::-1], bones=bones, weights=weights,
            openness=np.where(np.arange(len(places)) % wide < 5, 0.9, 0.4), heavier=mean(lists["heavier"]), off=mean(lists["off"]),
        )
        count = len(lists["places"])
        for name, it in own.items():
            lists[name] = np.concatenate([lists[name], it.astype(lists[name].dtype)])
        lists["corners"] = np.concatenate([lists["corners"], faces + count]).astype(np.uint32)
        print(f"{self.name}: a band of {len(faces)} triangles around its collar, {100 * at(radius).mean():.1f} cm wide, up to {high:.2f} m, black for {room.max():.0f} pixels", flush=True)

    def drawn_flat(self, wide=2200, reach=0.55):
        """The colours of the model as one sees them from in front, `reach` to each side."""
        faces = self.model.faces[(self.model.normals[self.model.faces][:, :, 2] > 0.05).all(1)]
        corners = self.model.places[faces]
        order = np.argsort(corners[:, :, 2].mean(1))
        faces, corners = faces[order], corners[order]
        flat = np.stack([corners[:, :, 0] / (2 * reach) + 0.5, 0.5 - corners[:, :, 1] / (2 * reach)], 2)
        # Those further ahead are drawn over the others.
        face, share = F.drawn(flat, (wide, wide))
        known = face >= 0
        s = share[known]
        much = np.concatenate([1.0 - s.sum(1, keepdims=True), s], 1)
        uv = np.einsum("nk,nkx->nx", much, self.model.uv[faces[face[known]]])
        result = np.zeros((wide, wide, 3))
        result[known] = F.Picture(self.model.picture).at(uv.astype(np.float32), np.ones(len(uv)))
        return result, wide / (2 * reach)

    def tinted(self, where, goal):
        """Gives the most common colour of some pixels the one it should have, with all its shades."""
        own = np.median(self.light[where], 0)
        goal = F.linear(np.array([goal], np.float32))[0]
        light = self.light[where] * (goal / np.maximum(own, 1e-4))
        # What was a little paler than the rest would turn violet.
        self.light[where] = np.minimum(light, 3.0 * light.max(1, keepdims=True) * goal / goal.max())

    def written(self, text, hand, size, middle, back, colour, soft=0.0011):
        """Prints a line of text on it. `middle` is where its middle lies, as seen from in front."""
        with open(LETTERS) as file:
            letters = json.load(file)[hand]
        triangles, along = [], 0.0
        for it in text:
            own = letters[it]
            places = np.array(own["places"], float).reshape(-1, 2) * 0.001
            triangles.append(places[np.array(own["faces"], int).reshape(-1, 3)] + [along, 0.0])
            along += own["wide"] * 0.001
        triangles = np.concatenate(triangles) - [0.5 * along, 0.35]
        # As a picture of its own first, with 160 pixels to its size.
        fine, edge = 160, 0.4
        wide, high = int((along + 2 * edge) * fine), int((1.4 + 2 * edge) * fine)
        flat = np.stack([(triangles[..., 0] + 0.5 * along + edge) * fine / wide, (high / fine / 2 - triangles[..., 1]) * fine / high], 2)
        # Between two triangles there may be a gap.
        ink = ndimage.binary_closing(F.drawn(flat, (wide, high))[0] >= 0, iterations=2).astype(float)
        ink = ndimage.gaussian_filter(ink, max(soft / size * fine * 0.5, 0.6))
        # From behind one reads the other way.
        x = (self.at[:, 0] - middle[0]) * (-1.0 if back else 1.0) / size
        y = (self.at[:, 1] - middle[1]) / size
        # In a crease the cloth may even face the other way.
        faces, lies = (it[:, 2] * (-1.0 if back else 1.0) for it in (self.side, self.at))
        near = (np.abs(x) < 0.5 * along + 0.2) & (np.abs(y) < 0.7) & ((faces > 0.1) | (faces > -0.5) & (lies > 0.0))
        spots = np.stack([high / 2 - y[near] * fine, wide / 2 + x[near] * fine])
        much = np.zeros(len(self.at))
        much[near] = ndimage.map_coordinates(ink, spots, order=1)
        colour = F.linear(np.array([colour], np.float32))[0]
        shade = np.clip((self.light @ GREY) / max(np.median((self.light @ GREY)[near]), 1e-4), 0.6, 1.4)
        self.light += much[:, None] * (colour * shade[:, None] - self.light)
        # Print fills the weave.
        self.bumps *= (1.0 - 0.25 * much)[:, None]


def mended(places, seen, ways, out):
    """Cloth from Tripo has cracks a few pixels wide. What is dark in the middle of light cloth,
    and no deeper than that, is one of those and becomes a soft line; folds are wider. `ways` are
    those that places face, and `out` leads away from the body."""
    outer, seen = np.flatnonzero(np.einsum("ij,ij->i", ways, out) > 0.3)[::3], seen.copy()
    dark = np.flatnonzero(seen < 0.62)
    near = cKDTree(places[outer]).query(places[dark], k=60, distance_upper_bound=0.0065, workers=2)[1]
    there = near < len(outer)
    near, many = np.where(there, near, 0), np.maximum(there.sum(1), 1)
    around = np.nanquantile(np.where(there, seen[outer][near], np.nan)[many >= 12], 0.70, axis=1)
    middle = np.einsum("nk,nkx->nx", there / many[:, None], places[outer][near])
    high = np.einsum("ij,ij->i", places[dark] - middle, out[dark])[many >= 12]
    dark = dark[many >= 12]
    seen[dark] += smooth(-0.0022, -0.0012, high) * np.maximum(0.80 * around - seen[dark], 0.0)
    return seen


def collar_of(places, same, corners, out, on_it, beside, low):
    """Which triangles belong to a collar and its lapels: those that are closer to the spots on it
    than to those beside it, along the cloth and with a detour for each bend. Spots with only x and
    y lie in front."""
    tri = places[corners]
    side = np.cross(tri[:, 1] - tri[:, 0], tri[:, 2] - tri[:, 0])
    side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-12)
    middle = tri.mean(1)
    seen = np.einsum("ij,ij->i", side, out[corners].mean(1)) > 0.3
    edges = np.sort(np.concatenate([same[corners][:, [it, (it + 1) % 3]] for it in range(3)]), 1)
    own = np.tile(np.arange(len(corners)), 3)
    order = np.lexsort((edges[:, 1], edges[:, 0]))
    edges, own = edges[order], own[order]
    pair = (edges[1:] == edges[:-1]).all(1)
    a, b = own[:-1][pair], own[1:][pair]
    cost = np.linalg.norm(middle[a] - middle[b], axis=1) + 0.12 * (1.0 - np.einsum("ij,ij->i", side[a], side[b])) + 1e-6
    ways = coo_matrix((cost, (a, b)), shape=(len(corners), len(corners))).tocsr()

    def nearest(spots):
        result = []
        for spot in spots:
            rows = np.nonzero(seen & (middle[:, 2] > 0.02) if len(spot) == 2 else seen)[0]
            far = np.linalg.norm(middle[rows][:, : len(spot)] - spot, axis=1)
            result.append(rows[(far - 0.08 * middle[rows, 2] * (len(spot) == 2)).argmin()])
        return result

    first, second = nearest(on_it), nearest(beside)
    source = dijkstra(ways, directed=False, indices=first + second, min_only=True, return_predecessors=True)[2]
    result = np.isin(source, first) & (middle[:, 1] > low)
    # Spots of less than a hundred triangles are mistakes.
    alike = result[a] == result[b]
    count, piece = connected_components(coo_matrix((np.ones(alike.sum()), (a[alike], b[alike])), shape=(len(corners), len(corners))), directed=False)
    return result ^ (np.bincount(piece, minlength=count)[piece] < 100)


def bumped(tri, flat, own, n, bump):
    """Which way a surface faces that a picture of bumps lies on: what bumps_of does, the other way."""
    e1, e2 = (tri[:, it] - tri[:, 0] for it in (1, 2))
    d1, d2 = (flat[:, it] - flat[:, 0] for it in (1, 2))
    a, b = np.cross(e2[own], n), np.cross(n, e1[own])
    right, down = a * d1[own, :1] + b * d2[own, :1], a * d1[own, 1:] + b * d2[own, 1:]
    turn = np.sign(np.einsum("ij,ij->i", np.cross(e1, e2)[own], n))
    scale = turn / np.sqrt(np.maximum(np.maximum((right**2).sum(1), (down**2).sum(1)), 1e-30))
    up = np.sqrt(np.maximum(1.0 - (bump**2).sum(1), 0.0))
    result = n * up[:, None] + (right * bump[:, :1] + down * bump[:, 1:]) * scale[:, None]
    return result / np.maximum(np.linalg.norm(result, axis=1, keepdims=True), 1e-9)


def around(places, middle, wide, deep):
    """How far around an oval some places are from its front, in metres, and as an angle."""
    turns = np.linspace(-np.pi, np.pi, 721)
    steps = np.hypot(wide * np.cos(turns), deep * np.sin(turns))
    long = np.concatenate([[0.0], np.cumsum(0.5 * (steps[1:] + steps[:-1]) * np.diff(turns))])
    turn = np.arctan2(places[:, 0] / wide, (places[:, 2] - middle) / deep)
    return np.interp(turn, turns, long - long[360]), turn


# Where a collar and its lapels are, what lies right beside them, and how low they reach.
COLLARS = {
    "m-feather-shirt": (
        [(0.095, 1.455, 0.09), (-0.095, 1.455, 0.09), (0.1, 1.47, 0.04), (-0.1, 1.47, 0.04), (0.0, 1.525, -0.06), (0.06, 1.515, -0.05), (-0.06, 1.515, -0.05),
         (0.085, 1.495, 0.0), (-0.085, 1.495, 0.0), (-0.079, 1.407), (-0.060, 1.386), (-0.043, 1.360), (-0.028, 1.337), (-0.015, 1.313), (-0.009, 1.288),
         (0.089, 1.407), (0.072, 1.381), (0.055, 1.356), (0.038, 1.326), (0.023, 1.301), (0.011, 1.271)],
        [(0.17, 1.44, 0.02), (-0.17, 1.44, 0.02), (0.15, 1.47, -0.02), (-0.15, 1.47, -0.02), (0.0, 1.47, -0.08), (0.08, 1.46, -0.08), (-0.08, 1.46, -0.08),
         (0.12, 1.485, -0.03), (-0.12, 1.485, -0.03), (0.14, 1.38, 0.1), (-0.14, 1.38, 0.1), (0.03, 1.15, 0.18), (-0.03, 1.15, 0.18), (-0.094, 1.403),
         (-0.074, 1.369), (-0.055, 1.343), (-0.034, 1.320), (-0.023, 1.301), (-0.013, 1.275), (-0.106, 1.420), (0.102, 1.394), (0.085, 1.369), (0.068, 1.343),
         (0.051, 1.318), (0.034, 1.292), (0.021, 1.271), (0.096, 1.432), (0.017, 1.211), (0.009, 1.228), (0.043, 1.211), (0.0, 1.169)],
        1.234,
    ),
}


def buttoned(it, x, heights, wide, colour):
    """Sews buttons with a rim and four holes on it. What Tripo made of its own ones goes flat."""
    front = (it.worn[:, 2] > 0.02) & ~it.inner & ~it.collar
    plain = front & (np.abs(it.worn[:, 0] - x) < 0.013)
    it.bumps[plain] *= 0.35
    for y in heights:
        off = (it.worn[:, :2] - [x, y]) / (0.5 * wide)
        near = np.nonzero(front & (np.hypot(*off.T) < 1.6))[0]
        off = off[near]
        far = np.hypot(*off.T)
        holes = np.hypot(np.abs(off[:, 0]) - 0.19, np.abs(off[:, 1]) - 0.19)
        much = smooth(1.04, 0.94, far)[:, None]
        tone = 0.62 + 0.5 * smooth(0.60, 0.80, far) - 0.55 * smooth(0.13, 0.08, holes)
        shade = 1.0 - 0.45 * smooth(1.35, 1.02, far)
        it.light[near] = it.light[near] * shade[:, None] * (1.0 - much) + much * tone[:, None] * F.linear(np.array([colour], np.float32))[0]
        # Its rim is round on both sides.
        slope = 0.75 * smooth(0.86, 1.0, far) * smooth(1.12, 1.0, far) - 0.5 * smooth(0.55, 0.65, far) * smooth(0.80, 0.70, far)
        way = off / np.maximum(far, 1e-3)[:, None]
        n = np.stack([way[:, 0] * slope, way[:, 1] * slope, np.ones(len(near))], 1)
        it.tilt(near, n, much[:, 0])


def feather_shirt(it):
    """Cut out of printed silk like any shirt: a front that goes on over the buttons, a back, two
    sleeves and a collar, each out of another place of the print."""
    silk, at = feathers(), it.worn
    u, turn = around(at, 0.02, 0.215, 0.165)
    back = np.abs(turn) > 0.5 * np.pi
    half = around(np.array([[0.0, 0.0, -1.0]]), 0.02, 0.215, 0.165)[0][0]
    u, v = np.where(back, u - np.sign(u) * abs(half) + 0.37, u + 0.02), at[:, 1] + 0.21 * back
    # Sleeves are cut across, and hang down along the arm.
    arm = Net.arm_of(it.basis)
    is_arm, side = it.arms > 0.5, np.where(at[:, 0] > 0.0, 1.0, -1.0)
    off = at * np.stack([side, np.ones_like(side), np.ones_like(side)], 1) - arm.shoulder
    out = np.cross(arm.way, [0.0, 0.0, 1.0])
    out /= np.linalg.norm(out)
    turn = np.arctan2(off @ np.cross(out, arm.way), off @ out)
    u, v = np.where(is_arm, 0.088 * turn * side + 0.13 * side, u), np.where(is_arm, -off @ arm.way + 0.23, v)
    u, v = np.where(it.collar, u + 0.29, u), np.where(it.collar, v + 0.17, v)
    spots = np.stack([v, u]) / WIDE * len(silk) - 0.5
    light = np.stack([ndimage.map_coordinates(silk[..., k], spots, order=1, mode="grid-wrap") for k in range(3)], 1)
    # Between the collar and the right sleeve one would see no more of a feather than a scrap.
    light[~is_arm & ~back & ~it.collar & (at[:, 0] < -0.098) & (at[:, 1] > 1.40)] = F.linear(np.array([GROUND], np.float32))[0]
    # The wrong side of the silk is paler, and its print only shows through.
    plain = 0.75 * F.linear(np.array([(38, 66, 56)], np.float32))[0]
    light = np.where(it.inner[:, None], plain + 0.22 * (light - plain), light)
    it.light = light
    buttoned(it, 0.003, (1.2165, 1.160, 1.103, 1.052, 1.002, 0.950), 0.0115, (74, 52, 34))


def rider_jacket(it):
    level = np.cbrt(it.light @ GREY)
    orange = (it.light[:, 0] > 2.2 * it.light[:, 2]) & (level > 0.35)
    silver = np.median(it.light[(level > 0.80) & (it.light[:, 0] < 1.3 * it.light[:, 2])], 0)
    # Where orange and silver had run into each other, and where violet light lay on it.
    red, green, blue = np.maximum(it.light, 1e-4).T
    mixed = smooth(1.15, 1.6, red / blue) * (red < 2.4 * blue)
    violet = smooth(1.03, 1.10, np.minimum(red, blue) / green)
    much = np.maximum(mixed, violet) * smooth(0.30, 0.40, level)
    it.tinted(orange, ORANGE)
    tone = it.light @ GREY
    plain = F.linear(np.array([ORANGE], np.float32))[0] * np.clip(tone / np.median(tone[orange]), 0.45, 1.2)[:, None]
    # The edges of the bands were frayed there.
    band = it.around(((red < 1.3 * blue) & (level > 0.55) & (much < 0.5)).astype(float), 1.6)
    it.light += much[:, None] * (plain - it.light)
    edge = smooth(0.03, 0.08, band) * smooth(0.97, 0.92, band) * smooth(0.30, 0.40, level)
    it.light += edge[:, None] * (plain + smooth(0.42, 0.58, band)[:, None] * (silver - plain) - it.light)
    # The band that throws light back goes on around its back.
    x, off = it.at[:, 0], np.abs(it.at[:, 1] - 0.187 + 0.66 * it.at[:, 0] ** 2)
    around = smooth(0.249, 0.246, np.abs(x)) * it.is_back
    much = smooth(0.0168, 0.0158, off) * around
    shade = np.clip((it.light @ GREY) / max(np.median((it.light @ GREY)[much > 0.5]), 1e-4), 0.75, 1.15)
    it.light += much[:, None] * (silver * shade[:, None] - it.light)
    it.light *= (1.0 - 0.45 * smooth(0.0011, 0.0003, np.abs(off - 0.0160)) * around)[:, None]
    it.bumps *= (1.0 - 0.5 * much)[:, None]
    it.written("RydeGo", "heavy", 0.085, (0.0, 0.112), True, BLACK)
    it.written("RydeGo", "heavy", 0.034, (0.125, 0.135), False, BLACK)


def old_rider_jacket(it):
    """The same after years in the traffic: bleached where the sun falls on it, dark where hands and dust
    get at it, with the mud of a wet road up its back and what was wiped off on it."""
    rider_jacket(it)
    it.part.header["shines"] = 0.25
    x, y, _ = it.at.T
    arms, up = it.on(it.of_arms()), it.side[:, 1]
    trunk, hem = smooth(0.6, 0.4, arms), np.quantile(it.at[it.on(it.of_arms()) < 0.3, 1], 0.004)
    cloudy = lambda fine, seed: noise(it.at * fine, seed)
    rough = 0.55 * cloudy(9.0, 31) + 0.45 * cloudy(38.0, 32)
    bright = it.light @ GREY
    pale = it.light * 0.74 + 0.26 * bright[:, None] * np.array([1.30, 1.12, 0.52])
    much = 0.75 * smooth(0.10, 0.75, up + 0.5 * (rough - 0.5)) * smooth(hem + 0.35, hem + 0.75, y)
    it.light += much[:, None] * (pale - it.light)
    # All over it lies a little dust. More of it is at the hem, at the ends of the sleeves and beside the zip.
    ends = smooth(0.13, 0.0, y - hem + 0.10 * (rough - 0.5)) * trunk
    zip_ = smooth(0.075, 0.020, np.abs(x) + 0.05 * (rough - 0.5)) * ~it.is_back * trunk * 0.6
    sleeves = smooth(0.0, -0.22, y + 0.12 * (rough - 0.5)) * (1.0 - trunk) * 0.7
    dust = np.clip(0.10 + 0.22 * smooth(0.45, 0.75, rough) + 0.55 * np.maximum(np.maximum(ends, zip_), sleeves) * (0.55 + 0.9 * rough), 0.0, 0.8)
    dirt = bright[:, None] * np.array([0.66, 0.47, 0.24]) + 0.008
    it.light += dust[:, None] * (dirt - it.light) * 0.62
    # A wheel throws mud up in drops, fewer the higher they fly.
    fly = it.is_back * trunk * smooth(0.15, 0.03, np.abs(x + 0.01)) * smooth(hem + 0.62, hem + 0.05, y)
    drops = smooth(0.0, 0.05, cloudy(120.0, 33) - (0.93 - 0.17 * fly)) * (fly > 0.02)
    # Oil from a chain, and what was wiped off beside a pocket.
    stains = np.zeros(len(x))
    for a, b, wide, high, back in ((-0.165, -0.315, 0.050, 0.075, False), (-0.150, -0.235, 0.022, 0.035, False), (0.170, -0.365, 0.040, 0.030, True)):
        far = np.hypot((x - a) / wide, (y - b) / high) + 0.9 * (cloudy(30.0, 34) - 0.5) + 0.5 * (cloudy(90.0, 35) - 0.5)
        stains = np.maximum(stains, smooth(1.05, 0.55, far) * trunk * (it.is_back == back) * (0.55 + 0.45 * cloudy(50.0, 36)))
    much = np.clip(np.maximum(0.62 * drops, 0.72 * stains), 0.0, 1.0)
    it.light += much[:, None] * (np.array([0.050, 0.034, 0.022]) - it.light)


def vest_blouse(it):
    level = np.cbrt(it.light @ GREY)
    blue = it.light[:, 2] / np.maximum(it.light[:, 0], 1e-4)
    cream = np.median(it.light[(level > 0.6) & (blue > 0.45)], 0)
    it.tinted((blue < 0.10) & (level > 0.35), ORANGE)
    # The vest had thrown orange light into the sleeves.
    much = smooth(0.10, 0.16, blue) * smooth(0.46, 0.40, blue) * smooth(0.35, 0.45, level)
    plain = cream * ((it.light @ GREY) / (cream @ GREY))[:, None]
    it.light += much[:, None] * (plain - it.light)
    # Its inside, which one sees behind the neck.
    inside = (it.side[:, 2] > 0.2) & (it.at[:, 2] < 0.0) & (it.at[:, 1] > 0.30) & (np.abs(it.at[:, 0]) < 0.14) & (level > 0.30)
    it.light[inside] = 0.7 * F.linear(np.array([ORANGE], np.float32))[0] * ((it.light[inside] @ GREY) / np.median(it.light[inside] @ GREY))[:, None]
    # Its hem is ragged in the model. It goes around evenly, but for the front, which is open.
    x, y, z = it.at.T
    turn = np.arctan2(x, z)
    ways = np.radians(np.arange(-180, 181, 4))
    orange = it.light[:, 2] < 0.10 * it.light[:, 0]
    low, there = np.zeros(len(ways)), np.zeros(len(ways), bool)
    for index, way in enumerate(ways):
        near = np.flatnonzero(np.abs((turn - way + np.pi) % (2.0 * np.pi) - np.pi) < np.radians(6.0))
        near = near[(y[near] < -0.33) & (it.light[near, 0] > 0.3)]
        if orange[near].sum() > 50:
            low[index] = np.quantile(y[near][orange[near]], 0.02)
            around = near[(y[near] > low[index] + 0.004) & (y[near] < low[index] + 0.030)]
            there[index] = orange[around].mean() > 0.6
    some = ndimage.gaussian_filter1d(there.astype(float), 1.5, mode="wrap")
    low = ndimage.gaussian_filter1d(np.where(there, low, 0.0), 1.5, mode="wrap") / np.maximum(some, 1e-6)
    hem, of_vest = np.interp(turn, ways, low), np.interp(turn, ways, there.astype(float)) > 0.99
    light_ones = it.light[:, 0] > 0.3
    above = of_vest & light_ones & ~orange & (y > hem) & (y < hem + 0.040)
    below = of_vest & orange & (y < hem)
    cloth = F.linear(np.array([ORANGE], np.float32))[0]
    it.light[above] = cloth * np.clip((it.light[above] @ GREY) / (cream @ GREY), 0.75, 1.05)[:, None]
    it.light[below] = cream * np.clip((it.light[below] @ GREY) / (cloth @ GREY), 0.75, 1.0)[:, None]
    it.written("RydeGo", "heavy", 0.080, (0.0, 0.170), True, BLACK)
    it.written("RydeGo", "heavy", 0.034, (0.155, 0.205), False, BLACK)


def watchman_shirt(it):
    """It came in a strong blue. All that isn't its buttons is as pale as uniforms are, with the
    shades that it had."""
    cloth = smooth(1.25, 1.7, it.light[:, 2] / np.maximum(it.light[:, 0], 1e-4))
    tone = it.light @ GREY
    tone = np.clip(tone / np.median(tone[cloth > 0.5]), 0.5, 1.3)
    it.light += cloth[:, None] * (F.linear(np.array([PALE], np.float32))[0] * tone[:, None] - it.light)


def club_polo(it):
    """All black, also its buttons and the edge of its collar, which were white: one only just
    sees them."""
    tone = it.light @ GREY
    tone = np.clip((tone / np.median(tone)) ** 0.25, 0.75, 1.5)
    it.light = F.linear(np.array([COAL], np.float32))[0] * tone[:, None]


WORK = {
    "m-feather-shirt": feather_shirt, "m-rider-jacket": rider_jacket, "f-vest-blouse": vest_blouse, "m-watchman-shirt": watchman_shirt,
    "m-club-polo": club_polo, "m-rider-jacket-old": old_rider_jacket,
}


def main():
    cache, out, names = sys.argv[1], sys.argv[2], sys.argv[3:]
    for name in names:
        it = Cloth(cache, out, name)
        print(f"{name}: {it.known.mean():.2f} of the picture used, {len(it.tri)} triangles, colour {F.shown(np.median(it.light, 0)).round().tolist()}", flush=True)
        if name in WORK:
            WORK[name](it)
        it.patched()
        if name in BOUND:
            it.bound()
        it.save(out)


if __name__ == "__main__":
    main()
