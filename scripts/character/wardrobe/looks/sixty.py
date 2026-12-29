"""60second: fast, loud and cheap. Black, white and red, and everything is about time."""

import numpy as np

import motifs as M
from cloth import MM, TAU, band, line, ramp
from looks import shop

sold = shop("60second")
BLACK, WHITE, RED = "#19191b", "#e9e7e3", "#cf1f2a"
LOGO = "ArchivoBlack-Regular"


# --- T-shirts ---------------------------------------------------------------------------------------------------------


@sold("white-tee", "White T-Shirt", "tee-crew", 75)
def _(it):
    it.tee(WHITE)
    it.shoulders(M.words("60second", LOGO, "#a9a7a2", slant=0.2), 0.07, 1.425)


@sold("countdown-tee", "Countdown Tee", "tee-boxy", 95)
def _(it):
    it.tee(BLACK, thread="#3a3a3d")
    it.chest(M.digits("00:60", RED, "#36090d"), 0.30, 1.265)
    it.chest(M.words("60second", LOGO, WHITE, slant=0.2), 0.12, 1.185)
    it.shoulders(M.digits("00:59", RED, "#36090d"), 0.36, 1.275)
    it.shoulders(M.words("60second", LOGO, WHITE, slant=0.2), 0.14, 1.18)


@sold("stopwatch-tee", "Stopwatch Tee", "tee-crew", 95)
def _(it):
    it.tee(WHITE, collar=BLACK)
    it.dye(BLACK, 1 - ramp(it.cuff, 23 * MM, 24 * MM))
    it.both(M.stopwatch(BLACK, RED, None, "60SEC"), 0.235)


@sold("red-line-tee", "Red Line Tee", "tee-crew", 85)
def _(it):
    it.tee(RED, thread="#7d0f17")
    it.stripes(it.v * it.trunk, [(1.215, 1.305, WHITE), (1.200, 1.208, WHITE), (1.312, 1.320, WHITE)])
    it.both(M.words("60SECOND", LOGO, RED, slant=0.22), 0.30, 1.26, 1.1)


@sold("tick-tee", "Tick Stripe Tee", "tee-crew", 85)
def _(it):
    it.tee(WHITE, collar=RED)
    ticks = np.abs((it.v / 0.030) % 1 - 0.5) * 0.030
    it.dye(BLACK, band(ticks, -1, 3.2 * MM, 1 * MM) * ramp(it.neck, 21 * MM, 22 * MM))


@sold("half-time-tee", "Half Time Tee", "tee-boxy", 110)
def _(it):
    it.tee(WHITE)
    left = np.where(it.trunk, np.where(it.back, -it.u, it.u), it.x) > 0
    it.dye(BLACK, left)
    it.knit()
    it.dye(RED, line(it.u, 5 * MM, 1 * MM) * it.trunk)
    number = M.words("60", "Anton-Regular", "#ffffff")
    for side, what in ((1, WHITE), (-1, BLACK)):
        number[..., :3] = number[..., 3:] * M.colour(what)
        it.stamp(number, it.u, it.v - 1.25, 0.23, it.ahead * (side * it.u > 2.5 * MM))
        it.stamp(number, it.u, it.v - 1.25, 0.27, it.behind * (-side * it.u > 2.5 * MM))


@sold("rush-hour-tee", "Rush Hour Tee", "tee-boxy", 110)
def _(it):
    it.tee(BLACK, thread="#3a3a3d")
    it.shoulders(M.dial(WHITE, RED, 0.29), 0.38, 1.22)
    it.shoulders(M.words("RUSH HOUR", "Anton-Regular", WHITE), 0.13, 1.22)
    it.chest(M.words("60second", LOGO, WHITE, slant=0.2), 0.085, 1.33, 0.075)


@sold("fast-lane-tee", "Fast Lane Raglan", "tee-raglan", 105)
def _(it):
    sleeves = it.old.mean(1) < 0.25
    it.tee(np.where(sleeves[:, None], M.colour(RED), M.colour(WHITE)), collar=RED)
    it.dye(WHITE, line(np.abs(it.u) - 5 * MM, 3.5 * MM, 1 * MM) * it.on_arm)
    it.both(M.words("60", "BlackOpsOne-Regular", BLACK), 0.23, 1.24, 1.2)


@sold("minute-tee", "Minute V-Neck", "tee-vneck", 90)
def _(it):
    it.tee("#4a4c51", high=14 * MM)
    it.heather("#85888e", 0.35)
    it.chest(M.words("60second", LOGO, WHITE, slant=0.2), 0.075, 1.31, 0.080)
    it.shoulders(M.dial(WHITE, RED, 0.17, numbers=False), 0.22, 1.25)


