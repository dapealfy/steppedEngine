"""Finds out how the hand holds the phone: turns every joint until the fingers lie on its left edge, the ball
of the thumb behind its right one and the thumb along that, with its pad on the button that turns the phone on
and off. Then the same for five places on the glass that the thumb reaches from there.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import phone
from arm import B, FINGERS, NAMES, PARENTS, Arm, smooth, unit

DEGREE = np.pi / 180.0
# From here the game looks at the phone.
EYE = np.array([-0.131, 0.030, 0.330])


def turn(way):
    """The rotation matrix of a turn around `way` by its length."""
    angle = np.linalg.norm(way)
    return np.eye(3) if angle < 1e-12 else B.rotation(way / angle, angle)


class Hold:
    """The joints of the arm, and what a good hold is.

    `goal` says for each finger where the middle of its pad goes, which way the pad looks, and how much
    that counts. `ease` are the angles that a joint has when nothing pulls at it, in degrees, and how far
    from that it likes to go."""

    def __init__(self, arm, wish):
        self.arm, self.wish = arm, wish
        self.axes = {}
        for finger, nails in zip(FINGERS, arm.nails):
            nail = unit(arm.side[nails].mean(0))
            for joint in (1, 2, 3):
                it = arm.index(f"{finger}{joint}")
                along = unit(arm.tails[it] - arm.heads[it])
                out = unit(-nail + along * (nail @ along))
                self.axes[f"{finger}{joint}"] = (unit(np.cross(along, out)), out, along)
        self.pads, self.tips = {}, {}
        for finger in FINGERS:
            it = arm.index(finger + "3")
            _, out, along = self.axes[finger + "3"]
            mine = np.flatnonzero(arm.follows[:, it] > 0.6)
            off = arm.places[mine] - arm.heads[it]
            long = (off @ along).max()
            share = (off @ along) / long
            near = np.abs(share - wish["pads"].get(finger, 0.62)) < 0.16
            pad = mine[near & (off @ out > np.quantile(off[near] @ out, 0.80))]
            self.pads[finger] = pad
            if finger == "thumb":
                # What touches the glass when only the end of the thumb gets there.
                near = np.abs(share - 0.80) < 0.14
                self.pads["thumb end"] = mine[near & (off @ out > np.quantile(off[near] @ out, 0.75))]
            self.tips[finger] = mine[share > 0.93]
        self.names = ["x", "y", "z", "rx", "ry", "rz", "palm4", "palm5"]
        for finger in FINGERS[1:]:
            self.names += [f"{finger} bend1", f"{finger} aside", f"{finger} roll", f"{finger} bend2", f"{finger} bend3"]
        self.names += ["thumb bend1", "thumb aside1", "thumb roll", "thumb bend2", "thumb aside2", "thumb bend3"]
        self.names += ["wrist bend", "wrist aside", "wrist roll"]
        self.base = wish["frame"]
        self.last = {f: np.flatnonzero(arm.follows[:, arm.index(f + "3")] > 0.5) for f in FINGERS}

    def bones(self, x):
        """Where each bone goes: a turn and a move for each."""
        v = dict(zip(self.names, x))
        own = {}
        z = np.array([0.0, 0.0, 1.0])
        a = lambda name: self.axes[name]
        for finger in FINGERS[1:]:
            f, out, along = a(finger + "1")
            own[finger + "1"] = turn(out * v[f"{finger} aside"]) @ turn(f * v[f"{finger} bend1"]) @ turn(along * v[f"{finger} roll"])
            own[finger + "2"] = turn(a(finger + "2")[0] * v[f"{finger} bend2"])
            own[finger + "3"] = turn(a(finger + "3")[0] * v[f"{finger} bend3"])
        f, out, along = a("thumb1")
        own["thumb1"] = turn(out * v["thumb aside1"]) @ turn(f * v["thumb bend1"]) @ turn(along * v["thumb roll"])
        f, out, along = a("thumb2")
        own["thumb2"] = turn(out * v["thumb aside2"]) @ turn(f * v["thumb bend2"])
        own["thumb3"] = turn(a("thumb3")[0] * v["thumb bend3"])
        side = np.array([1.0, 0.0, 0.0])
        own["palm4"] = turn(side * v["palm4"])
        own["palm5"] = turn(side * v["palm5"])
        turns, moves = np.zeros((len(NAMES), 3, 3)), np.zeros((len(NAMES), 3))
        for index, name in enumerate(NAMES):
            if name == "forearm":
                continue
            if name == "wrist":
                turns[index] = self.base @ turn(np.array([v["rx"], v["ry"], v["rz"]]))
                moves[index] = [v["x"], v["y"], v["z"]]
                continue
            above, head = PARENTS[index], self.arm.heads[index]
            turns[index] = turns[above] @ own.get(name, np.eye(3))
            moves[index] = turns[above] @ head + moves[above] - turns[index] @ head
        # The arm hangs on the hand the other way round. The wrist is the origin at rest.
        hand = NAMES.index("wrist")
        turns[0] = turns[hand] @ turn(side * v["wrist bend"]) @ turn(z * v["wrist aside"]) @ turn(np.array([0.0, 1.0, 0.0]) * v["wrist roll"])
        moves[0] = moves[hand]
        return turns, moves

    def placed(self, x):
        turns, moves = self.bones(x)
        alone = np.einsum("bij,nj->nbi", turns, self.arm.places) + moves
        return np.einsum("nb,nbi->ni", self.arm.follows, alone), turns, moves

    def bent(self, x):
        """The same with joints that keep their thickness."""
        turns, moves = self.bones(x)
        return B.bend(self.arm.places, self.arm.follows, turns, moves), turns, moves

    def rest(self, x, tell=False):
        """All that is wrong with a pose, as one list of numbers."""
        places, turns, _ = self.placed(x)
        far = phone.distance(places)
        wish, parts = self.wish, {}
        # Lengths count in millimetres.
        inside = np.minimum(far + wish.get("soft", 0.0008), 0.0) * 1000.0
        inside = np.where(self.arm.follows[:, 0] > 0.5, 0.0, inside)
        parts["inside"] = wish.get("solid", 1.0) * inside
        for finger, (at, out, much_at, much_out, touch) in wish["goal"].items():
            pad = places[self.pads["thumb end" if finger == "thumb" and wish.get("reach") else finger]].mean(0)
            parts[finger + " at"] = np.array(much_at) * (pad - at) * 1000.0
            it = self.arm.index(finger + "3")
            parts[finger + " looks"] = much_out * (turns[it] @ self.axes[finger + "3"][1] - unit(np.array(out)))
            if touch is not None:
                parts[finger + " touches"] = 2.0 * (far[self.last[finger]].min(keepdims=True) * 1000.0 - touch)
        for finger, (way, much) in wish.get("points", {}).items():
            it = self.arm.index(finger + "3")
            parts[finger + " points"] = much * (turns[it] @ self.axes[finger + "3"][2] - unit(np.array(way)))
        own = self.arm.index
        for name, touch, much in wish.get("lies", ()):
            mine = self.arm.follows[:, own(name)] > 0.6
            parts[name + " lies"] = much * (far[mine].min(keepdims=True) * 1000.0 - touch)
        if "ends" in wish:
            # How far in over the glass the thumb comes, as the game sees it, and how far out to the right.
            to, out, much = wish["ends"]
            thumb = places[self.arm.follows[:, [own("thumb2"), own("thumb3")]].sum(1) > 0.5]
            front = thumb[thumb[:, 2] > 0.0008]
            seen = front[:, 0] + (front[:, 0] - EYE[0]) * front[:, 2] / (EYE[2] - front[:, 2]) if len(front) else np.array([1.0])
            gap = (seen.min() - to) * 1000.0
            parts["thumb ends"] = much * np.array([gap if wish.get("reach") else min(gap, 0.0), max(thumb[:, 0].max() - out, 0.0) * 1000.0])
        at, much = wish["wrist"]
        parts["wrist"] = much * (np.asarray(x[:3]) - at) * 1000.0
        way = turns[0] @ np.array([0.0, -1.0, 0.0])
        parts["arm"] = wish["arm"][1] * (way - unit(np.array(wish["arm"][0])))
        ease = []
        for value, name in zip(x, self.names):
            if name in wish["ease"]:
                usual, wide = wish["ease"][name]
                ease.append((value / DEGREE - usual) / wide)
        parts["ease"] = np.array(ease)
        over = []
        for value, name in zip(x, self.names):
            for kind, (low, high) in wish["limits"].items():
                if name.endswith(kind):
                    over.append(max(value / DEGREE - high, 0.0) + min(value / DEGREE - low, 0.0))
        parts["limits"] = 0.5 * np.array(over)
        if tell:
            for name, it in parts.items():
                print(f"   {name:16s} {float((it**2).sum()):8.2f}", np.round(it, 2) if len(it) < 4 else "")
        return np.concatenate(list(parts.values()))

    def solve(self, x, rounds=60, tell=True, free=None):
        """The best pose near `x`. `free` are the numbers of the joints that may turn, or all."""
        damp, rest = 1.0, self.rest(x)
        cost = float(rest @ rest)
        free = np.arange(len(x)) if free is None else np.asarray(free)
        for step in range(rounds):
            slope = np.zeros((len(rest), len(x)))
            for index in free:
                near = x.copy()
                h = 1e-6 if index < 3 else 1e-5
                near[index] += h
                slope[:, index] = (self.rest(near) - rest) / h
            size = (slope**2).sum(0) + 1e-9
            for _ in range(8):
                move = np.zeros(len(x))
                own = slope[:, free]
                move[free] = -np.linalg.solve(own.T @ own + damp * np.diag(size[free]), own.T @ rest)
                move[3:] = np.clip(move[3:], -0.35, 0.35)
                new = self.rest(x + move)
                if new @ new < cost:
                    break
                damp *= 4.0
            else:
                break
            gain = cost - float(new @ new)
            x, rest, cost = x + move, new, float(new @ new)
            damp = max(damp * 0.3, 1e-6)
            if gain < 1e-5 * cost:
                break
        if tell:
            print(f"solved after {step + 1} rounds, {cost:.2f} is left")
        return x


def usual():
    """What we want: the phone in the palm, the fingers around its left edge, the thumb along its right one."""
    along = unit(np.array([-0.66, 0.74, 0.08]))
    palm = np.array([-0.40, -0.05, 0.90])
    palm = unit(palm - along * (palm @ along))
    # Columns: where x (side of the thumb), y (fingers) and z (out of the palm) of the hand go.
    frame = np.stack([np.cross(along, palm), along, palm], 1)
    # For each finger: where the part of its pad goes that holds the phone, which way that looks, how much
    # both count, and how deep it is pressed in, in millimetres. Then which way its last joint points.
    left = -phone.HALF[0]
    goal, points, firm = {}, {}, (0.8, 0.5, 0.6)
    for finger, high, way in (
        ("index", 0.0120, (-0.42, 0.46, 0.78)), ("middle", -0.0085, (-0.40, 0.30, 0.86)),
        ("ring", -0.0290, (-0.34, 0.22, 0.91)), ("little", -0.0490, (-0.26, 0.16, 0.95)),
    ):
        way = unit(np.array(way))
        out = np.array([0.85, 0.0, 0.50])
        goal[finger] = ((left, high, -0.0050), out - way * (out @ way), firm, 3.0, -1.1)
        points[finger] = (way, 8.0)
    # The thumb lies along the right side, with its nail outwards and a little to the front.
    goal["thumb"] = ((phone.HALF[0] - 0.0002, phone.POWER[0], phone.DEEP_IN), (-0.93, -0.05, -0.36), (1.2, 0.8, 1.2), 7.0, -0.8)
    points["thumb"] = ((-0.05, 0.97, 0.20), 7.0)
    ease = {
        "palm4": (4, 4), "palm5": (8, 6),
        "thumb bend1": (0, 15), "thumb aside1": (0, 14), "thumb roll": (-6, 14), "thumb bend2": (8, 9), "thumb aside2": (0, 3), "thumb bend3": (14, 9),
        "wrist bend": (0, 18), "wrist aside": (0, 14), "wrist roll": (0, 25),
    }
    for finger, first in (("index", 18), ("middle", 24), ("ring", 28), ("little", 30)):
        ease[f"{finger} bend1"] = (first, 9)
        ease[f"{finger} aside"] = (0, 6)
        ease[f"{finger} roll"] = (0, 4)
        ease[f"{finger} bend2"] = (42, 14)
        ease[f"{finger} bend3"] = (32, 7)
    return dict(
        frame=frame, goal=goal, ease=ease, points=points, arm=((0.56, -0.80, 0.22), 6.0), wrist=((0.0700, -0.1070, -0.036), 0.4), ends=(0.0343, 0.0580, 3.0),
        pads={"index": 0.42, "middle": 0.42, "ring": 0.42, "little": 0.45, "thumb": 0.62},
        lies=(("index2", -0.3, 0.8), ("middle2", -0.3, 0.8), ("ring2", -0.3, 0.8), ("thumb1", 0.0, 1.5)), solid=1.0, soft=0.0012,
        limits={" bend1": (-25.0, 85.0), "index bend2": (5.0, 100.0), "middle bend2": (5.0, 100.0), "ring bend2": (5.0, 100.0), "little bend2": (5.0, 100.0),
                "index bend3": (-5.0, 65.0), "middle bend3": (-5.0, 65.0), "ring bend3": (-5.0, 65.0), "little bend3": (-5.0, 65.0),
                " aside": (-18.0, 18.0), "thumb bend2": (-10.0, 55.0), "thumb bend3": (-15.0, 60.0), "thumb roll": (-60.0, 10.0), "thumb aside1": (-35.0, 35.0), "thumb aside2": (-4.0, 10.0)},
    )


def start(hold):
    x = np.zeros(len(hold.names))
    x[:3] = [0.066, -0.105, -0.030]
    for index, name in enumerate(hold.names):
        if name in hold.wish["ease"]:
            x[index] = hold.wish["ease"][name][0] * DEGREE
    return x


def find(hold, tries=6):
    """The best of what comes out from several beginnings."""
    luck, best, lies = np.random.default_rng(5), None, hold.wish["lies"]
    for number in range(tries):
        x = start(hold)
        if number:
            x[:3] += luck.normal(0.0, 0.008, 3)
            x[3:] += luck.normal(0.0, 8.0 * DEGREE, len(x) - 3)
        # First as if there were no phone, which then gets more and more solid.
        for solid in (0.0, 0.05, 0.2, 0.6, 1.5):
            hold.wish["solid"], hold.wish["lies"] = solid, lies if solid > 0.1 else ()
            x = hold.solve(x, 40, tell=False)
        rest = hold.rest(x)
        cost = float(rest @ rest)
        print(f"try {number}: {cost:.1f} is left", flush=True)
        if best is None or cost < best[0]:
            best = (cost, x)
    return best[1]


# Where the thumb goes from there: how far up from the button its end touches the glass, how far in over the page
# it comes, as the game sees it, in units of the page (300 wide), and which way it points.
REACH = {
    "press": (-0.0015, 259.0, (-0.62, 0.78, 0.10)), "up": (0.0045, 264.0, (-0.46, 0.88, 0.10)), "down": (-0.0075, 259.0, (-0.76, 0.64, 0.10)),
    "left": (-0.0015, 247.0, (-0.68, 0.73, 0.10)), "right": (-0.0015, 284.0, (-0.46, 0.88, 0.12)),
}


def reaching(hold, x):
    """The same hold with the thumb on the glass: off the side, over the edge, and its end on the margin."""
    those = [index for index, name in enumerate(hold.names) if name.startswith("thumb")]
    usual_, result = hold.wish, {}
    for name, (up, page, points) in REACH.items():
        to = (page / 300.0 - 0.5) * phone.WIDE
        at = np.array([to + 0.0045, phone.POWER[0] + up, 0.0])
        wish = dict(usual_, reach=True, lies=(), points={"thumb": (points, 4.0)})
        wish["ease"] = {"thumb bend1": (6, 16), "thumb aside1": (0, 14), "thumb roll": (-20, 16), "thumb bend2": (15, 14), "thumb aside2": (0, 6), "thumb bend3": (28, 14)}
        wish["limits"] = dict(usual_["limits"], **{"thumb bend2": (-2.0, 55.0), "thumb bend3": (4.0, 60.0)})
        hold.wish, own = wish, x.copy()
        if result:
            # The others are like the first one, so that the thumb does not turn differently for each key.
            own = result["press"].copy()
            wish["ease"] = {hold.names[it]: (own[it] / DEGREE, 8.0) for it in those}
        # First high above the glass, and then down on it, so that the edge does not end up inside of the thumb.
        way = (-0.35, -0.25, -0.90)
        for high, solid in ((0.014, 0.0), (0.008, 0.3), (0.003, 1.0), (0.0, 2.0), (0.0, 4.0)):
            wish["solid"] = solid
            if high:
                wish.pop("ends", None)
                wish["goal"] = {"thumb": (at + [0.0, 0.0, high], way, (1.5, 1.5, 1.5), 3.0, None)}
            else:
                wish["ends"] = (to, 0.0620, 2.5)
                wish["goal"] = {"thumb": (at, way, (0.0, 3.5, 0.0), 3.0, -0.6)}
            own = hold.solve(own, 40, tell=False, free=those)
        result[name] = own
        rest = hold.rest(own)
        places = hold.bent(own)[0]
        print(f"{name}: {float(rest @ rest):.1f} is left, deepest {1000 * phone.distance(places)[hold.last['thumb']].min():.1f} mm;", " ".join(f"{hold.names[it][6:]} {own[it] / DEGREE:.0f}" for it in those))
    hold.wish = usual_
    return result


def save(out):
    arm = Arm()
    hold = Hold(arm, usual())
    x = find(hold)
    hold.rest(x, tell=True)
    for name, value in zip(hold.names, x):
        print(f"{name:14s} {value * 1000 if name in 'xyz' else value / DEGREE:7.1f}")
    places, turns, moves = hold.bent(x)
    print("deepest", 1000 * phone.distance(places).min(), "mm")
    bent = {"bent_" + name: hold.bent(own)[0] for name, own in reaching(hold, x).items()}
    np.savez(out, x=x, places=places, turns=turns, moves=moves, faces=arm.faces, **bent)


if __name__ == "__main__":
    save(sys.argv[1])
