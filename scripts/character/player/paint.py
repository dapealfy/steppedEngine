"""Finishes the picture of the skin: a real beard, brows and lips from the old character, no checker
pattern and no scratches from Tripo. Its alpha tells bare skin (1) from cloth (0).

Reads baked.npy, old_skin.png, old.npz, laid_fine.npz, rig.npz, layout.npz and texels.npz, writes
painted.npz and alpha.npy.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from hairline import noise
from places import WORK

t0 = time.time()
lin = lambda c: np.where(c <= 0.04045, c / 12.92, ((np.maximum(c, 0) + 0.055) / 1.055) ** 2.4).astype('f4')
srgb = lambda c: np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-09) ** (1 / 2.4) - 0.055).astype('f4')
R = np.load(WORK + '/rig.npz')
L = np.load(WORK + '/layout.npz')
X = np.load(WORK + '/texels.npz')
K = np.load(WORK + '/old.npz')
P = np.load(WORK + '/laid_fine.npz')['P'].astype('f8')
v, t, lab = (R['posed'].astype('f8'), R['t'], R['lab'])
names = [str(x) for x in L['names']]
part = L['part']
who, bary = (X['who'], X['bary'].astype('f4'))
n = len(v)
SIDE = who.shape[0]
E = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1), axis=0)
ew = 1 / np.maximum(np.linalg.norm(v[E[:, 0]] - v[E[:, 1]], axis=1), 0.0003)
x, y, z = (np.abs(v[:, 0]), v[:, 1], v[:, 2])
new = lin(R['col'] / 255.0)


# The old character's colours, corner by corner.
OT = K['body_t']
ouv = K['body_uv'].reshape(-1, 3, 2).astype('f8')
near = P[OT].mean(1)[:, 2] > 1.4
OT, ouv = (OT[near], ouv[near])
tree = BVHTree.FromPolygons([Vector(p) for p in P], OT.tolist())
ofn = np.cross(P[OT[:, 1]] - P[OT[:, 0]], P[OT[:, 2]] - P[OT[:, 0]])
ofn /= np.maximum(np.linalg.norm(ofn, axis=1, keepdims=True), 1e-12)
im = bpy.data.images.load(WORK + '/old_skin.png')
im.colorspace_settings.name = 'Non-Color'
w, h = im.size
o = np.empty(w * h * 4, 'f')
im.pixels.foreach_get(o)
o = lin(o.reshape(h, w, 4)[..., :3])


def sample(a, uv, soft=0):
    H, Wd = a.shape[:2]
    fx, fy = (uv[..., 0] * Wd - 0.5, uv[..., 1] * H - 0.5)
    x0, y0 = (np.floor(fx).astype(int), np.floor(fy).astype(int))
    gx, gy = ((fx - x0)[..., None], (fy - y0)[..., None])
    at = lambda yy, xx: a[np.clip(yy, 0, H - 1), np.clip(xx, 0, Wd - 1)]
    return (
        (at(y0, x0) * (1 - gx) + at(y0, x0 + 1) * gx) * (1 - gy)
        + (at(y0 + 1, x0) * (1 - gx) + at(y0 + 1, x0 + 1) * gx) * gy
    ).astype('f4')


head = (z > 1.44) & (y < 0.045) & (lab != 2)
ids = np.nonzero(head)[0]
uv = np.zeros((n, 2))
far = np.full(n, 1.0)
of = np.zeros(n, 'i4')
for i in ids:
    q, _, f, d = tree.find_nearest(Vector(v[i]), 0.02)
    if q is None:
        continue
    a, b, c = P[OT[f]]
    A = np.stack([b - a, c - a], 1)
    s = np.linalg.lstsq(A, np.array(q) - a, rcond=None)[0]
    uv[i] = (1 - s.sum()) * ouv[f, 0] + s[0] * ouv[f, 1] + s[1] * ouv[f, 2]
    far[i] = d if ofn[f] @ R['n'][i] > 0.35 else 1.0
    of[i] = f
blur = o.copy()
for ax in (0, 1):
    blur = sum((np.roll(blur, k, ax) for k in range(-3, 4))) / 7
old = np.zeros((n, 3), 'f4')
old[ids] = sample(blur, uv[ids])
bad = far > 0.009
# where the old layout is torn
j = uv[E[:, 0]] - uv[E[:, 1]]
jump = np.linalg.norm(j, axis=1) * 2048.0 / np.maximum(
    np.linalg.norm(v[E[:, 0]] - v[E[:, 1]], axis=1) * 1000, 0.3
) > 7.0
bad[E[jump].ravel()] = True


def lum(c):
    return c @ np.array([0.2126, 0.7152, 0.0722], 'f4')


def grow(m, rounds):
    m = m.copy()
    for _ in range(rounds):
        h_ = m[E[:, 0]] | m[E[:, 1]]
        m[E[h_].ravel()] = True
    return m


def away(m, most):
    """Metres along the mesh from a set of corners."""
    d = np.where(m, 0.0, 9.0)
    l = np.linalg.norm(v[E[:, 0]] - v[E[:, 1]], axis=1)
    for _ in range(400):
        e = d.copy()
        np.minimum.at(e, E[:, 0], d[E[:, 1]] + l)
        np.minimum.at(e, E[:, 1], d[E[:, 0]] + l)
        if np.abs(e - d)[np.minimum(e, d) < most].max(initial=0) < 1e-07:
            break
        d = e
    return d


# What Tripo painted as hair on the skin: grey where skin is warm.
c = srgb(new)
sat = (c.max(1) - c.min(1)) / np.maximum(c.max(1), 0.001)
eye = (np.abs(x - 0.036) < 0.021) & (np.abs(z - 1.637) < 0.0105) & (y < -0.025)
hole = (x < 0.016) & (np.abs(z - 1.5985) < 0.01) & (lum(new) < 0.05)
grey = head & (sat < 0.415) & ~eye & ~hole
brow = head & ~eye & (sat < 0.44) & (z > 1.64) & (z < 1.677) & (x < 0.08) & (y < 0.0)
beard = grey & (z < 1.592) & (y < 0.045)
mouth = (x < 0.031) & (z > 1.556) & (z < 1.592) & (y < -0.045)
print('grey corners: brows', brow.sum(), 'beard', beard.sum(), 'mouth', mouth.sum())
jaw = (beard | head & (z < 1.565) & (z > 1.47) & (sat < 0.6) & (lum(new) < 0.1)) & (z < 1.575)
chin = (x < 0.04) & (z < 1.585) & (z > 1.5) & (y < -0.045)
db = away(brow, 0.02)
dj = np.minimum(away(beard | mouth | chin, 0.03), np.maximum(away(jaw, 0.03) - 0.006, 0))
mask = (db < 0.008) | (dj < 0.0075)
mask &= ~eye


def filled(value, known, rounds=600):
    """Even between what is known."""
    free = head & ~known
    X_ = value.copy()
    X_[free] = np.median(value[known & head], axis=0)
    e = E[head[E].all(1)]
    w_ = ew[head[E].all(1)]
    dg = np.bincount(e[:, 0], w_, n) + np.bincount(e[:, 1], w_, n)

    def lap(Y):
        g = w_[:, None] * (Y[e[:, 0]] - Y[e[:, 1]])
        q = np.stack([np.bincount(e[:, 0], g[:, k], n) - np.bincount(e[:, 1], g[:, k], n) for k in range(3)], 1)
        q[~free] = 0
        return q
    r = -lap(X_)
    zz = r / np.maximum(dg, 1e-09)[:, None]
    p = zz.copy()
    rz = (r * zz).sum(0)
    for _ in range(rounds):
        ap = lap(p)
        a = rz / np.maximum((p * ap).sum(0), 1e-30)
        X_ = X_ + a * p
        r = r - a * ap
        zz = r / np.maximum(dg, 1e-09)[:, None]
        s = (r * zz).sum(0)
        if s.max() < 1e-10:
            break
        p = zz + s / np.maximum(rz, 1e-30) * p
        rz = s
    return X_.astype('f4')


# the lips: where the old ones are red
rosy = old / np.maximum(old.sum(1, keepdims=True), 0.0001)
lips = ((x < 0.028) & (z > 1.5595) & (z < 1.5845) & (y < -0.05)).astype('f4')
old = np.where((bad & head)[:, None], filled(old, head & ~grow(bad & head, 1)), old)
clean_new = filled(new, ~mask & ~eye & ~hole)
clean_old = filled(old, ~mask & ~eye & ~hole & ~bad & head)
share = np.clip(np.maximum(1 - np.maximum(db - 0.0045, 0) / 0.0032, 1 - np.maximum(dj - 0.003, 0) / 0.0042), 0, 1)
share = share * share * (3 - 2 * share)
share[~mask] = 0
share *= np.where((dj < 0.01) & (z > 1.585), np.clip((1.593 - z) / 0.0025, 0, 1), 1)
print('cleaned', f'{time.time() - t0:.0f}s')


# The same for every pixel.
a = lin(np.load(WORK + '/baked.npy') / 255.0)
Y, Xx = np.nonzero(who >= 0)
f = who[Y, Xx]
tt = t[f]
b = bary[Y, Xx][..., None]
at = lambda q: (q[tt] * b).sum(1) if q.ndim > 1 else (q[tt] * b[..., 0]).sum(1)
sel = np.nonzero(head[tt].all(1))[0]
ts, bs = (tt[sel], b[sel])
ats = lambda q: (q[ts] * bs).sum(1) if q.ndim > 1 else (q[ts] * bs[..., 0]).sum(1)
px = a[Y[sel], Xx[sel]]
torn = bad[ts].any(1)
own = sample(o, ats(uv))
cn, co = (ats(clean_new), ats(clean_old))
ratio = np.clip(own / np.maximum(co, 0.001), 0.03, 1.7)
smooth = np.clip(ats(old) / np.maximum(co, 0.001), 0.03, 1.7)
ratio[torn] = smooth[torn]
# the line between the lips stays where Tripo's lips meet
s = ats(share)[:, None]
line = np.clip(lum(px) / np.maximum(lum(cn), 0.001), 0, 1)
inlips = (np.abs(ats(x)) < 0.03) & (np.abs(ats(z) - 1.5725) < 0.0075)
crease = np.where(inlips, np.clip((line - 0.12) / 0.33, 0.18, 1), 1.0)[:, None]
# hair covers the skin with its own dark brown; only the lips and the rest take the old colours
HAIR = np.array([0.021, 0.0145, 0.0105], 'f4')
dark = lum(np.where(torn[:, None], ats(old), own)) / np.maximum(lum(co), 0.001)
cover = np.clip((1 - dark) / (1 - 0.1), 0, 1)[:, None] ** 0.92
os_ = srgb(np.where(torn[:, None], ats(old), own))
rg, bg = (os_[:, 0] / np.maximum(os_[:, 1], 0.001), os_[:, 2] / np.maximum(os_[:, 1], 0.001))
st = lambda q, a_, b_: (lambda u: u * u * (3 - 2 * u))(np.clip((q - a_) / (b_ - a_), 0, 1))
mouthish = (ats(lips) * st(rg, 1.4, 1.58) * st(bg, 0.74, 0.88))[:, None]
detail = np.clip(own / np.maximum(ats(old), 0.001), 0.7, 1.35)
detail[torn] = 1
hairy = cn * (1 + (detail - 1) * 0.8 * (1 - cover)) * (1 - cover) + HAIR * cover
bright = np.clip(dark, 1, 1.12)[:, None]
made = (hairy * bright * (1 - mouthish) + cn * ratio * mouthish) * crease
q = px * (1 - s) + made * s
# pores and small spots of the old skin on the rest of the face
fine = np.clip(own / np.maximum(ats(old), 0.001), 0.7, 1.35)
fine[torn] = 1
q *= 1 + (1 - s) * (fine - 1) * 0.8
a[Y[sel], Xx[sel]] = q
print('painted', f'{time.time() - t0:.0f}s')


# Where the hair begins the skin gets dark little by little, streaked, so that no edge shows.
hr = away((lab == 2) & (z > 1.5), 0.02)
ears = np.isin(part[f[sel]], [names.index(k) for k in names if k.startswith('ear')])
pos = ats(v)
ce = lambda q, s_: np.floor(q / s_).astype('i8')
hs = np.minimum(hr, 0.03)
dg_ = np.maximum(np.bincount(E.ravel(), minlength=n), 1)
for _ in range(6):
    hs = 0.4 * hs + 0.6 * (np.bincount(E[:, 0], hs[E[:, 1]], n) + np.bincount(E[:, 1], hs[E[:, 0]], n)) / dg_
dh = np.maximum(ats(hs) - 0.0022, 0)
st_ = noise(pos * np.array([1.0, 1.0, 0.28]), 0.0011) * 0.6 + noise(pos, 0.0035) * 0.4
reach = np.where(pos[:, 1] < -0.03, 0.0065, 0.0085)
cv = np.clip(1.12 - dh / reach + (st_ - 0.5) * 1.1 * np.clip(dh / 0.002, 0, 1), 0, 1)
cv = cv * cv * (3 - 2 * cv)
cv[ears] *= 0.35
cv = cv[:, None] * 0.96
a[Y[sel], Xx[sel]] = a[Y[sel], Xx[sel]] * (1 - cv) + np.array([0.0125, 0.0098, 0.0088], 'f4') * cv
print('hairline', f'{time.time() - t0:.0f}s')


# Alpha: bare skin is 1, the boxers are 0.
# the hems: where cloth and skin meet the border is made even, and each keeps its own colours up to it
low = (z > 0.6) & (z < 1.12) & (x < 0.236) & (lab != 2)
ck = (sat < 0.3) & low
so = ck.astype('f8')
for _ in range(9):
    so = 0.4 * so + 0.6 * (np.bincount(E[:, 0], so[E[:, 1]], n) + np.bincount(E[:, 1], so[E[:, 0]], n)) / dg_
dc, ds = (away(ck, 0.02), away(low & ~ck, 0.02))
head_ = head
head = low
pure_c = filled(new, ck & (ds > 0.0045))
pure_s = filled(new, low & ~ck & (dc > 0.006))
head = head_
s2 = np.nonzero(low[tt].all(1))[0]
t2, b2 = (tt[s2], b[s2])
at2 = lambda q: (q[t2] * b2).sum(1) if q.ndim > 1 else (q[t2] * b2[..., 0]).sum(1)
now = a[Y[s2], Xx[s2]]
g2 = srgb(now)
isc = (g2.max(1) - g2.min(1)) / np.maximum(g2.max(1), 0.001) < 0.33
want = at2(so) > 0.5
rim_ = (at2(np.minimum(dc, 0.05)) < 0.006) & (at2(np.minimum(ds, 0.05)) < 0.006)
fix_s = rim_ & ~want & (isc | (lum(now) < 0.62 * lum(at2(pure_s))))
fix_c = rim_ & want & ~isc
now[fix_s] = at2(pure_s)[fix_s]
now[fix_c] = at2(pure_c)[fix_c]
a[Y[s2], Xx[s2]] = now
print('hems: pixels made skin', fix_s.sum(), 'made cloth', fix_c.sum(), f'{time.time() - t0:.0f}s')
g = srgb(a[Y, Xx])
sa = (g.max(1) - g.min(1)) / np.maximum(g.max(1), 0.001)
zz = at(z)
xx = np.abs(at(v[:, 0]))
cloth = (zz > 0.62) & (zz < 1.1) & (xx < 0.232) & (part[f] > 0)
dress = cloth & (sa < 0.3)
dress[s2[rim_]] = want[rim_]
# as dark as they are without the picture's own light
al = np.ones(who.shape, 'f4')
al[Y[dress], Xx[dress]] = 0
a[Y, Xx] *= np.where(dress, 0.6, 0.78)[:, None]
np.savez(WORK + '/painted.npz', rgb=(srgb(a) * 255 + 0.5).clip(0, 255).astype('u1'))
np.save(WORK + '/alpha.npy', al.astype('f4'))
print('cloth pixels', dress.sum(), f'{time.time() - t0:.0f}s')
