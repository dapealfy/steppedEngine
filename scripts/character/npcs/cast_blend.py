"""Makes heads for people in the story of whom there is no model: the skin of somebody who has one,
with all its pores and wrinkles, is pulled over the face of somebody from the streets, and gets
hair of its own. The people from the streets alone are far too coarse to be seen from one metre.

    python3 scripts/character/npcs/cast_blend.py CACHE komang ...

writes `CACHE/cast/NAME-model.npz`, as cast_thin.py does for everybody else, together with the
places on it that others have in cast.json. What it needs to know stands there under "made of":

    skin      whose model it begins with
    shape     whose faces it gets, and how much of each; streets.json says where their eyes, lips
              and the like are
    sliders   shapes of MakeHuman on top of that; `=` stands for both sides
    tone      how much light its skin throws back compared to before, in red, green and blue
    shaved    whether the beard of the model goes; more than 1 if a thick one was modelled
    ears      whose ears it gets, where hair has hidden those of the model, how large they are now, and
              how far they stand out at most
    hair      which of the styles in cast_hair.py grows on it, and what that needs to know

Lengths are in metres: y up, z ahead, x to the left of the person, 0 between the eyes.
"""

import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from scipy.spatial import cKDTree

import cast_face as W
import cast_heads as C
import surface as F
from basis import Basis
from match import COUNT, Evener, normals_of, smooth

HERE = os.path.dirname(os.path.abspath(__file__))
# How much further in than the face an ear begins, and how large the part is that belongs to it.
EAR = np.array([0.024, 0.040, 0.024])
FLIP = np.array([-1.0, 1.0, 1.0])


def finer(places, faces, rounds):
    """Each triangle cut into four, and the whole evened out, again and again."""
    for _ in range(rounds):
        sides = np.sort(np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]]), 1)
        ends, own = np.unique(sides, axis=0, return_inverse=True)
        ab, bc, ca = own.reshape(3, -1) + len(places)
        a, b, c = faces.T
        places = np.concatenate([places, places[ends].mean(1)])
        faces = np.concatenate([np.stack(it, 1) for it in ((a, ab, ca), (ab, b, bc), (ca, bc, c), (ab, bc, ca))])
        places = F.softened(places, faces, 2, 0.35)
    return places, faces


def street(cache, name):
    """The face of somebody from the streets as the base mesh has it: where its corners go, and how
    sure each of them is, for hair hides some."""
    with open(os.path.join(HERE, "streets.json")) as file:
        person = json.load(file)[name]
    # There they are in millimetres, below the top of somebody 1.70 m tall.
    person["marks"] = {key: (0.001 * np.array(it, float)).tolist() for key, it in person["marks"].items()}
    kind = person["kind"]
    base = W.Base(person["sex"], kind["years"], kind["muscle"], kind["weight"])
    path = os.path.join(cache, "cast", f"street-{name}.npz")
    if not os.path.exists(path):
        held = np.load(os.path.join(cache, "people", f"{name}.npz"))
        places = held["places"].astype(float)
        top = places[:, 1].max()
        places = (places - [0.0, top, 0.0]) * 1.70 / (top - places[:, 1].min())
        own, first = F.welded(places, 1e-6)
        faces = own[held["faces"]]
        faces = faces[(faces != np.roll(faces, 1, 1)).all(1)]
        places = places[first]
        hold, faces = F.used(faces[places[faces][:, :, 1].min(1) > -0.36], len(places))
        places, faces = finer(places[hold], faces, 3)
        model = dict(places=places, normals=normals_of(places, faces), uv=np.zeros((len(places), 2)), faces=faces, picture=np.zeros((4, 4, 3), np.uint8))
        scan = W.Scan(model, person, person["sex"])
        fit = W.Fit(base, scan)
        fit.mould()
        np.savez(path, now=fit.now, unit=scan.unit, zero=scan.zero)
    held = np.load(path)
    now, marks = held["now"], {key: np.array(it, float) for key, it in person["marks"].items()}
    flat = lambda spot: (spot[..., :2] - held["zero"][:2]) * held["unit"]
    # Nothing is known about what lies below hair, beside the cheekbones and below the jaw.
    top = W.curve(flat(marks["top"]))
    left, right = (marks["cheeks"] - held["zero"][0]) * held["unit"]
    triangles = np.concatenate([base.quads[:, [0, 1, 2]], base.quads[:, [0, 2, 3]]])
    sure = smooth(0.002, 0.010, np.interp(now[:, 0], top[:, 0], top[:, 1], -9.0, -9.0) - now[:, 1])
    sure *= smooth(0.001, 0.010, np.minimum(now[:, 0] - left, right - now[:, 0]))
    sure *= smooth(-0.05, 0.25, normals_of(now, triangles)[:, 2]) * (now[:, 2] > 0.0)
    sure *= smooth(-0.004, 0.006, now[:, 1] - flat(marks["chin"])[1])
    used = np.zeros(COUNT, bool)
    used[np.unique(base.quads)] = True
    return now, sure * used


