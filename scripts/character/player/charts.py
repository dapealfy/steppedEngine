"""Cuts the skin and the boxer briefs into a few pieces that can lie flat. Hair gets no picture.

Reads rig.npz, hands.npz and old.npz, writes charts.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import show
from places import WORK

t0 = time.time()
R = np.load(WORK + '/rig.npz')
H = np.load(WORK + '/hands.npz')
K = np.load(WORK + '/old.npz')
names = [str(x) for x in K['names']]
ix = {n: i for i, n in enumerate(names)}
v, t, W, lab = (R['posed'].astype('f8'), R['t'], R['W'], R['lab'])
q = R['q']
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
n = len(v)
E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
fn = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
area = np.linalg.norm(fn, axis=1) / 2
C = v[t].mean(1)
vn = np.stack([sum((np.bincount(t[:, k], fn[:, c], n) for k in range(3))) for c in range(3)], 1)


def spread_out(X, rounds, w=None):
    deg = np.maximum(np.bincount(E.ravel(), minlength=n), 1)
    for _ in range(rounds):
        s = np.stack(
            [
                np.bincount(E[:, 0], X[E[:, 1], c], n) + np.bincount(E[:, 1], X[E[:, 0], c], n)
                for c in range(X.shape[1])
            ],
            1
        )
        X = 0.4 * X + 0.6 * s / deg[:, None]
    return X


calm = unit(spread_out(unit(vn), 40))
fine = unit(spread_out(unit(vn), 12))
# neighbours over edges
FE = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1)
key = FE[:, 0].astype('i8') * n + FE[:, 1]
o = np.argsort(key, kind='stable')
f = np.tile(np.arange(len(t)), 3)[o]
k = key[o]
pair = np.nonzero(k[1:] == k[:-1])[0]
A = np.stack([f[pair], f[pair + 1]], 1)
alen = np.linalg.norm(v[FE[o[pair], 0]] - v[FE[o[pair], 1]], axis=1)
bone = lambda *w: W[:, [i for i, x in enumerate(names) if any((x.startswith(p) for p in w))]].sum(1)
tw = lambda a: a[t].mean(1)
hair = (lab[t] == 2).sum(1) >= 2
cloth = ((lab[t] == 1).sum(1) >= 2) & ~hair
part = np.zeros(len(t), 'i4')
NAMES = [
    'hair', 'boxers front', 'boxers back', 'face', 'ear L', 'ear L behind', 'ear R', 'ear R behind', 'torso front',
    'torso back'
]


def tag(name):
    if name not in NAMES:
        NAMES.append(name)
    return NAMES.index(name)


cn, ff = (unit(tw(calm)), unit(tw(fine)))
skin = ~hair & ~cloth
part[cloth] = np.where(cn[cloth][:, 1] < 0, tag('boxers front'), tag('boxers back'))
part[skin] = np.where(cn[skin][:, 1] < 0, tag('torso front'), tag('torso back'))
for side, s in (('Left', 1), ('Right', -1)):
    L = side[0]
    arm = skin & (tw(bone(side + 'Arm', side + 'ForeArm', side + 'Hand')) > 0.5)
    part[arm] = np.where(cn[arm][:, 1] < 0, tag('arm front ' + L), tag('arm back ' + L))
    hand = skin & (tw(bone(side + 'Hand')) > 0.5)
    h = side + 'Hand'
    out = unit(np.cross(H[h + 'Middle1'] - q[ix[h]], H[h + 'Index1'] - H[h + 'Pinky1']))
    out *= np.sign(out[0] * s)
    part[hand] = np.where(ff[hand] @ out > 0, tag('hand back ' + L), tag('palm ' + L))
    leg = skin & (tw(bone(side + 'UpLeg', side + 'Leg', side + 'Foot', side + 'Toe')) > 0.5)
    part[leg] = np.where(cn[leg][:, 1] < 0, tag('leg front ' + L), tag('leg back ' + L))
    foot = skin & (tw(bone(side + 'Foot', side + 'Toe')) > 0.5)
    part[foot] = np.where(ff[foot][:, 2] < -0.35, tag('sole ' + L), tag('foot ' + L))
    head = skin & (tw(bone('Head')) > 0.5)
face = skin & (C[:, 2] > 1.515) & (C[:, 1] < 0.03) & (tw(bone('Head')) > 0.35)
part[face] = tag('face')
# ears: what stands out from the side of the head
for s, L in ((1, 'L'), (-1, 'R')):
    e = skin & (
        C[:, 0] * s > 0.066 + np.maximum(0, 1.6 - C[:, 2]) * 0.0
    ) & (C[:, 2] > 1.575) & (C[:, 2] < 1.68) & (C[:, 1] > -0.004) & (C[:, 1] < 0.075)
    part[e] = np.where(
        ff[e] @ unit(np.array([s * 1.0, -0.55, 0])) > -0.05, tag('ear ' + L), tag('ear ' + L + ' behind')
    )


def pieces(part):
    p = np.arange(len(t))
    a = A[part[A[:, 0]] == part[A[:, 1]]]
    while True:
        m = np.minimum(p[a[:, 0]], p[a[:, 1]])
        new = p.copy()
        np.minimum.at(new, a[:, 0], m)
        np.minimum.at(new, a[:, 1], m)
        new = new[new]
        new = new[new]
        if (new == p).all():
            return p
        p = new


def smooth(part, rounds):
    for _ in range(rounds):
        B = part.max() + 1
        s = np.zeros((len(t), B), 'f4')
        np.add.at(s, (A[:, 0], part[A[:, 1]]), alen)
        np.add.at(s, (A[:, 1], part[A[:, 0]]), alen)
        own = s[np.arange(len(t)), part]
        best = s.argmax(1)
        keep = (part == 0) | (best == 0)
        part = np.where(~keep & (s.max(1) > own * 1.02), best, part)
    return part


part = smooth(part, 12)
# crumbs join what they touch most
for _ in range(8):
    p = pieces(part)
    ids, inv = np.unique(p, return_inverse=True)
    size = np.bincount(inv, area)
    kind = part[ids]
    big = np.array([size[kind == k].max() for k in kind])
    crumb = (size < np.maximum(big * 0.35, 0)) & (kind > 0)
    if not crumb.any():
        break
    b = inv[A]
    x = b[:, 0] != b[:, 1]
    order = np.argsort(size)
    for c in order:
        if not crumb[c]:
            continue
        m = x & ((b[:, 0] == c) | (b[:, 1] == c))
        other = np.where(b[m][:, 0] == c, b[m][:, 1], b[m][:, 0])
        w = np.bincount(other, alen[m], len(ids))
        w[kind == 0] = 0
        if w.max() > 0:
            part[inv == c] = kind[w.argmax()]
part = smooth(part, 4)
p = pieces(part)
ids, inv = np.unique(p, return_inverse=True)
print('pieces', len(ids), f'{time.time() - t0:.0f}s')
for i, c in enumerate(ids):
    m = inv == i
    if part[c] == 0:
        continue
    tt = t[m]
    e = np.sort(np.concatenate([tt[:, [0, 1]], tt[:, [1, 2]], tt[:, [2, 0]]]), 1)
    u, cnt = np.unique(e[:, 0].astype('i8') * n + e[:, 1], return_counts=True)
    chi = len(np.unique(tt)) - len(u) + len(tt)
    print(
        f'  {NAMES[part[c]]:16s} {m.sum():6d} triangles {area[m].sum() * 10000.0:7.1f} cm2  euler {chi}  rim '
        f'edges {(cnt == 1).sum()}'
    )
print('hair', (part == 0).sum(), 'triangles', (area[part == 0].sum() * 10000.0).round(0), 'cm2')
np.savez(WORK + '/charts.npz', part=part, names=np.array(NAMES), pair=A)
rng = np.random.default_rng(3)
pal = rng.random((len(NAMES), 3)) * 0.75 + 0.15
pal[0] = 0.08
s = show.Studio(flat=True)
# one colour for each triangle: corners of their own
s.mesh(v[t].reshape(-1, 3), np.arange(len(t) * 3).reshape(-1, 3), np.repeat(pal[part], 3, axis=0), smooth=False)
s.shoot('charts3', ['front', 'back', 'left', 'face34', 'handLf', 'handLb', 'feet', 'headback'])
print(f'{time.time() - t0:.0f}s')
