"""The adverts that the LED screens show, each as long as it says itself. All of them are for
shops, clubs and makers that are on the island. A function gets the time in seconds and
draws what the screen shows then."""

import math
import random
from functools import lru_cache

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

from banners.kit import darker, lighter, mixed
from screens.motion import *

ADVERTS = {}


def advert(seconds):
    """No advert is shorter than five seconds: `prepare-assets -- screens` refuses those."""
    def keep(draw):
        ADVERTS[draw.__name__] = (seconds, draw)
        return draw
    return keep


def words(x, y, text, font, fill, seed=1, **how):
    return cut(lambda it: it.text(x, y, text, font, fill, **how), seed)


# Burger Bagong

RED, SUN = (206, 20, 26), (255, 206, 18)


@lru_cache(maxsize=None)
def burger_things():
    deep = (0.5, 0.75, (92, 4, 10))
    return dict(
        name=cut(lambda it: it.stack(71, 11, [("BURGER", "lucky", SUN), ("BAGONG", "lucky", WHITE)], 46, 2.4, deep=deep, shadow=(0.6, 1.4, 1.2, 0.45))),
        small=cut(lambda it: it.text(71, 4.6, "BURGER BAGONG", "lucky", SUN, wide=40, deep=(0.25, 0.4, (92, 4, 10)))),
        buy=words(71, 16.4, "BUY 1", "anton", WHITE, wide=39, deep=deep, shadow=(0.6, 1.4, 1.2, 0.45)),
        free=words(71, 32.8, "GET 1", "anton", SUN, wide=39, deep=deep, shadow=(0.6, 1.4, 1.2, 0.45)),
        when=cut(lambda it: it.pill(71, 45.0, "EVERY TUESDAY", "heavy", WHITE, RED, high=4.6, pad=3, shadow=True)),
        price=cut(lambda it: it.price(45, 40, 9.2, "55K", "each", fill=SUN, ink=(150, 8, 14), turn=8)),
    )


@advert(9.0)
def burger(t):
    frame, it = Frame(RED), burger_things()
    frame.fade((222, 32, 30), (150, 8, 18))
    frame.rays(27, 27, 14, (240, 62, 38), 0.55, twist=0.16 * t, fade=74)
    frame.glow(27, 27, 32, (255, 150, 60), 0.55)
    dx, dy = jolt(t, *LANDINGS, strength=0.7)
    frame.ball(27, 45.2, 1.0, darker(RED, 0.4))
    sx, sy = jolt(t, 3.75, 4.25, strength=1.0)
    frame.show(clip("burger", t * RATE, 52), dx - 23 + sx, dy + 0.5 + sy)
    if t < 3.5:
        frame.show(it["name"], dx, dy, back(t, 0.35), alpha=1 - share(t, 3.3, 3.5), turn=-3)
    else:
        frame.show(it["small"], sx, sy, back(t, 3.5))
        for name, at in (("buy", 3.65), ("free", 4.15)):
            size = 1 + 2.2 * (1 - ease(t, at, 0.16))
            frame.show(it[name], sx, sy, size, alpha=share(t, at, at + 0.1))
        frame.show(it["when"], sx, sy + 8 * (1 - back(t, 4.8)), alpha=share(t, 4.8, 4.95))
        frame.show(it["price"], size=back(t, 5.4) * (1 + 0.05 * beat(t, 120)), turn=5 * math.sin(3 * t))
    frame.veil(WHITE, 0.8 * math.exp(-12 * max(0.0, t - 3.5)) if t >= 3.5 else 0)
    return frame


# When the parts of the burger land on each other, see film.py.
LANDINGS = (0.30, 0.62, 0.94, 1.26, 1.58, 1.90, 2.22, 2.64)


# Kopi Titik

