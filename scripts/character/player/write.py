"""Puts everything together: the character as the file that prepare-assets reads.

    write.py -- FILE.glb

Reads what whole.py puts together, rig_wide.npz, laid_fine.npz, shade.npz, strands.npz, painted_dressed.npz
and alpha_dressed.npy.
"""

import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [HERE, os.path.dirname(HERE)]

import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

from glb import Glb
from hairline import THINS_OUT, edge, soft
from places import BODY, WORK
from whole import F, K, L, M, SHAPES, SHIFT, W, clothes, colour, eyes, luv, moves, mouth, near, part, t, v, whole, wpart

t0 = time.time()
lin = lambda c: np.where(c <= 0.04045, c / 12.92, ((np.maximum(c, 0) + 0.055) / 1.055) ** 2.4).astype('f4')
srgb = lambda c: np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-09) ** (1 / 2.4) - 0.055).astype('f4')
to = sys.argv[-1]
R = np.load(WORK + '/rig_wide.npz')
light = np.load(WORK + '/shade.npz')
names = [str(x) for x in K['names']]
ix = {n: i for i, n in enumerate(names)}
turned = lambda p: np.stack([p[:, 0], p[:, 2], -p[:, 1]], 1).astype('f4')


def settled(W):
    j = np.argsort(-W, 1)[:, :4]
    w = np.take_along_axis(W, j, 1)
    w /= np.maximum(w.sum(1, keepdims=True), 1e-09)
    j[w <= 0] = 0
    return (j.astype('u1'), w.astype('f4'))


print('triangles of skin and hair', len(whole), 'shown', len(t))


# The picture, from 4096 to 2048 pixels.
a = lin(np.arange(256) / 255.0)[np.load(WORK + '/painted_dressed.npz')['rgb']]
al = np.load(WORK + '/alpha_dressed.npy')
half = lambda q: (q[::2, ::2] + q[1::2, ::2] + q[::2, 1::2] + q[1::2, 1::2]) / 4
rgb, al = (srgb(half(a)), half(al))
empty = rgb.max(2) < 0.02
med = np.median(rgb[~empty][::7], 0)
rgb[empty] = med
bpy.ops.wm.read_factory_settings(use_empty=True)
img = bpy.data.images.new('skin', rgb.shape[1], rgb.shape[0], alpha=True)
img.alpha_mode = 'CHANNEL_PACKED'
q = np.concatenate([rgb, al[..., None]], 2).astype('f4')
img.pixels.foreach_set(q.ravel())
img.file_format = 'PNG'
img.filepath_raw = WORK + '/skin.png'
img.save()
print('picture', f'{time.time() - t0:.0f}s', flush=True)
g = Glb()
g.json['images'] = [
    dict(name='skin', mimeType='image/png', bufferView=g.view(open(WORK + '/skin.png', 'rb').read()))
]
g.json['textures'] = [dict(source=0)]
primitives = []
J, WW = settled(W)
total = 0


def put(kind, tint, rough, V, N, uv, op, j, w, I, picture=None, mode=4, wet=None, thin=None, face=None):
    """A part of him. `face` is how its corners go along with each thing that the face can do: how far, how the
    normals change, and how much more open to the light they get."""
    global total
    N = N / np.maximum(np.linalg.norm(N, axis=1, keepdims=True), 1e-09)
    # how open it is to the light, how wet, and how much light gets through from behind
    shade = np.ones((len(V), 4), 'f4')
    for channel, it in enumerate((op, wet, thin)):
        shade[:, channel] = 0 if it is None else it
    at = dict(
        POSITION=g.add(turned(V), 34962), NORMAL=g.add(turned(N), 34962), TEXCOORD_0=g.add(uv.astype('f4'), 34962),
        COLOR_0=g.add(shade, 34962), JOINTS_0=g.add(j.astype('u1'), 34962), WEIGHTS_0=g.add(w.astype('f4'), 34962)
    )
    one = dict(attributes=at, indices=g.add(I.astype('I').ravel(), 34963), material=g.material(kind, tint, rough, picture), mode=mode)
    if face is not None:
        far, bent, open_ = face
        one['targets'] = [
            dict(POSITION=g.add_few(turned(far[i])), NORMAL=g.add_few(turned(bent[i])), TANGENT=g.add_few(np.repeat(open_[i][:, None], 3, 1)))
            for i in range(len(SHAPES))
        ]
    primitives.append(one)
    total += len(I) if mode == 4 else 0
    print(f"{kind}: {len(I)} {('triangles' if mode == 4 else 'pieces')}, {len(V)} corners")


