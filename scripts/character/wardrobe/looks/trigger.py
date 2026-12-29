"""Trigger: from the workshop. Black, warning yellow and denim, with sparks and oil."""

import numpy as np

import motifs as M
from cloth import MM, TAU, band, clouds, line, noise, ramp
from looks import shop

sold = shop("Trigger")
BLACK, YELLOW, WHITE, STEEL, OIL = "#1a1a1b", "#edb110", "#e7e4dd", "#7d8287", "#2a2d31"
LOGO = "BlackOpsOne-Regular"


def hazard(u, v, wide=0.052):
    """Slanting stripes that warn: how much of each pixel is yellow."""
    at = ((u + v) / wide) % 1
    return np.clip((0.25 - np.abs(at - 0.5)) * wide / (0.8 * MM) + 0.5, 0, 1)


# --- T-shirts ---------------------------------------------------------------------------------------------------------


@sold("hazard-tee", "Hazard Tee", "tee-boxy", 110)
def _(it):
    it.tee(BLACK, thread="#4a4a4c")
    on = band(it.v, 1.175, 1.245, 0.8 * MM) * it.trunk
    it.dye(M.mix_of(np.broadcast_to(M.colour(BLACK), (len(it.u), 3)), M.colour(YELLOW), hazard(it.u, it.v)), on)
    it.stripes(np.where(it.trunk, it.v, 0), [(1.160, 1.166, YELLOW), (1.254, 1.260, YELLOW)])
    it.both(M.words("TRIGGER", LOGO, YELLOW), 0.27, 1.305)


@sold("flash-tee", "Flash Tee", "tee-crew", 100)
def _(it):
    it.tee(YELLOW, collar=BLACK, thread="#8a6400")
    it.both(M.bolt(BLACK), 0.185, 1.23)


@sold("gauge-tee", "Redline Gauge Tee", "tee-crew", 105)
def _(it):
    it.tee("#9a9da0")
    it.heather("#d0d2d3", 0.4)
    it.both(M.gauge("#1c1d1f", "#c4221f"), 0.31, 1.25, 1.1)


@sold("torque-tee", "Torque Tee", "tee-crew", 100)
def _(it):
    it.tee(WHITE, thread="#b9b5aa")
    it.both(M.spanners("#1e2024", "FULL TORQUE", "TRIGGER"), 0.28)
    it.chest(M.words("60 Nm", LOGO, "#c4221f"), 0.045, 1.12, 0.10)


@sold("grease-tee", "Acid Wash Tee", "tee-boxy", 120)
def _(it):
    it.tee(BLACK)
    spots = clouds(it.u / 0.035 + 9 * it.back, it.v / 0.035, 7, 5)
    veins = np.abs(clouds(it.u / 0.05 + 4 * it.back, it.v / 0.05, 17, 4) - 0.5)
    it.dye("#8d8f92", 0.75 * ramp(spots, 0.48, 0.72))
    it.dye("#b9babb", 0.55 * ramp(0.035 - veins, 0, 0.03))
    it.rib(1 - ramp(it.neck, 17 * MM, 19 * MM), it.round_neck)
    it.seam(it.neck - 19 * MM)
    it.hems()


@sold("voltage-tee", "High Voltage Tee", "tee-boxy", 125)
def _(it):
    it.tee(BLACK, thread="#4a4a4c")
    it.shoulders(M.words("HIGH", LOGO, WHITE), 0.17, 1.355)
    it.shoulders(M.words("VOLTAGE", LOGO, WHITE), 0.28, 1.075)
    it.shoulders(M.bolt(YELLOW, BLACK, 0.03), 0.22, 1.21)
    it.chest(M.bolt(YELLOW), 0.040, 1.32, 0.085)


@sold("number-nine-tee", "Number 9 Raglan", "tee-raglan", 115)
def _(it):
    sleeves = it.old.mean(1) < 0.25
    it.tee(np.where(sleeves[:, None], M.colour(BLACK), M.colour("#b7b9ba")), collar=BLACK)
    # Along the seam below his arm the sleeve has an edge, too.
    low = it.y < 1.195 + 0.15 * (np.abs(it.x) - 0.20)
    it.dye(YELLOW, (band(it.cuff, 0.055, 0.068, 1 * MM) + band(it.cuff, 0.078, 0.082, 1 * MM)) * sleeves * low * (np.abs(it.x) > 0.20))
    it.chest(M.words("9", "AlfaSlabOne-Regular", BLACK), 0.155, 1.24)
    it.shoulders(M.words("9", "AlfaSlabOne-Regular", BLACK), 0.20, 1.20)