@lru_cache(maxsize=None)
def coffee_things():
    dark, pale = (52, 28, 16), (247, 236, 216)
    back_ = Frame(pale)
    back_.fade((250, 240, 222), (232, 208, 174))
    back_.ball(72, 27, 21, (214, 160, 104))
    return dict(
        back=back_.image,
        one=words(5, 15.5, "Slow", "didone", dark, high=16, anchor="l"),
        two=words(5, 29.0, "mornings.", "didone", dark, high=11.6, anchor="l"),
        three=words(5, 15.5, "Cold", "didone", (176, 84, 30), high=16, anchor="l"),
        four=words(5, 29.0, "coffee.", "didone", (176, 84, 30), high=11.6, anchor="l"),
        name=cut(lambda it: (it.ball(7.2, 42.0, 2.1, (176, 84, 30)), it.text(11.4, 42.0, "kopi titik", "black", dark, high=6.2, anchor="l"))),
        price=cut(lambda it: (it.ball(91, 40.5, 6.6, dark), it.text(91, 40.6, "22K", "heavy", pale, wide=8.6))),
    )


@advert(8.0)
def coffee(t):
    it = coffee_things()
    frame = Frame(it["back"])
    # The sun through leaves, moving over the wall.
    dice = random.Random(4)
    mask, pen = frame.layer()
    for index in range(9):
        x, y, r = dice.uniform(0, 100), dice.uniform(-4, 50), dice.uniform(6, 15)
        x += 3.0 * math.sin(0.5 * t + index)
        y += 1.5 * math.cos(0.7 * t + 2 * index)
        pen.ellipse(frame.px(x - r, y - 0.5 * r, x + r, y + 0.5 * r), fill=60)
    frame.lay((255, 252, 240), mask.filter(ImageFilter.GaussianBlur(3 * frame.unit)), 1.0)
    frame.show(clip("coffee", t * RATE / 2, 50), 22, 0.0)
    for names, first, last in ((("one", "two"), 0.3, 3.3), (("three", "four"), 3.6, 9.9)):
        for index, name in enumerate(names):
            at = first + 0.25 * index
            frame.show(it[name], 0, 2.5 * (1 - ease(t, at, 0.8)), alpha=share(t, at, at + 0.6) * (1 - share(t, last, last + 0.3)))
    frame.show(it["name"], alpha=share(t, 0.9, 1.5))
    frame.show(it["price"], size=back(t, 4.6))
    return frame


# Verrani, who build fast cars

@lru_cache(maxsize=None)
def strega_things():
    silver = (232, 236, 242)
    return dict(
        maker=words(50, 4.0, "VERRANI", "wide", silver, high=3.2, space=2.6),
        name=words(50, 41.0, "STREGA", "wide", WHITE, high=9.4, space=1.2),
        line=words(50, 47.2, "NOT FOR EVERYONE", "medium", silver, high=3.0, space=1.5),
        first=words(65, 44.4, "SHE HEARD YOU LOOKING.", "wide", silver, high=2.9, space=0.5),
    )


@advert(12.0)
def strega(t):
    it = strega_things()
    frame = Frame(clip("strega", t * RATE).resize((4 * WIDE, 4 * TALL), Image.BICUBIC))
    # It is filmed in four shots, with a blink of black between them.
    for cut_ in STREGA_CUTS:
        frame.veil(BLACK, math.exp(-9 * abs(t - cut_)))
    frame.show(it["first"], alpha=between(t, 1.0, 2.9, 0.35), size=1 + 0.02 * t)
    last = STREGA_CUTS[-1]
    frame.shade(34, 50, BLACK, 0.0, 0.75 * share(t, last, last + 0.8))
    frame.show(it["maker"], alpha=share(t, last + 0.5, last + 1.1))
    frame.show(it["name"], alpha=share(t, last + 0.9, last + 1.4), size=1.06 - 0.06 * ease(t, last + 0.9, 1.6))
    frame.show(it["line"], alpha=share(t, last + 1.7, last + 2.3))
    frame.veil(BLACK, 1 - share(t, 0, 0.4))
    return frame


STREGA_CUTS = (3.0, 5.4, 7.8)


# RydeGo

ORANGE = (250, 108, 22)


