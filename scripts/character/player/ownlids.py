"""The lids of Meshy's body around the balls of his eyes. Meshy modelled his eyes as a part of his skin, flat
and with painted irises. In the game he has balls that turn and shine: each lies behind such an eye, and comes
through the skin exactly where the picture of his skin shows the white and the iris. There the skin goes back
behind the ball; all around it stays in front of it, so that the lids end where they are painted.

Reads hide.npz, rig_wide.npz, layout.npz, texels.npz, painted.npz and old.npz, writes lids.npz.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from marks import eyeball
from places import WORK

MM = 0.001
# Across an eye, from the nose to the temple, as face.py has it.
ACROSS = np.arange(-16.0, 16.01, 0.5) * MM
# How far behind the ball the skin lies where the eye is open, and how far in front of it all around.
BEHIND, AHEAD = 0.7 * MM, 0.4 * MM
# Within so many metres of the painted edge the skin goes from behind the ball to in front of it.
EDGE = 0.6 * MM
K = np.load(WORK + '/old.npz')
R = np.load(WORK + '/rig_wide.npz')
L = np.load(WORK + '/layout.npz')
H = dict(np.load(WORK + '/hide.npz'))
X = np.load(WORK + '/texels.npz')
painted = np.load(WORK + '/painted.npz')['rgb']
v, t, part = H['v'].astype('f8'), R['t'], L['part']
who, shares = X['who'], X['bary']
skin = np.zeros(len(v), bool)
skin[t[part > 0].ravel()] = True


def around_ball(p, centre):
    """How far round a ball places lie, seen from the side, and how far away from its middle that is."""
    return np.arctan2(p[:, 2] - centre[2], -(p[:, 1] - centre[1])), np.hypot(p[:, 2] - centre[2], p[:, 1] - centre[1])


def opening(centre, radius):
    """Where the picture shows his eye: for each place across it, how far round the ball its lower and its upper
    edge lie. Skin is brown and so are his lashes; the white is pale and the iris dark without much colour."""
    close = np.nonzero((part > 0) & (np.linalg.norm(v[t].mean(1) - centre, axis=1) < 0.024) & (v[t][:, :, 1].mean(1) < centre[1]))[0]
    rows, columns = np.nonzero(np.isin(who, close))
    corners = t[who[rows, columns]]
    place = (v[corners] * shares[rows, columns].astype('f8')[..., None]).sum(1)
    colour = painted[rows, columns].astype('f8')
    bright, most = colour @ np.array([0.3, 0.59, 0.11]), colour.max(1)
    pale = (most - colour.min(1)) / np.maximum(most, 1)
    eye = (pale < 0.40) | (bright < 62) & (pale < 0.52)
    x, (angle, _) = place[:, 0] - centre[0], around_ball(place, centre)
    eye &= np.abs(angle) * radius < 8 * MM
    low, high = np.full(len(ACROSS), np.nan), np.full(len(ACROSS), np.nan)
    for i, at in enumerate(ACROSS):
        some = angle[eye & (np.abs(x - at) < 0.4 * MM)]
        if len(some) > 12:
            low[i], high[i] = np.percentile(some, [4, 96])
    # The eye is what is open around its middle without a gap.
    wide = np.nan_to_num(high - low) * radius > 1.0 * MM
    middle = len(ACROSS) // 2
    first, last = middle, middle
    while first > 0 and wide[first - 1]:
        first -= 1
    while last < len(ACROSS) - 1 and wide[last + 1]:
        last += 1
    span = np.arange(first, last + 1)
    even = np.exp(-0.5 * ((ACROSS[span, None] - ACROSS[span]) / (1.0 * MM)) ** 2)
    even /= even.sum(1, keepdims=True)
    return ACROSS[span], even @ low[span], even @ high[span]


def outside(p, centre, radius, edge):
    """How far outside of the painted eye places on the skin lie, in metres along the ball; inside it is less than 0."""
    across, low, high = edge
    x, (angle, _) = p[:, 0] - centre[0], around_ball(p, centre)
    within = np.clip(x, across[0], across[-1])
    up, down = np.interp(within, across, high), np.interp(within, across, low)
    out = np.maximum(angle - up, down - angle) * radius
    # beyond its corners the eye is shut
    beyond = np.abs(x - within)
    return np.where(beyond > 0, np.hypot(beyond, np.maximum(out, 0)), out)


for side in 'LR':
    _, centre, radius = eyeball(K, side)
    edge = opening(centre, radius)
    near = np.nonzero(skin & (np.linalg.norm(v - centre, axis=1) < 0.026) & (v[:, 1] < centre[1] + 4 * MM))[0]
    far = np.linalg.norm(v[near] - centre, axis=1)
    out = outside(v[near], centre, radius, edge)
    wanted = radius + np.interp(out, [-EDGE, EDGE], [-BEHIND, AHEAD])
    new = np.where(out <= -EDGE, np.minimum(far, wanted), np.where(out >= EDGE, np.maximum(far, wanted), wanted))
    v[near] = centre + (v[near] - centre) * (new / far)[:, None]
    print(
        side, 'eye:', np.round((edge[0][-1] - edge[0][0]) / MM, 1), 'mm wide and', np.round((edge[2] - edge[1]).max() * radius / MM, 1),
        'mm open; skin moved at', int((np.abs(new - far) > 0.05 * MM).sum()), 'corners, by mm at most', np.round(np.abs(new - far).max() / MM, 2),
        '; behind the ball', int((out < -EDGE).sum()), 'corners'
    )
f = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
vn = np.stack([sum((np.bincount(t[:, a], f[:, c], len(v)) for a in range(3))) for c in range(3)], 1)
H['n'] = vn / np.maximum(np.linalg.norm(vn, axis=1, keepdims=True), 1e-12)
H['v'] = v
np.savez(WORK + '/lids.npz', **H)

if os.environ.get('PLAYER_LOOK'):
    import bpy

    import show

    s = show.Studio()
    side_ = painted.shape[0]
    image = bpy.data.images.new('skin', side_, side_, alpha=False)
    pixels = np.ones((side_, side_, 4), 'f4')
    pixels[..., :3] = painted
    pixels[..., :3] /= 255
    image.pixels.foreach_set(pixels.ravel())
    s.mesh(v, t[part > 0], image=image, uv=L['uv'][part > 0])
    for side in 'LR':
        s.mesh(eyeball(K, side)[0], K[f'eye{side}_t'], (0.85, 0.85, 0.9), name='eye' + side)
    s.shoot('lids', ['eyes', 'eye34', 'face34'])
