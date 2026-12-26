"""The sounds of the story, for score.py. What people know from life is made of the real recordings
in assets/sounds.json: blows, water, metal, waves and birds. Only what is electric is calculated."""

from __future__ import annotations

import numpy as np

import studio
from studio import RATE, Track, as_loud, band, bell, edges, filtered, passage, rings, room, slowly, time, turned, warm

# Moments in the recordings, in seconds, with what is heard there.
BOOM, LATCH = ("strasbourg_garage", 142.46), ("strasbourg_garage", 148.755)
SOLES = [130.64, 131.25, 131.88, 150.74, 153.8, 156.96]
GRASS = [19.6, 26.1, 29.2, 45.8, 52.5, 59.3]
LEAVES = [5.06, 6.08, 6.85, 8.17, 8.92, 11.43]
PLOPS = [10.38, 14.52, 14.9, 18.96, 19.35, 20.0, 20.55, 20.97]
# How long the motion `dig` goes round, and when the edge of the hoe goes in.
DIG, STROKES = 5.85, [0.37, 3.01]


def piece(name, at, seconds, low, high, up=0.002, down=0.1):
    """Some moments of a recording, only between two pitches, as loud as any other piece."""
    sound = edges(warm(passage(name, at, seconds), low, high), up, down)
    return sound / np.abs(sound).max()


def snap(seconds, low, high, down=0.02, times=1.0):
    """The click of a latch as one of the two microphones heard it, for something small that is in
    one place: the two together would blur it."""
    return turned(piece(*LATCH, seconds, low, high, 0.0003, down)[1], times)


def small_speaker(sound, low=650, high=7000):
    """Out of a telephone: no lows, and a case that rings along."""
    curve = lambda f: band(low, high, 2)(f) * bell(1400, 4, 0.4)(f) * bell(3100, 5, 0.3)(f)
    return filtered(np.tanh(sound * 1.6), curve)


def on_the_line(sound):
    """What a telephone line lets through."""
    sound = warm(np.tanh(sound * 1.5), 300, 3300, 4)
    return sound + warm(np.random.default_rng(1).standard_normal(sound.shape[-1]), 300, 3000, 2) * 0.0025


# The telephone.


def dial(_):
    """How it rings at the other end, in Indonesia: a second of tone, three of waiting."""
    t = time(4)
    tone = np.sin(2 * np.pi * 425 * t) * np.interp(t, [0.35, 0.365, 1.35, 1.375], [0, 1, 1, 0])
    return as_loud(on_the_line(tone * 0.4), -27)


def ringtone(_):
    """Bobby's phone: cheap, cheerful, and much too happy for a rice field."""
    step, out = 0.125, Track(6, ring=True)
    tune = "E5 - G5 - C6 - G5 E6 - D6 C6 - A5 - - - F5 - A5 - D6 - A5 F6 - E6 D6 - B5 - - -".split()
    bass = "C4 - - E4 - - G4 - A3 - - C4 - - E4 - D4 - - F4 - - A4 - G3 - - B3 - - D4 -".split()
    half = {"C": -9, "D": -7, "E": -5, "F": -4, "G": -2, "A": 0, "B": 2}
    for row, strong, long in ((tune, 1.0, 0.5), (bass, 0.45, 0.35)):
        for at, name in enumerate(row):
            if name != "-":
                t, pitch = time(long), 440 * 2 ** ((half[name[0]] + 12 * (int(name[1]) - 4)) / 12)
                swing = 2.6 * np.exp(-t / 0.10) * np.sin(2 * np.pi * pitch * 3 * t)
                out.put(edges(np.sin(2 * np.pi * pitch * t + swing) * np.exp(-t / 0.16), 0.002, 0.03), at * step * 1.5, 0.35 * strong)
    curve = lambda f: band(700, 6500, 2)(f) * bell(1400, 4, 0.4)(f) * bell(3100, 5, 0.3)(f)
    return as_loud(filtered(np.tanh(out.sound * 1.8), curve, ring=True), -19)


def buzz(_):
    """A phone that shakes on something soft, twice."""
    t, dice = time(1.2), np.random.default_rng(31)
    on = np.interp(t, [0.03, 0.09, 0.48, 0.55, 0.66, 0.72, 1.10, 1.18], [0, 1, 1, 0, 0, 1, 1, 0])
    turns = np.cumsum(168 * (0.86 + 0.14 * on) + 1.5 * slowly(1.2, 0.1, dice)) / RATE
    shake = sum(np.sin(2 * np.pi * k * turns + k) / k**0.9 for k in range(1, 16))
    # The case knocks against what it lies on in every turn, never quite the same.
    knock = np.maximum(np.sin(2 * np.pi * turns), 0) ** 24 * (1 + 0.5 * slowly(1.2, 0.02, dice))
    grit = warm(dice.standard_normal(len(t)) * knock, 900, 6000) * 2.0
    return as_loud(edges(warm((shake * 0.5 + grit) * on**1.5, 110, 5000, 1), 0.002, 0.02), -22)


def ping(bamboo):
    """A message has come: two small notes of the same bamboo, out of the speaker of a phone."""
    out = Track(1.1)
    out.put(turned(bamboo.note("E4", 0.9), 3.0), 0.02, 0.8)
    out.put(turned(bamboo.note("A4", 0.9), 3.0), 0.13, 1.0)
    return as_loud(edges(small_speaker(out.sound, 500, 9000), 0.001, 0.2), -20)


def click(_):
    """A phone takes a picture: the blind of a camera opens and closes, out of the speaker of a phone."""
    out = Track(0.3)
    lock = piece("strasbourg_garage", 148.755, 0.05, 700, 9000, 0.0004, 0.03)
    out.put(turned(lock, 1.9), 0.010, 0.8)
    out.put(turned(lock, 1.45), 0.075, 1.0)
    # Between the two, the blind runs.
    t = time(0.07)
    out.put(warm(np.random.default_rng(33).standard_normal(len(t)), 1800, 8000) * np.sin(np.pi * t / 0.07) ** 2 * 0.10, 0.014, 1.0)
    return as_loud(edges(small_speaker(out.sound, 700, 10_000), 0.0005, 0.1), -22)


def pick(_):
    """Somebody picks up: a click, and the line is open."""
    t = time(0.9)
    click = piece("strasbourg_garage", 148.755, 0.05, 900, 3400, 0.0005, 0.03).mean(0)
    sound = warm(np.random.default_rng(32).standard_normal(len(t)), 300, 3000, 2) * 0.035 * np.interp(t, [0, 0.03, 0.10, 0.6, 0.9], [0, 0, 1, 0.6, 0])
    sound[1000 : 1000 + len(click)] += click * 0.5
    sound[4400 : 4400 + len(click)] += click * 0.2
    return as_loud(sound, -27)


def hang(_):
    """The other one has hung up: a click, and three short tones."""
    t = time(1.6)
    click = piece("strasbourg_garage", 148.755, 0.05, 900, 3400, 0.0005, 0.03).mean(0)
    tone = np.zeros(len(t))
    for number in range(3):
        since = t - 0.35 - number * 0.4
        tone += np.sin(2 * np.pi * 425 * t) * np.interp(since, [0, 0.008, 0.2, 0.212], [0, 1, 1, 0])
    sound = on_the_line(tone * 0.35) * np.interp(t, [0, 1.5, 1.6], [1, 1, 0])
    sound[1000 : 1000 + len(click)] += click * 0.5
    return as_loud(sound, -26)


# In the air and on the ground.


