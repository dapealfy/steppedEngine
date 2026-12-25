"""The colours of skin: warmer cheeks, darker eyelids, lips, brows, stubble and freckles.
A face gets a picture of its own, the rest of the body a colour at every vertex. Both
come from the same rules, so that no seam shows at the neck.
"""

import os

import numpy as np

from body import DATA, smooth
from hair import bearded, scalp, seen_from_middle

SIDE = 1024
MASKS = {}


def mask(name, uv):
    """How much of a feature there is at places of the first skin."""
    if name not in MASKS:
        import bpy

        image = bpy.data.images.load(f"{DATA}/textures/mpfb_{name}.jpg")
        pixels = np.empty(image.size[0] * image.size[1] * 4, np.float32)
        image.pixels.foreach_get(pixels)
        MASKS[name] = pixels.reshape(image.size[1], image.size[0], 4)[:, :, 0]
        bpy.data.images.remove(image)
    picture = MASKS[name]
    high, wide = picture.shape
    x = np.clip(uv[:, 0] * wide - 0.5, 0, wide - 1.001)
    y = np.clip(uv[:, 1] * high - 0.5, 0, high - 1.001)
    i, j = x.astype(int), y.astype(int)
    a, b = x - i, y - j
    return (picture[j, i] * (1 - a) + picture[j, i + 1] * a) * (1 - b) + (picture[j + 1, i] * (1 - a) + picture[j + 1, i + 1] * a) * b


def noise(places, scale, seed=0):
    """Smooth hills from -1 to 1, so many to a metre."""
    at = places * scale + seed * 17.31
    cell = np.floor(at).astype(np.int64)
    part = at - cell
    part = part * part * (3.0 - 2.0 * part)

    def value(dx, dy, dz):
        h = (cell[:, 0] + dx) * 73856093 ^ (cell[:, 1] + dy) * 19349663 ^ (cell[:, 2] + dz) * 83492791 ^ seed * 2654435761
        h = (h ^ (h >> 13)) * 1274126177 & 0xFFFFFFFF
        return ((h ^ (h >> 16)) & 0xFFFF) / 32767.5 - 1.0

    x, y, z = part[:, 0], part[:, 1], part[:, 2]
    a = value(0, 0, 0) * (1 - x) + value(1, 0, 0) * x
    b = value(0, 1, 0) * (1 - x) + value(1, 1, 0) * x
    c = value(0, 0, 1) * (1 - x) + value(1, 0, 1) * x
    d = value(0, 1, 1) * (1 - x) + value(1, 1, 1) * x
    return (a * (1 - y) + b * y) * (1 - z) + (c * (1 - y) + d * y) * z


# The middle line of the left brow on the first head, from its inner end outwards: aside
# and up, and how thick it is there, in metres.
BROW = np.array([[0.0105, 0.7455, 0.0040], [0.0170, 0.7478, 0.0046], [0.0270, 0.7506, 0.0040], [0.0370, 0.7515, 0.0030], [0.0450, 0.7488, 0.0020], [0.0510, 0.7450, 0.0010]])


def brows(flat, much, seed):
    """How much brow covers places, stroke by stroke."""
    x, y = np.abs(flat[:, 0]), flat[:, 1]
    line = np.interp(x, BROW[:, 0], BROW[:, 1])
    thick = np.interp(x, BROW[:, 0], BROW[:, 2]) * (0.75 + 0.35 * much)
    inside = np.clip(1.0 - np.abs(y - line) / thick, 0.0, 1.0)
    ends = smooth(BROW[0, 0] - 0.003, BROW[0, 0] + 0.002, x) * smooth(BROW[-1, 0] + 0.002, BROW[-1, 0] - 0.004, x)
    # Hairs lean outwards.
    slant = x - 0.8 * (y - line) * np.sign(1.0)
    streaks = noise(np.stack([slant * np.sign(flat[:, 0] + 1e-9), y * 0.16, np.zeros(len(x))], 1), 1500.0, seed)
    cover = smooth(0.0, 0.55, inside) * ends * (flat[:, 2] > 0.10)
    return np.clip(cover * (0.78 + 0.45 * streaks), 0.0, 1.0) * min(0.55 + 0.35 * much, 0.95)


