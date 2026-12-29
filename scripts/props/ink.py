"""Draws a thing as in a comic, from what Blender has seen of it: a few flat tones, dark ink around it, warm light along
its upper edges and violet light along the lower ones. `wheel.py` uses it for the pictures on the wheel.

It only counts with arrays, whose first row is at the top. All lengths are in points of what Blender has seen, and
FINE of those in each direction become one point of the picture.
"""

import numpy as np

FINE = 4
# The light comes from the upper left, and from the front: right, away and up.
LIGHT = np.array([-0.42, -0.50, 0.76]) / np.linalg.norm([-0.42, -0.50, 0.76])
INK, VIOLET, SHADE = (0.045, 0.035, 0.07), (0.10, 0.06, 0.16), (0.19, 0.10, 0.32)
CREAM, LILAC = np.array([1.0, 0.96, 0.84]), np.array([0.72, 0.56, 0.86])


def smooth(low, high, it):
    """From 0 to 1 while `it` goes from `low` to `high`, softly at both ends."""
    it = np.clip((it - low) / (high - low), 0, 1)
    return it * it * (3 - 2 * it)


def even(it, reach):
    """The mean of the square that reaches so far around each point."""
    for axis in (0, 1):
        it = np.moveaxis(it, axis, 0)
        wide = np.concatenate([np.repeat(it[:1], reach + 1, 0), it, np.repeat(it[-1:], reach, 0)]).astype(np.float64)
        sums = np.cumsum(wide, 0)
        it = np.moveaxis((sums[2 * reach + 1 :] - sums[: -2 * reach - 1]) / (2 * reach + 1), 0, axis).astype(np.float32)
    return it


def blur(it, far):
    reach = max(round((np.sqrt(4 * far * far + 1) - 1) / 2), 1)
    for _ in range(3):
        it = even(it, reach)
    return it


def within(it, mask, far):
    """Blurs something without what is outside of the mask."""
    mask = mask.astype(np.float32)
    whole = np.maximum(blur(mask, far), 1e-4)
    return blur(it * mask[..., None], far) / whole[..., None] if it.ndim == 3 else blur(it * mask, far) / whole


def grown(mask, reach):
    """The mask and what is closer to it than that."""
    y, x = np.ogrid[-reach : reach + 1, -reach : reach + 1]
    round_ = np.zeros(mask.shape, np.float32)
    round_[: 2 * reach + 1, : 2 * reach + 1] = x * x + y * y <= reach * reach
    round_ = np.roll(round_, (-reach, -reach), (0, 1))
    return np.fft.irfft2(np.fft.rfft2(mask.astype(np.float32)) * np.fft.rfft2(round_), mask.shape) > 0.5


def moved(mask, right, up):
    """The mask somewhere else. It is empty at its borders, so nothing comes in on the other side."""
    return np.roll(mask, (-up, right), (0, 1))


def brushed(colour, mask, reach):
    """Every point takes the colour of the most even of the four squares that it is at a corner of, as if somebody
    had painted it with a brush of that size. Borders stay crisp."""
    own = mask.astype(np.float32)
    share = even(own, reach)
    safe = np.maximum(share, 1e-4)[..., None]
    mean = even(colour * own[..., None], reach) / safe
    spread = (even(colour**2 * own[..., None], reach) / safe - mean**2).sum(-1)
    best, least = mean.copy(), np.full(mask.shape, np.inf, np.float32)
    for y in (-reach, reach):
        for x in (-reach, reach):
            there = np.roll(spread, (y, x), (0, 1))
            closer = (there < least) & (np.roll(share, (y, x), (0, 1)) > 0.05)
            least = np.where(closer, there, least)
            best = np.where(closer[..., None], np.roll(mean, (y, x), (0, 1)), best)
    return np.where(mask[..., None], best, colour)


