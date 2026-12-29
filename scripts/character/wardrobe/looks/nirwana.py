"""Nirwana Culture: the island itself. Turquoise, coral and gold, with waves, flowers and batik."""

import numpy as np

import motifs as M
from cloth import MM, TAU, band, clouds, line, noise, ramp
from looks import shop

sold = shop("Nirwana Culture")
LAGOON, CORAL, GOLD, CREAM, NIGHT, SAND, INDIGO = "#1f9ca0", "#ec6a52", "#e3a93a", "#efe8d8", "#16232c", "#d9c7a3", "#2b3360"
LOGO = "Pacifico-Regular"


# --- T-shirts ---------------------------------------------------------------------------------------------------------


@sold("sunset-tee", "Sunset Tee", "tee-crew", 115)
def _(it):
    it.tee(NIGHT, thread="#4a6473")
    it.both(M.sunset("#ffd23f", "#ef3e5b", "#0c1217"), 0.31)


@sold("wave-tee", "Long Wave Tee", "tee-boxy", 115)
def _(it):
    it.tee(CREAM, thread="#c8bda3")
    for index, what in enumerate(("#8fd3cd", "#3fb0b0", "#1f8a94", "#145a6b", "#0f3b4c")):
        level = 1.215 - 0.040 * index + 0.020 * np.sin(3 * it.turn + 0.9 * index) + 0.006 * np.sin(8 * it.turn + index)
        it.dye(what, ramp(level - it.v, -0.6 * MM, 0.6 * MM) * it.trunk)
        it.dye(CREAM, 0.8 * line(it.v - level + 3 * MM, 1.6 * MM, 0.8 * MM) * it.trunk)
    it.knit()
    it.hems()
    it.both(M.words("Nirwana", LOGO, "#145a6b"), 0.19, 1.30)


@sold("turtle-tee", "Turtle Tee", "tee-crew", 110)
def _(it):
    it.tee("#cfe5dd", thread="#7fb5ab")
    it.both(M.turtle("#0f6d6a"), 0.29, 1.235)


@sold("tie-dye-tee", "Tie-Dye Tee", "tee-boxy", 130)
def _(it):
    it.tee(M.tie_dye(it.u, it.v, ["#1aa3a8", "#f27a54", "#f7c23c", "#d63d76"]))


@sold("batik-tee", "Kawung Batik Tee", "tee-crew", 140)
def _(it):
    it.tee(INDIGO, thread="#d9b97a")
    it.tiled(M.kawung("#2b3360", "#e7d9b0", "#a8763a", "#e7d9b0"), 0.10, ramp(it.neck, 21 * MM, 22 * MM))
    it.knit()
    it.seam(it.arm, 0.7)


@sold("palm-tee", "Palm Tee", "tee-boxy", 110)
def _(it):
    it.tee("#ece9e1")
    palm = M.Sheet(0.9, 820)
    M.palm(palm, -0.22, -0.92, 1.5, "#1f6b52", 0.22, 10, 4)
    it.both(palm.done(), 0.28, 1.235)
    it.both(M.words("palm season", LOGO, CORAL), 0.15, 1.055, aside=0.03)


@sold("coral-tee", "Coral V-Neck", "tee-vneck", 100)
def _(it):
    it.tee(CORAL, thread="#b03f2c", high=14 * MM)
    it.heather("#f7a08c", 0.35)
    it.shoulders(M.blossom(420, "frangipani", "#fffdf4", "#f5b91e"), 0.17, 1.27)
    it.chest(M.blossom(420, "frangipani", "#fffdf4", "#f5b91e"), 0.055, 1.31, 0.080)


@sold("surf-club-tee", "Surf Club Raglan", "tee-raglan", 120)
def _(it):
    sleeves = it.old.mean(1) < 0.25
    it.tee(np.where(sleeves[:, None], M.colour(LAGOON), M.colour(CREAM)), collar=LAGOON)
    it.stripes(np.where(it.ahead & (np.abs(it.u) < 0.13), it.v, 0), [(1.300, 1.308, CORAL), (1.312, 1.320, GOLD), (1.324, 1.332, LAGOON)])
    it.chest(M.words("SURF CLUB", "Righteous-Regular", "#145a6b"), 0.24, 1.265)
    it.chest(M.words("Nirwana Culture", LOGO, CORAL), 0.17, 1.225)
    it.shoulders(M.sunset(GOLD, CORAL, "#145a6b", trees=1), 0.26, 1.24)


