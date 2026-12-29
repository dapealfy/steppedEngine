"""Puts shirt and shorts into the picture of the skin. Those from Tripo become charcoal and black, with
its folds and seams but without its large patches: their colours stand here. All others keep the colours
that they came with, ribs, stitches and patterns and all. Before that it mends the hairline.

Reads painted_wide.npz, alpha_wide.npy, texels.npz, rig_wide.npz, layout.npz, clothlay.npz and
clothes/*/pixels.npz, writes painted_dressed.npz and alpha_dressed.npy. Without clothes it only does the hairline.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from hairline import PAINTED, SHIFT, edge, painted
from places import CLOTHES, SHIRT, WORK

t0 = time.time()
N = 4096
srgb = lambda c: np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-09) ** (1 / 2.4) - 0.055)
# How much of the depth between its folds a garment keeps that comes with colours of its own: they have
# some of it in them already.
OWN_DEPTH = 0.5
# colour, how much fine detail, how much depth
WANT = dict(shirt=((0.02, 0.0207, 0.0228), 0.8, 1.1), shorts=((0.0066, 0.0068, 0.0075), 0.8, 0.8))
a = np.load(WORK + '/painted_wide.npz')['rgb'].astype('f4')
al = np.load(WORK + '/alpha_wide.npy').astype('f4')


# The skin's triangles that touch the hair are dark like the hair, else they stand out as teeth along the hairline.
X = np.load(WORK + '/texels.npz')
who = X['who']
R = np.load(WORK + '/rig_wide.npz')
L = np.load(WORK + '/layout.npz')
t, lab, z = (R['t'], R['lab'], R['v'][:, 2])
names = [str(x) for x in L['names']]
ring = (L['part'] > 0) & (lab[t] == 2).any(1) & (z[t].mean(1) > 1.5)
ear = np.isin(L['part'], [i for i, x in enumerate(names) if x.startswith('ear')])
Y, Xx = np.nonzero(who >= 0)
f = who[Y, Xx]
m = ring[f]
Y, Xx, f = (Y[m], Xx[m], f[m])
b = X['bary'][Y, Xx].astype('f4')
lin = lambda c: np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
streak = np.random.default_rng(5).random(len(f)) * 0.35 + 0.82
cover = np.where(ear[f], 0.35, 0.97)[:, None]
now = lin(a[Y, Xx] / 255.0)
a[Y, Xx] = srgb(now * (1 - cover) + PAINTED * streak[:, None] * cover) * 255
print('pixels along the hairline', len(f))

# Over his forehead and in front of his ears it gets thinner, on both sides of where the triangles of the hair end.
v = R['posed'].astype('f8') - SHIFT
deep, share = edge(v, t, L['part'] == 0)
Y, Xx = np.nonzero(who >= 0)
f = who[Y, Xx]
m = (share[t[f]].min(1) > 0) & (deep[t[f]].max(1) > -0.025) & (L['part'][f] > 0)
Y, Xx, f = (Y[m], Xx[m], f[m])
tt, b = (t[f], X['bary'][Y, Xx].astype('f8')[..., None])
now, share = (lin(a[Y, Xx] / 255.0), (share[tt] * b[..., 0]).sum(1)[:, None])
new = painted(now, (deep[tt] * b[..., 0]).sum(1), (v[tt] * b).sum(1))
a[Y, Xx] = srgb(now * (1 - share) + new * share) * 255
print('pixels around the edge of the hair', len(Y))
full = who >= 0
H_ = full.copy()
for r in range(14):
    g = np.zeros_like(full)
    g[1:] |= full[:-1]
    g[:-1] |= full[1:]
    g[:, 1:] |= full[:, :-1]
    g[:, :-1] |= full[:, 1:]
    y, x = np.nonzero(g & ~full)
    s_ = np.zeros((len(y), 4), 'f4')
    w = np.zeros(len(y), 'f4')
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            yy, xx = (np.clip(y + dy, 0, N - 1), np.clip(x + dx, 0, N - 1))
            k = full[yy, xx]
            s_[:, :3] += a[yy, xx] * k[:, None]
            s_[:, 3] += al[yy, xx] * k
            w += k
    a[y, x] = s_[:, :3] / w[:, None]
    al[y, x] = s_[:, 3] / w
    full[y, x] = True


def soft(x, s):
    k = np.exp(-0.5 * (np.arange(-3 * s, 3 * s + 1) / s) ** 2)
    k /= k.sum()
    g = lambda y: np.apply_along_axis(lambda r: np.convolve(r, k, 'same'), 0, y)
    return g(g(x).T).T


def narrow(P, name, s=5):
    """Seams, stitches and the weave: what is narrower than about 6 mm. Everything wider in Tripo's colours is blotches."""
    Y, X = (P['Y'].astype(int), P['X'].astype(int))
    l = np.log(np.clip(P['fine'], 0.3, 2.0))
    out = np.zeros(len(l), 'f4')
    lay = np.load(WORK + '/clothlay.npz')
    uv, part = (lay[name + '_uv'] * N, lay[name + '_part'])
    for q in np.unique(part):
        u = uv[part == q]
        for cx in np.unique((u.mean(1)[:, 0] // 512).astype(int)):
            for cy in np.unique((u.mean(1)[:, 1] // 512).astype(int)):
                m = (X >= cx * 512 - 20) & (X < cx * 512 + 532) & (Y >= cy * 512 - 20) & (Y < cy * 512 + 532)
                if not m.any():
                    continue
                a = np.zeros((552, 552))
                w = np.zeros((552, 552))
                yy, xx = (Y[m] - cy * 512 + 20, X[m] - cx * 512 + 20)
                a[yy, xx] = l[m]
                w[yy, xx] = 1
                low = soft(a, s) / np.maximum(soft(w, s), 1e-06)
                inn = (yy >= 20) & (yy < 532) & (xx >= 20) & (xx < 532)
                i = np.nonzero(m)[0][inn]
                out[i] = (a - low)[yy[inn], xx[inn]]
    print(name, 'narrow detail 1/10/50/90/99 %', np.percentile(np.exp(out), [1, 10, 50, 90, 99]).round(2))
    return out


for name, (want, fine, depth) in WANT.items() if SHIRT != 'none' else ():
    P = np.load(f'{WORK}/clothes/{name}/pixels.npz')
    Y, X = (P['Y'].astype(int), P['X'].astype(int))
    shaded = np.clip(P['deep'] / np.median(P['deep']), 0.5, 1.05) ** depth
    if CLOTHES == 'tripo':
        c = np.array(want)[None] * (np.exp(np.clip(narrow(P, name), -0.45, 0.3) * fine) * shaded)[:, None]
    else:
        # Its own colours, a little darker where it lies deep between folds.
        c = P['colour'] * (shaded ** OWN_DEPTH)[:, None]
    full = np.zeros((N, N), bool)
    full[Y, X] = True
    q = np.zeros((N, N, 3), 'f4')
    q[Y, X] = srgb(c) * 255
    first = full.copy()
    for r in range(14):
        g = np.zeros_like(full)
        g[1:] |= full[:-1]
        g[:-1] |= full[1:]
        g[:, 1:] |= full[:, :-1]
        g[:, :-1] |= full[:, 1:]
        y, x = np.nonzero(g & ~full)
        s = np.zeros((len(y), 3), 'f4')
        w = np.zeros(len(y), 'f4')
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                yy, xx = (np.clip(y + dy, 0, N - 1), np.clip(x + dx, 0, N - 1))
                f = full[yy, xx]
                s += q[yy, xx] * f[:, None]
                w += f
        q[y, x] = s / w[:, None]
        full[y, x] = True
    a[full] = q[full]
    al[full] = 0
    print(
        name, 'pixels', first.sum(), 'brightness 5/50/95 %', np.percentile(q[first].mean(1), [5, 50, 95]).round(0)
    )
np.savez(WORK + '/painted_dressed.npz', rgb=(a + 0.5).clip(0, 255).astype('u1'))
np.save(WORK + '/alpha_dressed.npy', al)
print(f'{time.time() - t0:.0f}s')