def plane(_):
    """An airliner passes low overhead. The roar is that of a waterfall; what makes a plane of it is
    that the ground throws it back a little later, and that everything sinks as it goes away."""
    seconds, over = 14, 6.0
    t, dice = time(seconds), np.random.default_rng(33)
    high, speed = 95.0, 74.0
    away = np.hypot(high, speed * (t - over + 0.25))
    falls = np.concatenate([passage("siklawica_falls", 20, seconds + 1), passage("siklawica_falls", 60, seconds + 1)[::-1]])[:, : len(t)]
    falls = warm(falls, 60, 15_000, 2)
    falls = falls / np.sqrt((falls**2).mean())
    roar = np.zeros((2, len(t)))
    # Air swallows the high part of the sound the more, the longer its way is.
    for low, top, soaks in ((45, 160, 0.0), (160, 420, 0.0006), (420, 1100, 0.0022), (1100, 2600, 0.006), (2600, 6000, 0.015), (6000, 13_000, 0.034)):
        parts = warm(falls, low, top)
        loud = {45: 2.6, 160: 2.2, 420: 1.5, 1100: 1.1, 2600: 0.9, 6000: 0.6}[low]
        behind = 1 + 0.9 * (low < 500) * np.clip((t - over) / 1.5, 0, 1)
        gain = loud * behind * 10 ** (-soaks * (away - high)) * (high / away) ** 1.15
        for ear in range(2):
            roar[ear] += parts[2 * ear] * gain * 0.8 + parts[1] * gain * 0.45
    # What the ground throws back comes later by twice the height of an ear, seen from the plane.
    late = 2 * 1.6 * high / away / 340 * RATE
    for ear in range(2):
        roar[ear] += 0.62 * np.interp(np.arange(len(t)) - late, np.arange(len(t)), roar[ear])
    # The fans in front howl as it comes, and are gone when it is over.
    nearer = -speed * (speed * (t - over + 0.25)) / away
    turns = np.cumsum(1 / (1 - nearer / 340)) / RATE
    howl = np.zeros(len(t))
    for pitch, strong in ((1180, 1.0), (1195, 0.7), (2360, 0.6), (2391, 0.4), (610, 0.5)):
        howl += strong * np.sin(2 * np.pi * pitch * turns + 0.8 * slowly(seconds, 0.09, dice) + dice.uniform(0, 6))
    howl *= 0.10 * (high / away) ** 1.6 * np.interp(t, [0, over - 1.2, over + 0.4, over + 1.6], [1, 1, 0.35, 0.04]) * (1 + 0.3 * slowly(seconds, 0.2, dice))
    side = np.clip((t - over) / 4, -1, 1)
    whole = roar + howl * np.stack([1 - 0.3 * side, 1 + 0.3 * side])
    whole *= 1 + 0.10 * slowly(seconds, 0.35, dice)
    whole *= np.interp(t, [0, 2.0, seconds - 2.5, seconds], [0, 1, 1, 0]) ** 1.5
    return as_loud(warm(whole, 45, 14_000, 2), -15, 0.95)


def touch(_):
    """The wheels of an airliner touch down: two times rubber, and then it rolls."""
    seconds, dice = 3.2, np.random.default_rng(34)
    t, out = time(seconds), Track(seconds)
    wind = passage("prairie_wind", 30, seconds) + 0.4 * passage("siklawica_falls", 30, seconds)
    roll = warm(wind / np.abs(wind).max(), 40, 700, 1) * np.interp(t, [0, 0.25, 0.5, 3.2], [0.15, 0.3, 1.0, 0.0])
    out.add(roll * (1 + 0.35 * np.sin(2 * np.pi * np.cumsum(9 - 1.6 * t) / RATE)), 1.4)
    hiss = passage("siklawica_falls", 40, 1.0).mean(0)
    for at, strong, side in ((0.30, 1.0, -0.4), (0.43, 0.8, 0.4)):
        s = time(0.34)
        # Rubber sticks and slips some thousand times a second, slower while the wheel catches up.
        turns = np.cumsum(1500 - 1700 * s + 60 * slowly(0.34, 0.01, dice)[: len(s)]) / RATE
        squeal = np.tanh(3 * np.sin(2 * np.pi * turns)) * 0.3 + hiss[: len(s)] / np.abs(hiss).max() * 1.2
        shape = np.interp(s, [0, 0.015, 0.12, 0.34], [0, 1, 0.55, 0])
        out.put(warm(squeal * shape, 500, 4200, 1), at, 0.6 * strong, side)
        out.put(turned(piece(*BOOM, 0.5, 30, 300, 0.004, 0.3), 0.8), at + 0.01, 0.9 * strong, side)
    return as_loud(edges(out.in_room(room(1.8, 35, 1800), 0.2).sound, 0.05, 0.6), -17)


def lamps(_):
    """A big sign comes on, feather by feather: a relay clicks, a transformer hums, a tube flickers."""
    seconds, dice = 6, np.random.default_rng(36)
    t, out = time(seconds), Track(seconds)
    steps = [0.35, 1.15, 1.75, 2.25, 2.65, 3.0, 3.3, 3.6]
    for number, at in enumerate(steps):
        side = -0.8 + 1.6 * number / (len(steps) - 1)
        out.put(turned(piece(*LATCH, 0.12, 500, 9000, 0.0005, 0.08), dice.uniform(0.85, 1.15)), at, 0.55, side)
        out.put(turned(piece(*BOOM, 0.3, 60, 500, 0.002, 0.2), 1.6), at, 0.30, side)
        since = np.clip(t - at, 0, None)
        hum = sum(np.sin(2 * np.pi * 50 * k * t + dice.uniform(0, 6)) * much for k, much in ((2, 1.0), (4, 0.5), (6, 0.35), (8, 0.12), (10, 0.2), (12, 0.08), (14, 0.1), (22, 0.05)))
        # The gas catches after some tries, and until then it spits.
        tries = (since > 0) * (since < 0.5) * (np.sin(2 * np.pi * (11 + number) * since + slowly(seconds, 0.05, dice) * 3) > 0.2)
        spit = warm(dice.standard_normal(len(t)) * np.maximum(np.sin(2 * np.pi * 100 * t), 0) ** 8, 1800, 9000) * tries * np.exp(-since / 0.25)
        glow = 1 - np.exp(-since / 0.25)
        out.put(hum * glow * 0.035 * (1 + 0.06 * slowly(seconds, 0.6, dice)) + spit * 0.12, 0, 1.0, side * 0.7)
    return as_loud(edges(out.in_room(room(1.2, 37, 2500), 0.14).sound, 0.005, 0.5), -21)


# Bodies. Never a smack: dull, and near the ground.


def blow(number):
    """A dull blow on a body in a wet field: the boom of a heavy door, a sole on gravel without its
    crunch, and leaves."""

    def made(_):
        dice = np.random.default_rng(40 + number)
        out, at = Track(0.9), 0.03
        body = turned(piece(*BOOM, 0.45, 38, 260, 0.003, 0.3), dice.uniform(1.15, 1.6))
        out.put(np.tanh(body * 1.6), at, 0.95)
        out.put(turned(piece("braunschweig_steps", SOLES[number], 0.24, 110, 900, 0.002, 0.16), dice.uniform(0.55, 0.75)), at + 0.004, 0.75)
        out.put(turned(piece("dorset_steps", LEAVES[number], 0.4, 180, 1500, 0.004, 0.3), dice.uniform(0.6, 0.8)), at - 0.02, 0.28, dice.uniform(-0.4, 0.4))
        if number % 2 == 0:
            out.put(turned(piece("currumbin_splashes", PLOPS[number], 0.4, 200, 1800, 0.004, 0.3), 0.7), at + 0.05, 0.22, 0.3)
        sound = filtered(out.in_room(room(0.7, 41, 900), 0.12).sound, lambda f: band(42, 1600, 1)(f) * bell(240, 5, 0.8)(f))
        return edges(as_loud(sound, -11, 0.93), 0.002, 0.2)

    return made


