"""A pump gun with a stock of oiled wood and no name on it. Its muzzle looks along -y, and its middle is where a hand
carries it, just in front of the box with the trigger. The grip in front, which slides on it to load it, is a model of
its own, `longgunpump`, in the same place."""

import math
import os
import sys

import numpy as np
from mathutils import Vector
from mathutils.geometry import tessellate_polygon

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import clouds, noise  # noqa: E402
from shape import Model, begin, smooth, through  # noqa: E402

# Where a hand carries it, behind its muzzle and above the middle of its box.
HOLDS = np.array([0.0, -0.190, -0.003])
# So many tones of wood there are, from the dark lines in it to the light ones between them.
TONES = 12


def palette():
    share = np.linspace(0, 1, TONES)[:, None]
    wood = np.array([74, 38, 20]) * (1 - share) + np.array([170, 104, 58]) * share
    tones = {f"wood{index}": (tuple(it), 0.40 + 0.10 * (1 - index / TONES), 0.0) for index, it in enumerate(wood)}
    return {"steel": ((62, 66, 74), 0.46, 0.85), "bright": ((118, 122, 128), 0.38, 1.0), "worn": ((92, 96, 104), 0.40, 0.95),
            "dark": ((12, 12, 13), 0.8, 0.0), "rubber": ((34, 35, 38), 0.6, 0.0), "brass": ((222, 176, 92), 0.30, 1.0), **tones}


def slab(model, outline, half, paint, edge=0.0015, aside=0.0, **more):
    """A plate with that outline, seen from its side as pairs of how far back and how far up, which is twice `half`
    thick. Its edges are cut off."""
    line = np.asarray(outline, float)
    if np.sum(line[:, 0] * np.roll(line[:, 1], -1) - np.roll(line[:, 0], -1) * line[:, 1]) < 0:
        line = line[::-1]
    before, after = line - np.roll(line, 1, 0), np.roll(line, -1, 0) - line
    before, after = (it / np.maximum(np.linalg.norm(it, axis=1), 1e-9)[:, None] for it in (before, after))
    out = np.stack([before[:, 1] + after[:, 1], -before[:, 0] - after[:, 0]], 1)
    out /= np.maximum(np.linalg.norm(out, axis=1), 0.35)[:, None]
    small = line - edge * out
    rows = [np.column_stack([np.full(len(it), aside + x), it]) for x, it in ((-half, small), (edge - half, line), (half - edge, line), (half, small))]
    model.sheet(rows, paint, rings=True, **more)
    faces = tessellate_polygon([[Vector((*it, 0)) for it in small]])
    for row, turned in ((rows[0], False), (rows[3], True)):
        some = []
        for face in faces:
            a, b, c = (small[it] for it in face)
            right = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]) > 0
            some.append(list(face) if right == turned else list(face)[::-1])
        model.part(row, some, paint, **more)


def bent(points, steps=8):
    """A smooth line through some points."""
    points = np.asarray(points, float)
    lines = [through(np.arange(len(points)), points[:, axis]) for axis in range(points.shape[1])]
    fine = np.linspace(0, len(points) - 1, steps * (len(points) - 1) + 1)
    return np.stack([it(fine) for it in lines], 1)


def grained(model, body, along, around, few):
    """Something of wood: `body` tells its points for places along it and around it. Its grain runs along it."""
    turn = np.linspace(0, 2 * math.pi, around, endpoint=False)
    points = body(along, turn)
    flat = points * [1, 1, 1]
    flat[..., 2] += 0.010 * np.sin(9 * flat[..., 1] + 1.4) + 0.004 * noise(flat, 0.09, 5)
    lines = 0.62 * clouds(flat, (0.0065, 0.20, 0.0065), 3, 2) + 0.55 * clouds(flat, (0.0017, 0.055, 0.0017), 2, 3)
    tone = np.clip(((0.52 + 0.36 * lines + 0.10 * noise(flat, 0.16, 7)) * TONES).astype(int), 0, TONES - 1)
    model.sheet(points, lambda i, j: f"wood{tone[i, j]}", rings=True, caps=("wood5", "wood5"), flip=True, only_seen=True)
    # What the game draws of it lies just below that.
    turn = np.linspace(0, 2 * math.pi, 22, endpoint=False)
    rows = body(few, turn)
    middle = rows.mean(1, keepdims=True)
    model.sheet(middle + 0.985 * (rows - middle), "wood6", rings=True, caps=("wood5", "wood5"), flip=True)


def stock(y, turn):
    """From the hand to the shoulder: how high its middle is there, half its height and half its width."""
    high = through([0.060, 0.100, 0.150, 0.220, 0.385], [0.004, -0.0065, -0.0165, -0.0255, -0.0420])(y)[:, None]
    tall = through([0.060, 0.100, 0.140, 0.200, 0.290, 0.385], [0.0215, 0.0185, 0.0190, 0.0290, 0.0410, 0.0520])(y)[:, None]
    half = through([0.060, 0.110, 0.200, 0.385], [0.0140, 0.0145, 0.0165, 0.0180])(y)[:, None]
    bow = lambda it: np.sign(it) * np.abs(it) ** 0.85
    x, z = half * bow(np.cos(turn)), high + tall * bow(np.sin(turn))
    return np.stack(np.broadcast_arrays(x, y[:, None], z), -1)


