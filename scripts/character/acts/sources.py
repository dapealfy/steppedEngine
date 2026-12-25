"""Where movement comes from, carried over to our skeletons: recordings of real people, and
clips from Tripo, which are either ready-made ones on a model with bones, or made from text."""

import json
import struct
from functools import lru_cache

import numpy as np

from body import RATE, STILL, Body
from recordings import Recording
from rigs import ROOT, SIDES, X, Y, Z, about, back, chain, frame, mul, rot, unit
from turns import mixed, of_axes, steady

RECORDINGS = ROOT / "assets" / "downloads" / "moves"
CLIPS = ROOT / "assets" / "downloads" / "acts"

# How the parts of each source are called. The trunk: pelvis, belly, chest, neck and head.
PARTS = {
    "text": dict(
        trunk=("Hips", "Spine1", "Spine2", "Chest", "Neck1", "Head"),
        arm=("{}Shoulder", "{}Arm", "{}ForeArm", "{}Hand"),
        leg=("{}Leg", "{}Shin", "{}Foot", "{}ToeBase"),
        sides=dict(Left="Left", Right="Right"),
    ),
    "preset": dict(
        trunk=("Pelvis", "Waist", "Spine01", "Spine02", "NeckTwist01", "Head"),
        arm=("{}_Clavicle", "{}_Upperarm", "{}_Forearm", "{}_Hand"),
        leg=("{}_Thigh", "{}_Calf", "{}_Foot", "{}_ToeBase"),
        sides=dict(Left="L", Right="R"),
    ),
    "recording": dict(
        trunk=("Hips", "Spine", "Spine", "Spine1", "Neck", "Head"),
        arm=("{}Shoulder", "{}Arm", "{}ForeArm", "{}Hand"),
        leg=("{}UpLeg", "{}Leg", "{}Foot", "{}ToeBase"),
        sides=dict(Left="Left", Right="Right"),
    ),
}


# By how many degrees the parts of the back lean back in a clip from text when somebody in
# it just stands there. Our own are straight then.
LEANS = dict(text=(0.3, 1.5, 7.0, -2.0), preset=(0, 0, 0, 0), recording=(-3.0, -2.5, -2.0, -2.0))


class Source:
    """How joints have turned since rest and where they are, `RATE` times a second."""

    def __init__(self, kind, turns, places, rest):
        self.kind, self.turns, self.places, self.rest = kind, turns, places, rest
        self.count = len(next(iter(turns.values())))
        parts = PARTS[kind]
        self.trunk = parts["trunk"]
        self.arm = {s: [it.format(parts["sides"][s]) for it in parts["arm"]] for s, _ in SIDES}
        self.leg = {s: [it.format(parts["sides"][s]) for it in parts["leg"]] for s, _ in SIDES}
        thigh, shin, foot = self.leg["Left"][:3]
        long = lambda a, b: float(np.linalg.norm(rest[b] - rest[a]))
        self.long = long(thigh, shin) + long(shin, foot)

    def way(self, start, end):
        return unit(self.places[end] - self.places[start])

    def rested(self, start, end):
        return unit(self.rest[end] - self.rest[start])


@lru_cache(None)
def clip(name):
    """A clip out of the folder of downloads, by the name of its folder."""
    data = (CLIPS / name / "clip.glb").read_bytes()
    length = struct.unpack("<I", data[12:16])[0]
    file, body = json.loads(data[20 : 20 + length]), data[28 + length :]
    nodes = file["nodes"]
    above = {child: n for n, it in enumerate(nodes) for child in it.get("children", [])}

    def numbers(which):
        it = file["accessors"][which]
        view = file["bufferViews"][it["bufferView"]]
        width = dict(SCALAR=1, VEC3=3, VEC4=4, MAT4=16)[it["type"]]
        start = view.get("byteOffset", 0) + it.get("byteOffset", 0)
        return np.frombuffer(body, "<f4", it["count"] * width, start).reshape(it["count"], width).astype("f8")

    moves = file["animations"][0]
    times = numbers(moves["samplers"][0]["input"])[:, 0]
    count = int(round((times[-1] - times[0]) * RATE)) + 1
    at = np.arange(count) / RATE + times[0]
    turn = [np.tile(it.get("rotation", STILL), (count, 1)).astype("f8") for it in nodes]
    place = [np.tile(it.get("translation", [0, 0, 0]), (count, 1)).astype("f8") for it in nodes]
    spot = np.clip(np.searchsorted(times, at) - 1, 0, len(times) - 2)
    share = np.clip((at - times[spot]) / (times[spot + 1] - times[spot]), 0, 1)
    for channel in moves["channels"]:
        what = moves["samplers"][channel["sampler"]]
        value, node, path = numbers(what["output"]), channel["target"]["node"], channel["target"]["path"]
        if path == "rotation":
            value = steady(unit(value))
            turn[node] = mixed(value[spot], value[spot + 1], share)
        elif path == "translation":
            place[node] = value[spot] + (value[spot + 1] - value[spot]) * share[:, None]
    order = sorted(range(len(nodes)), key=lambda n: depth(above, n))
    whole, where = {}, {}
    for n in order:
        p = above.get(n)
        whole[n] = turn[n] if p is None else mul(whole[p], turn[n])
        where[n] = place[n] if p is None else where[p] + rot(whole[p], place[n])
    kind = "text" if "Hips" in {it["name"] for it in nodes} else "preset"
    rest_turn, rest_place = {}, {}
    if kind == "text":
        # Everything is unturned at rest, with the arms out to the sides.
        for n in order:
            p = above.get(n)
            rest_turn[n] = STILL
            rest_place[n] = np.zeros(3) if p is None else rest_place[p] + np.array(nodes[n].get("translation", [0, 0, 0]))
    else:
        skin = file["skins"][0]
        for n, m in zip(skin["joints"], numbers(skin["inverseBindMatrices"])):
            m = np.linalg.inv(m.reshape(4, 4).T)
            size = np.linalg.norm(m[:3, 0])
            rest_turn[n], rest_place[n] = of_axes(*(m[:3, :3] / size).T), m[:3, 3]
    names = {it["name"]: n for n, it in enumerate(nodes)}
    # Models with bones look along x there.
    round_ = about(Y, np.array(-np.pi / 2 if kind == "preset" else 0.0))
    turns = {name: chain(round_, whole[n], back(rest_turn[n]), back(round_)) for name, n in names.items() if n in rest_turn}
    places = {name: rot(round_, where[n]) for name, n in names.items()}
    return Source(kind, turns, places, {name: rot(round_, rest_place[n]) for name, n in names.items() if n in rest_place})


