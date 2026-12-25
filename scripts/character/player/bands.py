"""Sews a smooth band along every opening of shirt and shorts, because the edges that Tripo made are
ragged, and leaves out what would look out from under it. A strip of each band lies under the cloth, so
that no gap opens between them. What the band covers goes down inside it, and the lining behind both,
wherever they came through.

Reads clothlay.npz, painted_dressed.npz and clothes/*/fit.npz and pixels.npz, writes bands.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from places import WORK

t0 = time.time()
#      how wide, how far it stands off the cloth, pieces round the opening, how evenly it runs (m)
SEWN = dict(
    neck=(0.015, 0.0014, 108, 0.009), armhole=(0.011, 0.0013, 108, 0.009), hem=(0.017, 0.0009, 132, 0.013),
    leg=(0.017, 0.0009, 108, 0.011)
)
# So much deeper than the cloth beside it lies the cloth inside a band (m): more than the version that you
# see most may be off.
DEEPER = 0.0012
N = 4096
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


def normals(p, t):
    f = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    return unit(np.stack([sum((np.bincount(t[:, a], f[:, c], len(p)) for a in range(3))) for c in range(3)], 1))


def loops(e):
    ids, e = np.unique(e, return_inverse=True)
    e = e.reshape(-1, 2)
    p = np.arange(len(ids))
    while True:
        m = np.minimum(p[e[:, 0]], p[e[:, 1]])
        q = p.copy()
        np.minimum.at(q, e[:, 0], m)
        np.minimum.at(q, e[:, 1], m)
        q = q[q]
        if (q == p).all():
            return [ids[p == i] for i in np.unique(p)]
        p = q


def ringed(x, s):
    """Evens numbers out along a closed ring; s in pieces."""
    k = np.arange(-int(4 * s) - 1, int(4 * s) + 2)
    g = np.exp(-0.5 * (k / s) ** 2)
    g /= g.sum()
    return sum((np.roll(x, j, 0) * w for j, w in zip(k, g)))


lay = np.load(WORK + '/clothlay.npz')
PXMM = float(lay['scale']) * 2
painted = np.load(WORK + '/painted_dressed.npz')['rgb'].mean(2).astype('f4')


def plain(name):
    """A place in the garment's picture without seams or folds, for the band."""
    P = np.load(f'{WORK}/clothes/{name}/pixels.npz')
    full = np.zeros((N, N), 'f4')
    full[P['Y'], P['X']] = 1
    c = lambda a: np.pad(a.astype('f8'), ((1, 0), (1, 0))).cumsum(0).cumsum(1)
    w = 80
    box = lambda s: s[w:, w:] - s[:-w, w:] - s[w:, :-w] + s[:-w, :-w]
    n = box(c(full))
    m = box(c(painted * full))
    q = box(c(painted ** 2 * full))
    sd = np.where(n >= w * w - 0.5, q / w / w - (m / w / w) ** 2, 1000000000.0)
    y, x = np.unravel_index(sd.argmin(), sd.shape)
    print(
        name, 'plain place at', x, y, 'differs by', np.sqrt(sd.min()).round(2), 'brightness',
        (m[y, x] / w / w).round(1)
    )
    return (x + 13, y + 10)