@sold("petrol-tee", "Petrol V-Neck", "tee-vneck", 100)
def _(it):
    it.tee("#23424d", high=14 * MM)
    it.heather("#3b6472", 0.4)
    it.chest(M.words("TRIGGER", LOGO, YELLOW), 0.075, 1.315, 0.082)
    it.shoulders(M.spanners("#4c8293", None, "TRIGGER"), 0.25, 1.23)


@sold("blueprint-tee", "Blueprint Tee", "tee-crew", 120)
def _(it):
    it.tee("#24467c", thread="#7d9cc9")
    grid = np.maximum(line((it.u / 0.03 % 1 - 0.5) * 0.03, 0.7 * MM, 0.7 * MM), line((it.v / 0.03 % 1 - 0.5) * 0.03, 0.7 * MM, 0.7 * MM))
    it.dye("#6f92c8", 0.45 * grid * it.trunk * ramp(it.neck, 20 * MM, 21 * MM))
    it.both(M.blueprint("#e8eef5"), 0.28, 1.21)


@sold("half-tank-tee", "Half Tank Tee", "tee-crew", 110)
def _(it):
    it.tee(OIL, thread="#5b5f64")
    level = 1.165 + 0.012 * np.sin(5 * it.turn) + 0.005 * np.sin(11 * it.turn + 1)
    full = ramp(level - it.v, -0.6 * MM, 0.6 * MM) * it.trunk
    it.dye(YELLOW, full)
    it.dye("#fbd34f", line(it.v - level + 4 * MM, 4 * MM, 1 * MM) * it.trunk)
    it.knit()
    it.hems()
    it.both(M.words("HALF TANK", LOGO, YELLOW), 0.25, 1.28)


# --- Shorts -----------------------------------------------------------------------------------------------------------


@sold("denim-shorts", "Denim Shorts", "denim-shorts", 130)
def _(it):
    it.denim("#16263f", "#9db8d2")
    # They were jeans once: the ends are frayed.
    it.dye("#dfe6ea", (1 - ramp(it.hem, 3 * MM, 13 * MM)) * (0.35 + 0.65 * (noise(it.u / (0.8 * MM), it.v / 0.02, 3) > 0.5)))


@sold("workshop-shorts", "Workshop Shorts", "cargo-shorts", 135)
def _(it):
    it.trousers("#222224", YELLOW, 1.4, two=True, seams=False)
    it.stitch(np.where(it.y < 0.86, it.u, 1.0), it.v, YELLOW)
    it.stitch(np.where(it.y < 0.86, it.u - 6 * MM, 1.0), it.v, YELLOW)


@sold("pitstop-shorts", "Pitstop Shorts", "sweat-shorts", 105)
def _(it):
    it.trousers("#85888b", "#5b5e61", seams=False)
    it.heather("#b9bbbd", 0.4)
    it.stripes(np.abs(it.u) + 9 * (it.y > 0.90), [(-1, 0.016, BLACK), (0.0, 0.006, YELLOW)])


@sold("hazard-shorts", "Hazard Shorts", "board-shorts", 120)
def _(it):
    it.trousers(BLACK, "#4a4a4c", 0.6)
    on = band(it.hem, 0.030, 0.085, 0.8 * MM)
    it.dye(M.mix_of(np.broadcast_to(M.colour(BLACK), (len(it.u), 3)), M.colour(YELLOW), hazard(it.u, it.v)), on)
    it.stripes(it.hem, [(0.020, 0.025, YELLOW), (0.090, 0.095, YELLOW)])


# --- Pants ------------------------------------------------------------------------------------------------------------


@sold("blue-jeans", "Blue Jeans", "jeans", 250)
def _(it):
    it.denim("#121f35", "#8fa9c6", wash=1.25, gone=0.2)


