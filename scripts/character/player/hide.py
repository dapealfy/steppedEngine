"""Leaves out the skin that the clothes cover for good, so that nothing can come through. Close to a hem
the skin lies well below the cloth and moves with it, and the ankles are as narrow as the shoes
where they go into them.

Reads rig_wide.npz, layout.npz, old.npz, clothes/*/fit.npz and clothes/shoe/full.npz and mesh.npz, writes
hide.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from places import SHIRT, WORK
from shoewarp import warp

t0 = time.time()
KEPT = dict(shirt=0.05, shorts=0.055)
# How far to the sides the shirt reaches, and up to where the skin of his body is left out below it. The blue one
# has sleeves, and one can look a little way into them.
WIDE, HIGH = 0.26, 1.24
LOOSE = SHIRT == 'blue'
if LOOSE:
    KEPT['shirt'], WIDE = 0.06, 0.42
BELOW = (0.003, 0.008)
R = np.load(WORK + '/rig_wide.npz')
part = np.load(WORK + '/layout.npz')['part']
K = np.load(WORK + '/old.npz')
names = [str(x) for x in K['names']]
ix = {n: i for i, n in enumerate(names)}
v, t, lab, W = (R['v'].astype('f8').copy(), R['t'], R['lab'], R['W'].astype('f8').copy())
n = len(v)
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))
E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
dg = np.maximum(np.bincount(E.ravel(), minlength=n), 1)[:, None]


def normals(p, t):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    return unit(np.stack([sum((np.bincount(t[:, a], f[:, c], len(p)) for a in range(3))) for c in range(3)], 1))


def even(x, k, by=0.5):
    for _ in range(k):
        x = (1 - by) * x + by * np.stack(
            [
                np.bincount(E[:, 0], x[E[:, 1], c], n) + np.bincount(E[:, 1], x[E[:, 0], c], n)
                for c in range(x.shape[1])
            ],
            1
        ) / dg
    return x


def rim_of(v, t, li):
    e = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
    a = li > 0.5
    e = e[a[e[:, 0]] != a[e[:, 1]]]
    return (v[e[:, 0]] + v[e[:, 1]]) / 2


def close(q, pts):
    out = np.empty(len(q))
    for i in range(0, len(q), 1024):
        out[i:i + 1024] = np.sqrt(((q[i:i + 1024, None] - pts[None]) ** 2).sum(2).min(1))
    return out


def softly(d):
    """What goes deeper takes its neighbours along."""
    s = even(d, 3)
    return np.where((np.linalg.norm(s, axis=1) > np.linalg.norm(d, axis=1))[:, None], s, d)


skin = np.zeros(n, bool)
skin[t[part > 0].ravel()] = True
skin &= v[:, 2] < 1.56
gone = np.zeros(n, bool)
if SHIRT == 'none':
    np.savez(WORK + '/hide.npz', v=v, n=normals(v, t), W=W, shown=np.ones(len(t), bool), gone=gone)
    sys.exit()
arm = W[:, [i for i, x in enumerate(names) if 'Arm' in x or 'Hand' in x]].sum(1)
for name in ('shorts', 'shirt'):
    F = np.load(f'{WORK}/clothes/{name}/fit.npz')
    q, T, li = (F['v'].astype('f8'), F['t'], F['lining'])
    O = T[(li[T] < 0.5).any(1)]
    tree = BVHTree.FromPolygons(q.tolist(), O.tolist())
    hem = rim_of(q, T, li)
    rim = hem[hem[:, 2] < 0.8] if name == 'shorts' else hem[hem[:, 2] > 1.0]
    ids = np.nonzero(
        skin & (v[:, 2] > q[:, 2].min() - 0.01) & (v[:, 2] < q[:, 2].max() + 0.02)
        & (np.abs(v[:, 0]) < WIDE if name == 'shirt' else arm < 0.02)
        & ((v[:, 2] > 1.06) | (arm < 0.1))
        # Below his armpits a shirt without sleeves covers nothing of his arms. Their skin lies so close to it that
        # it would stay behind with the cloth, and stick out as a flap, when the arm swings.
        & (LOOSE | (name == 'shorts') | (arm < 0.5) | (v[:, 2] > rim[:, 2].min() + 0.035))
    )[0]
    most = 0
    for turn in range(3):
        vn = unit(even(normals(v, t), 4))
        need = np.zeros(n)
        IN = 0.03
        for i in ids:
            w = vn[i]
            o = v[i] - w * IN
            far = 0.0
            for _ in range(4):
                h = tree.ray_cast(Vector(o), Vector(w), 0.075 - far)
                if h[0] is None:
                    break
                far += h[3]
                if h[1].dot(Vector(w)) > 0.15:
                    need[i] = max(0.0, 1e-09 + (IN - far) + 9.0)
                    break
                o = np.array(h[0]) + w * 1e-05
        m = need > 0
        s = 9.0 - need[m]
        g = np.nonzero(m)[0]
        edge = close(v[g] + vn[g] * s[:, None], hem)
        deep = BELOW[0] + (BELOW[1] - BELOW[0]) * np.clip(edge / 0.03, 0, 1)
        d = np.zeros((n, 3))
        d[g] = -vn[g] * np.clip(deep - s, 0, 0.025)[:, None]
        most = max(most, np.linalg.norm(d, axis=1).max())
        v += softly(d)
    side_mid = np.stack(
        [
            np.zeros(len(ids)) if name == 'shirt' else np.sign(v[ids, 0]) * 0.11 * np.clip(
                (0.86 - v[ids, 2]) / 0.06, 0, 1
            ),
            np.full(len(ids), -0.02), v[ids, 2]
        ],
        1
    )
    side = unit((v[ids] - side_mid) * [1, 1, 0] + 1e-09)
    hits = np.zeros(len(ids), int)
    for way in (vn[ids], unit(vn[ids] + side), unit(side * [1, 1, 0] + [0, 0, -0.25])):
        for i, (p, w) in enumerate(zip(v[ids], way)):
            h = tree.ray_cast(Vector(p - w * 0.002), Vector(w), 0.09)
            if h[0] is not None and h[1].dot(Vector(w)) > 0:
                hits[i] += 1
    cover = hits >= 2
    extra = 0
    if name == 'shirt':
        # whatever else lies well below the cloth
        for i in np.nonzero(~cover)[0]:
            a, b, _, far = tree.find_nearest(Vector(v[ids[i]]), 0.045)
            if a is None:
                continue
            high = (Vector(v[ids[i]]) - a).dot(b)
            if high < -0.001 and -high > 0.5 * far and (close(np.array(a)[None], rim)[0] > 0.012):
                cover[i] = True
                extra += 1
        print('also covered', extra)
    g = ids[cover & (close(v[ids], rim) > KEPT[name])]
    gone[g] = True
    body = skin & (arm < 0.03) & (np.abs(v[:, 0]) < 0.24)
    gone[
        body & ((v[:, 2] > 0.7) & (v[:, 2] < 0.965) if name == 'shorts' else (v[:, 2] > 0.94) & (v[:, 2] < HIGH))
    ] = True
    if name == 'shirt' and LOOSE:
        # nobody can look up to his armpits through the sleeves, and their skin does not move as the cloth does
        gone[skin & (arm < 0.60) & (np.abs(v[:, 0]) > 0.10) & (np.abs(v[:, 0]) < 0.23) & (v[:, 2] > 1.0) & (v[:, 2] < 1.36)] = True
    if name == 'shirt':
        # where the shirt lies close to the skin nobody can look below it: there the skin ends soon behind the edge
        tight = 0
        for i in np.nonzero(cover & ~gone[ids])[0]:
            a, b, _, far = tree.find_nearest(Vector(v[ids[i]]), 0.045)
            if a is not None and far < 0.0115 and (close(v[ids[i]][None], rim)[0] > 0.017):
                gone[ids[i]] = True
                tight += 1
        print('left out where the shirt lies close', tight)
    # where the cloth is folded inwards the skin may still look out: there it is left out too, or goes deeper
    for i in np.nonzero(cover & ~gone[ids])[0]:
        a, b, _, far = tree.find_nearest(Vector(v[ids[i]]), 0.04)
        if a is None:
            continue
        high = (Vector(v[ids[i]]) - a).dot(b)
        if high > -0.0015 and high > 0.5 * far:
            if close(np.array(a)[None], rim)[0] > 0.022:
                gone[ids[i]] = True
    # what is covered goes along with the cloth, also at the edge of what is left out
    i = ids[cover]
    share = (
        ramp(close(v[i], rim), 0.001, 0.009) if name == 'shirt' else ramp(close(v[i], rim), 0.0, 0.018)
    )[:, None]
    if name == 'shirt' and LOOSE:
        # but his arms move freely in the sleeves, and his neck in the collar
        share *= 1 - ramp(np.array([tree.find_nearest(Vector(p))[3] for p in v[i]]), 0.007, 0.014)[:, None]
        share *= 1 - ramp(W[i][:, [ix['Neck'], ix['Head']]].sum(1), 0.04, 0.22)[:, None]
    cw = F['W'].astype('f8')
    for a in range(0, len(i), 512):
        k = i[a:a + 512]
        d2 = ((v[k, None] - q[None]) ** 2).sum(2)
        g_ = np.exp(-(d2 - d2.min(1, keepdims=True)) / (2 * 0.007 ** 2))
        x = W[k] * (1 - share[a:a + 512]) + g_ @ cw / g_.sum(1, keepdims=True) * share[a:a + 512]
        x = np.maximum(x + np.sort(-x, 1)[:, 4:5], 0)
        W[k] = x / x.sum(1, keepdims=True)
    print(
        name, 'covers', cover.sum(), 'corners,', len(g), 'of them for good; went deeper, most mm',
        (most * 1000).round(1), f'{time.time() - t0:.0f}s', flush=True
    )


# The armpits: from the skin that stays with the shirt to the skin that goes with the arm it changes
# over some centimetres.
# only the piece around it
if not LOOSE:
    hem = rim_of(F['v'].astype('f8'), F['t'], F['lining'])
    low = hem[(np.abs(hem[:, 0]) > 0.1) & (hem[:, 2] > 1.0) & (hem[:, 2] < 1.335)]
    d = np.full(n, 9.0)
    i = np.nonzero(skin & (v[:, 2] > 1.05) & (v[:, 2] < 1.45))[0]
    d[i] = close(v[i], low)
    fixed = np.zeros(n, bool)
    fixed[ids[cover]] = close(v[ids[cover]], hem[hem[:, 2] > 1.0]) > 0.006
    m = ((1 - ramp(d, 0.045, 0.09)) * ~fixed)[:, None]
    was = W.copy()
    # only the piece around it
    e_ = E[(m[E[:, 0], 0] > 0) | (m[E[:, 1], 0] > 0)]
    u = np.unique(e_)
    k = np.zeros(n, 'i8')
    k[u] = np.arange(len(u))
    e_ = k[e_]
    cols = np.nonzero(W[u].max(0) > 0)[0]
    w = W[np.ix_(u, cols)]
    g_ = np.maximum(np.bincount(e_.ravel(), minlength=len(u)), 1)[:, None]
    mu = m[u]
    for _ in range(90):
        w = w + mu * 0.5 * (
            np.stack(
                [
                    np.bincount(e_[:, 0], w[e_[:, 1], c], len(u)) + np.bincount(e_[:, 1], w[e_[:, 0], c], len(u))
                    for c in range(w.shape[1])
                ],
                1
            ) / g_
            - w
        )
    W[np.ix_(u, cols)] = w
    print(
        'armpits: corners evened out', int((m > 0.01).sum()), 'share changed by at most',
        np.abs(W - was).sum(1).max().round(2) / 2
    )


# The ankles.
Z = np.load(WORK + '/clothes/shoe/fit.npz')
full = np.load(WORK + '/clothes/shoe/full.npz')
fv = warp(np.concatenate([full['V'], np.ones((len(full['V']), 1))], 1) @ Z['place'])
whole = np.load(WORK + '/clothes/shoe/mesh.npz')
wt = whole['T']
big = np.bincount(whole['piece']).argmax()
wt = wt[whole['piece'][wt[:, 0]] == big]
for side, sg in (('Left', 1), ('Right', -1)):
    tree = BVHTree.FromPolygons((fv * [sg, 1, 1]).tolist(), wt.tolist())
    leg = np.nonzero(
        skin & (v[:, 0] * sg > 0.04) & (v[:, 2] < 0.26)
        & (W[:, [ix[side + 'Foot'], ix[side + 'Leg'], ix[side + 'ToeBase']]].sum(1) > 0.5)
    )[0]
    m = np.array([0.146 * sg, -0.004, 0])
    N = 72
    zs = np.arange(0.045, 0.135, 0.002)
    room = np.full((N, len(zs)), np.nan)
    for a in range(N):
        g = a * 2 * np.pi / N - np.pi
        w = Vector((np.sin(g), -np.cos(g), 0))
        for l, z in enumerate(zs):
            h = tree.ray_cast(Vector((m[0], m[1], z)), w, 0.12)
            if h[0] is not None:
                room[a, l] = h[3]
    top = np.array([np.nonzero(~np.isnan(r))[0].max() if (~np.isnan(r)).any() else -1 for r in room])
    assert (top >= 0).all()
    Zt = zs[top]
    Rt = np.array([np.nanmin(room[a, max(0, top[a] - 5):top[a] + 1]) for a in range(N)])
    near = np.minimum(
        np.abs(np.arange(N)[:, None] - np.arange(N)[None]), N - np.abs(np.arange(N)[:, None] - np.arange(N)[None])
    )
    w = np.exp(-0.5 * (near / 1.6) ** 2)
    w /= w.sum(1, keepdims=True)
    Zt, Rt = (w @ Zt, w @ Rt)
    print(
        side, 'collar round', m.round(3), 'height front/left/back/right', Zt[[36, 54, 0, 18]].round(3), 'radius',
        Rt[[36, 54, 0, 18]].round(3)
    )
    a = np.arctan2(v[leg, 0] - m[0], -(v[leg, 1] - m[1]))
    u = (a + np.pi) / (2 * np.pi) * N
    i0 = np.floor(u).astype(int) % N
    i1 = (i0 + 1) % N
    f = u - np.floor(u)
    R_, Z_ = (Rt[i0] * (1 - f) + Rt[i1] * f, Zt[i0] * (1 - f) + Zt[i1] * f)
    up = v[leg, 2] - Z_
    now = np.hypot(v[leg, 0] - m[0], v[leg, 1] - m[1])
    lim = R_ - 0.0035 + np.where(up > 0, 0.55 * up + 4.5 * up ** 2, 0.15 * up)
    k = np.minimum(1, lim / np.maximum(now, 1e-06))
    seen = up > -0.005
    print(
        '   narrower at', int(((k < 0.999) & seen).sum()), 'corners that show, most mm',
        (((1 - k) * now)[seen].max() * 1000).round(1), 'median skin to collar, mm',
        ((R_ - now)[np.abs(up) < 0.004] * 1000).round(1)[::7][:12]
    )
    d = np.zeros((n, 3))
    d[leg, 0] = (k - 1) * (v[leg, 0] - m[0])
    d[leg, 1] = (k - 1) * (v[leg, 1] - m[1])
    v += softly(d)
    m = np.zeros((n, 1))
    m[leg, 0] = (k < 0.9995) & (up > -0.03) & (up < 0.07)
    m = np.clip(even(m, 5) * 1.6, 0, 1)
    v = v * (1 - m) + even(v, 14) * m
    fix = 1 - ramp(up, 0.004, 0.05)
    W[leg] = W[leg] * (1 - fix[:, None])
    W[leg, ix[side + 'Foot']] += fix
    gone[leg[up < -0.024]] = True
    gone[
        np.nonzero(
            skin & (v[:, 0] * sg > 0.04) & (v[:, 2] < 0.03) & (np.abs(v[:, 0]) < 0.3)
            & (W[:, [ix[side + 'Foot'], ix[side + 'ToeBase']]].sum(1) > 0.5)
        )[0]
    ] = True
shown = ~gone[t].all(1)
print(
    'triangles of the skin', int((part > 0).sum()), 'shown', int((shown & (part > 0)).sum()),
    f'{time.time() - t0:.0f}s'
)
np.savez(WORK + '/hide.npz', v=v, n=normals(v, t), W=W, shown=shown, gone=gone)