def rustle(_):
    """Two people fall into a wet rice field."""
    dice, out = np.random.default_rng(44), Track(3.0)
    for at, strong, side, big in ((0.28, 1.0, -0.25, 0.62), (0.62, 0.85, 0.3, 0.72)):
        out.put(turned(piece("royal_park_splash", 25.02, 0.95, 90, 2600, 0.01, 0.5), big), at, 0.62 * strong, side)
        out.put(turned(piece(*BOOM, 0.5, 38, 240, 0.004, 0.35), 1.2), at, 0.7 * strong, side)
        out.put(turned(piece("braunschweig_steps", SOLES[1], 0.24, 100, 700, 0.003, 0.15), 0.55), at + 0.01, 0.5 * strong, side)
    # The rice gives way: stalks brush and break, before and after.
    for number in range(16):
        at = dice.uniform(0.0, 0.5) if number < 6 else dice.uniform(0.5, 2.3)
        name, where = ("dorset_steps", LEAVES) if number % 3 else ("baltimore_steps", GRASS)
        stalks = turned(piece(name, where[number % 6], 0.4, 700, 7000, 0.04, 0.25), dice.uniform(0.75, 1.2))
        out.put(stalks, at, 0.20 * dice.uniform(0.5, 1.0) * np.interp(at, [0, 0.5, 2.3], [0.7, 1.0, 0.35]), dice.uniform(-0.8, 0.8))
    for number in range(9):
        drop = turned(piece("currumbin_splashes", PLOPS[number % 8], 0.4, 350, 5000, 0.003, 0.25), dice.uniform(0.9, 1.7))
        out.put(drop, dice.uniform(0.75, 2.2), 0.10 * dice.uniform(0.4, 1.0), dice.uniform(-0.8, 0.8))
    return as_loud(edges(warm(out.in_room(room(0.9, 45, 1500), 0.10).sound, 40, 9000, 1), 0.01, 0.5), -16, 0.93)


# Things.


def lighter(_):
    """A wheel scrapes over its flint, twice, and a small flame stands in the wind."""
    seconds, dice = 1.7, np.random.default_rng(46)
    out = Track(seconds)
    for at, strong in ((0.08, 0.75), (0.46, 1.0)):
        scrape = turned(piece("braunschweig_steps", SOLES[3], 0.24, 1500, 12_000, 0.004, 0.05), 2.2)
        out.put(scrape, at, 0.5 * strong)
        out.put(turned(piece(*LATCH, 0.06, 1500, 9000, 0.0005, 0.04), 1.9), at + len(scrape[0]) / RATE * 0.9, 0.22 * strong)
    t = time(seconds)
    wind = passage("prairie_wind", 40, seconds)
    flame = warm(wind / np.sqrt((wind**2).mean()), 90, 900, 1) * 0.06 * np.interp(t, [0, 0.50, 0.56, 0.75, 1.5, 1.7], [0, 0, 1.6, 0.7, 0.5, 0])
    out.add(flame * (1 + 0.4 * slowly(seconds, 0.05, dice)))
    return as_loud(edges(warm(out.sound, 90, 11_000, 1), 0.002, 0.15), -27, 0.7)


def boot(_):
    """The boot of a car falls shut: its lid pushes the air away, and the lock bites."""
    out = Track(1.4)
    air = passage("prairie_wind", 50, 0.30)
    t = time(0.30)
    out.put(warm(air / np.abs(air).max(), 90, 800, 1) * np.interp(t, [0, 0.27, 0.30], [0, 1, 0]) ** 2, 0.0, 0.16)
    out.put(piece(*BOOM, 0.9, 55, 6000, 0.001, 0.5), 0.28, 0.85)
    out.put(turned(piece(*BOOM, 0.5, 90, 480, 0.002, 0.3), 1.7), 0.282, 0.45)
    out.put(turned(piece(*LATCH, 0.3, 350, 11_000, 0.0005, 0.2), 0.9), 0.292, 0.38)
    out.put(turned(piece(*LATCH, 0.2, 700, 9000, 0.0005, 0.15), 1.25), 0.36, 0.10, 0.2)
    return as_loud(edges(out.in_room(room(0.8, 47, 1600), 0.08).sound, 0.01, 0.4), -17, 0.93)


def shutter(_):
    """A metal shutter goes up: one slat after the other runs over the roller, faster and faster, and
    then the last one hits the top."""
    seconds, dice = 3.0, np.random.default_rng(48)
    out, at, number = Track(seconds + 0.6), 0.10, 0
    while at < seconds - 0.28:
        part = at / (seconds - 0.28)
        slat = turned(piece(*LATCH, 0.16, 260, 11_000, 0.0005, 0.12), dice.uniform(0.62, 0.82) * (1 + 0.15 * part))
        out.put(slat, at, 0.30 * dice.uniform(0.6, 1.0) * np.interp(part, [0, 0.15, 0.8, 1], [1.2, 0.8, 1.0, 0.8]), dice.uniform(-0.5, 0.5))
        if number % 3 == 0:
            out.put(turned(piece(*BOOM, 0.25, 70, 900, 0.002, 0.18), dice.uniform(1.5, 2.1)), at, 0.16, dice.uniform(-0.4, 0.4))
        at += dice.uniform(0.85, 1.15) / np.interp(part, [0, 0.25, 0.8, 1.0], [7, 17, 24, 15])
        number += 1
    # The whole sheet sings along with its slats.
    sheet = [(pitch, 0.16 * (400 / pitch) ** 0.3, 0.008) for pitch in (187, 312, 451, 688, 1043, 1517, 2290, 3370)]
    out.sound = out.sound * 0.8 + rings(out.sound, sheet)
    for turn, strong in ((0.0, 1.0), (0.11, 0.35), (0.19, 0.15)):
        out.put(turned(piece(*BOOM, 0.6, 60, 5000, 0.001, 0.4), 1.25), seconds - 0.25 + turn, 0.55 * strong)
        out.put(turned(piece(*LATCH, 0.3, 300, 11_000, 0.0005, 0.2), 0.6), seconds - 0.25 + turn, 0.5 * strong)
    return as_loud(edges(out.in_room(room(1.5, 49, 2600), 0.18).sound, 0.01, 0.4), -17, 0.93)


def dawn(_):
    """Before the sun comes up at a harbour: small waves on a wall, and the first birds."""
    seconds, over = 30, 3.0
    waves = passage("bora_bora_lagoon", 104, seconds + over)
    near = passage("crete_rocks", 62, seconds + over)
    birds = passage("flores_forest", 16, seconds + over)
    level = lambda sound: sound / np.sqrt((sound**2).mean())
    whole = 0.75 * level(warm(waves, 170, 9000, 2)) + 0.22 * level(warm(near, 200, 3000, 1)) + 0.26 * level(warm(birds, 1500, 11_000, 2))
    # The end runs into the beginning.
    count, mix = seconds * RATE, int(over * RATE)
    fade = np.sin(np.linspace(0, np.pi / 2, mix))
    loop = whole[:, :count].copy()
    loop[:, :mix] = loop[:, :mix] * fade + whole[:, count : count + mix] * fade[::-1]
    out = Track(seconds, ring=True)
    out.add(loop * 0.05)
    cock = piece("berlin_rooster", 6.55, 3.2, 500, 5000, 0.05, 0.6)
    for at, much, side in ((9.0, 0.020, -0.6), (21.5, 0.013, 0.5)):
        far = Track(5.0)
        far.put(cock, 0.0, 1.0, side)
        out.put(warm(far.in_room(room(2.8, 50, 1800), 0.9, 0.5).sound, 400, 2200, 1), at, much * 3)
    # A boat pulls at its rope.
    for at in (4.2, 13.7, 14.6, 25.3):
        creak = turned(piece("jatiluwih_rattle", 12.0 + at, 0.35, 250, 1800, 0.05, 0.2), 0.45)
        out.put(creak, at, 0.012, 0.3)
    return as_loud(out.sound, -30, 0.7)