def behind(v, outside, below, may, most, what):
    """Pushes what is below back wherever it lies in front of the outside, also between its corners. `may` says
    which corners can move, and `most` how far."""
    fn = unit(np.cross(v[outside[:, 1]] - v[outside[:, 0]], v[outside[:, 2]] - v[outside[:, 0]]))
    # places all over each triangle of the outside, less than 2 mm apart
    places, faces = ([], [])
    long = np.stack([np.linalg.norm(v[outside[:, i]] - v[outside[:, i - 1]], axis=1) for i in range(3)], 1).max(1)
    for f, (corners, n) in enumerate(zip(outside, np.ceil(long / 0.0018).astype(int))):
        i, j = np.meshgrid(np.arange(n + 1), np.arange(n + 1))
        some = i + j <= n
        i, j = (i[some] / n, j[some] / n)
        places.append(np.stack([1 - i - j, i, j], 1) @ v[corners])
        faces.append(np.full(len(i), f))
    places, faces = (np.concatenate(places), np.concatenate(faces))
    tree = BVHTree.FromPolygons(v.tolist(), below.tolist())
    near = np.array([tree.find_nearest(Vector(p), 0.008)[0] is not None for p in places])
    places, faces = (places[near], faces[near])
    counts = []
    far = np.zeros(len(v))
    for _ in range(20):
        back = np.zeros(len(v))
        way = np.zeros_like(v)
        count = 0
        for p, n in zip(places, fn[faces]):
            hit = tree.ray_cast(Vector(p - n * 0.0003), Vector(n), 0.005)
            if hit[0] is None:
                continue
            count += 1
            for corner in below[hit[2]]:
                if may[corner] and hit[3] > back[corner]:
                    back[corner] = hit[3]
                    way[corner] = n
        counts.append(count)
        if not count:
            break
        back += 0.0004 * (back > 0)
        back[far + back > most] = 0
        if not back.any():
            break
        far += back
        v = v - way * back[:, None]
        tree = BVHTree.FromPolygons(v.tolist(), below.tolist())
    print('places where', what + ', round by round', counts)
    return v


