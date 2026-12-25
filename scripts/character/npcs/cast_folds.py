"""Hangs what the people of the story wear on them as real cloth, so that it gets folds.

    python cast_folds.py CACHE m-feather-shirt ...

reads `CACHE/cast/NAME-cut.part` from clothes.py and writes `CACHE/cast/NAME-folds.npz`: a net around whoever
wears the garment, with where it lies on the garment (`places`) and where the cloth hangs (`hung`).
cast_cloth.py takes the folds over from there.
"""

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np
from scipy import ndimage
from scipy.spatial import ConvexHull, cKDTree

import surface as F
from basis import Basis, bones_of
from cast_paint import read_part
from match import B, NAMES, normals_of, smooth

# How heavy whoever wears it is; how low it is open at the neck; how much wider than the widest part
# of the body the cloth is, and than the arms; how much longer than it needs to be; how easily it bends;
# and how much it stays where it is beside that opening.
CLOTHS = {
    "m-feather-shirt": dict(build=1.0, opening=1.270, around=0.10, arms=0.22, long=0.010, most=0.13, bends=3.0, stays=0.08),
}
# Metres from one place of the net that catches the cloth to the next, and how close it comes.
CELL, SKIN = 0.008, 0.005


def divided(quads, *lists):
    """The same net with four faces for each, and what its new corners have of some lists."""
    count = len(lists[0])
    edges = np.sort(np.stack([quads, np.roll(quads, -1, 1)], 2).reshape(-1, 2), 1)
    pairs, own = np.unique(edges, axis=0, return_inverse=True)
    own = own.reshape(-1, 4) + count
    middle = count + len(pairs) + np.arange(len(quads))
    finer = np.concatenate([np.stack([quads[:, it], own[:, it], middle, own[:, it - 1]], 1) for it in range(4)])
    return (finer, *(np.concatenate([it, it[pairs].mean(1), it[quads].mean(1)]) for it in lists))


def triangles_of(quads):
    return np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])


class Body:
    """How far any place is from the skin of somebody, below nothing inside, and which way is out."""

    def __init__(self, places, triangles, thick):
        low, high = places.min(0) - 0.07, places.max(0) + 0.07
        self.low, self.count = low, np.ceil((high - low) / CELL).astype(int) + 1
        while True:
            long = np.linalg.norm(places[triangles] - places[np.roll(triangles, 1, 1)], axis=2).max(1)
            if (long < 0.012).all():
                break
            # Halved until they are small.
            fine, wide = triangles[long < 0.012], triangles[long >= 0.012]
            edges = np.sort(np.stack([wide, np.roll(wide, -1, 1)], 2).reshape(-1, 2), 1)
            pairs, own = np.unique(edges, axis=0, return_inverse=True)
            own = own.reshape(-1, 3) + len(places)
            places = np.concatenate([places, places[pairs].mean(1)])
            a, b, c = own.T
            triangles = np.concatenate([fine, np.stack([wide[:, 0], a, c], 1), np.stack([a, wide[:, 1], b], 1), np.stack([c, b, wide[:, 2]], 1), own])
        corners = places[triangles]
        middles = corners.mean(1)
        ways = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
        good = np.linalg.norm(ways, axis=1) > 1e-10
        middles, ways = middles[good], ways[good] / np.linalg.norm(ways[good], axis=1, keepdims=True)
        spots = np.stack(np.meshgrid(*(np.arange(it) for it in self.count), indexing="ij"), -1).reshape(-1, 3) * CELL + low
        away, near = cKDTree(middles).query(spots, k=4, distance_upper_bound=0.07, workers=2)
        known = np.isfinite(away)
        near = np.where(known, near, 0)
        off = np.einsum("nkx,nkx->nk", spots[:, None] - middles[near], ways[near])
        # Close to it the plane of what is closest, and further away the way there.
        much = np.where(known, 1.0 / np.maximum(away, 1e-4) ** 2, 0.0)
        flat = (off * much).sum(1) / np.maximum(much.sum(1), 1e-9)
        far = np.where(known[:, 0], np.where(flat < 0.0, -1.0, 1.0) * np.where(away[:, 0] < 0.012, np.abs(flat), np.minimum(away[:, 0], 0.07)), 0.07)
        far -= np.interp(spots[:, 1], thick[0], thick[1])
        self.far = ndimage.gaussian_filter(far.reshape(self.count), 0.6).astype(np.float32)
        self.ways = np.stack(np.gradient(self.far, CELL), -1).astype(np.float32)

    def __call__(self, places):
        at = np.clip((places - self.low) / CELL, 0, self.count - 1.001)
        first = at.astype(int)
        s = (at - first).astype(np.float32)
        far, way = np.zeros(len(places), np.float32), np.zeros((len(places), 3), np.float32)
        for step in range(8):
            corner = np.array([step & 1, step >> 1 & 1, step >> 2 & 1])
            share = np.prod(np.where(corner, s, 1.0 - s), 1)
            i, j, k = (first + corner).T
            far += share * self.far[i, j, k]
            way += share[:, None] * self.ways[i, j, k]
        return far, way / np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-6)