def depth(above, node):
    steps = 0
    while node in above:
        node, steps = above[node], steps + 1
    return steps


@lru_cache(None)
def recording(name):
    it = Recording(RECORDINGS, name)
    count = int(it.seconds * RATE)
    piece = it.between(0, (count - 1) / RATE, 1.0)
    names = list(it.index)
    turns = {n: piece.turn(n) for n in names}
    return Source("recording", turns, {n: piece.at(n) for n in names}, {n: it.rest[it.index[n]] for n in names})


def carried(source, rig, start=0.0, end=None, tempo=1.0):
    """The movement of a source on one of our skeletons, from one of its seconds to another.
    Bones point where they do there, with our own lengths, and the hips are as high above
    the ground as our legs are longer."""
    end = (source.count - 1) / RATE if end is None else end
    count = int(round((end - start) / tempo * RATE)) + 1
    at = np.clip((start + np.arange(count) / RATE * tempo) * RATE, 0, source.count - 1.001)
    spot = at.astype(int)
    share = at - spot
    turned = lambda name: mixed(*(steady(source.turns[name])[spot + it] for it in (0, 1)), share)
    placed = lambda name: source.places[name][spot] * (1 - share[:, None]) + source.places[name][spot + 1] * share[:, None]
    way = lambda a, b: unit(placed(b) - placed(a))
    body = Body(rig, count)
    pelvis, belly, back_, chest, neck, head = (turned(it) for it in source.trunk)
    if source.kind == "recording":
        belly = mixed(pelvis, belly, 0.5)
    pelvis, belly, back_, chest = (
        mul(it, about(X, np.array(np.radians(lean)))) for it, lean in zip((pelvis, belly, back_, chest), LEANS[source.kind])
    )
    body["Hips"], body["Spine"], body["Spine1"], body["Spine2"] = pelvis, belly, back_, chest
    body["Neck"], body["Head"] = mixed(neck, head, 0.25), head
    for side, _ in SIDES:
        girdle, upper, fore, hand = source.arm[side]
        body[side + "Shoulder"] = mul(chest, mixed(np.tile(STILL, (count, 1)), mul(back(chest), turned(girdle)), 0.8))
        # Upper arm and forearm by where they point. The elbow says how they are rolled
        # when it is bent, and the turn of the upper arm when it is not.
        a, b = way(upper, fore), way(fore, hand)
        along = source.rested(upper, fore)
        rolled = rot(turned(upper), unit(np.cross(along, Z)))
        bends = np.cross(a, b)
        much = np.clip((np.linalg.norm(bends, axis=-1) - 0.10) / 0.35, 0, 1)[:, None]
        hinge = unit(unit(rolled) * (1 - much) + unit(bends) * much)
        rest = frame(rig.way(side + "Arm", side + "ForeArm"), rig.hinge[side])
        body[side + "Arm"] = mul(frame(a, hinge), back(rest))
        rest = frame(rig.way(side + "ForeArm", side + "Hand"), rig.hinge[side])
        body[side + "ForeArm"] = mul(frame(b, hinge), back(rest))
        points, palm = hand_at_rest(source, side)
        turn = turned(hand)
        body[side + "Hand"] = mul(frame(rot(turn, points), rot(turn, palm)), back(rig.hands[side]))
        held = body[side + "Hand"]
        for bone, name in enumerate(rig.names):
            if body.hangs(bone, rig.index[side + "Hand"]):
                body.turns[:, bone] = held
        body.roll(side)
        thigh, shin, foot, toes = source.leg[side]
        a, b = way(thigh, shin), way(shin, foot)
        ahead = unit(rot(turned(thigh), Z))
        bends = np.cross(a, b)
        much = np.clip((np.linalg.norm(bends, axis=-1) - 0.08) / 0.3, 0, 1)[:, None]
        # A knee bends backwards: it looks the other way from where the shin goes.
        ahead = unit(ahead * (1 - much) + unit(a - b) * much)
        body.leg(side, a, b, ahead)
        body[side + "Foot"], body[side + "ToeBase"] = turned(foot), turned(toes)
    # The middle between the hips' joints is what is as high as the legs are long.
    joints = (placed(source.leg["Left"][0]) + placed(source.leg["Right"][0])) / 2
    ours = (rig.at("LeftUpLeg") + rig.at("RightUpLeg")) / 2 - rig.at("Hips")
    body.hips = joints * rig.leg / source.long - rot(pelvis, ours)
    return body