def tone(person, flat, uv, normal, wear, seed, fine=True):
    """The colour of skin at places, given where they are on the first body (`flat`), in
    its first picture (`uv`) and which way they face there. `wear` marks knees, elbows
    and knuckles."""
    skin = np.array(person["skin"])
    dark = 1.0 - smooth(0.25, 0.62, skin.mean())
    colour = np.tile(skin, (len(flat), 1))
    x, y, z = np.abs(flat[:, 0]), flat[:, 1], flat[:, 2]
    head = y > 0.60
    red = np.array([1.045, 0.90, 0.885]) * (1.0 - dark) + np.array([1.05, 0.95, 0.93]) * dark

    def towards(what, much):
        nonlocal colour
        colour = colour * (1.0 + (np.asarray(what) - 1.0) * np.clip(much, 0.0, 1.0)[:, None])

    def blob(px, py, rx, ry):
        return np.exp(-(((x - px) / rx) ** 2) - ((y - py) / ry) ** 2) * (z > 0.03) * head

    towards(red, 0.85 * blob(0.043, 0.700, 0.021, 0.017))
    towards(red, 0.95 * blob(0.0, 0.692, 0.013, 0.009) + 0.5 * blob(0.0, 0.645, 0.020, 0.010))
    towards(red**1.3, mask("ears", uv) * 0.8)
    # Around the eyes the skin is thin.
    tired = np.array([0.90, 0.85, 0.87]) if dark < 0.5 else np.array([0.84, 0.82, 0.84])
    towards(tired, 0.75 * blob(0.031, 0.7265, 0.022, 0.0115) + 0.35 * blob(0.030, 0.716, 0.017, 0.006))
    towards([0.80, 0.70, 0.70], mask("eyelids", uv) * (0.75 if person["sex"] == "female" else 0.35))
    towards([0.93, 0.93, 0.93], smooth(0.640, 0.615, y) * head * smooth(0.0, -0.5, normal[:, 1]))
    towards([0.96, 0.97, 1.0], (~head) * 1.0)
    towards(np.array([1.03, 0.90, 0.87]) if dark < 0.5 else np.array([0.80, 0.78, 0.78]), wear)
    # Palms and soles are lighter, most of all in dark skin.
    hand = (x > 0.40) & (y > 0.10) & (y < 0.36)
    palm = np.where(hand, smooth(-0.05, -0.55, normal[:, 1]), 0.0) + np.where(y < -0.77, smooth(-0.4, -0.8, normal[:, 1]), 0.0)
    pale = np.array([1.05, 0.95, 0.92]) + dark * np.array([0.75, 0.95, 1.05])
    towards(pale, palm)
    nails = np.maximum(mask("fingernails", uv), mask("toenails", uv))
    towards(np.array([1.08, 0.97, 0.96]) + dark * 0.6, nails * 0.8)
    if fine:
        blotch = noise(flat, 55.0, seed) * 0.5 + noise(flat, 140.0, seed + 1) * 0.3
        colour *= 1.0 + blotch[:, None] * np.array([0.028, 0.045, 0.050])
        pores = noise(flat, 900.0, seed + 2) * 0.6 + noise(flat, 1700.0, seed + 3) * 0.4
        colour *= 1.0 + 0.030 * pores[:, None]
    else:
        colour *= 1.0 + noise(flat, 40.0, seed)[:, None] * np.array([0.022, 0.035, 0.040])
    if person.get("freckles"):
        spots = smooth(0.52, 0.74, noise(flat, 420.0, seed + 5) * 0.7 + 0.35 * noise(flat, 210.0, seed + 6))
        where = blob(0.030, 0.703, 0.034, 0.018) + blob(0.0, 0.710, 0.018, 0.016) + (~head) * 0.25
        towards([0.80, 0.68, 0.58], spots * where * person["freckles"] * 1.4)
    # Lips.
    lips = mask("lips", uv)
    own = np.array(person.get("lips") or skin * np.array([0.90, 0.72, 0.70]) + dark * np.array([0.02, 0.0, 0.0]))
    crease = 1.0 - 0.16 * np.clip(noise(np.stack([flat[:, 0], y * 0.12, z * 0.12], 1), 900.0, seed + 7), 0.0, 1.0)
    colour = colour * (1.0 - 0.92 * lips[:, None]) + own * crease[:, None] * 0.92 * lips[:, None]
    # Everything made of hair: brows, beard and the roots on the scalp.
    hair = np.array(person["hair"]) ** (1 / 2.2)
    root = hair * 0.55 + skin * 0.10
    inside = scalp(flat, person.get("high", 0.0), person.get("temples", 0.0))
    ragged = inside + (2.4 * noise(flat, 380.0, seed + 8) + 1.5 * noise(flat, 900.0, seed + 9) if fine else 0.0)
    cover = smooth(-1.6, 3.2, ragged) * (y > 0.62) * (1.0 - mask("ears", uv)) * 0.94
    if person["sex"] == "male":
        # Shaved, but not for ever.
        dots = 0.62 + 0.55 * noise(flat, 1300.0, seed + 10) if fine else 0.62
        shaved = np.maximum(bearded(flat, "full"), bearded(flat, "moustache"))
        cover = np.maximum(cover, shaved * np.clip(dots, 0.0, 1.0) * person.get("stubble", 0.0) * 0.72)
        if person.get("beard"):
            grown = bearded(flat, person["beard"])
            ragged = grown + (0.30 * noise(flat, 620.0, seed + 11) if fine else 0.0)
            cover = np.maximum(cover, smooth(0.25, 0.95, ragged) * 0.88)
    cover = np.maximum(cover, brows(flat, person.get("brows", 0.8), seed))
    colour = colour * (1.0 - cover[:, None]) + root * cover[:, None]
    # The line of the lashes.
    for eye in (0.0308,):
        ring = np.hypot((x - eye) / 0.0162, (y - 0.7288) / 0.0062)
        line = np.exp(-(((ring - 1.0) / 0.16) ** 2)) * smooth(0.7255, 0.7300, y) * (z > 0.10)
        towards([0.42, 0.36, 0.36], line * (0.85 if person["sex"] == "female" else 0.50))
    return np.clip(colour, 0.0, 1.0)