class Donor:
    """Somebody who has a model, and the face of the base mesh on it."""

    def __init__(self, cache, name):
        self.name, self.person = name, C.who(name)
        kind = self.person["kind"]
        self.base = W.Base(self.person["sex"], kind["years"], kind["muscle"], kind["weight"])
        held = np.load(os.path.join(cache, "cast", f"{name}-model.npz"))
        self.held = {key: held[key] for key in held.files}
        self.scan = W.Scan(self.held, self.person, self.person["sex"])
        held = np.load(os.path.join(cache, "cast", f"{name}-fit.npz"))
        self.now, self.everything = held["now"], held["everything"]
        self.triangles = np.concatenate([self.base.quads[:, [0, 1, 2]], self.base.quads[:, [0, 2, 3]]])
        self.used = np.zeros(COUNT, bool)
        self.used[np.unique(self.base.quads)] = True

    def evenly(self, places, sure):
        """The same face with both of its sides alike."""
        other = self.base.other
        much = sure + sure[other]
        return (sure[:, None] * places + (sure[:, None] * places)[other] * FLIP) / np.maximum(much, 1e-6)[:, None], np.minimum(much, 1.0)

    def mixed(self, cache, shapes, sliders):
        """Where the corners of the base mesh go for the new face."""
        base, now = self.base, self.now
        evener = Evener(self.triangles, COUNT)
        # Eyes and lips are what one knows people by.
        strong = np.ones(COUNT)
        strong[np.concatenate([*base.mouth[1:6], *(ring for rings in base.eyes for ring in rings[1:5])])] = 6.0
        total, much = np.zeros((COUNT, 3)), np.zeros(COUNT)
        for name, share in shapes.items():
            own, sure = street(cache, name)
            firm = sure > 0.5
            move, size = W.alike(own[firm], now[firm])
            middle = now[firm].mean(0)
            # Turned and shifted like the other, but as large as it is itself.
            placed = (move(own) - middle) / size + middle
            its, both = self.evenly(placed, sure)
            mine, _ = self.evenly(now, sure)
            total += share * both[:, None] * (its - mine)
            much = np.maximum(much, both)
            print(f"  the face of {name}: {size:.3f} times as large, {int(firm.sum())} corners known")
        way = evener.spread(total / np.maximum(much, 1e-6)[:, None] * (much > 0.0)[:, None], much * strong, 0.6, rounds=400)
        for name, share in sliders.items():
            for it in (name.replace("/=", "/l-"), name.replace("/=", "/r-")) if "/=" in name else (name,):
                rows, moves = base.base.shape(it)
                skin = rows < COUNT
                way[rows[skin]] += share * 0.1 * moves[skin]
        return now + way

    def pull(self, new):
        """Moves places on the model as the corners of the base mesh move."""
        base, now = self.base, self.now
        # Lids and lips go in there, where the model has none, and ears of the base mesh are none of its own.
        left_out = ~self.used
        for rings in (base.mouth, *base.eyes):
            left_out[base.inside_of(rings[1], rings[0][0])] = True
        for side, ear in ((1.0, now[list(W.EAR)]), (-1.0, now[base.other[list(W.EAR)]])):
            left_out |= np.linalg.norm((now - ear.mean(0) - [side * 0.012, 0.0, -0.016]) / EAR, axis=1) < 1.0
        kept = np.flatnonzero(~left_out)
        # What lies too close together would only shake.
        twice = np.zeros(COUNT, bool)
        for a, b in cKDTree(now[kept]).query_pairs(0.0007):
            twice[kept[b]] |= not twice[kept[a]]
        kept = kept[~twice[kept]]
        return pulled(now[kept], new[kept])


