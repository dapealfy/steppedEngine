"""The last part of cast_heads.py: puts eyes, lashes, teeth and a tongue into the head of somebody in
the story, and writes all of it down for the game."""

import os

import numpy as np

from scipy.spatial import cKDTree

import cast_heads as C
import cast_face as W
import cast_things as T
import surface as F
from basis import SIDE, bones_of
from match import COUNT, NAMES, normals_of, smooth
from cast_paint import Surface, openness

HEAD = NAMES.index("Head")
# How far behind the line between the lips the front teeth stand, and how far below it they end.
TEETH = np.array([0.0, -0.0022, -0.0072])


class Rows:
    """How places move for all that a face can do. Those that never move share the first row."""

    def __init__(self):
        self.lists, self.count = [np.zeros((1, len(C.SHAPES), 6))], 1

    def add(self, ways, leans):
        """Both have one row for a place, with one for each shape in it."""
        moves = np.linalg.norm(ways, axis=2).max(1) > 1e-6
        number = np.zeros(len(ways), int)
        number[moves] = self.count + np.arange(moves.sum())
        self.lists.append(np.concatenate([ways[moves], leans[moves]], 2))
        self.count += int(moves.sum())
        return number


def rigid(places):
    """The weights of things that only follow the head."""
    weights = np.zeros((len(places), len(NAMES)))
    weights[:, HEAD] = 1.0
    return weights


def jaw(head):
    """How far places on the model go with the jaw when the mouth is open: they turn around an
    axis a little ahead of the ears, and lips hide the lower teeth nearly as well as before."""
    fit = head.fit
    ears = np.concatenate([fit.now[list(W.EAR)], fit.now[fit.base.other[list(W.EAR)]]]).mean(0)
    joint = ears + [0.0, 0.008, 0.011]
    lip = fit.base.mouth[1][19]
    angle = -0.84 * head.moves.ways["open"][lip][1] / (fit.now[lip][2] - joint[2])
    c, s = np.cos(angle), np.sin(angle)
    turn = np.array([[1.0, 0.0, 0.0], [0.0, c, -s], [0.0, s, c]])
    return lambda places: (places - joint) @ turn.T + joint - places


def eyes(head, surface, occluders):
    places, faces = occluders
    for side, ball in enumerate(head.fit.balls):
        _, ways, own = C.eyeball(ball, side)
        middle = head.on_body(ball.middle[None])[0]
        at = middle + ball.size * ways
        near = (np.linalg.norm(places - middle, axis=1) < 0.05)[faces].any(1)
        open_ = openness(at, ways, places, faces[near], middle, 0.034, size=260, ways=120, start=0.0004)
        corner = (head.fit.now + head.moves.rest)[head.fit.base.eyes[side][2][W.INNER]]
        bump, bump_sides, bump_faces = C.caruncle(corner, ball)
        # It never comes out of the skin around it.
        bump[:, 2] = np.minimum(bump[:, 2], head.moves.surface(bump[:, :2]) - 0.0010)
        bump, bump_sides = head.on_body(bump), head.turned(bump_sides)
        bump_open = openness(bump, bump_sides, places, faces[near], middle, 0.034, size=260, ways=120, start=0.0004)
        for own, at, normals, light in ((own, at, ways, open_), (bump_faces, bump, bump_sides, np.maximum(bump_open, 0.3))):
            surface.add(
                own, places=at, normals=normals, uv=np.full((len(at), 2), float(side)), weights=rigid(at), openness=light,
                heavier=np.zeros_like(at), stuff=np.full(len(at), C.EYE), moves=np.zeros(len(at), int),
            )


