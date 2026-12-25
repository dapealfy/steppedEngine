"""Turns as quaternions (x, y, z, w), for many moments at once: the last axis holds the
four numbers, whatever comes before it."""

import numpy as np

X, Y, Z = np.eye(3)


def mul(a, b):
    """First `b`, then `a`."""
    ax, ay, az, aw = np.moveaxis(a, -1, 0)
    bx, by, bz, bw = np.moveaxis(b, -1, 0)
    return np.stack(
        [
            aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
            aw * bw - ax * bx - ay * by - az * bz,
        ],
        -1,
    )


def chain(*turns):
    """The last one first."""
    whole = turns[0]
    for turn in turns[1:]:
        whole = mul(whole, turn)
    return whole


def back(q):
    return q * np.array([-1, -1, -1, 1.0])


def rot(q, v):
    t = 2 * np.cross(q[..., :3], v)
    return v + q[..., 3:] * t + np.cross(q[..., :3], t)


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def about(axis, radians):
    """Around an axis, counterclockwise as seen from its tip."""
    half = np.asarray(radians, "f8")[..., None] / 2
    return np.concatenate([np.broadcast_to(axis, half.shape[:-1] + (3,)) * np.sin(half), np.cos(half)], -1)


def between(a, b):
    """The shortest turn from one direction to another."""
    a, b = np.broadcast_arrays(unit(a), unit(b))
    return unit(np.concatenate([np.cross(a, b), 1 + (a * b).sum(-1, keepdims=True)], -1))


def of_axes(x, y, z):
    """The turn that takes the three axes to these directions."""
    m = np.stack(np.broadcast_arrays(x, y, z), -1)
    d = [m[..., i, i] for i in range(3)]
    size = lambda a, b, c: np.sqrt(np.maximum(0, 1 + a + b + c))
    q = [
        np.copysign(size(d[0], -d[1], -d[2]), m[..., 2, 1] - m[..., 1, 2]),
        np.copysign(size(-d[0], d[1], -d[2]), m[..., 0, 2] - m[..., 2, 0]),
        np.copysign(size(-d[0], -d[1], d[2]), m[..., 1, 0] - m[..., 0, 1]),
        size(*d),
    ]
    q = np.stack(q, -1)
    # In half a turn nothing of that tells the signs: there each two axes tell theirs together,
    # beginning with the longest one.
    half = q[..., 3] < 1e-3 * np.abs(q).max(-1)
    if half.any():
        a = np.abs(q[..., :3])
        first = a.argmax(-1)
        both = np.stack([np.take_along_axis(m + np.swapaxes(m, -1, -2), first[..., None, None], -2)[..., 0, it] for it in range(3)], -1)
        signs = np.where(both < 0, -1.0, 1.0)
        np.put_along_axis(signs, first[..., None], 1.0, -1)
        q = np.where(half[..., None], np.concatenate([a * signs, q[..., 3:]], -1), q)
    return unit(q)


def hanging(down, ahead):
    """The turn that takes -y to `down`, and z as far towards `ahead` as that allows."""
    y = -unit(down)
    z = unit(ahead - y * (ahead * y).sum(-1, keepdims=True))
    return of_axes(np.cross(y, z), y, z)


def mixed(a, b, share):
    """Between two turns, the short way round."""
    b = np.where((a * b).sum(-1, keepdims=True) < 0, -b, b)
    return unit(a + (b - a) * (np.asarray(share)[..., None] if np.ndim(share) else share))


def steady(q):
    """The same turns with signs that don't jump from moment to moment."""
    flips = (q[1:] * q[:-1]).sum(-1) < 0
    return q * np.concatenate([np.ones((1,) + q.shape[1:-1]), np.cumprod(np.where(flips, -1.0, 1.0), 0)])[..., None]


def soft(x, sigma):
    """Blurs over time. Both ends go on as they went."""
    if sigma <= 0:
        return x
    reach = int(3 * sigma + 1)
    kernel = np.exp(-0.5 * (np.arange(-reach, reach + 1) / sigma) ** 2)
    flat = x.reshape(len(x), -1)
    steps = np.arange(-reach, len(x) + reach)
    # Mirrored through the ends, and as often as it takes for short pieces.
    last = max(len(x) - 1, 1)
    turn = np.abs(steps) % (2 * last)
    index = np.minimum(np.where(turn > last, 2 * last - turn, turn), len(x) - 1)
    ends = np.where((steps < 0)[:, None], flat[0], np.where((steps > last)[:, None], flat[-1], 0))
    outside = ((steps < 0) | (steps > last))[:, None]
    padded = np.where(outside, 2 * ends - flat[index], flat[index])
    kernel /= kernel.sum()
    return np.stack([np.convolve(padded[:, i], kernel, "valid") for i in range(flat.shape[1])], 1).reshape(x.shape)


def soft_turns(q, sigma):
    return unit(soft(steady(q), sigma))


def yaw(v):
    """Which way something points over the ground: 0 along z, positive to the left."""
    return np.arctan2(v[..., 0], v[..., 2])


def pitch(v):
    return np.arctan2(v[..., 1], np.hypot(v[..., 0], v[..., 2]))


def angle_about(axis, a, b):
    """How far `a` has to turn around an axis to point where `b` does."""
    flat = lambda v: unit(v - axis * (v * axis).sum(-1, keepdims=True))
    a, b = flat(a), flat(b)
    return np.arctan2((np.cross(a, b) * axis).sum(-1), (a * b).sum(-1))


def twist_of(q, axis):
    """How far a turn goes around an axis."""
    q = q * np.where(q[..., 3:] < 0, -1, 1)
    return 2 * np.arctan2((q[..., :3] * axis).sum(-1), q[..., 3])


def ease(x):
    x = np.clip(x, 0, 1)
    return x * x * (3 - 2 * x)
