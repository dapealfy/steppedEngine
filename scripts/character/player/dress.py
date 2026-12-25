"""The clothes of the old character on the new body, as a pattern for those from Tripo: they move as his
body does from the old shape to the new one, stay off the skin, and follow the bones like the skin
below them.

Reads old.npz, laid_fine.npz, rig_wide.npz and reference/kupang-original.glb, writes dress.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils.bvhtree import BVHTree

import glbread
from places import ROOT, WORK

t0 = time.time()
R = np.load(WORK + '/rig_wide.npz')
K = np.load(WORK + '/old.npz')
F = np.load(WORK + '/laid_fine.npz')
names = [str(x) for x in K['names']]
B = len(names)
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
ramp = lambda x, a, b: (lambda s: s * s * (3 - 2 * s))(np.clip((x - a) / (b - a), 0, 1))
v, posed, t, W, lab = (R['v'].astype('f8'), R['posed'].astype('f8'), R['t'], R['W'].astype('f8'), R['lab'])
ov, ot, P = (K['body_v'].astype('f8'), K['body_t'], F['P'].astype('f8'))


def normals(p, t):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    return unit(np.stack([sum((np.bincount(t[:, a], f[:, c], len(p)) for a in range(3))) for c in range(3)], 1))


arms = [i for i, x in enumerate(names) if any((w in x for w in ('Arm', 'Hand')))]
vn, on, pn = (normals(v, t), normals(ov, ot), normals(posed, t))
arm = W[:, arms].sum(1)
oarm = K['body_w'][:, arms].sum(1) / np.maximum(K['body_w'].sum(1), 1e-09)


def tree_of(p, t):
    return BVHTree.FromPolygons(p.tolist(), t.tolist())


def nearest(tree, q, far=0.2):
    at, no, fa, di = (np.zeros((len(q), 3)), np.zeros((len(q), 3)), -np.ones(len(q), 'i8'), np.full(len(q), 9.0))
    for i, x in enumerate(q):
        a, b, c, d = tree.find_nearest(x, far)
        if a is not None:
            at[i] = a
            no[i] = b
            fa[i] = c
            di[i] = d
    return (at, no, fa, di)


def shares(p, t, f, q):
    a, b, c = (p[t[f, 0]], p[t[f, 1]], p[t[f, 2]])
    x, y, z = (b - a, c - a, q - a)
    d00, d01, d11, d20, d21 = [(i * j).sum(1) for i, j in ((x, x), (x, y), (y, y), (z, x), (z, y))]
    k = np.maximum(d00 * d11 - d01 * d01, 1e-18)
    u = (d11 * d20 - d01 * d21) / k
    w = (d00 * d21 - d01 * d20) / k
    return np.clip(np.stack([1 - u - w, u, w], 1), 0, 1)


# How every place of the old body moves to the new one, both at rest.
ids = np.nonzero((ov[:, 2] < 1.6) & (ov[:, 2] > 0.1) & F['ok'].astype(bool) & (oarm < 0.6))[0]
at, no, fa, di = nearest(tree_of(posed, t), P[ids], 0.012)
good = (fa >= 0) & (di < 0.008)
ids, at, fa = (ids[good], at[good], fa[good])
b = shares(posed, t, fa, at)
b /= b.sum(1, keepdims=True)
Q = (v[t[fa]] * b[..., None]).sum(1)
D = Q - ov[ids]
qn = unit((vn[t[fa]] * b[..., None]).sum(1))
good = (qn * on[ids]).sum(1) > 0.35
ids, D = (ids[good], D[good])
print(
    'places known', len(ids), 'of the torso and legs; they move mm: median',
    (np.linalg.norm(D, axis=1) * 1000).mean().round(1), f'{time.time() - t0:.0f}s'
)


def spread(q, qn, p, pn, val, sigma, allow, far=0.09, face=0.25):
    """What the places close by say, those most that face the same way."""
    out = np.zeros((len(q), val.shape[1]))
    pa, na, va = (p[allow], pn[allow], val[allow])
    for s in range(0, len(q), 256):
        x, n = (q[s:s + 256], qn[s:s + 256])
        d2 = ((x[:, None] - pa[None]) ** 2).sum(2).astype('f4')
        c = n @ na.T
        d2 = np.where(c > face, d2, 9.0)
        lo = d2.min(1, keepdims=True)
        w = np.exp(
            -(d2 - lo) / (2 * sigma ** 2)
        ) * np.clip((c - face) / 0.4, 0, 1) * (d2 < (np.sqrt(lo) + far) ** 2)
        out[s:s + 256] = w @ va / np.maximum(w.sum(1, keepdims=True), 1e-09)
    return out


pieces, _ = glbread.read(ROOT + '/assets/people/reference/kupang-original.glb')
cloth = [p for p in pieces if p['kind'] in ('jersey', 'twill')]
shoes = [p for p in pieces if p['kind'] in ('leather', 'rubber', 'mesh', 'laces', 'seam')]
skin = arm < 0.5
keep = skin[t].all(1)
body = tree_of(v, t[keep])
tk = t[keep]
done = {}
for c in sorted(cloth, key=lambda c: c['kind'] != 'twill'):
    kind = c['kind']
    key = np.round(c['p'] * 200000.0).astype('i8')
    _, first, one = np.unique(key, axis=0, return_index=True, return_inverse=True)
    one = one.ravel()
    p0 = c['p'][first]
    tt = one[c['t']]
    tt = tt[(tt[:, 0] != tt[:, 1]) & (tt[:, 1] != tt[:, 2]) & (tt[:, 2] != tt[:, 0])]
    m = len(p0)
    n0 = unit(np.stack([np.bincount(one, c['n'][:, k], m) for k in range(3)], 1))
    E = np.unique(np.sort(np.concatenate([tt[:, [0, 1]], tt[:, [1, 2]], tt[:, [2, 0]]]), 1), axis=0)
    dg = np.maximum(np.bincount(E.ravel(), minlength=m), 1)[:, None]
    even = lambda u, k, by=0.5: [
        (
            u := (
                (1 - by) * u
                + by * np.stack(
                    [
                        np.bincount(E[:, 0], u[E[:, 1], j], m) + np.bincount(E[:, 1], u[E[:, 0], j], m)
                        for j in range(u.shape[1])
                    ],
                    1
                ) / dg
            )
        )
        for _ in range(k)
    ][-1]
    allow = (
        ov[ids][:, 2] > 0.85
    ) & (oarm[ids] < 0.35) if kind == 'jersey' else (ov[ids][:, 2] < 1.15) & (oarm[ids] < 0.05)
    u = spread(p0, n0, ov[ids], on[ids], D, 0.022, allow)
    u = even(u, 6)
    base = p0 + u
    gap = np.where(base[:, 2] < 1.05, 0.01, 0.0045) if kind == 'jersey' else np.full(m, 0.0055)
    more = np.zeros((m, 3))
    for r in range(7):
        q = base + more
        a, nn, fa, di = nearest(body, q)
        w = shares(v, tk, fa, a)
        sn = unit((vn[tk[fa]] * w[..., None]).sum(1))
        high = ((q - a) * sn).sum(1)
        push = np.maximum(gap - high, 0)
        most = push.max()
        if r == 0:
            print(
                kind, m, 'corners; moved mm: mean', (np.linalg.norm(u, axis=1).mean() * 1000).round(1), 'most',
                (np.linalg.norm(u, axis=1).max() * 1000).round(1), '| in the skin before pushing',
                int((high < 0).sum()), 'deepest mm', (high.min() * 1000).round(1)
            )
        more += sn * push[:, None]
        if r < 5:
            more = even(more, 3)
        # the shirt hangs over the shorts
        if kind == 'jersey' and 'twill' in done:
            q = base + more
            low = np.nonzero(q[:, 2] < 1.07)[0]
            a, nn, fa, di = nearest(done['twill'], q[low], 0.05)
            on_ = fa >= 0
            s = ((q[low] - a) * nn).sum(1)
            s = np.where((np.abs(s) > 0.6 * di) & on_, s, 9.0)
            more[low] += nn * np.maximum(0.0035 - s, 0)[:, None]
    q = base + more
    print(
        '   last push at most mm', (most * 1000).round(1), '| stands off mm: median',
        (np.median(high) * 1000).round(1), 'most', (high.max() * 1000).round(1), f'{time.time() - t0:.0f}s'
    )
    if kind == 'twill':
        done['twill'] = tree_of(q, tt)
    # the bones: like the skin below, a little more evenly
    qn = normals(q, tt)
    near = (v[:, 2] > 0.8) & (
        v[:, 2] < 1.56
    ) & (arm < 0.75) if kind == 'jersey' else (v[:, 2] < 1.15) & (v[:, 2] > 0.45) & (arm < 0.05)
    w = spread(q, qn, v, vn, W, 0.012, near, 0.05)
    w = even(w, 10 if kind == 'jersey' else 4)
    fifth = -np.sort(-w, 1)[:, 4:5]
    w = np.maximum(w - fifth, 0)
    w /= w.sum(1, keepdims=True)
    # the ways the corners face, sharp where they were sharp before
    f = np.cross(q[tt[:, 1]] - q[tt[:, 0]], q[tt[:, 2]] - q[tt[:, 0]])
    same = np.concatenate([one[:, None], np.round(c['n'] * 50).astype('i8')], 1)
    _, g = np.unique(same, axis=0, return_inverse=True)
    g = g.ravel()
    T = c['t']
    f = np.cross(q[one][T[:, 1]] - q[one][T[:, 0]], q[one][T[:, 2]] - q[one][T[:, 0]])
    N = np.stack([sum((np.bincount(g[T[:, a_]], f[:, k], g.max() + 1) for a_ in range(3))) for k in range(3)], 1)
    c.update(new=q[one], N=unit(N)[g], W=w[one])
out = {}
for k, c in enumerate(cloth + shoes):
    if 'new' not in c:
        w = np.zeros((len(c['p']), B))
        np.add.at(w, (np.arange(len(w))[:, None], c['j']), c['w'])
        c.update(new=c['p'], N=c['n'], W=w)
    out.update(
        {
            f'{k}_kind': c['kind'], f'{k}_v': c['new'], f'{k}_n': c['N'], f'{k}_t': c['t'], f'{k}_uv': c['uv'],
            f'{k}_W': c['W'].astype('f4'),
            f'{k}_look': np.array(
                c['look']['pbrMetallicRoughness']['baseColorFactor'][:3]
                + [c['look']['pbrMetallicRoughness']['roughnessFactor']]
            )
        }
    )
np.savez(WORK + '/dress.npz', count=len(cloth + shoes), **out)
print('done', f'{time.time() - t0:.0f}s')