def lashes(head, surface, rows):
    fit, base = head.fit, head.fit.base
    young = head.person["kind"]["years"] < 45
    for side, ball in enumerate(fit.balls):
        ring = base.eyes[side][2]
        count = len(ring)
        above = ring[[(W.INNER + it) % count for it in range(count - W.INNER + W.OUTER + 1)]]
        below = ring[[W.INNER - it for it in range(W.INNER - W.OUTER + 1)]]
        long = 1.15 if head.person["sex"] == "female" else 1.0 if young else 0.85
        for rim, upper, many, size in ((above, True, 44, 0.0072 * long), (below, False, 26, 0.0036 * long)):
            at, normals, faces, index, t, root = C.lashes(fit.now, rim, ball, upper, many, size, 7 + side)
            ways = np.zeros((len(at), len(C.SHAPES), 3))
            for it, name in enumerate(C.SHAPES):
                own = head.moves.ways[name][rim]
                ways[:, it] = own[index] * (1.0 - t)[:, None] + own[index + 1] * t[:, None]
            # They turn along with the lid.
            begin, end = root - ball.middle, root + ways[:, 0] - ball.middle
            angle = np.arctan2(end[:, 1], end[:, 2]) - np.arctan2(begin[:, 1], begin[:, 2])
            off = at - root
            c, s = np.cos(angle), np.sin(angle)
            ways[:, 0] += np.column_stack([off[:, 0], off[:, 1] * c + off[:, 2] * s, off[:, 2] * c - off[:, 1] * s]) - off
            # And their lids are not quite open.
            much = head.moves.eased[side][0 if upper else 1]
            at = at + much * ways[:, 0]
            ways[:, 0] *= 1.0 - much
            ways = np.stack([head.turned(ways[:, it]) for it in range(len(C.SHAPES))], 1)
            surface.add(
                faces, places=head.on_body(at), normals=head.turned(normals), uv=np.zeros((len(at), 2)), weights=rigid(at),
                openness=np.full(len(at), 0.75), heavier=np.zeros_like(at), stuff=np.full(len(at), C.LASH), moves=rows.add(ways, np.zeros_like(ways)),
            )


def mouth(head, surface, rows):
    fit, base = head.fit, head.fit.base
    ring = base.mouth[1]
    lips = fit.now[ring]
    wide = np.linalg.norm(lips[10] - lips[28])
    middle = np.array([0.5 * (lips[10, 0] + lips[28, 0]), 0.5 * (lips[0, 1] + lips[19, 1]), lips[0, 2]])
    go = jaw(head)
    size = np.clip(wide / 0.056, 0.94, 1.08)

    def put(at, faces, lower, stuff, uv, normals=None):
        ways = np.zeros((len(at), len(C.SHAPES), 3))
        if lower:
            ways[:, C.SHAPES.index("open")] = head.turned(go(at))
        normals = normals_of(at, faces) if normals is None else normals
        surface.add(
            faces, places=head.on_body(at), normals=head.turned(normals), uv=uv, weights=rigid(at), openness=np.full(len(at), 1.0),
            heavier=np.zeros_like(at), stuff=np.full(len(at), stuff), moves=rows.add(ways, np.zeros_like(ways)),
        )

    front = middle + TEETH
    for at, faces, gum, lower in C.teeth(front, size):
        aside = np.clip(np.abs(at[:, 0] - front[0]) / 0.032, 0.0, 1.0)
        away = np.clip(np.abs(at[:, 1] - front[1]) / 0.013, 0.0, 1.0)
        put(at, faces, lower, C.GUM if gum else C.TOOTH, np.column_stack([aside, 0.5 * away + (0.5 if lower else 0.0)]))
    tongue = np.array(sorted(base.base.groups["helper-tongue"]), int)
    number = np.full(len(fit.everything), -1)
    number[tongue] = np.arange(len(tongue))
    faces = np.array([it for it in base.base.faces if number[it[0]] >= 0 and len(it) == 4])
    faces = number[np.concatenate([faces[:, [0, 1, 2]], faces[:, [0, 2, 3]]])]
    at = fit.everything[tongue].copy()
    # It lies behind the lower teeth, and as high as they are.
    ahead, high = at[:, 2].max(), np.quantile(at[:, 1], 0.98)
    at += [front[0] - 0.5 * (at[:, 0].min() + at[:, 0].max()), front[1] - 0.0015 - high, front[2] - 0.0065 - ahead]
    put(at, faces, True, C.GUM, np.column_stack([np.ones(len(at)), np.full(len(at), 0.75)]))


