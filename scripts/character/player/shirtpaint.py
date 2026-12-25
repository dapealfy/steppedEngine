"""Puts the blue shirt into the picture of the skin and sews its buttons on. It is plain light blue cotton: all
that is painted are its seams, the edges of the pocket and of the strip with the buttons, and the soft
creases of a shirt that lay folded. Its colours stand here.

Reads fit.npz of the shirt, clothlay.npz, and painted_dressed.npz, alpha_dressed.npy and bands.npz of the
folder where he has the other shirt on. Writes painted_dressed.npz, alpha_dressed.npy and bands.npz.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import show
from places import FIRST, WORK

t0 = time.time()
N = 4096
# As the folded one on Pak Gede's bed.
COTTON, PEARL, THREAD = [np.array(it) / 255 for it in ((150, 186, 216), (236, 238, 236), (176, 205, 228))]
# One unit of the model in millimetres, and where in it the seams run: the hem, the end of a sleeve and the way
# out of it, the edge of the strip with the buttons, the corners of the pocket, and the buttons.
MM = 860.0
HEM, SLEEVE, OUT = -0.331, np.array([0.394, 0.0, 0.068]), np.array([0.52, 0.0, -0.854])
STRIP = -0.021
POCKET = [(0.078, 0.216), (0.226, 0.200), (0.216, 0.062), (0.200, 0.046), (0.086, 0.052), (0.066, 0.070)]
BUTTONS = [(-0.002, z) for z in (0.258, 0.160, 0.062, -0.036, -0.134, -0.232)]
lin = lambda c: np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
srgb = lambda c: np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-9) ** (1 / 2.4) - 0.055)
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)
bell = lambda d, wide: np.exp(-0.5 * (d / wide) ** 2)
F = np.load(f'{WORK}/clothes/shirt/fit.npz')
lay = np.load(f'{WORK}/clothlay.npz')
v, t, n, flat, high = F['v'].astype('f8'), F['t'], F['n'].astype('f8'), F['flat'], F['high']
outer = F['like'][:, 0] == 3 * np.arange(len(t))
T, uv, piece = t[outer], lay['shirt_uv'][outer] * N, F['piece'][outer]

# How deep each place lies between folds, from how the cloth bends there.
E = np.unique(np.sort(np.concatenate([T[:, [0, 1]], T[:, [1, 2]], T[:, [2, 0]]]), 1), axis=0)
dg = np.maximum(np.bincount(E.ravel(), minlength=len(v)), 1)
around = lambda x: (np.bincount(E[:, 0], x[E[:, 1]], len(v)) + np.bincount(E[:, 1], x[E[:, 0]], len(v))) / dg
p = v.copy()
for _ in range(6):
    p = 0.5 * p + 0.5 * np.stack([around(p[:, c]) for c in range(3)], 1)
deep = ((p - v) * n).sum(1) * 1000
for _ in range(2):
    deep = 0.5 * deep + 0.5 * around(deep)


def drawn():
    """For every pixel that the shirt touches its triangle and where in it that is."""
    lo = np.floor(uv.min(1) - 1).astype(int)
    size = (np.ceil(uv.max(1) + 1).astype(int) - lo).max(1)
    out = []
    for q in (4, 8, 12, 16, 24, 32, 48, 64, 96, 160, 256):
        those = np.nonzero((size <= q) & (size > ({4: 0, 8: 4, 12: 8, 16: 12, 24: 16, 32: 24, 48: 32, 64: 48, 96: 64, 160: 96, 256: 160}[q])))[0]
        for some in np.array_split(those, max(1, len(those) * q * q // 4000000)):
            if not len(some):
                continue
            y, x = np.meshgrid(np.arange(q), np.arange(q), indexing='ij')
            x, y = lo[some, 0][:, None] + x.ravel()[None], lo[some, 1][:, None] + y.ravel()[None]
            a, b, c = uv[some].transpose(1, 0, 2)
            area = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
            area = np.where(np.abs(area) < 1e-9, 1e-9, area)[:, None]
            px, py = x + 0.5, y + 0.5
            w1 = ((px - a[:, :1]) * (c[:, 1:] - a[:, 1:]) - (py - a[:, 1:]) * (c[:, :1] - a[:, :1])) / area
            w2 = ((b[:, :1] - a[:, :1]) * (py - a[:, 1:]) - (b[:, 1:] - a[:, 1:]) * (px - a[:, :1])) / area
            w0 = 1 - w1 - w2
            m = (np.minimum(np.minimum(w0, w1), w2) > -0.02) & (x >= 0) & (y >= 0) & (x < N) & (y < N)
            f = np.broadcast_to(some[:, None], x.shape)[m]
            out.append((y[m], x[m], f, np.stack([w0[m], w1[m], w2[m]], 1).astype('f4')))
    return [np.concatenate(it) for it in zip(*out)]


Y, X, f, w = drawn()
_, one = np.unique(Y.astype('i8') * N + X, return_index=True)
Y, X, f, w = Y[one], X[one], f[one], w[one]
at = lambda a: (a[T[f]] * (w[..., None] if a.ndim > 1 else w)).sum(1)
x, y, z = at(flat).T
front, sleeve = np.isin(piece[f], (1, 2)), np.isin(piece[f], (4, 5))
print('pixels', len(f), f'{time.time() - t0:.0f}s')
rng = np.random.default_rng(4)
grid = rng.standard_normal((64, 64, 3))


def noise(a, b, wide, kind=0):
    """Something that goes up and down over so many millimetres."""
    a, b = a * MM / wide + 7.3 * kind, b * MM / wide + 3.1 * kind
    i, j = np.floor(a).astype(int), np.floor(b).astype(int)
    s, r = a - i, b - j
    s, r = s * s * (3 - 2 * s), r * r * (3 - 2 * r)
    g = lambda i, j: grid[i % 64, j % 64, kind % 3]
    return (g(i, j) * (1 - s) + g(i + 1, j) * s) * (1 - r) + (g(i, j + 1) * (1 - s) + g(i + 1, j + 1) * s) * r


light = np.ones(len(f))
thread = np.zeros(len(f))


def seam(d, along, some, stitched=None):
    """Two pieces sewn together: a groove, in which the cloth gathers a little. `d` and `along` in mm."""
    global light
    gathers = noise(along / MM, d * 0 + 0.3, 9.0, 1) * bell(d, 5.0)
    light = np.where(some, light * (1 - 0.20 * bell(d, 0.9)) * (1 + 0.030 * gathers) * (1 - 0.05 * bell(d, 4.0)), light)
    if stitched is not None:
        stitches(d - stitched, along, some)


def stitches(d, along, some):
    """A row of stitches of 2.5 mm each, which press into the cloth."""
    global light, thread
    dash = np.clip(1.6 * np.cos(along * 2 * np.pi / 2.5) + 1.2, 0, 1)
    pulls = noise(along / MM, d * 0 + 0.7, 7.0, 2)
    light = np.where(some, light * (1 - 0.10 * bell(d, 1.5)) * (1 + 0.025 * pulls * bell(d, 5.0)), light)
    thread = np.where(some, np.maximum(thread, bell(d, 0.55) * dash * 0.8), thread)


def outline(points, a, b):
    """How far places are from the lines between some points, and how far along them."""
    best, along, start = np.full(len(a), 1e9), np.zeros(len(a)), 0.0
    for (ax, ay), (bx, by) in zip(points, points[1:]):
        long = np.hypot(bx - ax, by - ay)
        s = np.clip(((a - ax) * (bx - ax) + (b - ay) * (by - ay)) / long**2, 0, 1)
        d = np.hypot(a - ax - s * (bx - ax), b - ay - s * (by - ay))
        along = np.where(d < best, start + s * long, along)
        best = np.minimum(best, d)
        start += long
    return best * MM, along * MM


# It is a little uneven, as cotton is, and lies darker between folds.
light *= 1 + 0.012 * noise(x + 0.4 * y, z, 14.0) + 0.012 * noise(x - 0.3 * y, z, 60.0, 1)
light *= 1 - np.clip(at(deep) * 0.055, -0.03, 0.13)
# Its seams: armholes, sides, the yoke over the shoulders, and all hems.
side = np.abs(x)
seam((side - 0.24 - 0.333 * (z - 0.11)) * MM * 0.95, z * MM, (z > 0.10) & (piece[f] != 6), stitched=-6.0)
seam(y * MM, z * MM, (side > 0.17) & (z < 0.12) & ~sleeve)
seam((z - 0.285) * MM, x * MM, piece[f] == 3, stitched=-5.0)
seam((y - 0.045) * MM, x * MM, (z > 0.27) & (side < 0.31) & np.isin(piece[f], (1, 2, 3)), stitched=-5.0)
stitches((z - HEM) * MM - 19, x * MM + y * MM, z < HEM + 0.05)
stitches(-((side - SLEEVE[0]) * OUT[0] + (z - SLEEVE[2]) * OUT[2]) * MM - 22, y * MM, sleeve)
# The strip with the buttons.
strip = front & (z < 0.27)
light = np.where(strip, light * (1 - 0.22 * bell((x - STRIP) * MM + 1.2, 1.3)), light)
stitches((x - STRIP) * MM - 5, z * MM, strip)
stitches((x - STRIP) * MM - 34, z * MM, front & (z < 0.36))
# The pocket: its edges are sewn on, and its upper one is folded over.
some = piece[f] == 2
d, along = outline(POCKET[1:] + POCKET[:1], x, z)
light = np.where(some, light * (1 - 0.16 * bell(d, 1.0)), light)
inner = np.ones(len(f), bool)
for (ax, ay), (bx, by) in zip(POCKET, POCKET[1:] + POCKET[:1]):
    inner &= (bx - ax) * (z - ay) - (by - ay) * (x - ax) < 0
stitches(d - 3.5, along, some & inner)
d, along = outline(POCKET[:2], x, z)
light = np.where(some, light * (1 - 0.22 * bell(d, 1.1)), light)
stitches(d - 24, along, some & inner)
# Where it was folded: twice from the sides, and across.
for number, (d, along, some) in enumerate((
    ((side - 0.142) * MM, z, ~sleeve & (z < 0.31)), ((z - 0.105) * MM, x, ~sleeve & (side < 0.25)), ((z + 0.120) * MM, x, ~sleeve & (side < 0.25))
)):
    d = d + 1.6 * noise(along, y * 0 + number, 40.0, number)
    strong = np.clip(0.75 + 0.45 * noise(along, np.sign(x) * np.sign(y) * 0.2 + number, 55.0, number + 1), 0.15, 1.2)
    fold = 0.055 * bell(d, 1.2) + 0.045 * (d / 4.0) * bell(d, 4.0) - 0.035 * bell(np.abs(d) - 6.0, 3.0)
    light = np.where(some, light * (1 + fold * strong), light)

c = lin(COTTON)[None] * light[:, None]
c = c * (1 - 0.55 * thread[:, None]) + lin(THREAD)[None] * light[:, None] * 0.55 * thread[:, None]
print('brightness 1/5/50/95/99 %', np.percentile(light, [1, 5, 50, 95, 99]).round(3))
rgb = np.load(f'{FIRST}/painted_dressed.npz')['rgb'].astype('f4')
al = np.load(f'{FIRST}/alpha_dressed.npy').astype('f4')


def fill(Y, X, colours, wide):
    """Puts pixels into the picture, and lets them run over their edge a little way."""
    q, full = np.zeros((N, N, 3), 'f4'), np.zeros((N, N), bool)
    q[Y, X], full[Y, X] = srgb(colours) * 255, True
    for _ in range(wide):
        g = np.zeros_like(full)
        g[1:] |= full[:-1]
        g[:-1] |= full[1:]
        g[:, 1:] |= full[:, :-1]
        g[:, :-1] |= full[:, 1:]
        b, a = np.nonzero(g & ~full)
        s, m = np.zeros((len(b), 3), 'f4'), np.zeros(len(b), 'f4')
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                yy, xx = np.clip(b + dy, 0, N - 1), np.clip(a + dx, 0, N - 1)
                k = full[yy, xx]
                s += q[yy, xx] * k[:, None]
                m += k
        q[b, a] = s / m[:, None]
        full[b, a] = True
    rgb[full], al[full] = q[full], 0


# A free place for the picture of a button, 60 pixels wide.
used = np.zeros((N // 8, N // 8), bool)
L, H = np.load(f'{WORK}/layout.npz'), np.load(f'{WORK}/lids.npz')
for a in (L['uv'][(L['part'] > 0) & H['shown']], lay['shorts_uv'], lay['shirt_uv']):
    s, r = np.meshgrid(np.linspace(0, 1, 7), np.linspace(0, 1, 7))
    k = s + r <= 1.0001
    q = a[:, 0, None] * (1 - s[k] - r[k])[None, :, None] + a[:, 1, None] * s[k][None, :, None] + a[:, 2, None] * r[k][None, :, None]
    q = np.clip((q.reshape(-1, 2) * N / 8).astype(int), 0, N // 8 - 1)
    used[q[:, 1], q[:, 0]] = True
total = np.pad(used.astype(int), ((1, 0), (1, 0))).cumsum(0).cumsum(1)
W = 15
room = total[W:, W:] - total[:-W, W:] - total[W:, :-W] + total[:-W, :-W]
assert (room == 0).any(), 'no room for the button'
by, bx = np.argwhere(room == 0)[0] * 8 + W * 4
fill(Y, X, c, 14)
b, a = np.meshgrid(np.arange(-34, 35), np.arange(-34, 35), indexing='ij')
r = np.hypot(a, b) / 30.0
holes = np.minimum.reduce([np.hypot(a / 30.0 - s * 0.19, b / 30.0 - k * 0.19) for s in (-1, 1) for k in (-1, 1)])
shade = 1 - 0.10 * bell(r - 0.72, 0.05) - 0.10 * np.clip((r - 0.9) / 0.1, 0, 1)
pearl = lin(PEARL)[None, None] * shade[..., None]
sewn = np.clip(1 - np.abs(np.abs(a / 30.0) - np.abs(b / 30.0)) / 0.07, 0, 1) * (r < 0.27)
pearl = pearl * (1 - 0.75 * bell(holes, 0.055))[..., None]
pearl = pearl * (1 - sewn[..., None]) + lin(COTTON) * 0.9 * sewn[..., None]
fill((by + b).ravel(), (bx + a).ravel(), pearl.reshape(-1, 3), 2)
np.savez(f'{WORK}/painted_dressed.npz', rgb=(rgb + 0.5).clip(0, 255).astype('u1'))
np.save(f'{WORK}/alpha_dressed.npy', al)
print('painted', f'{time.time() - t0:.0f}s')

# The buttons: discs with a dent, 11.5 mm wide.
old = np.load(f'{FIRST}/bands.npz')
out = {it: old[it] for it in old.files if it.startswith('shorts')}
ROUND = 14
rings = [(5.4, -0.6), (5.75, 0.6), (5.5, 1.7), (4.6, 1.9), (3.6, 1.35)]
turn = np.arange(ROUND) * 2 * np.pi / ROUND
B = dict(v=[], t=[], uv=[], W=[])
ids = np.unique(T[np.isin(piece, (1, 2))])
ids = ids[flat[ids, 1] < 0]
for bx_, bz in BUTTONS:
    d = np.hypot(flat[ids, 0] - bx_, flat[ids, 2] - bz)
    g = bell(d, 0.006)[:, None]
    middle, up = (v[ids] * g).sum(0) / g.sum(), unit((n[ids] * g).sum(0))
    # it lies on whatever stands out most below it
    near = ids[d < 0.008]
    middle = middle + up * np.percentile(((v[near] - middle) * up).sum(1), 80)
    above = ids[np.abs(flat[ids, 2] - bz - 0.03) + np.abs(flat[ids, 0] - bx_) < 0.012]
    b = v[above].mean(0) - middle
    b = unit(b - up * (b @ up))
    a = np.cross(b, up)
    base = len(B['v'])
    for r, h in rings:
        for k in turn:
            B['v'].append(middle + (a * np.cos(k) * r + b * np.sin(k) * r + up * h) / 1000)
            B['uv'].append(((bx + np.cos(k) * r / 5.75 * 30 + 0.5) / N, (by + np.sin(k) * r / 5.75 * 30 + 0.5) / N))
    B['v'].append(middle + up * 1.25 / 1000)
    B['uv'].append(((bx + 0.5) / N, (by + 0.5) / N))
    for i in range(len(rings) - 1):
        for k in range(ROUND):
            q = (k + 1) % ROUND
            p0, p1, p2, p3 = (base + i * ROUND + k, base + i * ROUND + q, base + (i + 1) * ROUND + q, base + (i + 1) * ROUND + k)
            B['t'] += [[p0, p1, p2], [p0, p2, p3]]
    last = base + (len(rings) - 1) * ROUND
    B['t'] += [[last + k, last + (k + 1) % ROUND, base + len(rings) * ROUND] for k in range(ROUND)]
    ww = (F['W'][ids] * g).sum(0) / g.sum()
    B['W'] += [ww] * (len(rings) * ROUND + 1)
bv, bt = np.array(B['v']), np.array(B['t'])
fn = np.cross(bv[bt[:, 1]] - bv[bt[:, 0]], bv[bt[:, 2]] - bv[bt[:, 0]])
bn = unit(np.stack([sum(np.bincount(bt[:, a], fn[:, c], len(bv)) for a in range(3)) for c in range(3)], 1))
W_ = np.array(B['W'], 'f8')
W_ = np.maximum(W_ - (-np.sort(-W_, 1)[:, 4:5]), 0)
out |= dict(
    shirt_v=bv, shirt_n=bn, shirt_t=bt, shirt_uv=np.array(B['uv'])[bt], shirt_W=W_ / W_.sum(1, keepdims=True),
    shirt_keep=np.ones(len(t), bool), shirt_under=v
)
np.savez(f'{WORK}/bands.npz', **out)
s = show.Studio()
im = np.concatenate([(rgb[::2, ::2] / 255).clip(0, 1), np.ones((N // 2, N // 2, 1))], 2).astype('f4')
picture = bpy.data.images.new('picture', N // 2, N // 2)
picture.pixels.foreach_set(im.ravel())
s.mesh(v, t, image=picture, uv=lay['shirt_uv'])
s.mesh(bv, bt, image=picture, uv=out['shirt_uv'])
M, size = (0, 0, 1.18), (900, 1000)
s.shoot('painted', [('a', (0, -1, 0), M, 0.8, size), ('b', (0, 1, 0), M, 0.8, size), ('c', (1, 0, 0), M, 0.8, size), ('d', (0.3, -1, 0.1), (0.03, 0, 1.3), 0.36, size)])
print(f'{time.time() - t0:.0f}s')