# skin, cloth and hair each face their own way where they meet
kind_of = lambda p: np.where(
    p == 0, 2, np.isin(p, [i for i, x in enumerate(L['names']) if str(x).startswith('boxers')]).astype(int)
)
wk, kinds = kind_of(wpart), kind_of(part)
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


def facing(p, triangles):
    """The normals of corners, not yet of any length."""
    flat = np.cross(p[triangles[:, 1]] - p[triangles[:, 0]], p[triangles[:, 2]] - p[triangles[:, 0]])
    return np.stack([sum(np.bincount(triangles[:, a], flat[:, c], len(p)) for a in range(3)) for c in range(3)], 1)


def evened(n, places, triangles):
    """Normals that are evened out around his eyes, where the folds of the lids are as fine as the triangles."""
    apart = np.minimum(*(np.linalg.norm(places - c, axis=1) for _, _, c, _ in eyes))
    share = 0.7 * np.clip((0.026 - apart) / 0.007, 0, 1)
    triangles = triangles[(share > 0)[triangles].any(1)]
    a, b = np.concatenate([triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]]]).T
    for _ in range(2):
        around = np.stack([np.bincount(a, n[b, c], len(n)) + np.bincount(b, n[a, c], len(n)) for c in range(3)], 1)
        n = unit(n + share[:, None] * (unit(around) - n))
    return n


own = np.stack([facing(v, whole[wk == k]) for k in range(3)])
# at rest the lips are one, as they were before the cut
upper, lower = M['upper'], M['lower']
own[0][upper] += np.where((upper != lower)[:, None], own[0][lower], 0)
own[0][lower] = own[0][upper]
own = unit(own)
own[0] = evened(own[0], v, whole[wk == 0])
# Where his hair gets thinner towards its edge the skin goes on below it, unless a curl stands out there.
deep, beside = edge(v, whole, wpart == 0)
met = np.nonzero((np.abs(own[0]).sum(1) > 0) & (np.abs(own[2]).sum(1) > 0) & (beside > 0))[0]
flat = beside[met] * soft(0.85, 0.95, (own[0][met] * own[2][met]).sum(1))
between = unit(own[0][met] + own[2][met])
for k in (0, 2):
    own[k][met] = unit(own[k][met] + flat[:, None] * (between - own[k][met]))


def amounts(name):
    """What the face does for one of its shapes: `glide` is the other half of `shut`."""
    return np.array([1.0 if it == name or (it == 'glide' and name == 'shut') else 0.0 for it in SHAPES])


far = np.zeros((len(SHAPES), len(v), 3), 'f4')
bent, more = np.zeros_like(far), np.zeros((len(SHAPES), len(v)), 'f4')
far[:, near] = moves
more[:, near] = light['more']
around = whole[(wk == 0) & np.isin(whole, near).any(1)]
at_rest = evened(unit(facing(v, around)), v, around)
at_rest[upper] = at_rest[lower] = own[0][upper]
for i, name in enumerate(SHAPES):
    if name != 'glide':
        now = evened(unit(facing(v + np.tensordot(amounts(name), far, 1), around)), v, around)
        bent[i, near] = (now - at_rest)[near]

