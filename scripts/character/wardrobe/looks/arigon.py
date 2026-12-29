"""Arigon: for the mountains. Olive, sand and rust, with maps, peaks and pockets."""

import numpy as np

import motifs as M
from cloth import MM, TAU, band, clouds, line, noise, ramp
from looks import shop

sold = shop("Arigon")
OLIVE, SAND, RUST, FOREST, CREAM, BARK = "#5a5f3c", "#c8b18a", "#a8502b", "#2c4234", "#e6dcc6", "#3d2d22"
LOGO = "Staatliches-Regular"


def range_(it, low, high, what, seed, where):
    """Everything below the line of a mountain range that runs all around him."""
    turn = np.linspace(-np.pi, np.pi, 900)
    line_ = lambda far, more: noise(far * np.cos(turn), far * np.sin(turn), seed + more)
    shape = 0.62 * np.abs(2 * line_(2.2, 0) - 1) + 0.28 * np.abs(2 * line_(6.0, 1) - 1) + 0.10 * line_(19.0, 2)
    top = high - (high - low) * shape / shape.max()
    it.dye(what, ramp(np.interp(it.turn, turn, top) - it.v, -0.6 * MM, 0.6 * MM) * where)


def _peaks(what):
    """Two peaks, which look the same in a mirror."""
    it = M.Sheet(1.6)
    it.shape([(-1.45, -0.85), (-0.45, 0.85), (0.0, 0.10), (0.45, 0.85), (1.45, -0.85), (0.95, -0.85), (0.45, 0.05), (0.0, -0.72), (-0.45, 0.05), (-0.95, -0.85)], what)
    return it.done()


# --- T-shirts ---------------------------------------------------------------------------------------------------------


@sold("ridge-tee", "Ridge Tee", "tee-crew", 115)
def _(it):
    it.tee(SAND)
    for low, high, what, seed in ((1.16, 1.30, "#c98d54", 3), (1.10, 1.23, RUST, 14), (1.05, 1.17, "#6b3a22", 27), (1.00, 1.10, "#33291f", 41)):
        range_(it, low, high, what, seed, it.trunk)
    it.knit()
    it.hems()
    it.both(M.words("ARIGON", LOGO, BARK, apart=0.2), 0.13, 1.34)


@sold("contour-tee", "Contour Tee", "tee-boxy", 125)
def _(it):
    it.tee("#4b5237")
    it.dye("#a9ae7d", 0.85 * M.contours(it.u + 0.7 * it.back + 1.4 * it.on_arm, it.v) * ramp(it.neck, 20 * MM, 21 * MM))
    it.chest(M.words("3142 M", LOGO, CREAM, apart=0.1), 0.060, 1.32, 0.085)


@sold("compass-tee", "Compass Tee", "tee-crew", 110)
def _(it):
    it.tee(CREAM, collar="#6d6a4c")
    it.both(M.compass("#33301f", RUST), 0.275, 1.24)


@sold("summit-tee", "Summit Tee", "tee-crew", 110)
def _(it):
    it.tee("#7c3a22", thread="#c98d54")
    it.both(M.summit("#e9b872", "#f6e9c9", ["#b5532a", "#6d3b22", "#2f3323"], "ARIGON"), 0.27)


@sold("field-camo-tee", "Field Camo Tee", "tee-boxy", 120)
def _(it):
    it.tee(M.camouflage(it.u + 0.8 * it.back + 1.7 * it.on_arm, it.v, ["#7b7a4b", "#4c5a34", "#2b2a1c", "#a99a6b"]), collar="#33301f")


@sold("trail-marker-tee", "Trail Marker Tee", "tee-crew", 105)
def _(it):
    it.tee("#8e9088")
    it.heather("#c9cbc2", 0.4)
    for low, what in ((1.310, "#ece8dc"), (1.262, "#b32b22"), (1.214, "#ece8dc")):
        rough = 2.2 * MM * (noise(it.u / 0.012, it.v / 0.004, 3) - 0.5)
        it.dye(what, band(it.v + rough, low - 0.021, low + 0.021, 1.2 * MM) * band(it.u + 2 * rough, -0.065, 0.065, 1.2 * MM) * it.trunk * (0.86 + 0.14 * noise(it.u / 0.003, it.v / 0.02, 8)))
    it.shoulders(M.words("STAY ON THE TRAIL", LOGO, "#2b2d28", apart=0.12), 0.26, 1.37)


