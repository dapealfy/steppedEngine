#!/usr/bin/env python3
"""Makes the people of the fire dance at the temple on the cliff out of what Meshy modelled for them, as parts for
`prepare-assets -- crowd`: Hanoman, Ravana, Rama and Sita, each with a costume in one piece that is bent over from the
T-pose of its own skeleton to the rest pose of the shared body, and the cloth of the singers, which is wrapped around
short trousers. The dancers bring heads, hands and feet of their own. So the head of the shared body only has to be
somewhere, and lies tiny inside of their necks.

python3 scripts/character/npcs/kecak.py [OUT]

It reads assets/downloads/npcs/kecak/{hanoman,ravana,rama,sita,sita-head}.glb and some of the parts that make.py has made,
and writes into assets/downloads/npcs/parts, or into OUT."""

import io
import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parents[3]
FROM = ROOT / "assets" / "downloads" / "npcs" / "kecak"
PARTS = ROOT / "assets" / "downloads" / "npcs" / "parts"
START = b"PEOPLE 2"
TYPES = {5121: np.uint8, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}
SIDE = 1024
# How many ribs the cloth of the singers hangs on.
RIBS = 16
SWING = {"name": "Swing", "parent": "Head", "at": [0.0, 0.0, 0.0]}


def read_part(path):
    raw = path.read_bytes()
    size = struct.unpack("<I", raw[8:12])[0]
    head, data = json.loads(raw[12:12 + size]), raw[12 + size:]
    kinds = {"places": ("f4", 3), "normals": ("f4", 3), "uv": ("f4", 2), "bones": ("u1", 4), "weights": ("f4", 4), "openness": ("f4", 1), "heavier": ("f4", 3), "corners": ("u4", 1), "off": ("f4", 1), "hair": ("f4", 1), "stuff": ("u1", 1), "high": ("f4", 1)}
    lists = {}
    for name, (start, length) in head["arrays"].items():
        if name not in kinds:
            continue
        kind, wide = kinds[name]
        it = np.frombuffer(data[start:start + length], kind)
        lists[name] = it.reshape(-1, wide) if wide > 1 else it
    return head, lists


def write_part(folder, head, lists, picture):
    folder.mkdir(parents=True, exist_ok=True)
    data, arrays = b"", {}
    for name, it in lists.items():
        kind = {"bones": "u1", "stuff": "u1", "corners": "u4"}.get(name, "f4")
        raw = np.ascontiguousarray(it, kind).tobytes()
        arrays[name] = [len(data), len(raw)]
        data += raw + bytes(-len(raw) % 4)
    text = json.dumps({**head, "arrays": arrays}).encode()
    text += b" " * (-len(text) % 4)
    path = folder / f"{head['name']}.part" if head["kind"] not in ("head", "capped") else folder / f"head-{head['name']}.part"
    path.write_bytes(START + struct.pack("<I", len(text)) + text + data)
    picture.save(path.with_suffix(".png"))


def read_model(path):
    """The corners of a model, its triangles and its picture, and the joints and weights if it has a skeleton."""
    raw = path.read_bytes()
    size = struct.unpack("<I", raw[12:16])[0]
    about, data = json.loads(raw[20:20 + size]), raw[28 + size:]

    def get(index):
        it = about["accessors"][index]
        view, wide, kind = about["bufferViews"][it["bufferView"]], WIDE[it["type"]], TYPES[it["componentType"]]
        return np.frombuffer(data, kind, it["count"] * wide, view.get("byteOffset", 0) + it.get("byteOffset", 0)).reshape(it["count"], wide)

    primitive = about["meshes"][0]["primitives"][0]
    has = primitive["attributes"]
    view = about["bufferViews"][about["images"][0]["bufferView"]]
    picture = Image.open(io.BytesIO(data[view.get("byteOffset", 0):view.get("byteOffset", 0) + view["byteLength"]])).convert("RGB")
    model = {"places": get(has["POSITION"]).astype(float), "normals": get(has["NORMAL"]).astype(float), "uv": get(has["TEXCOORD_0"]).astype(float), "corners": get(primitive["indices"]).ravel().astype(int), "picture": picture}
    if about.get("skins"):
        skin = about["skins"][0]
        back = get(skin["inverseBindMatrices"]).reshape(-1, 4, 4).transpose(0, 2, 1).astype(float)
        names = [about["nodes"][it]["name"].replace("mixamorig:", "") for it in skin["joints"]]
        model |= {"joints": dict(zip(names, np.linalg.inv(back)[:, :3, 3])), "names": names, "held": get(has["JOINTS_0"]).astype(int), "weights": get(has["WEIGHTS_0"]).astype(float)}
    return model


def between(a, b):
    """The shortest turn that takes one direction to another."""
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    v, c = np.cross(a, b), a @ b
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3) + k + k @ k / (1 + c)