def unroll(flat):
    """Where places of a head lie in its own picture: around the head and up, with more
    room for the face than for the back."""
    around, _ = seen_from_middle(flat)
    t = around / 180.0
    # The face, a little less than half of the way around, gets two thirds of the picture.
    bent = np.sign(t) * np.interp(np.abs(t), [0.0, 0.44, 1.0], [0.0, 0.335, 0.5])
    y = flat[:, 1]
    # Below the jaw there is only the neck.
    high = np.interp(y, [0.560, 0.610, 0.830, 0.850], [0.0, 0.10, 0.93, 1.0])
    return np.stack([0.5 + bent, 1.0 - high], 1)


def picture(person, triangles, corner_uv, flat, first_uv, normal, wear, seed):
    """Paints the picture of a head. `triangles` hold the vertices, `corner_uv` where each
    corner lies in the picture and `first_uv` where it lies in the first one."""
    owner = -np.ones((SIDE, SIDE), int)
    shares = np.zeros((SIDE, SIDE, 3), np.float32)
    points = corner_uv * SIDE - 0.5
    for index, p in enumerate(points):
        low = np.maximum(np.floor(p.min(0)).astype(int), 0)
        top = np.minimum(np.ceil(p.max(0)).astype(int), SIDE - 1)
        if (top < low).any():
            continue
        gx, gy = np.meshgrid(np.arange(low[0], top[0] + 1), np.arange(low[1], top[1] + 1))
        d = (p[1, 0] - p[0, 0]) * (p[2, 1] - p[0, 1]) - (p[2, 0] - p[0, 0]) * (p[1, 1] - p[0, 1])
        if abs(d) < 1e-9:
            continue
        b = ((gx - p[0, 0]) * (p[2, 1] - p[0, 1]) - (p[2, 0] - p[0, 0]) * (gy - p[0, 1])) / d
        c = ((p[1, 0] - p[0, 0]) * (gy - p[0, 1]) - (gx - p[0, 0]) * (p[1, 1] - p[0, 1])) / d
        a = 1.0 - b - c
        inside = (a > -0.02) & (b > -0.02) & (c > -0.02)
        rows, columns = gy[inside], gx[inside]
        # What lies further out covers what is inside, as the lips do the mouth.
        owner[rows, columns] = index
        shares[rows, columns] = np.stack([a[inside], b[inside], c[inside]], 1)
    covered = owner >= 0
    who = owner[covered]
    part = shares[covered][:, :, None]
    corners = triangles[who]
    colour = np.zeros((SIDE, SIDE, 3))
    unit = (normal[corners] * part).sum(1)
    colour[covered] = tone(
        person,
        (flat[corners] * part).sum(1),
        (first_uv[who] * part).sum(1),
        unit / np.maximum(np.linalg.norm(unit, axis=1, keepdims=True), 1e-9),
        (wear[corners] * part[:, :, 0]).sum(1),
        seed,
    )
    # Colours grow a little beyond their edges, or coarser versions would bleed.
    done = covered.copy()
    for _ in range(24):
        total, count = np.zeros_like(colour), np.zeros((SIDE, SIDE))
        for axis, way in ((0, 1), (0, -1), (1, 1), (1, -1)):
            total += np.roll(colour * done[:, :, None], way, axis)
            count += np.roll(done, way, axis)
        new = ~done & (count > 0)
        colour[new] = total[new] / count[new][:, None]
        done |= new
    colour[~done] = np.array(person["skin"])
    return colour


def save(colour, path):
    import bpy

    image = bpy.data.images.new("face", SIDE, SIDE, alpha=False)
    pixels = np.ones((SIDE, SIDE, 4), np.float32)
    # Blender counts rows from below.
    pixels[:, :, :3] = colour[::-1]
    image.pixels.foreach_set(pixels.ravel())
    image.filepath_raw = os.path.abspath(path)
    image.file_format = "PNG"
    image.save()
    bpy.data.images.remove(image)
