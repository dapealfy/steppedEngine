"""Makes the cuts of his shoes out of his own pair: as it is, with a high collar, with the thick soles of runners, and
without laces. cuts.json says how each differs from his own.

    Blender -b --factory-startup --python-exit-code 1 -P scripts/character/wardrobe/shoes.py -- [CUT ...]

Like tailor.py it writes each cut beside the list of his clothes, and what paint.py has to know of it to
assets/downloads/wardrobe/cuts. Only the left shoe is painted: the right one is the same, seen in a mirror.
"""

import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from wearer import FOLDER, HERE, ROOT, Body, Surface, closest, dense, ramp, read, write

import match as M
import surface as F

MM = 0.001
SIZE = 1024
# The sides from which its pieces are seen in the picture.
WAYS = ((1, 0, 0), (-1, 0, 0), (0, 1, 0.3), (0, -1, 0), (0, 0.2, 1), (0, 0, -1))
# Faces that meet at less than this belong to the same piece of leather.
CREASE = np.radians(32)
# What the pieces of a shoe are, in the order of their numbers.
PARTS = ("side", "stay", "heel", "toe", "vamp", "tongue", "lining", "insole", "laces", "sole", "band")


def creased(places, faces):
    """Pieces of a surface that end where it has a crease: a number for each face."""
    way = np.cross(places[faces[:, 1]] - places[faces[:, 0]], places[faces[:, 2]] - places[faces[:, 0]])
    way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-12)
    ends = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
    who = np.tile(np.arange(len(faces)), 3)
    order = np.lexsort(ends.T)
    same = np.flatnonzero((ends[order][1:] == ends[order][:-1]).all(1))
    a, b = who[order][same], who[order][same + 1]
    flat = (way[a] * way[b]).sum(1) > np.cos(CREASE)
    own = np.arange(len(faces))
    while True:
        least = np.minimum(own[a[flat]], own[b[flat]])
        new = own.copy()
        np.minimum.at(new, a[flat], least)
        np.minimum.at(new, b[flat], least)
        new = new[new]
        if (new == own).all():
            return np.unique(own, return_inverse=True)[1], way
        own = new


def parted(places, faces, rubber):
    """What each face belongs to: the numbers in PARTS."""
    piece, way = creased(places, faces)
    large, middle = F.areas(places, faces), places[faces].mean(1)
    result = np.full(len(faces), PARTS.index("laces"))
    for it in np.unique(piece):
        own = piece == it
        much = large[own].sum()
        low, high = middle[own].min(0), middle[own].max(0)
        face = (way[own] * large[own][:, None]).sum(0) / max(much, 1e-12)
        aside = np.abs(face[0])
        if rubber[own].all():
            part = "sole"
        elif face[1] > 0.7 and high[1] < 0.016 and high[2] < 0.08:
            part = "insole"
        elif much > 150e-4:
            # The two largest are the lining and the sides, of which only the sides reach the toes.
            part = "side" if high[2] > 0.12 else "lining"
        elif much > 40e-4 and high[2] < 0:
            part = "heel"
        elif much > 20e-4 and aside > 0.6 and high[2] > 0.15:
            part = "stay"
        elif much > 20e-4 and low[2] > 0.18 and low[1] > 0.010 and face[1] > 0.7:
            part = "toe"
        elif high[1] < 0.026 and low[2] > 0.14 and high[2] > 0.2 and much > 5e-4:
            part = "sole"
        elif much > 15e-4 and high[1] > 0.10:
            part = "tongue"
        elif much > 6e-4 and low[2] > 0.14 and high[1] < 0.045 and face[1] > 0.7:
            part = "vamp"
        elif low[1] > 0.024 and low[2] > 0.062 and high[2] < 0.170:
            part = "laces"
        elif low[2] > 0.17:
            part = "sole" if high[1] < 0.016 else "vamp"
        elif high[1] > 0.045 and low[2] < 0.09:
            part = "lining"
        else:
            part = "side"
        result[own] = PARTS.index(part)
    return result


# How high the edge of his collar is, from his heel to his laces, and how high that of a boot.
ALONG = (-0.060, -0.045, -0.030, -0.017, -0.004, 0.010, 0.023, 0.036, 0.050, 0.063, 0.076, 0.090)
EDGE = (0.078, 0.078, 0.072, 0.066, 0.062, 0.060, 0.062, 0.066, 0.073, 0.084, 0.095, 0.095)
BOOT = (0.146, 0.146, 0.142, 0.138, 0.134, 0.131, 0.129, 0.127, 0.125, 0.121, 0.108, 0.095)