out = {}
for name in ('shirt', 'shorts'):
    F = np.load(f'{WORK}/clothes/{name}/fit.npz')
    v, t, vn, W, li = (F['v'].astype('f8'), F['t'], F['n'].astype('f8'), F['W'].astype('f8'), F['lining'])
    a = li > 0.5
    E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
    cross = np.nonzero(a[E[:, 0]] != a[E[:, 1]])[0]
    key = {tuple(x): i for i, x in enumerate(E[cross].tolist())}
    pairs = []
    for tri in t[a[t].any(1) & (~a[t]).any(1)].tolist():
        h = [
            key[q] for q in (tuple(sorted(x)) for x in ((tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])))
            if q in key
        ]
        pairs.append(h[:2])
    mids = (v[E[cross][:, 0]] + v[E[cross][:, 1]]) / 2
    O = t[(~a[t]).all(1)]
    tree = BVHTree.FromPolygons(v.tolist(), O.tolist())
    keep = np.ones(len(t), bool)
    px, py = plain(name)
    B = dict(v=[], n=[], t=[], uv=[], W=[])
    base = 0
    covered = np.zeros(len(v), bool)
    outer = np.nonzero(~a)[0]
    for l in loops(np.array(pairs)):
        if len(l) <= 25:
            continue
        p = mids[l]
        m = (p.min(0) + p.max(0)) / 2
        kind = (
            'neck' if m[2] > 1.38 and abs(m[0]) < 0.05 else 'hem' if m[2] < 1.0 else 'armhole'
        ) if name == 'shirt' else 'leg'
        if name == 'shorts' and m[2] > 0.8:
            continue
        w, thick, M, even = SEWN[kind]
        d = p - m
        g = np.arctan2(d[:, 1], d[:, 2]) if kind == 'armhole' else np.arctan2(d[:, 0], -d[:, 1])
        size = np.linalg.norm(d, axis=1).mean()

        def at(turn):
            x = np.exp(
                -0.5 * (((turn[:, None] - g[None] + np.pi) % (2 * np.pi) - np.pi) / (even / size)) ** 2
            ) + 1e-12
            return x @ p / x.sum(1, keepdims=True)
        turn = np.arange(720) * 2 * np.pi / 720 - np.pi
        C = at(turn)
        s = np.concatenate([[0], np.cumsum(np.linalg.norm(np.roll(C, -1, 0) - C, axis=1))])
        C = at(np.interp(np.arange(M) / M * s[-1], s, np.concatenate([turn, [np.pi]])))
        T = unit(np.roll(C, -1, 0) - np.roll(C, 1, 0))
        near = outer[np.sqrt(((v[outer, None] - C[None]) ** 2).sum(2).min(1)) < 0.035]
        d2 = ((C[:, None] - v[near][None]) ** 2).sum(2)
        g_ = np.exp(-d2 / (2 * 0.01 ** 2)) * (d2 > 0.003 ** 2) + 1e-12
        Nn = g_ @ vn[near] / g_.sum(1, keepdims=True)
        Nn = unit(ringed(Nn, 3))
        Nn = unit(Nn - T * (Nn * T).sum(1, keepdims=True))
        D = np.cross(T, Nn)
        g_ = np.exp(-d2 / (2 * 0.014 ** 2)) + 1e-12
        to = g_ @ v[near] / g_.sum(1, keepdims=True) - C
        D *= np.sign((D * to).sum(1).sum())
        # how high the cloth lies at some distances from the edge
        ds = np.array([0.2, 0.35, 0.5, 0.65, 0.8, 0.95, 1.1, 1.3]) * w
        H = np.full((M, len(ds)), np.nan)
        for i in range(M):
            last = 0.0
            for j, x in enumerate(ds):
                o = C[i] + D[i] * x + Nn[i] * 0.03
                far = 0.0
                best = None
                w_ = Vector(-Nn[i])
                for _ in range(6):
                    h = tree.ray_cast(Vector(o), w_, 0.06 - far)
                    if h[0] is None:
                        break
                    far += h[3] + 1e-05
                    o = np.array(h[0]) - Nn[i] * 1e-05
                    y = 0.03 - far
                    if h[1].dot(w_) < -0.1 and abs(y - last) < 0.009 and (
                        best is None or abs(y - last) < abs(best - last)
                    ):
                        best = y
                if best is not None:
                    H[i, j] = last = best
        lost = np.isnan(H).mean()
        for j in range(len(ds)):
            k = ~np.isnan(H[:, j])
            H[:, j] = np.interp(np.arange(M), np.nonzero(k)[0], H[k, j], period=M)
        high = np.maximum(np.maximum(H, np.roll(H, 1, 0)), np.roll(H, -1, 0))
        H = ringed(np.maximum(high - 0.0004, H), 1.6)
        top = np.clip(ringed(2.0 * H[:, 0] - 1.0 * H[:, 1], 2.5), H[:, 0] - 0.0025, H[:, 0] + 0.001)
        see = lambda x: np.array(
            [np.interp(x, np.concatenate([[0], ds]), np.concatenate([[top[i]], H[i]])) for i in range(M)]
        )
        # the band's outline from the cloth to the edge and back inside; its first place lies under the cloth, so
        # that no gap opens between the two when they bend
        prof = [
            (1.3 * w, -0.003), (w, -0.0005), (w - 0.0007, 0.75 * thick), (0.72 * w, thick), (0.42 * w, thick),
            (0.15 * w, 0.95 * thick), (-0.0004, 0.55 * thick), (-0.0011, -0.35 * thick), (-0.0002, -1.25 * thick),
            (0.25 * w, -1.7 * thick), (w, -1.8 * thick)
        ]
        K = len(prof)
        V = np.stack([C + D * x + Nn * (see(max(x, 0)) + y)[:, None] for x, y in prof], 1)
        for i in range(M):
            on, n_, _, _ = tree.find_nearest(Vector(V[i, 0]))
            V[i, 0] = np.array(on) - np.array(n_) * 0.003
        wide = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(V, axis=1), axis=2).mean(0))])
        wide = np.concatenate([[wide[1]], wide[1:] - wide[1]])
        ww = np.empty((M, K, W.shape[1]))
        for j, (x, _) in enumerate(prof):
            q = C + D * max(x, 0.002)
            d2 = ((q[:, None] - v[near][None]) ** 2).sum(2)
            g_ = np.exp(-(d2 - d2.min(1, keepdims=True)) / (2 * 0.006 ** 2))
            ww[:, j] = g_ @ W[near] / g_.sum(1, keepdims=True)
        ww = ringed(ww, 1.5)
        fifth = -np.sort(-ww, 2)[..., 4:5]
        ww = np.maximum(ww - fifth, 0)
        ww /= ww.sum(2, keepdims=True)
        i, j = np.meshgrid(np.arange(M), np.arange(K - 1), indexing='ij')
        i, j = (i.ravel(), j.ravel())
        q = (i + 1) % M
        id_ = lambda i, j: i * K + j
        I = np.concatenate(
            [
                np.stack([id_(i, j), id_(q, j), id_(q, j + 1)], 1),
                np.stack([id_(i, j), id_(q, j + 1), id_(i, j + 1)], 1)
            ]
        )
        V = V.reshape(-1, 3)
        fn = np.cross(V[I[:, 1]] - V[I[:, 0]], V[I[:, 2]] - V[I[:, 0]])
        face = (fn.reshape(2, M, K - 1, 3)[:, :, 2] * Nn[None]).sum()
        if face < 0:
            I = I[:, [0, 2, 1]]
        r = np.arange(M) % 12
        r = np.where(r > 6, 12 - r, r) * s[-1] / M * 1000 * PXMM
        uv = np.stack([np.repeat(px + r, K), np.tile(py + wide * 1000 * PXMM, M)], 1) / N
        B['v'].append(V)
        B['n'].append(normals(V, I))
        B['t'].append(I + base)
        B['uv'].append(uv[I])
        B['W'].append(ww.reshape(-1, W.shape[1]))
        base += len(V)
        # what of the cloth is left out: the ragged edge itself
        c = v[t]
        dd = ((c.reshape(-1, 3)[:, None] - C[None]) ** 2).sum(2) if len(t) < 4000 else np.concatenate(
            [((x[:, None] - C[None]) ** 2).sum(2) for x in np.array_split(c.reshape(-1, 3), 24)]
        )
        n_ = dd.argmin(1)
        far = np.sqrt(dd.min(1)).reshape(-1, 3)
        deep = ((c.reshape(-1, 3) - C[n_]) * D[n_]).sum(1).reshape(-1, 3)
        lin_ = a[t].any(1)
        gone = (far.max(1) < 0.035) & np.where(lin_, deep.min(1) < 0.35 * w, deep.max(1) < 0.85 * w)
        keep &= ~gone
        # and corners of the rest that reach up into the edge go down inside the band
        ids = np.unique(t[keep & ~lin_])
        d2 = ((v[ids, None] - C[None]) ** 2).sum(2)
        n_ = d2.argmin(1)
        x = ((v[ids] - C[n_]) * D[n_]).sum(1)
        y = ((v[ids] - C[n_]) * Nn[n_]).sum(1)
        side = ((v[ids] - C[n_]) * T[n_]).sum(1)
        k = (d2.min(1) < 0.03 ** 2) & (x < w * 0.97)
        nx = np.maximum(x[k], 0.3 * w)
        hh = np.array([np.interp(x_, ds, H[i_]) for x_, i_ in zip(nx, n_[k])])
        moved = C[n_[k]] + D[n_[k]] * nx[:, None] + T[n_[k]] * side[k][:, None] + Nn[n_[k]] * np.minimum(
            y[k], hh - DEEPER * np.clip((0.97 - nx / w) / 0.2, 0, 1)
        )[:, None]
        most = np.linalg.norm(moved - v[ids[k]], axis=1).max() if k.any() else 0
        v[ids[k]] = moved
        covered[ids[k]] = True
        print(
            f'{name} {kind}: {len(p)} places, round {s[-1] * 1000:.0f} mm, from the ragged edge at most '
            f'{np.abs(((p[:, None] - C[None]) ** 2).sum(2).min(1)).max() ** 0.5 * 1000:.1f} mm; rays lost '
            f'{lost:.3f}; left out {gone.sum()} triangles; corners under it moved at most {most * 1000:.1f} mm; '
            f'{time.time() - t0:.0f}s'
        )
    for k in B:
        out[f'{name}_{k}'] = np.concatenate(B[k])
    # what of the bands faces outwards
    front = out[name + '_t'][((out[name + '_t'] % K >= 2) & (out[name + '_t'] % K <= 5)).all(1)] + len(v)
    cloth, lining = (t[keep & ~a[t].any(1)], t[keep & a[t].any(1)])
    both = np.concatenate([v, out[name + '_v']])
    inside, back = (np.concatenate([it, np.zeros(len(both) - len(v), bool)]) for it in (covered, a))
    both = behind(both, front, cloth, inside, 0.002, 'the cloth came through its band')
    both = behind(both, np.concatenate([cloth, front]), lining, back, 0.01, 'the lining was in front of the outside')
    v = both[:len(v)]
    out[name + '_keep'] = keep
    out[name + '_under'] = v
    print(name, 'left', keep.sum(), 'of', len(t), 'and the bands have', len(out[name + '_t']))
np.savez(WORK + '/bands.npz', **out)