def ramp(low, high, at):
    share = np.clip((at - low) / (high - low), 0, 1)
    return share * share * (3 - 2 * share)


def carrier(name):
    """Which bone of the shared body carries what hangs on a joint of the model."""
    side = next((it for it in ("Left", "Right") if name.startswith(it)), None)
    if side is None:
        return name if name in ("Hips", "Spine", "Spine1", "Spine2", "Neck", "Head") else None
    rest = name[len(side):]
    if rest.startswith("Hand") and rest != "Hand":
        return side + ("Hand" if "Thumb" in rest else "Fingers" if rest.endswith("1") else "Tips")
    return name


def bend(model, bones):
    """Takes a model out of the T-pose into the rest pose of the shared body. Returns places, normals, and four bones and
    weights for each corner."""
    to = {it["name"]: np.array(it["at"]) for it in bones}
    order = [it["name"] for it in bones]
    own, places, normals = model["joints"], model["places"], model["normals"]
    names = list(model["names"])
    # Joints that Meshy has added in the middle of a limb belong to that limb, and those of a panel in front of the legs to
    # the hips and both thighs.
    owner = {}
    for name in names:
        it = carrier(name)
        if it is None:
            at = own[name]
            limbs = [(f"{side}{a}", f"{side}{b}") for side in ("Left", "Right") for a, b in (("Arm", "ForeArm"), ("ForeArm", "Hand"), ("UpLeg", "Leg"), ("Leg", "Foot"))]
            def away(limb):
                a, b = own[limb[0]], own[limb[1]]
                t = np.clip((at - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
                return np.linalg.norm(at - a - t * (b - a))
            closest = min(limbs, key=away)
            it = closest[0] if away(closest) < 0.05 and abs(at[0]) > 0.02 else "Panel"
        owner[name] = it

    def trunk(at):
        """Everything of the trunk moves straight up or down, and ahead."""
        hips, head, low, high = own["Hips"], own["Head"], to["Hips"], to["Head"]
        share = (at[:, 1] - hips[1]) / (head[1] - hips[1])
        up = np.where(share < 0, at[:, 1] * low[1] / hips[1], low[1] + share * (high[1] - low[1]))
        ahead = np.clip(share, 0, 1)
        z = at[:, 2] - hips[2] - ahead * (head[2] - hips[2]) + low[2] + ahead * (high[2] - low[2])
        return np.stack([at[:, 0], up, z], 1)

    def limb(first, last, wide=1.0):
        """From one joint to the next one, as long as it is on the shared body."""
        a, b = own[first], own[last]
        target = lambda name: to[carrier(name)]
        c, d = target(first), target(last)
        way, long = (b - a) / np.linalg.norm(b - a), np.linalg.norm(d - c) / np.linalg.norm(b - a)
        turn = between(b - a, d - c) @ (wide * np.eye(3) + (long - wide) * np.outer(way, way))
        return lambda at: c + (at - a) @ turn.T, between(b - a, d - c)

    moves = {it: (trunk, np.eye(3)) for it in ("Hips", "Spine", "Spine1", "Spine2", "Neck", "LeftShoulder", "RightShoulder", "Panel")}
    moves["Head"] = (lambda at: at - own["Head"] + to["Head"], np.eye(3))
    for side in ("Left", "Right"):
        ankle = own[f"{side}Foot"][1]
        to[f"{side}Foot"] = to[f"{side}Foot"] * [1, 0, 1] + [0, ankle, 0]
        moves[f"{side}Arm"] = limb(f"{side}Arm", f"{side}ForeArm")
        moves[f"{side}ForeArm"] = limb(f"{side}ForeArm", f"{side}Hand")
        moves[f"{side}Hand"] = limb(f"{side}Hand", f"{side}HandMiddle1")
        moves[f"{side}Fingers"] = limb(f"{side}HandMiddle1", f"{side}HandMiddle2")
        moves[f"{side}Tips"] = moves[f"{side}Fingers"]
        moves[f"{side}UpLeg"] = limb(f"{side}UpLeg", f"{side}Leg")
        moves[f"{side}Leg"] = limb(f"{side}Leg", f"{side}Foot")
        # Feet stay flat on the ground.
        a, b = own[f"{side}ToeBase"] - own[f"{side}Foot"], to[f"{side}ToeBase"] - to[f"{side}Foot"]
        turn = between(a * [1, 0, 1], b * [1, 0, 1])
        foot = (lambda at, a=own[f"{side}Foot"], c=to[f"{side}Foot"], turn=turn: c + (at - a) @ turn.T, turn)
        moves[f"{side}Foot"] = moves[f"{side}ToeBase"] = foot

    count = len(places)
    held = np.zeros((count, len(order)))
    now, faces = np.zeros((count, 3)), np.zeros((count, 3))
    lost = np.zeros(count)
    for index, name in enumerate(names):
        share = np.where(model["held"] == index, model["weights"], 0).sum(1)
        if not share.any():
            continue
        it = owner[name]
        move, turn = moves[it]
        now += share[:, None] * move(places)
        faces += share[:, None] * (normals @ turn.T)
        lost += share
        if it == "Panel":
            low = ramp(own["Hips"][1] - 0.12, own["Hips"][1] - 0.40, places[:, 1])
            held[:, order.index("Hips")] += share * (1 - low)
            for side in ("Left", "Right"):
                held[:, order.index(f"{side}UpLeg")] += share * low * 0.5
        else:
            held[:, order.index(it)] += share
    now, faces = now / lost[:, None], faces / np.maximum(np.linalg.norm(faces, axis=1, keepdims=True), 1e-9)
    most = np.argsort(-held, axis=1)[:, :4]
    weights = np.take_along_axis(held, most, 1)
    return now, faces, most, weights / weights.sum(1, keepdims=True)


def texels(model, places):
    """For the picture of a model where each of its texels lies: their numbers, and those places."""
    wide, high = model["picture"].size
    tri = model["corners"].reshape(-1, 3)
    uv = model["uv"][tri] * [wide, high]
    a, b = uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0]
    area = 0.5 * np.abs(a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0])
    which = np.repeat(np.arange(len(tri)), np.clip(np.ceil(area * 5), 4, 20000).astype(int))
    luck = np.random.default_rng(3).random((2, len(which)))
    root = np.sqrt(luck[0])
    share = np.stack([1 - root, root * (1 - luck[1]), root * luck[1]], 1)
    on = np.einsum("ij,ijk->ik", share, uv[which]).astype(int)
    at = np.einsum("ij,ijk->ik", share, places[tri[which]])
    return np.clip(on[:, 1], 0, high - 1) * wide + np.clip(on[:, 0], 0, wide - 1), at