@lru_cache(maxsize=None)
def ryde_things():
    ink = (40, 18, 6)

    def town(it, seed=3):
        dice, x = random.Random(seed), -2.0
        while x < 102:
            wide, high = dice.uniform(5, 11), dice.uniform(5, 17)
            it.box(x, 38 - high, x + wide, 40, darker(ORANGE, 0.16))
            if dice.random() < 0.4:
                it.shape([(x - 0.8, 38 - high), (x + wide + 0.8, 38 - high), (x + wide / 2, 33.5 - high)], darker(ORANGE, 0.16))
            x += wide + dice.uniform(0.4, 3)

    lines = ("Your bike.", "Your hours.", "Your rusos.")
    return dict(
        ink=ink,
        town=cut(town),
        lines=[cut(lambda it, text=text: it.text(5, 10.0, text, "black", WHITE, high=8.4, anchor="l")) for text in lines],
        name=cut(lambda it: (it.box(4.5, 4.4, 14.5, 14.4, WHITE, 2.6), it.text(9.5, 9.5, "R", "black", ORANGE, high=8.4), it.text(17.5, 9.6, "RydeGo", "black", WHITE, high=9.0, anchor="l"))),
        drive=cut(lambda it: it.text(5, 21.0, "Drive with us.", "heavy", ink, high=6.0, anchor="l")),
        go=cut(lambda it: it.pill(21, 30.0, "Get the app", "heavy", ink, WHITE, high=4.4, pad=3)),
    )


@advert(7.6)
def rydego(t):
    it = ryde_things()
    frame = Frame(ORANGE)
    frame.fade(lighter(ORANGE, 0.18), ORANGE)
    run = 26 * t
    for step in (-1, 0):
        frame.show(it["town"], step * 104 + (0.35 * run) % 104, 0)
    frame.box(0, 40, 100, 50, (66, 62, 66))
    frame.box(0, 40, 100, 40.7, (232, 226, 214))
    for index in range(-2, 7):
        x = index * 18 + (3.2 * run) % 18
        frame.shape([(x, 45.0), (x + 9, 45.0), (x + 8.5, 46.2), (x - 0.5, 46.2)], (240, 234, 220))
    # Air that rushes past.
    dice = random.Random(2)
    for index in range(12):
        x = (dice.uniform(0, 140) + 4.2 * run * dice.uniform(0.8, 1.2)) % 140 - 20
        y, long = dice.uniform(6, 38), dice.uniform(6, 16)
        frame.box(x, y, x + long, y + 0.35, lighter(ORANGE, 0.45))
    bounce = 0.35 * abs(math.sin(9 * t)) + 0.2 * math.sin(23 * t)
    frame.show(clip("lebah", int(t * RATE) % 75, 58), 22 + 60 * (1 - ease(t, 0.1, 1.0)), 2.6 - bounce, turn=1.6 * math.sin(2.1 * t))
    for index, line in enumerate(it["lines"]):
        at = 0.5 + 0.55 * index
        frame.show(line, -46 * (1 - back(t, at)) - 60 * share(t, 3.8, 4.05) ** 2, 9.0 * index)
    for name, at in (("name", 4.05), ("drive", 4.4), ("go", 4.8)):
        frame.show(it[name], size=back(t, at), alpha=share(t, at, at + 0.1))
    return frame


# Tirta Senja

@lru_cache(maxsize=None)
def senja_things():
    gold = (255, 226, 150)
    palm = (24, 10, 34)
    return dict(
        club=words(34, 7.4, "TIRTA SENJA", "wide", gold, high=3.6, space=1.4),
        one=words(34, 20.0, "Sunset", "pacifico", WHITE, high=15.5, shadow=(0.3, 0.7, 0.9, 0.5)),
        two=words(38, 33.0, "Sessions", "pacifico", (255, 206, 92), high=13.5, shadow=(0.3, 0.7, 0.9, 0.5)),
        when=cut(lambda it: it.pill(34, 44.2, "EVERY DAY FROM 16.00", "heavy", (250, 74, 92), WHITE, high=3.7, pad=2.6)),
        left=cut(lambda it: it.leaves([(-4, 3, 8), (-4, 1, 34), (-4, 6, -20), (-3, 0, 62)], palm, 32)),
        right=cut(lambda it: it.leaves([(104, 2, 172), (104, 0, 148), (104, 6, 200)], palm, 30)),
        drinks=cut(lambda it: it.product("cocktails", 80, 30.5, tall=35, ground=False)),
    )


