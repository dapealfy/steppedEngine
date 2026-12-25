"""The ten people of the crowd: five men and five women from all over the world. What
they look like is written down here, and nowhere else.

They are nobody in particular. Their names are only for us.
"""

import hair as H

# Shapes of MakeHuman that make up a face. A name with "/=" stands for both sides.
EAST = [("eyes/=eye-epicanthus-in", 0.45), ("eyes/=eye-height2-decr", 0.25), ("nose/nose-greek-decr", 0.35)]

CAST = {
    "kenji": dict(
        sex="male", years=27, origin=dict(asian=1.0), tall=1.73, muscle=0.52, weight=0.44,
        details=[("eyes/=eye-height2-decr", 0.2), ("chin/chin-width-incr", 0.15), ("head/head-oval", 0.25)],
        skin=(0.735, 0.545, 0.420), hair=(0.030, 0.026, 0.025), eyes=(0.070, 0.040, 0.026), brows=0.85, stubble=0.05,
        style=lambda head: H.crop(head, top=0.056, side=0.017, sweep=0.7, messy=0.26, lift=22.0),
    ),
    "mateo": dict(
        sex="male", years=35, origin=dict(caucasian=0.55, asian=0.30, african=0.15), tall=1.74, muscle=0.55, weight=0.60,
        details=[("nose/nose-hump-incr", 0.3), ("nose/nose-width3-incr", 0.2), ("cheek/=cheek-volume-incr", 0.2), ("eyes/=eye-scale-incr", 0.15)],
        skin=(0.640, 0.440, 0.315), hair=(0.034, 0.024, 0.020), eyes=(0.080, 0.045, 0.026), brows=1.0, stubble=0.42, beard="moustache",
        style=lambda head: H.swept(head, top=0.046, side=0.011, lift=24.0),
    ),
    "lars": dict(
        sex="male", years=31, origin=dict(caucasian=1.0), tall=1.84, muscle=0.60, weight=0.50,
        details=[("chin/chin-width-incr", 0.25), ("nose/nose-scale-vert-incr", 0.15), ("eyebrows/eyebrows-trans-down", 0.3), ("chin/chin-prominent-incr", 0.2)],
        skin=(0.830, 0.620, 0.510), hair=(0.300, 0.195, 0.105), eyes=(0.200, 0.310, 0.400), brows=0.65, stubble=0.28,
        style=lambda head: H.crop(head, top=0.064, side=0.026, sweep=0.45, messy=0.42, lift=26.0),
    ),
    "karim": dict(
        sex="male", years=36, origin=dict(caucasian=0.86, african=0.14), tall=1.78, muscle=0.56, weight=0.53,
        details=[("nose/nose-hump-incr", 0.55), ("nose/nose-scale-vert-incr", 0.25), ("nose/nose-point-down", 0.3), ("eyebrows/eyebrows-trans-down", 0.35), ("eyes/=eye-scale-incr", 0.2)],
        skin=(0.690, 0.495, 0.370), hair=(0.026, 0.020, 0.018), eyes=(0.075, 0.042, 0.022), brows=1.25, stubble=0.8, beard="full",
        style=lambda head: H.swept(head, top=0.066, side=0.022, lift=26.0, wave=0.38),
    ),
    "kwame": dict(
        sex="male", years=27, origin=dict(african=1.0), tall=1.82, muscle=0.66, weight=0.48,
        details=[("head/head-oval", 0.3), ("chin/chin-width-incr", 0.15)],
        skin=(0.300, 0.185, 0.125), hair=(0.014, 0.012, 0.011), eyes=(0.050, 0.028, 0.018), brows=0.9, stubble=0.25, beard="goatee",
        style=lambda head: H.close_crop(head, 0.011),
    ),
    "ayu": dict(
        sex="female", years=25, origin=dict(asian=0.92, african=0.08), tall=1.60, muscle=0.45, weight=0.43, cup=0.40,
        details=[("eyes/=eye-scale-incr", 0.25), ("head/head-oval", 0.35), ("mouth/mouth-scale-vert-incr", 0.15), ("nose/nose-flaring-incr", 0.1)],
        skin=(0.665, 0.470, 0.345), hair=(0.022, 0.017, 0.016), eyes=(0.055, 0.030, 0.020), brows=0.75, lips=(0.56, 0.24, 0.21),
        style=lambda head: H.long(head, length=0.50, part=0.012, wave=0.0, volume=0.012, front=0.25), high=-5.0,
    ),
    "camila": dict(
        sex="female", years=31, origin=dict(caucasian=0.62, asian=0.24, african=0.14), tall=1.65, muscle=0.48, weight=0.54, cup=0.55,
        details=[("eyes/=eye-scale-incr", 0.25), ("mouth/mouth-scale-vert-incr", 0.3), ("mouth/mouth-lowerlip-volume-incr", 0.3), ("cheek/=cheek-bones-incr", 0.3), ("head/head-oval", 0.3)],
        skin=(0.700, 0.500, 0.375), hair=(0.075, 0.040, 0.025), eyes=(0.105, 0.060, 0.030), brows=0.95, lips=(0.60, 0.22, 0.20),
        style=lambda head: H.long(head, length=0.44, part=-0.018, wave=0.34, volume=0.022, wide=0.021, front=0.45), high=-5.0,
    ),
    "elin": dict(
        sex="female", years=28, origin=dict(caucasian=1.0), tall=1.71, muscle=0.50, weight=0.44, cup=0.45,
        details=[("eyes/=eye-scale-incr", 0.2), ("nose/nose-scale-horiz-decr", 0.2), ("nose/nose-point-up", 0.25), ("head/head-oval", 0.35)],
        skin=(0.850, 0.655, 0.550), hair=(0.520, 0.375, 0.205), eyes=(0.220, 0.330, 0.360), brows=0.55, lips=(0.68, 0.36, 0.33), freckles=0.5,
        style=lambda head: H.tied(head, at=(180.0, 26.0), tail=0.31, wave=0.12), high=-6.0,
    ),
    "leila": dict(
        sex="female", years=33, origin=dict(caucasian=0.90, african=0.10), tall=1.66, muscle=0.46, weight=0.50, cup=0.50,
        details=[("nose/nose-hump-incr", 0.35), ("nose/nose-scale-vert-incr", 0.12), ("eyes/=eye-scale-incr", 0.35), ("mouth/mouth-scale-vert-incr", 0.2), ("eyebrows/eyebrows-angle-up", 0.25), ("head/head-oval", 0.3)],
        skin=(0.735, 0.545, 0.425), hair=(0.028, 0.019, 0.017), eyes=(0.085, 0.048, 0.024), brows=1.15, lips=(0.55, 0.20, 0.20),
        style=lambda head: H.long(head, length=0.31, part=0.022, wave=0.26, volume=0.022, wide=0.021, steps=11, front=0.30), high=-5.0,
    ),
    "amara": dict(
        sex="female", years=29, origin=dict(african=1.0), tall=1.69, muscle=0.50, weight=0.50, cup=0.48,
        details=[("eyes/=eye-scale-incr", 0.2), ("head/head-oval", 0.4), ("cheek/=cheek-bones-incr", 0.3)],
        skin=(0.345, 0.212, 0.145), hair=(0.016, 0.013, 0.012), eyes=(0.055, 0.030, 0.018), brows=0.8, lips=(0.36, 0.14, 0.13),
        style=lambda head: H.curls(head, thick=0.060, side=0.048, count=420, wide=0.026), high=-4.0,
    ),
}

