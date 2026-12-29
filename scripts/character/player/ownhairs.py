"""Real hairs for the brows and the beard of Meshy's body, where the picture of his skin has them painted: as
many as the paint is dark. Those of the brows lie along them and go up at their inner ends; those of his
moustache and beard are stubble that stands off the skin and points down.
"""

import numpy as np
from mathutils import Vector

from hairline import SHIFT
from places import WORK

MM = 0.001
# How many hairs each brow and the beard have, and how long they are, from and to, in metres.
BROW, BEARD = (110, 8 * MM, 13 * MM), (2600, 1.0 * MM, 3.4 * MM)
unit = lambda a: a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-12)


def grown(v, drawn, uv, skin):
    """Hairs on the skin: its corners, its triangles, where their corners lie in its picture, and a tree to find
    the closest place on it. Returns for `brows` and `beard` the hairs as lines of places, how thick they are
    along their length, and for each the place and the triangle of the skin that it stands on."""
    marks = np.load(WORK + '/meshy.npz')
    eyes, lips, nose, brows = marks['eyes'] - SHIFT, marks['lips'] - SHIFT, marks['nose'] - SHIFT, float(marks['brows'])
    middle = eyes[:, 0].mean()
    picture = np.load(WORK + '/painted_dressed.npz')['rgb']
    side = picture.shape[0]
    at = v[drawn].mean(1)
    spot = uv.mean(1)
    seen = picture[np.clip((spot[:, 1] * side).astype(int), 0, side - 1), np.clip((spot[:, 0] * side).astype(int), 0, side - 1)].astype('f8')
    bright = seen @ np.array([0.3, 0.59, 0.11])
    x, y, z = np.abs(at[:, 0] - middle), at[:, 1], at[:, 2]
    cheek = (x > 0.03) & (x < 0.06) & (z > lips[2] + 0.01) & (z < eyes[:, 2].mean() - 0.02) & (y < eyes[:, 1].mean() + 0.03)
    dark = np.clip(1 - bright / (0.62 * np.median(bright[cheek])), 0, 1)
    size = np.linalg.norm(np.cross(v[drawn[:, 1]] - v[drawn[:, 0]], v[drawn[:, 2]] - v[drawn[:, 0]]), axis=1)
    on_lips = np.hypot((at[:, 0] - lips[0]) / 0.029, (z - lips[2]) / np.where(z > lips[2], 0.009, 0.011)) < 1
    front = y < eyes[:, 1].mean() + 0.045
    where = dict(
        brows=(np.abs(z - brows) < 9 * MM) & (x > 6 * MM) & (x < 52 * MM) & front,
        beard=(z < nose[2] - 7 * MM) & (z > lips[2] - 0.058) & (x < 0.075) & (y < lips[1] + 0.07) & ~on_lips,
    )
    luck = np.random.default_rng(7)
    out = {}
    for kind, (count, short, long) in (('brows', BROW), ('beard', BEARD)):
        chance = np.where(where[kind], size * dark, 0)
        if kind == 'brows':
            count *= 2
        some = luck.choice(len(drawn), count, p=chance / chance.sum())
        shares = luck.dirichlet(np.ones(3), count)
        roots = (v[drawn[some]] * shares[..., None]).sum(1)
        hairs, radii, stands = [], [], []
        for root in roots:
            on, facing, triangle, _ = skin.find_nearest(Vector(root))
            facing = np.array(facing)
            length = luck.uniform(short, long)
            if kind == 'brows':
                # along the brow towards the temple, and upwards where it begins beside the nose
                inner = np.clip(1 - (abs(root[0] - middle) - 8 * MM) / (12 * MM), 0, 1)
                rise = np.radians(12 + 55 * inner + luck.normal(0, 7))
                way = np.array([np.sign(root[0] - middle) * np.cos(rise), 0.0, np.sin(rise)])
                places = [np.array(on) + 0.1 * MM * facing]
                for step in range(1, 8):
                    there, towards, _, _ = skin.find_nearest(Vector(places[-1] + way * length / 7))
                    places.append(np.array(there) + (0.1 + 0.11 * step) * MM * np.array(towards))
                thick = np.interp(np.linspace(0, 1, 8), [0, 0.3, 0.7, 1], [0.04, 0.062, 0.058, 0.03]) * MM
            else:
                # stubble: off the skin and down, every hair a little differently
                way = unit(0.5 * facing + np.array([0.0, -0.1, -0.85]) + luck.normal(0, 0.2, 3))
                bend = np.array([0.0, 0.0, -0.35])
                s = np.linspace(0, 1, 4)[:, None]
                places = np.array(on) + length * (s * way + s ** 2 * bend * 0.4)
                thick = np.array([0.045, 0.05, 0.04, 0.012]) * MM
            hairs.append(np.array(places))
            radii.append(thick)
            stands.append((np.array(on), int(triangle)))
        out[kind] = (hairs, radii, stands)
    return out
