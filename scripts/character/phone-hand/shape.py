"""From the pose to the surface of the hand: a fine mesh, pressed against the phone, and as many triangles
as we may have, most of them where one looks."""

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import phone
from arm import FINGERS, smooth, unit
from mesh import Evener, Finer, between, edges_of, halved, normals_of, triangles_of

# From here the game looks at the phone.
EYE = np.array([-0.131, 0.030, 0.330])


class Surface:
    """The arm after two steps of making it finer. `rest` are its places before it was bent, `places` those
    around the phone, `follows` says how much of each bone is in each place."""

    def __init__(self, arm, bent):
        self.arm = arm
        self.one = Finer(arm.faces, len(arm.places))
        self.two = Finer(self.one.faces, self.one.size)
        self.rest, self.places, self.follows = self.fine(arm.places), self.fine(bent), self.fine(arm.follows)
        self.follows /= self.follows.sum(1, keepdims=True)
        self.faces = self.two.faces
        self.triangles = triangles_of(self.faces, self.places)
        # On which nail each face lies, or -1.
        nail = np.full(len(arm.faces), -1)
        for index, own in enumerate(arm.nails):
            nail[own] = index
        self.nail = nail.repeat(16)

    def rounded(self, rounds=14):
        """Takes the edges off the finger tips, which are cut a little roughly on the mesh. The bent hand
        and the one at rest are treated alike."""
        much = np.zeros(len(self.rest))
        for finger in FINGERS:
            it = self.arm.index(finger + "3")
            head, tail = self.arm.heads[it], self.arm.tails[it]
            share = (self.rest - head) @ (tail - head) / ((tail - head) @ (tail - head))
            much += (self.follows[:, it] > 0.5) * smooth(0.25, 0.6, share)
        even = Evener(self.faces, len(self.rest))
        for name in ("rest", "places"):
            places = getattr(self, name)
            soft = even(places, rounds, 0.5, much)
            # What that takes away from the size of the tips they get back.
            back = even(places - soft, 6, 0.5)
            setattr(self, name, soft + 0.85 * back * much[:, None])

    def fine(self, values):
        return self.two(self.one(values))

    def pressed(self, places, deepest=0.0002, rounds=30):
        """Soft skin gives way where the phone is, and what lies beside it gives way with it."""
        even = Evener(self.faces, len(places))
        moved = np.zeros_like(places)
        for _ in range(rounds):
            now = places + moved
            far = phone.distance(now)
            inside = far < -deepest
            if not inside.any():
                break
            moved[inside] += (-deepest - far[inside])[:, None] * phone.outwards(now[inside])
            near = phone.distance(places + moved)
            soft = smooth(0.012, 0.0, near)[:, None]
            moved += 0.5 * soft * (even.mean(moved) - moved)
        now = places + moved
        far = phone.distance(now)
        inside = far < -deepest
        now[inside] += (-deepest - far[inside])[:, None] * phone.outwards(now[inside])
        return now

    def seen(self, places, faces, heights=(-0.10, 0.0, 0.16), sides=(-0.16, 0.0, 0.16)):
        """Which faces somebody sees who holds the phone in front of their eyes, or not quite."""
        tree = BVHTree.FromPolygons(places.tolist(), faces.tolist())
        middle = places[faces].mean(1)
        a, b, c, d = (places[faces[:, it]] for it in range(4))
        side = unit(np.cross(c - a, d - b))
        result = np.zeros(len(faces), bool)
        for x in sides:
            for y in heights:
                eye = np.array([x, y, 0.31])
                way = eye - middle
                far = np.linalg.norm(way, axis=1)
                way /= far[:, None]
                for it in np.flatnonzero(~result & ((side * way).sum(1) > -0.05)):
                    start = middle[it] + way[it] * 0.0004 + side[it] * 0.0003
                    # What the phone hides cannot be seen, either.
                    if tree.ray_cast(Vector(start), Vector(way[it]), far[it])[0] is None and not hidden(start, way[it]):
                        result[it] = True
        return result

    def thinned(self, most=38000):
        """The same surface with fine faces only where they are seen. Returns which of the fine places are
        used, and the triangles between them."""
        quads, count = self.two.old, self.two.count
        places = self.places[: self.two.size][:count]
        first = self.seen(places, quads)
        wanted = first.copy()
        for _ in range(2):
            touched = np.zeros(count, bool)
            touched[quads[wanted]] = True
            wanted |= touched[quads].any(1)
        down = -self.rest[:count][quads].mean(1)[:, 1]
        # The arm goes first, of which only the beginning is in the picture, then what only somebody would
        # see who looks from another side, and the hindmost before the others.
        near = self.seen(places, quads, (-0.02, 0.03, 0.08), (-0.18, -0.13, -0.07, 0.0))
        rank = 1.0 * first + 1.0 * near - 4.0 * smooth(0.02, 0.09, down) + 6.0 * places[quads].mean(1)[:, 2]
        own, edges = self.two.own, len(self.two.edges)
        while True:
            split = np.zeros(edges, bool)
            split[own[wanted]] = True
            extra = split[own].sum(1)
            size = np.where(wanted, 8, np.where(extra > 0, 4 + extra, 2)).sum()
            if size <= most:
                break
            # Too many: what counts least goes first.
            order = np.flatnonzero(wanted)
            wanted[order[np.argsort(rank[order])[: max(20, (size - most) // 7)]]] = False
        middle = count + edges + np.arange(len(quads))
        rows = [triangles_of(self.faces.reshape(-1, 4, 4)[wanted].reshape(-1, 4), self.places)]
        plain = ~wanted & (extra == 0)
        # Whole quads have their own corners, which lie where the finer surface has them.
        rows.append(triangles_of(quads[plain], self.places))
        for face in np.flatnonzero(~wanted & (extra > 0)):
            ring = []
            for side in range(4):
                ring.append(quads[face, side])
                if split[own[face, side]]:
                    ring.append(count + own[face, side])
            rows.append(np.array([[middle[face], ring[it - 1], ring[it]] for it in range(len(ring))]))
        triangles = np.concatenate(rows)
        used, turned = np.unique(triangles), np.full(len(self.places), -1)
        turned[used] = np.arange(len(used))
        return used, turned[triangles]


def rounder(its, triangles, most=44900):
    """Splits the edges that miss the round surface by the most, as somebody sees it who looks from where the
    game does. `its` are the numbers at the corners. All that ends with a star are places, whose new
    corners come to lie on the round surface, and the others are evened out."""
    rounds = 3
    for number in range(rounds):
        # Not all at once, so that the longest can be halved again.
        room = (most - len(triangles)) // (rounds - number)
        if room < 20:
            break
        places = its["places*"]
        normals = {name: normals_of(it, triangles) for name, it in its.items() if name.endswith("*")}
        edges, own, _ = edges_of(triangles)
        a, b = edges.T
        long = np.linalg.norm(places[a] - places[b], axis=1)
        bent = np.arccos(np.clip((normals["places*"][a] * normals["places*"][b]).sum(1), -1.0, 1.0))
        miss = 1000.0 * long * bent / 8.0
        # It shows on the outline, a little on what looks this way, and not at all on what looks away.
        middle = 0.5 * (places[a] + places[b])
        facing = (0.5 * (normals["places*"][a] + normals["places*"][b]) * unit(EYE - middle)).sum(1)
        down = -0.5 * (its["rest*"][a] + its["rest*"][b])[:, 1]
        behind = (np.abs(middle[:, 0]) < phone.HALF[0] - 0.006) & (middle[:, 2] < -phone.THICK)
        counts = (0.25 + 0.75 * smooth(0.6, 0.3, np.abs(facing))) * smooth(-0.35, -0.05, facing) * smooth(0.10, 0.04, down) * ~behind
        miss = np.where(long > 0.0008, miss * counts, 0.0)
        # Each split makes two triangles more.
        chosen = np.zeros(len(edges), bool)
        order = np.argsort(-miss)[: room // 2]
        chosen[order[miss[order] > 0.012]] = True
        if not chosen.any():
            break
        triangles, pairs = halved(triangles, chosen, len(places))
        for name, it in its.items():
            new = between(it, normals[name], pairs) if name in normals else it[pairs].mean(1)
            if name == "places*" or name.startswith("key_"):
                # The phone is just as hard here.
                far = phone.distance(new)
                inside = far < -0.0002
                new[inside] += (-0.0002 - far[inside])[:, None] * phone.outwards(new[inside])
            its[name] = np.concatenate([it, new])
        print(f"{chosen.sum()} edges halved that missed the surface by up to {miss.max():.3f} mm, the last ones by {miss[chosen].min():.3f}")
    return its, triangles


def hidden(start, way):
    """Whether the phone lies in the way."""
    if way[2] < 1e-6:
        return False
    for z in (-0.0085, 0.0):
        if start[2] < z:
            at = start + way * (z - start[2]) / way[2]
            if abs(at[0]) < phone.HALF[0] - 0.001 and abs(at[1] - phone.MIDDLE[1]) < phone.HALF[1] - 0.001:
                return True
    return False


def save(pose, out):
    """The surface that goes into the game, and all that the painter wants to know about it."""
    from arm import Arm
    from relief import Relief

    arm, it = Arm(), np.load(pose)
    hand = Surface(arm, it["places"])
    hand.rounded()
    relief = Relief(arm, hand.rest, triangles_of(hand.faces))
    triangles = triangles_of(hand.faces)
    rest_normals = normals_of(hand.rest, triangles)
    high = 0.001 * relief.large(hand.rest, rest_normals, hand.follows)
    smooth_ = hand.places.copy()

    def finished(places):
        """With all that stands out, and pressed against the phone."""
        full = places + high[:, None] * normals_of(places, triangles)
        done = hand.pressed(full)
        return done, np.linalg.norm(done - full, axis=1)

    hand.places, moved = finished(smooth_)
    print(f"pressed in by up to {1000 * moved.max():.1f} mm, {(moved > 0.0001).sum()} of {len(moved)} places")
    base = hand.places - high[:, None] * normals_of(smooth_, triangles)
    used, thin = hand.thinned()
    seen = np.zeros(len(hand.places), bool)
    # What is painted finely: all that shows from around the place of the game's eye, and from the front.
    seen[hand.faces[hand.seen(hand.places, hand.faces, (-0.06, 0.03, 0.12), (-0.19, -0.13, -0.06, 0.0, 0.05))]] = True
    keys = {}
    for name in ("up", "down", "left", "right", "press"):
        to, _ = finished(smooth_ + hand.fine(it["bent_" + name]) - hand.fine(it["places"]))
        move = (to - hand.places)[used]
        still = np.linalg.norm(move, axis=1) < 5e-6
        move[still] = 0.0
        keys["key_" + name] = move
        print(f"{name}: moves {(~still).sum()} places by up to {1000 * np.linalg.norm(move, axis=1).max():.1f} mm")
    its = {"places*": hand.places[used], "base*": base[used], "rest*": hand.rest[used], "follows": hand.follows[used], "seen": seen[used].astype(float), "pressed": moved[used]}
    its.update({name + "*": hand.places[used] + move for name, move in keys.items()})
    its, thin = rounder(its, thin)
    its = {name.rstrip("*"): it for name, it in its.items()}
    for name in keys:
        its[name] = its[name] - its["places"]
        its[name][np.linalg.norm(its[name], axis=1) < 5e-6] = 0.0
    np.savez(out, triangles=thin, along=-its["rest"][:, 1], whole_rest=hand.rest, whole_triangles=triangles, **its)
    print(f"{len(its['places'])} places and {len(thin)} triangles")
