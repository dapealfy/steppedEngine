"""Postures that are set by hand, for what nobody has recorded: where the hips are, how
pelvis, chest and head are turned, and where hands and feet are, over time. Between the
corners everything flows, and a little of a real person's restlessness goes on top."""

import numpy as np

from body import RATE, STILL, Body
from craft import flowing
from rigs import SIDES, X, Y, Z, about, back, chain, mul, rot, unit
from skin import skin_of
from turns import mixed, of_axes, steady


def facing(yaw=0.0, pitch=0.0, roll=0.0):
    """Turned to the left, leaning forward and tilted to the right, in degrees."""
    yaw, pitch, roll = (np.radians(np.asarray(it, float)) for it in (yaw, pitch, roll))
    return chain(about(Y, yaw), about(X, pitch), about(Z, roll))


def lying(up, front):
    """Turned so that `up` is where the head is, seen from the feet, and `front` where the
    face looks."""
    up = unit(np.asarray(up, float))
    front = np.asarray(front, float)
    front = unit(front - up * (front * up).sum(-1, keepdims=True))
    return of_axes(np.cross(up, front), up, front)


def swung(count, *corners):
    """Turns over time: (second, turn), going through all of them."""
    turns = steady(np.array([it[1] for it in corners], float))
    return unit(flowing(count, *[(corner[0], turn) for corner, turn in zip(corners, turns)]))


def posed(rig, count, hips, pelvis, chest, head=None):
    """Somebody with arms and legs hanging, whose joints of the hips are around `hips`."""
    body = Body(rig, count)
    body.trunk(pelvis=np.broadcast_to(pelvis, (count, 4)), chest=np.broadcast_to(chest, (count, 4)))
    middle = (rig.at("LeftUpLeg") + rig.at("RightUpLeg")) / 2 - rig.at("Hips")
    body.hips = np.broadcast_to(np.asarray(hips, float), (count, 3)) - rot(body["Hips"], middle)
    if head is not None:
        body.put("Neck", mixed(body["Spine2"], np.broadcast_to(head, (count, 4)), 0.5))
        body.put("Head", np.broadcast_to(head, (count, 4)))
    return body


def rests(body, height, parts, share=1.0, sink=0.012, within=None, feet=True):
    """Lifts or lowers somebody until the lowest of these parts lies on something so high.
    It gives way a little. The feet stay where they are."""
    skin = skin_of(body.rig)
    places = skin.at(body, skin.of(*parts))
    low = places[..., 1]
    if within is not None:
        inside = within(places)
        low = np.where(inside, low, np.inf)
    low = low.min(1)
    need = np.where(np.isfinite(low), np.broadcast_to(np.asarray(height, float), (body.count,)) - sink - low, 0)
    stood = [(side, body.at(side + "Foot"), body[side + "Foot"].copy()) for side, _ in SIDES] if feet else ()
    body.hips[:, 1] += need * np.broadcast_to(np.asarray(share, float), (body.count,))
    for side, place, turn in stood:
        body.step(side, place, turn)
    return need


def above(body, feet=(), arms=(), floor=0.0, sink=0.006, rounds=3):
    """Keeps feet and hands from going into the ground: whatever would, comes up as far as it
    is below, and the limb bends for it."""
    skin, rig = skin_of(body.rig), body.rig
    floor = np.broadcast_to(np.asarray(floor, float), (body.count,))
    parts = {(side, "Foot"): skin.of(side + "Foot", side + "ToeBase", side + "Leg") for side in feet}
    for side in arms:
        parts[side, "Hand"] = skin.of(
            *(it for it in rig.names if it.startswith(side) and body.hangs(rig.index[it], rig.index[side + "Hand"])),
            side + "Hand",
        )
    for _ in range(rounds):
        for (side, end), chosen in parts.items():
            need = np.maximum(floor - sink - skin.at(body, chosen)[..., 1].min(1), 0)
            if need.max() < 1e-3:
                continue
            place = body.at(side + end) + need[:, None] * Y
            if end == "Foot":
                body.step(side, place, body[side + "Foot"].copy())
            else:
                body.reach(side, place)
    return body


