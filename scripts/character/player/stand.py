"""The skeleton in the pose that Tripo's model stands in, and where its bones rest: all keep their lengths
and their places, but for the fingers, which are his own.

Reads old.npz, thin.npz and hands.npz, writes stand.npz. For Meshy's body meshy.py writes that file.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from places import WORK

K = np.load(WORK + '/old.npz')
L = np.load(WORK + '/thin.npz')
H = np.load(WORK + '/hands.npz')
names = [str(x) for x in K['names']]
ix = {n: i for i, n in enumerate(names)}
J = K['heads'].astype('f8')
B = len(names)
v = L['v'].astype('f8')[np.unique(L['t'])]
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


# The skeleton in Tripo's pose: all bones keep their lengths, but for the fingers.


def cut(at, way, far):
    way = unit(way)
    C = v - at
    h = C @ way
    m = (np.abs(h) < 0.004) & (np.linalg.norm(C, axis=1) < far)
    r = v[m]
    a = unit(np.cross(way, [0, 1, 0]))
    b = np.cross(way, a)
    x, y = ((r - at) @ a, (r - at) @ b)
    return at + a * (x.max() + x.min()) / 2 + b * (y.max() + y.min()) / 2


q = np.zeros((B, 3))
Q = np.tile(np.eye(3), (B, 1, 1))
shift = np.array([0.002, 0.057, 0.0])


def turn(a, b):
    """The shortest turn that takes one way to the other."""
    a, b = (unit(a), unit(b))
    c = np.cross(a, b)
    d = a @ b
    k = np.array([[0, -c[2], c[1]], [c[2], 0, -c[0]], [-c[1], c[0], 0]])
    return np.eye(3) + k + k @ k / (1 + d)


for n in (
    'Hips', 'Spine', 'Spine1', 'Spine2', 'Neck', 'Head', 'LeftShoulder', 'RightShoulder', 'LeftUpLeg', 'RightUpLeg'
):
    q[ix[n]] = J[ix[n]] + shift


def reach_for(parent, child, at):
    p, c = (ix[parent], ix[child])
    Q[p] = turn(J[c] - J[p], np.asarray(at) - q[p])
    q[c] = q[p] + Q[p] @ (J[c] - J[p])


for side, s in (('Left', 1), ('Right', -1)):
    reach_for(side + 'Shoulder', side + 'Arm', (s * 0.184, 0.05, 1.362))
    e = np.array([s * 0.241, 0.071, 1.147])
    e = cut(e, e - q[ix[side + 'Arm']], 0.075)
    reach_for(side + 'Arm', side + 'ForeArm', e)
    w = np.array([s * 0.3055, -0.004, 0.912])
    w = cut(w, w - q[ix[side + 'ForeArm']], 0.065)
    reach_for(side + 'ForeArm', side + 'Hand', w)
    k = np.array([s * 0.1115, 0.023, 0.5709])
    reach_for(side + 'UpLeg', side + 'Leg', k)
    a = np.array([s * 0.13, 0.0525, 0.0756])
    reach_for(side + 'Leg', side + 'Foot', a)
    # his toes point a little further out
    f = ix[side + 'Foot']
    tb = ix[side + 'ToeBase']
    o = J[tb] - J[f]
    yaw = np.arctan2(s * 0.055, 1.0)
    c, z = (np.cos(yaw), np.sin(yaw))
    Q[f] = np.array([[c, -z, 0], [z, c, 0], [0, 0, 1]])
    q[tb] = q[f] + Q[f] @ o
    Q[tb] = Q[f]
    # the foot keeps its height, whatever the shin does
    lift = J[f][2] - q[f][2]
    q[f][2] += lift
    q[tb][2] += lift
    # the hand: its turn from the four knuckles and the palm
    h = ix[side + 'Hand']
    F4 = ('Index', 'Middle', 'Ring', 'Pinky')
    a0 = np.array([J[ix[f'{side}Hand{f}1']] - J[h] for f in F4])
    a1 = np.array([H[f'{side}Hand{f}1'] - q[h] for f in F4])
    frame = lambda m: (
        lambda y, x: np.stack([unit(x - y * (x @ y)), y, np.cross(unit(x - y * (x @ y)), y)], 1)
    )(unit(m.mean(0)), m[0] - m[3])
    Q[h] = frame(a1) @ frame(a0).T
    print(
        side, 'arm joints', [np.round(q[ix[side + n]], 3).tolist() for n in ('Arm', 'ForeArm', 'Hand')],
        'wanted elbow', np.round(e, 3), 'wrist', np.round(w, 3), 'hand turned',
        np.round(np.degrees(np.arccos((np.trace(Q[h]) - 1) / 2)), 1)
    )


# The fingers: his own lengths and places, the same on both sides. His hand as it was made is a loose one: it is.
# bent by a share of what capture.py calls loose, about the same axes
LOOSE = (-3, [(22, 34, 18), (30, 40, 20), (36, 44, 22), (40, 46, 22)], (12, 14, 16))
SHARE, THUMB = (0.3, 0.5)


def about(axis, deg):
    x = unit(np.asarray(axis))
    r = np.radians(deg)
    k = np.array([[0, -x[2], x[1]], [x[2], 0, -x[0]], [-x[1], x[0], 0]])
    return np.eye(3) + np.sin(r) * k + (1 - np.cos(r)) * k @ k


rest = J.copy()
mirror = np.array([-1, 1, 1])
way = lambda x, y: J[ix[y]] - J[ix[x]]
own = {}
for side, left in (('Left', 1), ('Right', -1)):
    h = side + 'Hand'
    across = unit(np.cross(way(h, h + 'Index1'), way(h, h + 'Pinky1')))
    palm = across * (-1.0 if across[0] * left > 0 else 1.0)
    for number, f in enumerate(('Index', 'Middle', 'Ring', 'Pinky')):
        D = np.eye(3)
        for k in (1, 2, 3):
            w = way(f'{h}{f}{min(k, 2)}', f'{h}{f}{min(k, 2) + 1}')
            m = about(np.cross(w, palm), SHARE * LOOSE[1][number][k - 1])
            if k == 1:
                m = about(palm, LOOSE[0] * (1.5 - number) * left) @ m
            D = D @ m
            Q[ix[f'{h}{f}{k}']] = Q[ix[h]] @ D
    toward = way(h + 'Thumb1', h + 'Middle1') + 0.02 * palm
    axis = np.cross(way(h + 'Thumb2', h + 'Thumb3'), toward)
    D = np.eye(3)
    for k in (1, 2, 3):
        D = D @ about(axis, THUMB * LOOSE[2][k - 1])
        Q[ix[f'{h}Thumb{k}']] = Q[ix[h]] @ D
    for f in ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky'):
        last = h
        for k in (1, 2, 3):
            b = f'{h}{f}{k}'
            q[ix[b]] = H[b]
            own[b] = Q[ix[last]].T @ (H[b] - (q[ix[h]] if k == 1 else H[last]))
            last = b
for f in ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky'):
    for k in (1, 2, 3):
        o = (own[f'LeftHand{f}{k}'] + own[f'RightHand{f}{k}'] * mirror) / 2
        for s in ('Left', 'Right'):
            b = f'{s}Hand{f}{k}'
            rest[ix[b]] = rest[
                ix[f'{s}Hand' if k == 1 else f'{s}Hand{f}{k - 1}']
            ] + o * (1 if s == 'Left' else mirror)
    print(
        f'{f:7s} left and right differ by mm',
        np.round(
            np.abs(np.array([own[f'LeftHand{f}{k}'] - own[f'RightHand{f}{k}'] * mirror for k in (1, 2, 3)])) * 1000,
            1
        ).tolist()
    )
np.savez(WORK + '/stand.npz', q=q, Q=Q, rest=rest)