def slide(at, turn):
    """The grip in front, which slides on the tube to load it, with grooves for the fingers."""
    ends = np.minimum(smooth(-0.001, 0.005, at), smooth(0.157, 0.151, at))
    groove = smooth(0.0030, 0.0016, np.abs((at - 0.012) % 0.0105 - 0.0084)) * (at > 0.012) * (at < 0.146)
    far = (0.0150 + 0.0060 * ends - 0.0028 * groove)[:, None]
    x, z = 0.94 * far * np.cos(turn), -0.0135 + 1.12 * far * np.sin(turn)
    return np.stack(np.broadcast_arrays(x, (at - 0.486)[:, None], z), -1)


def pump(model):
    """That grip, and the two bars from it into the box."""
    grained(model, slide, np.linspace(0, 0.156, 330), 120, np.concatenate([[0, 0.003, 0.007], np.linspace(0.02, 0.136, 4), [0.149, 0.153, 0.156]]))
    for x in (-0.0118, 0.0118):
        model.block((x - 0.0012, -0.345, -0.0150), (x + 0.0012, -0.120, -0.0080), "worn", edge=0.0006)


def gun(model):
    grained(model, stock, np.linspace(0.060, 0.385, 420), 150, np.linspace(0.060, 0.385, 14))
    end = stock(np.array([0.385]), np.linspace(0, 2 * math.pi, 40, endpoint=False))[0]
    pad = [end * [1.02, 1, 1] + [0, it, 0] for it in (-0.001, 0.004, 0.018, 0.022)]
    pad[-1] = (pad[-1] - pad[-1].mean(0)) * [0.8, 1, 0.94] + pad[-1].mean(0)
    model.sheet(pad, "rubber", rings=True, caps=("rubber", "rubber"), flip=True)
    # The box in the middle, with the opening for shells and the trigger below it.
    box = [(-0.135, -0.022), (-0.135, 0.020), (-0.128, 0.026), (0.040, 0.026), (0.068, 0.018), (0.074, 0.006), (0.066, -0.018), (0.052, -0.022)]
    slab(model, box, 0.0165, "steel", 0.0045)
    slab(model, [(-0.105, 0.004), (-0.105, 0.0205), (-0.036, 0.0205), (-0.036, 0.004)], 0.01665, "bright", 0.0010, only_seen=True)
    for y, z in ((0.030, 0.002), (0.012, -0.012), (0.050, -0.012)):
        model.turned([(0, 0.0), (0, 0.0030), (0.0335, 0.0030), (0.0335, 0.0)], "worn", (-0.01675, y, z), (1, 0, 0), 14, only_seen=True)
    guard = bent([(-0.032, -0.020), (-0.035, -0.036), (-0.028, -0.050), (-0.006, -0.053), (0.018, -0.047), (0.034, -0.028)], 5)
    for x in (-0.0030, 0.0030):
        model.pipe([(x, *it) for it in guard], 0.0028, "steel", around=8)
    slab(model, [(-0.004, -0.020), (0.006, -0.020), (0.003, -0.034), (-0.006, -0.043), (-0.008, -0.041), (-0.003, -0.031)], 0.0032, "bright", 0.0010)
    # The barrel, the tube with the shells below it, and the ring that holds both together.
    model.turned([(0, 0.0080), (0, 0.0112), (0.006, 0.0115), (0.39, 0.0125)], "steel", (0, -0.520, 0.0095), around=24)
    model.turned([(0, 0.0080), (0.03, 0.0078)][::-1], "dark", (0, -0.5199, 0.0095), around=24)
    model.turned([(0, 0.0), (0, 0.0082)], "dark", (0, -0.5080, 0.0095), around=24)
    model.turned([(0, 0.0), (0, 0.0090), (0.004, 0.0122), (0.020, 0.0122), (0.021, 0.0108), (0.30, 0.0108)], "steel", (0, -0.4300, -0.0170), around=24)
    model.block((-0.0045, -0.4200, -0.0170), (0.0045, -0.4090, 0.0060), "steel", edge=0.001)
    model.turned([(0, 0.0), (0, 0.0030), (0.004, 0.0032), (0.0058, 0.0018), (0.0062, 0.0)], "brass", (0, -0.5090, 0.0205), (0, 0, 1), 12)
    # What the strap goes through.
    for y, z in ((-0.402, -0.0325), (0.330, -0.0860)):
        model.pipe([(0, y + 0.007 * math.cos(it), z + 0.007 * math.sin(it)) for it in np.linspace(0, 2 * math.pi, 14, endpoint=False)], 0.0014, "bright", around=6, closed=True)


def main():
    out = begin()
    model = Model(palette())
    (pump if os.path.splitext(os.path.basename(out))[0] == "longgunpump" else gun)(model)
    model.parts = [(points - HOLDS, *rest) for points, *rest in model.parts]
    model.save(out, 34)


if __name__ == "__main__":
    main()