@advert(9.2)
def senja(t):
    # The sky, the sun that goes down, and the sea below it.
    down = share(t, 0, 9.2)
    y, x = np.mgrid[0:160, 0:320].astype(np.float32)
    x, y = x / 3.2, y / 3.2
    sea = 33.0
    high = np.clip((sea - y) / sea, 0, 1)[..., None]
    low, middle, top = (np.array(it, np.float32) / 255 for it in ((255, 156, 62), (236, 66, 104), (72, 30, 116)))
    sky = np.where(high < 0.45, low + (middle - low) * high / 0.45, middle + (top - middle) * (high - 0.45) / 0.55)
    sx, sy = 60.0, 17.0 + 13.0 * down
    far = np.hypot(x - sx, y - sy)
    sky += np.exp(-np.maximum(far - 6, 0) / 9)[..., None] * np.array((0.42, 0.24, 0.04))
    disc = np.clip((6.4 - far) * 1.6, 0, 1)[..., None]
    sky = sky * (1 - disc) + np.array((1.0, 0.93, 0.62)) * disc
    deep = np.clip((y - sea) / (50 - sea), 0, 1)[..., None]
    water = np.array((0.62, 0.20, 0.30)) * (1 - deep) + np.array((0.13, 0.05, 0.22)) * deep
    near = 1 + 9 * deep[..., 0]
    waves = np.sin(y * 9 / near + 2.6 * t + 0.6 * np.sin(x * 0.7 / near + t)) + 0.7 * np.sin(x * 1.9 / near - 2.1 * t + y * 5 / near)
    path = np.exp(-((x - sx) / (3.2 + 11 * deep[..., 0])) ** 2)
    water += (np.clip(waves - 0.25, 0, 2) * path)[..., None] * np.array((1.0, 0.66, 0.30)) * 0.8
    water += np.clip(waves - 1.2, 0, 1)[..., None] * 0.10
    frame = Frame(lights(np.where((y < sea)[..., None], sky, water)))
    it = senja_things()
    frame.show(it["left"], turn=1.6 * math.sin(1.1 * t), dx=-0.5)
    frame.show(it["right"], turn=1.4 * math.sin(1.1 * t + 1.2), dx=0.5)
    frame.show(it["drinks"], 40 * (1 - ease(t, 2.6, 0.9)), turn=1.2 * math.sin(1.7 * t))
    frame.show(it["club"], alpha=share(t, 0.5, 1.1))
    for name, at in (("one", 1.0), ("two", 1.5)):
        frame.show(it[name], -8 * (1 - ease(t, at, 0.7)), alpha=share(t, at, at + 0.4))
    frame.show(it["when"], size=back(t, 3.6))
    return frame


# Merak

@lru_cache(maxsize=None)
def merak_things():
    gold = (255, 214, 120)
    return dict(
        name=words(50, 25.5, "MERAK", "wide", (255, 236, 190), high=12.4, space=2.6, glow=((0, 210, 170), 2.4)),
        where=words(50, 37.0, "CANGGALA", "medium", gold, high=4.2, space=2.6),
        doors=words(50, 44.4, "DOORS 21.00", "heavy", WHITE, high=4.6, space=0.8),
    )