def raised(him, places, front, within):
    """A collar that goes up around his ankles. `front` are the places of his tongue and his laces, of which only the
    upper edge goes with it, and `within` those of the lining, which stays below the leather. Returns how much each
    place moved, too."""
    y, z = places[:, 1], places[:, 2]
    edge, boot = np.interp(z, ALONG, EDGE), np.interp(z, ALONG, BOOT)
    share = np.clip((y - 0.025) / (edge - 0.025), 0, 1.05)
    up = np.where(front, 0.016 * ramp(y, 0.092, 0.113), share * (boot - edge) * (z < 0.09))
    before = np.linalg.norm(places - him.near(places, 0.1)[0], axis=1)
    wish = np.where(within, np.clip(before, 2.5 * MM, 3.5 * MM), np.clip(before, 6.5 * MM, 9 * MM))
    now = places + up[:, None] * [0, 1, 0]
    moved = np.clip(up / 0.05, 0, 1)
    for _ in range(3):
        found, index, side = him.near(now, 0.1)
        off = np.einsum("ij,ij->i", now - found, side)
        now += side * [1, 0.15, 1] * ((wish - off) * ramp(moved, 0.10, 0.45))[:, None]
    return now, moved


def soled(places, faces, sole, upper, rise, flare):
    """A thicker sole. `rise` and `flare` are how much higher and wider it gets at his heel, in the middle and at his
    toes."""
    z = places[:, 2]
    at = lambda three: np.interp(z, [-0.05, 0.07, 0.20], three)
    top = np.interp(z, [-0.07, 0.12, 0.18, 0.235], [0.007, 0.007, 0.012, 0.020])
    high = np.clip((places[:, 1] + 0.026) / (top + 0.026), 0, 1)
    now = places.copy()
    now[:, 1] += at(rise) * high * sole
    heights = np.linspace(-0.07, 0.235, 40)
    own = places[sole > 0]
    middle = np.array([0.5 * (own[np.abs(own[:, 2] - it) < 0.012, 0].min() + own[np.abs(own[:, 2] - it) < 0.012, 0].max()) for it in heights])
    out = np.stack([(places[:, 0] - np.interp(z, heights, middle)) / 0.045, 0 * z, np.clip((z - 0.085) / 0.15, -1, 1) ** 3], 1)
    out /= np.maximum(np.linalg.norm(out, axis=1, keepdims=True), 1e-6)
    edge = ramp(np.hypot((places[:, 0] - np.interp(z, heights, middle)) / 0.045, np.clip((z - 0.085) / 0.15, -1, 1) ** 3), 0.55, 0.85)
    now += out * (at(flare) * np.sin(np.pi * np.clip(0.12 + 0.80 * high, 0, 1)) * edge * sole)[:, None]
    # Its upper edge lies on the leather.
    found, index, side = upper.near(now, 0.05)
    off = np.einsum("ij,ij->i", now - found, side)
    push = np.where((index >= 0) & (high > 0.5) & (sole > 0), np.maximum(1.8 * MM - off, 0), 0)
    push = np.maximum(push, F.softened(push, faces, 4, 0.6) * (sole > 0))
    return now + side * [1, 0, 1] * push[:, None]


def over(line):
    """The shortest way over some points from the first to the last of them, going right."""
    way = []
    for x, y in line.tolist():
        while len(way) > 1 and (way[-1][0] - way[-2][0]) * (y - way[-2][1]) >= (way[-1][1] - way[-2][1]) * (x - way[-2][0]):
            way.pop()
        way.append((x, y))
    return np.array(way)