def pulled(known, wanted, soft=0.0002):
    """The same as cast_face.warp, for a million places and more: a function that moves them."""
    count = len(known)
    side = np.column_stack([np.ones(count), known])
    matrix = np.block([[np.linalg.norm(known[:, None] - known[None], axis=2) - soft * np.eye(count), side], [side.T, np.zeros((4, 4))]])
    answer = np.linalg.solve(matrix, np.concatenate([wanted - known, np.zeros((4, 3))]))
    at, much = known.astype(np.float32), answer[:count].astype(np.float32)
    size = (at**2).sum(1)

    def move(places):
        result = places + np.column_stack([np.ones(len(places)), places]) @ answer[count:]
        for begin in range(0, len(places), 8000):
            own = places[begin : begin + 8000].astype(np.float32)
            far = (own**2).sum(1)[:, None] + size - 2.0 * own @ at.T
            result[begin : begin + 8000] += np.sqrt(np.maximum(far, 0.0)) @ much
        return result

    return move


def marks_on(donor, move):
    """What was pointed out on the model, on the new one."""
    scan, now, marks = donor.scan, donor.now, {}
    for name, at in scan.marks.items():
        if name == "cheeks":
            # How wide the face is there: the corners of the base mesh that are as far out.
            spots = []
            for x, side in zip((at - scan.zero[0]) * scan.unit, (-1.0, 1.0)):
                near = np.flatnonzero(donor.used & (now[:, 1] < -0.010) & (now[:, 1] > -0.050) & (now[:, 2] > -0.010) & (side * now[:, 0] > 0.03))
                row = near[np.abs(now[near, 0] - x).argmin()]
                spots.append(float(move(now[[row]])[0, 0] + x - now[row, 0]))
            marks[name] = spots
        elif name.startswith("ear"):
            side = 1.0 if name.endswith("left") else -1.0
            spots = np.array([scan.beside(np.array([0.0, (up - scan.zero[1]) * scan.unit, ahead * scan.unit]), side) for ahead, up in at])
            marks[name] = move(spots)[:, [2, 1]].tolist()
        else:
            flat = np.atleast_2d(scan.at(at))
            spots = move(np.column_stack([flat, scan.hit(flat, 0.0009)]))[:, :2].tolist()
            marks[name] = spots if np.ndim(at) == 2 else spots[0]
    return marks


def blend(cache, name):
    began = time.perf_counter()
    person = C.who(name)
    made = person["made of"]
    donor = Donor(cache, made["skin"])
    new = donor.mixed(cache, made.get("shape", {}), made.get("sliders", {}))
    move = donor.pull(new)
    marks = marks_on(donor, move)
    held = donor.held
    # Nothing far below the neck is needed.
    hold, faces = F.used(held["faces"][donor.scan.places[held["faces"]][:, :, 1].min(1) > -0.30], len(held["places"]))
    before = donor.scan.places[hold]
    places = move(before)
    light = F.linear(held["picture"]) * np.array(made.get("tone", [1.0, 1.0, 1.0]), np.float32)
    model = dict(
        places=places, normals=turned(before, places, held["normals"][hold].astype(float), faces), uv=held["uv"][hold], faces=faces.astype(np.int32),
        picture=F.shown(light).round().clip(0, 255).astype(np.uint8),
    )
    print(f"{name}: {len(faces)} triangles of {donor.name} pulled over a new face after {time.perf_counter() - began:.0f} s", flush=True)
    if made.get("shaved"):
        shaved(model, marks, float(made["shaved"]))
    if "hair" in made:
        import cast_hair

        ears = cast_hair.ears_of(Donor(cache, made["ears"][0]), new, marks, skin_of(model), *made["ears"][1:]) if "ears" in made else None
        model, marks = cast_hair.grown(donor, new, model, marks, dict(made["hair"]), ears, below(cache, person, donor, new))
        print(f"{name}: hair after {time.perf_counter() - began:.0f} s", flush=True)
    kinds = dict(places=np.float32, normals=np.float32, uv=np.float32)
    np.savez(os.path.join(cache, "cast", f"{name}-model.npz"), marks=json.dumps(marks), **{key: it.astype(kinds[key]) if key in kinds else it for key, it in model.items()})
    # Whatever was worked out for another face is of no use.
    for path in (os.path.join(cache, "cast", f"{name}-fit.npz"),):
        if os.path.exists(path):
            os.remove(path)