@sold("lava-tee", "Lava V-Neck", "tee-vneck", 125)
def _(it):
    high = it.v + 0.05 * (clouds(it.u / 0.07 + 5 * it.back, it.v / 0.05, 3) - 0.5)
    fall = lambda low, top: ramp(high, low, top)
    light = M.mix_of(np.broadcast_to(M.colour("#e8742a"), (len(it.u), 3)), M.colour("#8f2a16"), fall(0.93, 1.04))
    it.tee(M.mix_of(light, M.colour("#2b201d"), np.where(it.on_arm, 1, fall(1.02, 1.17))), high=14 * MM)


@sold("expedition-tee", "Expedition Raglan", "tee-raglan", 125)
def _(it):
    sleeves = it.old.mean(1) < 0.25
    it.tee(np.where(sleeves[:, None], M.colour(OLIVE), M.colour(CREAM)), collar=OLIVE)
    it.chest(M.words("EXPEDITION", LOGO, BARK, apart=0.1), 0.24, 1.28)
    it.stripes(np.where(it.ahead & (np.abs(it.u) < 0.12), it.v, 0), [(1.240, 1.246, RUST)])
    it.chest(M.words("NIRWANA HIGHLANDS   07", LOGO, BARK, apart=0.1), 0.22, 1.215)
    it.shoulders(M.words("07", LOGO, BARK), 0.22, 1.23)


@sold("fern-tee", "Fern Tee", "tee-crew", 115)
def _(it):
    it.tee(FOREST, thread="#6f9470")
    fern = M.Sheet(0.86, 900)
    M.frond(fern, -0.62, -0.92, 1.18, 2.15, "#a5c08a", 0.42, 40, "#d7e2b8", 0.24)
    it.both(fern.done(), 0.30, 1.20)


@sold("stone-pocket-tee", "Stone Pocket Tee", "tee-boxy", 110)
def _(it):
    it.tee("#77756e")
    it.heather("#a7a59c", 0.4)
    it.pocket(0.080, 1.335, 0.105, 0.125, 0, RUST, CREAM, both=False, point=0.016)
    it.shoulders(_peaks(RUST), 0.17, 1.33)


# --- Shorts -----------------------------------------------------------------------------------------------------------


@sold("cargo-shorts", "Cargo Shorts", "cargo-shorts", 120)
def _(it):
    it.trousers(OLIVE, "#8d916a", 1.4, seams=False)


@sold("trek-shorts", "Trek Shorts", "chino-shorts", 125)
def _(it):
    it.trousers(SAND, "#8f7a55", 1.2)
    it.dye(RUST, band(it.u, -0.045, 0.030, 0.8 * MM) * (it.y < 0.90))
    it.knit(0.04)
    for at in (-0.045, 0.030):
        it.seam(it.u - at, 0.6)
    it.aside(M.words("ARIGON", LOGO, CREAM, apart=0.1), 0.605, 0.050, ahead=0.0)


@sold("river-shorts", "River Shorts", "board-shorts", 115)
def _(it):
    it.trousers(FOREST, "#6f9470", 0.6)
    it.dye("#7fa58a", 0.85 * M.contours(it.u + 0.9 * it.left, it.v, 0.10, 0.13))
    it.stripes(it.hem, [(0.028, 0.036, RUST)])


@sold("camo-shorts", "Camo Shorts", "sweat-shorts", 115)
def _(it):
    it.trousers(M.camouflage(it.u + 1.3 * it.left, it.v, ["#a08d63", "#6b5a3a", "#3a3123", "#c9b88f"]), "#3a3123", 0.8, seams=False)


