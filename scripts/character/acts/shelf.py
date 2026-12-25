"""Writes acts as binary glTF: the bones, and one animation for each act. The program
`prepare-assets acts` packs them for the game."""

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


def write(path, rig, acts):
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
    path.parent.mkdir(parents=True, exist_ok=True)
    glb.write(path)
    return path.stat().st_size