def below(cache, person, donor, new):
    """The shared body where it goes on from the new face: its neck is what the nape has to meet."""
    basis = Basis(cache, person["sex"])
    body = basis.places + person["kind"].get("build", 0.0) * basis.heavier
    known = np.flatnonzero(donor.used & (new[:, 2] > 0.0) & (new[:, 1] > new[W.CHIN, 1]) & (normals_of(new, donor.triangles)[:, 2] > 0.0))
    move, size = W.alike(body[known], new[known])
    # Bodies stay as large as they are.
    middle = new[known].mean(0)
    return (move(body) - middle) / size + middle, basis.triangles


def shaved(model, marks, thick=1.0):
    """Takes the beard of the model off: the skin around the mouth and on the jaw gets the colour of
    that beside it, and its evenness, the more so the thicker the beard was. A little down is left above the
    mouth."""
    import cast_hair as H

    places, faces, normals = model["places"], model["faces"], model["normals"]
    light = F.Picture(model["picture"]).at(model["uv"].astype(np.float32), np.ones(len(places)))
    x, y, z = places.T
    line = lambda name: np.interp(x, *W.curve(np.array(marks[name], float)).T[:2])
    (left, side), (right, other) = marks["mouth left"], marks["mouth right"]
    if left < right:
        left, right = right, left
    top, low, corner = line("lip top"), line("lip low"), 0.5 * (side + other)
    nose, chin = marks["nose low"][1], marks["chin"][1]
    ahead = z > 0.020
    # How far from the lips, and more than nothing outside of them.
    beside = np.maximum(right - x, x - left)
    lips = np.where(beside > 0.0, np.hypot(np.maximum(beside, 0.0), 0.8 * (y - corner)), np.maximum(y - top, low - y))
    above = ahead * smooth(0.0002, 0.0012, lips) * smooth(corner - 0.021, corner - 0.012, y) * smooth(nose + 0.0005, nose - 0.0030, y) * smooth(left + 0.013, left + 0.006, np.abs(x))
    # Beside the corners of the mouth it had its edge, which is a crease of its own.
    aside = np.hypot((np.minimum(np.abs(x - right), np.abs(x - left)) - 0.011) / 0.009, (y - corner - 0.002) / 0.017) + 9.0 * ((x < right) & (x > left))
    above = np.maximum(above, ahead * smooth(1.25, 0.75, aside) * smooth(0.0015, 0.0045, lips))
    rough = 1.0 - np.einsum("ij,ij->i", normals, H.unit(F.softened(normals, faces, 30, 0.6)))
    _, dark, _ = H.old_hair(places, faces, light)
    jaw = (y < corner + 0.012) & (y > chin - 0.050) & (lips > 0.0012) & (z > -0.045) & (above < 0.05)
    spots = jaw & ((rough > 0.030) | (dark > 0.10))
    far = cKDTree(places[spots]).query(places, distance_upper_bound=0.0032, workers=4)[0]
    much = np.maximum(above, jaw * smooth(0.0030, 0.0014, np.where(np.isfinite(far), far, 1.0)))
    sure = (much < 0.02) & (dark < 0.05) & (rough < 0.030) & (lips > 0.002) & (y < nose + 0.020) & (y > chin - 0.050) & (z > -0.045)
    # Neither nostrils nor what lies in their shade tell how light it is there.
    bright = light @ H.GREY
    sure &= (bright > 0.80 * np.median(bright[sure])) & (normals[:, 1] > -0.75)
    close = np.flatnonzero(much > 0.0)
    colour = np.full((len(places), 3), -1.0)
    colour[close] = light[close] + much[close, None] * (H.bare(places, light, sure, places[close], 200) - light[close])
    # The red of his lips ends before they do.
    line_of, within = line("lips"), np.minimum(left - x, x - right)
    for upper in (True, False):
        own = ahead & (within > -0.0004) & (within < 0.014) & ((y >= line_of) & (y < top + 0.0002) if upper else (y < line_of) & (y > low - 0.0002))
        for half in (x < 0.0, x >= 0.0):
            red = own & half & (within > 0.0095)
            ends = np.flatnonzero(own & half & (within < 0.0095))
            if red.any() and len(ends):
                share = smooth(0.0095, 0.0060, within[ends]) * smooth(-0.0002, 0.0008, np.minimum(top - y, y - low)[ends])
                was = np.where(colour[ends, :1] >= 0.0, colour[ends], light[ends])
                colour[ends] = was + share[:, None] * (np.median(light[red], 0) * (1.0 - 0.35 * smooth(0.004, 0.0, within[ends]))[:, None] - was)
    # Hairs were modelled, too. Without them the jaw is as even as skin that never had any.
    even = smooth(corner + 0.014, corner - 0.002, y) * smooth(chin - 0.058, chin - 0.042, y) * smooth(-0.058, -0.040, z) * smooth(0.0015, 0.0060, lips)
    even = np.maximum(even, above)
    # Along the seams of its picture each place comes twice, and both have to move alike.
    weld, first = F.welded(places, 1e-6)
    tris = weld[faces]
    near = (even[first][tris] > 0.0).any(1)
    hold, tris = F.used(tris[near & (tris != np.roll(tris, 1, 1)).all(1)], len(first))
    row = np.full(len(first), -1)
    row[hold] = np.arange(len(hold))
    row, much_ = row[weld], even[first][hold]
    there = np.flatnonzero(row >= 0)
    soft = lambda values, rounds, share=None: F.softened(values, tris, rounds, 0.6, share)
    before = H.unit(soft(normals[first][hold], 30))
    moved = soft(places[first][hold], int(160 * thick), much_)
    after = normals_of(moved, tris)
    places, normals = places.copy(), normals.copy()
    places[there] = moved[row[there]]
    # What is finer than that stays: pores, but not hairs.
    fine = (normals[there] - before[row[there]]) * (1.0 - much[there])[:, None]
    normals[there] = H.unit(normals[there] + even[there, None] * (after[row[there]] + fine - normals[there]))
    model["places"], model["normals"], model["light"] = places, normals, colour.astype(np.float32)
    model.setdefault("which", np.full(len(places), -1, np.int16))
    print(f"  shaved: {int((above > 0.5).sum())} corners above the mouth, {int(spots.sum())} hairs on the jaw")


def skin_of(model):
    """The colour of the cheeks."""
    places = model["places"]
    cheeks = np.flatnonzero((np.abs(np.abs(places[:, 0]) - 0.038) < 0.012) & (np.abs(places[:, 1] + 0.036) < 0.012) & (places[:, 2] > 0.0))
    return np.median(F.Picture(model["picture"]).at(model["uv"][cheeks].astype(np.float32), np.ones(len(cheeks))), 0)


def turned(before, after, normals, faces):
    """The normals of a model that was bent: what is finer than its triangles turns along."""
    a, b = normals_of(before, faces), normals_of(after, faces)
    # The shortest turn from one to the other.
    axis = np.cross(a, b)
    cos = np.einsum("ij,ij->i", a, b)[:, None]
    dot = np.einsum("ij,ij->i", axis, normals)[:, None]
    result = normals * cos + np.cross(axis, normals) + axis * dot / np.maximum(1.0 + cos, 1e-3)
    return result / np.maximum(np.linalg.norm(result, axis=1, keepdims=True), 1e-12)


if __name__ == "__main__":
    for name in sys.argv[2:]:
        blend(sys.argv[1], name)
