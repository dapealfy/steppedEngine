"""Which triangle each pixel of the skin's picture shows, and where in it.

Reads layout.npz, writes texels.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from places import WORK


def texels(uv, side):
    """uv: triangles x 3 x 2, from 0 to 1. Returns the triangle of each pixel (or -1) and its shares of the corners."""
    p = uv.astype('f8') * side - 0.5
    lo = np.ceil(p.min(1) - 0.02).astype('i4')
    hi = np.floor(p.max(1) + 0.02).astype('i4')
    lo = np.maximum(lo, 0)
    hi = np.minimum(hi, side - 1)
    size = (hi - lo + 1).max(1)
    who = -np.ones((side, side), 'i4')
    bary = np.zeros((side, side, 3), 'f4')
    a, b, c = (p[:, 0], p[:, 1], p[:, 2])
    d = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    ok = (np.abs(d) > 1e-12) & (size > 0)
    k = 1
    while True:
        m = np.nonzero(ok & (size <= k) & (size > k // 2))[0]
        gx, gy = np.meshgrid(np.arange(k), np.arange(k))
        gx, gy = (gx.ravel(), gy.ravel())
        for s in range(0, len(m), max(1, 4000000 // (k * k))):
            i = m[s:s + max(1, 4000000 // (k * k))]
            x = lo[i, 0][:, None] + gx
            y = lo[i, 1][:, None] + gy
            px = x - a[i, 0][:, None]
            py = y - a[i, 1][:, None]
            v = (px * (c[i, 1] - a[i, 1])[:, None] - py * (c[i, 0] - a[i, 0])[:, None]) / d[i][:, None]
            w = (py * (b[i, 0] - a[i, 0])[:, None] - px * (b[i, 1] - a[i, 1])[:, None]) / d[i][:, None]
            u = 1 - v - w
            e = 0.0001
            r, q = np.nonzero((u > -e) & (v > -e) & (w > -e) & (x < side) & (y < side))
            Y, X = (y[r, q], x[r, q])
            who[Y, X] = i[r]
            bary[Y, X] = np.stack([u[r, q], v[r, q], w[r, q]], 1)
        if k >= size.max():
            break
        k *= 2
    return (who, bary)


if __name__ == '__main__':
    t0 = time.time()
    L = np.load(WORK + '/layout.npz')
    use = np.nonzero(L['part'] > 0)[0]
    who, bary = texels(L['uv'][use], 4096)
    got = who >= 0
    who[got] = use[who[got]]
    print('filled', got.mean().round(4), f'{time.time() - t0:.1f}s')
    np.savez(WORK + '/texels.npz', who=who, bary=bary.astype('f2'))