def flat(colour, mask, many, crisp=3.0):
    """Leaves only so many colours of it, with clean borders between them."""
    some = colour[mask]
    some = some[:: max(len(some) // 20000, 1)]
    # They begin evenly from dark to light, so that the same comes out every time.
    begins = np.argsort(some.sum(-1))[((np.arange(many) + 0.5) / many * len(some)).astype(int)]
    middles = some[begins]
    for _ in range(24):
        near = ((some[:, None] - middles) ** 2).sum(-1).argmin(1)
        middles = np.stack([some[near == it].mean(0) if (near == it).any() else middles[it] for it in range(many)])
    which = np.stack([((colour - it) ** 2).sum(-1) for it in middles]).argmin(0)
    parts = np.stack([within((which == it).astype(np.float32), mask, crisp) for it in range(many)], -1) ** 6
    return parts @ middles.astype(np.float32) / np.maximum(parts.sum(-1, keepdims=True), 1e-6)


def rooted(colour, mask):
    """Where the body of a fish ends and its tail begins there is no border: it is where it is the least high."""
    high = mask.sum(0)
    columns = np.flatnonzero(high)
    left, wide = columns[0], np.ptp(columns)
    from_, to = int(left + 0.62 * wide), int(left + 0.93 * wide)
    root = from_ + int(high[from_:to].argmin())
    near = np.exp(-(((np.arange(mask.shape[1]) - root) / (0.055 * wide)) ** 2)).astype(np.float32)[None, :, None]
    return colour + (within(colour, mask, 0.030 * wide) - colour) * near


def drawn(seen, soft=0.0, root=False, brush=0, flats=0, form=3.0, lift=1.0, rich=1.12, lit=False, edges=(0.40, 0.60, 0.80),
          tones=(0.36, 0.62, 0.90, 1.16), dark=(0.70, 0.60, 0.86), lines=1.0, marks=0.0, streaks=(), eye=None, ink=26):
    """The picture, with four numbers from 0 to 1 for each point.

    `seen` has what Blender saw: `alpha`, `colour`, `normal`, how much light gets there as `open`, how far away it is as
    `depth`, what the sun made of it as `lit`, and in `metres` how large a point is.
    Its own colour is blurred by `soft`, painted with a `brush` of that size, and only so many `flats` are left of it.
    `form` blurs how it is lit. That gives a number from 0 to 1, whose `tones` change at the `edges`; the darkest one
    turns towards the colour `dark`. `lines` says how strong the lines inside of it are, `marks` how strong those are
    that only its colour has. `streaks` of light on metal are where, how wide and how strong; an `eye` is where and
    how large, and what colour it has. `ink` is how thick the line around it is.
    """
    mask = seen["alpha"] > 0.5
    high, wide = mask.shape
    colour = fine = np.clip(seen["colour"], 0, 1) ** (1 / 2.2)
    if root:
        colour = rooted(colour, mask)
    if soft:
        colour = within(colour, mask, soft)
    for _ in range(2 if brush else 0):
        colour = brushed(colour, mask, brush)
    if flats:
        colour = 0.8 * flat(colour, mask, flats) + 0.2 * colour
    grey = colour.mean(-1, keepdims=True)
    # What has no colour of its own is a little blue.
    plain = 1 - smooth(0.05, 0.22, np.ptp(colour, -1)[..., None])
    colour = np.clip(grey + (colour - grey) * rich, 0, 1) * lift * (1 + plain * (np.array([0.94, 0.97, 1.16]) - 1))

    if lit:
        own = within(np.clip(seen["colour"], 0, 1).mean(-1), mask, 2.0)
        light = np.clip(within(seen["lit"].mean(-1), mask, 2.0) / np.maximum(own, 0.02), 0, 1)
    else:
        normal = within(seen["normal"], mask, form)
        normal /= np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-4)
        light = 0.5 + 0.5 * (normal @ LIGHT)
        light *= 0.35 + 0.65 * smooth(0.10, 0.85, within(np.clip(seen["open"], 0, 1), mask, 2 * form))
    strong = np.interp(sum(smooth(it - 0.018, it + 0.018, light) for it in edges), np.arange(len(tones)), tones)
    deep = np.clip((tones[-2] - strong) / (tones[-2] - tones[0]), 0, 1)[..., None]
    out = colour * strong[..., None] * (1 + (np.array(dark) / np.mean(dark) - 1) * deep)
    # A little lighter towards its top.
    rows = np.flatnonzero(mask.any(1))
    out *= (1.08 - 0.18 * np.clip((np.arange(high) - rows[0]) / np.ptp(rows), 0, 1))[:, None, None]
    y, x = np.mgrid[0:high, 0:wide] / FINE
    for at, reach, much in streaks:
        out += plain * much * np.exp(-(((x + 0.55 * y - at) / reach) ** 2))[..., None] * np.array([0.92, 0.95, 1.0])

    # Lines where it bends away, or where one part lies in front of another one.
    jump, bend = np.zeros((2, high, wide), np.float32)
    far = np.where(mask, seen["depth"], 0)
    for step in ((2, 0), (0, 2), (2, 2), (2, -2)):
        inside = np.roll(mask, step, (0, 1)) & mask
        jump = np.maximum(jump, inside * np.abs(far - np.roll(far, step, (0, 1))))
        bend = np.maximum(bend, inside * (1 - (seen["normal"] * np.roll(seen["normal"], step, (0, 1))).sum(-1)))
    line = np.maximum(smooth(10, 22, jump / seen["metres"]), 0.55 * smooth(0.25, 0.8, bend))
    line = lines * np.clip(2.4 * blur(line, 2.2), 0, 1)
    if marks:
        tone = fine.mean(-1)
        line = np.maximum(line, marks * smooth(0.07, 0.16, within(tone, mask, 9.0) - within(tone, mask, 1.5)))
    out += (VIOLET - out) * 0.80 * line[..., None]
    if eye:
        across, down, size, ring = eye
        away = np.hypot(x - across, y - down)
        for reach, paint in ((size + 1.3, VIOLET), (size, ring), (0.62 * size, (0.06, 0.04, 0.10))):
            out += (paint - out) * smooth(reach + 0.2, reach - 0.2, away)[..., None]
        glint = np.hypot(x - across + 0.26 * size, y - down + 0.34 * size)
        out += (1 - out) * smooth(0.30 * size + 0.2, 0.30 * size - 0.2, glint)[..., None]

    # Warm light along its upper edges, and violet light along the lower ones.
    inner = blur(mask.astype(np.float32), 1.2)
    top, low = (np.clip(inner - blur(moved(mask, *way).astype(np.float32), 2.0), 0, 1) * mask for way in ((4, -9), (-2, 7)))
    out += (CREAM - out) * 0.55 * top[..., None]
    out += (LILAC * (0.35 + 0.65 * grey) - out) * (0.34 * low * (1 - 0.55 * top))[..., None]

    # The ink around it, and a violet shade a little lower.
    around = grown(mask, ink)
    alpha = 0.85 * blur(moved(around, 0, -10).astype(np.float32), 6.0)
    picture = np.broadcast_to(np.array(SHADE, np.float32), out.shape).copy()
    for cover, paint in ((blur(around.astype(np.float32), 1.6), np.array(INK)), (blur(mask.astype(np.float32), 0.8), np.clip(out, 0, 1))):
        picture += (paint - picture) * cover[..., None]
        alpha = np.maximum(alpha, cover)
    whole = np.concatenate([picture * alpha[..., None], alpha[..., None]], -1)
    whole = whole.reshape(high // FINE, FINE, wide // FINE, FINE, 4).mean((1, 3))
    whole[..., :3] /= np.maximum(whole[..., 3:], 1e-4)
    return whole.clip(0, 1)