@sold("checkpoint-tee", "Checkpoint Tee", "tee-crew", 100)
def _(it):
    it.tee("#24262a", collar=RED)
    checks = (np.floor(it.u / 0.026) + np.floor((it.v - 1.17) / 0.026)) % 2 > 0
    on = band(it.v, 1.17, 1.17 + 4 * 0.026, 0.8 * MM) * it.trunk
    it.dye(np.where(checks[:, None], M.colour(WHITE), M.colour(BLACK)), on)
    it.stripes(np.where(it.trunk, it.v, 0), [(1.158, 1.166, RED), (1.278, 1.286, RED)])
    it.both(M.words("CHECKPOINT", "Anton-Regular", WHITE, apart=0.08), 0.20, 1.325)


# --- Shorts -----------------------------------------------------------------------------------------------------------


@sold("sprint-shorts", "Sprint Shorts", "sweat-shorts", 90)
def _(it):
    it.trousers(BLACK, "#3a3a3d", seams=False)
    it.stripes(np.abs(it.u) + 9 * (it.y > 0.90), [(-1, 0.022, WHITE), (0.026, 0.030, RED)])
    it.aside(M.words("60", "BlackOpsOne-Regular", BLACK), 0.64, 0.036)


@sold("relay-shorts", "Relay Shorts", "board-shorts", 100)
def _(it):
    it.trousers(RED, "#7d0f17", 0.6)
    slant = it.v + 0.55 * it.u
    it.stripes(slant, [(0.625, 0.690, WHITE), (0.605, 0.613, WHITE), (0.702, 0.710, WHITE)])
    it.aside(M.words("60", "BlackOpsOne-Regular", RED), 0.657, 0.06)


@sold("chequer-shorts", "Chequer Shorts", "chino-shorts", 110)
def _(it):
    checks = (np.floor(it.u / 0.0267) + np.floor(it.v / 0.0267)) % 2 > 0
    it.trousers(np.where(checks[:, None], M.colour(WHITE), M.colour(BLACK)), RED, 0.8)
    it.dye(RED, 1 - ramp(it.hem, 25 * MM, 26 * MM))


@sold("white-denim-shorts", "White Denim Shorts", "denim-shorts", 105)
def _(it):
    it.denim("#8f8d89", "#f0eeea", "#b9b7b2", 0.55, 0.6)
    it.shade(0.86, 1 - ramp(it.hem, 0, 6 * MM))
    it.stitch(it.hem - 24 * MM, it.u, RED)


# --- Pants ------------------------------------------------------------------------------------------------------------


@sold("red-line-joggers", "Red Line Joggers", "joggers", 160)
def _(it):
    it.trousers(BLACK, "#3a3a3d", seams=False)
    it.stripes(np.abs(it.u) + 9 * ((it.y > 0.90) | (it.hem < 0.05)), [(-1, 0.012, RED), (0.017, 0.020, WHITE)])
    it.rib(1 - ramp(it.hem, 0.045, 0.050), it.u)
    it.seam(it.hem - 0.050)


@sold("split-pants", "Half Time Pants", "wide-pants", 190)
def _(it):
    it.trousers(np.where((it.x > 0)[:, None], M.colour(BLACK), M.colour(WHITE)))
    it.stripes(np.abs(it.u) + 9 * (it.y > 0.90), [(-1, 0.006, RED)])


@sold("midnight-jeans", "Midnight Jeans", "jeans", 185)
def _(it):
    it.denim("#0f1012", "#4c4e55", "#6a6c72", 1.6, 0.35)


@sold("pace-chinos", "Pace Chinos", "chinos", 170)
def _(it):
    it.trousers("#8a8d92", "#5f6266", 1.3)
    it.stripes(np.abs(it.u - 0.012) + 9 * (it.y > 0.90), [(-1, 0.003, WHITE)])
    it.hip_pockets("#5f6266")
    it.seat_pockets(None, "#5f6266")


@sold("pit-cargo-pants", "Pit Crew Cargo Pants", "cargo-pants", 210)
def _(it):
    it.trousers("#cfcdc8", "#8d8b86", 1.2)
    it.thigh_pockets(what=BLACK, thread="#4b4b4d", snap="#c9c9c6")
    it.dye(BLACK, 1 - ramp(it.hem, 0.045, 0.046))
    it.aside(M.words("60second", LOGO, RED, slant=0.2), 0.40, 0.085)
    it.seat_pockets(BLACK, "#4b4b4d")


# --- Shirts -----------------------------------------------------------------------------------------------------------


@sold("sprint-top", "Sprint Track Top, zipped", "jacket", 190)
def _(it):
    it.shirt(RED, "#7d0f17", ends=BLACK)
    it.dye(BLACK, (it.v > 1.335) * it.trunk)
    it.stripes(np.where(it.trunk, it.v, 0), [(1.322, 1.335, WHITE)])
    it.stripes(np.where(it.on_arm, np.abs(it.u), 9), [(-1, 0.014, WHITE), (0.020, 0.024, WHITE)])
    it.shoulders(M.words("60second", LOGO, WHITE, slant=0.2), 0.28, 1.22)
    it.chest(M.words("60", "BlackOpsOne-Regular", WHITE), 0.055, 1.28, 0.085)
    it.gleam(0.25)
    it.zip(BLACK)