@advert(8.2)
def merak(t):
    # The feathers of a peacock around the middle, each with its eye. They open, and beat.
    y, x = np.mgrid[0:160, 0:320].astype(np.float32)
    x, y = (x - 160) / 80, (y - 172) / 80
    far, angle = np.hypot(x, y), np.arctan2(y, x)
    hit = beat(t, 124, 4.0)
    picture_ = np.zeros((160, 320, 3), np.float32)
    opened = 0.25 + 0.75 * ease(t, 0.0, 1.6)
    for row in range(5):
        ring = (0.62 + 0.36 * row) * (0.55 + 0.45 * opened) * (1 + 0.025 * hit)
        count = 16 + 7 * row
        turn = 0.10 * math.sin(0.8 * t + row) + row * 0.5
        cell = (angle / math.tau * count + turn) % 1.0 - 0.5
        across, along = cell * math.tau / count * ring * 1.0, far - ring
        eye = np.hypot(across * 1.15, along * 0.82)
        glow = 0.75 + 0.25 * math.sin(6 * t - 1.4 * row) + 0.6 * hit
        for reach, colour in ((0.150, (0.02, 0.36, 0.22)), (0.118, (0.72, 0.55, 0.10)), (0.092, (0.0, 0.62, 0.62)), (0.058, (0.05, 0.10, 0.62)), (0.026, (0.55, 0.95, 1.0))):
            inside = np.clip((reach - eye) * 60, 0, 1)[..., None]
            picture_ = picture_ * (1 - inside) + np.array(colour, np.float32) * glow * inside
        stem = np.exp(-(across / 0.010) ** 2) * (along < -0.1) * (along > -0.55)
        picture_ += stem[..., None] * np.array((0.0, 0.42, 0.26)) * 0.8
    # Beams that sweep over them.
    for index in range(4):
        way = -math.pi / 2 + 0.9 * math.sin(0.9 * t + 1.7 * index)
        beam = np.exp(-((np.angle(np.exp(1j * (angle - way)))) / 0.05) ** 2) * np.clip(1.6 - 0.45 * far, 0, 1)
        picture_ += beam[..., None] * np.array(((0.1, 0.9, 0.7), (0.9, 0.3, 0.8))[index % 2]) * (0.25 + 0.35 * hit)
    # Darker where the words stand.
    dim = share(t, 1.4, 2.0) * np.exp(-(((np.mgrid[0:160, 0:320][0] - 104) / 52.0) ** 2))[..., None]
    picture_ *= 1 - 0.80 * dim
    frame, it = Frame(lights(picture_)), merak_things()
    size = 1 + 0.03 * hit
    frame.show(it["name"], size=size * (1.5 - 0.5 * ease(t, 1.5, 0.5)), alpha=share(t, 1.5, 1.8))
    frame.show(it["where"], alpha=share(t, 2.4, 2.8))
    frame.show(it["doors"], alpha=share(t, 3.0, 3.3) * (0.55 + 0.45 * max(hit, math.sin(4 * t) > -0.6)))
    return frame


# La Selva

@lru_cache(maxsize=None)
def selva_things():
    pink = (255, 60, 150)
    return dict(
        name=cut(lambda it: it.neon(69, 17.5, "La Selva", "pacifico", pink, high=17.5, most=56)),
        off=words(69, 17.5, "La Selva", "pacifico", (84, 24, 52), high=17.5, most=56),
        night=words(69, 33.0, "SALSA NIGHT", "bebas", (255, 216, 130), wide=48),
        when=cut(lambda it: it.pill(69, 43.0, "THURSDAYS, TWO COCKTAILS, ONE PRICE", "heavy", (255, 216, 130), (70, 14, 34), high=2.7, pad=2.2, most=48)),
        leaves=cut(lambda it: it.leaves([(-3, 52, -62), (-4, 44, -20), (6, 54, -82), (103, 54, 236), (104, 46, 200), (94, 55, 262)], (8, 42, 26), 27)),
    )


