"""The phone: a plain one without a name. Its measures, how far a place is from its body, and its surface.

Metres; the origin is the middle of the glass that shows the page, x to the right, y up to the earpiece,
z out of the glass.
"""

import numpy as np

UNIT = 0.000227
# The page on the glass, and how far the body goes on beyond it.
WIDE, HIGH = 300 * UNIT, 600 * UNIT
SIDE, ABOVE, BELOW = 7 * UNIT, 42 * UNIT, 38 * UNIT
CORNER, THICK = 24 * UNIT, 0.0085
# How round the edges are around the glass and around the back.
FRONT, BACK = 0.0014, 0.0030
# Where the buttons on the right edge are, and half as long as they are: on and off, louder and quieter.
POWER, LOUDER, DEEP_IN = (0.0135, 0.0052), (0.0420, 0.0100), -0.0036
HALF = np.array([0.5 * WIDE + SIDE, 0.5 * (HIGH + ABOVE + BELOW), 0.5 * THICK])
MIDDLE = np.array([0.0, 0.5 * (ABOVE - BELOW), -0.5 * THICK])


def distance(places):
    """How far places are outside of the body of the phone, negative inside."""
    off = places - MIDDLE
    edge = np.where(off[..., 2] > 0.0, FRONT, BACK)
    off = np.abs(off)
    flat = off[..., :2] - (HALF[:2] - CORNER)
    round_ = np.linalg.norm(np.maximum(flat, 0.0), axis=-1) + np.minimum(flat.max(-1), 0.0) - CORNER
    pair = np.stack([round_ + edge, off[..., 2] - HALF[2] + edge], -1)
    return np.minimum(pair.max(-1), 0.0) + np.linalg.norm(np.maximum(pair, 0.0), axis=-1) - edge


def outwards(places, step=1e-5):
    """The way out of the phone, or away from it."""
    result = np.zeros_like(places)
    for axis in range(3):
        aside = np.zeros(3)
        aside[axis] = step
        result[..., axis] = distance(places + aside) - distance(places - aside)
    return result / np.maximum(np.linalg.norm(result, axis=-1, keepdims=True), 1e-12)


# Colours as light from 0 to 1, and how rough each stuff is.
GLASS, GAP, FRAME, PLATE = ((0.0055, 0.0058, 0.0065), 0.08), ((0.002, 0.002, 0.002), 0.8), ((0.060, 0.063, 0.070), 0.38), ((0.016, 0.018, 0.022), 0.45)
MESH, RING, LENS, DEEP, LIGHT = ((0.012, 0.012, 0.013), 0.7), ((0.030, 0.031, 0.034), 0.35), ((0.004, 0.006, 0.016), 0.05), ((0.0015, 0.0015, 0.002), 0.2), ((0.65, 0.60, 0.45), 0.4)


class Parts:
    """Surfaces with their normals and colours, one after the other."""

    def __init__(self):
        self.places, self.normals, self.colours, self.rough, self.triangles, self.count = [], [], [], [], [], 0

    def add(self, places, normals, stuff, triangles):
        """`stuff` is one colour with its roughness, or one for each place."""
        places = np.asarray(places, float)
        many = stuff if isinstance(stuff, list) else [stuff] * len(places)
        self.places.append(places)
        self.normals.append(np.broadcast_to(np.asarray(normals, float), places.shape))
        self.colours.append(np.array([it[0] for it in many]))
        self.rough.append(np.array([it[1] for it in many]))
        self.triangles.append(np.asarray(triangles, int).reshape(-1, 3) + self.count)
        self.count += len(places)

    def strip(self, rings, normals, stuff, closed=True):
        """Bands between rings of places, all with as many places."""
        rows, many = len(rings), len(rings[0])
        triangles = []
        for row in range(rows - 1):
            for it in range(many if closed else many - 1):
                a, b = row * many + it, row * many + (it + 1) % many
                c, d = a + many, b + many
                triangles += [(a, c, b), (b, c, d)]
        self.add(np.concatenate(rings), np.concatenate(normals), [it for one in stuff for it in [one] * many] if isinstance(stuff, list) else stuff, triangles)

    def all(self):
        return tuple(np.concatenate(it) for it in (self.places, self.normals, self.colours, self.rough, self.triangles))


