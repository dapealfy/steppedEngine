"""Gives whoever of the story wears an open shirt a chest of their own, fine enough to be looked at in it:
the skin of the shared body once more, smoother, with tendons, hair, and the shadows of shirt and chain.

    python cast_chest.py CACHE OUT bobby ...

reads `CACHE/basis-SEX.npz`, the finished head and shirt, `OUT/cast-NAME.part`, `OUT/cast-NAME.png` and
`OUT/SHIRT.part`. It writes `OUT/chest-NAME.part`, `OUT/chest-NAME-colour.png` and `OUT/chest-NAME-bumps.png`,
which crowd.wgsl shows as it does the hands of cast_hands.py. Its header says which places of the body it hides.
"""

import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np
from scipy import ndimage
from scipy.interpolate import RBFInterpolator
from scipy.spatial import cKDTree

import surface as F
from basis import Basis
from cast_cloth import Part
from cast_paint import Shoulders, noise, openness, read_part, read_picture
from match import NAMES, normals_of, smooth

# Its picture lies on its side: this many pixels down the body, and across it.
SIZE = (2048, 1024)
# From how high to how low it reaches and how far to each side, and how fine it is, in metres.
HIGH, LOW, WIDE, FINE = 1.535, 1.125, 0.130, 0.0048
SKIN, GOLD = 8, 14
# So far it goes on below the shirt, where it lies deeper and deeper, and so far up below the skin of the head.
REACHES, RISES = 0.062, 0.030
# How heavy each is, as mix.rs has it, what they wear, how much hair grows there, how much of it is grey,
# and how old the skin is.
PEOPLE = {"bobby": dict(build=1.0, shirt="m-feather-shirt", hair=1.0, grey=0.14, years=0.6)}