# --- Pants ------------------------------------------------------------------------------------------------------------


@sold("hiking-pants", "Hiking Pants", "cargo-pants", 240)
def _(it):
    it.trousers("#77756e", "#4b4a45", 1.2)
    knee = band(it.y, 0.395, 0.605, 0.8 * MM) * (it.u > 0.035) * (it.u < 0.235)
    it.dye("#33322e", knee)
    it.knit(0.05)
    for away in (it.y - 0.395, it.y - 0.605):
        it.seam(np.where((it.u > 0.035) & (it.u < 0.235), away, 1.0), 0.6)
    it.thigh_pockets(0.70, 0.135, 0.150, 0.045, "#6b6962", RUST)
    it.aside(M.words("ARIGON", LOGO, CREAM, apart=0.1), 0.575, 0.045)
    it.seat_pockets("#33322e", "#77756e")


@sold("field-chinos", "Field Chinos", "chinos", 195)
def _(it):
    it.trousers("#a48d62", "#6f5d3a", 1.4)
    it.hip_pockets("#6f5d3a")
    it.seat_pockets(None, "#6f5d3a")


@sold("bark-jeans", "Bark Jeans", "jeans", 210)
def _(it):
    it.denim("#231811", "#8a6a4c", "#d0a35c", 1.2, 0.3)


@sold("basalt-joggers", "Basalt Joggers", "joggers", 185)
def _(it):
    it.trousers("#3c3e40", "#6a6d70", seams=False)
    it.heather("#5c5f62", 0.35)
    it.rib(1 - ramp(it.hem, 0.045, 0.050), it.u)
    it.seam(it.hem - 0.050)
    it.patch(np.where(np.abs(it.x) > 0.1, np.minimum(9 * MM - np.abs(it.u - 0.02), np.minimum(0.79 - it.y, it.y - 0.63)), -1), it.y, RUST)
    it.aside(M.words("ARIGON", LOGO, RUST, apart=0.1), 0.17, 0.050)


@sold("zip-off-pants", "Zip-Off Pants", "wide-pants", 230)
def _(it):
    it.trousers("#bba67c", "#8a774f", 1.1)
    it.dye("#a8936a", ramp(0.545 - it.y, 0, 1 * MM))
    away = np.abs(it.y - 0.545)
    it.shade(0.7, 1 - ramp(away, 5 * MM, 12 * MM))
    it.dye("#3a3123", band(away, -1, 6 * MM, 0.8 * MM))
    teeth = band(away, -1, 2.2 * MM, 0.6 * MM)
    it.dye("#b9b9b4", teeth * (((it.u / (2.7 * MM)) % 1) < 0.62))
    it.gleam(0.8, teeth)
    it.hip_pockets("#8a774f")
    it.thigh_pockets(0.735, 0.120, 0.130, 0.040, None, "#8a774f")


# --- Shirts -----------------------------------------------------------------------------------------------------------


@sold("ranger-shirt", "Ranger Shirt, zipped", "work", 210)
def _(it):
    it.shirt("#a3905f", "#6f5d3a")
    it.yoke("#5c4a2e", "#a3905f", 1.355, 0.25)
    it.chest(M.words("RANGER", LOGO, CREAM, apart=0.15), 0.075, 1.32, 0.085)
    it.shoulders(M.summit("#e9b872", "#f6e9c9", ["#b5532a", "#6d3b22", "#2f3323"], "ARIGON"), 0.17, 1.22)
    it.zip("#5c4a2e", "#b99a55")


@sold("storm-shell", "Storm Shell, zipped", "jacket", 340)
def _(it):
    it.shirt("#c4591f", "#7a3512")
    dark = (it.v > 1.31 + 0.5 * np.abs(it.u) * ~it.back) * it.trunk + it.on_arm * (it.v > 1.24)
    it.dye("#23282a", np.clip(dark, 0, 1))
    it.seam(np.where(it.trunk, it.v - 1.31 - 0.5 * np.abs(it.u) * ~it.back, 1.0), 0.6)
    it.dye("#23282a", (it.cuff < 0.035) * it.on_arm)
    it.shoulders(M.words("ARIGON", LOGO, CREAM, apart=0.25), 0.19, 1.345)
    it.chest(M.words("ARIGON", LOGO, CREAM, apart=0.15), 0.060, 1.345, 0.090)
    it.gleam(0.42)
    it.zip("#23282a", "#e9b872")