def dig(_):
    """Somebody digs a hole in wet earth with a hoe, for as long as the motion `dig` goes round: the
    edge bites, earth is drawn aside, and clods roll off the heap."""
    seconds, dice = DIG, np.random.default_rng(50)
    out = Track(seconds, ring=True)
    for number, at in enumerate(STROKES):
        side = 0.15 * (-1) ** number
        # The edge goes in: iron into clay, with a stone in it now and then.
        out.put(np.tanh(1.5 * turned(piece(*BOOM, 0.4, 45, 420, 0.002, 0.25), dice.uniform(1.3, 1.55))), at, 0.80, side)
        out.put(turned(piece("braunschweig_steps", SOLES[number + 1], 0.24, 160, 2600, 0.001, 0.14), dice.uniform(0.60, 0.72)), at, 0.85, side)
        out.put(turned(piece(*LATCH, 0.22, 900, 7000, 0.0005, 0.12), dice.uniform(0.75, 0.9)), at + 0.004, 0.10, side)
        # It is lifted, and what sticks to it is drawn along.
        for step in range(3):
            pull = turned(piece("braunschweig_steps", SOLES[(number + step) % 6], 0.24, 300, 5200, 0.05, 0.12), dice.uniform(0.45, 0.6))
            out.put(pull, at + 0.42 + 0.17 * step, 0.26 * (1 - 0.2 * step), side + 0.12 * step)
        for clod in range(7):
            falls = turned(piece("dorset_steps", LEAVES[clod % 6], 0.35, 150, 2400, 0.003, 0.2), dice.uniform(0.45, 0.75))
            out.put(falls, at + 1.02 + dice.uniform(0, 0.75), 0.17 * dice.uniform(0.4, 1.0), 0.5 * dice.uniform(0.2, 1.0))
    return as_loud(warm(out.in_room(room(0.8, 51, 1400), 0.10).sound, 45, 8000, 1), -24, 0.9)


def hoe(_):
    """The flat back of a hoe against the back of a head, and he falls. Then there is nothing."""
    out, at = Track(1.6), 0.02
    out.put(np.tanh(1.8 * turned(piece(*BOOM, 0.4, 60, 700, 0.0008, 0.2), 1.75)), at, 0.9)
    out.put(turned(piece("braunschweig_steps", SOLES[0], 0.24, 260, 2600, 0.0008, 0.08), 0.8), at, 0.8)
    out.put(rings(turned(piece(*LATCH, 0.05, 400, 5000, 0.0004, 0.03), 0.8), [(612, 0.10, 0.02), (1385, 0.07, 0.012), (2430, 0.04, 0.006)]), at, 0.16, 0.1)
    out.put(turned(piece(*BOOM, 0.7, 34, 210, 0.004, 0.45), 1.05), at + 0.42, 0.75)
    out.put(turned(piece("baltimore_steps", GRASS[2], 0.5, 140, 2200, 0.01, 0.35), 0.6), at + 0.43, 0.35, -0.2)
    return edges(as_loud(warm(out.in_room(room(0.6, 52, 1200), 0.08).sound, 38, 6000, 1), -12, 0.93), 0.001, 0.3)


def horn(_):
    """The two horns of a small ferry, blown together once, and the hill behind the harbour gives it back."""
    seconds, blows = 5.5, 2.3
    t = time(blows)
    # The air has to come up first, and goes down in the end.
    air = np.interp(t, [0, 0.10, blows - 0.16, blows], [0, 1, 0.92, 0])
    flutter = 1 + 0.0035 * np.sin(2 * np.pi * 5.3 * t) * np.interp(t, [0, 0.8], [0, 1])
    sound = np.zeros(t.size)
    for hertz, strong in ((219.0, 1.0), (276.0, 0.85)):
        turns = np.cumsum(hertz * flutter * (0.955 + 0.045 * np.minimum(1, air * 1.15))) / RATE
        sound += strong * sum(np.sin(2 * np.pi * turns * over + 0.7 * over) / over**0.85 for over in range(1, 15))
    curve = lambda f: band(170, 3600, 1)(f) * bell(620, 7, 0.45)(f) * bell(1450, 5, 0.35)(f) * bell(2700, -5, 0.5)(f)
    breath = piece("siklawica_falls", 20.0, blows, 300, 4200, 0.05, 0.2) * 0.05
    blast = filtered(np.tanh(sound * air * 0.5), curve)
    blast = edges(blast / np.abs(blast).max() + breath[..., : blast.shape[-1]] * air, 0.02, 0.10)
    out = Track(seconds)
    out.put(blast, 0.0, 0.8)
    out.put(warm(blast, 150, 1300, 2), 0.72, 0.13, -0.6)
    out.put(warm(blast, 150, 900, 2), 1.55, 0.06, 0.7)
    return edges(as_loud(out.in_room(room(2.6, 61, 1300), 0.22).sound, -20, 0.85), 0.01, 0.8)


def zipper(_):
    """The zip of a travel bag: tooth after tooth, faster and faster, and stiff cloth that gives way."""
    seconds, dice = 1.1, np.random.default_rng(62)
    out, at, share = Track(seconds), 0.06, 0.0
    while share < 1:
        tooth = turned(piece(*LATCH, 0.02, 1500, 9500, 0.0003, 0.008), dice.uniform(1.1, 1.35) + 0.25 * share)
        out.put(tooth, at, 0.30 * dice.uniform(0.6, 1.0) * np.sin(np.pi * min(1, 0.12 + share)) ** 0.5, 0.15 * share)
        step = 1 / (75 + 95 * share)
        at, share = at + step, share + step / 0.62
    for number in range(3):
        out.put(turned(piece("dorset_steps", LEAVES[number], 0.35, 180, 1700, 0.05, 0.2), 0.42), 0.02 + 0.27 * number, 0.32, 0.1)
    return edges(as_loud(warm(out.in_room(room(0.4, 63, 2500), 0.05).sound, 120, 9000, 1), -26, 0.7), 0.004, 0.2)


# On a table and on a board. Paper is what leaves sound like when they are played faster.


def on_wood(out, loud, low=90, high=9000):
    """So loud, and in a small room."""
    return edges(as_loud(warm(out.in_room(room(0.4, 65, 2500), 0.06).sound, low, high, 1), loud, 0.6), 0.003, 0.12)


def hiss(at, seconds, low, high):
    """Falling water, only between two pitches: what rubs on something else sounds like that."""
    sound = warm(passage("siklawica_falls", at, seconds), low, high, 1)
    return sound / np.abs(sound).max()


def bill(number):
    """A worn banknote, and the hand that lays it down 0.15 seconds later."""

    def sound(_):
        out, dice = Track(0.6), np.random.default_rng(70 + number)
        flick = piece("dorset_steps", LEAVES[number], 0.13, 900, 8000, 0.006, 0.08)
        out.put(turned(flick, dice.uniform(1.25, 1.5)), 0.01, 0.55, 0.1)
        out.put(turned(flick, dice.uniform(0.85, 1.0)), 0.13, 0.35, -0.1)
        out.put(turned(piece(*BOOM, 0.12, 90, 600, 0.001, 0.06), 2.0), 0.15, 0.10, -0.1)
        return on_wood(out, -28)

    return sound


def slide(_):
    """Paper that is pushed over wood."""
    seconds, dice = 0.9, np.random.default_rng(74)
    push = np.interp(time(seconds), [0, 0.10, 0.45, 0.74, seconds], [0, 1, 0.7, 0, 0]) ** 1.4
    out = Track(seconds)
    out.put(hiss(41, seconds, 700, 5200) * push * np.clip(1 + 0.6 * slowly(seconds, 0.03, dice), 0.2, 2), 0.0, 0.5)
    return on_wood(out, -31)


def tear(_):
    """A ticket comes off its pad, hole after hole. It is off after 0.35 seconds."""
    out, dice, at = Track(0.8), np.random.default_rng(75), 0.03
    while at < 0.33:
        out.put(turned(piece(*LATCH, 0.015, 1800, 9500, 0.0003, 0.006), dice.uniform(1.4, 1.9)), at, 0.2 * dice.uniform(0.5, 1.0))
        at += dice.uniform(0.007, 0.011)
    out.put(edges(hiss(44, 0.34, 1200, 8000), 0.02, 0.08), 0.02, 0.35)
    out.put(turned(piece("dorset_steps", LEAVES[1], 0.13, 900, 8000, 0.006, 0.08), 1.1), 0.36, 0.3)
    return on_wood(out, -27)


def cloth(_):
    """Something soft and folded is laid down."""
    out = Track(0.8)
    out.put(turned(piece("dorset_steps", LEAVES[3], 0.35, 200, 2600, 0.03, 0.2), 0.7), 0.0, 0.45)
    out.put(turned(piece(*BOOM, 0.2, 60, 420, 0.004, 0.12), 1.3), 0.10, 0.5)
    return on_wood(out, -29, 50, 6000)