@advert(8.0)
def selva(t):
    it, shots = selva_things(), ("dancing", "disco", "friends", "crowd")
    long = 0.97
    which = min(int(t / long), 99)
    within = t / long - which
    # The dance floor, cut to the music, while the ball turns in front of it.
    frame = Frame((20, 4, 14))
    frame.drift(picture(shots[which % len(shots)]), 1.10 + 0.10 * within, 0.35 + 0.3 * ((which * 0.37) % 1), 0.45)
    frame.sharpen(bright=0.62 + 0.25 * math.exp(-7 * within), colour=1.25)
    frame.veil((60, 4, 48), 0.26)
    frame.shade(0, 50, (18, 2, 16), 0.25, 0.70)
    ramp_ = Image.fromarray((np.clip((np.arange(4 * WIDE) / (4 * WIDE) - 0.30) * 2.6, 0, 0.72)[None, :].repeat(4 * TALL, 0) * 255).astype(np.uint8))
    frame.lay((20, 3, 18), ramp_)
    mask, pen = frame.layer()
    dice = random.Random(8)
    for index in range(46):
        # What the ball throws at the walls.
        a, r = dice.uniform(0, math.tau) + 0.45 * t, dice.uniform(20, 78)
        x, y = 21 + r * math.cos(a), 20 + 0.62 * r * math.sin(a)
        pen.ellipse(frame.px(x - 1.0, y - 0.7, x + 1.0, y + 0.7), fill=int(150 * (0.5 + 0.5 * math.sin(5 * t + index))))
    frame.lay((255, 206, 236), mask.filter(ImageFilter.GaussianBlur(0.4 * frame.unit)), 0.8)
    frame.show(clip("disco", int(t * RATE) % 75, 44), -29, -4)
    frame.show(it["leaves"], turn=0.6 * math.sin(1.3 * t))
    lit = t > 0.7 and not (0.82 < t < 0.92 or 1.05 < t < 1.22 or 1.36 < t < 1.42)
    frame.show(it["name" if lit else "off"], alpha=share(t, 0.3, 0.5))
    frame.show(it["night"], 0, 6 * (1 - ease(t, 2.0, 0.6)), alpha=share(t, 2.0, 2.4))
    frame.show(it["when"], size=back(t, 3.0))
    return frame


# nusa sim

@lru_cache(maxsize=None)
def sim_things():
    lime = (214, 255, 62)
    return dict(
        name=cut(lambda it: (it.ball(7.6, 7.6, 2.6, lime), it.ball(7.6, 7.6, 1.2, (40, 16, 140)), it.text(12, 7.8, "nusa sim", "black", WHITE, high=6.4, anchor="l"))),
        unit=words(43.5, 26.2, "GB", "black", lime, high=10.5, anchor="l"),
        days=words(5, 36.6, "30 days, the whole island", "heavy", WHITE, wide=52, anchor="l"),
        price=cut(lambda it: it.pill(17.5, 44.4, "90K", "black", lime, (40, 16, 140), high=6.4, pad=4)),
        phone=cut(lambda it: it.product("phone", 81.5, 26, tall=42, ground=False)),
    )


@lru_cache(maxsize=None)
def digits(number):
    return words(42, 24.0, str(number), "black", WHITE, high=20, anchor="r")


@advert(6.4)
def nusasim(t):
    it = sim_things()
    frame = Frame((58, 20, 170))
    frame.fade((38, 92, 244), (120, 22, 190), turn=True)
    for index in range(7):
        r = (index * 9 + 11 * t) % 63
        frame.ball(81.5, 25, r, None, lighter((92, 60, 230), 0.10 + 0.35 * (1 - r / 63)), 0.7)
    frame.show(it["name"], -30 * (1 - ease(t, 0.1, 0.6)))
    frame.show(it["phone"], 0, 60 * (1 - back(t, 0.3, 0.7)) + 0.8 * math.sin(2.2 * t), turn=2.5 * math.sin(1.4 * t))
    count = round(100 * ease(t, 0.7, 1.7))
    frame.show(digits(count), alpha=share(t, 0.6, 0.8), size=1 + 0.18 * between(t, 2.35, 2.75, 0.12))
    frame.show(it["unit"], alpha=share(t, 0.6, 0.8))
    frame.show(it["days"], 0, 5 * (1 - ease(t, 2.7, 0.5)), alpha=share(t, 2.7, 3.0))
    frame.show(it["price"], size=back(t, 3.3) * (1 + 0.04 * beat(t, 110)))
    return frame


# Sawah Estate

@lru_cache(maxsize=None)
def sawah_things():
    ink, gold = (44, 50, 40), (158, 122, 62)
    end = Frame((244, 239, 226))
    end.line([(41, 33.4), (59, 33.4)], gold, 0.25)
    return dict(
        end=end.image,
        wake=words(50, 25, "Wake up here.", "italic", WHITE, high=11.5, shadow=(0.2, 0.5, 1.4, 0.5)),
        name=words(50, 19.0, "Sawah Estate", "didone", ink, high=11.5),
        where=words(50, 28.4, "VILLAS IN UMBARA", "medium", gold, high=3.6, space=1.4),
        price=words(50, 39.6, "from 1.9 billion rusos", "italic", ink, high=5.0),
    )