@sold("trail-shirt", "Trail Shirt, zipped", "linen", 185)
def _(it):
    it.shirt("#6f8069", "#47553f", 0.8)
    it.pocket(0.085, 1.325, 0.105, 0.115, 0.042, None, "#47553f")
    it.shoulders(M.compass(CREAM, "#b5532a"), 0.17, 1.24)
    it.zip("#47553f", "#d9c7a3")


@sold("flannel-shirt", "Flannel Shirt, unzipped", "denim-open", 205)
def _(it):
    it.shirt(M.plaid(it.u, it.v, "#a3392a", [(0.0, 0.34, "#2a1512"), (0.46, 0.50, "#e8d9b8"), (0.62, 0.66, "#e8d9b8")], 0.115), "#2a1512", 0.5)
    it.zip("#2a1512", "#b99a55")
    it.worn_below = CREAM


@sold("trek-shirt", "Trek Linen, unzipped", "linen-open", 180)
def _(it):
    it.shirt("#c4a67a", "#8a6f45", 0.9)
    it.heather("#d9c096", 0.35)
    it.yoke("#a8502b", "#d9c096", 1.36)
    it.zip("#6d3b22", "#d9c7a3")
    it.worn_below = "#3d4a3a"


@sold("camo-shirt", "Camo Shirt, unzipped", "work-open", 195)
def _(it):
    it.shirt(M.camouflage(it.u + 0.8 * it.back + 1.7 * it.on_arm, it.v, ["#7b7a4b", "#4c5a34", "#2b2a1c", "#a99a6b"]), "#2b2a1c")
    it.zip("#2b2a1c", "#8b8982")
    it.worn_below = "#23241c"


# --- Shoes ------------------------------------------------------------------------------------------------------------


@sold("trail-runner", "Trail Runner", "runner", 390)
def _(it):
    it.shoe(OLIVE, CREAM, "#e07b2a", "#8d916a", 0.2, heel="#33322e", toe="#33322e", stay="#33322e", tongue="#e07b2a")
    it.stripes(np.where(it.part == 9, it.v, 9), [(-0.030, -0.010, "#33322e")])
    it.badge(_peaks("#e07b2a"), 0.055, 0.035, 0.036)


@sold("boulder-high-top", "Boulder High-Top", "high-top", 460)
def _(it):
    it.shoe("#6d4526", "#d9c7a3", RUST, "#d0a35c", 0.5, heel="#4a2d18", toe="#4a2d18", stay="#57361d", tongue="#8a5c34", lining="#c8b18a")


@sold("basalt-chunky", "Basalt Chunky", "chunky", 430)
def _(it):
    it.shoe("#4b4c4e", "#26272a", "#c8b18a", "#77756e", 0.2, heel="#2f3032", toe="#2f3032", tongue="#5d5e60")
    it.stripes(np.where(it.part == 9, it.v, 9), [(-0.004, 0.003, RUST)])


@sold("moss-sneaker", "Moss Suede", "sneaker", 360)
def _(it):
    it.shoe("#4f5c3f", "#b98b52", CREAM, "#8fa07a", 0.0, heel="#33402b", toe="#5d6b4b", lining="#8a6f45")


@sold("sandstone-slip-on", "Sandstone Slip-On", "slip-on", 310)
def _(it):
    it.shoe(SAND, "#a98a5a", BARK, "#8f7a55", 0.0, stay=RUST, heel=RUST, lining="#e6dcc6")
    it.shade(0.70 + 0.45 * (((it.u + 0.7 * it.v) / (7 * MM)) % 1), it.part == 9)