skin = np.nonzero(part > 0)[0]
loops = t[skin].ravel()
lk = np.repeat(kinds[skin], 3)
uv = luv[skin].reshape(-1, 2)
key = np.concatenate([loops[:, None], np.round(uv * 65536).astype('i4'), lk[:, None]], 1)
_, first, index = np.unique(key, axis=0, return_index=True, return_inverse=True)
at = loops[first]
put(
    'skin', (1, 1, 1), 0.55, v[at], own[lk[first], at], np.stack([uv[first][:, 0], 1 - uv[first][:, 1]], 1),
    light['skin'][at], J[at], WW[at], index.reshape(-1, 3), 0, wet=F['wet'][at], thin=light['thin'][at],
    face=(far[:, at], bent[:, at], more[:, at])
)
hair = t[part == 0]
ids = np.unique(hair)
w_ = np.zeros(len(v), 'i4')
w_[ids] = np.arange(len(ids))
lum = lin(colour / 255.0) @ np.array([0.2126, 0.7152, 0.0722])
b = np.clip((srgb(lum) - 0.08) / 0.42, 0, 1)
print('brightness of the hair', np.percentile(b[ids], [1, 10, 50, 90, 99]).round(2))
# Near its edge it is as bright as what is painted on the skin beyond.
b += (0.30 - b) * beside * (1 - soft(0.004, 0.013, deep))
thin = np.clip(0.5 - deep / THINS_OUT, 0, 1) * beside
put(
    'hair', (0.014, 0.011, 0.011), 0.5, v[ids], own[2, ids], np.stack([b[ids], thin[ids]], 1),
    light['skin'][ids], J[ids], WW[ids], w_[hair]
)
hj = np.zeros((1, 4), 'u1')
hj[0, 0] = ix['Head']
hw = np.array([[1, 0, 0, 0]], 'f4')
on_head = lambda count: (np.repeat(hj, count, 0), np.repeat(hw, count, 0))


def from_lids(p, side, c, r):
    """How far below the upper and above the lower lid places on an eye are, as people.wgsl reads it."""
    across, low, high = F[side + '_lines']
    x, angle = p[:, 0] - c[0], np.arctan2(p[:, 2] - c[2], c[1] - p[:, 1])
    far = np.stack([np.interp(x, across, high) - angle, angle - np.interp(x, across, low)]) * r / 0.001
    return np.clip((far + 2) / 12, 0, 1)


for i, (ev, et, c, r) in enumerate(eyes):
    et = et[(ev[:, 1] - c[1] < 0.004)[et].any(1)]
    u = np.unique(et)
    w_ = np.zeros(len(ev), 'i4')
    w_[u] = np.arange(len(u))
    nowhere = np.zeros((len(SHAPES), len(u), 3))
    below, above = from_lids(ev[u], 'LR'[i], c, r)
    put(
        'eye', (0.8, 0.8, 0.8), 0.1, ev[u], ev[u] - c, 0.5 + 0.5 * ((ev[u] - c) / r)[:, [0, 2]], light[f'other{i}'][u],
        *on_head(len(u)), w_[et], wet=below, thin=above, face=(nowhere, nowhere, light[f'other{i}_more'][:, u])
    )

# The inside of his mouth. Its lips have the colours of the skin where they begin, all the rest is red or white.
TONES = {'gum': 0.35, 'tongue': 0.75, 'hollow': 0.0}
where = np.full((len(v), 2), np.nan)
where[t[skin].ravel()] = luv[skin].reshape(-1, 2)


def out_of_him(p, triangles):
    """Normals, which look out of his mouth where many corners meet in one place."""
    n = facing(p, triangles)
    n[np.linalg.norm(n, axis=1) < 1e-14] = (0, -1, 0)
    return unit(n)


def in_cheeks(p, deep, open_):
    """How light the insides of his lips and cheeks are when his mouth is open, further in with the light that
    goes back and forth in there. The shader adds that to everything else in the mouth."""
    bounces = np.sqrt(np.clip(1.4 * open_ + 0.22, 0, 1)) * (0.2 + 0.84 * np.exp(-np.maximum(p[:, 1] + 0.120, 0) / 0.026))
    return open_ + (bounces - open_) * deep


