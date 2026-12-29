"""Finishes the picture of the skin of Meshy's body. His colours are the ones that the user chose: the tone of
his skin, his dark lips and brows. The sharper picture that was made after it is lighter and more orange, and
gives only what is fine: pores, single hairs of stubble and brows, creases, and how much darker than his skin
his lips are. Its alpha tells bare skin (1) from cloth (0).

Reads baked.npy (the user's colours), baked8.npy (the sharp ones), rig.npz, layout.npz, texels.npz and meshy.npz,
writes painted.npz and alpha.npy.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import show
from places import WORK

t0 = time.time()
# What is smaller than this, in metres, comes from the sharp picture.
FINE = 0.004
# How much darker or lighter than its surroundings the sharp picture may make a place.
MOST = (0.3, 2.2)
lin = lambda c: np.where(c <= 0.04045, c / 12.92, ((np.maximum(c, 0) + 0.055) / 1.055) ** 2.4).astype('f4')
srgb = lambda c: np.where(c <= 0.0031308, c * 12.92, 1.055 * np.maximum(c, 1e-09) ** (1 / 2.4) - 0.055).astype('f4')
R = np.load(WORK + '/rig.npz')
L = np.load(WORK + '/layout.npz')
who, shares = (lambda X: (X['who'], X['bary'].astype('f4')))(np.load(WORK + '/texels.npz'))
v, t, lab = (R['posed'].astype('f8'), R['t'], R['lab'])
part, uv = (L['part'], L['uv'].astype('f8'))
names = [str(x) for x in L['names']]
SIDE = who.shape[0]
user = lin(np.load(WORK + '/baked.npy') / np.float32(255))
sharp = lin(np.load(WORK + '/baked8.npy') / np.float32(255))


def spread(a, reach):
    """The mean around every pixel, as far as `reach` pixels to each side, three times over: nearly a bell."""
    for _ in range(3):
        for axis in (0, 1):
            wide = [(0, 0)] * a.ndim
            wide[axis] = (reach + 1, reach)
            sums = np.cumsum(np.pad(a, wide), axis, dtype='f8')
            a = (np.take(sums, np.arange(2 * reach + 1, sums.shape[axis]), axis) - np.take(sums, np.arange(0, sums.shape[axis] - 2 * reach - 1), axis)).astype('f4')
    return a


# Piece by piece, so that no piece takes colours from the one that lies beside it in the picture.
area = lambda p: np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1) / 2
flat = lambda p: np.abs((p[:, 1, 0] - p[:, 0, 0]) * (p[:, 2, 1] - p[:, 0, 1]) - (p[:, 1, 1] - p[:, 0, 1]) * (p[:, 2, 0] - p[:, 0, 0])) / 2
piece = np.where(who >= 0, part[np.maximum(who, 0)], 0)
out = user.copy()
for number in np.unique(part[part > 0]):
    rows, columns = np.nonzero(piece == number)
    if not len(rows):
        continue
    its = part == number
    per_metre = SIDE * np.sqrt(flat(uv[its]).sum() / area(v[t[its]]).sum())
    reach = max(int(round(FINE * per_metre)), 1)
    box = (slice(max(rows.min() - reach, 0), rows.max() + reach + 1), slice(max(columns.min() - reach, 0), columns.max() + reach + 1))
    here = (piece[box] == number).astype('f4')[..., None]
    share = np.maximum(spread(here, reach), 1e-4)
    around = lambda a: spread(a[box] * here, reach) / share
    calm = around(sharp)
    fine = np.clip(sharp[box] / np.maximum(calm, 1e-4), *MOST)
    if names[number] == 'face':
        evened = np.zeros_like(sharp)
        evened[box] = calm
    out[box] = np.where(here > 0, around(user) * fine, out[box])
    if 'hand' in names[number] or 'palm' in names[number]:
        # Between his fingers Meshy's picture is grey, where nobody could see: there he gets the skin from beside it.
        now = out[box]
        most = now.max(2)
        pale = (most - now.min(2)) / np.maximum(most, 1e-4)
        dull = (here[..., 0] > 0) & (pale < 0.5 * np.median(pale[here[..., 0] > 0]))
        good = here * ~dull[..., None]
        out[box] = np.where(dull[..., None], spread(now * good, 3 * reach) / np.maximum(spread(good, 3 * reach), 1e-4), now)
    print(f'{names[number]:14s} {per_metre / 1000:.2f} pixels a millimetre, the fine {reach} pixels wide', f'{time.time() - t0:.0f}s', flush=True)

# His lips. The user's picture has them in the colour of his skin; the sharp one has them darker, with their own
# uneven outline, darkest where they meet and lighter in the middle of the lower one. From that one comes how
# much darker than the skin beside them each place is, but only four fifths of it, and a touch more of a red brown.
lips = np.load(WORK + '/meshy.npz')['lips']
far = np.hypot((v[:, 0] - lips[0]) / 0.031, (v[:, 2] - lips[2]) / np.where(v[:, 2] > lips[2], 0.0095, 0.0125))
rows, columns = np.nonzero(who >= 0)
around_lips = (far[t[who[rows, columns]]] * shares[rows, columns]).sum(1)
near = (around_lips < 2.0) & (v[t[who[rows, columns]], 1] < lips[1] + 0.02).all(1)
r, c = rows[near], columns[near]
shade = evened[r, c] @ np.array([0.3, 0.59, 0.11], 'f4')
on = np.clip((1.15 - around_lips[near]) / 0.3, 0, 1)
deeper = 1 - 0.80 * np.clip(1 - shade / np.median(shade[around_lips[near] > 1.3]), 0, 0.6) * on * on * (3 - 2 * on)
out[r, c] *= np.stack([deeper, deeper ** 1.25, deeper ** 1.25], 1)
print('his lips are darker than the skin beside them by', np.round(1 - np.median(deeper[on > 0.9]), 3), f'{time.time() - t0:.0f}s')

# The depth of his face. Meshy's picture has one even tone from his forehead down to his chest. A real face is
# a little darker than the chest, darker and redder in its hollows (the sockets of the eyes, beside the nose,
# around the nostrils, below the lower lip, below the jaw), and redder at the cheeks, the nose and the ears.
def depth():
    """By how much each corner of his skin gets darker or redder, for red, green and blue."""
    marks = np.load(WORK + '/meshy.npz')
    eyes, nose, ears = marks['eyes'], marks['nose'], marks['ears']
    flat = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
    facing = np.stack([sum(np.bincount(t[:, k], flat[:, i], len(v)) for k in range(3)) for i in range(3)], 1)
    size = np.linalg.norm(facing, axis=1)
    facing /= np.maximum(size[:, None], 1e-12)
    head = np.nonzero((v[:, 2] > 1.44) & (lab != 2))[0]
    P, N = v[head], facing[head]

    def stands(wide):
        """How far each place stands out from the skin around it; in a hollow it is less than 0."""
        out = np.empty(len(P))
        for i in range(0, len(P), 256):
            far = ((P[i:i + 256, None] - P[None]) ** 2).sum(2)
            weight = size[head] * np.exp(-far / (2 * wide ** 2))
            out[i:i + 256] = ((P[i:i + 256] - weight @ P / weight.sum(1)[:, None]) * N[i:i + 256]).sum(1)
        return out

    hollow = 0.5 * np.clip(-stands(0.006) / 0.001, 0, 1) + 0.5 * np.clip(-stands(0.014) / 0.003, 0, 1)
    middle = eyes[:, 0].mean()
    cheeks = [np.array([middle + way * 0.042, nose[1] + 0.028, (nose[2] + lips[2]) / 2 + 0.012]) for way in (1, -1)]
    blush = np.max([
        *(0.9 * np.exp(-((P - at) ** 2).sum(1) / 0.024 ** 2) for at in cheeks), 0.8 * np.exp(-((P - nose - [0, 0.004, 0]) ** 2).sum(1) / 0.014 ** 2),
        *(np.exp(-((P - at) ** 2).sum(1) / 0.028 ** 2) for at in ears), 0.4 * np.exp(-((P - lips) ** 2).sum(1) / 0.03 ** 2),
    ], 0)
    tone = np.array([0.95, 0.91, 0.89]) * (1 - hollow[:, None] * np.array([0.26, 0.31, 0.34])) * (1 + blush[:, None] * np.array([0.06, -0.04, -0.07]))
    # down the neck it goes over into the tone of the chest
    here = np.clip((P[:, 2] - 1.47) / 0.06, 0, 1)
    out = np.ones((len(v), 3))
    out[head] = 1 + (here * here * (3 - 2 * here))[:, None] * (tone - 1)
    return out.astype('f4')


deep = depth()
out[rows, columns] *= (deep[t[who[rows, columns]]] * shares[rows, columns][..., None]).sum(1)
print('his face has depth', f'{time.time() - t0:.0f}s')

# Alpha: bare skin is 1, his briefs are 0.
cloth = (lab[t] == 1).sum(1) >= 2
alpha = np.ones(who.shape, 'f4')
alpha[(who >= 0) & cloth[np.maximum(who, 0)]] = 0
np.savez(WORK + '/painted.npz', rgb=(srgb(out) * 255 + 0.5).clip(0, 255).astype('u1'))
np.save(WORK + '/alpha.npy', alpha)
print('painted', f'{time.time() - t0:.0f}s')

if os.environ.get('PLAYER_LOOK'):
    use = part > 0
    for name, colours in (('user', user), ('sharp', sharp), ('own', out)):
        s = show.Studio()
        image = bpy.data.images.new(name, SIDE, SIDE, alpha=False)
        pixels = np.ones((SIDE, SIDE, 4), 'f4')
        pixels[..., :3] = srgb(colours)
        image.pixels.foreach_set(pixels.ravel())
        s.mesh(v, t[use], image=image, uv=uv[use])
        s.shoot('skin-' + name, ['face', 'face34', 'torso', 'handLb'])