@sold("carpenter-pants", "Carpenter Pants", "chinos", 235)
def _(it):
    it.trousers("#9c6b38", "#e0c08a", 1.2, two=True)
    inside = np.minimum(np.minimum(it.y - 0.36, 0.66 - it.y), np.minimum(it.u - 0.028, 0.240 - it.u))
    it.patch(inside, it.u + it.v, "#8f6031", "#e0c08a")
    it.seat_pockets("#8f6031", "#e0c08a")
    loop = np.minimum(np.minimum(0.62 - it.y, it.y - 0.50), 0.014 - np.abs(it.z + 0.045))
    it.patch(np.where((np.abs(it.x) > 0.1) & it.left, loop, -1), it.y, "#8f6031", "#e0c08a")


@sold("rider-pants", "Rider Pants", "cargo-pants", 290)
def _(it):
    it.trousers("#1c1c1e", "#4a4a4c", 1.2)
    out = np.minimum(it.u - 0.060, 0.215 - it.u)
    inside = np.minimum(np.minimum(it.y - 0.375, 0.610 - it.y), out)
    it.patch(inside, it.u + it.v, "#2c2c2f", YELLOW)
    for at in np.arange(0.405, 0.60, 0.026):
        it.seam(np.where(inside > 4 * MM, it.y - at, 1.0), 0.5, 2.5 * MM)
    it.gleam(0.55, ramp(inside, 0, 2 * MM))
    it.stripes(np.abs(it.u + 0.02) + 9 * (it.y > 0.90), [(-1, 0.007, YELLOW)])
    it.aside(M.words("TRIGGER", LOGO, YELLOW), 0.30, 0.09, ahead=0.0)


@sold("grease-joggers", "Grease Joggers", "joggers", 195)
def _(it):
    it.trousers("#5c5f63", "#3c3e41", seams=False)
    it.dye("#232426", 0.85 * ramp(M.clouds(it.u / 0.06 + 4 * it.left, it.v / 0.06, 9, 5), 0.58, 0.70) * ramp(-it.y, -0.75, -0.35))
    it.rib(1 - ramp(it.hem, 0.045, 0.050), it.u)
    it.seam(it.hem - 0.050)
    it.aside(M.bolt(YELLOW), 0.64, 0.045)


@sold("wide-denim", "Wide Denim", "wide-pants", 270)
def _(it):
    worn = 0.30 * ramp(M.clouds(it.u / 0.05 + 6 * it.left, it.v / 0.12, 5), 0.35, 0.75) + 0.35 * np.exp(-(((it.u - 0.13) / 0.05) ** 2) - ((it.y - 0.60) / 0.13) ** 2)
    it.trousers(M.mix_of(np.broadcast_to(M.colour("#4d6c93"), (len(it.u), 3)), M.colour("#c3d3e2"), worn), "#c08a42", 1.5, two=True)
    it.shade(0.92 + 0.16 * (((it.u + it.v) / (1.5 * MM)) % 1))
    it.seat_pockets(None, "#c08a42")
    it.hip_pockets("#c08a42")


# --- Shirts -----------------------------------------------------------------------------------------------------------


@sold("rider-jacket", "Rider Jacket, zipped", "jacket", 420)
def _(it):
    it.shirt("#1c1b1c", "#3f3d3e", ends="#161617")
    it.shade(1 + 0.5 * (clouds(it.u / 0.012, it.v / 0.012, 5, 3) - 0.5))
    it.yoke(None, "#3f3d3e", 1.35)
    it.stripes(np.where(it.on_arm, np.abs(it.u), 9), [(0.010, 0.017, YELLOW), (0.022, 0.029, YELLOW)])
    it.shoulders(M.words("TRIGGER", LOGO, YELLOW), 0.27, 1.27)
    it.shoulders(M.bolt(YELLOW), 0.10, 1.12)
    it.gleam(0.72, ramp(it.hem, 0.046, 0.048))
    it.zip("#111112", "#d5d3cc")


@sold("mechanic-shirt", "Mechanic Shirt, zipped", "work", 180)
def _(it):
    it.shirt("#4e6172", "#2f3d4a")
    it.dye("#2b3640", (it.cuff < 0.035) * it.on_arm)
    name = M.Sheet(2.4)
    name.box((-2.3, -0.9), (2.3, 0.9), "#e7e4dd", "#c4221f", 0.10, 0.25)
    name.words("Trigger", "Lobster-Regular", 0, 0, 0.80, "#c4221f")
    it.chest(name.done(), 0.085, 1.315, 0.085)
    it.shoulders(M.spanners("#e7e4dd", "GARAGE", "TRIGGER"), 0.25, 1.24)
    it.zip("#2b3640")