def one_tail(model):
    """Meshy gave Hanoman a tail on either side. The right one is drawn into the cloth it comes out of, and the left one hangs
    on his hips alone, so that his shoulders do not pull at it."""
    at = model["places"]
    aside = np.abs(at[:, 0])
    tail = (at[:, 1] > 0.82) & (at[:, 1] < 1.62) & ((at[:, 2] < -0.10) & (aside > 0.17) | (at[:, 2] < -0.048) & (aside > 0.025) & (at[:, 1] < 0.97))
    right = tail & (at[:, 0] < 0)
    model["places"] = np.where(right[:, None], [-0.045, 0.90, -0.045], at)
    tri = model["corners"].reshape(-1, 3)
    model["corners"] = tri[~right[tri].all(1)].ravel()
    left = tail & ~right
    model["held"], model["weights"] = model["held"].copy(), model["weights"].copy()
    model["held"][left] = model["names"].index("Hips")
    model["weights"][left] = [1, 0, 0, 0]


def squares(model):
    """The black and white squares of the cloth around Hanoman's hips, which Meshy has left out."""
    picture = np.asarray(model["picture"]).copy()
    flat = picture.reshape(-1, 3)
    number, at = texels(model, model["places"])
    hips = model["joints"]["Hips"]
    colour = flat[number].astype(float) / 255
    pale = (colour.max(1) - colour.min(1) < 0.16) & (colour.max(1) > 0.35)
    aside, ahead = at[:, 0], at[:, 2] - hips[2]
    leg = np.minimum(np.hypot(aside - 0.13, ahead), np.hypot(aside + 0.13, ahead))
    # The seat of it was painted in dark red, where it has to be cloth as well.
    behind = (ahead < -0.09) & (at[:, 1] > 0.60) & (at[:, 1] < hips[1] + 0.035) & (np.abs(aside) < 0.20)
    cloth = (pale | behind) & (at[:, 1] > 0.535) & (at[:, 1] < hips[1] + 0.06) & (np.abs(aside) < 0.36) & (ahead > -0.166) & ((leg > 0.093) | (at[:, 1] > 0.66))
    flat[number[cloth & ~pale]] = [205, 203, 200]
    cell = np.floor(np.arctan2(aside, ahead) * 0.235 / 0.047) + np.floor(at[:, 1] / 0.047)
    dark = cloth & (cell % 2 == 0)
    flat[number[dark]] = (flat[number[dark]] * 0.11).astype(np.uint8)
    model["picture"] = Image.fromarray(picture)