def rummage(_):
    """Somebody looks for something below a board: a box that is pushed aside, cardboard, cloth."""
    out = Track(2.6)
    for at, strong, times in ((0.10, 0.5, 1.5), (0.62, 0.8, 1.1), (0.74, 0.35, 1.7), (1.35, 0.5, 1.3), (1.90, 0.25, 1.6)):
        out.put(turned(piece(*BOOM, 0.25, 70, 700, 0.002, 0.12), times), at, strong)
    for at, number in ((0.20, 0), (0.90, 2), (1.15, 4), (1.60, 1)):
        out.put(turned(piece("dorset_steps", LEAVES[number], 0.4, 250, 3500, 0.04, 0.2), 0.6), at, 0.5)
    return on_wood(out, -29, 60, 4200)


def spoon(_):
    """A tin spoon goes through rice and meets the plate."""
    out = Track(0.7)
    out.put(edges(hiss(47, 0.22, 1500, 7000), 0.06, 0.08), 0.0, 0.10)
    for at, strong, times in ((0.16, 1.0, 1.0), (0.29, 0.3, 1.08)):
        tones = [(2380 * times, 0.10, 0.05), (3610 * times, 0.08, 0.04), (5230 * times, 0.05, 0.02)]
        out.put(rings(piece(*LATCH, 0.03, 1200, 9500, 0.0003, 0.015), tones), at, 0.4 * strong)
    return on_wood(out, -29, 200, 9500)


def pen(_):
    """A ballpoint writes two words into a school notebook."""
    seconds, dice, at = 4.2, np.random.default_rng(76), 0.05
    out, dry = Track(seconds), hiss(50, seconds, 1700, 7500)
    while at < seconds - 0.35:
        long = dice.uniform(0.07, 0.17)
        first = studio.samples(at)
        out.put(edges(dry[..., first : first + studio.samples(long)], 0.02, 0.03), at, dice.uniform(0.25, 0.6))
        # Between two words the hand moves on.
        at += long + (0.45 if 2.0 < at < 2.2 else dice.uniform(0.02, 0.09))
    out.put(turned(piece(*BOOM, 0.08, 120, 900, 0.001, 0.04), 2.6), at, 0.12)
    return on_wood(out, -34, 300, 9000)


def key(_):
    """A key on a ring lands on a table: metal on wood, twice, and it lies still."""
    out = Track(0.9)
    tones = [(3120, 0.16, 0.05), (4470, 0.12, 0.035), (6240, 0.08, 0.02), (7900, 0.05, 0.012)]
    for at, strong, times in ((0.01, 1.0, 1.0), (0.095, 0.55, 1.06), (0.15, 0.35, 0.97), (0.19, 0.2, 1.1)):
        out.put(rings(turned(piece(*LATCH, 0.04, 900, 9500, 0.0003, 0.02), times), tones), at, 0.5 * strong, 0.1 * times)
        out.put(turned(piece(*BOOM, 0.16, 110, 900, 0.0006, 0.09), 2.2 * times), at, 0.45 * strong)
    return edges(as_loud(warm(out.in_room(room(0.5, 66, 2600), 0.06).sound, 90, 11000, 1), -24, 0.8), 0.001, 0.2)


# The night at the old boat ramp.

# Stones that fell into water and left a bubble that rings, and waves that ran off rocks.
BUBBLES = [10.37, 13.0, 13.25, 14.5, 14.67, 16.46, 17.04, 22.09, 24.19]
WASHES = [70.0, 78.2, 87.9]
# How far the car rolls down the ramp, in metres, and after how many seconds it is in the water.
RAMP, ROLLS = 37.0, 7.0


def glug(number, deep, dice):
    """Air comes up through water: a stone that fell into it, played so much more slowly that its
    small bubble is a big one."""
    stone = piece("currumbin_splashes", BUBBLES[number % len(BUBBLES)], 0.34, 380, 5200, 0.012, 0.2)
    return turned(stone, deep * dice.uniform(0.88, 1.14))


def splash(_):
    """A heavy car rolls into the sea: its floor slaps the water, a wall of it goes up and falls back
    all around, the sea closes over the ramp again, and the air below the car finds its way out. It
    hits after 0.04 seconds."""
    seconds, dice = 6.0, np.random.default_rng(80)
    out, at = Track(seconds), 0.04
    # Somebody jumps into a rock pool. Played more slowly, it is something much heavier. The recording
    # had more than it could hold there, and stays loud for too long: a blow dies away.
    for begin, times, strong, side, late in ((25.2, 0.56, 1.0, 0.0, 0.0), (25.12, 0.78, 0.5, -0.7, 0.05), (25.28, 0.68, 0.5, 0.7, 0.09)):
        body = turned(piece("royal_park_splash", begin, 0.8, 70, 13_000, 0.004, 0.5), times)
        out.put(body * np.interp(np.arange(body.shape[1]) / RATE, [0, 0.12, 0.45, 1.0, 1.6], [1, 1, 0.42, 0.16, 0.08]), at + late, strong, side)
    # Its floor is a drum, and the water under it is hard.
    for times, low, high, strong in ((1.1, 32, 300, 0.9), (1.9, 60, 420, 0.7)):
        drum = turned(piece(*BOOM, 0.6, low, high, 0.002, 0.4), times)
        out.put(np.tanh(1.6 * drum * np.exp(-np.arange(drum.shape[1]) / RATE / 0.2)), at, strong)
    for number, (late, side) in enumerate(((0.0, -0.5), (0.015, 0.5), (0.04, 0.0))):
        out.put(turned(piece("currumbin_splashes", PLOPS[number], 0.4, 300, 9000, 0.001, 0.3), 0.42), at + late, 0.5, side)
    # What went up comes down: first the fine spray, then the heavy water, in single blows.
    spray = piece("royal_park_splash", 28.38, 0.6, 2500, 13_000, 0.15, 0.3)
    for late, strong, side in ((0.6, 0.26, -0.4), (0.9, 0.32, 0.5), (1.25, 0.2, -0.1)):
        out.put(turned(spray, dice.uniform(0.8, 1.1)), at + late, strong, side)
    for number in range(26):
        late = 0.55 + 2.2 * dice.random() ** 1.6
        stone = turned(piece("currumbin_splashes", PLOPS[number % 8], 0.4, 250, 9000, 0.003, 0.25), dice.uniform(0.5, 1.0))
        out.put(stone, at + late, 0.24 * dice.uniform(0.4, 1.0) * np.interp(late, [0.55, 1.2, 2.75], [0.8, 1.0, 0.3]), dice.uniform(-0.9, 0.9))
    for late, where, strong, side in ((0.5, WASHES[0], 0.36, -0.3), (1.9, WASHES[2], 0.2, 0.35)):
        out.put(piece("crete_rocks", where, 3.2, 110, 5000, 0.9, 1.6), at + late, strong, side)
    for number, late in enumerate((2.1, 2.45, 2.7, 3.15, 3.5, 3.95, 4.4, 4.75, 5.15)):
        out.put(glug(number + 3, dice.uniform(0.3, 0.5), dice), at + late, 0.28 * (1 - 0.09 * number), dice.uniform(-0.5, 0.5))
    return edges(as_loud(warm(out.sound, 28, 13_000, 1), -19, 0.93), 0.002, 0.5)


