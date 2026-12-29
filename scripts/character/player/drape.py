"""Lays the blue shirt on him: cut to his measure (measure.py), out of his skin and down onto his shoulders. The lining
is laid, and wear.py takes the outside with collar and pocket along with it. The folds that the model came with stay, a
little weaker than they were.

    drape.py

Reads clothes/shirt/apart.npz, rig_wide.npz, old.npz and clothes/shorts/fit.npz, writes
clothes/shirt/hung.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import show
from measure import neighbours, normals, ramp, sleeves, to_measure, unit
from places import WORK

t0 = time.time()
# One unit of the model in metres, and where its middle comes to lie, before it is cut to his measure: so thick are
# its collar and its pocket, and so wear.py finds out what lies on which place of the lining.
SIZE, AT = 0.86, np.array([0.0, -0.052, 1.108])
# So many times the lining is evened out until all of its folds are gone, and so much of them comes back.
PLAIN, FOLDS = 60, 0.6
# How far it stays off his skin, in metres.
GAP = 0.0045
A = np.load(f'{WORK}/clothes/shirt/apart.npz')
R = np.load(f'{WORK}/rig_wide.npz')
S = np.load(f'{WORK}/clothes/shorts/fit.npz')
names = [str(x) for x in np.load(f'{WORK}/old.npz')['names']]
rest = dict(zip(names, R['rest'].astype('f8')))
bv, bt, W = R['v'].astype('f8'), R['t'], R['W'].astype('f8')
sv = S['v'].astype('f8')[np.unique(S['t'][(S['lining'][S['t']] < 0.5).all(1)])]
holds = lambda *some: W[:, [i for i, x in enumerate(names) if any(it in x for it in some)]].sum(1)
arm = holds('Arm', 'Hand')
trunk = bv[(arm < 0.45) & (np.abs(bv[:, 0]) < 0.19)]
shoulder, elbow = rest['LeftArm'], rest['LeftForeArm']
way = unit(elbow - shoulder)
own = bv[(bv[:, 0] > 0.12) & ((holds('LeftArm', 'LeftForeArm') > 0.5) | ((arm + holds('LeftShoulder') > 0.35) & (bv[:, 0] > 0.15)))]
SLICE = 0.006
heights = np.arange(0.86, 1.56, 0.02)
rings = [bv[(np.abs(bv[:, 2] - z) < SLICE) & (arm < 0.5), 1] for z in heights]
middle = lambda z: np.interp(z, heights, [(it.min() + it.max()) / 2 for it in rings])

# The lining as it was modelled, but facing outwards.
flat, t = A['v'].astype('f8'), A['t'][:, ::-1]
E = neighbours(t)
sides, count = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0, return_counts=True)
rim = np.zeros(len(flat), bool)
rim[sides[count == 1].ravel()] = True
many = np.maximum(np.bincount(E.ravel(), minlength=len(flat)), 1)[:, None]


def even(x, rounds, stays=None):
    for _ in range(rounds):
        new = 0.4 * x + 0.6 * np.stack([np.bincount(E[:, 0], x[E[:, 1], c], len(x)) + np.bincount(E[:, 1], x[E[:, 0], c], len(x)) for c in range(x.shape[1])], 1) / many
        x = new if stays is None else np.where(stays[:, None], x, new)
    return x


plain = even(flat, PLAIN, rim)
share = sleeves(A['v'], A['t'])
v = to_measure(
    plain, share, middle, lambda z: np.concatenate([it[np.abs(it[:, 2] - z) < SLICE] for it in (trunk, sv)]),
    lambda s: own[np.abs((own - shoulder) @ way - s) < SLICE], shoulder, elbow
)
fold = np.clip(((flat - plain) * SIZE * normals(plain, t)).sum(1), -0.02, 0.02)
v += normals(v, t) * (FOLDS * fold * (1 - ramp(v[:, 2], 1.36, 1.44)))[:, None]

# Out of his skin wherever it lies on him, and on his shoulders down to it.
skin = BVHTree.FromPolygons(bv.tolist(), bt.tolist())
side = np.abs(v[:, 0])
touches = np.maximum(ramp(v[:, 2], 1.18, 1.24), share)
over, cap = ramp(v[:, 2], 1.31, 1.37) * ramp(side, 0.055, 0.08), ramp(side, 0.195, 0.235)
move = np.zeros_like(v)
for turn in range(44):
    off, out = np.empty(len(v)), np.empty_like(v)
    for i, p in enumerate((v + move).tolist()):
        at, face, _, far = skin.find_nearest(Vector(p))
        gone = Vector(p) - at
        off[i] = far if gone.dot(face) >= 0 else -far
        out[i] = gone / (off[i] if far > 1e-6 else 1) if far > 1e-6 else face
    # On top of his shoulders and on the round of his arms it lies on him. Over the hollows behind them it goes straight.
    lies = np.maximum(ramp(out[:, 2], 0.60, 0.85) * (1 - ramp(out[:, 1], 0.20, 0.45)), cap * ramp(out[:, 2], 0.15, 0.45))
    push = np.maximum(GAP - off, 0) - over * lies * np.clip(off - GAP - 0.001, 0, 0.004)
    move += 0.8 * out * (push * touches)[:, None]
    if turn < 38:
        # What gives way takes what is around it along.
        move = 0.45 * move + 0.55 * even(move, 2)
v += move
print('off his skin mm, 0/5/50/95 %', (1000 * np.percentile(off[touches > 0.99], [0, 5, 50, 95])).round(1), 'moved by at most', (1000 * np.linalg.norm(move, axis=1).max()).round(1), f'{time.time() - t0:.0f}s')
np.savez(f'{WORK}/clothes/shirt/hung.npz', v=v, v0=A['v'] * SIZE + AT, t=A['t'], size=SIZE, at=AT)
s = show.Studio()
s.mesh(bv, bt, (0.55, 0.42, 0.34))
s.mesh(S['v'], S['t'], (0.3, 0.3, 0.32))
s.mesh(v, t, (0.45, 0.5, 0.58))
M = (0, 0, 1.18)
size = (800, 900)
s.shoot('hung', [('a', (0, -1, 0), M, 0.95, size), ('b', (0, 1, 0), M, 0.95, size), ('c', (1, 0, 0), M, 0.95, size), ('d', (0.7, 1, 0.3), M, 0.95, size), ('e', (-0.7, -1, 0.1), M, 0.95, size), ('f', (0, -1, 0.9), (0, 0, 1.4), 0.6, size)])
print(f'{time.time() - t0:.0f}s')