@lru_cache(None)
def takes(path):
    """What the player knows already, take by take, as turns of the bones in their parents'
    frames."""
    data = path.read_bytes()
    length = struct.unpack("<I", data[12:16])[0]
    file, body = json.loads(data[20 : 20 + length]), data[28 + length :]

    def numbers(which):
        it = file["accessors"][which]
        view = file["bufferViews"][it["bufferView"]]
        kind, size = ("<i2", 32767.0) if it["componentType"] == 5122 else ("<f4", 1.0)
        width = dict(SCALAR=1, VEC3=3, VEC4=4)[it["type"]]
        return np.frombuffer(body, kind, it["count"] * width, view["byteOffset"]).reshape(it["count"], width) / size

    done = []
    for it in file["animations"]:
        tracks = {(c["target"]["node"], c["target"]["path"]): it["samplers"][c["sampler"]]["output"] for c in it["channels"]}
        done.append((it["name"], it["extras"], {key: numbers(which) for key, which in tracks.items()}))
    return [node["name"] for node in file["nodes"]], done


def taken(rig, name, kind="stand", circle=None):
    """A take of the player as it is in the game, on his own bones."""
    names, all_ = takes(ROOT / "assets" / "people" / "kupang-moves.glb")
    _, _, tracks = next(it for it in all_ if it[0] == name and it[1]["kind"] == kind and circle in (None, it[1]["circle"]))
    way, face = tracks[names.index("Way"), "translation"], tracks[names.index("Way"), "rotation"]
    body = Body(rig, len(way))
    body.hips = way + rot(face, tracks[0, "translation"])
    for bone, parent in enumerate(rig.parents):
        own = np.broadcast_to(tracks[bone, "rotation"], (len(way), 4))
        above = face if parent < 0 else mul(body.turns[:, parent], rig.turn[parent])
        body.turns[:, bone] = unit(mul(mul(above, own), back(rig.turn[bone])))
    return body


def lent(body, rig):
    """The same movement on the other skeleton: every bone points where it did, the hips are
    as high as the legs are long."""
    ours, it = body.rig, Body(rig, body.count)
    for name in ("Hips", "Spine", "Spine1", "Spine2", "Neck", "Head", "LeftShoulder", "RightShoulder"):
        it[name] = body[name]
    for side, _ in SIDES:
        for name, end, across in (
            ("Arm", "ForeArm", "hinge"), ("ForeArm", "Hand", "hinge"), ("UpLeg", "Leg", Z), ("Leg", "Foot", Z),
        ):
            a, b = side + name, side + end
            axis = (lambda r: getattr(r, across)[side]) if isinstance(across, str) else (lambda r: across)
            it[a] = mul(body[a], mul(frame(ours.way(a, b), axis(ours)), back(frame(rig.way(a, b), axis(rig)))))
        it[side + "Hand"] = mul(body[side + "Hand"], mul(ours.hands[side], back(rig.hands[side])))
        for name in ("Foot", "ToeBase"):
            it[side + name] = body[side + name]
        for bone, name in enumerate(rig.names):
            if it.hangs(bone, rig.index[side + "Hand"]):
                it.turns[:, bone] = it[side + "Hand"]
    size = rig.leg / ours.leg
    middle = lambda b: (b.at("LeftUpLeg") + b.at("RightUpLeg")) / 2
    it.hips = it.hips + middle(body) * size - middle(it)
    if rig.who:
        # In somebody's own shoes the ankles are not as high as the legs would tell.
        it.hips[:, 1] += rig.ankle - ours.ankle * size
    return it


def hand_at_rest(source, side):
    """Where fingers point and the palm looks at rest."""
    left = 1.0 if side == "Left" else -1.0
    if source.kind == "preset":
        s = side[0]
        at = lambda it: source.rest[f"{s}_{it}"]
        points = unit(at("Mid1") - at("Hand"))
        palm = np.cross(at("Index1") - at("Hand"), at("Pinky1") - at("Hand")) * -left
        return points, unit(palm - points * (palm @ points))
    return np.array([left, 0, 0]), np.array([0.0, -1, 0])


__all__ = ["CLIPS", "RECORDINGS", "Source", "carried", "clip", "lent", "recording", "taken"]
