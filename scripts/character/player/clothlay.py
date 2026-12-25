"""Cuts shirt and shorts at the sides, lays them flat, and puts them where the picture of the skin has
become free. The blue shirt is cut at its seams, and the shorts stay where they are with the other one.

Reads clothes/*/fit.npz, layout.npz and lids.npz, writes clothlay.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

from places import FIRST, SHIRT, WORK

t0 = time.time()
ORDER = ('shirt', 'shorts') if SHIRT == 'charcoal' else ('shirt',)
STAY = {} if SHIRT == 'charcoal' else {it: a for it, a in np.load(FIRST + '/clothlay.npz').items() if it.startswith('shorts')}
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


def flat(V, T, P, slit=None):
    """Each part on its own, in metres. Two neighbours with `slit` of 1 and 2 are cut apart as well."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    me = bpy.data.meshes.new('c')
    me.vertices.add(len(V))
    me.vertices.foreach_set('co', V.astype('f').ravel())
    me.loops.add(T.size)
    me.loops.foreach_set('vertex_index', T.astype('i4').ravel())
    me.polygons.add(len(T))
    me.polygons.foreach_set('loop_start', np.arange(0, T.size, 3, dtype='i4'))
    me.update(calc_edges=True)
    me.uv_layers.new(name='UVMap')
    ed = np.empty(len(me.loops), 'i4')
    me.loops.foreach_get('edge_index', ed)
    lo = np.full(len(me.edges), 999)
    hi = np.full(len(me.edges), -1)
    np.minimum.at(lo, ed, np.repeat(P, 3))
    np.maximum.at(hi, ed, np.repeat(P, 3))
    seam = lo != hi
    if slit is not None:
        sides = [np.bincount(ed, np.repeat(slit == it, 3), len(me.edges)) > 0 for it in (1, 2)]
        seam |= sides[0] & sides[1]
    me.edges.foreach_set('use_seam', seam)
    o = bpy.data.objects.new('c', me)
    bpy.context.scene.collection.objects.link(o)
    bpy.context.view_layer.objects.active = o
    o.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.unwrap(method='ANGLE_BASED', fill_holes=True, correct_aspect=False, margin=0.001)
    bpy.ops.uv.select_all(action='SELECT')
    bpy.ops.uv.minimize_stretch(fill_holes=True, blend=0.0, iterations=40)
    bpy.ops.object.mode_set(mode='OBJECT')
    uv = np.empty(len(me.loops) * 2, 'f')
    me.uv_layers['UVMap'].uv.foreach_get('vector', uv)
    return uv.reshape(-1, 3, 2).astype('f8')