def gilded(model, only=None):
    """Gold that came out as pale as sand gets its colour back. `only` says where."""
    picture = np.asarray(model["picture"]).copy()
    flat = picture.reshape(-1, 3)
    colour = flat.astype(float) / 255
    a, b = colour[:, 0] / np.maximum(colour[:, 1], 0.01), colour[:, 1] / np.maximum(colour[:, 2], 0.01)
    share = ramp(1.04, 1.10, a) * (1 - ramp(1.26, 1.36, a)) * ramp(1.16, 1.28, b) * ramp(0.30, 0.45, colour[:, 0])
    if only is not None:
        number, at = texels(model, model["places"])
        there = np.zeros(len(flat), bool)
        there[number[only(at)]] = True
        share *= there
    gold = (colour * [1.10, 0.92, 0.50]).clip(0, 1)
    flat[:] = ((colour + share[:, None] * (gold - colour)) * 255).astype(np.uint8)
    model["picture"] = Image.fromarray(picture)


def tan(model):
    """Rama as brown as people are on the island, and not black where Meshy saw nothing of his arms and legs."""
    picture = np.asarray(model["picture"]).copy()
    flat = picture.reshape(-1, 3)
    colour = flat.astype(float) / 255
    number, at = texels(model, model["places"])
    limbs = (np.abs(at[:, 0]) > 0.24) & (at[:, 1] > 1.15) | (at[:, 1] < 0.46)
    bare = np.zeros(len(flat), bool)
    bare[number[limbs]] = True
    skin = np.array([0.36, 0.215, 0.135])
    lost = bare * (1 - ramp(0.20, 0.34, colour.max(1)))
    colour += lost[:, None] * (skin - colour)
    a, b = colour[:, 0] / np.maximum(colour[:, 1], 0.01), colour[:, 1] / np.maximum(colour[:, 2], 0.01)
    brown = ramp(1.30, 1.42, a) * ramp(1.10, 1.25, b) * ramp(0.10, 0.20, colour[:, 0])
    lighter = 1 + (np.array([0.66, 0.78, 0.84]) * (1 - ramp(0.38, 0.78, colour[:, 0]))[:, None])
    colour = np.where(brown[:, None] > 0, colour * (1 + brown[:, None] * (lighter - 1)), colour)
    flat[:] = (colour.clip(0, 1) * 255).astype(np.uint8)
    model["picture"] = Image.fromarray(picture)


def as_her_face(model):
    """The skin of Sita's arms and feet in the colour of the head that comes from another model."""
    picture = np.asarray(model["picture"]).copy()
    flat = picture.reshape(-1, 3)
    colour = flat.astype(float) / 255
    a, b = colour[:, 0] / np.maximum(colour[:, 1], 0.01), colour[:, 1] / np.maximum(colour[:, 2], 0.01)
    share = ramp(1.27, 1.30, a) * (1 - ramp(1.40, 1.46, a)) * (1 - ramp(1.42, 1.50, b)) * ramp(0.4, 0.5, colour[:, 0])
    flat[:] = ((colour * (1 + share[:, None] * (np.array([1.02, 0.935, 0.94]) - 1))).clip(0, 1) * 255).astype(np.uint8)
    model["picture"] = Image.fromarray(picture)


def smaller(picture):
    """Nothing of it can be dyed."""
    it = picture.resize((SIDE, SIDE), Image.BOX if picture.size[0] % SIDE == 0 else Image.LANCZOS).convert("RGBA")
    it.putalpha(0)
    return it


def costume(name, kind, sex, places, normals, uv, bones, weights, corners, picture, net):
    used = np.unique(corners)
    number = np.zeros(len(places), int)
    number[used] = np.arange(len(used))
    head = {"name": name, "kind": kind, "sex": sex, "cut": kind, "size": [SIDE, SIDE], "fabric": [0.0, 0.0, 0.0], "dyed": 0.0, "skirt": None, "bones": [SWING]}
    # Folds and hollows are dark in the picture already, so nothing hides from the light of the sky here.
    lists = {"places": places[used], "normals": normals[used], "uv": uv[used].clip(0, 1), "bones": bones[used], "weights": weights[used], "openness": np.full(len(used), 0.94), "heavier": np.zeros((len(used), 3)), "corners": number[corners], "high": np.full(net, 0.03)}
    return head, lists, smaller(picture)


def with_head(head, eyes, bones):
    """Fits a bust onto a body: as large as the heads of all others, with its eyes where theirs are. Below the neck only its
    hair stays."""
    size = 0.243
    at = head["places"] - [0, head["places"][:, 1].min(), 0]
    now = at * size
    # Her eyes are this high in the bust, and lie so far behind its nose.
    now += np.array([0, eyes[1] - 0.986 * size, eyes[2] - 0.345 * size])
    picture = head["picture"]
    wide, high = picture.size
    colour = np.asarray(picture)[np.clip((head["uv"][:, 1] * high).astype(int), 0, high - 1), np.clip((head["uv"][:, 0] * wide).astype(int), 0, wide - 1)].astype(float) / 255
    hair = (colour.max(1) < 0.24) & (at[:, 2] < 0.12)
    inside = (np.hypot(at[:, 0], at[:, 2] + 0.05) < 0.36) & (at[:, 1] > 0.20)
    keeps = (at[:, 1] > 0.50) | inside | hair
    tri = head["corners"].reshape(-1, 3)
    tri = tri[keeps[tri].all(1)]
    order = [it["name"] for it in bones]
    to = {it["name"]: np.array(it["at"]) for it in bones}
    share = ramp(to["Neck"][1] - 0.02, to["Head"][1] + 0.02, now[:, 1])
    low = ramp(to["Neck"][1] - 0.16, to["Neck"][1] - 0.02, now[:, 1])
    held = np.zeros((len(now), 4), int) + [order.index(it) for it in ("Head", "Neck", "Spine2", "Spine1")]
    weights = np.stack([share, (1 - share) * low, (1 - share) * (1 - low), np.zeros(len(now))], 1)
    return now, held, weights, tri.ravel()