def lowest(body, side):
    """How high the lowest point of a hand with its fingers is, moment by moment."""
    skin, rig = skin_of(body.rig), body.rig
    parts = [it for it in rig.names if it.startswith(side) and body.hangs(rig.index[it], rig.index[side + "Hand"])]
    return skin.at(body, skin.of(side + "Hand", *parts))[..., 1].min(1)


def laid(body, side, height, share=1.0, sink=0.003):
    """Lays a hand on something so high, as it is turned: it goes up or down until its lowest
    point is there. Skin gives way a little."""
    for _ in range(3):
        need = np.broadcast_to(np.asarray(height, float), (body.count,)) - sink - lowest(body, side)
        body.reach(side, body.at(side + "Hand") + (need * np.asarray(share, float))[:, None] * Y)
    return body


def along(calm, side, count, *corners):
    """A hand goes along a way in the world: (second, wrist, where it points, where its palm
    looks). Where only a second is said it is as in the first moment of `calm`."""
    rig, bone = calm.rig, side + "Hand"
    rest = calm.at(bone)[0], rot(calm[bone][0], rig.points[side]), rot(calm[bone][0], rig.palm[side])
    corners = [(at, *(ways or rest)) for at, *ways in corners]
    wrist, points, palm = (flowing(count, *[(it[0], np.asarray(it[k], float)) for it in corners]) for k in (1, 2, 3))
    return wrist, unit(points), unit(palm)


def alive(body, person, share=1.0, only=None):
    """Lets somebody move a little around their posture, as much as `share` of what somebody
    else does while they stand around."""
    count = body.count
    order = np.abs((np.arange(count) + person.count // 3) % (2 * person.count - 2) - (person.count - 1))
    for name in only or ("Spine1", "Spine2", "Neck", "Head"):
        turns = person[name]
        middle = unit(steady(turns).mean(0))
        off = mul(back(middle), turns)[order]
        still = np.tile(STILL, (count, 1))
        parent = person.rig.names[person.rig.parents[person.rig.index[name]]]
        above = person[parent]
        # Only what this part does by itself; the rest comes from below.
        own = mul(back(above), turns)
        middle = unit(steady(own).mean(0))
        off = mul(own, back(middle))[order]
        whole = body[parent]
        body.carry(name, chain(whole, mixed(still, off, share), back(whole)))
    return body


def breathing(count, period, depth=1.0, first=0.0):
    """How full the lungs are over time: in faster than out, and a moment of rest."""
    at = (np.arange(count) / RATE + first) % period / period
    full = np.where(
        at < 0.40, 0.5 - 0.5 * np.cos(np.pi * at / 0.40),
        np.where(at < 0.86, 0.5 + 0.5 * np.cos(np.pi * (at - 0.40) / 0.46), 0.0),
    )
    return full * depth


def breathe(body, full, chest=2.2, shoulders=3.0):
    """Fills the lungs: the chest comes up a little, and the shoulders with it."""
    side = rot(body["Spine2"], X)
    body.carry("Spine1", about(side, np.radians(-0.4 * chest * full)))
    body.carry("Spine2", about(rot(body["Spine2"], X), np.radians(-0.6 * chest * full)))
    # The head doesn't nod with every breath.
    body.carry("Neck", about(rot(body["Neck"], X), np.radians(0.8 * chest * full)))
    for name, left in SIDES:
        arm = {
            it: body[it].copy() for it in body.rig.names if it.startswith(name)
            and not it.startswith((name + "Shoulder", name + "UpLeg", name + "Leg", name + "Foot", name + "Toe"))
        }
        body[name + "Shoulder"] = mul(about(rot(body["Spine2"], Z), np.radians(left * shoulders * full)), body[name + "Shoulder"])
        for it, turn in arm.items():
            body[it] = turn
    return body