charts = []
for name in ORDER:
    F = np.load(f'{WORK}/clothes/{name}/fit.npz')
    V, T, li = (F['v'].astype('f8'), F['t'], F['lining'])
    if 'piece' in F:
        # what is turned inside lies in the same places as the outside
        T = T[F['like'][:, 0] == 3 * np.arange(len(T))]
    C = V[T].mean(1)
    z = C[:, 2]
    lev = np.clip(((z - z.min()) / np.ptp(z) * 24).astype(int), 0, 23)
    split = np.zeros(24)
    for l in range(24):
        q = C[lev == l]
        e = q[np.abs(q[:, 0]) > np.quantile(np.abs(q[:, 0]), 0.93)]
        split[l] = e[:, 1].mean()
    split = np.convolve(np.pad(split, 2, 'edge'), np.ones(5) / 5, 'valid')
    at = np.interp(z, z.min() + (np.arange(24) + 0.5) / 24 * np.ptp(z), split)
    if name == 'shirt':
        at = np.where(
            z > 1.4, at * (1 - np.clip((z - 1.4) / 0.04, 0, 1)) + 0.018 * np.clip((z - 1.4) / 0.04, 0, 1), at
        )
    P = np.where(C[:, 1] < at, 1, 2)
    e = np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1)
    key = e[:, 0].astype('i8') * len(V) + e[:, 1]
    o = np.argsort(key, kind='stable')
    f = np.tile(np.arange(len(T)), 3)[o]
    k = key[o]
    i = np.nonzero(k[1:] == k[:-1])[0]
    A = np.stack([f[i], f[i + 1]], 1)

    def pieces(P):
        p = np.arange(len(T))
        a = A[P[A[:, 0]] == P[A[:, 1]]]
        while True:
            m = np.minimum(p[a[:, 0]], p[a[:, 1]])
            q = p.copy()
            np.minimum.at(q, a[:, 0], m)
            np.minimum.at(q, a[:, 1], m)
            q = q[q]
            if (q == p).all():
                return p
            p = q
    for _ in range(4):
        ids, inv, cnt = np.unique(pieces(P), return_inverse=True, return_counts=True)
        for c in np.nonzero(cnt < len(T) * 0.05)[0]:
            m = inv[A] == c
            x = A[m[:, 0] != m[:, 1]]
            o = np.where(inv[x[:, 0]] == c, x[:, 1], x[:, 0])
            if len(o):
                P[inv == c] = 3 - P[inv == c]
    slit = None
    if 'piece' in F:
        P = F['piece'][:len(T)]
        # sleeves are sewn together below the arm
        x, y, z = F['flat'][T].mean(1).T
        below = np.isin(P, (4, 5)) & (0.716 * (np.abs(x) - 0.252) + 0.698 * (z - 0.21) < 0)
        slit = np.where(below, np.where(y < 0.01, 1, 2), 0)
    ids, inv, cnt = np.unique(pieces(P), return_inverse=True, return_counts=True)
    uv = flat(V, T, P, slit)
    area = np.linalg.norm(np.cross(V[T[:, 1]] - V[T[:, 0]], V[T[:, 2]] - V[T[:, 0]]), axis=1) / 2
    sa = (
        (uv[:, 1, 0] - uv[:, 0, 0]) * (uv[:, 2, 1] - uv[:, 0, 1])
        - (uv[:, 1, 1] - uv[:, 0, 1]) * (uv[:, 2, 0] - uv[:, 0, 0])
    ) / 2
    print(name, 'pieces', cnt, f'{time.time() - t0:.0f}s')
    for c in range(len(ids)):
        m = inv == c
        s = np.sqrt(area[m].sum() / np.abs(sa[m]).sum())
        u = uv[m] * s
        sg = np.sign(sa[m].sum())
        if sg < 0:
            u = u * [-1, 1]
        r = np.abs(sa[m]) * s * s / np.maximum(area[m], 1e-12)
        u -= u.reshape(-1, 2).min(0)
        charts.append(dict(name=name, tris=np.nonzero(m)[0], uv=u, side=P[m][0]))
        w = area[m] / area[m].sum()
        q = np.argsort(r)
        print(
            '   piece', charts[-1]['side'], m.sum(), 'size mm', (u.reshape(-1, 2).max(0) * 1000).round(0),
            'turned over %', (w[sa[m] * sg < 0].sum() * 100).round(2), 'area against the mean 5/95 %',
            np.interp([0.05, 0.95], np.cumsum(w[q]), r[q]).round(2)
        )


# What is free.
N = 512
L = np.load(WORK + '/layout.npz')
H = np.load(WORK + '/lids.npz')
use = (L['part'] > 0) & H['shown']


def drawn(uv, n):
    """Pixels that triangles touch, by drawing points all over them."""
    m = np.zeros((n, n), bool)
    size = np.abs(np.concatenate([uv[:, 1] - uv[:, 0], uv[:, 2] - uv[:, 0], uv[:, 2] - uv[:, 1]], 1)).max(1) * n
    k = np.clip(np.ceil(size * 1.5).astype(int) + 1, 2, 60)
    for q in np.unique(k):
        t = uv[k == q]
        a, b = np.meshgrid(np.arange(q + 1) / q, np.arange(q + 1) / q)
        g = a + b <= 1 + 1e-09
        a, b = (a[g], b[g])
        p = t[:, 0, None] * (1 - a - b)[
            None, :, None
        ] + t[:, 1, None] * a[None, :, None] + t[:, 2, None] * b[None, :, None]
        m[
            np.clip((p[..., 1] * n).astype(int), 0, n - 1).ravel(),
            np.clip((p[..., 0] * n).astype(int), 0, n - 1).ravel()
        ] = True
    return m


def wider(m, k):
    for _ in range(k):
        q = m.copy()
        q[1:] |= m[:-1]
        q[:-1] |= m[1:]
        q[:, 1:] |= m[:, :-1]
        q[:, :-1] |= m[:, 1:]
        m = q
    return m