def things(head, surface, body):
    """What they wear on their heads and around their necks."""
    basis, wears = head.basis, head.person.get("wears", [])
    if "chain" in wears:
        neck = basis.joints[NAMES.index("Neck")]
        arms = basis.weights[:, bones_of("Arm", "Hand", "Fingers", "Tips")].sum(1)
        near = np.abs(body[:, 1] - neck[1] + 0.115) < 0.185
        kept = basis.kept[(near & (arms < 0.6))[basis.kept].all(1)]
        places, normals, faces = T.chain(body, normals_of(body, basis.triangles), kept, neck, head.person["chain"])
        # It moves with the skin that it lies on.
        near, index = cKDTree(body[np.unique(kept)]).query(places, k=6)
        share = 1.0 / np.maximum(near, 1e-4) ** 2
        share /= share.sum(1, keepdims=True)
        of = lambda values: np.einsum("nk,nkx->nx", share, values[np.unique(kept)[index]])
        heavier = of(basis.heavier)
        surface.add(
            faces, places=places - head.build * heavier, normals=normals, uv=np.zeros((len(places), 2)), weights=of(basis.weights),
            openness=np.full(len(places), 0.85), heavier=heavier, stuff=np.full(len(places), C.GOLD), moves=np.zeros(len(places), int),
        )
    if "glasses" in wears:
        places, normals, faces = T.glasses(head.fit)
        surface.add(
            faces, places=head.on_body(places), normals=head.turned(normals), uv=places[:, :2] * 20.0 % 1.0, weights=rigid(places),
            openness=np.full(len(places), 0.9), heavier=np.zeros_like(places), stuff=np.full(len(places), C.HORN), moves=np.zeros(len(places), int),
        )
    if "sunglasses" in wears:
        scan, model = head.fit.scan, np.load(os.path.join(head.cache, "cast", f"{head.name}-model.npz"))
        spot = np.concatenate([(model["glasses"][:1] - scan.zero) * scan.unit, model["glasses"][1:4]])
        ears = [head.fit.now[it][head.fit.now[it][:, 1].argmax()] for it in (list(W.EAR), head.fit.base.other[list(W.EAR)])]
        # How far the hair reaches to a side, at the same height and as far ahead.
        hair = (model["places"][model["which"] >= 0] - scan.zero) * scan.unit

        def beside(line, sign):
            own = hair[sign * hair[:, 0] > 0.02]
            far, near = cKDTree(own[:, 1:]).query(line[:, 1:], k=40)
            return np.where(far[:, 0] < 0.004, np.abs(own[near, 0]).max(1), 0.0)

        places, normals, faces, glass = T.sunglasses(spot, ears, beside)
        # Glass has no place in the picture, and is dark all over.
        surface.add(
            faces, places=head.on_body(places), normals=head.turned(normals), uv=np.where(glass[:, None], 0.0, 0.1 + 0.8 * (places[:, :2] * 20.0 % 1.0)), weights=rigid(places),
            openness=np.full(len(places), 0.9), heavier=np.zeros_like(places), stuff=np.full(len(places), C.HORN), moves=np.zeros(len(places), int),
        )
    if "pen" in wears:
        scan, model = head.fit.scan, np.load(os.path.join(head.cache, "cast", f"{head.name}-model.npz"))
        bun = np.concatenate([(model["bun"][:1] - scan.zero) * scan.unit, model["bun"][1:4]])
        for places, normals, faces, ink in T.pen(bun):
            # It has the gloss of something wet.
            surface.add(
                faces, places=head.on_body(places), normals=head.turned(normals), uv=np.tile(head.inks[ink], (len(places), 1)), weights=rigid(places),
                openness=np.full(len(places), 0.9), heavier=np.zeros_like(places), stuff=np.full(len(places), C.FINE), moves=np.zeros(len(places), int),
                wet=np.full(len(places), 0.85),
            )