@sold("frangipani-tee", "Frangipani Tee", "tee-crew", 125)
def _(it):
    it.tee("#20222b", thread="#5c6075")
    flower = M.blossom(420, "frangipani", "#fffdf4", "#f5b91e")
    pink = M.blossom(420, "frangipani", "#ffd3d6", "#ef6a5a")
    for u, v, wide, one in ((0.085, 1.315, 0.13, flower), (-0.075, 1.265, 0.105, pink), (0.045, 1.185, 0.10, flower), (-0.055, 1.115, 0.125, flower), (0.10, 1.075, 0.085, pink), (0.02, 1.01, 0.075, flower)):
        it.chest(one, wide, v, u)
    for u, v, wide, one in ((-0.05, 1.30, 0.19, flower), (0.095, 1.21, 0.13, pink), (-0.075, 1.14, 0.12, flower), (0.05, 1.07, 0.10, flower), (-0.09, 1.01, 0.08, pink)):
        it.shoulders(one, wide, v, u)


@sold("terrace-tee", "Rice Terrace Tee", "tee-crew", 120)
def _(it):
    it.tee("#dfe6c9")
    for index in range(15):
        level = 1.235 - 0.024 * index + 0.022 * np.sin((2 + index % 3) * it.turn + 1.9 * index) + 0.008 * np.sin(7 * it.turn + 3.1 * index)
        what = ("#8fbf5a", "#5f9f45", "#3f7f3c", "#a9cf74", "#6fae52")[index % 5]
        it.dye(what, ramp(level - it.v, -0.6 * MM, 0.6 * MM) * it.trunk)
        it.dye("#24472a", 0.7 * line(it.v - level + 1 * MM, 1.8 * MM, 0.9 * MM) * it.trunk)
    it.knit()
    it.hems()
    it.both(M.words("Nirwana", LOGO, "#2f6b34"), 0.17, 1.32)


# --- Shorts -----------------------------------------------------------------------------------------------------------


@sold("wave-shorts", "Wave Board Shorts", "board-shorts", 135)
def _(it):
    it.trousers(LAGOON, "#cdeae4", 0.6)
    it.tiled(M.scales("#0f6780", "#e8f4ef"), 0.13, (it.hem > 0.030) * 1.0)
    it.stripes(it.hem, [(0.026, 0.032, CORAL)])
    it.knit(0.04)


@sold("hibiscus-shorts", "Hibiscus Shorts", "chino-shorts", 140)
def _(it):
    it.trousers("#1b2a3a", "#4a6473", 0.8)
    it.tiled(M.flowers("#1b2a3a", [("hibiscus", "#ef5a4a", "#8f1030", "#ffb199"), ("hibiscus", "#f6c445", "#c2452b", None)], [("monstera", "#1d6f5c", "#0e3f38"), ("frond", "#2a8a66", "#13523f")], seed=6), 0.36)
    it.grain(0.8)
    it.seam(np.where(it.y < 0.86, it.u, 1.0), 0.68)
    it.hems("#4a6473")


@sold("linen-shorts", "Linen Shorts", "sweat-shorts", 125)
def _(it):
    it.trousers("#ddd2b8", "#b7a881", 0.8, seams=False)
    it.heather("#c4b48c", 0.4)


@sold("faded-shorts", "Faded Denim Shorts", "denim-shorts", 130)
def _(it):
    it.denim("#5f8296", "#e3edf0", "#e9e3d2", 0.7)
    it.dye(CORAL, 1 - ramp(it.hem, 23 * MM, 24 * MM))
    it.stitch(it.hem - 27 * MM, it.u, "#e9e3d2")


# --- Pants ------------------------------------------------------------------------------------------------------------


