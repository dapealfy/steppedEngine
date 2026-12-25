"""Writes acts as binary glTF: the bones, and one animation for each act. The program
`prepare-assets acts` packs them for the game."""

import json
import struct

import numpy as np

from body import RATE
from craft import runs
from glb import Glb
from rigs import Y, about, back, mul, rot, unit
from turns import steady


def lies(held, rig, count):
    """How something lies in the frame of its bone, as the game has that."""
    bone = rig.index[held.bone]
    undo = back(rig.turn[bone])
    first, last = (min(round(second * RATE), count - 1) for second in held.seconds)
    turn, place = unit(mul(undo, held.turn)), rot(undo, held.place - rig.place[bone])
    return dict(name=held.name, bone=bone, turn=turn.tolist(), place=place.tolist(), moments=[first, last])


def stage(rig):
    """A file with the bones, and no acts yet."""
    glb = Glb()
    for bone, name in enumerate(rig.names):
        parent = rig.parents[bone]
        above = rig.turn[parent] if parent >= 0 else np.array([0.0, 0, 0, 1])
        place = rot(back(above), rig.offset[bone])
        turn = mul(back(above), rig.turn[bone])
        glb.json["nodes"].append(dict(name=name, translation=place.tolist(), rotation=turn.tolist()))
        if parent >= 0:
            glb.json["nodes"][parent].setdefault("children", []).append(bone)
    way = len(rig.names)
    glb.json["nodes"].append(dict(name="Way", children=[0]))
    glb.json["scenes"].append(dict(nodes=[way]))
    glb.json["skins"].append(dict(joints=list(range(way))))
    return glb


def put(glb, rig, acts):
    way = len(rig.names)
    whole = lambda turns: np.round(np.clip(turns, -1, 1) * 32767).astype("<i2")
    once = glb.add(np.zeros(1, "f"))
    for act in acts:
        # It may be made for the body of one person.
        body, count, own = act.body, act.body.count, act.body.rig
        clock = glb.add((np.arange(count) / RATE).astype("f"))
        samplers, channels = [], []

        def track(node, what, output, times=clock):
            channels.append(dict(sampler=len(samplers), target=dict(node=node, path=what)))
            samplers.append(dict(input=times, output=output, interpolation="LINEAR"))

        place, face = act.way
        track(way, "translation", glb.add(place.astype("f")))
        track(way, "rotation", glb.add(whole(steady(about(Y, face))), normalized=True))
        ground = about(Y, face)
        hips = rot(back(ground), body.hips - place)
        # The game counts how far the hips of the crowd have moved, and where his are.
        track(0, "translation", glb.add((hips - (own.at("Hips") if rig.name == "crowd" else 0)).astype("f")))
        for bone, parent in enumerate(rig.parents):
            above = ground if parent < 0 else mul(body.turns[:, parent], rig.turn[parent])
            turns = steady(unit(mul(back(above), mul(body.turns[:, bone], rig.turn[bone]))))
            if np.abs(turns - turns[0]).max() < 1e-4:
                track(bone, "rotation", glb.add(whole(turns[:1]), normalized=True), once)
            else:
                track(bone, "rotation", glb.add(whole(turns), normalized=True))
        down = [[[int(a), int(b)] for a, b in runs(act.down[:, foot])] for foot in (0, 1)]
        marks = [[name, int(round(second * RATE))] for name, second in act.marks]
        extras = dict(kind="act", circle=act.circle, down=down, marks=marks, holds=[lies(it, own, count) for it in act.holds])
        glb.json["animations"].append(dict(name=act.name, channels=channels, samplers=samplers, extras=extras))


def write(path, rig, acts):
    glb = stage(rig)
    put(glb, rig, acts)
    path.parent.mkdir(parents=True, exist_ok=True)
    glb.write(path)
    return path.stat().st_size


def add(path, rig, acts):
    """Puts acts into a file that is there already, in the place of those with the same names. All
    others stay as they are, to the last bit."""
    data = path.read_bytes()
    long = struct.unpack("<I", data[12:16])[0]
    file, body = json.loads(data[20 : 20 + long]), data[28 + long :]
    glb = stage(rig)
    names = [it["name"] for it in file["nodes"]]
    assert names == [it["name"] for it in glb.json["nodes"]], "that file has other bones"
    glb.json["nodes"], known, new = file["nodes"], {}, {it.name for it in acts}

    def moved(which):
        if which not in known:
            it = file["accessors"][which]
            view = file["bufferViews"][it["bufferView"]]
            start = view.get("byteOffset", 0)
            glb.json["accessors"].append(dict(it, bufferView=glb.view(body[start : start + view["byteLength"]])))
            known[which] = len(glb.json["accessors"]) - 1
        return known[which]

    for it in file["animations"]:
        if it["name"] not in new:
            samplers = [dict(one, input=moved(one["input"]), output=moved(one["output"])) for one in it["samplers"]]
            glb.json["animations"].append(dict(it, samplers=samplers))
    put(glb, rig, acts)
    glb.write(path)
    return path.stat().st_size
