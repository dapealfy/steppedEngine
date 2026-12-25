"""The skeleton in the pose that Tripo's model stands in, how much each bone holds each corner, and the
body in the rest pose of the player's skeleton, so that all recordings fit him.

Reads old.npz, thin.npz, hands.npz, laid.npz and laid_fine.npz, writes rig.npz.
"""

import heapq
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

import show
from places import WORK

t0 = time.time()
K = np.load(WORK + '/old.npz')
L = np.load(WORK + '/thin.npz')
H = np.load(WORK + '/hands.npz')
R = np.load(WORK + '/laid.npz')
FN = np.load(WORK + '/laid_fine.npz')
names = [str(x) for x in K['names']]
ix = {n: i for i, n in enumerate(names)}
par = K['parents']
J = K['heads'].astype('f8')
B = len(names)
v, t, lab, vn = (L['v'].astype('f8'), L['t'], L['lab'], L['n'].astype('f8'))
used = np.unique(t)
again_ = -np.ones(len(v), 'i8')
again_[used] = np.arange(len(used))
v, lab, vn, t, colour = (v[used], lab[used], vn[used], again_[t].astype('i4'), L['col'][used])
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
finger = np.array([any((f in n for f in ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky'))) for n in names])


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


# Weights: from the old body where it lies on this one.
E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
ew = 1 / np.maximum(np.linalg.norm(v[E[:, 0]] - v[E[:, 1]], axis=1), 0.0004)
n = len(v)
W0 = K['body_w'].astype('f8')
W0 /= np.maximum(W0.sum(1, keepdims=True), 1e-09)
OP = FN['P'].astype('f8')
OT = K['body_t']
# hands as one, their fingers come later
for s in ('Left', 'Right'):
    h = ix[s + 'Hand']
    own = [i for i in range(B) if finger[i] and names[i].startswith(s)]
    W0[:, h] += W0[:, own].sum(1)
    W0[:, own] = 0
wrist = np.maximum(W0[:, ix['LeftHand']], W0[:, ix['RightHand']]) > 0.5
OP = np.where(wrist[:, None], R['P'], OP)
tree = BVHTree.FromPolygons([Vector(p) for p in OP], OT.tolist())
ofn = unit(np.cross(OP[OT[:, 1]] - OP[OT[:, 0]], OP[OT[:, 2]] - OP[OT[:, 0]]))
W = np.zeros((n, B))
ok = np.zeros(n, bool)
hair = lab == 2
crown = v[:, 2] > 1.6
for i in range(n):
    if crown[i] or hair[i]:
        continue
    p, _, f, d = tree.find_nearest(Vector(v[i]), 0.02)
    if p is None or d > (0.012 if lab[i] == 1 else 0.006) or ofn[f] @ vn[i] < 0.5:
        continue
    a, b, c = OT[f]
    A = np.stack([OP[b] - OP[a], OP[c] - OP[a]], 1)
    x = np.linalg.lstsq(A, np.array(p) - OP[a], rcond=None)[0]
    W[i] = (1 - x.sum()) * W0[a] + x[0] * W0[b] + x[1] * W0[c]
    ok[i] = True
head = ix['Head']
sure = crown | hair & (v[:, 2] > 1.5)
W[sure] = 0
W[sure, head] = 1
ok |= sure
print('weights taken over for', np.round(ok.mean(), 3), f'{time.time() - t0:.0f}s')


def fill(W, fixed, rounds=300):
    """What lies between fixed corners changes evenly from one to the other."""
    free = np.nonzero(~fixed)[0]
    if not len(free):
        return W
    pos = -np.ones(n, 'i8')
    pos[free] = np.arange(len(free))
    use = (pos[E[:, 0]] >= 0) | (pos[E[:, 1]] >= 0)
    e, w = (E[use], ew[use])
    cols = np.nonzero((W != 0).any(0))[0]
    X = W[:, cols].copy()
    dg = np.bincount(e[:, 0], w, n) + np.bincount(e[:, 1], w, n)

    def lap(Y):
        g = w[:, None] * (Y[e[:, 0]] - Y[e[:, 1]])
        o = np.zeros_like(Y)
        for c in range(Y.shape[1]):
            o[:, c] = np.bincount(e[:, 0], g[:, c], n) - np.bincount(e[:, 1], g[:, c], n)
        o[fixed] = 0
        return o
    X[free] = 0
    r = -lap(X)
    z = r / dg.clip(1e-09)[:, None]
    z[fixed] = 0
    p = z.copy()
    rz = (r * z).sum(0)
    for _ in range(rounds):
        ap = lap(p)
        a = rz / np.maximum((p * ap).sum(0), 1e-30)
        X += a * p
        r -= a * ap
        z = r / dg.clip(1e-09)[:, None]
        z[fixed] = 0
        new = (r * z).sum(0)
        if new.max() < 1e-09:
            break
        p = z + new / np.maximum(rz, 1e-30) * p
        rz = new
    O = W.copy()
    O[:, cols] = X
    return O


def soften(W, rounds, where=None, by=0.5):
    for _ in range(rounds):
        s = np.zeros_like(W)
        d = np.bincount(E[:, 0], ew, n) + np.bincount(E[:, 1], ew, n)
        for c in np.nonzero((W != 0).any(0))[0]:
            s[:, c] = np.bincount(E[:, 0], ew * W[E[:, 1], c], n) + np.bincount(E[:, 1], ew * W[E[:, 0], c], n)
        new = (1 - by) * W + by * s / d[:, None]
        W = new if where is None else np.where(where[:, None], new, W)
    return W


W = fill(W, ok)
W = np.clip(W, 0, None)
W /= np.maximum(W.sum(1, keepdims=True), 1e-09)
W = soften(W, 12, ~crown)
print('filled and softened', f'{time.time() - t0:.0f}s')


# The share of each finger in its hand.


def ways(starts, ids):
    where = -np.ones(n, 'i8')
    where[ids] = np.arange(len(ids))
    e = where[E]
    e = e[(e >= 0).all(1)]
    P = v[ids]
    w = np.linalg.norm(P[e[:, 0]] - P[e[:, 1]], axis=1)
    src = np.concatenate([e[:, 0], e[:, 1]])
    o = np.argsort(src, kind='stable')
    to = np.concatenate([e[:, 1], e[:, 0]])[o].tolist()
    ww = np.concatenate([w, w])[o].tolist()
    st = np.searchsorted(src[o], np.arange(len(ids) + 1)).tolist()
    D = [1000000000.0] * len(ids)
    l = [-1] * len(ids)
    qh = []
    for k, p in enumerate(starts):
        i = int(np.argmin(np.linalg.norm(P - p, axis=1)))
        D[i] = 0.0
        l[i] = k
        qh.append((0.0, i))
    heapq.heapify(qh)
    while qh:
        d, i = heapq.heappop(qh)
        if d > D[i]:
            continue
        for a in range(st[i], st[i + 1]):
            j = to[a]
            m = d + ww[a]
            if m < D[j]:
                D[j] = m
                l[j] = l[i]
                heapq.heappush(qh, (m, j))
    return (np.array(l), np.array(D))


ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))
FG = ('Thumb', 'Index', 'Middle', 'Ring', 'Pinky')
alone = dict(Thumb=0.058, Index=0.08, Middle=0.084, Ring=0.078, Pinky=0.064)
for side, s in (('Left', 1), ('Right', -1)):
    h = ix[side + 'Hand']
    ids = np.nonzero((v[:, 0] * s > 0.235) & (v[:, 2] < 1.0) & (v[:, 2] > 0.7))[0]
    l, D = ways([H[f'{side}Hand{f}Tip'] for f in FG], ids)
    P = v[ids]
    share = np.zeros((n, B))
    fixed = np.ones(n, bool)
    fixed[ids] = False
    far_from_all = np.ones(len(ids), bool)
    for k, f in enumerate(FG):
        b = [ix[f'{side}Hand{f}{j}'] for j in (1, 2, 3)]
        a = [H[f'{side}Hand{f}{j}'] for j in (1, 2, 3, 'Tip')]
        d1, d2, d3 = (unit(a[1] - a[0]), unit(a[2] - a[1]), unit(a[3] - a[2]))
        # at each joint the bend is shared out along the plane that halves the angle
        u1 = (P - a[0]) @ d1 if f != 'Thumb' else (P - a[0]) @ d1
        u2 = (P - a[1]) @ unit(d1 + d2)
        u3 = (P - a[2]) @ unit(d2 + d3)
        g1 = ramp(u1, -0.01, 0.012) if f != 'Thumb' else ramp(u1, -0.006, 0.02)
        g2 = ramp(u2, -0.0065, 0.0065) if f != 'Thumb' else ramp(u2, -0.009, 0.009)
        g3 = ramp(u3, -0.0055, 0.0055)
        w3 = g3 * g2
        w2 = g2 * (1 - g3)
        w1 = g1 * (1 - g2)
        off = P - a[0] - np.clip(u1, -0.03, np.linalg.norm(a[1] - a[0]))[:, None] * d1
        wide = np.linalg.norm(off, axis=1)
        tip = (l == k) & (D < alone[f])
        column = (wide < (0.0085 if f != 'Thumb' else 0.0125)) & (u1 > -0.03) & (u2 < 0.004)
        # the back of the hand and the palm right above and below the bone
        if f != 'Thumb':
            across = unit(H[f'{side}HandPinky1'] - H[f'{side}HandIndex1'])
            near = np.abs((P - a[0]) @ across - u1 * (d1 @ across)) < 0.0055
            column = near & (u1 > -0.04) & (u1 < 0.04) & (
                np.linalg.norm(P - a[0], axis=1) < 0.05
            ) & ((l == k) | (D > 0.06))
        own = tip | column
        i = ids[own]
        share[i] = 0
        share[i, b[0]] = w1[own]
        share[i, b[1]] = w2[own]
        share[i, b[2]] = w3[own]
        share[i, h] = np.clip(1 - (w1 + w2 + w3)[own], 0, 1)
        fixed[i] = True
        far_from_all &= (u1 < -0.012) | (f == 'Thumb')
    thumb = H[f'{side}HandThumb1']
    td = unit(H[f'{side}HandThumb2'] - thumb)
    u = (P - thumb) @ td
    wd = np.linalg.norm(P - thumb - u[:, None] * td, axis=1)
    palm = far_from_all & ((wd > 0.036) | (u < -0.012)) & ~fixed[ids]
    share[ids[palm]] = 0
    share[ids[palm], h] = 1
    fixed[ids[palm]] = True
    share = fill(share, fixed)
    here = np.zeros(n, bool)
    here[ids] = True
    share = np.clip(share, 0, None)
    share /= np.maximum(share.sum(1, keepdims=True), 1e-09)
    share = soften(share, 6, here)
    W += W[:, [h]] * (share - (np.arange(B) == h)[None]) * here[:, None]
    print(side, 'fingers fixed', fixed[ids].mean().round(2), f'{time.time() - t0:.0f}s')
W = np.clip(W, 0, None)
order = np.argsort(-W, 1)
cutoff = np.take_along_axis(W, order[:, 3:4], 1)
W[W < cutoff] = 0
W[W < 0.004] = 0
W /= W.sum(1, keepdims=True)


# Into the rest pose: every corner goes back with its bones, turns mixed as quaternions.


def quat(M):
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


# x -> M(x-at)+to


def dual(M, at, to):
    r = quat(M)
    if r[0] < 0:
        r = -r
    p = np.concatenate([[0], to - M @ at])
    return (r, 0.5 * mul(p, r))


def move(P, N, W, duals):
    r = W @ np.array([d[0] for d in duals])
    e = W @ np.array([d[1] for d in duals])
    l = np.linalg.norm(r, axis=1, keepdims=True)
    r /= l
    e /= l
    w, x = (r[:, :1], r[:, 1:])
    rot = lambda a: a + 2 * np.cross(x, np.cross(x, a) + w * a)
    return (rot(P) + 2 * (w * e[:, 1:] - e[:, :1] * x + np.cross(x, e[:, 1:])), rot(N))


back = [dual(Q[b].T, q[b], rest[b]) for b in range(B)]
forth = [dual(Q[b], rest[b], q[b]) for b in range(B)]
r, rn = move(v, vn, W, back)
again, _ = move(r, rn, W, forth)
e = np.linalg.norm(again - v, axis=1) * 1000
print(
    'there and back again: mm off, median', np.median(e).round(3), '99%', np.percentile(e, 99).round(2), 'most',
    e.max().round(2)
)
print(
    'soles at', np.round(r[:, 2].min() * 1000, 2), 'mm; tall', r[:, 2].max().round(4), '; left heel back',
    (r[(r[:, 0] > 0) & (r[:, 2] < 0.05), 1].max() - rest[ix['LeftFoot']][1]).round(3), 'toe',
    (r[(r[:, 0] > 0) & (r[:, 2] < 0.05), 1].min() - rest[ix['LeftFoot']][1]).round(3)
)
np.savez(WORK + '/rig.npz', v=r, n=rn, t=t, W=W, lab=lab, col=colour, q=q, Q=Q, rest=rest, posed=v)
s = show.Studio()
s.mesh(r, t, show.linear(colour))
s.shoot('rest3', ['front', 'left', 'back', 'handLf', 'handLo', 'handLb', 'armpit', 'feet'])
# which bone holds what
rng = np.random.default_rng(5)
pal = rng.random((B, 3)) * 0.8 + 0.1
s = show.Studio(flat=True)
s.mesh(r, t, W @ pal)
s.shoot('hold3', ['front', 'back', 'handLf', 'handLo', 'handLb', 'armpit'])
print('done', f'{time.time() - t0:.0f}s')