def below_bun(head, surface, open_, high=0.034, inwards=0.008):
    """The neck goes on out of sight there, or one could look into the head from behind."""
    tris = np.flatnonzero(head.is_sheet[head.faces].all(1) & (head.part < 2))
    edges = np.concatenate([np.stack([head.faces[tris][:, [it, (it + 1) % 3]], np.stack([tris, np.full(len(tris), it)], 1)], 1) for it in range(3)])
    _, index, count = np.unique(np.sort(edges[:, 0], 1), axis=0, return_index=True, return_counts=True)
    ends, (own, at) = edges[index[count == 1], 0], edges[index[count == 1], 1].T
    ear = head.on_body(head.fit.now[[W.EAR[2]]])[0, 2]
    kept = (head.stand[ends][:, :, 2] < ear - 0.012).all(1) & (head.above[ends] > 0.02).all(1)
    ends, own, at = ends[kept], own[kept], at[kept]
    who = ends.reshape(-1)
    places = head.stand[who]
    way = np.array([0.0, 0.0, ear - 0.012]) - places
    way[:, 1] = 0.0
    way *= inwards / np.linalg.norm(way, axis=1, keepdims=True)
    # Its picture is that of the skin below, the other way up.
    uv = np.stack([head.uv[own, at], head.uv[own, (at + 1) % 3]], 1).reshape(-1, 2)
    below = np.repeat(head.uv[own].mean(1), 2, axis=0)
    a, b = np.arange(len(ends)) * 2, np.arange(len(ends)) * 2 + 1
    more = len(who)
    twice = lambda values: np.concatenate([values, values])
    surface.add(
        np.concatenate([np.stack([b, a, a + more], 1), np.stack([b, a + more, b + more], 1)]),
        places=np.concatenate([places, places + way + [0.0, high, 0.0]]) - head.build * twice(head.heavier[who]),
        normals=twice(head.normals[who]), uv=np.concatenate([uv, below]), weights=twice(head.weights[who]),
        openness=np.concatenate([open_[who], 0.3 * open_[who]]), heavier=twice(head.heavier[who]), stuff=np.full(2 * more, C.FINE),
    )