for i, (name, p, T, ways) in enumerate(mouth):
    n = out_of_him(p, T)
    changed = np.stack([out_of_him(p + np.tensordot(amounts(it), ways, 1), T) - n for it in SHAPES])
    changed[SHAPES.index('glide')] = 0
    lips = name.endswith('lip')
    tone = np.tile([TONES.get(name, 0.0), 0.0], (len(p), 1))
    if lips:
        edge = where[lower if name.startswith('lower') else upper]
        tone = np.tile(np.stack([edge[:, 0], 1 - edge[:, 1]], 1), (len(p) // len(edge), 1))
    kind = 'skin' if lips else 'teeth' if name == 'teeth' else 'mouth'
    shut_, more = light[f'other{2 + i}'], light[f'other{2 + i}_more'].copy()
    if lips:
        more[SHAPES.index('open')] = in_cheeks(p, M[f'part{i}_own'], shut_ + more[SHAPES.index('open')]) - shut_
    put(
        kind, (0.6, 0.5, 0.4), 0.3, p, n, tone, shut_, *on_head(len(p)), T, 0 if lips else None,
        wet=np.ones(len(p)), face=(ways, changed, more)
    )


def corners(T, uv):
    """Corners that differ in their place in the picture become two."""
    l = T.ravel()
    u = uv.reshape(-1, 2)
    key = np.concatenate([l[:, None], np.round(u * 65536).astype('i4')], 1)
    _, first, index = np.unique(key, axis=0, return_index=True, return_inverse=True)
    return (l[first], u[first], index.reshape(-1, 3))


for i, c in enumerate(clothes):
    op = light[f'cloth{i}']
    cj, cw = settled(c['W'].astype('f8'))
    if c['kind'] == 'skin':
        at, u, I = corners(c['t'], c['uv'])
        put(
            'skin', (1, 1, 1), 0.55, c['v'][at], c['n'][at], np.stack([u[:, 0], 1 - u[:, 1]], 1), op[at], cj[at],
            cw[at], I, 0
        )
    else:
        for kind, m in (('leather', ~c['sole']), ('rubber', c['sole'])):
            ids = np.unique(c['t'][m])
            w_ = np.zeros(len(c['v']), 'i4')
            w_[ids] = np.arange(len(ids))
            put(
                kind, (0.7, 0.7, 0.69), 0.5, c['v'][ids], c['n'][ids], np.zeros((len(ids), 2)), op[ids], cj[ids],
                cw[ids], w_[c['t'][m]]
            )


def put_hairs(kind, hairs, radii, op, ways=None):
    """Hairs as lines, which are as long as the lists in `hairs`. `ways` are how they go along with the face."""
    q = np.concatenate(hairs)
    tangents = np.concatenate([np.gradient(it, axis=0) for it in hairs])
    along = np.concatenate([np.linspace(0, 1, len(it)) for it in hairs])
    ends = np.cumsum([len(it) for it in hairs]) - 1
    begins = np.setdiff1d(np.arange(len(q)), ends)
    face = None
    if ways is not None:
        far = np.concatenate(ways, 1)
        bent, at = np.zeros_like(far), 0
        for it, way in zip(hairs, ways):
            straight = unit(np.gradient(it, axis=0))
            for i, name in enumerate(SHAPES):
                if name != 'glide':
                    bent[i, at:at + len(it)] = unit(np.gradient(it + np.tensordot(amounts(name), way, 1), axis=0)) - straight
            at += len(it)
        face = (far, bent, np.zeros(far.shape[:2]))
    put(
        kind, (0.014, 0.011, 0.011), 0.5, q, tangents, np.stack([np.concatenate(radii) * 1000, along], 1), op,
        *on_head(len(q)), np.stack([begins, begins + 1], 1), mode=1, face=face
    )


# The old character's real hairs of beard and brows, where the fit takes them. Meshy's body has its own beard and
# brows in its picture, and they lie elsewhere: its hairs grow where they are painted, see below.
P = np.load(WORK + '/laid_fine.npz')['P'].astype('f8')
OV, OT = (K['body_v'].astype('f8'), K['body_t'])
old = OV[OT].mean(1)[:, 2] > 1.42
OT = OT[old]
tree = BVHTree.FromPolygons([Vector(p) for p in OV], OT.tolist())
drawn = t[part > 0]
new = BVHTree.FromPolygons([Vector(p) for p in v], drawn.tolist())


def frame(p):
    a, b, c = p
    x = b - a
    n = np.cross(x, c - a)
    n /= np.linalg.norm(n)
    x = x / np.linalg.norm(x)
    return np.stack([x, np.cross(n, x), n], 1)


def carried(place, triangle):
    """How a place on a triangle of the skin goes along with the face."""
    a, b, c = v[drawn[triangle]]
    s = np.linalg.lstsq(np.stack([b - a, c - a], 1), np.array(place) - a, rcond=None)[0]
    return np.tensordot(far[:, drawn[triangle]], np.array([1 - s.sum(), *s]), (1, 0))


for kind in () if BODY == 'meshy' else ('brows', 'beard'):
    p, r, st = (K[kind + '_p'].astype('f8'), K[kind + '_r'], K[kind + '_s'])
    roots = p[st[:-1]]
    hairs, radii, ways = [], [], []
    for h in range(len(st) - 1):
        q_, _, f, d = tree.find_nearest(Vector(roots[h]))
        A, B = (OV[OT[f]], P[OT[f]] - SHIFT)
        A2 = np.stack([A[1] - A[0], A[2] - A[0]], 1)
        s = np.linalg.lstsq(A2, np.array(q_) - A[0], rcond=None)[0]
        base = (1 - s.sum()) * B[0] + s[0] * B[1] + s[1] * B[2]
        Q = frame(B) @ frame(A).T
        on, nn, triangle, away = new.find_nearest(Vector(base), 0.02)
        if on is None or away > 0.006:
            continue
        hairs.append(np.array(on) - 0.0003 * np.array(nn) + (p[st[h]:st[h + 1]] - np.array(q_)) @ Q.T)
        radii.append(r[st[h]:st[h + 1]])
        ways.append(np.repeat(carried(on, triangle)[:, None], len(hairs[-1]), 1))
    print(kind, 'kept', round(len(hairs) / (len(st) - 1), 3))
    put_hairs(kind, hairs, radii, np.full(sum(map(len, hairs)), 0.85), ways)

if BODY == 'meshy':
    from ownhairs import grown

    for kind, (hairs, radii, stands) in grown(v, drawn, luv[part > 0], new).items():
        ways = [np.repeat(carried(on, triangle)[:, None], len(hair), 1) for hair, (on, triangle) in zip(hairs, stands)]
        print(kind, len(hairs), 'hairs of his own')
        put_hairs(kind, hairs, radii, np.full(sum(map(len, hairs)), 0.85), ways)

# His lashes are so few that they count as brows.
if len(F['lash_p']):
    st = F['lash_s'][1:-1]
    put_hairs(
        'brows', np.split(F['lash_p'], st), np.split(F['lash_r'], st), np.full(len(F['lash_p']), 0.7), np.split(F['lash_moves'], st, 1)
    )


# Hairs along the modelled curls.
H = np.load(WORK + '/strands.npz')
places, radii, open_, st = H['p'], H['r'], H['open'], H['s']
for kind, number in (('curls', 0), ('fade', 1)):
    those = np.nonzero(H['kind'] == number)[0]
    kept = np.concatenate([np.arange(st[h], st[h + 1]) for h in those])
    put_hairs(
        kind, [places[st[h]:st[h + 1]] for h in those], [radii[st[h]:st[h + 1]] for h in those],
        np.clip(open_[kept] * 1.15, 0.12, 1)
    )


# The bones: turned as before, the fingers a little further out.
rest = [Matrix([list(r) for r in m]) for m in K['rest']]
new = turned(R['rest'])
for m, p in zip(rest, new):
    m.translation = [float(x) for x in p]
par = [int(p) for p in K['parents']]
for n_, m, p in zip(names, rest, par):
    own = m if p < 0 else rest[p].inverted() @ m
    q = own.to_quaternion()
    g.json['nodes'].append(dict(name=n_, translation=list(own.to_translation()), rotation=[q.x, q.y, q.z, q.w]))
for i, p in enumerate(par):
    if p >= 0:
        g.json['nodes'][p].setdefault('children', []).append(i)
inv = [[x for row in m.inverted().transposed() for x in row] for m in rest]
g.json['skins'].append(
    dict(joints=list(range(len(inv))), inverseBindMatrices=g.add(np.array(inv, 'f')), skeleton=0)
)
g.json['meshes'].append(dict(name='kupang', primitives=primitives, extras=dict(targetNames=SHAPES)))
g.json['nodes'].append(dict(name='kupang', mesh=0, skin=0))
g.json['scenes'].append(dict(nodes=[0, len(inv)]))
g.write(to)
print(total, 'triangles in', to, f'{time.time() - t0:.0f}s')