class Chest:
    def __init__(self, cache, out, name):
        with open(os.path.join(HERE, "cast.json")) as file:
            self.sex = json.load(file)[name]["sex"]
        self.name, self.out, self.its = name, out, PEOPLE[name]
        kinds = dict(places=("<f4", 3), uv=("<f4", 2), openness=("<f4", 1), corners=("<u4", 3), stuff=("u1", 1))
        self.head = read_part(os.path.join(out, f"cast-{name}.part"), **kinds)
        self.shirt = Part(os.path.join(out, f"{self.its['shirt']}.part")).lists
        self.basis = basis = Basis(cache, self.sex)
        self.body = basis.places + self.its["build"] * basis.heavier
        self.sides = normals_of(self.body, basis.triangles)
        self.rows = np.arange(HIGH, LOW - 1e-6, -FINE)
        self.columns = np.linspace(-WIDE, WIDE, 2 * int(round(WIDE / FINE)) + 1)
        x, y = np.meshgrid(self.columns, self.rows)
        self.flat = np.stack([x.ravel(), y.ravel()], 1)
        # The skin of the body, as round as its corners say it is.
        near = (self.sides[:, 2] > 0.02) & (self.body[:, 2] > 0.0) & (np.abs(self.body[:, 0]) < WIDE + 0.05)
        near &= (self.body[:, 1] > LOW - 0.05) & (self.body[:, 1] < HIGH + 0.03) & (basis.above < RISES + 0.015)
        near &= basis.weights[:, [NAMES.index(it) for it in ("LeftForeArm", "RightForeArm", "LeftHand", "RightHand")]].sum(1) < 0.1
        self.known = np.flatnonzero(near)
        self.deep = RBFInterpolator(self.body[self.known][:, :2], self.body[self.known][:, 2], neighbors=48, kernel="thin_plate_spline", smoothing=1e-7)
        self.places = np.column_stack([self.flat, self.deep(self.flat)])
        count = len(self.columns)
        corner = (np.arange(len(self.rows) - 1)[:, None] * count + np.arange(count - 1)).ravel()
        self.faces = np.concatenate([np.stack([corner, corner + count, corner + 1], 1), np.stack([corner + 1, corner + count, corner + count + 1], 1)])
        self.trimmed()
        self.found = self.on(self.places)
        self.above = self.skin.of(self.found, "above")[:, 0]
        self.places[:, 2] += self.tendons(self.places) * self.inside
        self.normals = normals_of(self.places, self.faces)
        # At its end it goes in, and at the neck below the skin of the head.
        self.rest = self.places.copy()
        deeper = 0.0009 * smooth(0.45, 0.0, self.inside) + 0.0014 * smooth(-0.010, 0.002, self.above) + 0.0030 * smooth(0.002, 0.020, self.above)
        deeper += 0.0040 * smooth(0.004, 0.022, self.covered) + 0.0170 * smooth(0.014, REACHES, self.covered)
        self.places -= deeper[:, None] * self.normals
        self.neck()

    def below_shirt(self):
        """How far each place is from the closest one that can be seen in the opening."""
        lists, scale = self.shirt, 2000.0
        worn, faces = lists["places"] + self.its["build"] * lists["heavier"].astype(float), lists["corners"].astype(int)
        # As one sees it from in front: what is further ahead is drawn over the rest.
        faces = faces[np.argsort(worn[faces][:, :, 2].mean(1))]
        size = (int(0.32 * scale), int((HIGH - LOW + 0.04) * scale))
        flat = np.stack([(worn[:, 0] + 0.16) * scale / size[0], (HIGH + 0.02 - worn[:, 1]) * scale / size[1]], 1)
        face, share = F.drawn(flat[faces], size)
        much = np.concatenate([1.0 - share.sum(2, keepdims=True), share], 2)
        ahead = np.where(face >= 0, np.einsum("ijk,ijk->ij", much, worn[:, 2][faces[np.maximum(face, 0)]]), -1.0)
        row, column = ((HIGH + 0.02 - self.places[:, 1]) * scale).astype(int), ((self.places[:, 0] + 0.16) * scale).astype(int)
        seen = ahead[row, column] < self.places[:, 2] - 0.001
        return cKDTree(self.places[seen]).query(self.places)[0]

    def on(self, places):
        """Where places are on the skin of the body."""
        if not hasattr(self, "skin"):
            lists = {"weights": self.basis.weights, "above": self.basis.above[:, None], "normals": self.sides}
            self.skin = Shoulders(self.body, self.basis.triangles, lists, LOW - 0.06)
        return self.skin(places)

    def neck(self):
        """How much each place shall look like the skin of the head that goes on from there, and
        which corners of that are closest."""
        its, uv = self.head["places"], self.head["uv"]
        skin = np.flatnonzero((self.head["stuff"][:, 0] == SKIN) & (its[:, 1] < HIGH + 0.01) & (its[:, 2] > 0.0))
        self.like = smooth(-0.055, -0.004, self.above)
        far, near = cKDTree(its[skin]).query(self.places, k=6)
        self.shares = 1.0 / np.maximum(far, 1e-4) ** 2
        self.shares /= self.shares.sum(1, keepdims=True)
        self.goes_on = skin[near]
        self.neck_uv = uv

    def trimmed(self):
        """Leaves out what looks aside too much or is not on the body, and where the neck of the
        head goes on."""
        corners = self.places[self.faces]
        ways = np.cross(corners[:, 1] - corners[:, 0], corners[:, 2] - corners[:, 0])
        ways /= np.linalg.norm(ways, axis=1, keepdims=True)
        found = self.on(self.places)
        above = self.skin.of(found, "above")[:, 0]
        off = np.linalg.norm(self.places - self.skin.of(found, "places"), axis=1)
        self.covered = self.below_shirt()
        kept = (ways[:, 2] > 0.10) & (above[self.faces].max(1) < RISES) & (off[self.faces].max(1) < 0.004) & (self.covered[self.faces].min(1) < REACHES)
        piece = F.together(self.faces[kept], len(self.places))
        largest = np.bincount(piece[self.faces[kept][:, 0]]).argmax()
        kept[kept] = piece[self.faces[kept][:, 0]] == largest
        hold, self.faces = F.used(self.faces[kept], len(self.places))
        self.places, self.flat, self.covered = self.places[hold], self.flat[hold], self.covered[hold]
        # How far each place is from its border, from 0 to 1 after 16 mm.
        edges, count = np.unique(np.sort(np.concatenate([self.faces[:, [it, (it + 1) % 3]] for it in range(3)]), 1), axis=0, return_counts=True)
        self.rim = self.places[np.unique(edges[count == 1])]
        self.inside = smooth(0.0, 0.016, cKDTree(self.rim).query(self.places)[0])

    @staticmethod
    def tendons(places):
        """How much stands out from the smooth body: the two collarbones, the two tendons that run from
        the hollow between them up the neck, and that hollow."""
        x, y = np.abs(places[:, 0]), places[:, 1]
        def ridge(begin, end, high, wide):
            begin, end = np.array(begin), np.array(end)
            long = np.linalg.norm(end - begin)
            way = (end - begin) / long
            along = np.stack([x, y], 1) - begin
            s = along @ way
            far = np.hypot(along @ np.array([-way[1], way[0]]), np.maximum(-s, 0.0) + np.maximum(s - long, 0.0))
            return high * np.exp(-((far / wide) ** 2)) * (0.75 + 0.25 * np.cos(np.pi * np.clip(s / long, 0.0, 1.0)))
        result = ridge((0.019, 1.4285), (0.120, 1.4480), 0.0024, 0.0085) + ridge((0.013, 1.4330), (0.040, 1.4860), 0.0016, 0.0055)
        result -= 0.0014 * np.exp(-(((y - 1.4600) / 0.0100) ** 2) - ((x - 0.075) / 0.032) ** 2)
        return result - 0.0022 * np.exp(-((x / 0.0110) ** 2) - ((y - 1.4375) / 0.0100) ** 2)

    def hidden(self):
        """The places of the body, as rest.py has written them, that lie below it."""
        far, near = cKDTree(self.rest).query(self.body[self.known])
        mine = self.known[(far < 0.007) & (self.inside[near] > 0.12)]
        # Further up the skin of the head covers both.
        above = (self.basis.above > 0.004) & (self.basis.above < 0.060) & (self.body[:, 2] > 0.0) & (np.abs(self.body[:, 0]) < 0.09)
        places = read_part(os.path.join(self.out, f"body-{self.sex}.part"), all=("<f4", 3))["all"]
        return places[np.union1d(mine, np.flatnonzero(above))]

    def write(self):
        weights = self.skin.of(self.found, "weights")
        bones, much = F.four(weights)
        self.open = self.openness()
        uv = np.stack([(HIGH - self.flat[:, 1]) / (HIGH - LOW), (self.flat[:, 0] + WIDE) / (2.0 * WIDE)], 1)
        lists = dict(
            places=self.places.astype("<f4"), normals=self.normals.astype("<f4"), uv=uv.astype("<f4"), bones=bones.astype("u1"), weights=much.astype("<f4"),
            openness=self.open.astype("<f4"), heavier=np.zeros_like(self.places, "<f4"), corners=self.faces.astype("<u4"),
        )
        hides = self.hidden()
        header = dict(name=self.name, kind="chest", sex=self.sex, size=list(SIZE), shirt=self.its["shirt"], hides=hides.round(5).tolist())
        F.write(os.path.join(self.out, f"chest-{self.name}.part"), header, lists)
        print(f"{self.name}: a chest of {len(self.faces)} triangles, which hides {len(hides)} places of the body; between {self.open.min():.2f} and {self.open.max():.2f} open", flush=True)

    def openness(self):
        """Shirt, chin and chain keep light away from it."""
        shirt, head = self.shirt, self.head
        worn = shirt["places"] + self.its["build"] * shirt["heavier"]
        places, faces, count = [worn, head["places"], self.places], [shirt["corners"], head["corners"]], len(worn) + len(head["places"])
        faces = np.concatenate([faces[0], faces[1] + len(worn), self.faces + count]).astype(int)
        middle = np.array([0.0, 1.36, 0.10])
        result = openness(self.places + 0.0012 * self.normals, self.normals, np.concatenate(places).astype(float), faces, middle, 0.32, size=420, ways=80)
        there = np.einsum("nk,nk->n", self.shares, self.head["openness"][:, 0][self.goes_on])
        return np.clip(result + self.like * (there - result), 0.05, 1.0)