def gurgle(_):
    """A car goes under. The air in it comes up in big bubbles, one upon the other at first, then
    fewer and smaller ones, and a few last single ones."""
    seconds, dice = 7.0, np.random.default_rng(81)
    t, out = time(seconds), Track(seconds)
    at, number = 0.05, 0
    while at < 5.4:
        gone = at / 5.4
        out.put(glug(dice.integers(len(BUBBLES)), np.interp(gone, [0, 1], [0.3, 0.5]) * dice.uniform(0.8, 1.35), dice), at, dice.uniform(0.45, 1.0) * (1 - 0.6 * gone), dice.uniform(-0.6, 0.6))
        at += dice.uniform(0.6, 1.4) / np.interp(gone, [0, 0.35, 1], [11, 6, 1.6])
        number += 1
    for at, deep, strong in ((5.75, 0.55, 0.42), (6.2, 0.7, 0.3), (6.45, 0.62, 0.2)):
        out.put(glug(number, deep, dice), at, strong, dice.uniform(-0.3, 0.3))
        number += 1
    # The water above it boils for as long as much air comes.
    stream = turned(passage("jatiluwih_channel", 10, 3.3), 0.45)[:, : len(t)]
    boil = warm(stream / np.abs(stream).max(), 140, 2400, 1) * np.interp(t, [0, 0.15, 1.6, 4.6, seconds], [0, 1, 0.7, 0, 0]) ** 1.5
    out.add(boil * np.clip(1 + 0.5 * slowly(seconds, 0.12, dice), 0.3, 2), 0.5)
    return edges(as_loud(warm(out.sound, 60, 9000, 1), -22, 0.8), 0.01, 0.4)


def frogs(_):
    """A night by the sea in the tropics, going round: crickets, small waves, and frogs. One of them
    tries a few times by itself before it goes on and another one falls in. Near the end they leave
    off, so that it can begin again, and far away a gecko calls."""
    seconds, over = 48, 3.0
    level = lambda sound: sound / np.sqrt((sound**2).mean())
    # The crickets were recorded with one microphone: each ear gets another minute of them.
    crickets = np.stack([passage("kemenuh_night", 8 + 72 * ear, seconds + over)[0] for ear in range(2)])
    waves = passage("bora_bora_lagoon", 110, seconds + over)
    whole = 0.5 * level(warm(crickets, 1900, 11_000, 2)) + 0.35 * level(warm(waves, 170, 6000, 2))
    # The end runs into the beginning.
    count, mix = seconds * RATE, int(over * RATE)
    fade = np.sin(np.linspace(0, np.pi / 2, mix))
    loop = whole[:, :count].copy()
    loop[:, :mix] = loop[:, :mix] * fade + whole[:, count : count + mix] * fade[::-1]
    # Around its seam the night holds its breath, as it does now and then.
    out = Track(seconds, ring=True)
    out.add(loop * 0.05 * np.interp(time(seconds), [0, 3.5, 43.5, seconds], [0.33, 1, 1, 0.33]))
    # Two frogs that rattle, as they began and ended by themselves at a pond in Thailand. Something
    # ticks there now and then, much louder than they are.
    for begin, long, at, much, turn in ((14.0, 35.0, 0.3, 0.05, 1), (96.5, 33.0, 7.5, 0.03, -1)):
        rattle = edges(warm(passage("chom_thong_frogs", begin, long), 1300, 9000, 2), 0.3, 3.5)
        out.put(studio.held(level(rattle), 14.0)[::turn], at, much)
    # Single ones that call out loud, each from somewhere else. The first ones are near.
    for at, call, much, side in ((1.7, 77.45, 0.12, 0.5), (4.6, 80.0, 0.09, -0.6), (5.5, 80.8, 0.08, -0.6), (14.2, 83.25, 0.05, 0.7), (25.6, 85.65, 0.05, -0.3), (31.0, 88.3, 0.04, 0.5)):
        far = Track(2.5)
        far.put(piece("ubud_night", call, 0.75, 1500, 5000, 0.03, 0.2), 0.0, 1.0, side)
        out.put(far.in_room(room(1.8, 86, 2400), 0.5, 0.7).sound, at, much)
    gecko = Track(14.0)
    gecko.put(piece("makassar_tokay", 12.3, 11.6, 300, 5000, 0.3, 0.6), 0.0, 1.0, 0.6)
    out.put(warm(gecko.in_room(room(2.8, 87, 1800), 0.9, 0.5).sound, 400, 3500, 1), 35.4, 0.06)
    return as_loud(out.sound, -30, 0.7)


def rolls(_):
    """A heavy car rolls down a ramp of rough concrete with its engine off, faster and faster: grit
    under its tyres, the joints between the slabs, a small stone in one tread. After 7 seconds its
    front wheels are in the water."""
    seconds, dice = ROLLS + 0.3, np.random.default_rng(82)
    t, out = time(seconds), Track(seconds)
    # It gains speed evenly. How fast it is, from 0 to 1, and when it has come so many metres.
    fast = np.minimum(t / ROLLS, 1.0)
    when = lambda metres: ROLLS * np.sqrt(metres / RAMP)
    # Somebody walks on wet gravel. Pieces of that, one upon the other: the faster the car rolls,
    # the more of them, and the higher.
    gravel = warm(passage("braunschweig_steps", 122, 38), 450, 10_000)
    at = 0.08
    while at < seconds - 0.25:
        share = min(at / ROLLS, 1.0)
        first = dice.integers(gravel.shape[1] - RATE)
        crunch = edges(gravel[:, first : first + studio.samples(dice.uniform(0.2, 0.45))], 0.04, 0.1)
        crunch = turned(crunch / np.abs(crunch).max(), dice.uniform(0.85, 1.1) * (1 + 0.6 * share))
        out.put(crunch, at, 0.16 * dice.uniform(0.5, 1.0) * (1 + 0.2 * share), dice.uniform(-0.7, 0.7))
        at += dice.exponential(1 / (5 + 40 * share**1.5))
    # The road under the tyres roars like falling water, higher with every metre, and the car hums.
    falls = passage("siklawica_falls", 22, seconds)
    falls = falls / np.sqrt((falls**2).mean())
    slow = filtered(falls, lambda f: band(90, 700, 1)(f))
    quick = filtered(falls, lambda f: band(220, 2400, 1)(f) * bell(950, 5, 0.6)(f))
    roar = slow * (1 - fast) * fast**0.8 + quick * fast**1.7
    wind = passage("prairie_wind", 32, seconds)
    hum = warm(wind / np.sqrt((wind**2).mean()), 55, 220, 2) * fast**1.2
    out.add((roar * 0.15 + hum * 0.10) * np.clip(1 + 0.25 * slowly(seconds, 0.3, dice), 0.5, 1.6))
    # Every few metres a joint, for the front wheels and then for the back ones.
    for joint in np.arange(1.0, RAMP, 3.6):
        for axle, strong in ((0.0, 1.0), (2.6, 0.8)):
            if joint + axle < RAMP:
                at = when(joint + axle)
                hard = strong * (0.3 + 0.7 * at / ROLLS)
                out.put(turned(piece(*BOOM, 0.25, 50, 600, 0.002, 0.18), dice.uniform(1.5, 1.8)), at, 0.5 * hard)
                out.put(turned(piece("braunschweig_steps", SOLES[dice.integers(6)], 0.12, 300, 4000, 0.002, 0.08), 0.9), at, 0.3 * hard, dice.uniform(-0.3, 0.3))
    for turn in range(1, int(RAMP / 1.95) + 1):
        out.put(snap(0.02, 1800, 9000, 0.01, dice.uniform(1.4, 1.6)), when(1.95 * turn), 0.09, 0.4)
    sound = warm(out.sound, 45, 11_000, 1) * np.interp(t, [0, ROLLS, seconds], [1, 1, 0]) ** 2
    return edges(as_loud(sound, -20, 0.9), 0.05, 0.02)


def brake(_):
    """A handbrake is let go: the lever comes up by three teeth, the button goes in, and the lever
    falls onto its stop."""
    out, dice = Track(0.7), np.random.default_rng(84)
    for number, at in enumerate((0.03, 0.085, 0.135)):
        tooth = snap(0.03, 900, 9500, 0.015, dice.uniform(1.25, 1.45))
        out.put(tooth + 0.3 * rings(tooth, [(840, 0.05, 0.10), (1730, 0.035, 0.08), (2950, 0.02, 0.05)]), at, 0.36 + 0.07 * number, 0.05)
    out.put(snap(0.04, 1500, 9500, 0.02, 1.8), 0.25, 0.2)
    # Metal on metal, and the plastic around it.
    stop = snap(0.05, 700, 9500, 0.03, 0.9)
    out.put(stop + 0.5 * rings(stop, [(520, 0.06, 0.10), (1180, 0.04, 0.07)]), 0.42, 0.9)
    out.put(turned(piece(*BOOM, 0.16, 100, 900, 0.0006, 0.09), 2.4), 0.42, 0.55)
    return edges(as_loud(warm(out.in_room(room(0.3, 85, 1500), 0.05).sound, 100, 10_000, 1), -24, 0.8), 0.001, 0.1)