@advert(10.4)
def sawah(t):
    it, frame = sawah_things(), Frame()
    # Three slow shots that melt into each other, and a quiet card.
    for name, start, zoom, across in (("rice", 0.0, 0.10, (0.30, 0.62)), ("waterfall", 2.6, 0.14, (0.5, 0.5)), ("volcano", 5.0, 0.12, (0.62, 0.36))):
        if t >= start:
            along = share(t, start, start + 4.0)
            frame.drift(picture(name), 1.08 + zoom * along, across[0] + (across[1] - across[0]) * along, 0.42 + 0.12 * along, smooth(share(t, start, start + 0.8)) if start else 1.0)
    frame.sharpen(bright=1.02, colour=1.18, contrast=1.06)
    frame.shade(14, 50, (20, 26, 18), 0.0, 0.42)
    frame.show(it["wake"], alpha=between(t, 0.9, 7.0, 0.7), size=1 + 0.012 * t)
    shown = smooth(share(t, 7.2, 8.0))
    if shown:
        frame.image = Image.blend(frame.image, it["end"], shown)
        for name, at in (("name", 7.7), ("where", 8.1), ("price", 8.5)):
            frame.show(it[name], alpha=share(t, at, at + 0.5))
    return frame


# Ombak Baru

@lru_cache(maxsize=None)
def surf_things():
    navy = (8, 48, 92)
    return dict(
        name=words(50, 5.2, "OMBAK BARU SURF SCHOOL", "heavy", navy, high=3.7, space=0.5),
        up=words(32, 16.5, "STAND UP", "brush", WHITE, wide=52, edge=navy, thick=0.7, turn=3),
        day=words(33, 28.6, "ON DAY ONE", "brush", (255, 222, 40), wide=52, edge=navy, thick=0.7, turn=3),
        boards=cut(lambda it: it.product("surfboards", 82, 26, tall=40, ground=False)),
        price=cut(lambda it: it.price(57, 37.6, 7.8, "350K", "lesson one", fill=(255, 84, 54), ink=WHITE, turn=8)),
        where=cut(lambda it: it.address(44.0, "Kutara beach, boards included", navy, WHITE, high=6.0, text=3.5)),
    )


@advert(7.2)
def surf(t):
    it, frame = surf_things(), Frame()
    frame.fade((106, 214, 236), (214, 246, 240), 0, 30)
    frame.glow(14, 8, 26, (255, 246, 190), 0.9)
    frame.ball(14, 8, 5.4, (255, 240, 140))
    layers = ((25, 2.4, 1.6, (58, 188, 206), 0.24), (30, 2.8, 1.3, (24, 158, 190), -0.32), (35.5, 3.0, 1.1, (10, 122, 168), 0.42), (41, 2.6, 0.9, (8, 92, 142), -0.55))
    for index, (y, high, waves, colour, speed) in enumerate(layers):
        shift = speed * t + 0.21 * index
        lift = 0.8 * math.sin(1.5 * t + index)
        frame.wavy(y + lift - 0.9, high, waves, lighter(colour, 0.75), shift=shift)
        frame.wavy(y + lift, high, waves, colour, shift=shift)
        if index == 1:
            frame.show(it["boards"], 30 * (1 - back(t, 0.2, 0.8)), 1.6 * math.sin(1.5 * t + 1), turn=4 * math.sin(1.5 * t))
    frame.show(it["name"], 0, -8 * (1 - ease(t, 0.2, 0.5)))
    for name, at in (("up", 0.7), ("day", 1.15)):
        frame.show(it[name], 0, 0.7 * math.sin(1.5 * t + 0.8), size=back(t, at), turn=2 * math.sin(1.5 * t))
    frame.show(it["price"], size=back(t, 2.4), turn=6 * math.sin(2.4 * t))
    frame.show(it["where"], 0, 7 * (1 - ease(t, 3.0, 0.4)))
    return frame


# 60second