def bridged(places, faces, part):
    """What stretches over his instep where there are no laces: a band that covers all of the leather with the holes for
    them, from the seam on one side to that on the other."""
    of = lambda *some: places[np.unique(faces[np.isin(part, [PARTS.index(it) for it in some])])]
    stay, below = of("stay"), of("stay", "tongue", "vamp")
    long, wide = 19, 25
    deep = np.linspace(0.078, 0.170, long)
    # In front the seams go down to the sole, but not the band.
    least = np.interp(deep, [0.078, 0.10, 0.135, 0.17], [0.060, 0.038, 0.020, 0.015])
    ends = np.zeros((long, 2, 2))
    for row, z in enumerate(deep):
        own = stay[(np.abs(stay[:, 2] - z) < 5 * MM) & (stay[:, 1] > least[row]), :2]
        ends[row] = own[own[:, 0].argmin()], own[own[:, 0].argmax()]
    for side, axis in np.ndindex(2, 2):
        ends[:, side, axis] = np.polyval(np.polyfit(deep, ends[:, side, axis], 3), deep)
    grid = np.zeros((long, wide, 3))
    grid[:, :, 2] = deep[:, None]
    for row, z in enumerate(deep):
        left, right = ends[row]
        own = below[np.abs(below[:, 2] - z) < 5 * MM, :2]
        own = own[(own[:, 0] > left[0]) & (own[:, 0] < right[0]) & (own[:, 1] > min(left[1], right[1]))]
        way = over(np.concatenate([left[None], own[own[:, 0].argsort()], right[None]]))
        far = np.concatenate([[0], np.linalg.norm(np.diff(way, axis=0), axis=1).cumsum()])
        for axis in range(2):
            grid[row, :, axis] = np.interp(np.linspace(0, far[-1], wide), far, way[:, axis])
    for _ in range(4):
        grid[1:-1, 1:-1, :2] = 0.25 * (grid[:-2, 1:-1, :2] + grid[2:, 1:-1, :2] + grid[1:-1, :-2, :2] + grid[1:-1, 2:, :2])
    at = np.arange(long * wide).reshape(long, wide)
    a, b, c, d = at[:-1, :-1].ravel(), at[:-1, 1:].ravel(), at[1:, 1:].ravel(), at[1:, :-1].ravel()
    faces, places = np.concatenate([np.stack([a, d, c], 1), np.stack([a, c, b], 1)]), grid.reshape(-1, 3)
    # It lies on the leather, and is sewn into it all around but for its upper edge.
    off = np.full((long, wide), 2.2 * MM)
    off[:, [0, -1]] = off[-1] = -1.2 * MM
    return places + off.reshape(-1, 1) * M.normals_of(places, faces), faces