@sold("linen-pants", "Linen Pants", "wide-pants", 220)
def _(it):
    it.trousers("#e2d8c1", "#b7a881", 1.0)
    it.heather("#cbbc97", 0.4)
    it.hip_pockets("#b7a881")


@sold("batik-pants", "Parang Batik Pants", "joggers", 245)
def _(it):
    it.trousers(INDIGO, "#d9b97a", 0.7, seams=False)
    knife, lines = M.parang(it.u + 0.4 * it.left, it.v, 0.062)
    on = ramp(it.hem, 0.049, 0.050)
    it.dye("#7f8fc0", knife * on)
    it.dye("#e7d9b0", lines * on)
    it.knit(0.05)
    it.rib(1 - ramp(it.hem, 0.045, 0.050), it.u)
    it.seam(it.hem - 0.050)


@sold("lagoon-chinos", "Lagoon Chinos", "chinos", 200)
def _(it):
    it.trousers("#2d7f86", "#8fd3cd", 1.4)
    it.hip_pockets("#8fd3cd")
    it.seat_pockets(None, "#8fd3cd")


@sold("washed-jeans", "Washed Jeans", "jeans", 235)
def _(it):
    it.denim("#4b6f92", "#e6eef2", "#d9c08c", 0.8)


@sold("beach-cargo-pants", "Beach Cargo Pants", "cargo-pants", 230)
def _(it):
    it.trousers(SAND, "#a08a5c", 1.2)
    it.thigh_pockets(what="#cfb98d", thread=CORAL, snap="#e9dfc8")
    it.stripes(it.hem, [(0.032, 0.040, CORAL), (0.045, 0.053, LAGOON)])
    it.seat_pockets(None, "#a08a5c")


# --- Shirts -----------------------------------------------------------------------------------------------------------


@sold("hibiscus-shirt", "Hibiscus Shirt, zipped", "camp", 150)
def _(it):
    it.shirt(NIGHT, "#4a6473")
    it.tiled(M.flowers("#13264a", [("hibiscus", "#e5334f", "#7a0a25", "#ff8f86"), ("hibiscus", "#ffd9c9", "#d0324c", None)], [("frond", "#3f9a6a", "#1c6a45"), ("frond", "#2f7f9a", "#17566e")], seed=3), 0.40)
    it.knit(0.04)
    it.seam(it.arm, 0.62)
    it.hems("#4a6473", 16 * MM, False)
    it.zip("#0d1b36", "#c9c9c6")


@sold("lagoon-linen", "Lagoon Linen, zipped", "linen", 190)
def _(it):
    it.shirt("#8cc7c3", "#4f908e", 0.9)
    it.heather("#b4dfda", 0.35)
    it.shoulders(M.turtle("#176a6d"), 0.21, 1.24)
    it.zip("#4f908e", "#e3d9b8")


@sold("reef-top", "Reef Track Top, zipped", "jacket", 230)
def _(it):
    it.shirt(LAGOON, "#145a6b", ends="#145a6b")
    level = 1.20 + 0.020 * np.sin(3 * it.turn) + 0.008 * np.sin(8 * it.turn)
    it.dye(CORAL, ramp(level - it.v, -0.6 * MM, 0.6 * MM) * it.trunk * (it.hem > 0.047))
    it.dye(CREAM, line(it.v - level, 9 * MM, 0.8 * MM) * it.trunk)
    it.stripes(np.where(it.on_arm, np.abs(it.u), 9), [(-1, 0.013, CREAM), (0.018, 0.022, CORAL)])
    it.knit(0.04)
    it.shoulders(M.words("Nirwana Culture", LOGO, CREAM), 0.29, 1.31)
    it.gleam(0.2)
    it.zip("#145a6b", CREAM)


@sold("palm-shirt", "Palm Leaf Shirt, unzipped", "camp-open", 165)
def _(it):
    it.shirt(CREAM, "#b7a881")
    it.tiled(M.flowers("#efe8d8", [], [("monstera", "#2b7a5b", "#8fc3a0"), ("frond", "#3f9a6a", "#1c6a45"), ("frond", "#6fb48a", "#2b7a5b")], count=11, size=230, seed=9, near=0.24), 0.42)
    it.knit(0.04)
    it.seam(it.arm, 0.62)
    it.hems("#b7a881", 16 * MM, False)
    it.zip(CREAM, "#c9a45c")