taken0 = drawn(L['uv'][use].astype('f8'), N)
if STAY:
    taken0 |= drawn(STAY['shorts_uv'], N)
taken0 = wider(taken0, 2)
print('free share of the picture', (1 - taken0.mean()).round(3), f'{time.time() - t0:.0f}s')


def place(scale, turns, want=False):
    """The biggest pieces first, each where it lies closest to what is there already."""
    taken = taken0.copy()
    taken[:1] = taken[-1:] = True
    taken[:, :1] = taken[:, -1:] = True
    out = []
    for c in sorted(charts, key=lambda c: -np.prod(c['uv'].reshape(-1, 2).max(0))):
        best = None
        ft = np.fft.rfft2(taken.astype('f4'))
        near = np.fft.rfft2(wider(taken, 3).astype('f4'))
        for g in turns:
            co, si = (np.cos(g), np.sin(g))
            u = c['uv'] @ np.array([[co, si], [-si, co]])
            lo = u.reshape(-1, 2).min(0)
            u = (u - lo) * scale * 1000 / 2048
            hi = u.reshape(-1, 2).max(0)
            if hi.max() > 0.98:
                continue
            m = drawn(u, N)
            hh, ww = (int(np.ceil(hi[1] * N)) + 1, int(np.ceil(hi[0] * N)) + 1)
            fm = np.conj(np.fft.rfft2(m.astype('f4')))
            hit = np.fft.irfft2(ft * fm, (N, N))
            ok = hit < 0.5
            ok[N - hh:] = False
            ok[:, N - ww:] = False
            if ok.any():
                touch = np.fft.irfft2(near * fm, (N, N))
                touch[~ok] = -1
                i = np.unravel_index(touch.argmax(), touch.shape)
                if best is None or touch[i] > best[0]:
                    best = (touch[i], g, lo, i, m)
        if best is None:
            return None
        _, g, lo, i, m = best
        taken |= wider(np.roll(m, i, (0, 1)), 2)
        out.append((c, g, lo, i))
    return out


quarter = np.arange(4) * np.pi / 2
low, high = (0.3, 1.4)
found = None
for _ in range(7):
    mid = (low + high) / 2
    r = place(mid, quarter)
    if r:
        low, found, scale = (mid, r, mid)
    else:
        high = mid
print('quarter turns: px per mm', round(low, 3), f'{time.time() - t0:.0f}s', flush=True)
for more in (1.18, 1.12, 1.07, 1.03):
    r = place(low * more, np.arange(24) * np.pi / 12)
    if r:
        found, scale = (r, low * more)
        break
print('px per mm at 2048', round(scale, 3), f'{time.time() - t0:.0f}s')
out = {}
for name in ORDER:
    F = np.load(f'{WORK}/clothes/{name}/fit.npz')
    T = F['t']
    uv = np.zeros((len(T), 3, 2))
    part = np.zeros(len(T), 'i4')
    for c, g, lo, i in found:
        if c['name'] != name:
            continue
        co, si = (np.cos(g), np.sin(g))
        u = (
            c['uv'] @ np.array([[co, si], [-si, co]]) - lo
        ) * scale * 1000 / 2048 + np.array([i[1], i[0]]) / N + 0.25 / N
        uv[c['tris']] = u
        part[c['tris']] = c['side']
    if 'piece' in F:
        uv, part = uv.reshape(-1, 2)[F['like']], F['piece']
    out[name + '_uv'] = uv
    out[name + '_part'] = part
out |= STAY
np.savez(WORK + '/clothlay.npz', scale=scale, **out)
im = np.zeros((N, N, 4), 'f4') + 0.12
im[..., 3] = 1
im[drawn(L['uv'][use].astype('f8'), N)] = (0.75, 0.5, 0.35, 1)
for name, tone in (('shirt', 0.9), ('shorts', 0.4)):
    for q in np.unique(out[name + '_part']):
        im[drawn(out[name + '_uv'][out[name + '_part'] == q], N)] = (0.9 - 0.1 * q, 0.3 + 0.1 * q, tone, 1)
b = bpy.data.images.new('l', N, N)
b.pixels.foreach_set(im.ravel())
b.filepath_raw = WORK + '/look/clothlay.png'
b.file_format = 'PNG'
b.save()
print(f'{time.time() - t0:.0f}s')