def small_head(name, sex, source, bones):
    """The head of somebody in the streets, so small that it fits into a neck."""
    head, lists = read_part(source)
    middle = np.array(next(it["at"] for it in bones if it["name"] == "Neck")) + [0, 0.015, 0]
    small = lambda at: (middle + 0.12 * (np.array(at) - middle)).tolist()
    head = {**head, "name": name, "kind": "capped", "eyes": [small(it) for it in head["eyes"]], "mouth": small(head["mouth"])}
    head["bones"] = [{**it, "at": small(it["at"])} for it in head["bones"]]
    head.pop("arrays")
    lists = {**lists, "places": np.array([small(it) for it in lists["places"]])}
    picture = Image.open(source.with_suffix(".png")).resize((SIDE, SIDE))
    return head, lists, picture


def tight(places, skin, bones):
    """Draws the legs of trousers in until they lie on the skin of the legs."""
    at = {it["name"]: np.array(it["at"]) for it in bones}
    places = places.copy()
    for side, name in ((1, "Left"), (-1, "Right")):
        hip, knee = at[name + "UpLeg"], at[name + "Leg"]
        off = lambda it: it[:, [0, 2]] - (hip + (knee - hip) * ((hip[1] - it[:, 1:2]) / (hip[1] - knee[1])))[:, [0, 2]]
        own, leg = np.flatnonzero(places[:, 0] * side > 0), skin[(skin[:, 0] * side > 0) & (skin[:, 1] < 0.93) & (skin[:, 1] > 0.48)]
        (out, flesh) = off(places[own]), off(leg)
        far, thick = np.linalg.norm(out, axis=1), np.linalg.norm(flesh, axis=1)
        for index, way, much in zip(own, out, far):
            close = (np.abs(leg[:, 1] - places[index, 1]) < 0.02) & ((flesh @ way) > 0.95 * thick * much)
            if close.any() and much > thick[close].max() + 0.008:
                places[index, [0, 2]] -= way * (1 - (thick[close].max() + 0.008) / much)
    return places