@lru_cache(maxsize=None)
def second_things():
    red = (232, 16, 28)
    return dict(
        red=red,
        name=cut(lambda it: (it.text(50, 20, "60second", "black", WHITE, wide=78), it.box(11, 32.0, 89, 33.2, red))),
        line=words(50, 40.5, "DRESSED IN A MINUTE", "heavy", WHITE, wide=62),
        new=words(50, 25, "NEW", "anton", WHITE, high=46),
        drop=words(50, 25, "DROP", "anton", BLACK, high=46),
        today=words(50, 25, "TODAY", "anton", red, high=42),
        colon=words(50, 24, ":", "anton", WHITE, high=30),
    )


@lru_cache(maxsize=None)
def clock(text, dark):
    return words(50, 25, text, "anton", BLACK if dark else WHITE, high=44)


@advert(6.0)
def sixty(t):
    it = second_things()
    if t < 2.2:
        # Counts down from sixty, faster and faster.
        left = 60 * (1 - share(t, 0, 2.2)) ** 1.4
        flip = int(t * 6) % 2 == 1
        frame = Frame(it["red"] if flip else BLACK)
        frame.box(0, 47.5, 100 * share(t, 0, 2.2), 50, WHITE)
        frame.show(clock(f"{left:04.1f}", flip), size=1 + 0.10 * math.exp(-9 * ((t * 6) % 1)))
        return frame
    if t < 3.7:
        name, back_ = (("new", it["red"]), ("drop", WHITE), ("today", BLACK))[min(int((t - 2.2) / 0.5), 2)]
        frame = Frame(back_)
        within = (t - 2.2) % 0.5
        frame.show(it[name], size=1 + 0.9 * math.exp(-16 * within) + 0.08 * within)
        return frame
    frame = Frame(BLACK)
    frame.glow(50, 25, 46, it["red"], 0.30 + 0.25 * beat(t, 120))
    frame.show(it["name"], size=1.5 - 0.5 * ease(t, 3.7, 0.3))
    frame.show(it["line"], alpha=share(t, 4.2, 4.4))
    frame.veil(WHITE, math.exp(-12 * (t - 3.7)))
    return frame


# Whoever owns the screens looks for somebody who rents them

@lru_cache(maxsize=None)
def vacant_things():
    bars = Frame()
    colours = ((235, 235, 235), (235, 225, 20), (20, 220, 225), (30, 215, 40), (225, 30, 215), (225, 25, 30), (25, 40, 225))
    for index, colour in enumerate(colours):
        bars.box(100 / 7 * index, 0, 100 / 7 * (index + 1) + 0.2, 37, colour)
        bars.box(100 / 7 * index, 37, 100 / 7 * (index + 1) + 0.2, 41, colours[6 - index] if index % 2 == 0 else BLACK)
    bars.fade((0, 0, 0), (255, 255, 255), 41, 50, turn=True)
    return dict(
        bars=bars.image,
        here=cut(lambda it: (it.text(50, 15.4, "YOUR ADVERT", "anton", WHITE, wide=76), it.text(50, 34.0, "HERE", "anton", (255, 214, 20), wide=44))),
    )


@advert(5.4)
def vacant(t):
    it = vacant_things()
    frame = Frame(it["bars"])
    if t > 0.9:
        # A black shutter closes over the bars.
        closed = 25 * ease(t, 0.9, 0.35)
        frame.box(0, 0, 100, closed, BLACK)
        frame.box(0, 50 - closed, 100, 50, BLACK)
        hue = np.array([0.5 + 0.5 * math.cos(1.6 * t + it_) for it_ in (0, 2.1, 4.2)]) * 200
        frame.glow(50, 25, 52, tuple(int(it_) for it_ in hue), 0.42 * share(t, 1.2, 1.8))
        frame.show(it["here"], size=back(t, 1.3) * (1 + 0.015 * math.sin(4 * t)), alpha=share(t, 1.3, 1.4))
        run = (44 * t) % 300
        for index in range(26):
            # Little lights that run around the edge.
            at = (run + index * 300 / 26) % 300
            x, y = (at, 1.2) if at < 100 else (98.8, at - 100) if at < 150 else (250 - at, 48.8) if at < 250 else (1.2, 300 - at)
            frame.ball(x, y, 0.75, (255, 214, 20))
    return frame
