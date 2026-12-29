"""The three pistols and the hand grenade that one can buy, with names of our own. Each is built as large as life
from the parts that a real one has: a slide with a barrel in it, a frame, a drum, a magazine. What moves on its own in
the game is a model of its own, in the same place as in the whole weapon.

The muzzle looks along -y, z is up, and a body is told in millimetres from the middle of the barrel: see solid.py.
In the end the middle of the fist that holds it lies at the origin.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import Fine, clouds, net, pipe  # noqa: E402
from shape import begin, smooth, through  # noqa: E402
from solid import Space, bent, both, checks, edges, either, less, letters, ribs  # noqa: E402

# Where the middle of the fist is around each of them, how far back and how far up from the middle of the barrel.
HOLDS = {"cakar": (24.0, -62.0), "badak": (27.0, -62.0), "kancil": (47.0, -58.0), "nanas": (0.0, 0.0)}
WHITE = (228, 226, 214)


def aged(points, faces, at, base, worn, rough, metal, seed=0, wide=0.7, wears=1.0, dust=0.5):
    """Colours of something that has been in many hands: bright along its edges, dull and dark in its corners, with
    fine scratches along it. `at` are the points in millimetres."""
    edge, _ = edges(points * 1000, faces, wide)
    patches = clouds(at, 14.0, 3, seed + 3)
    along = clouds(at, (0.7, 9.0, 0.7), 2, seed + 5)
    bright = np.clip(smooth(0.05, 0.22, edge + 0.035 * patches + 0.03 * along) * wears, 0, 1)
    deep = smooth(-0.05, -0.30, edge)
    base, worn = np.asarray(base, float), np.asarray(worn, float)
    tone = 1 + 0.05 * patches + 0.05 * along
    colour = base * tone[:, None]
    colour += (worn - colour) * bright[:, None]
    colour *= (1 - 0.45 * deep)[:, None]
    shine = rough + 0.05 * patches + 0.05 * along - 0.12 * bright + 0.25 * dust * deep
    return colour, np.clip(shine, 0.16, 0.95), np.clip(metal * (1 - 0.5 * deep), 0, 1)


class Weapon:
    """Collects the parts of one."""

    def __init__(self, name, grain):
        self.holds, self.grain, self.fine = np.array([0.0, *HOLDS[name]]), grain, Fine()

    def place(self, points):
        return (points - self.holds) * 0.001

    def body(self, low, high, shape, few, colour, grain=None):
        """`few` triangles of it are drawn, and `colour` tells for its points in millimetres what they look like."""
        space = Space(low, high, grain or self.grain)
        points, faces = space.surface(shape)
        placed = self.place(points)
        look = colour(placed, faces, points)
        self.fine.add(placed, faces, *look, drawn=few)

    def line(self, line, thick, colour, rough, metal, around=16, closed=False, drawn=None):
        points, faces = pipe(np.asarray(line, float), thick, around, closed)
        few = pipe(np.asarray(line, float)[:: drawn or 1], np.broadcast_to(thick, len(line))[:: drawn or 1], 6, closed)
        self.fine.add(self.place(points), faces, colour, rough, metal, (self.place(few[0]), few[1]))


def painted(look, mask, colour, rough, metal):
    """Another paint where `mask` is 1."""
    shades, shine, metals = look
    mask = np.asarray(mask, float)
    return shades + (np.asarray(colour, float) - shades) * mask[:, None], shine + (rough - shine) * mask, metals + (metal - metals) * mask


# ------------------------------------------------------------------------------------------------ a service pistol

CAKAR_GRIP = np.concatenate([
    bent([(-6, -27), (-5.6, -38), (-3.2, -48), (-0.8, -62), (3.2, -80), (7.6, -98), (11.0, -113)], 5), [(11.0, -118.4), (54.0, -118.4)],
    bent([(53.2, -112), (50.0, -98), (45.4, -80), (41.4, -64), (37.8, -50), (36.8, -41), (40.0, -33.5), (45.6, -28.8), (51.6, -26.0), (54.6, -22.4)], 5), [(54.6, -16.0), (-6.0, -16.0)]])
CAKAR_GUARD = np.concatenate([[(-62, -22)], bent([(-60.4, -31), (-58.0, -42), (-55.0, -51), (-48.5, -56), (-34.0, -57.8), (-18.0, -57.2), (-6.0, -54.6), (2.0, -48.0)], 5), [(2.0, -22.0)]])
CAKAR_HOLE = bent([(-51.0, -30.0), (-51.8, -40.0), (-49.6, -48.6), (-42.6, -52.6), (-30.0, -53.4), (-16.0, -52.6), (-8.8, -47.6), (-6.8, -40.0), (-8.4, -32.0), (-14.0, -28.6), (-30.0, -28.4), (-46.0, -28.4)], 5, True)


def cakar_slide(it):
    body = both(it.plate([(-114.5, -13.6), (-114.5, 6.0), (-110.6, 10.2), (55.0, 10.2), (57.5, 7.6), (57.5, -13.6)], 13.0, 0.7),
                it.front([(-12.9, -14.6), (-12.9, 5.2), (-8.4, 10.2), (8.4, 10.2), (12.9, 5.2), (12.9, -14.6)]), 0.9)
    # Grooves for the fingers at both ends of it.
    slant = it.y + 0.27 * it.z
    band = lambda a, b: smooth(a - 0.2, a + 0.2, slant) * smooth(b + 0.2, b - 0.2, slant)
    body = body + 0.95 * ribs(slant - 32.0, 3.7, 1.9) * band(30.2, 53.4) * smooth(9.4, 8.6, it.z)
    body = body + 0.95 * ribs(slant + 105.0, 3.7, 1.9) * band(-107.0, -88.0) * smooth(9.4, 8.6, it.z) * smooth(11.6, 12.4, np.abs(it.x))
    # The port through which the shells leave, on its right, and what pulls them out behind it.
    body = less(body, it.box((-20, -24, 0.4), (4.6, 12, 20), 1.4), 0.5)
    body = body + 0.4 * smooth(0.25, -0.1, np.maximum(np.abs(it.side([(13.4, 1.6), (26.0, 1.6), (26.0, 5.0), (13.4, 5.0)])) - 0.28, it.x))
    body = less(body, it.rod(7.3, at=(0, 0), ends=(-130, -96)), 0.5)
    body = less(body, it.rod(3.9, at=(0, -9.4), ends=(-130, -96)), 0.4)
    for side in (1, -1):
        body = body + 0.32 * smooth(0.12, -0.12, it.word("CAKAR 9", (-78.0 if side > 0 else -30.0, -4.6), 6.4, side)) * (it.x * side > 6)
    # The sights.
    body = either(body, it.plate([(-108.6, 9.0), (-107.0, 14.0), (-101.6, 14.6), (-101.0, 9.0)], 1.75, 0.35), 0.4)
    rear = less(it.plate([(37.0, 9.0), (39.4, 14.9), (47.2, 14.9), (48.2, 9.0)], 9.4, 0.5), it.box((-1.75, 30, 12.0), (1.75, 80, 30), 0.1))
    return either(body, rear, 0.4)


def cakar_frame(it):
    receiver = it.plate([(-108, -14.0), (-108, -21.5), (-105.5, -26.2), (-60, -26.6), (-50, -27.6), (-4, -27.6), (34, -27), (46, -24.6), (53.4, -19.5), (54.4, -14.0)], 12.6, 2.2)
    guard = less(it.plate(CAKAR_GUARD, 6.4, 2.2), it.side(CAKAR_HOLE), 1.8)
    grip = it.plate(CAKAR_GRIP, 15.2, 8.8)
    body = either(either(receiver, guard, 3.0), grip, 3.2)
    # A rail for a lamp below its front end.
    for y in (-96.5, -84.5, -72.5):
        body = less(body, it.box((-20, y - 2.4, -40), (20, y + 2.4, -24.4), 0.3), 0.3)
    body = body + 1.1 * smooth(1.3, 0.8, np.abs(it.z + 20.6)) * smooth(-63.0, -64.0, it.y) * smooth(10, 11, np.abs(it.x))
    # The grip is rough where the hand is.
    inner = it.side(CAKAR_GRIP)
    zone = smooth(-1.9, -2.6, inner) * smooth(-45.0, -46.0, it.z) * smooth(-114.0, -113.0, it.z)
    straps = smooth(-47.0, -48.0, it.z) * smooth(-113.0, -112.0, it.z) * smooth(-1.6, -0.8, inner) * smooth(1.4, 0.7, inner) * smooth(9.5, 8.0, np.abs(it.x))
    along = it.z - 0.27 * it.y
    body = body - 0.42 * zone * smooth(11.5, 13.2, np.abs(it.x)) * checks(it.y + 0.27 * it.z, along, 1.7) - 0.42 * straps * checks(it.x, along, 1.7)
    body = less(body, it.plate([(14.5, -130), (14.0, -104), (45.5, -104), (50.0, -130)], 11.2, 1.5), 0.6)
    for y, z, thick in ((-27, -21.2, 1.8), (9, -20.6, 1.8), (-45, -18.8, 1.3)):
        body = body + 0.4 * smooth(0.12, -0.12, np.hypot(it.y - y, it.z - z) - thick)
    return body


def cakar_little(it):
    """Of steel: the lever that holds the slide, the button that lets go of the magazine, the catch in front."""
    stop = it.plate([(-20, -15.0), (-20.5, -18.0), (6, -20.6), (17.5, -20.6), (18.5, -15.4), (8, -14.8)], 1.1, 0.4, 13.2)
    stop = stop + 0.35 * ribs(it.y - 8, 1.9, 0.8) * smooth(5, 6, it.y)
    button = it.rod(4.3, "x", (3.4, -39.6), (12.0, 16.2), 0.7)
    button = button + 0.35 * ribs(it.y + it.z, 1.7, 0.7)
    catch = it.plate([(-45.0, -17.8), (-45.0, -15.0), (-36.5, -15.0), (-36.5, -17.8)], 13.5, 0.4)
    return np.minimum(np.minimum(stop, button), catch)


TRIGGER = [(-33.2, -25.0), (-24.0, -25.0), (-24.8, -33.0), (-27.6, -40.5), (-33.2, -47.6), (-36.2, -47.2), (-35.2, -43.2), (-32.8, -38.0), (-32.2, -32.0)]


def cakar(part, grain):
    out = Weapon("cakar", grain)
    steel = lambda seed: lambda placed, faces, at: aged(placed, faces, at, (44, 46, 50), (134, 136, 140), 0.40, 0.85, seed)
    plastic = lambda placed, faces, at: aged(placed, faces, at, (30, 31, 34), (52, 53, 56), 0.62, 0.0, 9, wears=0.5)
    if part in ("slide", "all"):
        def look(placed, faces, at):
            whole = steel(1)(placed, faces, at)
            x, y, z = at.T
            dots = np.minimum(np.hypot(x, z - 12.9) + 9 * (np.abs(y + 101.3) > 0.9), np.minimum(*(np.hypot(x - it, z - 13.1) for it in (-5.1, 5.1))) + 9 * (np.abs(y - 47.8) > 0.9))
            whole = painted(whole, smooth(1.05, 0.75, dots), WHITE, 0.5, 0.0)
            words = np.full(len(at), 9.0)
            for side, start in ((1, -78.0), (-1, -30.0)):
                far = word_at(y, z, "CAKAR 9", (start, -4.6), 6.4, side)
                words = np.where(x * side > 6, far, words)
            return painted(whole, smooth(0.15, -0.15, words) * 0.75, (186, 186, 180), 0.55, 0.2)
        out.body((-14.5, -117, -16), (14.5, 60, 17), cakar_slide, 1700, look)
    if part in ("frame", "all"):
        out.body((-17, -110, -121), (17, 58, -12.5), cakar_frame, 3000, lambda *it: painted(plastic(*it), pins(it[2], ((-27, -21.2, 1.7), (9, -20.6, 1.7), (-45, -18.8, 1.2))), (120, 122, 126), 0.35, 0.9))
        out.body((-15, -48, -46), (17.5, 21, -13), cakar_little, 420, steel(4))
        out.body((-5, -39, -50), (5, -22, -23), lambda it: either(it.plate(TRIGGER, 3.7, 1.3), it.plate([(y - 0.9, z - 0.2) for y, z in TRIGGER], 1.2, 0.5), 0.2), 200, plastic)
        barrel = lambda it: less(either(it.rod(6.9, ends=(-115.7, 20), round=0.9), it.box((-9.0, -23.6, -8), (9.0, 11.6, 9.7), 1.1), 0.5), it.rod(4.5, ends=(-140, -80)), 0.7)
        bright = lambda placed, faces, at: painted(aged(placed, faces, at, (112, 114, 118), (170, 172, 176), 0.32, 0.95, 6), smooth(5.2, 4.6, np.hypot(at[:, 0], at[:, 2])) * (at[:, 1] < -78), (14, 14, 15), 0.8, 0.0)
        out.body((-10, -117, -9), (10, 14, 11), barrel, 420, bright)
        out.body((-5, -115, -14), (5, -90, -5), lambda it: less(it.rod(3.3, at=(0, -9.4), ends=(-113.4, -60), round=0.6), it.rod(1.4, at=(0, -9.4), ends=(-130, -111.5)), 0.2), 100, steel(7))
    if part in ("clip", "all"):
        clip(out, [(-0.6, -28), (17.4, -118.6), (49.2, -118.6), (31.2, -28)], 10.6, [(9.4, -118.6), (55.0, -118.6), (58.4, -126.8), (6.6, -126.8), (7.4, -122.0)], 14.3)
    return out.fine


def clip(out, outline, half, foot, wide, brass=(206, 160, 84)):
    """A magazine with its rounds in it, and the foot that closes it."""
    steel = lambda placed, faces, at: aged(placed, faces, at, (58, 60, 64), (140, 142, 146), 0.36, 0.9, 12)
    ys, zs = [it[0] for it in outline], [it[1] for it in outline]
    out.body((-half - 1, min(ys) - 1, min(zs) - 1), (half + 1, max(ys) + 1, max(zs) + 1), lambda it: it.plate(outline, half, 3.6), 300, steel)
    # The next round lies on top.
    up, at = max(zs) + 2.2, 0.5 * (outline[0][0] + outline[-1][0])
    shape = lambda it: either(it.rod(4.9, at=(0, up), ends=(at - 6, at + 12), round=0.5), it.rod(4.5, at=(0, up), ends=(at - 15, at - 2), round=4.2), 0.2)
    look = lambda placed, faces, points: painted(aged(placed, faces, points, brass, (238, 206, 140), 0.26, 1.0, 15), points[:, 1] < at - 6.4, (150, 92, 62), 0.34, 0.95)
    out.body((-6, at - 17, up - 6), (6, at + 14, up + 6), shape, 160, look)
    ys, zs = [it[0] for it in foot], [it[1] for it in foot]
    plastic = lambda placed, faces, at: aged(placed, faces, at, (26, 27, 30), (48, 49, 52), 0.6, 0.0, 13, wears=0.5)
    out.body((-wide - 1, min(ys) - 1, min(zs) - 1), (wide + 1, max(ys) + 1, max(zs) + 1), lambda it: it.plate(foot, wide, 2.4), 220, plastic)


def pins(at, places):
    """Where the ends of pins are."""
    far = np.min([np.hypot(at[:, 1] - y, at[:, 2] - z) - thick for y, z, thick in places], axis=0)
    return smooth(0.15, -0.15, far)


def word_at(y, z, text, start, high, side):
    """How far places on a side are outside of some letters."""
    step = 0.1
    ys, zs = np.arange(start[0] - 100, start[0] + 100, step, dtype=np.float32), np.arange(start[1] - 3, start[1] + high + 3, step, dtype=np.float32)
    held = letters(ys, zs, text, start, high, side, "texgyreheros-bold.otf")
    i, j = np.round((y - ys[0]) / step).astype(int), np.round((z - zs[0]) / step).astype(int)
    inside = (i >= 0) & (i < len(ys)) & (j >= 0) & (j < len(zs))
    return np.where(inside, held[np.clip(i, 0, len(ys) - 1), np.clip(j, 0, len(zs) - 1)], 9.0)


# ------------------------------------------------------------------------------------------------ a heavy pistol

BADAK_GRIP = np.concatenate([
    bent([(-1.0, -24), (-0.6, -42), (4.0, -66), (10.2, -92), (15.2, -112)], 6), [(15.2, -116.2), (58.4, -116.2)],
    bent([(57.4, -110), (51.6, -90), (46.6, -70), (43.4, -53), (43.6, -41), (48.4, -33.0), (57.0, -28.4), (66.0, -26.2), (69.4, -23.0), (65.0, -18.4)], 5), [(52.0, -12.0), (-1.0, -12.0)]])
BADAK_GUARD = np.concatenate([[(-50, -19)], bent([(-50, -30), (-48.4, -42), (-42.4, -50.2), (-30, -53.4), (-16, -52.6), (-4, -49.0), (3, -43.6)], 6), [(3, -19)]])
BADAK_HOLE = bent([(-43.4, -26.4), (-43.6, -34), (-41.0, -42.6), (-33.0, -47.6), (-20.0, -48.4), (-9.0, -45.0), (-4.6, -38.0), (-4.4, -30.0), (-8.0, -26.6), (-26.0, -26.2)], 6, True)
PANEL = np.concatenate([bent([(8.6, -43.0), (12.4, -64), (18.6, -90), (22.8, -108.4)], 6), [(24.4, -110.6), (51.0, -110.6)], bent([(51.6, -108.6), (46.8, -90), (41.8, -69), (38.2, -51), (34.0, -42.0), (14.0, -40.0)], 6)])


def badak_slide(it):
    round_top = np.hypot(it.x, np.maximum(it.z - 0.9, 0)) - 11.7
    body = both(it.plate([(-127, -11.4), (-127, 11.6), (-125.6, 13.4), (60.2, 13.4), (62.0, 11.6), (62.0, -11.4)], 12.6, 0.4), np.maximum(round_top, -11.4 - it.z), 0.7)
    tunnel = both(np.hypot(it.x, np.minimum(it.z + 13.0, 0)) - 8.7, np.maximum(np.maximum(-126.8 - it.y, it.y + 88), it.z), 0.5)
    body = either(body, tunnel, 0.8)
    body = body + 0.75 * ribs(it.y - 33.0, 2.5, 1.2, 0.2) * smooth(31.6, 32.0, it.y) * smooth(58.2, 57.8, it.y) * smooth(8.6, 7.8, it.z)
    body = less(body, it.box((-20, -20, 1.4), (3.6, 21, 30), 1.6), 0.5)
    body = less(body, it.rod(9.5, ends=(-140, -110)), 0.5)
    body = less(body, it.rod(6.8, at=(0, -13.0), ends=(-140, -110)), 0.4)
    for side in (1, -1):
        body = body + 0.32 * smooth(0.12, -0.12, it.word("BADAK 45", (-82.0 if side > 0 else -26.0, -6.4), 7.0, side)) * (it.x * side > 6)
    body = either(body, it.plate([(-117, 11.4), (-111, 16.4), (-107.6, 16.6), (-106.4, 11.4)], 1.6, 0.3), 0.5)
    rear = less(it.plate([(41, 11.4), (44.6, 17.0), (52.6, 17.0), (56, 11.4)], 8.2, 0.5), it.box((-1.7, 30, 14.0), (1.7, 90, 30), 0.1))
    return either(body, rear, 0.5)


def badak_frame(it):
    receiver = it.plate([(-86, -11.6), (-86, -20.4), (-52, -21.8), (-46, -23.4), (10, -25.4), (40, -24.4), (63, -17), (63, -11.6)], 9.9, 1.6)
    tunnel = both(np.hypot(it.x, np.minimum(it.z + 13.0, 0)) - 8.7, np.maximum(np.maximum(-86.0 - it.y, it.y + 46), it.z + 11.6), 0.4)
    guard = less(it.plate(BADAK_GUARD, 5.4, 1.8), it.side(BADAK_HOLE), 1.6)
    body = either(either(either(receiver, tunnel, 1.0), guard, 2.4), it.plate(BADAK_GRIP, 9.9, 4.2), 2.4)
    inner = it.side(BADAK_GRIP)
    straps = smooth(-46.0, -47.0, it.z) * smooth(-112.0, -111.0, it.z) * smooth(-2.0, -1.0, inner) * smooth(1.4, 0.7, inner) * smooth(7.6, 6.4, np.abs(it.x))
    body = body - 0.4 * straps * checks(it.x, it.z - 0.24 * it.y, 1.6)
    body = less(body, it.plate([(20.0, -130), (19.6, -104), (47.0, -104), (53.0, -130)], 7.2, 1.2), 0.5)
    return body


def badak_little(it):
    lever = it.plate([(31, -12.6), (31, -16.4), (43, -19.4), (54, -18.4), (57.4, -14.8), (54, -11.8)], 1.9, 0.6, 11.5) + 0.35 * ribs(it.y - 44, 1.9, 0.8) * smooth(42, 43, it.y)
    stop = it.plate([(-36, -13.4), (-36, -17.0), (8, -18.6), (18, -15.6), (14, -12.2), (2, -13.0)], 1.4, 0.5, 11.0) + 0.35 * ribs(it.y - 6, 1.8, 0.8) * smooth(4, 5, it.y)
    button = it.rod(3.8, "x", (7.4, -36.0), (8.0, 13.0), 0.6) + 0.35 * ribs(it.y + it.z, 1.6, 0.7)
    # The hammer is cocked: a ring on a shank behind the slide.
    hammer = either(it.rod(5.4, "x", (72.6, 1.6), (-3.3, 3.3), 0.7), it.plate([(62, -20), (59, -12), (68.4, 4.0), (74.6, -2.6), (68, -17)], 3.3, 0.7), 1.0)
    hammer = less(hammer, it.rod(2.5, "x", (72.6, 1.6), (-9, 9)), 0.5)
    return np.minimum(np.minimum(np.minimum(lever, stop), button), hammer)


def badak(part, grain):
    out = Weapon("badak", grain)
    black = lambda seed: lambda placed, faces, at: aged(placed, faces, at, (40, 42, 47), (150, 152, 156), 0.38, 0.9, seed)
    silver = lambda seed: lambda placed, faces, at: aged(placed, faces, at, (152, 154, 158), (206, 208, 210), 0.30, 1.0, seed, dust=0.8)
    if part in ("slide", "all"):
        def look(placed, faces, at):
            whole = silver(21)(placed, faces, at)
            x, y, z = at.T
            sights = smooth(12.6, 13.4, z)
            whole = painted(whole, sights, (38, 40, 44), 0.45, 0.8)
            words = np.full(len(at), 9.0)
            for side, start in ((1, -82.0), (-1, -26.0)):
                words = np.where(x * side > 6, word_at(y, z, "BADAK 45", (start, -6.4), 7.0, side), words)
            return painted(whole, smooth(0.15, -0.15, words) * 0.85, (34, 35, 38), 0.6, 0.4)
        out.body((-13.5, -129, -23.5), (13.5, 64, 19), badak_slide, 1800, look)
    if part in ("frame", "all"):
        out.body((-11.5, -88, -118), (11.5, 72, -10), badak_frame, 2700, black(22))
        out.body((-14, -38, -42), (14.5, 80, 9), badak_little, 640, black(23))
        def trigger(it):
            plate = it.plate([(-22.0, -26.0), (-3.0, -26.0), (-3.0, -38.0), (-17.6, -40.4), (-22.4, -45.4), (-26.0, -45.6), (-24.6, -38.0)], 3.4, 0.9)
            for y, z in ((-17.2, -33.0), (-11.4, -32.4)):
                plate = less(plate, it.rod(2.1, "x", (y, z), (-9, 9)), 0.3)
            return plate
        out.body((-4.5, -28, -47), (4.5, -1, -24), trigger, 240, silver(24))
        barrel = lambda it: less(either(either(it.rod(9.2, ends=(-128.8, -100), round=0.7), it.rod(7.4, ends=(-130.6, 24), round=0.9), 0.3), it.box((-8.4, -19.6, -8), (8.4, 20.6, 9.9), 2.0), 0.5), it.rod(5.8, ends=(-150, -80)), 0.8)
        bright = lambda placed, faces, at: painted(silver(25)(placed, faces, at), smooth(6.4, 5.9, np.hypot(at[:, 0], at[:, 2])) * (at[:, 1] < -78), (14, 14, 15), 0.8, 0.0)
        out.body((-10.5, -132, -10.5), (10.5, 26, 11), barrel, 460, bright)
        out.body((-7.5, -128, -20.5), (7.5, -104, -5.5), lambda it: it.rod(6.4, at=(0, -13.0), ends=(-126.4, -80), round=0.8) + 0.4 * ribs(np.hypot(it.x, it.z + 13.0), 2.0, 0.8) * smooth(-125.6, -126.0, it.y), 120, black(26))
        # Its grip is of wood, cut into small pyramids, with two screws on each side.
        def panels(it):
            flat = it.side(PANEL)
            both_sides = np.maximum(it.plate(PANEL, 15.4, 5.2), 9.7 - np.abs(it.x))
            rough = smooth(-2.2, -2.9, flat)
            for y, z in ((21.0, -50.0), (37.6, -101.0)):
                ring = np.hypot(it.y - y, it.z - z)
                rough = rough * smooth(6.6, 7.2, ring)
                both_sides = less(both_sides, np.maximum(ring - 3.7, 13.4 - np.abs(it.x)), 0.4)
            return both_sides - 0.40 * rough * checks(it.y + 0.24 * it.z, it.z - 0.24 * it.y, 1.75)
        def wood(placed, faces, at):
            grain_ = 0.6 * clouds(at + [0, 0, 0], (3.0, 3.4, 40.0), 3, 31) + 0.5 * clouds(at, (0.8, 0.9, 12.0), 2, 32)
            share = np.clip(0.5 + 0.42 * grain_, 0, 1)[:, None]
            edge, _ = edges(placed * 1000, faces, 0.7)
            colour = np.array([58, 24, 14]) * (1 - share) + np.array([142, 70, 36]) * share
            colour = colour * (1 + 0.5 * smooth(0.04, 0.2, edge) - 0.55 * smooth(-0.04, -0.2, edge))[:, None]
            return colour, 0.40 + 0.08 * (1 - share[:, 0]) + 0.2 * smooth(-0.04, -0.2, edge), 0.0
        out.body((-16.5, 7, -112), (16.5, 53, -38.5), panels, 900, wood)
        def screws(it):
            some = None
            for y, z in ((21.0, -50.0), (37.6, -101.0)):
                one = less(it.rod(3.5, "x", (y, z), (-14.6, 14.6), 0.6), np.maximum(np.abs((it.y - y) * 0.8 + (it.z - z) * 0.6) - 0.5, 13.8 - np.abs(it.x)), 0.1)
                one = np.maximum(one, 9.0 - np.abs(it.x))
                some = one if some is None else np.minimum(some, one)
            return some
        out.body((-15.5, 16, -106), (15.5, 42.5, -45), screws, 200, black(27))
    if part in ("clip", "all"):
        clip(out, [(13.0, -26), (21.4, -116.4), (51.6, -116.4), (42.6, -26)], 6.6, [(16.6, -116.4), (57.6, -116.4), (58.6, -121.0), (15.6, -121.0)], 9.2)
    return out.fine


# ------------------------------------------------------------------------------------------------ a small revolver

DRUM = -11.6
KANCIL_FRAME = np.concatenate([[(-26, -20), (-26, 9.8), (-23, 11.6), (24, 12.4)], bent([(30, 10.8), (37, 4.0), (42.4, -6), (45.6, -16), (46.4, -25), (43.6, -34), (37.0, -40.4), (24.0, -41.4)], 5), bent([(6, -38.6), (-10, -36.0), (-22.0, -33.0), (-26.0, -28.0)], 4)])
KANCIL_WINDOW = bent([(-17.6, 6.0), (-15.6, 7.8), (2, 7.8), (18.8, 7.8), (20.8, 5.8), (20.8, -12), (20.8, -28.6), (18.8, -30.8), (2, -30.8), (-15.6, -30.8), (-17.6, -28.6), (-17.6, -12)], 3, True)
KANCIL_GUARD = bent([(-23.6, -30), (-23.4, -40), (-18.4, -51), (-6.0, -58.0), (10.0, -58.6), (22.0, -53.6), (31.0, -44.0), (36, -34), (20, -30), (0, -28)], 5, True)
KANCIL_HOLE = bent([(-18.4, -38.0), (-14.6, -47.8), (-5.0, -53.2), (8.0, -53.8), (18.0, -49.4), (24.6, -41.6), (14.0, -40.4), (0.0, -37.2)], 5, True)
KANCIL_GRIP = bent([(31.0, -36.0), (32.6, -46.0), (30.4, -56.0), (33.0, -68.0), (36.4, -80.0), (41.4, -93.0), (50.0, -101.4), (63.0, -101.6), (73.0, -96.0), (72.0, -85.0), (65.0, -68.0), (58.4, -52.0), (54.0, -38.0), (51.0, -24.0), (46.4, -13.0), (41.0, -18.0), (36.0, -28.0)], 5, True)


def kancil_frame(it):
    frame = less(it.plate(KANCIL_FRAME, 8.4, 2.6), it.side(KANCIL_WINDOW), 1.0)
    guard = less(it.plate(KANCIL_GUARD, 4.6, 1.8), it.side(KANCIL_HOLE), 1.6)
    body = either(frame, guard, 2.0)
    # What is behind the drum, and the barrel with its rib and the case for the rod below it.
    shield = both(it.rod(17.6, at=(0, DRUM), ends=(21.0, 28.0), round=1.6), np.abs(it.x) - 15.6, 1.0)
    body = either(body, both(shield, -30.4 - it.z, 0.6), 1.6)
    barrel = either(it.rod(8.8, ends=(-64, -20), round=1.4), it.plate([(-63.4, 0), (-63.4, 8.6), (-61.4, 11.2), (-20, 11.4), (-20, 0)], 3.9, 0.9), 1.6)
    case = it.plate([(-59, 0), (-62, -8), (-60.6, -16), (-56, -19.0), (-20, -19.4), (-20, 0)], 6.4, 4.4)
    body = either(body, either(barrel, case, 1.4), 1.2)
    body = less(body, it.rod(4.55, ends=(-90, -40)), 0.9)
    body = either(body, it.plate([(-61.6, 10.6), (-57.4, 16.8), (-54.0, 17.4), (-36.0, 10.8)], 1.6, 0.4), 0.5)
    body = body + 0.5 * ribs(it.y + 0.4 * it.z, 1.9, 0.8) * smooth(12.4, 13.0, it.z) * smooth(1.8, 1.2, np.abs(it.x)) * (it.y < -30)
    body = less(body, it.plate([(16, 14), (16, 10.6), (32, 9.8), (32, 14)], 1.7, 0.2), 0.2)
    for side in (1, -1):
        body = body + 0.30 * smooth(0.12, -0.12, it.word("KANCIL 38", (-60.0 if side > 0 else -24.0, -2.4), 5.0, side)) * (it.x * side > 4)
    for y, z, thick in ((12, -35.6, 1.5), (31, -8.0, 2.4), (28, -26.0, 1.5)):
        body = body + 0.4 * smooth(0.12, -0.12, np.hypot(it.y - y, it.z - z) - thick)
    return body


def kancil_little(it):
    trigger = it.plate(bent([(10.0, -34.0), (0.6, -34.0), (-1.4, -41.0), (-5.0, -47.6), (-9.0, -51.4), (-6.6, -52.8), (-1.6, -50.6), (4.0, -45.6), (8.6, -40.0)], 5, True), 3.9, 1.4)
    hammer = it.plate(bent([(33.0, -10.0), (31.4, 2.0), (33.0, 9.0), (39.0, 14.0), (47.0, 17.4), (52.0, 18.0), (52.6, 15.8), (47.0, 13.4), (43.6, 9.0), (42.6, 1.0), (42.0, -10.0)], 5, True), 3.6, 0.9)
    spur = it.plate(bent([(42.0, 13.6), (47.0, 17.6), (52.6, 18.4), (53.2, 15.8), (47.0, 13.0)], 4, True), 5.0, 0.9) + 0.4 * ribs(it.y, 1.6, 0.7) * smooth(15.6, 16.6, it.z)
    latch = it.plate(bent([(29.0, -10.4), (30.0, -16.6), (38.0, -17.4), (41.0, -14.0), (38.6, -9.8)], 4, True), 2.0, 0.8, 9.6) + 0.35 * ribs(it.y, 1.6, 0.7)
    return np.minimum(np.minimum(trigger, either(hammer, spur, 0.8)), latch)


def kancil_drum(it):
    """The drum with its five rounds."""
    body = it.rod(18.5, at=(0, DRUM), ends=(-17.0, 20.2), round=1.3)
    for index in range(5):
        turn = 2 * np.pi * (index + 0.5) / 5
        body = less(body, it.rod(6.4, at=(22.4 * np.sin(turn), DRUM + 22.4 * np.cos(turn)), ends=(-40, 7.0), round=5.0), 0.7)
        turn = 2 * np.pi * index / 5
        x, z = 11.6 * np.sin(turn), DRUM + 11.6 * np.cos(turn)
        body = less(body, it.rod(4.75, at=(x, z), ends=(-40, -4.0)), 0.5)
        body = less(body, it.box((18.4 * np.sin(turn + 0.3) - 1.6, 11.6, DRUM + 18.4 * np.cos(turn + 0.3) - 1.6), (18.4 * np.sin(turn + 0.3) + 1.6, 15.6, DRUM + 18.4 * np.cos(turn + 0.3) + 1.6), 0.6), 0.3)
    return either(body, it.rod(3.2, at=(0, DRUM), ends=(-19.4, 0), round=0.5), 0.4)


def kancil(part, grain):
    out = Weapon("kancil", grain)
    blued = lambda seed: lambda placed, faces, at: aged(placed, faces, at, (38, 44, 58), (156, 160, 168), 0.26, 0.95, seed, wide=0.6)
    if part in ("drum", "all"):
        dark = lambda placed, faces, at: painted(blued(41)(placed, faces, at), chambers(at), (12, 12, 13), 0.8, 0.0)
        out.body((-19.5, -21, DRUM - 19.5), (19.5, 21.5, DRUM + 19.5), kancil_drum, 1300, dark)
        for index in range(5):
            turn = 2 * np.pi * index / 5
            x, z = 11.6 * np.sin(turn), DRUM + 11.6 * np.cos(turn)
            rim = lambda it: less(either(it.rod(4.5, at=(x, z), ends=(10, 21.0), round=0.3), it.rod(5.3, at=(x, z), ends=(19.6, 21.0), round=0.3), 0.1), it.rod(1.0, at=(x, z), ends=(20.7, 30)), 0.1)
            out.body((x - 6, 18, z - 6), (x + 6, 22, z + 6), rim, 60, lambda placed, faces, at: aged(placed, faces, at, (206, 160, 84), (238, 206, 140), 0.28, 1.0, 43))
    if part in ("frame", "all"):
        def look(placed, faces, at):
            whole = blued(44)(placed, faces, at)
            x, y, z = at.T
            whole = painted(whole, smooth(5.2, 4.7, np.hypot(x, z)) * (y < -41), (12, 12, 13), 0.8, 0.0)
            words = np.full(len(at), 9.0)
            for side, start in ((1, -60.0), (-1, -24.0)):
                words = np.where(x * side > 4, word_at(y, z, "KANCIL 38", (start, -2.4), 5.0, side), words)
            whole = painted(whole, smooth(0.15, -0.15, words) * 0.7, (178, 180, 184), 0.5, 0.3)
            return painted(whole, smooth(15.6, 16.0, z) * smooth(-53.4, -54.0, y) * smooth(-58.6, -58.0, y), (196, 60, 30), 0.5, 0.0)
        out.body((-18, -66, -61), (18, 48, 19), kancil_frame, 3300, look)
        out.body((-6, -11, -54), (13, 55, 20), kancil_little, 640, blued(45))
        def grip(it):
            flat = it.side(KANCIL_GRIP)
            body = it.plate(KANCIL_GRIP, 15.6, 11.4)
            # The frame stands between its two halves, and a small disc of brass lies in each.
            body = less(body, np.maximum(np.abs(it.x) - 8.5, it.side(KANCIL_FRAME) - 0.1), 0.2)
            rough = smooth(-3.4, -4.1, flat) * smooth(-46.0, -47.0, it.z) * smooth(9.6, 11.6, np.abs(it.x))
            return body - 0.36 * rough * checks(it.y + 0.3 * it.z, it.z - 0.3 * it.y, 1.75) + 0.5 * smooth(0.12, -0.12, np.hypot(it.y - 45.4, it.z + 36.0) - 4.0) * (np.abs(it.x) > 9)
        def wood(placed, faces, at):
            grain_ = 0.6 * clouds(at, (3.2, 3.6, 34.0), 3, 51) + 0.5 * clouds(at, (0.8, 0.9, 11.0), 2, 52)
            share = np.clip(0.5 + 0.42 * grain_, 0, 1)[:, None]
            edge, _ = edges(placed * 1000, faces, 0.7)
            colour = np.array([34, 17, 11]) * (1 - share) + np.array([96, 50, 28]) * share
            colour = colour * (1 + 0.5 * smooth(0.04, 0.2, edge) - 0.5 * smooth(-0.04, -0.2, edge))[:, None]
            disc = smooth(0.15, -0.15, np.hypot(at[:, 1] - 45.4, at[:, 2] + 36.0) - 3.9) * (np.abs(at[:, 0]) > 9)
            return painted((colour, 0.34 + 0.08 * (1 - share[:, 0]) + 0.2 * smooth(-0.04, -0.2, edge), np.zeros(len(at))), disc, (206, 160, 84), 0.3, 1.0)
        out.body((-17, 29, -104), (17, 76, -11), grip, 1100, wood)
    return out.fine


def chambers(at):
    """Where one looks into the drum from the front."""
    share = np.zeros(len(at))
    for index in range(5):
        turn = 2 * np.pi * index / 5
        share = np.maximum(share, smooth(5.3, 4.8, np.hypot(at[:, 0] - 11.6 * np.sin(turn), at[:, 2] - DRUM - 11.6 * np.cos(turn))) * (at[:, 1] < -5))
    return share


# ------------------------------------------------------------------------------------------------ a hand grenade

NANAS = through([-44.0, -43.4, -40.0, -34.0, -20.0, 0.0, 16.0, 28.0, 35.0, 38.6, 40.0], [9.0, 14.0, 20.4, 25.2, 30.0, 31.2, 29.4, 23.8, 17.4, 13.6, 12.2])
LEVER = bent([(9.6, 64.4), (0.0, 67.0), (-11.0, 65.6), (-19.4, 58.4), (-25.0, 46.0), (-30.4, 32.0), (-35.6, 14.0), (-36.8, -6.0), (-34.6, -24.0), (-35.6, -29.0)], 8)


def nanas_body(it):
    far = np.hypot(it.x, it.y)
    body = 0.86 * np.maximum(far - NANAS(np.clip(it.z, -44, 40)).astype(np.float32), 0) + np.minimum(far - NANAS(np.clip(it.z, -44, 40)).astype(np.float32), 0)
    body = both(body, np.maximum(-44.0 - it.z, it.z - 40.0), 1.6)
    # Eight columns of squares with deep grooves between them.
    zone = smooth(-41.0, -38.0, it.z) * smooth(33.0, 30.0, it.z)
    around = np.arctan2(it.x, -it.y) * 30.0
    pitch = 2 * np.pi * 30.0 / 10
    row = ribs(it.z + 38.0, 13.6, 2.6, 1.0)
    column = ribs(around, pitch, 2.6, 1.0)
    return body + 3.4 * zone * np.maximum(row, column)


def nanas_fuse(it):
    neck = it.rod(12.2, "z", ends=(37.0, 43.4), round=0.7)
    turn = np.arctan2(it.x, it.y)
    neck = neck + 0.5 * ribs(turn * 12.0, 2 * np.pi * 12.0 / 24, 1.2) * smooth(38.0, 38.6, it.z) * smooth(43.0, 42.4, it.z)
    head = either(it.rod(9.6, "z", ends=(42, 56.0), round=0.9), it.box((-7.2, -11.0, 52.0), (7.2, 11.0, 63.4), 1.4), 1.0)
    # The two ears that hold the lever, and the hole for the pin.
    ears = np.maximum(it.plate(bent([(3.0, 56), (3.0, 66), (7.0, 69.4), (11.6, 66.4), (11.6, 56)], 4, True), 8.6, 0.5), 6.6 - np.abs(it.x))
    return less(either(either(neck, head, 0.8), ears, 0.6), it.rod(1.7, "x", (-4.0, 58.6), (-20, 20)), 0.3)


def nanas(part, grain):
    out = Weapon("nanas", grain)
    if part in ("body", "all"):
        def green(placed, faces, at):
            shades, shine, metal = aged(placed, faces, at, (74, 80, 48), (66, 66, 64), 0.60, 0.0, 61, wide=1.4, wears=0.9)
            x, y, z = at.T
            band = smooth(33.0, 33.4, z) * smooth(37.4, 37.0, z)
            chips = smooth(0.62, 0.78, clouds(at, 5.0, 4, 63))
            whole = painted((shades, shine, metal * np.ones(len(at))), band, (206, 164, 40), 0.55, 0.0)
            return painted(whole, chips * 0.8, (60, 58, 56), 0.5, 0.6)
        out.body((-33, -33, -46), (33, 33, 42), nanas_body, 2600, green)
        steel = lambda placed, faces, at: aged(placed, faces, at, (104, 106, 108), (176, 178, 180), 0.36, 0.95, 64)
        out.body((-13.5, -13.5, 36), (13.5, 13.5, 71), nanas_fuse, 760, steel)
        lever(out)
    if part in ("pin", "all"):
        pin(out)
    return out.fine


def lever(out):
    """The strip of steel that the hand holds down, bent around its edges."""
    line = LEVER
    way = np.gradient(line, axis=0)
    way /= np.linalg.norm(way, axis=1)[:, None]
    up = np.stack([-way[:, 1], way[:, 0]], 1)
    up *= np.sign(up[:, 1:2] - up[:, :1] + 1e-9)
    half = through([0, 0.12, 0.3, 0.8, 1.0], [6.4, 6.4, 7.4, 7.0, 5.2])(np.linspace(0, 1, len(line)))
    across = np.linspace(-1, 1, 21)
    rows = []
    for at, out_, wide in zip(line, up, half):
        dip = -2.0 * np.clip(np.abs(across) - 0.72, 0, 1) / 0.28 + 0.7 * np.exp(-((across / 0.2) ** 2))
        rows.append(np.stack([across * wide, at[0] + out_[0] * dip, at[1] + out_[1] * dip], 1))
    rows = np.array(rows)
    count, wide = rows.shape[:2]
    flat = rows.reshape(-1, 3)
    faces = net(count, wide)
    # Both sides of it, and thick enough to be seen from any.
    lift = np.repeat(np.stack([np.zeros(count), up[:, 0], up[:, 1]], 1), wide, 0) * 0.9
    top, below = flat + lift, flat
    points, whole = np.concatenate([top, below]), np.concatenate([faces, faces[:, ::-1] + len(top)])
    border = [it * wide for it in range(count)], [it * wide + wide - 1 for it in range(count)], list(range(wide)), [(count - 1) * wide + it for it in range(wide)]
    more = []
    for line_ in border:
        for a, b in zip(line_, line_[1:]):
            more += [[a, b, b + len(top)], [a, b + len(top), a + len(top)], [b, a, b + len(top)], [b + len(top), a, a + len(top)]]
    placed = out.place(points)
    colour, rough, metal = aged(placed, whole, points, (112, 114, 112), (180, 182, 184), 0.38, 0.95, 65)
    few = rows[::4, ::4]
    small, some = few.reshape(-1, 3), net(len(few), few.shape[1])
    raised = small + np.repeat(np.stack([np.zeros(len(few)), up[::4, 0], up[::4, 1]], 1), few.shape[1], 0) * 0.9
    out.fine.add(placed, np.concatenate([whole, np.array(more)]), colour, rough, metal, (out.place(np.concatenate([raised, small])), np.concatenate([some, some[:, ::-1] + len(small)])))


def pin(out):
    """The pin through its head, and the ring that pulls it."""
    out.line([(-13.0, -4.0, 58.6), (-6, -4.0, 58.6), (4, -4.0, 58.6), (13.6, -4.0, 58.6)], 1.25, (150, 152, 154), 0.34, 1.0)
    turn = np.linspace(0, 2 * np.pi, 72, endpoint=False)
    ring = np.stack([15.2 + 2.6 * np.sin(turn), -4.0 + 16.0 * np.cos(turn), 44.4 + 15.6 * np.sin(turn)], 1)
    out.line(ring, 1.35, (158, 160, 160), 0.30, 1.0, closed=True, drawn=4)
    loop = np.linspace(0, 2 * np.pi, 24, endpoint=False)
    out.line(np.stack([15.6 + 2.4 * np.cos(loop), np.full(24, -4.0), 58.6 + 2.4 * np.sin(loop)], 1), 0.9, (150, 152, 154), 0.34, 1.0, closed=True, drawn=3)


# What each model is made of: which weapon, and which of its parts.
MODELS = {
    "cakar": (cakar, "frame"), "cakarslide": (cakar, "slide"), "cakarclip": (cakar, "clip"),
    "badak": (badak, "frame"), "badakslide": (badak, "slide"), "badakclip": (badak, "clip"),
    "kancil": (kancil, "frame"), "kancildrum": (kancil, "drum"),
    "nanas": (nanas, "body"), "nanaspin": (nanas, "pin"),
}


def main():
    path = begin()
    build, part = MODELS[os.path.splitext(os.path.basename(path))[0]]
    build(part, 0.32).save(path)


if __name__ == "__main__":
    main()