@sold("overtime-shirt", "Overtime Shirt, zipped", "work", 150)
def _(it):
    it.shirt(WHITE, "#b9b7b2")
    it.stripes((it.u / 0.021) % 1, [(0.0, 0.09, BLACK)])
    it.shoulders(M.stopwatch(BLACK, RED, WHITE), 0.17, 1.24)
    it.zip(RED)


@sold("red-check-shirt", "Red Check Shirt, zipped", "denim", 165)
def _(it):
    it.shirt(M.plaid(it.u, it.v, RED, [(0.0, 0.5, BLACK)], 0.080), BLACK, 0.5)
    it.zip(BLACK)


@sold("warm-up-jacket", "Warm-Up Jacket, unzipped", "jacket-open", 195)
def _(it):
    it.shirt(BLACK, "#4a4a4d", ends=RED)
    it.dye(WHITE, it.on_arm)
    it.knit(0.04)
    it.stripes(np.where(it.on_arm, np.abs(it.u), 9), [(-1, 0.012, RED)])
    it.shoulders(M.dial(WHITE, RED, 0.29), 0.27, 1.21)
    it.shoulders(M.words("60", "BlackOpsOne-Regular", WHITE), 0.12, 1.21)
    it.zip(RED)
    it.worn_below = WHITE


@sold("last-lap-shirt", "Last Lap Shirt, unzipped", "camp-open", 145)
def _(it):
    checks = (np.floor(it.u / 0.034) + np.floor(it.v / 0.034)) % 2 > 0
    fade = ramp(it.v + 0.012 * np.sin(it.u * 60), 1.05, 1.30) * it.trunk + it.on_arm
    it.shirt(np.where((checks & (fade < 0.5 + 0.5 * M.noise(it.u / 0.034, it.v / 0.034, 4)))[:, None], M.colour(WHITE), M.colour(BLACK)), "#6a6a6d")
    it.shoulders(M.words("LAST LAP", "Anton-Regular", RED), 0.26, 1.33)
    it.zip(RED)


@sold("rush-overshirt", "Rush Overshirt, unzipped", "denim-open", 175)
def _(it):
    it.shirt("#8a8d92", "#5f6266", 0.7)
    it.yoke(BLACK, "#5f6266", 1.345)
    it.dye(BLACK, (it.cuff < 0.06) * it.on_arm)
    it.stripes(np.where(it.trunk, it.v, 0), [(1.325, 1.337, RED)])
    it.pocket(0.095, 1.29, 0.11, 0.12, 0.045, None, "#5f6266")
    it.zip(BLACK)
    it.worn_below = WHITE


# --- Shoes ------------------------------------------------------------------------------------------------------------


@sold("black-shoes", "Black Shoes", "sneaker", 350)
def _(it):
    it.shoe("#1b1b1d", "#202022", "#19191a", "#3a3a3d", 0.45)


@sold("pace-runner", "Pace Runner", "runner", 320)
def _(it):
    it.shoe(WHITE, WHITE, RED, "#b9b7b2", heel=RED, toe=BLACK, stay=BLACK, tongue=RED)
    it.stripes(np.where(it.part == 9, it.v, 9), [(-0.030, -0.014, RED)])
    it.dye(BLACK, band((it.u - 0.6 * it.v) % 0.030, 0.0, 0.012, 1 * MM) * it.outer * (it.part == 0) * (it.u < 0.075) * (it.u > -0.03))


@sold("overtime-high-top", "Overtime High-Top", "high-top", 380)
def _(it):
    it.shoe(BLACK, WHITE, WHITE, "#4a4a4d", heel=RED, toe=WHITE, vamp=WHITE, tongue=RED)
    it.stripes(np.where(it.part == 9, it.v, 9), [(-0.006, -0.001, RED)])


@sold("chequer-slip-on", "Chequer Slip-On", "slip-on", 290)
def _(it):
    it.shoe(WHITE, WHITE, BLACK, None, 0.1, stay=BLACK, heel=RED)
    checks = (np.floor(it.u / 0.012) + np.floor((it.v + it.x * (np.abs(it.normal[:, 1]) > 0.6)) / 0.012)) % 2 > 0
    it.dye(BLACK, checks * np.isin(it.part, (0, 3, 4)))


@sold("heavy-minute", "Heavy Minute", "chunky", 420)
def _(it):
    it.shoe("#c9cacc", WHITE, BLACK, "#8d9095", stay=WHITE, heel=BLACK, toe="#8d9095", tongue=RED, vamp="#8d9095")
    it.stripes(np.where(it.part == 9, it.v, 9), [(-0.008, 0.002, RED)])
    it.dye(BLACK, (it.part == 9) * (it.v < -0.018))