def main():
    names = sys.argv[sys.argv.index("--") + 1 :]
    cuts = [it for it in json.load(open(os.path.join(HERE, "cuts.json"))) if it["sort"] == "shoes" and (not names or it["cut"] in names)]
    him = Body()
    held = read(os.path.join(FOLDER, "white-shoes.glb"))
    count = len(him.bones.names)
    under = held[-1][1]
    bare = (under["POSITION"], under["NORMAL"], under["COLOR_0"][:, 0], under["COLOR_0"][:, 1] > 0.5, dense(under["JOINTS_0"], under["WEIGHTS_0"], count))
    # The left shoe comes first: its leather, and its rubber.
    pieces = held[:2]
    start = np.cumsum([0] + [len(it["POSITION"]) for _, it in pieces])
    places, normals = (np.concatenate([it[key] for _, it in pieces]).astype(float) for key in ("POSITION", "NORMAL"))
    open_ = np.concatenate([it["COLOR_0"][:, 0] for _, it in pieces]).astype(float)
    weights = np.concatenate([dense(it["JOINTS_0"], it["WEIGHTS_0"], count) for _, it in pieces])
    faces = np.concatenate([it["indices"].astype(int) + at for (_, it), at in zip(pieces, start)])
    rubber = np.concatenate([np.full(len(it["indices"]), name == "rubber") for name, it in pieces])
    part = parted(places, faces, rubber)
    # The rubber on which his foot stands is as dark as the lining. Only there the leather is on all sides.
    upper = Surface(places, faces[~rubber]).tree
    middle, up = places[faces].mean(1), M.normals_of(places, faces)[faces].mean(1)[:, 1] > 0.5
    ways = [(np.sin(turn), 0, np.cos(turn)) for turn in np.linspace(0, 2 * np.pi, 13)[:-1]]
    for index in np.flatnonzero(up & (part == PARTS.index("sole"))).tolist():
        if sum(upper.ray_cast(middle[index] + [0, 12 * MM, 0], way, 0.3)[0] is not None for way in ways) > 10:
            part[index] = PARTS.index("insole")
    print({name: int((part == it).sum()) for it, name in enumerate(PARTS)})
    of = lambda *some: np.isin(part, [PARTS.index(it) for it in some])
    for cut in cuts:
        now, was, own, kind, hold, lit, face = places.copy(), places, faces, part, weights.copy(), open_, normals
        if cut.get("laces") is False:
            keep = part != PARTS.index("laces")
            band, more = bridged(places, faces[keep], part[keep])
            own = np.concatenate([faces[keep], len(now) + more])
            kind = np.concatenate([part[keep], np.full(len(more), PARTS.index("band"))])
            near = np.array([np.linalg.norm(places[faces[of("stay")]].reshape(-1, 3) - it, axis=1).argmin() for it in band])
            near = faces[of("stay")].reshape(-1)[near]
            now = was = np.concatenate([now, band])
            hold, lit = np.concatenate([hold, hold[near]]), np.concatenate([lit, np.full(len(band), 0.9)])
            face = np.concatenate([normals, M.normals_of(band, more)])
        if cut.get("collar") == "high":
            front = np.zeros(len(now), bool)
            front[np.unique(faces[of("tongue", "laces")])] = True
            within = np.zeros(len(now), bool)
            within[np.unique(faces[of("lining", "insole")])] = True
            within[np.unique(faces[of("side", "heel", "stay")])] = False
            now, moved = raised(him, now, front & (now[:, 2] > 0.062), within)
            found, index, _ = him.near(now, 0.2)
            corners = him.triangles[index]
            share = M.weights_in(found, *(him.places[corners[:, it]] for it in range(3)))
            skin = (share[..., None] * him.weights[corners]).sum(1)
            hold = hold + ramp(moved, 0.1, 0.8)[:, None] * (skin - hold)
        if "rise" in cut:
            sole = np.zeros(len(now))
            sole[np.unique(faces[of("sole")])] = 1
            now = soled(now, faces, sole, Surface(now, faces[of("side", "heel", "toe", "vamp", "stay")]), cut["rise"], cut["flare"])
        side = face + M.normals_of(now, own) - M.normals_of(was, own)
        side /= np.maximum(np.linalg.norm(side, axis=1, keepdims=True), 1e-9)
        inner = np.isin(kind, [PARTS.index("lining"), PARTS.index("insole")])
        uv, _ = F.flattened(now, own, (SIZE, SIZE), larger=np.where(inner, 0.4, 1.0), ways=WAYS, set_apart=inner, least=60, even=True)
        # How far each place is from the edge of what it belongs to.
        ends = np.sort(np.concatenate([own[:, [0, 1]], own[:, [1, 2]], own[:, [2, 0]]]), 1)
        order = np.lexsort(ends.T)
        which = np.tile(kind, 3)[order]
        ends = ends[order]
        same = np.flatnonzero((ends[1:] == ends[:-1]).all(1))
        over = ends[same[which[same] != which[same + 1]]]
        fine = np.concatenate([now[over[:, 0]] + k * (now[over[:, 1]] - now[over[:, 0]]) for k in (0, 0.25, 0.5, 0.75)])
        folder = os.path.join(ROOT, "assets", "downloads", "wardrobe", "cuts")
        os.makedirs(folder, exist_ok=True)
        np.savez_compressed(
            os.path.join(folder, f"{cut['cut']}.npz"), places=now.astype("f4"), flat=now.astype("f4"), normals=side.astype("f4"), faces=own, uv=uv.astype("f4"),
            part=kind, open=lit.astype("f4"), to_edge=closest(now, fine)[0].astype("f4"),
        )
        key = np.concatenate([own.reshape(-1, 1), np.round(uv.reshape(-1, 2) * 65536)], 1).astype(np.int64)
        _, one, corner = np.unique(key, axis=0, return_index=True, return_inverse=True)
        who, corner, at = own.reshape(-1)[one], corner.reshape(-1, 3), uv.reshape(-1, 2)[one]
        # The other one hangs on the bones of the other leg.
        other = [him.bones.names.index(it.replace("Left", "Right") if "Left" in it else it.replace("Right", "Left")) for it in him.bones.names]
        left = ("skin", now[who], side[who], at, lit[who], hold[who], corner)
        right = ("skin", now[who] * [-1, 1, 1], side[who] * [-1, 1, 1], at, lit[who], hold[who][:, other], corner[:, [0, 2, 1]])
        write(cut["cut"], him.bones, [left, right], bare)


if __name__ == "__main__":
    main()