def outline(half, corner, middle=(0.0, 0.0), steps=12):
    """A rectangle with round corners against the clock, and the way out at each of its places."""
    places, ways = [], []
    for quarter, (x, y) in enumerate(((1, 1), (-1, 1), (-1, -1), (1, -1))):
        for it in np.linspace(0.0, 0.5 * np.pi, steps + 1):
            way = np.array([np.cos(it + quarter * 0.5 * np.pi), np.sin(it + quarter * 0.5 * np.pi)])
            places.append(np.array([x * (half[0] - corner), y * (half[1] - corner)]) + corner * way + middle)
            ways.append(way)
    return np.array(places), np.array(ways)


def filled(loops):
    """Triangles that fill the first loop and leave the others open, against the clock."""
    from mathutils import Vector
    from mathutils.geometry import tessellate_polygon

    flat = np.concatenate(loops)
    triangles = np.array(tessellate_polygon([[Vector((*it, 0.0)) for it in loop] for loop in loops]))
    a, b, c = (flat[triangles[:, it]] for it in range(3))
    turned = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
    keep = np.abs(turned) > 1e-14
    triangles = np.where((turned < 0.0)[:, None], triangles[:, ::-1], triangles)
    return triangles[keep]


def surface():
    """The whole body: places, normals, colours, roughness and triangles."""
    parts = Parts()
    z3 = lambda flat, z: np.concatenate([flat, np.full((len(flat), 1), z)], 1)

    def ring(inset, z):
        return z3(outline(HALF[:2] - inset, CORNER - inset, MIDDLE[:2])[0], z)

    ways = outline(HALF[:2], CORNER)[1]

    def rounded(edge, front, begin, end, steps, sink=0.0):
        """Rings around an edge, from the flat side (0 degrees) to the outside (90 degrees)."""
        rings, normals = [], []
        for angle in np.radians(np.linspace(begin, end, steps)):
            inset, deep = edge * (1.0 - np.sin(angle)) + sink * np.sin(angle), edge * (1.0 - np.cos(angle)) + sink * np.cos(angle)
            rings.append(ring(inset, -deep if front else deep - THICK))
            normals.append(np.concatenate([ways * np.sin(angle), np.full((len(ways), 1), np.cos(angle) * (1.0 if front else -1.0))], 1))
        return rings, normals

    # The glass bends down around its edge, then a fine gap, the frame, another gap, and the back.
    rings, normals = rounded(FRONT, True, 0.0, 52.0, 7)
    parts.strip(rings, normals, GLASS)
    gap, gap_normals = rounded(FRONT, True, 52.0, 60.0, 3)
    gap[1] = rounded(FRONT, True, 56.0, 56.0, 1, 0.00022)[0][0]
    parts.strip(gap, gap_normals, GAP)
    front, front_normals = rounded(FRONT, True, 60.0, 90.0, 5)
    back, back_normals = rounded(BACK, False, 90.0, 38.0, 8)
    parts.strip(front + back, front_normals + back_normals, FRAME)
    gap, gap_normals = rounded(BACK, False, 38.0, 34.0, 3)
    gap[1] = rounded(BACK, False, 36.0, 36.0, 1, 0.00020)[0][0]
    parts.strip(gap, gap_normals, GAP)
    rings, normals = rounded(BACK, False, 34.0, 0.0, 6)
    parts.strip(rings, normals, PLATE)

    # The front with a slit to listen to and a small camera, both sunk into it.
    high = 0.5 * HIGH + 0.5 * ABOVE
    slit = outline((0.0056, 0.00055), 0.00054, (0.0, high), 6)[0]
    eye = outline((0.00175, 0.00175), 0.00174, (-0.0135, high), 8)[0]
    face = outline(HALF[:2] - FRONT, CORNER - FRONT, MIDDLE[:2])[0]
    parts.add(z3(np.concatenate([face, slit, eye]), 0.0), (0.0, 0.0, 1.0), GLASS, filled([face, slit, eye]))
    for hole, deep, stuff in ((slit, 0.00035, MESH), (eye, 0.00012, RING)):
        inner = hole.mean(0) + (hole - hole.mean(0)) * 0.97
        walls = [z3(hole, 0.0), z3(inner, -deep)]
        way = hole.mean(0) - hole
        way = np.concatenate([way / np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9), np.zeros((len(hole), 1))], 1)
        parts.strip([walls[1], walls[0]], [way, way], GAP)
        parts.add(z3(inner, -deep), (0.0, 0.0, 1.0), stuff, filled([inner]))
    middle = eye.mean(0)
    for size, z, stuff in ((0.64, -0.00010, DEEP), (0.44, -0.00008, LENS)):
        disc = middle + (eye - middle) * size
        parts.add(z3(disc, z), (0.0, 0.0, 1.0), stuff, filled([disc]))

    def upside_down(triangles):
        return triangles[:, ::-1]

    # The back: a low hill with two lenses and a light, up on the side of the index finger.
    face = outline(HALF[:2] - BACK, CORNER - BACK, MIDDLE[:2])[0]
    hill_middle, hill = np.array([0.0205, 0.5 * HIGH + ABOVE - 0.0175]), np.array([0.0088, 0.0118])
    foot = outline(hill, 0.0050, hill_middle)
    parts.add(z3(np.concatenate([face, foot[0]]), -THICK), (0.0, 0.0, -1.0), PLATE, upside_down(filled([face, foot[0]])))
    rings, normals = [z3(foot[0], -THICK)], [np.concatenate([foot[1], np.zeros((len(foot[1]), 1))], 1)]
    for angle in np.radians(np.linspace(90.0, 0.0, 6)):
        inset, deep = 0.0007 * (1.0 - np.sin(angle)), 0.0004 + 0.0007 * np.cos(angle)
        rings.append(z3(outline(hill - inset, 0.0050 - inset, hill_middle)[0], -THICK - deep))
        normals.append(np.concatenate([foot[1] * np.sin(angle), np.full((len(foot[1]), 1), -np.cos(angle))], 1))
    parts.strip(rings, normals, FRAME)
    top = outline(hill - 0.0007, 0.0043, hill_middle)[0]
    parts.add(z3(top, -THICK - 0.0011), (0.0, 0.0, -1.0), RING, upside_down(filled([top])))
    for y, size, stuff in ((0.0050, 0.0040, RING), (-0.0048, 0.0040, RING)):
        for share, up, own in ((1.0, 0.00125, FRAME), (0.86, 0.00128, GAP), (0.62, 0.00130, DEEP), (0.40, 0.00132, LENS)):
            disc = outline((size * share, size * share), size * share * 0.999, hill_middle + [0.0022, y], 8)[0]
            parts.add(z3(disc, -THICK - up), (0.0, 0.0, -1.0), own, upside_down(filled([disc])))
        wall = outline((size, size), size * 0.999, hill_middle + [0.0022, y], 8)
        side = np.concatenate([wall[1], np.zeros((len(wall[1]), 1))], 1)
        parts.strip([z3(wall[0], -THICK - 0.0011), z3(wall[0], -THICK - 0.00125)], [side, side], FRAME)
    lamp = outline((0.0014, 0.0014), 0.00139, hill_middle + [-0.0055, 0.0050], 6)[0]
    parts.add(z3(lamp, -THICK - 0.00114), (0.0, 0.0, -1.0), LIGHT, upside_down(filled([lamp])))

    # Two buttons on the right edge: louder and quieter, and on and off.
    for middle, long in (LOUDER, POWER):
        flat, ways_ = outline((long, 0.00115), 0.00114, (0.0, 0.0), 6)
        put = lambda it, out: np.stack([np.full(len(it), HALF[0] + out), it[:, 0] + middle, it[:, 1] + DEEP_IN], 1)
        side = np.stack([np.zeros(len(ways_)), ways_[:, 0], ways_[:, 1]], 1)
        x = np.array([1.0, 0.0, 0.0])
        small = outline((long - 0.00025, 0.0009), 0.00089, (0.0, 0.0), 6)[0]
        slant = side * 0.7 + x * 0.7
        parts.strip([put(flat, -0.0002), put(flat, 0.00030), put(small, 0.00050)], [side, slant, slant], RING)
        parts.add(put(small, 0.00050), x, RING, filled([small]))
    places, normals, colours, rough, triangles = parts.all()
    # Every triangle looks the way its normals do.
    side = np.cross(places[triangles[:, 1]] - places[triangles[:, 0]], places[triangles[:, 2]] - places[triangles[:, 0]])
    wrong = (side * normals[triangles].sum(1)).sum(1) < 0.0
    triangles[wrong] = triangles[wrong][:, ::-1]
    small = np.linalg.norm(side, axis=1) < 1e-13
    return places, normals, colours, rough, triangles[~small]


def page():
    """The glass that shows the page: four places, their places in the picture, and two triangles."""
    x, y = 0.5 * WIDE, 0.5 * HIGH
    places = np.array([[-x, y, 1e-4], [x, y, 1e-4], [x, -y, 1e-4], [-x, -y, 1e-4]])
    return places, np.array([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]]), np.array([[0, 3, 2], [0, 2, 1]])