# What each of them may wear. Every line becomes a model of its own; the colours are
# chosen in the game, anew for every passer-by.
# "top": tee, shirt, dress, bikini. "below": long, short or nothing under a dress.
OUTFITS = {
    "kenji": [
        dict(top="tee", below="long", feet="trainers"),
        dict(top="shirt", below="short", feet="thongs"),
    ],
    "mateo": [
        dict(top="shirt", below="long", feet="trainers"),
        dict(top="tee", below="short", feet="trainers", cap=True),
    ],
    "lars": [
        dict(top="tee", below="short", feet="thongs", cap=True),
        dict(top="shirt", below="long", feet="trainers"),
    ],
    "karim": [
        dict(top="shirt", below="long", feet="trainers"),
        dict(top="tee", below="long", feet="trainers"),
    ],
    "kwame": [
        dict(top="tee", below="long", feet="trainers", cap=True),
        dict(top="shirt", below="short", feet="trainers"),
    ],
    "ayu": [
        dict(top="mini", feet="thongs"),
        dict(top="tee", below="short", feet="trainers"),
    ],
    "camila": [
        dict(top="dress", feet="sandals"),
        dict(top="tee", below="long", feet="trainers"),
        dict(top="bikini", feet="bare"),
    ],
    "elin": [
        dict(top="bikini", feet="thongs"),
        dict(top="tee", below="short", feet="trainers", cap=True),
        dict(top="mini", feet="sandals"),
    ],
    "leila": [
        dict(top="shirt", below="long", feet="sandals"),
        dict(top="dress", feet="sandals", long=True),
    ],
    "amara": [
        dict(top="mini", feet="sandals"),
        dict(top="shirt", below="short", feet="thongs"),
        dict(top="bikini", feet="bare"),
    ],
}
