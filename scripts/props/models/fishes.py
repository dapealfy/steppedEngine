"""The fish that Rafael catches, and that lie on the ice of the fish market: mackerel, red snapper, skipjack and
trevally out of the sea, tilapia, carp and catfish out of rivers and lakes. Each is a row of rings along its
axis, with fins as thin sheets and paint that is worked out for every point: scales, bars, stripes, the cover
of its gills, its eye.

A fish lies on its right side, with its snout to the front. In here a place on it is told by how far it is
from the snout, how far above the axis, towards the back, and how far out to its left: u, d and l, in metres.
The numbers of each kind are shares of its length up to the root of its tail.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fine import ORDER, Fine, clouds, mixed, net, noise  # noqa: E402
from shape import begin, smooth, through  # noqa: E402

# So many metres lie between two points of a surface, for its picture.
STEP = 0.0008
DARK = (24, 24, 26)

# `top`, `bottom` and `wide`: how far it reaches up, down and to each side of its axis, at places along it.
# `fins`: on its back (1) or its belly (-1), from where to where, then how high and how far swept back it is at
# places along its foot, how many rays it has, and how far its edge is cut in between them. `tail`: its edge from
# its upper to its lower tip: how far behind the root, and how high. `side` is the fin behind the gills: where,
# how long, how wide.
KINDS = {
    "mackerel": {
        "long": 0.285,
        "top": [(0, 0.004), (0.012, 0.018), (0.05, 0.042), (0.14, 0.078), (0.30, 0.108), (0.45, 0.115), (0.60, 0.098), (0.75, 0.064), (0.88, 0.029), (1, 0.017), (1.05, 0.016)],
        "bottom": [(0, 0.004), (0.012, 0.016), (0.05, 0.044), (0.14, 0.086), (0.30, 0.122), (0.45, 0.130), (0.60, 0.107), (0.75, 0.064), (0.88, 0.027), (1, 0.017), (1.05, 0.016)],
        "wide": [(0, 0.003), (0.012, 0.012), (0.05, 0.030), (0.14, 0.058), (0.30, 0.075), (0.45, 0.076), (0.60, 0.062), (0.75, 0.038), (0.88, 0.019), (1, 0.009), (1.05, 0.002)],
        "fins": [
            (1, 0.33, 0.50, [(0, 0.095, 0.035), (0.3, 0.080, 0.035), (0.7, 0.040, 0.030), (1, 0.008, 0.015)], 9, 0.10),
            (1, 0.61, 0.74, [(0, 0.055, 0.040), (0.4, 0.034, 0.030), (1, 0.014, 0.020)], 11, 0.0),
            (-1, 0.61, 0.74, [(0, 0.052, 0.040), (0.4, 0.032, 0.030), (1, 0.014, 0.020)], 11, 0.0),
            (-1, 0.31, 0.345, [(0, 0.050, 0.080), (1, 0.012, 0.050)], 6, 0.0),
        ],
        "finlets": (5, 0.765, 0.95, 0.020),
        "tail": [(0.200, 0.150), (0.190, 0.128), (0.105, 0.052), (0.058, 0.0), (0.105, -0.052), (0.190, -0.128), (0.200, -0.150)],
        "side": (0.265, -0.02, 0.125, 0.045),
        "eye": (0.092, 0.20, 0.026, (206, 192, 128)),
        "mouth": (0.090, 0.10, -0.42),
        "gills": 0.245,
        "colours": ((28, 72, 84), (186, 198, 202), (232, 232, 226)),
        "border": (0.18, 0.42),
        "silver": 0.45,
        "fin": (128, 134, 118),
    },
    "snapper": {
        "long": 0.38,
        "top": [(0, 0.004), (0.012, 0.024), (0.05, 0.062), (0.13, 0.122), (0.24, 0.172), (0.36, 0.193), (0.50, 0.184), (0.65, 0.146), (0.80, 0.090), (0.92, 0.054), (1, 0.050), (1.05, 0.054)],
        "bottom": [(0, 0.004), (0.012, 0.024), (0.05, 0.050), (0.15, 0.090), (0.30, 0.128), (0.45, 0.138), (0.60, 0.122), (0.75, 0.084), (0.90, 0.050), (1, 0.047), (1.05, 0.050)],
        "wide": [(0, 0.003), (0.012, 0.018), (0.05, 0.036), (0.15, 0.068), (0.28, 0.084), (0.45, 0.080), (0.60, 0.064), (0.75, 0.042), (0.90, 0.021), (1, 0.012), (1.05, 0.002)],
        "fins": [
            (1, 0.29, 0.86, [(0, 0.034, 0.014), (0.08, 0.070, 0.030), (0.22, 0.092, 0.040), (0.45, 0.074, 0.040), (0.62, 0.062, 0.040), (0.80, 0.078, 0.052), (0.93, 0.058, 0.058), (1, 0.016, 0.034)], 22, 0.17),
            (-1, 0.68, 0.84, [(0, 0.040, 0.024), (0.25, 0.082, 0.050), (0.65, 0.066, 0.058), (1, 0.016, 0.034)], 11, 0.03),
            (-1, 0.33, 0.375, [(0, 0.105, 0.110), (1, 0.022, 0.070)], 6, 0.0),
        ],
        "tail": [(0.235, 0.150), (0.225, 0.120), (0.180, 0.052), (0.165, 0.0), (0.180, -0.052), (0.225, -0.120), (0.235, -0.150)],
        "side": (0.300, -0.035, 0.225, 0.060),
        "eye": (0.170, 0.52, 0.031, (196, 62, 30)),
        "mouth": (0.125, 0.16, -0.52),
        "gills": 0.290,
        "scales": 0.0105,
        "colours": ((150, 34, 30), (206, 74, 62), (238, 184, 168)),
        "border": (0.0, 0.85),
        "silver": 0.18,
        "fin": (190, 58, 46),
    },
    "skipjack": {
        "long": 0.46,
        "top": [(0, 0.003), (0.012, 0.016), (0.05, 0.040), (0.14, 0.080), (0.30, 0.118), (0.44, 0.124), (0.60, 0.102), (0.75, 0.063), (0.88, 0.026), (1, 0.012), (1.05, 0.013)],
        "bottom": [(0, 0.003), (0.012, 0.016), (0.05, 0.044), (0.14, 0.086), (0.30, 0.124), (0.44, 0.130), (0.60, 0.106), (0.75, 0.063), (0.88, 0.026), (1, 0.012), (1.05, 0.013)],
        "wide": [(0, 0.003), (0.012, 0.013), (0.05, 0.034), (0.14, 0.070), (0.30, 0.096), (0.44, 0.098), (0.60, 0.080), (0.75, 0.048), (0.88, 0.024), (0.96, 0.022), (1.01, 0.010), (1.05, 0.002)],
        "fins": [
            (1, 0.31, 0.55, [(0, 0.100, 0.050), (0.15, 0.080, 0.045), (0.35, 0.038, 0.030), (0.8, 0.018, 0.018), (1, 0.006, 0.010)], 14, 0.08),
            (1, 0.60, 0.68, [(0, 0.070, 0.065), (0.45, 0.034, 0.050), (1, 0.012, 0.028)], 9, 0.0),
            (-1, 0.65, 0.73, [(0, 0.070, 0.065), (0.45, 0.034, 0.050), (1, 0.012, 0.028)], 9, 0.0),
            (-1, 0.32, 0.355, [(0, 0.044, 0.075), (1, 0.012, 0.050)], 6, 0.0),
        ],
        "finlets": (7, 0.725, 0.965, 0.018),
        "tail": [(0.150, 0.175), (0.135, 0.150), (0.066, 0.070), (0.042, 0.0), (0.066, -0.070), (0.135, -0.150), (0.150, -0.175)],
        "side": (0.285, 0.005, 0.120, 0.040),
        "eye": (0.092, 0.22, 0.021, (196, 200, 196)),
        "mouth": (0.090, 0.08, -0.45),
        "gills": 0.270,
        "colours": ((20, 28, 62), (142, 154, 176), (226, 228, 228)),
        "border": (0.02, 0.36),
        "silver": 0.5,
        "fin": (62, 68, 88),
    },
    "trevally": {
        "long": 0.46,
        "top": [(0, 0.004), (0.012, 0.032), (0.05, 0.088), (0.11, 0.138), (0.20, 0.174), (0.34, 0.194), (0.48, 0.188), (0.62, 0.142), (0.76, 0.080), (0.88, 0.031), (1, 0.017), (1.05, 0.018)],
        "bottom": [(0, 0.004), (0.012, 0.024), (0.05, 0.052), (0.15, 0.096), (0.30, 0.140), (0.45, 0.160), (0.58, 0.146), (0.70, 0.098), (0.82, 0.046), (0.92, 0.020), (1, 0.016), (1.05, 0.018)],
        "wide": [(0, 0.003), (0.012, 0.020), (0.05, 0.038), (0.15, 0.064), (0.30, 0.076), (0.45, 0.072), (0.60, 0.056), (0.76, 0.034), (0.90, 0.019), (0.97, 0.016), (1.01, 0.008), (1.05, 0.002)],
        "fins": [
            (1, 0.36, 0.48, [(0, 0.050, 0.025), (0.35, 0.058, 0.035), (0.75, 0.030, 0.030), (1, 0.008, 0.015)], 8, 0.14),
            (1, 0.52, 0.90, [(0, 0.120, 0.085), (0.10, 0.085, 0.070), (0.25, 0.044, 0.045), (0.7, 0.024, 0.030), (1, 0.014, 0.025)], 20, 0.0),
            (-1, 0.57, 0.90, [(0, 0.110, 0.085), (0.10, 0.080, 0.070), (0.25, 0.042, 0.045), (0.7, 0.024, 0.030), (1, 0.014, 0.025)], 17, 0.0),
            (-1, 0.32, 0.36, [(0, 0.062, 0.085), (1, 0.016, 0.055)], 6, 0.0),
        ],
        "tail": [(0.235, 0.205), (0.215, 0.172), (0.108, 0.068), (0.066, 0.0), (0.108, -0.068), (0.215, -0.172), (0.235, -0.205)],
        "side": (0.300, -0.030, 0.290, 0.050),
        "eye": (0.120, 0.42, 0.030, (214, 200, 150)),
        "mouth": (0.110, 0.02, -0.72),
        "gills": 0.275,
        "colours": ((72, 100, 100), (194, 202, 200), (234, 234, 224)),
        "border": (0.30, 0.95),
        "silver": 0.5,
        "fin": (176, 158, 86),
    },
    "tilapia": {
        "long": 0.262,
        "top": [(0, 0.004), (0.012, 0.026), (0.05, 0.068), (0.13, 0.138), (0.25, 0.204), (0.38, 0.230), (0.52, 0.216), (0.68, 0.158), (0.82, 0.096), (0.92, 0.074), (1, 0.071), (1.05, 0.074)],
        "bottom": [(0, 0.004), (0.012, 0.024), (0.05, 0.056), (0.15, 0.108), (0.30, 0.162), (0.45, 0.184), (0.60, 0.166), (0.74, 0.112), (0.86, 0.075), (1, 0.068), (1.05, 0.071)],
        "wide": [(0, 0.004), (0.012, 0.022), (0.05, 0.042), (0.15, 0.076), (0.28, 0.092), (0.45, 0.086), (0.60, 0.066), (0.75, 0.042), (0.90, 0.021), (1, 0.013), (1.05, 0.002)],
        "fins": [
            (1, 0.27, 0.91, [(0, 0.036, 0.012), (0.10, 0.072, 0.026), (0.30, 0.090, 0.036), (0.55, 0.092, 0.044), (0.75, 0.108, 0.080), (0.88, 0.096, 0.130), (0.96, 0.040, 0.090), (1, 0.014, 0.030)], 26, 0.15),
            (-1, 0.68, 0.88, [(0, 0.040, 0.020), (0.30, 0.084, 0.052), (0.65, 0.092, 0.110), (0.90, 0.040, 0.080), (1, 0.014, 0.030)], 12, 0.05),
            (-1, 0.36, 0.41, [(0, 0.120, 0.150), (1, 0.024, 0.080)], 6, 0.0),
        ],
        "tail": [(0.205, 0.128), (0.226, 0.108), (0.238, 0.050), (0.240, 0.0), (0.238, -0.050), (0.226, -0.108), (0.205, -0.128)],
        "side": (0.310, -0.040, 0.250, 0.070),
        "eye": (0.165, 0.50, 0.032, (196, 150, 70)),
        "mouth": (0.075, 0.10, -0.55),
        "gills": 0.300,
        "scales": 0.0100,
        "colours": ((78, 80, 66), (146, 148, 128), (212, 206, 190)),
        "border": (0.0, 0.95),
        "silver": 0.22,
        "fin": (104, 98, 86),
    },
    "carp": {
        "long": 0.39,
        "top": [(0, 0.004), (0.012, 0.020), (0.05, 0.050), (0.13, 0.094), (0.25, 0.150), (0.37, 0.178), (0.50, 0.168), (0.65, 0.130), (0.80, 0.087), (0.92, 0.062), (1, 0.057), (1.05, 0.060)],
        "bottom": [(0, 0.004), (0.012, 0.022), (0.05, 0.048), (0.15, 0.088), (0.30, 0.124), (0.45, 0.138), (0.60, 0.124), (0.76, 0.084), (0.90, 0.057), (1, 0.052), (1.05, 0.055)],
        "wide": [(0, 0.004), (0.012, 0.022), (0.05, 0.044), (0.15, 0.078), (0.28, 0.096), (0.45, 0.094), (0.60, 0.076), (0.75, 0.051), (0.90, 0.026), (1, 0.015), (1.05, 0.002)],
        "fins": [
            (1, 0.40, 0.76, [(0, 0.062, 0.034), (0.08, 0.104, 0.056), (0.25, 0.082, 0.052), (0.60, 0.052, 0.044), (1, 0.030, 0.036)], 20, 0.03),
            (-1, 0.74, 0.82, [(0, 0.088, 0.062), (0.40, 0.080, 0.064), (1, 0.030, 0.044)], 7, 0.0),
            (-1, 0.42, 0.47, [(0, 0.092, 0.090), (1, 0.024, 0.060)], 8, 0.0),
        ],
        "tail": [(0.230, 0.150), (0.226, 0.124), (0.155, 0.055), (0.118, 0.0), (0.155, -0.055), (0.226, -0.124), (0.230, -0.150)],
        "side": (0.275, -0.070, 0.160, 0.060),
        "eye": (0.110, 0.42, 0.019, (222, 170, 72)),
        "mouth": (0.060, -0.05, -0.60),
        "gills": 0.250,
        "scales": 0.0165,
        "colours": ((142, 74, 22), (216, 138, 46), (240, 202, 130)),
        "border": (0.0, 0.95),
        "silver": 0.25,
        "fin": (204, 108, 44),
        "barbels": [(0.030, -0.22, 0.045, 0.0022), (0.045, -0.36, 0.060, 0.0026)],
    },
    "catfish": {
        "long": 0.39,
        "top": [(0, 0.006), (0.012, 0.022), (0.05, 0.042), (0.14, 0.064), (0.26, 0.080), (0.40, 0.085), (0.60, 0.079), (0.80, 0.060), (0.92, 0.042), (1, 0.030), (1.05, 0.022)],
        "bottom": [(0, 0.006), (0.012, 0.018), (0.05, 0.036), (0.14, 0.058), (0.26, 0.078), (0.40, 0.084), (0.60, 0.072), (0.80, 0.052), (0.92, 0.036), (1, 0.026), (1.05, 0.020)],
        "wide": [(0, 0.012), (0.012, 0.046), (0.05, 0.074), (0.12, 0.092), (0.20, 0.093), (0.32, 0.074), (0.48, 0.057), (0.66, 0.041), (0.82, 0.024), (0.94, 0.012), (1, 0.007), (1.05, 0.002)],
        "fins": [
            (1, 0.31, 0.985, [(0, 0.022, 0.012), (0.10, 0.042, 0.020), (0.50, 0.046, 0.024), (0.90, 0.044, 0.030), (1, 0.014, 0.018)], 46, 0.02),
            (-1, 0.48, 0.985, [(0, 0.020, 0.012), (0.12, 0.040, 0.020), (0.50, 0.042, 0.024), (0.90, 0.040, 0.030), (1, 0.014, 0.018)], 36, 0.02),
            (-1, 0.41, 0.435, [(0, 0.050, 0.070), (1, 0.018, 0.050)], 5, 0.0),
        ],
        "tail": [(0.040, 0.050), (0.090, 0.056), (0.132, 0.034), (0.142, 0.0), (0.132, -0.034), (0.090, -0.052), (0.040, -0.046)],
        "side": (0.225, -0.42, 0.100, 0.045),
        "eye": (0.090, 0.42, 0.010, (150, 132, 88)),
        "mouth": (0.060, -0.10, -0.30),
        "gills": 0.200,
        "colours": ((44, 40, 34), (72, 66, 56), (188, 178, 164)),
        "border": (-0.35, 0.25),
        "silver": 0.0,
        "fin": (62, 54, 46),
        "barbels": [(0.012, 0.35, 0.120, 0.0022), (0.022, 0.05, 0.215, 0.0032), (0.032, -0.35, 0.160, 0.0026), (0.045, -0.60, 0.110, 0.0022)],
    },
}


class Fish:
    def __init__(self, name):
        self.name, self.kind = name, KINDS[name]
        self.long = self.kind["long"]
        self.model = Fine()
        self.lines = {it: through(*zip(*self.kind[it])) for it in ("top", "bottom", "wide")}
        self.thick = self.long * max(it for _, it in self.kind["wide"])

    def line(self, name, u):
        return self.long * self.lines[name](np.asarray(u, float) / self.long)

    def place(self, u, d, l):
        """Into the axes of Blender. Its tail lies lower than the middle of its body, on whatever it lies."""
        u, d, l = np.broadcast_arrays(np.asarray(u, float), d, l)
        sags = 0.62 * self.thick * smooth(0.40, 1.15, u / self.long)
        return np.stack([-d, u - 0.5 * self.long, l + self.thick - sags], -1)

    def skin(self, u, turn, more=0.0):
        """A place on its body, `turn` away from the middle of its back to its left, and `more` further out."""
        cos, sin = np.cos(turn), np.sin(turn)
        high = np.where(cos > 0, self.line("top", u), self.line("bottom", u))
        narrow = 1 - 0.16 * np.clip(-cos, 0, 1) ** 2 - 0.10 * np.clip(cos, 0, 1) ** 2
        return cos * (high + more), np.sign(sin) * np.abs(sin) ** 0.92 * narrow * (self.line("wide", u) + more)

    def beside(self, u, share):
        """How far out its left side is there, so high up as a share of its back or its belly."""
        return self.skin(u, np.arccos(np.clip(share, -1, 1)))[1]

    # -------------------------------------------------------------------------------------------- its body

    def body(self):
        ends = 1.05 * self.long
        rows, across = int(ends / STEP), int(2 * np.pi * 0.72 * self.long * max(it for _, it in self.kind["top"]) / STEP)
        # Close to the snout they lie closer to each other.
        spread = lambda count, power: ends * np.linspace(0, 1, count) ** power
        out = []
        for u, count in ((spread(rows, 1.25), across), (spread(17, 1.45), 12)):
            turn = np.linspace(0, 2 * np.pi, count, endpoint=False)
            out.append((*np.broadcast_arrays(u[:, None], turn[None]), net(len(u), count, True)))
        (u, turn, faces), (few, sides, plain) = out
        colour, rough, metal, lifts = self.paint(u, turn)
        d, l = self.skin(u, turn, lifts)
        # What has so few sides lies as much outside of the round body as inside of it.
        away = 0.5 + 0.5 / np.cos(np.pi / 12)
        low = [it * away for it in self.skin(few, sides)]
        self.add(self.place(u, d, l), faces, colour, rough, metal, (self.place(few, *low), plain))

    def paint(self, u, turn):
        """What its skin looks like, and how far it comes out: scales, the cover of its gills, its mouth."""
        kind, long = self.kind, self.long
        s = u / long
        d, l = self.skin(u, turn)
        h = np.cos(turn)
        at = self.place(u, d, l)
        # Along the skin, from the middle of its side up to its back.
        w = d + 0.25 * np.abs(l)
        back, side, belly = kind["colours"]
        blur = 0.10 * clouds(at, 0.03, 4, 3)
        colour = mixed(np.asarray(belly), np.asarray(side), smooth(-0.85, -0.10, h + blur))
        colour = mixed(colour, np.asarray(back), smooth(*kind["border"], h + 0.7 * blur))
        colour, more = self.pattern(colour, s, h, u, w, at)
        lifts = np.zeros(s.shape)
        head = smooth(kind["gills"] * 1.03, kind["gills"] * 0.93, s - 0.012 * np.clip(1 - h * h, 0, 1))
        shine = 0.24 + 0.05 * clouds(at, 0.012, 3, 5)
        if "scales" in kind:
            edge, own = scales(u, w, kind["scales"])
            covered = (1 - head) * smooth(1.0, 0.93, s)
            colour = colour * (1 + covered * (0.13 * (own - 0.5) + 0.16 * (1 - edge) - 0.05 - 0.34 * smooth(0.80, 0.99, edge)))[..., None]
            lifts += 0.00034 * covered * edge
            shine = shine + 0.10 * covered * smooth(0.75, 0.95, edge)
        else:
            colour = colour * (1 + 0.05 * noise(at, 0.0022, 8))[..., None]
        # The cover of its gills, with a line behind it, and a fainter one ahead of that.
        bulge = kind["gills"] + 0.030 * (1 - np.clip(1.25 * (h + 0.05), -1, 1) ** 2)
        for place, deep, shade in ((bulge, 0.0011, 0.75), (0.74 * bulge + 0.01, 0.0004, 0.28)):
            off = (s - place) * long
            line = np.exp(-((off / 0.0011) ** 2)) * smooth(0.86, 0.66, np.abs(h + 0.08))
            colour = mixed(colour, colour * 0.25, shade * line)
            lifts += deep * smooth(-0.012, -0.001, off) * smooth(0.0012, 0.0, off) * smooth(0.95, 0.7, np.abs(h))
        colour = mixed(colour, colour * np.array([0.93, 0.92, 0.90]), head)
        # Its mouth goes back and down from the snout.
        ends, starts, falls = kind["mouth"]
        off = (h - (starts + (falls - starts) * np.clip(s / ends, 0, 1) ** 0.8)) * self.line("bottom", u)
        lips = smooth(ends, 0.86 * ends, s)
        line = np.exp(-((off / 0.0010) ** 2)) * lips
        colour = mixed(colour, np.asarray(DARK), 0.88 * line)
        lifts += lips * (0.0007 * np.exp(-((np.abs(off) - 0.0035) / 0.0022) ** 2) - 0.0014 * line)
        # A nostril on each side.
        eye = kind["eye"]
        for ahead in (0.62, 0.74):
            hole = np.hypot((s - ahead * eye[0]) * long, (h - eye[1] * 0.98) * self.line("top", u))
            colour = mixed(colour, np.asarray(DARK), 0.8 * smooth(0.0016, 0.0008, hole))
        # The line along its side, from the gills to the tail.
        sideline = 0.42 - 0.36 * smooth(0.25, 0.75, s)
        off = (h - sideline) * self.line("top", u)
        fine = np.exp(-((off / 0.0008) ** 2)) * (1 - head) * smooth(1.0, 0.96, s)
        colour = mixed(colour, colour * 0.55, (0.55 if "scales" in kind else 0.35) * fine)
        colour = colour * (1 + 0.05 * clouds(at, 0.05, 3, 21))[..., None]
        metal = kind["silver"] * smooth(-0.95, -0.55, h) * (1 - 0.65 * smooth(*kind["border"], h)) * (1 - 0.35 * head)
        return colour, np.clip(shine + more, 0.12, 0.8), metal, lifts

    def pattern(self, colour, s, h, u, w, at):
        """What only this kind has."""
        name, wavy = self.name, noise(at, (0.05, 0.02, 0.05), 31)
        if name == "mackerel":
            # Dark bars that lean and wave, down to the middle of its side, and a golden shine below them.
            waves = np.sin(2 * np.pi * (u / 0.0135 + 0.9 * h + 0.55 * wavy))
            bars = smooth(0.15, 0.65, waves) * smooth(0.10, 0.34, h) * smooth(0.17, 0.24, s)
            colour = mixed(colour, np.array([12, 32, 44]), 0.82 * bars)
            gold = np.exp(-(((h - 0.10) / 0.13) ** 2)) * smooth(0.2, 0.3, s)
            colour = mixed(colour, np.array([206, 190, 132]), 0.45 * gold)
        elif name == "skipjack":
            for number, middle in enumerate((-0.14, -0.33, -0.52, -0.71)):
                runs = smooth(0.28 + 0.03 * number, 0.36 + 0.03 * number, s) * smooth(0.98, 0.86, s)
                band = np.exp(-(((h - middle + 0.10 * (s - 0.6) + 0.02 * wavy) / 0.052) ** 4)) * runs
                colour = mixed(colour, np.array([34, 42, 70]), 0.85 * band)
        elif name == "trevally":
            # Hard plates along the end of its side, and a dark spot on its gills.
            plates = np.exp(-(((h - 0.05) * self.line("top", u) / 0.0042) ** 4)) * smooth(0.62, 0.72, s) * smooth(1.0, 0.97, s)
            teeth = 0.5 + 0.5 * np.cos(2 * np.pi * u / 0.0062)
            colour = mixed(colour, np.array([120, 126, 116]) * (0.65 + 0.5 * teeth)[..., None], 0.8 * plates)
            spot = np.hypot((s - 0.268) * self.long, (h - 0.36) * self.line("top", u))
            colour = mixed(colour, np.asarray(DARK), 0.75 * smooth(0.0062, 0.0035, spot))
            shades = smooth(0.35, 0.8, np.sin(2 * np.pi * (s - 0.3) * 7.5 + 0.8 * wavy)) * smooth(0.25, 0.4, s) * smooth(0.9, 0.7, s)
            colour = colour * (1 - 0.07 * shades * smooth(-0.3, 0.4, h))[..., None]
        elif name == "tilapia":
            bars = smooth(0.0, 0.9, np.sin(2 * np.pi * (s - 0.23) * 9.2 + 0.7 * wavy)) * smooth(0.25, 0.32, s) * smooth(1.0, 0.94, s)
            colour = mixed(colour, np.array([64, 64, 56]), 0.42 * bars * smooth(-0.75, 0.1, h))
            colour = mixed(colour, np.array([196, 134, 116]), 0.40 * smooth(0.36, 0.12, s) * smooth(0.0, -0.7, h))
        elif name == "carp":
            patches = smooth(0.25, 0.9, clouds(at, 0.05, 4, 40) + 0.55 * h - 0.05)
            colour = mixed(colour, np.array([92, 50, 22]), 0.45 * patches)
        elif name == "catfish":
            marbled = smooth(0.1, 0.8, clouds(at, 0.022, 5, 50)) * smooth(-0.6, 0.0, h)
            colour = mixed(colour, np.array([116, 106, 84]), 0.38 * marbled)
            spots = smooth(0.55, 0.75, noise(at, 0.007, 53)) * smooth(-0.4, 0.2, h) * smooth(0.22, 0.4, s)
            colour = mixed(colour, np.array([198, 190, 168]), 0.38 * spots)
        elif name == "snapper":
            colour = mixed(colour, np.array([236, 150, 128]), 0.28 * smooth(0.2, 1.0, wavy) * smooth(0.5, -0.4, h))
        return colour, -0.06 if name == "catfish" else 0.0

    # -------------------------------------------------------------------------------------------- its fins

    def sheet(self, foot, edge, rays, colour, thick=0.0013, few=(7, 2), cut=0.0, tips=None):
        """A fin between its foot and its edge, which are told for places from 0 to 1 along it, as u, d and l."""
        for fine in (True, False):
            sample = np.linspace(0, 1, 50)
            wide, high = (np.linalg.norm(np.diff(edge(sample), axis=0), axis=1).sum(), np.linalg.norm(edge(sample) - foot(sample), axis=1).max())
            count = (max(int(wide / STEP), 6 * rays), max(int(high / STEP), 10)) if fine else few
            t, r = np.linspace(0, 1, count[0]), np.linspace(0, 1, count[1])
            ribs = 0.5 + 0.5 * np.cos(2 * np.pi * rays * t)
            reach = (1 - cut * (1 - ribs)) if fine else np.full(len(t), 1 - 0.4 * cut)
            a, b = foot(t), edge(t)
            middle = a[:, None] + (b - a)[:, None] * (r[None] * reach[:, None])[..., None]
            half = 0.5 * thick * (1 - 0.72 * r)[None] * ((0.65 + 0.7 * ribs[:, None] ** 3) if fine else np.ones((len(t), 1)))
            half = half * np.minimum(np.minimum(t, 1 - t) * 24 + 0.15, 1)[:, None]
            front, back = middle.copy(), middle.copy()
            front[..., 2] += half
            back[..., 2] -= half
            ring = np.concatenate([front, back[:, ::-1]], 1)
            points, faces = self.place(ring[..., 0], ring[..., 1], ring[..., 2]), net(len(t), 2 * len(r), True)
            if not fine:
                plain = points, outward(points, faces)
                continue
            fan = np.broadcast_to(np.concatenate([r, r[::-1]])[None], ring.shape[:2])
            web = np.broadcast_to(ribs[:, None], ring.shape[:2])
            shade = np.asarray(colour, float) * (0.86 + 0.20 * fan - 0.34 * web**2 * (1 - 0.3 * fan))[..., None]
            shade = shade * (1 + 0.10 * clouds(points, 0.012, 3, 61))[..., None]
            if tips is not None:
                shade = mixed(shade, np.asarray(tips), 0.75 * smooth(0.72, 1.0, fan))
            fine_one = points, outward(points, faces), shade, 0.34 + 0.12 * web
        points, faces, shade, rough = fine_one
        self.add(points, faces, shade, rough, 0.0, plain)

    def fins(self):
        kind, long = self.kind, self.long
        inset = 0.006 * long / 0.3
        for way, start, end, shape, rays, cut in kind["fins"]:
            line = "top" if way > 0 else "bottom"
            at, high, swept = zip(*shape)
            high, swept = through(at, high), through(at, swept)
            # What sits on the belly in pairs leans a little out to both sides.
            pair = way < 0 and end - start < 0.06
            for out in (1, -1) if pair else (0,):
                foot = lambda t, out=out: np.stack([long * (start + (end - start) * t), way * (self.line(line, long * (start + (end - start) * t)) - inset), np.full(len(t), 0.006 * out)], -1)
                edge = lambda t, foot=foot, out=out: foot(t) + np.stack([long * swept(t), way * (long * high(t) + inset), 0.10 * out * long * high(t)], -1)
                few = (max(4, min(9, 3 + int((end - start) * 12))), 2)
                self.sheet(foot, edge, rays, kind["fin"], few=few, cut=cut, tips=self.tips(way))
        for count, start, end, high in [kind["finlets"]] if "finlets" in kind else []:
            for way, line in ((1, "top"), (-1, "bottom")):
                for place in np.linspace(start, end, count):
                    foot = lambda t: np.stack([long * (place + 0.022 * t), way * (self.line(line, long * (place + 0.022 * t)) - 0.002), 0 * t], -1)
                    edge = lambda t: foot(t) + np.stack([long * (0.030 - 0.006 * t), way * (long * high * (1 - 0.8 * t) + 0.002), 0 * t], -1)
                    self.sheet(foot, edge, 3, kind["fin"], thick=0.0010, few=(2, 2))
        # Its tail opens from the root like a fan.
        behind, up = zip(*kind["tail"])
        at = np.linspace(0, 1, len(up))
        behind, up = through(at, behind), through(at, up)
        root = lambda t: np.stack([np.full(len(t), 0.985 * long), self.line("top", long) * (0.92 - 1.84 * t), 0 * t], -1)
        edge = lambda t: np.stack([long * (1 + behind(t)), long * up(t), 0 * t], -1)
        self.sheet(root, edge, 26, kind["fin"], thick=0.0022, few=(9, 3), cut=0.02, tips=self.tips(0))
        # The fins behind its gills lie along its sides.
        start, share, reach, wide = kind["side"]
        for left in (1, -1):
            u, high = start * long, share * float(self.line("top" if share > 0 else "bottom", start * long))
            out = lambda u, d: self.beside(u, np.clip(d / self.line("top" if share > 0 else "bottom", u), -0.95, 0.95))
            foot = lambda t: np.stack([np.full(len(t), u), high + 0.42 * wide * long * (0.5 - t), left * (out(np.full(len(t), u), high + 0.42 * wide * long * (0.5 - t)) - 0.001)], -1)

            def edge(t):
                turn = 0.95 - 1.75 * t
                far = reach * long * (0.55 + 0.45 * np.cos(np.pi * (t - 0.30) / 1.1))
                place, d = u + far * np.cos(0.42 * turn), high + 0.6 * wide * long * turn - 0.10 * far
                return np.stack([place, d, left * (out(place, d) + 0.0055)], -1)

            self.sheet(foot, edge, 13, mixed(np.asarray(kind["fin"], float), np.array([206.0, 196, 176]), 0.25), thick=0.0010, few=(6, 3), cut=0.02)

    def tips(self, way):
        """The colour of the edge of a fin on its back (1), on its belly (-1) or at its tail (0), if it has its own."""
        return {("tilapia", 1): (150, 74, 62), ("tilapia", 0): (158, 84, 70), ("trevally", 1): (54, 56, 50), ("trevally", 0): (62, 60, 50), ("snapper", 0): (134, 30, 28), ("mackerel", 0): (72, 78, 74)}.get((self.name, way))

    # -------------------------------------------------------------------------------------------- small things

    def eyes(self):
        """Clear and bulging, as those of a fresh fish are."""
        s, share, size, iris = self.kind["eye"]
        u, size = s * self.long, size * self.long
        high = share * float(self.line("top", u))
        for left in (1, -1):
            for rings, around in ((40, 160), (3, 10)):
                away, turn = np.linspace(0, 1, rings)[:, None], np.linspace(0, 2 * np.pi, around, endpoint=False)[None]
                a, d = u + size * away * np.cos(turn), high + size * away * np.sin(turn)
                out = self.beside(a, np.clip(d / self.line("top", a), -0.98, 0.98))
                l = left * (out + 0.0002 + 0.30 * size * np.sqrt(np.clip(1.04 - away**2, 0, 1)) - 0.02 * size)
                points = self.place(a, d, l)
                faces = net(rings, around, True)
                # Seen from outside it, on whichever side.
                faces = faces if (np.cross(points[1, 0] - points[0, 0], points[1, around // 4] - points[0, 0])[2] * left < 0) else faces[:, ::-1]
                if rings == 40:
                    fine = points, faces
                    ring = np.broadcast_to(away, points.shape[:2])
                    colour = mixed(np.asarray(iris, float) * (0.8 + 0.35 * noise(points, 0.0015, 71))[..., None], np.array([10.0, 10, 12]), smooth(0.56, 0.50, ring))
                    colour = mixed(colour, np.array([30.0, 28, 28]), smooth(0.84, 0.97, ring))
                else:
                    self.add(fine[0], fine[1], colour, 0.08, 0.0, (points, faces))

    def barbels(self):
        """The threads around the mouth of a carp or a catfish."""
        for s, share, reach, thick in self.kind.get("barbels", []):
            u, high = s * self.long, share * float(self.line("top" if share > 0 else "bottom", s * self.long))
            out = float(self.beside(u, share))
            for left in (1, -1):
                t = lambda count: np.linspace(0, 1, count)
                way = lambda t: np.stack([u + reach * self.long * (0.10 * t + 0.72 * t**2), high - 0.18 * reach * self.long * np.sin(2.6 * t), left * (out - 0.002 + reach * self.long * 0.62 * np.sin(1.35 * t))], -1)
                made = []
                for count, around in ((90, 14), (5, 4)):
                    line, turn = way(t(count)), np.linspace(0, 2 * np.pi, around, endpoint=False)
                    thin = (0.5 * thick * (1 - 0.8 * t(count)))[:, None]
                    ring = line[:, None] + np.stack([0.4 * thin * np.cos(turn), thin * np.sin(turn), thin * np.cos(turn)], -1)
                    # What lies below it stops it.
                    points = self.place(ring[..., 0], ring[..., 1], ring[..., 2])
                    points[..., 2] = np.maximum(points[..., 2], 0.0004)
                    made.append((points, outward(points, net(count, around, True))))
                self.add(*made[0], np.asarray(self.kind["colours"][1], float) * 0.8, 0.35, 0.0, made[1])

    def add(self, points, faces, colour, rough, metal, drawn):
        flat = points.reshape(-1, 3)
        colour = np.asarray(colour, np.float32)
        colour = np.clip(colour, 0, 255).reshape(-1, 3)
        spread = lambda it: np.broadcast_to(np.asarray(it, np.float32), points.shape[:2]).ravel() if np.ndim(it) else it
        self.model.add(flat, outward(flat, faces) if len(points) > 45 else faces, colour, spread(rough), spread(metal), (drawn[0].reshape(-1, 3), drawn[1]))


def outward(points, faces):
    """The triangles of a closed body, all of them so that one sees them from outside."""
    flat = points.reshape(-1, 3)
    flat = flat - flat.mean(0)
    a, b, c = (flat[faces[:, it]] for it in range(3))
    return faces if np.einsum("ij,ij->", a, np.cross(b, c)) > 0 else faces[:, ::-1]


def scales(u, w, size):
    """For every place on the skin how far it is from the middle of its scale to the edge of that, from 0 to 1, and
    a number for the scale. Each lies over the ones behind it."""
    ahead, wide, reach = 0.56 * size, size, 0.74 * size
    first = np.ceil((u - reach) / ahead).astype(np.int32)
    edge, own = np.ones(u.shape), np.zeros(u.shape)
    found = np.zeros(u.shape, bool)
    for step in range(3):
        column = first + step
        shift = 0.5 * (column & 1)
        row = np.floor(w / wide - shift + 0.5).astype(np.int32)
        away = np.hypot(u - column * ahead, w - (row + shift) * wide) / reach
        new = ~found & (away < 1)
        edge, own = np.where(new, away, edge), np.where(new, ORDER[(ORDER[column & 255] + row) & 255] / 255, own)
        found |= new
    return edge, own


def main():
    out = begin()
    fish = Fish(os.path.splitext(os.path.basename(out))[0])
    fish.body()
    fish.fins()
    fish.eyes()
    fish.barbels()
    fish.model.save(out)


if __name__ == "__main__":
    main()
