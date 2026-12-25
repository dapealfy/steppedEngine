"""Where his hair ends over his forehead and in front of his ears. The triangles make teeth and corners there; this is
an even line instead, around which the hair gets thinner little by little."""

import numpy as np

# How much further back and to the left the first steps have him than the last ones, for which the places here are.
SHIFT = np.array([0.002, 0.057, 0.0])
# Metres from hair that hides all skin to skin without hair.
THINS_OUT = 0.014
# What is painted on the skin for hair, in linear light. people.wgsl knows it too.
PAINTED = np.array([0.0098, 0.0077, 0.0069])

soft = lambda a, b, x: (lambda u: u * u * (3 - 2 * u))(np.clip((x - a) / (b - a), 0, 1))


def before_ears(p):
    """Whether places near the hair lie in front of the ears and not on them, from 0 to 1."""
    return 1 - soft(-0.0375, -0.0335, p[:, 1])


def noise(p, wide):
    """Random but even, from 0 to 1, in cells that are so many metres wide."""
    g = p / wide
    first = np.floor(g)
    u = g - first
    u = u * u * (3 - 2 * u)
    first = first.astype('i8')
    out = np.zeros(len(p), 'f4')
    for corner in range(8):
        step = np.array([corner & 1, corner >> 1 & 1, corner >> 2 & 1])
        cell = first + step
        mixed = (cell[:, 0] * 73856093 ^ cell[:, 1] * 19349663 ^ cell[:, 2] * 83492791) & 4294967295
        mixed = mixed * 2654435761 & 4294967295
        out += np.prod(np.where(step == 1, u, 1 - u), 1) * (mixed >> 8 & 65535) / 65535.0
    return out


def in_parts(a, b, what):
    """`what` makes of the squares of how far each place in `a` is from all in `b`, some hundred places at a time."""
    far = lambda q: np.maximum((q * q).sum(1)[:, None] + (b * b).sum(1) - 2 * q @ b.T, 0)
    return np.concatenate([what(far(a[i:i + 800])) for i in range(0, len(a), 800)])


def evened(p, places, values, weights, wide):
    """The values of places near each place in `p`, each with its weight, the closer the more."""
    def even(far):
        close = np.exp(-far / (2 * wide * wide)) * weights + 1e-30
        return close @ values / close.sum(1).reshape(-1, *[1] * (values.ndim - 1))
    return in_parts(p, places, even)


def border(v, t, hair):
    """Places along the line between the triangles of the hair and the others."""
    edges = np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), 1)
    whose = np.tile(hair, 3)
    order = np.lexsort((edges[:, 1], edges[:, 0]))
    edges, whose = edges[order], whose[order]
    met = (edges[1:] == edges[:-1]).all(1) & (whose[1:] != whose[:-1])
    a, b = v[edges[1:][met]].transpose(1, 0, 2)
    along = np.linspace(0, 1, 9)[:, None, None]
    return (a + (b - a) * along).reshape(-1, 3)


def edge(v, t, hair):
    """For each corner how far it lies inside the hair, in metres, and whether what is said here goes for it."""
    near = lambda p: (p[:, 1] < -0.012) & (p[:, 2] > 1.60) & (p[:, 2] < 1.73)
    line = border(v, t, hair)
    line = line[near(line) & (line[:, 1] < -0.036)]
    deep = np.where(np.bincount(t[hair].ravel(), minlength=len(v)) > 0, 0.03, -0.03)
    area = np.linalg.norm(np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]]), axis=1)
    weights = np.bincount(t.ravel(), np.repeat(area, 3), len(v))
    those = np.nonzero(near(v))[0]
    away = np.sqrt(in_parts(v[those], line, lambda far: far.min(1)))
    away = np.sign(deep[those]) * np.minimum(away, 0.03)
    deep[those] = evened(v[those], v[those], away, weights[those], 0.004)
    # Over his forehead it reaches some millimetres further than its triangles.
    deep += 0.0055 * soft(1.640, 1.662, v[:, 2])
    return deep, before_ears(v) * near(v)


def thick(deep, streaks):
    """How much of the skin hair hides, so deep inside it. `streaks` are random, from 0 to 1."""
    return soft(0, 1, 0.5 + (deep + 0.007 * (streaks - 0.5)) / THINS_OUT)


def along_hairs(p):
    """Places seen along the hairs, which lie downwards and back to the ears: the last number goes up one."""
    back = np.radians(24)
    return np.stack([p[:, 0], p[:, 1] * np.cos(back) + p[:, 2] * np.sin(back), p[:, 2] * np.cos(back) - p[:, 1] * np.sin(back)], 1)


def streaks(p):
    """Random from 0 to 1, and as long as short hairs. people.wgsl has the same for the other side of the edge."""
    q = along_hairs(p) * [1, 1, 0.28]
    return noise(q, 0.0011) * 0.6 + noise(q, 0.0035) * 0.4


def painted(colour, deep, p):
    """The skin near the edge with hair that gets thinner. What was painted there before goes, and the skin next to
    it goes on there."""
    clean = 1 - soft(0.005, 0.010, -deep)
    beside = np.nonzero((-deep > 0.009) & (-deep < 0.020))[0]
    beside = np.random.default_rng(3).choice(beside, 6000)
    at = np.random.default_rng(4).choice(np.nonzero(clean > 0)[0], 3000)
    # Skin changes slowly, so it is worked out for some places, and the others take after them.
    bare = evened(p[at], p[beside], colour[beside], 1.0, 0.010)
    bare = evened(p[clean > 0], p[at], bare, 1.0, 0.003)
    out = colour.copy()
    out[clean > 0] += clean[clean > 0, None] * (bare - colour[clean > 0])
    hidden = thick(deep, streaks(p))[:, None]
    return out * (1 - hidden) + PAINTED * hidden