def coloured(pairs, count):
    """Splits pairs into groups in which no corner comes twice."""
    left, used, groups = np.arange(len(pairs)), np.zeros(count, np.int64), []
    luck = np.random.default_rng(1).permutation(len(pairs))
    while len(left):
        both = used[pairs[left, 0]] | used[pairs[left, 1]]
        # The lowest colour that is free at both ends.
        free = ~both
        colour = np.log2((free & -free).astype(float)).round().astype(int)
        order = luck[left]
        best = {}
        key = np.concatenate([pairs[left, 0], pairs[left, 1]]) * 64 + np.tile(colour, 2)
        rank = np.tile(order, 2)
        by = np.lexsort((rank, key))
        first = np.append(True, key[by][1:] != key[by][:-1])
        wins = np.zeros(2 * len(left), bool)
        wins[by[first]] = True
        done = wins[: len(left)] & wins[len(left) :]
        for it in np.unique(colour[done]):
            while len(groups) <= it:
                groups.append([])
            groups[it].append(left[done & (colour == it)])
        mask = np.left_shift(np.int64(1), colour[done])
        np.bitwise_or.at(used, pairs[left[done], 0], mask)
        np.bitwise_or.at(used, pairs[left[done], 1], mask)
        left = left[~done]
        del best
    return [np.concatenate(it) for it in groups if it]


