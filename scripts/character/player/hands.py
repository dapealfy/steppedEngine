"""The joints of both hands on Tripo's body, from the creases and knuckles that one can see.

Reads light.npz and fingers.npz, writes hands.npz.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import show
from places import WORK

L = np.load(WORK + '/light.npz')
v, t = (L['v'].astype('f8'), L['t'])
tree = BVHTree.FromPolygons([Vector(p) for p in v], t.tolist())
fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
fn /= np.maximum(np.linalg.norm(fn, axis=1, keepdims=True), 1e-12)
F = np.load(WORK + '/fingers.npz')
# (y, z) seen from outside for the fingers: knuckle, middle crease, end crease; (x, z) seen from the
# front for the thumb
seen = {
    'Left': dict(
        Index=[(-0.067, 0.8395), (-0.0717, 0.786), (-0.0735, 0.7587)],
        Middle=[(-0.0445, 0.8385), (-0.0438, 0.7777), (-0.044, 0.7532)],
        Ring=[(-0.01, 0.8375), (-0.0147, 0.7834), (-0.015, 0.7593)],
        Pinky=[(0.019, 0.835), (0.0145, 0.7935), (0.0145, 0.7755)],
        Thumb=[(0.286, 0.903), (0.2698, 0.869), (0.2661, 0.8318)]
    ),
    'Right': dict(
        Index=[(-0.0655, 0.8395), (-0.0722, 0.7845), (-0.075, 0.7579)],
        Middle=[(-0.0415, 0.8385), (-0.0434, 0.7767), (-0.047, 0.7524)],
        Ring=[(-0.011, 0.8375), (-0.0136, 0.7827), (-0.0155, 0.759)],
        Pinky=[(0.015, 0.835), (0.0141, 0.7922), (0.0141, 0.7745)],
        Thumb=[(-0.286, 0.903), (-0.2715, 0.869), (-0.2658, 0.8324)]
    )
}
# how far through the hand the joint lies
deep = dict(knuckle=0.4, Thumb1=0.5)
joints = {}


def through(o, d):
    p, n, f, _ = tree.ray_cast(Vector(o), Vector(d))
    p = np.array(p)
    return (p, fn[f])


for side, fingers in seen.items():
    sx = 1 if side == 'Left' else -1
    for name, spots in fingers.items():
        for k, (a, z) in enumerate(spots):
            full = f'{side}Hand{name}{k + 1}'
            p, n = through((sx * 0.6, a, z), (-sx, 0, 0)) if name != 'Thumb' else through((a, -0.5, z), (0, 1, 0))
            # across the finger, not along the normal of a wrinkle: the mean of the normals around
            near = np.linalg.norm(v[t].mean(1) - p, axis=1) < 0.006
            m = fn[near & (fn @ n > 0.5)].mean(0)
            m /= np.linalg.norm(m)
            q, _ = through(p - m * 0.002, -m)
            thick = np.linalg.norm(q - p)
            share = 0.4 if k == 0 and name != 'Thumb' else 0.5
            if full.endswith('Thumb1'):
                joints[full] = p - m * 0.013
            else:
                joints[full] = p - m * thick * share
            print(f'{full:18s} thick {thick * 1000:5.1f} mm  joint', np.round(joints[full], 4))
        joints[f'{side}Hand{name}Tip'] = v[F[f'{side}Hand{name}_tip'][1]]
for n in ('Index', 'Middle', 'Ring', 'Pinky', 'Thumb'):
    for s in ('Left', 'Right'):
        q = [joints[f'{s}Hand{n}{k}'] for k in ('1', '2', '3', 'Tip')]
        print(s, n, 'lengths mm', [round(float(np.linalg.norm(b - a) * 1000), 1) for a, b in zip(q, q[1:])])
np.savez(WORK + '/hands.npz', **joints)
bead = np.array([[1, 0, 0], [0, 1, 0], [0, 0, 1], [-1, 0, 0], [0, -1, 0], [0, 0, -1]], 'f8')
bt = np.array([[0, 1, 2], [1, 3, 2], [3, 4, 2], [4, 0, 2], [1, 0, 5], [3, 1, 5], [4, 3, 5], [0, 4, 5]])
s = show.Studio()
s.mesh(v, t, (0.62, 0.62, 0.62))
for tag, d, mid in (
    ('Lo', (1, 0, 0), (0.31, -0.04, 0.83)), ('Lf', (0, -1, 0), (0.29, -0.04, 0.83)),
    ('Li', (-1, 0, 0), (0.31, -0.04, 0.83)), ('Rf', (0, -1, 0), (-0.29, -0.04, 0.83)),
    ('Ro', (-1, 0, 0), (-0.31, -0.04, 0.83))
):
    q = [
        p + np.array(d) * 0.12 for n,
        p in joints.items() if n.startswith('Left' if tag[0] == 'L' else 'Right') and (not n.endswith('Tip'))
    ]
    o = s.mesh(
        np.concatenate([p + bead * 0.0018 for p in q]), np.concatenate([bt + 6 * k for k in range(len(q))]),
        (0.9, 0.03, 0.02), smooth=False
    )
    if tag == 'Li':
        o.hide_render = True
        continue
    s.shoot('hj', [(tag, d, mid, 0.24, (900, 900))])
    o.hide_render = True