# The pier.

# Single knocks of a rattle of bamboo that the wind moves.
KNOCKS = [5.405, 6.035, 6.205, 7.785, 8.005, 8.185]


def crate(number):
    """A crate of plastic, full of ice and fish, is set down hard on the planks of a pier: the boards
    answer, the crate claps, and the ice in it jumps and settles. The second one lands on its edge first."""

    def made(_):
        dice = np.random.default_rng(90 + number)
        out, at = Track(1.0), 0.03 + 0.05 * number

        def lands(at, strong):
            # Bamboo, four times as slow, is a board. It does not ring for as long.
            for turn, late in ((0, 0.0), (1, 0.007)):
                knock = turned(piece("jatiluwih_rattle", KNOCKS[2 * number + 3 * turn], 0.14, 500, 6000, 0.001, 0.08)[0], dice.uniform(0.2, 0.26))
                out.put(knock * np.exp(-np.arange(len(knock)) / RATE / 0.07), at + late, 0.75 * strong, 0.25 * (-1) ** turn)
            out.put(np.tanh(1.5 * turned(piece(*BOOM, 0.3, 45, 600, 0.002, 0.2), dice.uniform(1.5, 1.8))), at, 0.8 * strong)
            clap = snap(0.04, 800, 9000, 0.025, dice.uniform(0.7, 0.8))
            out.put(clap + rings(clap, [(350, 0.07, 0.12), (620, 0.05, 0.09), (1150, 0.03, 0.05)]), at + 0.002, 0.3 * strong, 0.1)

        if number:
            lands(at - 0.05, 0.4)
        lands(at, 1.0)
        # Crushed ice is gravel, only brighter. It jumps, and slides to where it stays.
        for late, strong, times in ((0.004, 1.0, 1.7), (0.05, 0.8, 1.9), (0.13, 0.55, 1.6), (0.27, 0.35, 1.8), (0.4, 0.18, 1.7)):
            ice = turned(piece("braunschweig_steps", SOLES[(number * 3 + int(late * 50)) % 6], 0.24, 1500, 12_000, 0.003, 0.12), times * dice.uniform(0.9, 1.1))
            out.put(ice, at + late, strong, dice.uniform(-0.4, 0.4))
        # What is wet in it slaps against its walls.
        out.put(turned(piece("currumbin_splashes", PLOPS[number], 0.12, 200, 2400, 0.004, 0.08), 0.55), at + 0.012, 0.22, -0.1)
        sound = warm(out.in_room(room(0.4, 91, 2200), 0.05).sound, 50, 12_000, 1)
        return edges(as_loud(sound, -17, 0.93), 0.002, 0.2)

    return made


def cassette(_):
    """The key of an old cassette player goes down and catches, the head moves up to the tape, and the
    motor begins to turn. Its hum is calculated, as everything electric is; the tape that rubs along
    the head is falling water again."""
    seconds, dice = 2.6, np.random.default_rng(92)
    t, out = time(seconds), Track(seconds)
    box = [(410, 0.07, 0.12), (780, 0.05, 0.08), (1650, 0.03, 0.05)]
    # A finger on the key, its way down against a spring, and the catch.
    out.put(snap(0.02, 1200, 7000, 0.01, 1.3), 0.05, 0.12)
    out.put(edges(hiss(52, 0.09, 1500, 6000).mean(0), 0.05, 0.01), 0.12, 0.05)
    catch = snap(0.05, 700, 9000, 0.03, 0.85)
    out.put(catch + rings(catch, box), 0.21, 0.9)
    out.put(turned(piece(*BOOM, 0.16, 110, 900, 0.0006, 0.09), 2.6), 0.21, 0.5)
    roller = snap(0.03, 1000, 9000, 0.02, 1.4)
    out.put(roller + 0.5 * rings(roller, box), 0.265, 0.3, 0.1)
    # The motor comes up to its forty turns a second, and the tape rubs along the head.
    turns = np.cumsum(40 * (1 - np.exp(-np.maximum(t - 0.27, 0) / 0.12)) * (1 + 0.004 * slowly(seconds, 0.4, dice))) / RATE
    hum = sum(np.sin(2 * np.pi * k * turns + k) * much for k, much in ((3, 1.0), (6, 0.5), (9, 0.2), (12, 0.25), (24, 0.1)))
    rub = hiss(54, seconds, 1100, 5200).mean(0) * (1 + 0.5 * np.sin(2 * np.pi * turns)) * (1 + 0.3 * np.sin(2 * np.pi * turns / 16))
    runs = np.interp(t, [0.27, 0.45, 1.5, seconds], [0, 1, 1, 0]) ** 1.5
    out.add((hum * 0.06 + rub * 0.26) * runs)
    return edges(as_loud(warm(out.in_room(room(0.3, 93, 2400), 0.05).sound, 90, 10_000, 1), -25, 0.7), 0.002, 0.3)


# The old cinema.

# Flaps in dry leaves, and how a pigeon's wings follow each other: quick at first, then even.
WINGS = [0.0, 0.075, 0.150, 0.228, 0.308, 0.392, 0.480, 0.572, 0.668, 0.768, 0.872]


def cinema(dry, seconds, wet):
    """Something heard in the empty hall of the old cinema: it answers for four seconds, more softly
    the higher the pitch, and the walls at its sides throw a clap back twice before that."""
    out = Track(seconds)
    out.put(dry, 0.0)
    for late, much, side in ((0.046, 0.30, -0.7), (0.071, 0.24, 0.7), (0.128, 0.13, 0.0)):
        out.put(warm(dry, 200, 4200, 1), late, much, side)
    return out.in_room(room(4.0, 101, 2600, 0.03), wet)


def clap(_):
    """One clap of two hands in the middle of the empty hall, and the four seconds that Lex loves. The
    hands are a latch and a knock out of the garage: skin on skin is short, and deepest where the
    air between the palms is pressed out."""
    dice = np.random.default_rng(100)
    hands = Track(0.12)
    skin = snap(0.045, 900, 9000, 0.03, 1.15)
    hands.put(skin + 0.5 * rings(skin, [(1150, 0.012, 0.10), (1750, 0.010, 0.12), (2700, 0.008, 0.08)]), 0.004, 0.9)
    # The fingers come down a moment after the palms.
    hands.put(snap(0.03, 1500, 9500, 0.015, 1.25), 0.009, 0.35 * dice.uniform(0.9, 1.1), 0.1)
    hands.put(turned(piece(*BOOM, 0.12, 160, 1100, 0.0006, 0.05), 2.8), 0.004, 0.45)
    out = cinema(hands.sound, 5.4, 0.42)
    return edges(as_loud(warm(out.sound, 110, 11_000, 1), -20, 0.9), 0.0005, 0.6)


def wings(_):
    """Three pigeons are startled by it and fly from one beam to another, right under the roof."""
    dice, out = np.random.default_rng(102), Track(2.6)
    for bird, (since, side, goes, loud) in enumerate(((0.05, -0.5, 0.5, 1.0), (0.22, 0.1, 0.8, 0.7), (0.61, 0.6, -0.6, 0.5))):
        quick = dice.uniform(0.92, 1.10)
        for number, at in enumerate(WINGS):
            flap = piece("dorset_steps", LEAVES[(number + 2 * bird) % len(LEAVES)], 0.10, 350, 5200, 0.012, 0.06)
            # Air under a wing, and now and then two of them clap against each other above its back.
            along = number / len(WINGS)
            fades = np.interp(along, [0, 0.15, 0.7, 1], [0.7, 1, 0.6, 0.15])
            out.put(turned(flap, dice.uniform(1.1, 1.3)), since + at * quick, 0.55 * loud * fades, side + goes * along)
            if number < 5:
                out.put(snap(0.02, 700, 3800, 0.012, dice.uniform(0.8, 0.95)), since + at * quick, 0.16 * loud * fades, side + goes * along)
    whole = cinema(out.sound, 5.0, 0.55)
    return edges(as_loud(warm(whole.sound, 180, 8000, 1), -27, 0.7), 0.01, 0.8)


