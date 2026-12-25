"""Around every piece of the picture its colours and its alpha go on for some pixels, so that no line
shows where two pieces meet.

Reads painted.npz, alpha.npy and texels.npz, writes painted_wide.npz and alpha_wide.npy.
"""

import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from places import WORK

t0 = time.time()
who = np.load(WORK + '/texels.npz')['who']
full = who >= 0
a = np.load(WORK + '/painted.npz')['rgb'].astype('f4')
al = np.load(WORK + '/alpha.npy')
q = np.concatenate([a, al[..., None]], 2)
H, W = full.shape
n0 = full.sum()
full0 = full.copy()
before = []
for r in range(14):
    g = np.zeros_like(full)
    g[1:] |= full[:-1]
    g[:-1] |= full[1:]
    g[:, 1:] |= full[:, :-1]
    g[:, :-1] |= full[:, 1:]
    Y, X = np.nonzero(g & ~full)
    s = np.zeros((len(Y), 4), 'f4')
    c = np.zeros(len(Y), 'f4')
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            y, x = (np.clip(Y + dy, 0, H - 1), np.clip(X + dx, 0, W - 1))
            f = full[y, x]
            s += q[y, x] * f[:, None]
            c += f
    new = s / c[:, None]
    before.append(np.abs(q[Y, X] - new)[:, :3].mean())
    q[Y, X] = new
    full[Y, X] = True
print(
    'margins', full.sum() - n0, 'pixels; they were off by', np.round(before[:4], 1),
    'of 255; alpha now cloth in the margin', int((q[..., 3][full & ~full0] < 0.5).sum())
)
np.savez(WORK + '/painted_wide.npz', rgb=(q[..., :3] + 0.5).clip(0, 255).astype('u1'))
np.save(WORK + '/alpha_wide.npy', q[..., 3])
print(f'{time.time() - t0:.0f}s')