def singer(bones, skin):
    """The cloth of the singers: short black trousers, around them a cloth of black and white squares with a red hem, a red
    sash at the waist, and a red flower behind the left ear. The cloth hangs on ribs, like a skirt."""
    head, lists = read_part(PARTS / "m-board-shorts.part")
    order = [it["name"] for it in bones]
    places, corners = lists["places"].astype(float), lists["corners"].astype(int)
    # The trousers reach down to the knees.
    top, hem = places[:, 1].max(), places[:, 1].min()
    crotch = 0.86
    places = places.copy()
    low = places[:, 1] < crotch
    places[low, 1] = crotch - (crotch - places[low, 1]) * (crotch - 0.545) / (crotch - hem)
    uv = lists["uv"].astype(float) * [1, 0.5]
    # What the cloth around them always hides is not there: it would come out of it in the lap of whoever sits.
    legs = corners.reshape(-1, 3)
    legs = legs[(places[legs, 1] < 0.90).all(1) & ((places[legs, 0] > 0.004).all(1) | (places[legs, 0] < -0.004).all(1))]
    used = np.unique(legs)
    new = np.zeros(len(places), int)
    new[used] = np.arange(len(used))
    # Each leg goes with its own thigh. In between both of them a corner would not know where to be when they point apart.
    own, shin = np.where(places[used, 0] > 0, order.index("LeftUpLeg"), order.index("RightUpLeg")), np.where(places[used, 0] > 0, order.index("LeftLeg"), order.index("RightLeg"))
    hip, bent = 0.5 * ramp(0.84, 0.93, places[used, 1]), 0.5 * ramp(0.60, 0.50, places[used, 1])
    held = np.stack([own, shin, np.full(len(used), order.index("Hips")), 0 * own], 1)
    shares = np.stack([1 - hip - bent, bent, hip, 0 * hip], 1)
    parts = [[tight(places[used], skin, bones), lists["normals"].astype(float)[used], uv[used], held, shares, lists["openness"].astype(float)[used], new[legs].ravel()]]

    def reach(y, turn, off):
        """How far the trousers stand out at a height and in a direction, around both legs."""
        way = np.array([np.sin(turn), np.cos(turn)])
        near = places[np.abs(lists["places"][:, 1] - max(y, hem + 0.02)) < 0.03][:, [0, 2]]
        return (near @ way).max() + off

    def sheet(rows, around, at, picture, held):
        """A net of rows around the body. `at` gives the place of a corner, and `held` its bones."""
        grid = np.array([[at(row / (rows - 1), one / around) for one in range(around + 1)] for row in range(rows)])
        across, down = np.gradient(grid, axis=1), np.gradient(grid, axis=0)
        across[:, 0] = across[:, -1] = 0.5 * (grid[:, 1] - grid[:, -2])
        normal = np.cross(down, across)
        normal /= np.linalg.norm(normal, axis=2, keepdims=True)
        out = grid.reshape(-1, 3)
        [x0, y0, x1, y1] = picture
        on = np.array([[[x0 + (x1 - x0) * one / around, y0 + (y1 - y0) * row / (rows - 1)] for one in range(around + 1)] for row in range(rows)]).reshape(-1, 2)
        first = np.arange((rows - 1) * (around + 1)).reshape(rows - 1, around + 1)[:, :-1].ravel()
        tri = np.stack([first, first + around + 1, first + 1, first + 1, first + around + 1, first + around + 2], 1).ravel()
        sides = np.sign((normal.reshape(-1, 3) * (out * [1, 0, 1])).sum(1)).mean()
        bone, weight = held(out)
        parts.append([out, normal.reshape(-1, 3) * sides, on, bone, weight, np.full(len(out), 0.9), tri])

    outline = {}

    def cloth(share, turn):
        y = 1.035 - 0.375 * share
        angle = turn * 2 * np.pi
        key = (round(y, 3), round(angle, 4))
        if key not in outline:
            outline[key] = max(reach(y + it, angle, 0.012) for it in (0.0, 0.05))
        # It falls in folds, deeper ones where it hangs free, and one end lies over the other in front.
        folds = 0.007 * share * np.sin(17 * angle + 2 * np.sin(3 * angle)) + 0.010 * share * share * np.sin(5 * angle + 1.0)
        flare = 0.022 - 0.030 * np.sin(angle) ** 2
        far = outline[key] + folds + flare * share + 0.006 * ramp(0.46, 0.5, turn) * (1 - ramp(0.5, 0.54, turn))
        return [far * np.sin(angle), y - 0.02 * share * np.sin(angle + 0.6), far * np.cos(angle) + 0.004]

    # The ribs begin at the upper edge of the cloth and bend where the seat of somebody ends who sits on the ground.
    skirt = {"ribs": RIBS, "top": 1.030, "bend": 0.915, "low": 0.660}
    hoops = [np.array([cloth((1.035 - skirt[it]) / 0.375, turn / 720) for turn in range(720)]) for it in ("top", "bend")]
    middle = 0.5 * (hoops[0][:, 2].min() + hoops[0][:, 2].max())
    ribs = []
    for name, hoop, high in zip(("Rib", "Hem"), hoops, (skirt["top"], skirt["bend"])):
        for index in range(RIBS):
            angle = 2 * np.pi * index / RIBS
            away = np.hypot(hoop[:, 0], hoop[:, 2] - middle)
            far = away[np.argmax((hoop[:, 0] * np.sin(angle) + (hoop[:, 2] - middle) * np.cos(angle)) / away)] - 0.006
            ribs.append({"name": f"{name}{index}", "parent": "Hips" if name == "Rib" else f"Rib{index}", "at": [far * np.sin(angle), high, middle + far * np.cos(angle)]})

    def hangs(at):
        """The two ribs on both sides, above and below where they bend."""
        turn = np.arctan2(at[:, 0], at[:, 2] - middle) / (2 * np.pi) * RIBS
        left = np.floor(turn).astype(int)
        share, free, lower = turn - left, ramp(1.036, 1.000, at[:, 1]), ramp(skirt["bend"] + 0.035, skirt["bend"] - 0.035, at[:, 1])
        first = len(order) + 1
        all_ = np.zeros((len(at), first + 2 * RIBS))
        rows = np.arange(len(at))
        all_[:, order.index("Hips")] = 1 - free
        for rib, much in ((left % RIBS, 1 - share), ((left + 1) % RIBS, share)):
            all_[rows, first + rib] += free * much * (1 - lower)
            all_[rows, first + RIBS + rib] += free * much * lower
        bone = np.argsort(-all_, 1)[:, :4]
        weight = np.take_along_axis(all_, bone, 1)
        return bone, weight / weight.sum(1, keepdims=True)

    sheet(18, 88, cloth, [0.0, 0.5 + 2 / SIDE, 1.0, 0.875], hangs)

    def sash(share, turn):
        angle = turn * 2 * np.pi
        y = 1.094 - 0.112 * share
        round_ = np.sin(np.pi * share)
        return [(reach(y, angle, 0.014) + 0.012 * round_ + 0.003 * np.sin(23 * angle + 9 * share)) * np.sin(angle), y, (reach(y, angle, 0.014) + 0.012 * round_ + 0.003 * np.sin(23 * angle + 9 * share)) * np.cos(angle) + 0.004]

    def waist(at):
        bone = np.zeros((len(at), 4), int) + [order.index(it) for it in ("Hips", "Spine", "LeftUpLeg", "RightUpLeg")]
        up = 0.5 * ramp(0.98, 1.07, at[:, 1])
        return bone, np.stack([1 - up, up, 0 * up, 0 * up], 1)

    sheet(7, 64, sash, [0.0, 0.88, 1.0, 0.94], waist)
    # The ends of the sash hang down in front.
    for aside, long in ((0.012, 0.23), (-0.028, 0.19)):
        def end(share, turn, aside=aside, long=long):
            flat = 0.026 * np.cos(turn * 2 * np.pi), 0.006 * np.sin(turn * 2 * np.pi)
            y = 1.02 - long * share
            return [aside + flat[0] * (1 + 0.3 * share) + 0.02 * aside / 0.02 * share, y, reach(max(y, 0.93), 0.0, 0.040) + 0.012 * share + flat[1]]
        sheet(6, 10, end, [0.02, 0.885, 0.2, 0.935], hangs)
    # The flower: five petals around a yellow middle, right above the left ear.
    ear = np.array([0.083, 1.632, 0.030])
    out = np.array([0.80, 0.18, 0.57])
    out /= np.linalg.norm(out)
    right = np.cross([0, 1, 0], out)
    right /= np.linalg.norm(right)
    up = np.cross(out, right)
    flower, faces, on, tri = [], [], [], []
    for petal in range(5):
        angle = 2 * np.pi * petal / 5
        way, side = np.cos(angle) * right + np.sin(angle) * up, -np.sin(angle) * right + np.cos(angle) * up
        first = len(flower)
        for far, wide, lift in ((0.003, 0.004, 0.004), (0.017, 0.012, 0.010), (0.029, 0.011, 0.007), (0.035, 0.003, 0.002)):
            for one in (-1, 1):
                flower.append(ear + way * far + side * wide * one + out * lift)
                faces.append(out)
                on.append([0.55 + 0.05 * one + 0.1 * (petal % 2), 0.955 + 0.03 * far / 0.035])
        for row in range(3):
            a = first + 2 * row
            tri += [a, a + 1, a + 2, a + 2, a + 1, a + 3]
    count = len(flower)
    bone = np.zeros((count, 4), int) + [order.index("Head"), 0, 0, 0]
    parts.append([np.array(flower), np.array(faces), np.array(on), bone, np.tile([1.0, 0, 0, 0], (count, 1)), np.ones(count), np.array(tri)])

    joined, first = [[] for _ in range(7)], 0
    for part in parts:
        for slot, it in zip(joined, part[:6] + [part[6] + first]):
            slot.append(it)
        first += len(part[0])
    places, normals, uv, bone, weights, opens, corners = [np.concatenate(it) for it in joined]
    # On somebody heavier all of it moves out as far as the trousers it was measured on do there.
    shorts, grows = lists["places"].astype(float), lists["heavier"].astype(float)
    heavier = np.concatenate([grows[((it[:, None] - shorts[None]) ** 2).sum(2).argmin(1)] for it in np.array_split(places, 60)])
    heavier[places[:, 1] > 1.2] = 0

    # The picture: the trousers above, dyed black, then the cloth, the sash, and the flower.
    own = np.asarray(Image.open(PARTS / "m-board-shorts.png").convert("RGB")).astype(float) / 255
    grey = own.mean(2, keepdims=True)
    paint = np.zeros((SIDE, SIDE, 3))
    paint[:512] = 0.030 + 0.045 * grey * [1.0, 0.98, 1.02]
    luck = np.random.default_rng(7)
    x, y = np.meshgrid(np.arange(SIDE), np.arange(SIDE))
    band = slice(512, 896)
    u, v = x[band] / SIDE, (y[band] - 512) / 384
    # Around the hips it is about 1.1 m, and 0.375 m high: 28 squares around, and 9 and a half down.
    cells = (np.floor(u * 28) + np.floor(v * 9.6)) % 2
    white, black = np.array([0.80, 0.775, 0.72]), np.array([0.045, 0.043, 0.047])
    cloth_ = np.where(cells[..., None] > 0.5, white, black)
    edge = np.abs((u * 28) % 1 - 0.5) > 0.47
    cloth_ = np.where(edge[..., None], 0.7 * cloth_ + 0.3 * 0.3, cloth_)
    red = np.array([0.46, 0.028, 0.030])
    cloth_ = np.where((v > 0.90)[..., None], red, cloth_)
    cloth_ = np.where(((v > 0.885) & (v < 0.90))[..., None], [0.62, 0.45, 0.14], cloth_)
    folds = 0.86 + 0.14 * np.sin(17 * u * 2 * np.pi + 2 * np.sin(3 * u * 2 * np.pi) + 0.9)
    paint[band] = cloth_ * folds[..., None] * (0.93 + 0.07 * luck.random((384, SIDE, 1)))
    paint[896:968] = red * (0.78 + 0.22 * np.sin(y[896:968] * 0.55 + 3 * np.sin(x[896:968] * 0.02)))[..., None]
    paint[968:] = np.array([0.62, 0.020, 0.035])
    paint[968:980] = [0.70, 0.40, 0.05]
    picture = Image.fromarray((paint.clip(0, 1) * 255).astype(np.uint8)).convert("RGBA")
    picture.putalpha(0)
    head = {"name": "m-kecak-cloth", "kind": "below", "sex": "male", "cut": "shorts", "size": [SIDE, SIDE], "fabric": [0.0, 0.0, 0.0], "dyed": 0.0, "skirt": skirt, "bones": [SWING, *ribs]}
    lists = {"places": places, "normals": normals, "uv": uv, "bones": bone, "weights": weights, "openness": opens, "heavier": heavier, "corners": corners, "high": lists["high"]}
    return head, lists, picture


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else PARTS
    made = []
    net = {"male": len(read_part(PARTS / "m-board-shorts.part")[1]["high"]), "female": len(read_part(PARTS / "f-blouse.part")[1]["high"])}
    body = {sex: read_part(PARTS / f"body-{sex}.part")[0]["bones"] for sex in net}
    for name in ("hanoman", "ravana", "rama"):
        model = read_model(FROM / f"{name}.glb")
        if name == "hanoman":
            one_tail(model)
            squares(model)
        elif name == "rama":
            tan(model)
        if name != "hanoman":
            gilded(model)
        places, normals, bones, weights = bend(model, body["male"])
        made.append(costume(f"m-kecak-{name}", "whole", "male", places, normals, model["uv"], bones, weights, model["corners"], model["picture"], net["male"]))
    # Sita wears a dress from one model, and has her head from another one.
    dress, bust = read_model(FROM / "sita.glb"), read_model(FROM / "sita-head.glb")
    as_her_face(dress)
    gilded(dress, lambda at: (np.abs(at[:, 0]) < 0.24) | (np.abs(at[:, 0]) > 0.57) & (np.abs(at[:, 0]) < 0.68))
    places, normals, bones, weights = bend(dress, body["female"])
    order = [it["name"] for it in body["female"]]
    on_head = np.where(bones == order.index("Head"), weights, 0).sum(1) > 0.5
    neck = next(np.array(it["at"]) for it in body["female"] if it["name"] == "Neck")
    painted = np.asarray(dress["picture"])
    high, wide = painted.shape[:2]
    colour = painted[np.clip((dress["uv"][:, 1] * high).astype(int), 0, high - 1), np.clip((dress["uv"][:, 0] * wide).astype(int), 0, wide - 1)]
    skinny = np.hypot(places[:, 0], places[:, 2] - neck[2]) < 0.062
    # The hair of her first head ends where that of the new one covers it.
    hair = (colour.max(1) < 60) & (places[:, 1] > neck[1] - 0.045) & (places[:, 2] < 0.03)
    gone = on_head | hair | (places[:, 1] > neck[1] - 0.005) & skinny
    corners = dress["corners"].reshape(-1, 3)
    corners = corners[~gone[corners].any(1)].ravel()
    made.append(costume("f-kecak-dress", "below", "female", places, normals, dress["uv"], bones, weights, corners, dress["picture"], net["female"]))
    eyes = np.array(read_part(PARTS / "head-southeastasian-f-long.part")[0]["eyes"]).mean(0)
    at, held, shares, corners = with_head(bust, eyes, body["female"])
    made.append(costume("f-kecak-head", "top", "female", at, bust["normals"], bust["uv"], held, shares, corners, bust["picture"], net["female"]))
    made.append(singer(body["male"], read_part(PARTS / "body-male.part")[1]["places"].astype(float)))
    made.append(small_head("hanoman", "male", PARTS / "head-southeastasian-m-short.part", body["male"]))
    made.append(small_head("sita", "female", PARTS / "head-southeastasian-f-short.part", body["female"]))
    for head, lists, picture in made:
        write_part(out, head, lists, picture)
        at = lists["places"]
        print(f"{head['name']}: {len(at)} corners, {len(lists['corners']) // 3} triangles, {at.min(0).round(3)} to {at.max(0).round(3)}")


if __name__ == "__main__":
    main()