class Net:
    """Squares around the body of somebody, from the hem of a garment to the neck and to the ends of
    its sleeves, stretched so tight that they bridge every hollow."""

    def __init__(self, basis, its):
        self.basis, self.its = basis, its
        body = basis.places + its["build"] * basis.heavier
        belt = basis.joints[NAMES.index("Spine")][1] - 0.045
        self.body = Body(body, basis.triangles, ([belt - 0.02, belt + 0.02], [0.006, 0.0]))
        quads = np.array(B.Base().faces_of("body")[0])
        arms = basis.weights[:, bones_of("Arm", "Hand", "Fingers", "Tips")].sum(1)
        self.__dict__.update(Net.arm_of(basis).__dict__)
        along = self.along(body)
        inside = (body[:, 1] > its["hem"] - 0.03) & ((arms < 0.5) | (along < its["sleeve"] + 0.12)) & (basis.above < 0.0)
        quads = quads[inside[quads].all(1)]
        hold, quads = F.used(quads, len(body))
        quads, places, arms = divided(quads, body[hold], arms[hold])
        kept = (places[:, 1] > its["hem"] - 0.004) & ((arms < 0.5) | (self.along(places) < its["sleeve"]))
        # Open at the neck, as far to each side as it is above the lowest button.
        wide = 0.33 * (places[:, 1] - its["opening"])
        kept &= (np.abs(places[:, 0]) > wide) | (places[:, 2] < basis.neck[2] - 0.01)
        quads = quads[kept[quads].all(1)]
        piece = F.together(triangles_of(quads), len(places))
        quads = quads[piece[quads[:, 0]] == np.bincount(piece[quads[:, 0]]).argmax()]
        hold, quads = F.used(quads, len(places))
        self.made_of(quads, arms[hold])
        self.tight = places[hold]
        self.edge()
        self.tighten()

    @staticmethod
    def arm_of(basis):
        """Only where the left arm of a body is."""
        result = Net.__new__(Net)
        shoulder, elbow = (basis.joints[NAMES.index(it)] for it in ("LeftArm", "LeftForeArm"))
        result.shoulder, result.long = shoulder, np.linalg.norm(elbow - shoulder)
        result.way = (elbow - shoulder) / result.long
        return result

    def made_of(self, quads, arms):
        self.quads, self.tris, self.arms = quads, triangles_of(quads), arms
        edges = np.sort(np.concatenate([quads[:, [it, (it + 1) % 4]] for it in range(4)]), 1)
        self.edges, count = np.unique(edges, axis=0, return_counts=True)
        self.rim = np.zeros(len(arms), bool)
        self.rim[np.unique(self.edges[count == 1])] = True

    def edge(self):
        """Which places are at its hem, at the ends of its sleeves, and at its neck. A hem lies at one
        height, and the end of a sleeve goes straight across the arm."""
        places, its = self.tight, self.its
        self.low = self.rim & (self.arms < 0.5) & (places[:, 1] < its["hem"] + 0.05)
        self.end = self.rim & (self.arms >= 0.5)
        self.top = self.rim & ~self.low & ~self.end
        places[self.low, 1] = its["hem"]
        off = (its["sleeve"] - self.along(places[self.end])) * self.long
        places[self.end] += off[:, None] * self.ways(places[self.end])

    def finer(self, *lists):
        """The same net with four squares for each, and what its places have of some lists."""
        result = Net.__new__(Net)
        result.__dict__.update(self.__dict__)
        quads, tight, arms, *lists = divided(self.quads, self.tight, self.arms, *lists)
        result.made_of(quads, arms)
        result.tight = tight
        result.edge()
        result.tight = np.where(result.rim[:, None], result.tight, F.softened(result.tight, result.tris, 4, 0.5))
        return result, lists

    def ways(self, places):
        """Where the arm points beside which a place is."""
        return np.where(places[:, :1] > 0.0, self.way, self.way * [-1.0, 1.0, 1.0])

    def along(self, places):
        """How far down the upper arm a place is, from the shoulder to the elbow."""
        off = np.concatenate([np.abs(places[:, :1]), places[:, 1:]], 1) - self.shoulder
        return off @ self.way / self.long

    def tighten(self, rounds=500):
        """Pulls it tight around the body."""
        places = self.tight.copy()
        evener = F.Evener(self.tris, len(places))
        degree = np.maximum(evener.degree, 1.0)[:, None]
        a, b = self.edges[self.rim[self.edges].all(1)].T
        a, b = np.concatenate([a, b]), np.concatenate([b, a])
        count = np.bincount(a, minlength=len(places))
        on = self.rim & (count > 1)
        ways = np.zeros_like(places)
        ways[self.low] = [0.0, 1.0, 0.0]
        ways[self.end] = self.ways(places[self.end])
        across = lambda it: it - np.einsum("ij,ij->i", it, ways)[:, None] * ways
        for _ in range(rounds):
            step = evener.around(places) / degree - places
            # Along a rim it only evens out along that.
            beside = np.stack([np.bincount(a, places[b, axis], len(places)) for axis in range(3)], 1)
            step[self.rim] = 0.0
            step[on] = beside[on] / count[on, None] - places[on]
            step[self.top] = 0.0
            places += 0.75 * across(step)
            far, way = self.body(places)
            places += np.maximum(2.0 * SKIN - far, 0.0)[:, None] * across(way)
        self.tight = places

    def roomy(self, middle):
        """How much longer the cloth is than the tight net around the trunk at some heights. It is
        cut straight, as wide everywhere as the widest part of the body needs it."""
        places = self.tight[self.arms < 0.5]
        chest = self.shoulder[1] - 0.085
        heights = np.arange(self.its["hem"] + 0.01, chest, 0.015)
        long = np.array([ConvexHull(places[np.abs(places[:, 1] - it) < 0.012][:, [0, 2]]).area for it in heights])
        wide = np.clip((1.0 + self.its["around"]) * long.max() / long - 1.0, 0.0, self.its.get("most", 0.17))
        return np.interp(middle[:, 1], [*heights, chest + 0.10], [*wide, 0.03])