class Skin:
    """The picture of a chest."""

    def __init__(self, chest):
        self.chest, self.its = chest, chest.its
        down, across = np.meshgrid((np.arange(SIZE[0]) + 0.5) / SIZE[0], (np.arange(SIZE[1]) + 0.5) / SIZE[1])
        self.y, self.x = HIGH - down * (HIGH - LOW), across * 2.0 * WIDE - WIDE
        self.metre = np.array([(HIGH - LOW) / SIZE[0], 2.0 * WIDE / SIZE[1]])
        # As deep as the net is, which is enough for noise.
        near = cKDTree(chest.flat).query(np.stack([self.x.ravel(), self.y.ravel()], 1), k=3)
        much = 1.0 / np.maximum(near[0], 1e-6) ** 2
        much /= much.sum(1, keepdims=True)
        self.near, self.much = near[1], much
        self.at = np.column_stack([self.x.ravel(), self.y.ravel(), (chest.places[:, 2][self.near] * much).sum(1)])
        self.high = np.zeros(self.x.shape)

    def of(self, values):
        return np.einsum("nk,nk...->n...", self.much, values[self.near])

    def base(self):
        """The colour that the skin of the body has there, without what is too coarse in it."""
        chest, basis = self.chest, self.chest.basis
        picture = F.linear(read_picture(os.path.join(chest.out, f"cast-{chest.name}.png"))[:, :, :3]).astype(float)
        uv = np.zeros((len(chest.body), 2))
        uv[basis.kept.ravel()] = basis.uv.reshape(-1, 2)
        shares, index = chest.found[1], chest.skin.corners[chest.found[0]]
        spots = np.einsum("nk,nkx->nx", shares, uv[index]) * len(picture) - 0.5
        colours = np.stack([ndimage.map_coordinates(picture[..., k], spots[:, ::-1].T, order=1, mode="nearest") for k in range(3)], 1)
        # On average over about 12 mm.
        around = cKDTree(chest.places).query(chest.places, k=24)[1]
        colours = colours[around].mean(1)
        # The neck of the head goes on from it in the same colour.
        picture = F.linear(read_picture(os.path.join(chest.out, f"cast-{chest.name}-colour.png"))[:, :, :3]).astype(float)
        spots = chest.neck_uv[chest.goes_on.ravel()] * [picture.shape[1], picture.shape[0]] - 0.5
        there = np.stack([ndimage.map_coordinates(ndimage.uniform_filter(picture[..., k], 9), spots[:, ::-1].T, order=1, mode="nearest") for k in range(3)], 1)
        there = np.einsum("nk,nkx->nx", chest.shares, there.reshape(*chest.goes_on.shape, 3))[around].mean(1)
        print(f"{chest.name}: the neck is {(there / colours)[chest.like > 0.7].mean(0).round(2)} times as light as the body there", flush=True)
        return colours * (there / colours) ** chest.like[:, None]

    def painted(self):
        shape, its = self.x.shape, self.its
        noisy = lambda finest, seed: noise(self.at * finest, seed).reshape(shape) - 0.5
        colour = self.of(self.base()).reshape(*shape, 3)
        # Sun reaches the opening of a shirt, but nothing below it.
        tanned = np.exp(-((self.x / 0.062) ** 2)) * smooth(1.20, 1.36, self.y) * (1.0 - self.of(self.chest.like).reshape(shape))
        colour *= 1.0 + tanned[..., None] * (np.array([0.93, 0.84, 0.82]) - 1.0)
        red = smooth(0.05, 0.30, noisy(38.0, 41)) * (0.4 + 0.6 * tanned)
        colour *= 1.0 + 0.55 * red[..., None] * (np.array([0.99, 0.85, 0.84]) - 1.0)
        for finest, much, seed in ((60.0, 0.10, 42), (190.0, 0.09, 43), (700.0, 0.08, 44)):
            colour *= 1.0 + 2.0 * much * noisy(finest, seed)[..., None] * np.array([0.8, 1.0, 1.1])
        spots = smooth(0.33, 0.42, noisy(210.0, 45)) * smooth(0.02, 0.2, noisy(33.0, 46))
        colour *= 1.0 - (0.5 * its["years"] * spots)[..., None] * np.array([0.34, 0.44, 0.48])
        # Fine lines that cross each other, and folds below the neck.
        lines = np.abs(noise(self.at * np.array([260.0, 900.0, 260.0]), 47) - 0.5) + np.abs(noise(self.at * np.array([700.0, 420.0, 700.0]), 48) - 0.5)
        self.high += 0.00006 * (np.minimum(lines, 0.35).reshape(shape) - 0.2)
        for y, bend, deep in ((1.4745, 1.4, 0.00034), (1.4590, 1.9, 0.00024), (1.4100, -0.9, 0.00010)):
            off = self.y - (y + bend * self.x**2 + 0.0022 * noisy(45.0, 49 + int(1000 * y) % 17))
            line = np.exp(-((off / 0.0011) ** 2)) * smooth(0.085, 0.045, np.abs(self.x) + 0.02 * noisy(60.0, 51))
            self.high -= deep * line * its["years"]
            colour *= 1.0 - (0.13 * its["years"] * line)[..., None] * np.array([0.8, 1.0, 1.0])
        self.moles(colour)
        self.chain(colour)
        self.hairs(colour)
        return np.clip(colour, 0.0, 1.0)

    def moles(self, colour):
        for x, y, wide in ((0.031, 1.393, 0.0013), (-0.021, 1.446, 0.0009), (-0.044, 1.352, 0.0011), (0.012, 1.318, 0.0008)):
            much = smooth(1.35 * wide, 0.65 * wide, np.hypot(self.x - x, self.y - y))
            colour += (0.75 * much)[..., None] * (colour * np.array([0.40, 0.30, 0.28]) - colour)
            self.high += 0.00030 * much

    def chain(self, colour):
        """What lies on skin throws a soft shadow around and below it."""
        head = self.chest.head
        gold = head["places"][head["stuff"][:, 0] == GOLD].astype(float)
        if not len(gold):
            return
        far = cKDTree(gold - np.array([0.0, 0.0016, 0.0])).query(self.at)[0].reshape(self.x.shape)
        colour *= 1.0 - (0.52 * smooth(0.0075, 0.0010, far))[..., None] * np.array([0.9, 1.0, 1.0])

    def hairs(self, colour):
        """Dark curls, most of all in the middle, that lie towards it and down."""
        its, luck = self.its, np.random.default_rng(57)
        if not its["hair"]:
            return
        there = np.exp(-(np.abs(self.x) / 0.070) ** 2.6) * smooth(1.428, 1.350, self.y + 0.10 * np.abs(self.x))
        there *= 0.35 + 1.1 * noise(self.at * 70.0, 58).reshape(self.x.shape)
        # So many to a square centimetre where they are densest.
        chance = 17.0 * its["hair"] * there * self.metre.prod() * 1e4
        rows, columns = np.nonzero(luck.random(self.x.shape) < chance)
        count = len(rows)
        x, y = self.x[rows, columns], self.y[rows, columns]
        aim = np.stack([-np.sign(x) * np.clip(np.abs(x) / 0.030, 0.0, 1.0) * 0.9, np.full(count, -0.62)], 1)
        angle = np.arctan2(aim[:, 1], aim[:, 0]) + luck.normal(0.0, 0.42, count)
        curl, long = luck.normal(0.0, 1.35, count), luck.uniform(0.008, 0.021, count)
        grey, dark = luck.random(count) < its["grey"], luck.uniform(0.55, 1.0, count)
        ink, white = np.zeros(self.x.shape), np.zeros(self.x.shape)
        at = np.stack([x, y], 1)
        steps = np.linspace(0.0, 1.0, 110)
        for index, step in enumerate(steps):
            way = np.stack([np.cos(angle + curl * step), np.sin(angle + curl * step)], 1)
            at = at + (long / len(steps))[:, None] * way
            i, j = (HIGH - at[:, 1]) / self.metre[0] - 0.5, (at[:, 0] + WIDE) / self.metre[1] - 0.5
            much = dark * (0.85 - 0.55 * step)
            for picture, mine in ((ink, ~grey), (white, grey)):
                left, top = np.floor(i[mine]).astype(int), np.floor(j[mine]).astype(int)
                p, q = i[mine] - left, j[mine] - top
                for dx, dy, share in ((0, 0, (1 - p) * (1 - q)), (1, 0, p * (1 - q)), (0, 1, (1 - p) * q), (1, 1, p * q)):
                    inside = (left + dx >= 0) & (left + dx < SIZE[0]) & (top + dy >= 0) & (top + dy < SIZE[1])
                    np.maximum.at(picture, (top[inside] + dy, left[inside] + dx), (share * much[mine])[inside])
        # They throw a little shadow, too.
        shadow = ndimage.gaussian_filter(np.maximum(ink, 0.6 * white), 3.0)
        colour *= 1.0 - np.clip(0.75 * shadow, 0.0, 0.5)[..., None]
        colour += np.clip(1.15 * ink, 0.0, 0.92)[..., None] * (np.array([0.013, 0.010, 0.009]) - colour)
        colour += np.clip(1.0 * white, 0.0, 0.85)[..., None] * (np.array([0.23, 0.21, 0.19]) - colour)
        self.high += 0.00007 * ndimage.gaussian_filter(np.maximum(ink, white), 0.7)
        print(f"{self.chest.name}: {count} hairs on the chest", flush=True)

    def save(self):
        colour = self.painted()
        high = ndimage.gaussian_filter(self.high, 0.8)
        slope = -np.stack([np.gradient(high, axis=1) / self.metre[0], np.gradient(high, axis=0) / self.metre[1]], 2)
        slope /= np.sqrt(1.0 + (slope**2).sum(2, keepdims=True))
        name = os.path.join(self.chest.out, f"chest-{self.chest.name}")
        shine = np.full((*self.x.shape, 1), 0.10 * 255.0)
        F.save(f"{name}-colour.png", np.concatenate([F.shown(colour), shine], 2))
        F.save(f"{name}-bumps.png", np.concatenate([127.5 + 127.5 * np.clip(slope, -1.0, 1.0), np.zeros((*self.x.shape, 1))], 2))


def main():
    cache, out, names = sys.argv[1], sys.argv[2], sys.argv[3:]
    for name in names:
        if name not in PEOPLE:
            print(f"{name} has no open shirt")
            continue
        chest = Chest(cache, out, name)
        chest.write()
        Skin(chest).save()


if __name__ == "__main__":
    main()