def hall(_):
    """The empty cinema by day, going round: wind over the hole in its roof, birds that are outside and
    heard through it, now and then a pigeon that shifts on a beam, and dust that trickles down."""
    seconds, over, dice = 30, 3.0, np.random.default_rng(104)
    level = lambda sound: sound / np.sqrt((sound**2).mean())
    wind = level(warm(passage("sasino_trees", 24, seconds + over), 70, 700, 1))
    birds = level(warm(passage("flores_forest", 16, seconds + over), 1000, 4200, 2))
    count, mix = seconds * RATE, int(over * RATE)
    fade = np.sin(np.linspace(0, np.pi / 2, mix))

    def round_(sound):
        loop = sound[:, :count].copy()
        loop[:, :mix] = loop[:, :mix] * fade + sound[:, count : count + mix] * fade[::-1]
        return loop

    outside, out = Track(seconds, ring=True), Track(seconds, ring=True)
    outside.add(round_(birds) * 0.034)
    # They come in through one hole high up, so that most of them is the hall itself.
    out.add(outside.in_room(room(4.0, 101, 2600, 0.03), 0.8, 0.35).sound)
    # A gust makes the hall hum a little: its longest way is some thirty metres.
    gusts = 1 + 0.45 * slowly(seconds, 4.0, dice, ring=True)
    out.add(round_(wind) * 0.036 * gusts)
    inside = Track(seconds, ring=True)
    for at, side in ((6.3, -0.4), (17.8, 0.5), (18.1, 0.5)):
        for late in (0.0, 0.08, 0.17):
            flap = piece("dorset_steps", LEAVES[int(at + 10 * late) % len(LEAVES)], 0.10, 400, 4200, 0.012, 0.06)
            inside.put(turned(flap, dice.uniform(1.1, 1.3)), at + late, 0.05, side)
    for at in (11.6, 24.9):
        for late in np.cumsum(dice.exponential(0.07, 9)):
            grain = snap(0.012, 1800, 9000, 0.008, dice.uniform(1.4, 1.9))
            inside.put(grain, at + late, dice.uniform(0.006, 0.02), -0.2)
    out.add(inside.in_room(room(4.0, 101, 2600, 0.03), 0.5).sound)
    return as_loud(out.sound, -33, 0.5)


def cups(_):
    """Two plastic cups of iced coffee are put down on a board in their carrier: ice knocks against
    ice and against thin walls, and settles."""
    dice, out = np.random.default_rng(106), Track(1.1)
    wall = [(1350, 0.035, 0.16), (2150, 0.028, 0.12), (3300, 0.02, 0.08)]
    out.put(turned(piece(*BOOM, 0.14, 110, 900, 0.001, 0.08), 2.2), 0.03, 0.35)
    for at, strong in ((0.032, 1.0), (0.052, 0.8), (0.098, 0.6), (0.17, 0.42), (0.29, 0.28), (0.47, 0.16), (0.70, 0.08)):
        for cup, side in ((0, -0.15), (1, 0.15)):
            cube = snap(0.02, 1500, 11_000, 0.012, dice.uniform(1.5, 2.0))
            out.put(cube + rings(cube, wall), at + 0.013 * cup + dice.uniform(0, 0.012), 0.32 * strong, side)
    return edges(as_loud(warm(out.in_room(room(0.6, 107, 2600), 0.07).sound, 130, 12_000, 1), -25, 0.7), 0.002, 0.25)


# The first night.


def brush(_):
    """A wide brush full of paste goes over paper on a wall, down and across, and a flat hand
    presses the paper on."""
    seconds, dice = 1.5, np.random.default_rng(110)
    out = Track(seconds)
    for at, long, strong, side in ((0.02, 0.42, 1.0, -0.2), (0.50, 0.36, 0.8, 0.2)):
        stroke = np.interp(time(long), [0, 0.06, 0.6 * long, long], [0, 1, 0.6, 0]) ** 1.3
        out.put(hiss(47 + at, long, 500, 4200) * stroke * np.clip(1 + 0.5 * slowly(long, 0.025, dice), 0.2, 2), at, 0.5 * strong, side)
    out.put(turned(piece(*BOOM, 0.12, 90, 700, 0.002, 0.07), 2.2), 1.02, 0.22)
    out.put(hiss(51, 0.28, 400, 3000) * np.interp(time(0.28), [0, 0.05, 0.28], [0, 1, 0]), 1.03, 0.25)
    return edges(as_loud(warm(out.in_room(room(0.5, 111, 2400), 0.06).sound, 120, 9000, 1), -27, 0.7), 0.003, 0.15)


def cord(catches):
    """Somebody pulls the cord of a small generator: the pawls of its starter rattle, the rope runs
    out, and the engine turns over and coughs. The first time it dies again. The second time it
    catches, and runs as long as the sound does."""

    def made(_):
        seconds = 7.0 if catches else 2.2
        dice, out = np.random.default_rng(112 + catches), Track(seconds)
        at = 0.03
        while at < 0.50:
            out.put(snap(0.012, 1500, 9000, 0.006, dice.uniform(1.3, 1.7)), at, 0.22 * dice.uniform(0.6, 1.0))
            at += 0.028 - 0.03 * at
        pull = np.interp(time(0.55), [0, 0.08, 0.4, 0.55], [0, 1, 0.8, 0]) ** 1.2
        out.put(hiss(49, 0.55, 300, 3200) * pull, 0.0, 0.35)
        # Every time the engine fires, something heavy is knocked.
        knock = np.tanh(2.0 * turned(piece(*BOOM, 0.09, 50, 1400, 0.0008, 0.05), 2.2))
        # Its valves and its thin tin cover rattle along with each of them.
        tin = snap(0.03, 700, 6500, 0.012, 1.1)
        knock[:, : len(tin)] += 0.55 * (tin + 0.6 * rings(tin, [(640, 0.03, 0.2), (1450, 0.02, 0.15), (2900, 0.012, 0.1)]))
        at, gap, strong = 0.42, 0.11, 0.75
        while at < seconds - 0.2 and strong > 0.05:
            out.put(knock, at, strong * dice.uniform(0.8, 1.0), dice.uniform(-0.05, 0.05))
            if catches:
                gap, strong = max(0.04, gap * 0.93) * dice.uniform(0.97, 1.03), min(1.0, strong + 0.02)
            else:
                gap, strong = gap * 1.28, strong * 0.62
            at += gap
        sound = warm(out.in_room(room(0.5, 113, 1800), 0.06).sound, 45, 9000, 1)
        return edges(as_loud(sound, -19 if catches else -22, 0.9), 0.002, 1.8 if catches else 0.3)

    return made


SOUNDS = {"dial": dial, "ringtone": ringtone, "buzz": buzz, "ping": ping, "click": click, "pick": pick, "hang": hang, "plane": plane, "touch": touch, "lamps": lamps,
          "blow_1": blow(0), "blow_2": blow(1), "blow_3": blow(2), "blow_4": blow(3), "rustle": rustle, "lighter": lighter, "boot": boot,
          "shutter": shutter, "dawn": dawn, "dig": dig, "hoe": hoe, "horn": horn, "zipper": zipper, "key": key,
          "bill_1": bill(0), "bill_2": bill(2), "bill_3": bill(4), "slide": slide, "tear": tear, "cloth": cloth, "rummage": rummage, "spoon": spoon, "pen": pen,
          "splash": splash, "gurgle": gurgle, "frogs": frogs, "rolls": rolls, "brake": brake, "crate_1": crate(0), "crate_2": crate(1), "cassette": cassette,
          "clap": clap, "wings": wings, "hall": hall, "cups": cups, "brush": brush, "cord_1": cord(0), "cord_2": cord(1)}  # fmt: skip
