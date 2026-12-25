"""Everything that he is made of, as the last steps need it: his skin with the lips apart and the lids mended,
the inside of his mouth, his eyes and his clothes."""

import numpy as np

from places import WORK

K = np.load(WORK + '/old.npz')
M = np.load(WORK + '/mouth.npz')
F = np.load(WORK + '/face.npz')
H = np.load(WORK + '/lids.npz')
L = np.load(WORK + '/layout.npz')

# What his face can do, and which corners of the skin go along with it.
SHAPES = [str(it) for it in F['names']]
near, moves = F['near'], F['moves'].astype('f8')

# Eyes: his old ones, behind Tripo's lids. The place where each of them lies comes with it.
EYE = np.array([0.0352, -0.0415, 1.6355])
SHIFT = np.array([0.002, 0.057, 0.0])
eyes = []
for side, s in (('L', 1), ('R', -1)):
    ev = K[f'eye{side}_v'].astype('f8')
    c = (ev.min(0) + ev.max(0)) / 2
    at = EYE * [s, 1, 1] - SHIFT
    eyes.append((ev - c + at, K[f'eye{side}_t'], at, (ev.max(0) - ev.min(0)).max() / 2))

# The inside of his mouth: what it is, where its corners are, and how they go along with his face.
mouth = [
    (str(name), M[f'part{i}_v'].astype('f8'), M[f'part{i}_t'], F[f'part{i}_moves'].astype('f8')) for i, name in enumerate(M['parts'])
]

# The clothes. Below them lies skin that they cover for good and that is left out.
lay = np.load(WORK + '/clothlay.npz')
B = np.load(WORK + '/bands.npz')
clothes = []
for name in ('shorts', 'shirt'):
    cloth = np.load(f'{WORK}/clothes/{name}/fit.npz')
    left = B[name + '_keep']
    clothes.append(
        dict(
            kind='skin', name=name, v=B[name + '_under'], n=cloth['n'], t=cloth['t'][left], uv=lay[name + '_uv'][left],
            W=cloth['W']
        )
    )
    # the bands sewn along its openings
    clothes.append(
        dict(
            kind='skin', name='', v=B[name + '_v'], n=B[name + '_n'], t=B[name + '_t'], uv=B[name + '_uv'],
            W=B[name + '_W']
        )
    )
cloth = np.load(WORK + '/clothes/shoe/fit.npz')
for side in ('Left', 'Right'):
    q, T = (cloth[side + '_v'], cloth[side + '_t'])
    sole = (q[T][:, :, 2].mean(1) < 0.0055) & (cloth['lining'][T].mean(1) < 0.5)
    clothes.append(dict(kind='shoe', name=side, v=q, n=cloth[side + '_n'], t=T, sole=sole, W=cloth[side + '_W']))

# The skin: all of it, and what of it is drawn.
whole, v, W, colour = M['t'], F['v'].astype('f8'), M['W'], M['col']
shown = M['shown']
t, part, luv = whole[shown], M['part'][shown], M['uv'][shown]
wpart = M['part']


def with_face(amounts):
    """Where the corners of the skin are when his face does so much of everything."""
    out = v.copy()
    out[near] += np.tensordot([amounts.get(it, 0.0) for it in SHAPES], moves, 1)
    return out


def alone(name):
    """The amounts for one thing that his face can do, all the way."""
    return {'shut': 1.0, 'glide': 1.0} if name == 'shut' else {name: 1.0}