@sold("parang-shirt", "Parang Batik Shirt, unzipped", "work-open", 210)
def _(it):
    it.shirt("#3a2114", "#d9a45a")
    knife, lines = M.parang(it.u + 0.3 * it.back + 0.7 * it.on_arm, it.v, 0.060)
    it.dye("#d9a45a", knife)
    it.dye("#f0dcae", lines)
    it.knit(0.05)
    it.seam(it.arm, 0.62)
    it.hems("#d9a45a", 16 * MM, False)
    it.zip("#2a160c", "#d9a45a")
    it.worn_below = "#efe8d8"


@sold("white-linen", "White Linen, unzipped", "linen-open", 185)
def _(it):
    it.shirt("#e9e5da", "#c4bda9", 0.9)
    it.heather("#d8d1bd", 0.3)
    it.dye(GOLD, 0.9 * band(it.front, 0.016, 0.022, 0.8 * MM))
    it.zip("#d8d1bd", "#c9a45c")
    it.worn_below = "#2d7f86"


# --- Shoes ------------------------------------------------------------------------------------------------------------


@sold("lagoon-canvas", "Lagoon Canvas", "sneaker", 310)
def _(it):
    it.shoe(LAGOON, "#eee9dd", "#f2eee3", "#cdeae4", 0.0, toe="#eee9dd", lining=CREAM)
    it.stripes(np.where(it.part == 9, it.v, 9), [(-0.004, 0.000, CORAL)])


@sold("coral-runner", "Coral Runner", "runner", 350)
def _(it):
    it.shoe(CORAL, "#f0ebe0", "#f0ebe0", "#b03f2c", 0.2, heel=LAGOON, toe="#f7a08c", stay="#f7a08c", tongue=GOLD)
    it.stripes(np.where(it.part == 9, it.v, 9), [(-0.030, -0.014, LAGOON)])


@sold("palm-high-top", "Palm High-Top", "high-top", 390)
def _(it):
    it.shoe("#ece7da", "#ece7da", "#2b7a5b", "#b7a881", 0.05, heel="#2b7a5b", tongue="#2b7a5b", lining="#8fc3a0")
    it.tiled(M.flowers("#ece7da", [], [("monstera", "#2b7a5b", "#8fc3a0"), ("frond", "#3f9a6a", "#1c6a45")], count=11, size=260, seed=9, near=0.24), 0.15, np.isin(it.part, (0, 3, 4)) * 1.0, u=it.u, v=it.v + it.x * (np.abs(it.normal[:, 1]) > 0.6))


@sold("kawung-slip-on", "Kawung Slip-On", "slip-on", 320)
def _(it):
    it.shoe(INDIGO, "#c9a76a", NIGHT, "#d9b97a", 0.0, stay="#a8763a", lining=CREAM)
    it.tiled(M.kawung("#2b3360", "#e7d9b0", "#a8763a", "#e7d9b0"), 0.046, np.isin(it.part, (0, 2, 3, 4)) * 1.0, v=it.v + it.x * (np.abs(it.normal[:, 1]) > 0.6))
    it.shade(0.70 + 0.45 * (((it.u + 0.7 * it.v) / (7 * MM)) % 1), it.part == 9)


@sold("sunset-chunky", "Sunset Chunky", "chunky", 410)
def _(it):
    share = ramp(it.u, -0.07, 0.22)
    fade = M.mix_of(M.mix_of(np.broadcast_to(M.colour(CORAL), (len(it.u), 3)), M.colour(GOLD), ramp(share, 0.0, 0.5)), M.colour("#3fb0b0"), ramp(share, 0.5, 1.0))
    it.shoe(fade, "#f0ebe0", "#f0ebe0", None, 0.2, tongue="#d63d76", stay="#f0ebe0")
    it.dye(fade, (it.part == 9) * (it.v < -0.012))
