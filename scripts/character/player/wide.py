"""Under the arms and between the legs two parts of the body lie close together. There the skin goes over
from one to the other within millimetres, and would tear when a limb is lifted. Here it takes a
hand's breadth for that.

Reads rig.npz, old.npz and daylight.npy, writes rig_wide.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from places import WORK

t0 = time.time()
# over how many metres the skin goes from one part to the other
reach = dict(arm=0.075, leg=0.075)
R = dict(np.load(WORK + '/rig.npz'))
K = np.load(WORK + '/old.npz')
names = [str(x) for x in K['names']]
v, t, W, lab = (R['posed'].astype('f8'), R['t'], R['W'].astype('f8'), R['lab'])
n = len(v)
E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
el = np.linalg.norm(v[E[:, 0]] - v[E[:, 1]], axis=1)
ew = 1 / np.maximum(el, 0.0004)


def away(m, most):
    d = np.where(m, 0.0, 9.0)
    for _ in range(600):
        e = d.copy()
        np.minimum.at(e, E[:, 0], d[E[:, 1]] + el)
        np.minimum.at(e, E[:, 1], d[E[:, 0]] + el)
        if np.abs(e - d)[np.minimum(e, d) < most].max(initial=0) < 1e-07:
            break
        d = e
    return d


def fill(W, fixed, rounds=1500):
    free = ~fixed
    use = free[E].any(1)
    e, w = (E[use], ew[use])
    cols = np.nonzero((W[np.unique(e)] != 0).any(0))[0]
    X = W[:, cols].copy()
    dg = np.maximum(np.bincount(e[:, 0], w, n) + np.bincount(e[:, 1], w, n), 1e-09)[:, None]

    def lap(Y):
        g = w[:, None] * (Y[e[:, 0]] - Y[e[:, 1]])
        o = np.stack(
            [np.bincount(e[:, 0], g[:, c], n) - np.bincount(e[:, 1], g[:, c], n) for c in range(Y.shape[1])], 1
        )
        o[fixed] = 0
        return o
    r = -lap(X)
    z = r / dg
    p = z.copy()
    rz = (r * z).sum(0)
    start = rz.max()
    for k in range(rounds):
        ap = lap(p)
        a = rz / np.maximum((p * ap).sum(0), 1e-30)
        X += a * p
        r -= a * ap
        z = r / dg
        new = (r * z).sum(0)
        if new.max() < 1e-09 * start:
            break
        p = z + new / np.maximum(rz, 1e-30) * p
        rz = new
    O = W.copy()
    O[:, cols] = X
    return (O, k)


# Deep in the folds the surface is rough, since nobody could see it there: it is made even, less and
# less toward the outside.
op = np.load(WORK + '/daylight.npy')
ax, vz = (np.abs(v[:, 0]), v[:, 2])
v0 = v.copy()
FOLD, RIM = (0.34, 0.045)
dn = np.maximum(np.bincount(E.ravel(), minlength=n), 1)[:, None]
for kind, m in (
    ('arm', (op < FOLD) & (ax > 0.1) & (ax < 0.24) & (vz > 1.17) & (vz < 1.4) & (lab != 2)),
    ('leg', (op < FOLD) & (ax < 0.09) & (vz > 0.7) & (vz < 0.93))
):
    d = away(m, RIM + 0.01)
    near = d < RIM
    f = np.clip(1 - d / RIM, 0, 1)
    f = (f * f * (3 - 2 * f))[:, None]
    e = E[near[E].any(1)]
    ids = np.nonzero(near)[0]
    for _ in range(80):
        q = np.stack(
            [np.bincount(e[:, 0], v[e[:, 1], c], n) + np.bincount(e[:, 1], v[e[:, 0], c], n) for c in range(3)], 1
        )
        k = np.maximum(np.bincount(e.ravel(), minlength=n), 1)[:, None]
        v[ids] += (0.6 * f * (q / k - v))[ids]
    w = np.linalg.norm(v - v0, axis=1) * 1000
    q = v0[m]
    print(
        'fold', kind, m.sum(), 'corners deep,', near.sum(), 'touched, from', np.round(q.min(0), 2).tolist(), 'to',
        np.round(q.max(0), 2).tolist(), 'moved mm: median', np.median(w[m]).round(1), 'most', w[near].max().round(1)
    )
el = np.linalg.norm(v[E[:, 0]] - v[E[:, 1]], axis=1)
ew = 1 / np.maximum(el, 0.0004)


def steepness(a):
    A, B, C = (v[t[:, 0]], v[t[:, 1]], v[t[:, 2]])
    e1, e2 = (B - A, C - A)
    nn = np.cross(e1, e2)
    nn /= np.maximum((nn ** 2).sum(1, keepdims=True), 1e-18)
    g = np.cross(e2, nn) * (
        a[t[:, 1]] - a[t[:, 0]]
    )[:, None] + np.cross(nn, e1) * (a[t[:, 2]] - a[t[:, 0]])[:, None]
    return np.linalg.norm(g, axis=1)


limb = dict(arm=('Arm', 'ForeArm', 'Hand'), leg=('UpLeg', 'Leg', 'Foot', 'ToeBase'))
for kind, limit in (('arm', 18.0), ('leg', 18.0)):
    seeds = np.zeros(n, bool)
    for side in ('Left', 'Right'):
        cols = [
            i for i,
            x in enumerate(names) if any(
                (x == side + l or (l == 'Hand' and x.startswith(side + 'Hand')) for l in limb[kind])
            )
        ]
        a = W[:, cols].sum(1)
        g = steepness(a)
        m = (g > limit) & (np.ptp(a[t], axis=1) > 0.004)
        seeds[t[m].ravel()] = True
        q = v[np.unique(t[m])]
        print(
            kind, side, 'steep corners', len(q), 'steepest one in',
            f'{1000 / np.percentile(g[g > 1], 99.5):.0f} mm', 'from', np.round(q.min(0), 2).tolist(), 'to',
            np.round(q.max(0), 2).tolist()
        )
    d = away(seeds, reach[kind] + 0.01)
    zone = d < reach[kind]
    W2, k = fill(W, ~zone)
    W2 = np.clip(W2, 0, None)
    W2 /= W2.sum(1, keepdims=True)
    # the rim of the zone is rounded off
    near = d < reach[kind] + 0.02
    dg = np.bincount(E[:, 0], ew, n) + np.bincount(E[:, 1], ew, n)
    cols = np.nonzero((W2[near] != 0).any(0))[0]
    for _ in range(30):
        s = np.stack(
            [
                np.bincount(E[:, 0], ew * W2[E[:, 1], c], n) + np.bincount(E[:, 1], ew * W2[E[:, 0], c], n)
                for c in cols
            ],
            1
        ) / dg[:, None]
        W2[np.ix_(near, cols)] = 0.5 * W2[np.ix_(near, cols)] + 0.5 * s[near]
    W = W2
    print(kind, 'corners given new shares', zone.sum(), 'in', k, 'rounds', f'{time.time() - t0:.0f}s')
# at most four, and nothing jumps where one drops out
fifth = -np.sort(-W, 1)[:, 4:5]
print('fifth bone: most', fifth.max().round(3))
W = np.maximum(W - fifth, 0)
W /= W.sum(1, keepdims=True)


# Back into the rest pose with the new shares.


def quat(M):
    """The quaternion of a matrix that turns, w first."""
    x = np.array(
        [
            1 + M[0, 0] + M[1, 1] + M[2, 2], 1 + M[0, 0] - M[1, 1] - M[2, 2], 1 - M[0, 0] + M[1, 1] - M[2, 2],
            1 - M[0, 0] - M[1, 1] + M[2, 2]
        ]
    )
    k = int(np.argmax(x))
    s = 2 * np.sqrt(x[k])
    return np.array(
        {
            0: [s / 4, (M[2, 1] - M[1, 2]) / s, (M[0, 2] - M[2, 0]) / s, (M[1, 0] - M[0, 1]) / s],
            1: [(M[2, 1] - M[1, 2]) / s, s / 4, (M[0, 1] + M[1, 0]) / s, (M[0, 2] + M[2, 0]) / s],
            2: [(M[0, 2] - M[2, 0]) / s, (M[0, 1] + M[1, 0]) / s, s / 4, (M[1, 2] + M[2, 1]) / s],
            3: [(M[1, 0] - M[0, 1]) / s, (M[0, 2] + M[2, 0]) / s, (M[1, 2] + M[2, 1]) / s, s / 4]
        }[k]
    )


def mul(a, b):
    w, x, y, z = np.moveaxis(a, -1, 0)
    W_, X_, Y_, Z_ = np.moveaxis(b, -1, 0)
    return np.stack(
        [
            w * W_ - x * X_ - y * Y_ - z * Z_, w * X_ + x * W_ + y * Z_ - z * Y_, w * Y_ - x * Z_ + y * W_ + z * X_,
            w * Z_ + x * Y_ - y * X_ + z * W_
        ],
        -1
    )


q, Q, rest = (R['q'], R['Q'], R['rest'])


def dual(M, at, to):
    r = quat(M)
    r = -r if r[0] < 0 else r
    return (r, 0.5 * mul(np.concatenate([[0], to - M @ at]), r))


def move(P, N, W, D):
    r = W @ np.array([d[0] for d in D])
    e = W @ np.array([d[1] for d in D])
    l = np.linalg.norm(r, axis=1, keepdims=True)
    r /= l
    e /= l
    w, x = (r[:, :1], r[:, 1:])
    rot = lambda a: a + 2 * np.cross(x, np.cross(x, a) + w * a)
    return (rot(P) + 2 * (w * e[:, 1:] - e[:, :1] * x + np.cross(x, e[:, 1:])), rot(N))


B = len(names)
fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
vn = np.stack([sum((np.bincount(t[:, a], fn[:, c], n) for a in range(3))) for c in range(3)], 1)
vn /= np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-12)
r, _ = move(v, vn, W, [dual(Q[b].T, q[b], rest[b]) for b in range(B)])
again, _ = move(r, vn, W, [dual(Q[b], rest[b], q[b]) for b in range(B)])
print(
    'there and back mm, most', (np.linalg.norm(again - v, axis=1).max() * 1000).round(3), 'moved in rest mm, most',
    (np.linalg.norm(r - R['v'], axis=1).max() * 1000).round(1)
)
f = np.cross(r[t[:, 1]] - r[t[:, 0]], r[t[:, 2]] - r[t[:, 0]])
rn = np.stack([sum((np.bincount(t[:, a], f[:, c], n) for a in range(3))) for c in range(3)], 1)
rn /= np.maximum(np.linalg.norm(rn, axis=1, keepdims=True), 1e-12)
R['v'], R['W'], R['posed'] = (r, W, v)
keep = lab != 2
R['n'] = np.where(keep[:, None], rn, R['n'])
np.savez(WORK + '/rig_wide.npz', **R)
print(f'{time.time() - t0:.0f}s')
