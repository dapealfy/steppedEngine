"""What stands in front of every shop: a bottle of 19 litres of drinking water, a carton, a sack of rice, and crates
with oranges and with mangoes in them. All of them stand on z = 0, their fronts look along -y.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, cells, clouds, facing, mixed, net, noise  # noqa: E402
from parts import bar, box, put, turned, worn  # noqa: E402
from shape import begin, smooth, through  # noqa: E402
from solid import letters  # noqa: E402

DICE = np.random.default_rng(5)


def written(u, v, words, step=0.0006):
    """How much ink there is at places of a flat surface, in metres. Each word is its text, where its lower left
    corner is, how high it is, and its font."""
    out = np.zeros(np.shape(u), np.float32)
    for text, (x, y), high, font in words:
        us = np.arange(x - 0.01, x + 1.6 * high * max(len(text), 2), step, dtype=np.float32) * 1000
        vs = np.arange(y - 0.3 * high, y + 1.4 * high, step, dtype=np.float32) * 1000
        far = letters(us, vs, text, (x * 1000, y * 1000), high * 1000, 1, font)
        i, j = np.round((u * 1000 - us[0]) / (step * 1000)).astype(int), np.round((v * 1000 - vs[0]) / (step * 1000)).astype(int)
        inside = (i >= 0) & (i < len(us)) & (j >= 0) & (j < len(vs))
        ink = np.zeros_like(out)
        ink[inside] = smooth(0.35, -0.35, far[i[inside], j[inside]])
        out = np.maximum(out, ink)
    return out


# ------------------------------------------------------------------------------------------------ water


def gallon():
    """The bottle that everybody swaps for a full one: clear blue plastic with ribs, full of water up to its neck,
    a label around it, and a white cap under a seal."""
    model = Fine()
    # Its outline: pairs of how thick and how high.
    outline = [(0.0, 0.006), (0.060, 0.004), (0.104, 0.0), (0.121, 0.004), (0.1315, 0.016), (0.1345, 0.034)]
    line = through([0.0, 0.034, 0.046, 0.055, 0.064, 0.150, 0.159, 0.168, 0.177, 0.186, 0.195, 0.204, 0.213, 0.222, 0.231, 0.318, 0.326, 0.335, 0.344, 0.368, 0.392, 0.412, 0.424, 0.436, 0.455],
                   [0.1345, 0.1345, 0.1345, 0.1290, 0.1345, 0.1345, 0.1275, 0.1325, 0.1262, 0.1322, 0.1258, 0.1322, 0.1262, 0.1325, 0.1275, 0.1345, 0.1290, 0.1345, 0.1330, 0.1200, 0.0900, 0.0560, 0.0350, 0.0285, 0.0285])
    fine_heights = np.arange(0.036, 0.455, 0.0009)
    fine = np.array(outline + [(line(it), it) for it in fine_heights])
    # What the game draws of it has no ribs. They are only in its picture.
    few = np.array([(0.0, 0.005), (0.110, 0.001), (0.1300, 0.012), (0.1345, 0.034), (0.1345, 0.152), (0.1328, 0.163), (0.1328, 0.224), (0.1345, 0.234), (0.1345, 0.338), (0.1328, 0.346),
                    (0.1202, 0.368), (0.0902, 0.392), (0.0562, 0.412), (0.0356, 0.424), (0.0290, 0.436), (0.0285, 0.455)])
    (at, faces), _ = turned(fine, step=0.0011)
    _, low = turned(few, few=22)
    turn, high = np.arctan2(at[:, 0], -at[:, 1]), at[:, 2]
    # What is behind it bends in the water: light comes in from above and gathers on the other side.
    wrap = np.stack([np.cos(turn) * 0.13, np.sin(turn) * 0.13, high], 1)
    streaks = clouds(wrap, (0.030, 0.030, 0.40), 4, 3)
    ripples = clouds(wrap, (0.020, 0.020, 0.030), 4, 4)
    ribs = smooth(0.1335, 0.1262, np.hypot(at[:, 0], at[:, 1])) * (high > 0.04) * (high < 0.34)
    colour = mixed(np.array([44, 82, 108.0]), np.array([92, 128, 148.0]), np.clip(0.34 + 0.34 * streaks + 0.16 * ripples + 0.45 * (high / 0.40) ** 3, 0, 1))
    colour = mixed(colour, (30, 60, 84), 0.60 * ribs)
    colour = mixed(colour, (34, 62, 82), 0.55 * smooth(0.05, 0.0, high))
    # The air above the water is lighter, with a bright line where it begins.
    top = 0.405 + 0.0015 * noise(wrap, 0.05, 9)
    colour = mixed(colour, (122, 146, 158), 0.7 * smooth(top - 0.001, top + 0.001, high))
    colour = mixed(colour, (150, 172, 182), 0.6 * np.exp(-(((high - top) / 0.0016) ** 2)))
    # Many trips have scratched its widest rings.
    rubbed = smooth(0.1300, 0.1346, np.hypot(at[:, 0], at[:, 1])) * smooth(0.0, 0.9, clouds(wrap, (0.05, 0.05, 0.02), 4, 6) + 0.2)
    colour = mixed(colour, (112, 138, 152), 0.22 * rubbed)
    rough = 0.34 + 0.16 * rubbed + 0.05 * np.abs(ripples)
    # The label: a sleeve of film around its lower half, white and blue, with a wave and a name.
    label = (high > 0.0665) & (high < 0.1475)
    u, v = turn * 0.1345, high
    wave = 0.0915 + 0.0045 * np.sin(u / 0.0165) + 0.0020 * np.sin(u / 0.0061 + 1.0)
    paper = mixed(np.array([184, 188, 184.0]), np.array([26, 66, 108.0]), smooth(wave + 0.0004, wave - 0.0004, v))
    paper = mixed(paper, (70, 124, 148), smooth(0.0003, -0.0003, np.abs(v - wave - 0.0022) - 0.0008))
    ink = np.maximum(written(((u + 0.211) % 0.4225) - 0.211, v, [("TOYA NIRWANA", (-0.058, 0.110), 0.0165, "texgyreheros-bold.otf"), ("air minum  19 liter", (-0.036, 0.0975), 0.0062, "texgyreheros-bold.otf")]),
                     written((u % 0.4225) - 0.211, v, [("TOYA NIRWANA", (-0.058, 0.110), 0.0165, "texgyreheros-bold.otf"), ("air minum  19 liter", (-0.036, 0.0975), 0.0062, "texgyreheros-bold.otf")]))
    paper = mixed(paper, (22, 52, 92), ink)
    creases = np.exp(-((cells(wrap, (0.03, 0.03, 0.06), 12)[0] * 0.03 / 0.0006) ** 2)) * smooth(0.0, 0.6, noise(wrap, 0.05, 13))
    paper = mixed(paper, (204, 206, 202), 0.4 * creases)
    colour, rough = mixed(colour, paper, label.astype(np.float32)), np.where(label, 0.42, rough)
    model.add(at, faces, colour, rough, 0.0, low)
    # A film lies on the plastic: one sees its edges.
    for z in (0.0665, 0.1475):
        ring = np.array([(0.1351 * np.cos(it), 0.1351 * np.sin(it), z) for it in np.linspace(0, 2 * np.pi, 220, endpoint=False)])
        put(model, bar(ring[::6], 0.0004, closed=True), (150, 160, 164), 0.45, 0.0, 3, drawn=False)
    # The cap, with a seal that hangs over the neck, and a paper sticker on it.
    cap = [(0.0300, 0.436), (0.0330, 0.437), (0.0334, 0.452), (0.0318, 0.4545), (0.0320, 0.478), (0.0290, 0.4835), (0.0, 0.4840)]
    (at, faces), low = turned(cap, few=14, step=0.0007)
    turn = np.arctan2(at[:, 1], at[:, 0])
    ridges = smooth(-0.2, 0.6, np.sin(turn * 46)) * smooth(0.4555, 0.458, at[:, 2]) * smooth(0.479, 0.476, at[:, 2])
    out = np.hypot(at[:, 0], at[:, 1])
    colour = mixed(np.array([186, 196, 200.0]), np.array([136, 146, 152.0]), 0.7 * (1 - ridges) * smooth(0.4555, 0.458, at[:, 2]) * smooth(0.480, 0.477, at[:, 2]))
    colour = mixed(colour, (34, 78, 124), ((at[:, 2] > 0.4838) & (out < 0.0235)).astype(np.float32))
    colour = mixed(colour, (190, 200, 204), ((at[:, 2] > 0.4838) & (out < 0.0185) & (out > 0.0165)).astype(np.float32))
    model.add(at, faces, colour, 0.46, 0.0, low)
    return model


# ------------------------------------------------------------------------------------------------ cardboard


def carton():
    """A closed carton: brown corrugated board, its flaps under a band of tape, printed on its sides, and with
    corners that have been bumped."""
    model = Fine()
    x, y, high = 0.205, 0.150, 0.265
    (at, faces), few = box((-x, -y, 0), (x, y, high), 0.004, few=False, step=0.0011)
    way = facing(at, faces)
    a, b, c = at[:, 0] / x, at[:, 1] / y, 2 * at[:, 2] / high - 1
    side = np.abs(way).argmax(1)
    swell = lambda p, q: np.clip(1 - p * p, 0, 1) * np.clip(1 - q * q, 0, 1)
    out = np.where(side == 0, 0.0042 * swell(b, c), np.where(side == 1, 0.0055 * swell(a, c), np.where(way[:, 2] > 0, -0.0045 * swell(a, b), 0)))
    out += 0.0012 * clouds(at, 0.10, 3, 2)
    # Corners and edges that have been hit.
    corners = np.prod(np.clip((np.abs(np.stack([a, b, c], 1)) - 0.80) / 0.2, 0, 1), axis=1)
    out -= 0.013 * corners * smooth(-0.2, 0.7, noise(at, 0.21, 3))
    # The ribs inside of the board show through a little.
    rib = np.sin(2 * np.pi * np.where(side == 2, at[:, 0], np.where(side == 1, at[:, 0], at[:, 1])) / 0.0068)
    out += 0.00010 * rib
    # The gap between the flaps, and where those from the ends lie under them.
    top = way[:, 2] > 0.7
    gap = np.exp(-((at[:, 1] / 0.0012) ** 2)) * top
    out -= 0.0026 * gap
    under = np.exp(-(((np.abs(at[:, 0]) - 0.150) / 0.0040) ** 2)) * top
    out -= 0.0006 * under
    fibre, blot = clouds(at, (0.006, 0.0014, 0.0014), 3, 5), clouds(at, 0.07, 4, 6)
    colour = np.array([178, 137, 92.0]) * (1 + 0.035 * fibre + 0.055 * blot + 0.016 * rib)[:, None]
    edges = smooth(0.92, 0.72, np.abs(way).max(1))
    colour = mixed(colour, (206, 172, 128), 0.55 * edges * smooth(-0.4, 0.5, noise(at, 0.03, 7)))
    colour = mixed(colour, (70, 48, 30), 0.85 * gap)
    colour = mixed(colour, (120, 88, 58), 0.40 * smooth(0.030, 0.0, at[:, 2]) * smooth(-0.3, 0.6, blot))
    # What is printed on it, in one colour, a little worn.
    red = np.array([168, 34, 30.0])
    long = side == 1
    u, v = np.where(way[:, 1] < 0, at[:, 0], -at[:, 0]), at[:, 2]
    ink = written(u, v, [("MIE GORENG", (-0.118, 0.150), 0.040, "Anton-Regular.ttf"), ("isi 40 x 85 g", (-0.118, 0.112), 0.017, "texgyreheros-bold.otf")])
    band = smooth(0.0006, -0.0006, np.abs(v - 0.072) - 0.010) * (np.abs(u) < 0.185)
    frame = smooth(0.0004, -0.0004, np.abs(np.maximum(np.abs(u - 0.135) / 0.040, np.abs(v - 0.160) / 0.040) - 1) * 0.040 - 0.0014)
    arrow = np.maximum((np.abs(u - 0.135) < 0.0055) & (v > 0.130) & (v < 0.172), (np.abs(u - 0.135) < (0.190 - v) * 0.85) & (v > 0.168) & (v < 0.190)).astype(np.float32)
    ink = np.maximum(np.maximum(ink, band), np.maximum(frame, arrow)) * long
    us = np.where(way[:, 0] > 0, at[:, 1], -at[:, 1])
    ends = np.maximum(written(us, v, [("MIE GORENG", (-0.092, 0.145), 0.031, "Anton-Regular.ttf"), ("40 PCS", (-0.040, 0.105), 0.020, "Anton-Regular.ttf")]), smooth(0.0006, -0.0006, np.abs(v - 0.072) - 0.010) * (np.abs(us) < 0.130)) * (side == 0)
    worn_off = np.clip(0.88 + 0.35 * fibre - 0.5 * smooth(0.5, 1.1, blot), 0, 1)
    colour = mixed(colour, red, np.maximum(ink, ends) * worn_off)
    rough = 0.88 - 0.05 * fibre
    # Brown tape along the gap, that goes down over both ends.
    tape = smooth(0.0005, -0.0005, np.abs(at[:, 1] + 0.002 * noise(at, 0.2, 8)) - 0.024) * (top | ((side == 0) & (at[:, 2] > high - 0.055 - 0.0012 * np.abs(((at[:, 1] / 0.0022) % 2) - 1))))
    bubbles = noise(at, (0.026, 0.007, 0.02), 9)
    colour = mixed(colour, np.array([150, 104, 58.0]) * (1 + 0.14 * smooth(0.1, 0.6, bubbles))[:, None], 0.86 * tape)
    rough = mixed(rough, 0.20 + 0.14 * smooth(0, 0.6, bubbles), tape)
    out += 0.00016 * tape * (1 + bubbles)
    out *= smooth(0.0, 0.004, at[:, 2])
    model.add(at + way * out[:, None], faces, colour, rough, 0.0, few)
    return model


# ------------------------------------------------------------------------------------------------ rice


def sack():
    """A sack of 25 kg of rice that lies on its side: woven white plastic with a print, sewn at both ends."""
    model = Fine()
    x, y, high = 0.335, 0.205, 0.128

    def shape(u, v, grain):
        """`u` runs along it from -1 to 1, and `v` around it."""
        turn = v * 2 * np.pi
        across, up = np.cos(turn), np.sin(turn)
        # Full in its middle, flat where it is sewn. Its foot has sunk flat onto what is below it.
        full = np.clip(1 - np.abs(u) ** 3.4, 0, 1) ** 0.62
        wide = y * (0.93 + 0.07 * full)
        at = np.stack([x * u, np.sign(across) * np.abs(across) ** 0.72 * wide, 0 * u], -1)
        thick = 0.5 * high * full + 0.0035
        top = np.sign(up) * np.abs(up) ** 0.80 * thick
        at[..., 2] = np.maximum(top + 0.5 * high, 0.012 + 0.030 * (1 - full))
        at[..., 2] = np.where(up < 0, 0.5 * high - (0.5 * high - 0.002 - 0.040 * (1 - full) ** 1.5) * np.abs(up) ** 0.35, at[..., 2])
        if grain:
            p = at.copy()
            lumps = clouds(p, (0.10, 0.09, 0.09), 4, 1) * 0.0060 + clouds(p, 0.030, 3, 2) * 0.0016
            pulls = 0.0042 * np.sin(p[..., 1] / 0.0115 + 2.0 * noise(p, 0.06, 3)) * smooth(0.60, 0.97, np.abs(u)) * smooth(1.0, 0.95, np.abs(u))
            at[..., 2] += (lumps + pulls) * np.where(up > -0.2, 1, 0) * full
            at[..., 1] += np.sign(across) * np.abs(across) * lumps
        return at

    rows, around = 620, 760
    u, v = np.meshgrid(np.linspace(-1, 1, rows), np.linspace(0, 1, around, endpoint=False), indexing="ij")
    at = shape(u, v, True).reshape(-1, 3)
    faces = net(rows, around, True)
    s, t = np.meshgrid(np.array([-1, -0.96, -0.86, -0.62, -0.25, 0.25, 0.62, 0.86, 0.96, 1]), np.linspace(0, 1, 16, endpoint=False), indexing="ij")
    few = shape(s, t, False).reshape(-1, 3), net(10, 16, True)
    way = facing(at, faces)
    # Flat bands of plastic, over and under each other.
    a, b = at[:, 0] / 0.0026, np.arctan2(at[:, 2] - 0.5 * high, at[:, 1]) * 0.13 / 0.0026
    over = (np.floor(a) + np.floor(b)) % 2
    ridge = np.where(over > 0, np.abs(np.sin(np.pi * a)), np.abs(np.sin(np.pi * b)))
    dirt = np.clip(0.30 * smooth(0.1, 0.9, clouds(at, 0.08, 5, 5)) + 0.30 * smooth(0.030, 0.0, at[:, 2]), 0, 1)
    colour = np.array([226, 224, 214.0]) * (0.93 + 0.07 * ridge)[:, None]
    up = way[:, 2] > 0.15
    p, q = at[:, 0], at[:, 1]
    # The print lies on its upper side: a green field with a yellow rim, ears of rice and its name.
    field = np.maximum(np.abs(p) / 0.215, np.abs(q) / 0.128)
    round_ = np.hypot(np.maximum(np.abs(p) - 0.175, 0), np.maximum(np.abs(q) - 0.088, 0)) - 0.038
    green = smooth(0.0006, -0.0006, round_)
    rim = smooth(0.0006, -0.0006, np.abs(round_ + 0.006) - 0.0022)
    colour = mixed(colour, (22, 104, 58), green * up)
    colour = mixed(colour, (240, 196, 60), rim * up)
    ink = written(p, q, [("BERAS SUPER", (-0.158, 0.006), 0.050, "Anton-Regular.ttf")])
    small = written(p, q, [("panen nirwana", (-0.158, -0.032), 0.020, "texgyreheros-bold.otf"), ("25 kg", (0.060, -0.080), 0.036, "Anton-Regular.ttf")])
    colour = mixed(colour, (250, 248, 238), ink * up)
    colour = mixed(colour, (250, 214, 90), small * up)
    for k in range(9):
        for m in (-1, 1):
            cx, cy = -0.120 + 0.017 * k, -0.070 + 0.0009 * (k - 4) ** 2 + m * 0.0055
            grain = np.hypot((p - cx) * 0.8 - m * (q - cy) * 0.5, (q - cy) * 1.9 + m * (p - cx) * 0.5) - 0.0062
            colour = mixed(colour, (240, 196, 60), smooth(0.0004, -0.0004, grain) * up)
    colour = colour * (0.95 + 0.05 * ridge)[:, None]
    colour = mixed(colour, (138, 118, 92), 0.55 * dirt)
    # Where it is sewn: a double fold and a red thread.
    fold = smooth(0.955, 0.965, np.abs(at[:, 0]) / x)
    thread = np.exp(-(((np.abs(at[:, 0]) - 0.972 * x) / 0.0011) ** 2)) * (np.sin(at[:, 1] / 0.0022) > -0.3)
    colour = mixed(mixed(colour, (206, 203, 190), 0.5 * fold), (178, 30, 34), 0.9 * thread)
    model.add(at + way * (0.00016 * ridge)[:, None], faces, colour, 0.46 + 0.25 * dirt + 0.08 * (1 - ridge), 0.0, few)
    return model


# ------------------------------------------------------------------------------------------------ fruit


def crate(kind):
    """A crate of coloured plastic with open sides, as they come from the market, and fruit in it."""
    model = Fine()
    x, y, high, thick = 0.250, 0.170, 0.235, 0.0045
    paint = {"oranges": (30, 84, 148), "mangoes": (178, 44, 34)}[kind]
    plastic = lambda made, seed, **more: put(model, made, paint, 0.42, 0.0, seed, dirty=0.35, faded=0.08, low=0.05, **more)
    plastic(box((-x, -y, 0.0), (x, y, 0.006), 0.0015, few=False, step=0.0022), 1)
    seed = 2
    for low, up in ((0.0, 0.030), (0.080, 0.094), (0.140, 0.154), (0.205, high)):
        for side in (-1, 1):
            face = sorted((side * y, side * (y - thick)))
            plastic(box((-x, face[0], low), (x, face[1], up), 0.0014, few=False, step=0.0016), seed)
            face = sorted((side * x, side * (x - thick)))
            plastic(box((face[0], -y, low), (face[1], y, up), 0.0014, few=False, step=0.0016), seed + 1)
            seed += 2
    for side in (-1, 1):
        for at in np.linspace(-x + 0.012, x - 0.012, 8):
            face = sorted((side * (y + 0.001), side * (y - thick - 0.001)))
            plastic(box((at - 0.007, face[0], 0.002), (at + 0.007, face[1], high - 0.004), 0.0014, few=False, step=0.0018), seed)
            seed += 1
        for at in np.linspace(-y + 0.012, y - 0.012, 6):
            face = sorted((side * (x + 0.001), side * (x - thick - 0.001)))
            plastic(box((face[0], at - 0.007, 0.002), (face[1], at + 0.007, high - 0.004), 0.0014, few=False, step=0.0018), seed)
            seed += 1
    # A rim that bends outwards, by which one carries it.
    for low, up in (((-x - 0.007, -y - 0.007, high - 0.012), (x + 0.007, -y, high)), ((-x - 0.007, y, high - 0.012), (x + 0.007, y + 0.007, high)), ((-x - 0.007, -y, high - 0.012), (-x, y, high)), ((x, -y, high - 0.012), (x + 0.007, y, high))):
        plastic(box(low, up, 0.0016, few=False, step=0.0018), seed)
        seed += 1
    # Fruit in layers, each one in the gaps of the one below, and heaped up in the middle.
    size = {"oranges": 0.034, "mangoes": 0.036}[kind]
    long = {"oranges": 0.94, "mangoes": 1.45}[kind]
    step = 2.05 * size
    count = 0
    for layer in range(4):
        z = 0.085 + 0.052 * layer
        inset = 0.0 if layer < 3 else 0.055
        for i, fx in enumerate(np.arange(-x + 0.012 + size * long + inset, x - 0.010 - size * long * 0.9 - inset, step * (1.0 if long < 1 else 1.42))):
            for j, fy in enumerate(np.arange(-y + 0.010 + size + inset, y - size - inset + 0.004, step)):
                shift = (layer % 2) * 0.5 * step
                place = np.array([fx + shift * 0.8, fy + shift * 0.6, z]) + DICE.uniform(-0.006, 0.006, 3)
                place[0] = np.clip(place[0], -x + 0.012 + size * long, x - 0.012 - size * long)
                place[1] = np.clip(place[1], -y + 0.010 + size, y - 0.010 - size)
                if layer < 2 and np.abs(place[0]) < x - 0.09 and np.abs(place[1]) < y - 0.075:
                    # Nobody sees those in its middle.
                    continue
                fruit(model, kind, place, size * DICE.uniform(0.92, 1.08), long, count, layer >= 2)
                count += 1
    return model


def fruit(model, kind, place, size, long, seed, seen):
    rows, around = (58, 84) if seen else (34, 48)
    up, turn = np.meshgrid(np.linspace(0, np.pi, rows), np.linspace(0, 2 * np.pi, around, endpoint=False), indexing="ij")
    a, b = np.meshgrid(np.linspace(0, np.pi, 6), np.linspace(0, 2 * np.pi, 8, endpoint=False), indexing="ij")
    axis = np.array([DICE.uniform(-1, 1), DICE.uniform(-1, 1), DICE.uniform(0.2, 1)]) if kind == "oranges" else np.array([1.0, DICE.uniform(-0.6, 0.6), DICE.uniform(-0.25, 0.25)])
    axis /= np.linalg.norm(axis)
    side = np.cross(axis, [0, 1.0, 0.2])
    side /= np.linalg.norm(side)
    other = np.cross(axis, side)

    def body(p, q, grain):
        out = np.stack([np.sin(p) * np.cos(q), np.sin(p) * np.sin(q), np.cos(p)], -1)
        if kind == "mangoes":
            # One end is thicker, and it bends a little.
            fat = 1 + 0.16 * out[..., 2]
            flat = out * [size * 0.98, size * 0.84, size * long]
            flat[..., :2] *= fat[..., None]
            flat[..., 0] += 0.20 * size * out[..., 2] ** 2
        else:
            dimple = 1 - 0.11 * np.exp(-((p / 0.32) ** 2))
            flat = out * size * [1, 1, long] * dimple[..., None]
        if grain:
            flat = flat * (1 + (0.012 * clouds(out * size + seed, 0.02, 3, seed) + (0.008 * noise(out * size + seed, 0.0022, seed) if kind == "oranges" else 0)))[..., None]
        return (flat[..., :1] * side + flat[..., 1:2] * other + flat[..., 2:] * axis + place).reshape(-1, 3), out.reshape(-1, 3)

    at, out = body(up, turn, True)
    few, _ = body(a, b, False)
    spots = clouds(out * size + 3.1 * seed, 0.018, 4, seed)
    if kind == "oranges":
        ripe = np.clip(DICE.uniform(0.35, 1.1) + 0.35 * spots, 0, 1)
        colour = mixed(np.array([122, 142, 44.0]), np.array([232, 130, 28.0]), ripe)
        pores = smooth(0.25, 0.75, noise(out * size + seed, 0.0016, seed + 1))
        colour = colour * (1 - 0.13 * pores)[:, None]
        stem = smooth(0.985, 0.996, out[:, 2])
        colour = mixed(colour, (96, 104, 48), stem)
        rough = 0.40 + 0.1 * pores
    else:
        ripe = np.clip(DICE.uniform(-0.1, 0.9) + 0.45 * out[:, 0] * DICE.choice([-1, 1]) + 0.3 * spots, 0, 1)
        colour = mixed(np.array([92, 128, 48.0]), np.array([224, 164, 44.0]), ripe)
        colour = mixed(colour, (186, 72, 40), 0.55 * smooth(0.55, 1.1, ripe + 0.5 * out[:, 2]))
        colour = mixed(colour, (58, 48, 30), 0.7 * smooth(0.60, 0.80, noise(out * size + seed, 0.0042, seed + 2)))
        colour = mixed(colour, (92, 66, 40), smooth(0.975, 0.99, out[:, 2]))
        rough = 0.36 + 0.06 * spots
    model.add(at, net(rows, around, True)[:, ::-1], colour, rough, 0.0, (few, net(6, 8, True)[:, ::-1]) if seen or DICE.random() < 0.7 else False)


def main():
    path = begin()
    name = os.path.splitext(os.path.basename(path))[0]
    made = {"gallon": gallon, "carton": carton, "ricesack": sack, "oranges": lambda: crate("oranges"), "mangoes": lambda: crate("mangoes")}[name]()
    made.save(path)


if __name__ == "__main__":
    main()