class Cloth:
    """A net of cloth that hangs on a body."""

    def __init__(self, net, its, held, stays, start):
        self.net = net
        self.stays, self.home = stays[:, None].astype(np.float32), (net.tight + 0.003 * normals_of(net.tight, net.tris)).astype(np.float32)
        self.at, self.was = start.astype(np.float32), start.astype(np.float32)
        tight, quads = net.tight, net.quads
        count = len(tight)
        edges = net.edges
        across = np.unique(np.sort(np.concatenate([quads[:, [0, 2]], quads[:, [1, 3]]]), 1), axis=0)
        # Two edges that go straight on at a corner bend there.
        beside = [[] for _ in range(count)]
        for a, b, c, d in quads.tolist():
            for it, one, two in ((a, b, d), (b, c, a), (c, d, b), (d, a, c)):
                beside[it].append((one, two))
        bends = []
        for it, own in enumerate(beside):
            near = {one for pair in own for one in pair}
            if len(near) != 4 or len(own) != 4:
                continue
            pairs = {frozenset(pair) for pair in own}
            for one in near:
                for two in near:
                    if one < two and frozenset((one, two)) not in pairs:
                        bends.append((one, it, two))
        bends = np.array(bends)
        eased = lambda pairs: np.linalg.norm(tight[pairs[:, 0]] - tight[pairs[:, 1]], axis=1) * self.wider(pairs, its)
        self.groups, self.firm = [], 0
        for pairs, long, soft in (
            (edges, eased(edges), 0.0),
            (across, eased(across), 2e-6),
            (bends[:, [0, 2]], eased(bends[:, [0, 1]]) + eased(bends[:, [1, 2]]), 3e-4 * its["bends"]),
        ):
            for own in coloured(pairs, count):
                a, b = pairs[own].T
                self.groups.append((a, b, long[own].astype(np.float32), soft))
            self.firm = self.firm or len(self.groups)
        self.free = (1.0 - held).astype(np.float32)

    def wider(self, pairs, its):
        """How much longer than on the tight net the cloth is between some corners."""
        tight, arms = self.net.tight, self.net.arms
        middle = tight[pairs].mean(1)
        way = tight[pairs[:, 1]] - tight[pairs[:, 0]]
        way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)
        sleeve = smooth(0.25, 0.75, arms[pairs].mean(1))
        axis = np.where(sleeve[:, None] > 0.5, self.net.ways(middle), [0.0, 1.0, 0.0])
        along = np.einsum("ij,ij->i", way, axis) ** 2
        around = self.net.roomy(middle)
        # Where it is buttoned it is double, and lies flat.
        buttoned = smooth(0.055, 0.020, np.abs(middle[:, 0])) * (middle[:, 2] > 0.02)
        around *= 1.0 - buttoned * (its["opening"] > 0.0)
        around += sleeve * (its["arms"] - around)
        return np.sqrt(along * (1.0 + its["long"]) ** 2 + (1.0 - along) * (1.0 + around) ** 2)

    def hang(self, seconds, steps=720, grows=0.5, rubs=0.35, tell=None):
        """Lets it hang so long. The cloth comes to its width in the first part of that."""
        dt = np.float32(1.0 / steps)
        total = int(seconds * steps)
        for step in range(total):
            much = np.float32(min(1.0, (step + 1) / max(grows * total, 1.0)))
            speed = (self.at - self.was) / dt
            speed *= 0.9985
            fast = np.linalg.norm(speed, axis=1, keepdims=True)
            speed *= np.minimum(1.0, 1.2 / np.maximum(fast, 1e-6))
            self.was = self.at.copy()
            speed[:, 1] -= 9.81 * dt
            self.at = self.at + (dt * self.free)[:, None] * speed
            for a, b, long, soft in self.groups + self.groups[: self.firm]:
                off = self.at[b] - self.at[a]
                now = np.sqrt(np.einsum("ij,ij->i", off, off)) + 1e-9
                wa, wb = self.free[a], self.free[b]
                want = long if much >= 1.0 else long * (0.93 + 0.07 * much)
                pull = (now - want) / (now * (wa + wb + np.float32(soft / dt**2 * 1e-3) + 1e-6))
                self.at[a] += (wa * pull)[:, None] * off
                self.at[b] -= (wb * pull)[:, None] * off
            self.at += self.stays * (self.home - self.at)
            if step % 2 == 0:
                far, way = self.net.body(self.at)
                deep = np.maximum(SKIN - far, 0.0) * self.free
                touching = deep > 0.0
                self.at += deep[:, None] * way
                moved = self.at[touching] - self.was[touching]
                own = way[touching]
                moved -= np.einsum("ij,ij->i", moved, own)[:, None] * own
                self.at[touching] -= rubs * moved
            if tell and step % (total // 4) == total // 4 - 1:
                tell(f"{(step + 1) / steps:.2f} s: moves at {100 * np.linalg.norm(speed, axis=1).mean():.1f} cm/s")
        return self


def ends(net_of, garment, build):
    """Where the hem of a garment is, in metres, and the ends of its sleeves, as a share of the arm."""
    places = garment["places"].astype(float) + build * garment["heavier"]
    order, much = garment["bones"], garment["weights"]
    arm = (np.isin(order, bones_of("Arm", "Hand", "Fingers", "Tips")) * much).sum(1)
    along = net_of(places)
    return float(np.quantile(places[arm < 0.3, 1], 0.03)), float(np.quantile(along[arm > 0.7], 0.95))


def main():
    cache, names = sys.argv[1], sys.argv[2:]
    for name in names:
        began = time.perf_counter()
        its = {**CLOTHS[name], **{key: float(value) for key, value in (it.split("=") for it in os.environ.get("CLOTH", "").split())}}
        tell = lambda text: print(f"{name}: {text}, after {time.perf_counter() - began:.0f} s", flush=True)
        basis = Basis(cache, "male" if name[0] == "m" else "female")
        garment = read_part(os.path.join(cache, "cast", f"{name}-cut.part"), places=("<f4", 3), heavier=("<f4", 3), bones=("u1", 4), weights=("<f4", 4))
        hem, sleeve = ends(lambda places: Net.along(Net.arm_of(basis), places), garment, its["build"])
        net = Net(basis, dict(its, hem=hem, sleeve=sleeve))
        tell(f"hem at {hem:.3f} m, sleeves to {sleeve:.2f} of the arm")
        luck = np.random.default_rng(5).normal(size=net.tight.shape)
        start = net.tight + 0.004 * F.softened(luck, net.tris, 6, 0.8)
        # First on a coarse net, and its small folds on one with four times as many places.
        for turn, seconds in enumerate((its.get("first", 1.0), its.get("second", 0.45))):
            if not seconds:
                continue
            if turn:
                net, (start,) = net.finer(start)
            tell(f"{len(net.tight)} places in a net of {len(net.quads)} squares")
            # Its collar holds it, and the cloth that is folded over beside the opening stays there, more or less.
            far = np.linalg.norm((net.tight - basis.neck) * [1.0, 0.8, 1.0], axis=1)
            held = smooth(0.205, 0.155, far)
            stays = its["stays"] * smooth(0.060, 0.015, cKDTree(net.tight[net.top]).query(net.tight)[0])
            start = start + held[:, None] * (net.tight - start)
            start = Cloth(net, net.its, held, stays, start).hang(seconds, tell=tell).at.astype(float)
        opening = cKDTree(net.tight[net.top]).query(net.tight)[0]
        np.savez_compressed(
            os.path.join(cache, "cast", f"{name}-folds.npz"), places=net.tight.astype(np.float32), hung=start.astype(np.float32),
            faces=net.tris.astype(np.int32), arms=net.arms.astype(np.float32), opening=opening.astype(np.float32), build=its["build"],
        )
        off = np.linalg.norm(start - net.tight, axis=1)
        tell(f"hangs {1000 * off.mean():.1f} mm off on average, {1000 * np.quantile(off, 0.95):.0f} mm at most places")


if __name__ == "__main__":
    main()