def write(head):
    fit, basis, name = head.fit, head.basis, head.name
    surface, rows = Surface(), Rows()
    body = basis.places + head.build * basis.heavier
    chest = basis.kept[(basis.places[basis.kept][:, :, 1] > basis.neck[1] - 0.22).all(1)]
    balls = [(head.on_body(it.middle[None])[0], it.size) for it in fit.balls]
    # What hides the sky from a place on the head: all of it, the eyes, and the shoulders.
    parts = [(head.stand, head.faces)]
    eyeballs = [(middle + size * C.eyeball(it, side)[1], C.eyeball(it, side)[2]) for side, (it, (middle, size)) in enumerate(zip(fit.balls, balls))]
    whole = parts + eyeballs + [(body, chest)]
    places, faces, count = [], [], 0
    for at, own in whole:
        places.append(at)
        faces.append(own + count)
        count += len(at)
    places, faces = np.concatenate(places), np.concatenate(faces)
    middle = np.array([0.0, basis.joints[HEAD][1] + 0.06, basis.joints[HEAD][2] + 0.03])
    open_ = openness(head.stand, head.normals, places, faces, middle, 0.24, size=340)
    # What lies below the border of the face is as open as what is above it, should it ever show.
    under = np.flatnonzero(head.under > 0.0)
    above = np.unique(head.faces[head.part < 2])
    open_[under] = np.maximum(open_[under], open_[above[cKDTree(head.stand[above]).query(head.stand[under])[1]]])
    open_ = F.softened(open_, head.faces, 2, 0.5)
    # On both sides of that border it is the same.
    beside = np.flatnonzero(~head.is_sheet & (head.seam > 0.0))
    nearest = above[cKDTree(head.stand[above]).query(head.stand[beside])[1]]
    open_[beside] += head.seam[beside] * (open_[nearest] - open_[beside])
    # Where the neck ends the body has its own.
    low = np.flatnonzero(head.above < 0.034)
    of_body = head.shoulders.of(head.shoulders(head.stand[low]), "openness")[:, 0]
    open_[low] += smooth(0.034, 0.004, head.above[low]) * (of_body - open_[low])
    # Corners with one place in the picture each.
    tris = head.faces
    key = np.concatenate([tris.reshape(-1, 1), np.round(head.uv.reshape(-1, 2) * 32768)], 1).astype(np.int64)
    _, first, corner = np.unique(key, axis=0, return_index=True, return_inverse=True)
    who = tris.reshape(-1)[first]
    number = rows.add(head.ways, head.leans)
    surface.add(
        corner.reshape(-1, 3), places=(head.stand - head.build * head.heavier)[who], normals=head.normals[who], uv=head.uv.reshape(-1, 2)[first],
        weights=head.weights[who], openness=open_[who], heavier=head.heavier[who], stuff=np.where(head.cap, C.CAP, C.FINE)[who], moves=number[who],
        wet=head.of(head.wetness())[who], hair=(~head.is_sheet)[who].astype(float),
    )
    if head.person.get("bun"):
        below_bun(head, surface, open_)
    eyes(head, surface, (head.stand, head.faces))
    lashes(head, surface, rows)
    mouth(head, surface, rows)
    things(head, surface, body)
    lists, corners = surface.all()
    order, most = F.four(np.maximum(np.concatenate([lists["weights"], np.zeros((surface.count, 1))], 1), 0.0))
    ring = fit.now[fit.base.mouth[1]]
    lips = head.on_body(np.array([[0.5 * (ring[10, 0] + ring[28, 0]), 0.5 * (ring[0, 1] + ring[19, 1]), ring[0, 2]]]))[0]
    nose = head.on_body(fit.now[[W.NOSE_TIP]])[0]
    swing = basis.joints[HEAD] + [0.0, 0.005, -0.06]
    shown = lambda light: F.shown(np.asarray(light)).round().astype(int).tolist()
    header = dict(
        name=name, kind="cast", sex=head.person["sex"], size=[SIDE, SIDE], tall=float(head.stand[:, 1].max()),
        eyes=[[float(x) for x in at + [0.0, 0.0, size]] for at, size in balls], mouth=[float(x) for x in lips],
        nose=[float(x) for x in nose],
        balls=[[*(float(x) for x in at), float(size)] for at, size in balls], hair=shown(head.tone), skin=shown(head.skin),
        bones=[dict(name="Swing", parent="Head", at=[float(x) for x in swing])],
    )
    if head.laid:
        # Hair that ends high up leaves the end of the neck free.
        header["nape"] = 1.0
    if "iris" in head.person:
        header["iris"] = float(head.person["iris"])
    F.write(
        os.path.join(head.out, f"cast-{name}.part"), header,
        dict(
            places=lists["places"].astype(np.float32), normals=lists["normals"].astype(np.float32), uv=lists["uv"].astype(np.float32),
            bones=order, weights=most, openness=lists["openness"].astype(np.float32), heavier=lists["heavier"].astype(np.float32),
            corners=corners.reshape(-1).astype(np.uint32), off=np.full(surface.count, -1.0, np.float32), stuff=lists["stuff"].astype(np.uint8),
            moves=lists["moves"].astype(np.uint32), shapes=np.concatenate(rows.lists).astype(np.float32),
            wet=lists["wet"].astype(np.float32), hair=lists["hair"].astype(np.float32),
        ),
    )
    kinds = {it: int((lists["stuff"][corners[:, 0]] == it).sum()) for it in np.unique(lists["stuff"])}
    print(f"{name}: {len(corners)} triangles, {surface.count} corners, {rows.count} of them move, by material {kinds}, skin {header['skin']}, hair {header['hair']}, {header['tall']:.3f} m tall", flush=True)
