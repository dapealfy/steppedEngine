"""Closes the lids of the wide open eyes a little: each turns about the middle of the eyeball, as real
ones do.

Reads hide.npz, rig_wide.npz, layout.npz and old.npz, writes lids.npz.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from places import WORK

# how far the upper and the lower lid move at the middle, in metres
up, low = (0.0023, 0.0017)
R = np.load(WORK + '/rig_wide.npz')
L = np.load(WORK + '/layout.npz')
K = np.load(WORK + '/old.npz')
H = dict(np.load(WORK + '/hide.npz'))
v = H['v'].astype('f8')
t = R['t']
EYE = np.array([0.0352, -0.0415, 1.6355])
shift = np.array([0.002, 0.057, 0.0])
part = L['part']
face = BVHTree.FromPolygons(
    v.tolist(), t[(v[t][:, :, 2].min(1) > 1.58) & (v[t][:, :, 2].max(1) < 1.7) & (part > 0)].tolist()
)


def opening(c, r, xs, ev, et):
    """For each place across the eye the heights between which the ball looks out."""
    ball = BVHTree.FromPolygons(ev.tolist(), et.tolist())
    zs = c[2] + np.arange(-0.013, 0.013, 0.0002)
    out = []
    for x in xs:
        seen = []
        for z in zs:
            a = ball.ray_cast(Vector((x, -0.4, z)), Vector((0, 1, 0)), 1.0)
            b = face.ray_cast(Vector((x, -0.4, z)), Vector((0, 1, 0)), 1.0)
            if a[0] is not None and (b[0] is None or a[0][1] < b[0][1]):
                seen.append(z)
        out.append((min(seen), max(seen)) if seen else (np.nan, np.nan))
    return np.array(out)


for side, s in (('L', 1), ('R', -1)):
    ev = K[f'eye{side}_v'].astype('f8')
    r = (ev.max(0) - ev.min(0)).max() / 2
    c = EYE * [s, 1, 1] - shift
    ev = ev - (ev.min(0) + ev.max(0)) / 2 + c
    et = K[f'eye{side}_t']
    xs = c[0] + np.arange(-0.018, 0.0181, 0.0006)
    z = opening(c, r, xs, ev, et)
    ok = ~np.isnan(z[:, 0])
    xs, zl, zu = (xs[ok], z[ok, 0], z[ok, 1])
    k = np.exp(-0.5 * ((xs[:, None] - xs[None]) / 0.0009) ** 2)
    k /= k.sum(1, keepdims=True)
    zl, zu = (k @ zl, k @ zu)
    gap = zu - zl
    i = gap.argmax()
    print(
        side, 'eye', np.round((xs[-1] - xs[0]) * 1000, 1), 'mm wide,', np.round(gap.max() * 1000, 1),
        'mm open; ball radius', np.round(r * 1000, 1), '| above the pupil',
        np.round((zu[len(xs) // 2] - c[2]) * 1000, 1), 'below', np.round((c[2] - zl[len(xs) // 2]) * 1000, 1)
    )
    near = np.nonzero((np.linalg.norm(v - c, axis=1) < 0.034) & (v[:, 1] < c[1] + 0.004))[0]
    p = v[near]
    x = np.clip(p[:, 0], xs[0], xs[-1])
    U, D = (np.interp(x, xs, zu), np.interp(x, xs, zl))
    open_ = np.clip(np.interp(x, xs, gap) / gap.max(), 0, 1) ** 0.8 * np.exp(
        -np.maximum(np.abs(p[:, 0] - x) - 0.0, 0) ** 2 / 0.003 ** 2
    )
    mid = U * 0.4 + D * 0.6
    is_up = p[:, 2] >= mid
    w = np.where(
        is_up, np.exp(-(np.maximum(p[:, 2] - U, 0) / 0.006) ** 2),
        np.exp(-(np.maximum(D - p[:, 2], 0) / 0.005) ** 2)
    ) * open_
    ang = np.arctan2(p[:, 2] - c[2], -(p[:, 1] - c[1]))
    rad = np.hypot(p[:, 2] - c[2], p[:, 1] - c[1])
    ang += np.where(is_up, -up / r, low / r) * w
    v[near, 2] = c[2] + rad * np.sin(ang)
    v[near, 1] = c[1] - rad * np.cos(ang)
f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
vn = np.stack([sum((np.bincount(t[:, a], f[:, c], len(v)) for a in range(3))) for c in range(3)], 1)
H['n'] = vn / np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-12)
H['v'] = v
np.savez(WORK + '/lids.npz', **H)