@sold("dark-denim-shirt", "Dark Denim Shirt, zipped", "denim", 230)
def _(it):
    it.dye("#1d2a40")
    it.denim("#0f1828", "#4f6b92", "#c08a42", 1.3)
    it.zip("#15203a", "#c9a45c", thread="#c08a42")


@sold("denim-jacket", "Denim Jacket, unzipped", "denim-open", 260)
def _(it):
    it.denim("#3a5a80", "#c6d8e8", "#c08a42", 0.8)
    it.shoulders(M.bolt("#edb110", "#1a1a1b", 0.05), 0.19, 1.19)
    it.zip("#2f4a6c", "#c9a45c", thread="#c08a42")
    it.worn_below = BLACK


@sold("garage-shirt", "Garage Shirt, unzipped", "work-open", 170)
def _(it):
    it.shirt(BLACK, YELLOW)
    it.stripes(np.where(it.trunk, it.v, 0), [(1.150, 1.215, YELLOW), (1.225, 1.231, YELLOW)])
    it.shoulders(M.words("GARAGE", LOGO, YELLOW), 0.27, 1.30)
    it.zip(YELLOW, "#c9c9c6")
    it.worn_below = "#9a9da0"


@sold("bolt-jacket", "Bolt Bomber, unzipped", "jacket-open", 290)
def _(it):
    it.shirt("#4b5136", "#2c301f", ends="#2c301f")
    it.shoulders(M.bolt("#e8742a", "#e7e4dd", 0.03), 0.22, 1.20)
    it.patch(np.where(it.on_arm & (it.x > 0), np.minimum(0.024 - np.abs(it.u - 0.01), 0.045 - np.abs(it.v - 1.27)), -1), it.v, "#e8742a", "#2c301f")
    it.gleam(0.34, ramp(it.hem, 0.046, 0.048) * np.where(it.on_arm, ramp(it.cuff, 0.046, 0.048), 1))
    it.zip("#e8742a", "#d5d3cc")
    it.worn_below = BLACK


# --- Shoes ------------------------------------------------------------------------------------------------------------


@sold("bolt-high-top", "Bolt High-Top", "high-top", 410)
def _(it):
    it.shoe(BLACK, WHITE, YELLOW, "#4a4a4c", 0.4, heel=YELLOW, toe=BLACK, tongue=YELLOW)
    it.badge(M.bolt(YELLOW), 0.034, 0.028, 0.050, turn=-0.35)
    it.stripes(np.where(it.part == 9, it.v, 9), [(-0.006, -0.001, YELLOW)])


@sold("torque-runner", "Torque Runner", "runner", 370)
def _(it):
    it.shoe(STEEL, "#26282b", YELLOW, "#4b4f54", 0.3, heel=YELLOW, stay=OIL, toe=OIL, tongue=OIL)
    it.dye(YELLOW, (it.part == 9) * (it.v > -0.006) * (it.u < 0.05))


@sold("welder-shoes", "Welder Low", "sneaker", 340)
def _(it):
    it.shoe("#a87035", "#d8c59a", "#2a2320", "#e0c08a", 0.45, toe="#3a2a1c", heel="#3a2a1c", tongue="#8a5a2a", lining="#5c4128")


@sold("hazard-chunky", "Hazard Chunky", "chunky", 440)
def _(it):
    it.shoe("#2a2a2c", BLACK, YELLOW, "#5a5a5c", 0.3, stay=BLACK, tongue=YELLOW)
    stripe = hazard(it.u, it.v, 0.020)
    it.dye(M.mix_of(np.broadcast_to(M.colour(BLACK), (len(it.u), 3)), M.colour(YELLOW), stripe), (it.part == 9) * (it.v > -0.012) * (it.v < 0.006))
    it.dye(YELLOW, it.part == 2)


@sold("denim-slip-on", "Denim Slip-On", "slip-on", 300)
def _(it):
    it.shoe("#3d5a80", "#e4e1da", BLACK, "#c08a42", 0.0, stay="#22344f", heel="#22344f")
    it.shade(0.88 + 0.24 * (((it.u + it.v + it.x) / (1.6 * MM)) % 1), np.isin(it.part, (0, 1, 2, 3, 4)))
    it.stripes(np.where(it.part == 9, it.v, 9), [(-0.004, 0.000, "#c08a42")])
