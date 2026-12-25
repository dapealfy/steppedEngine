#!/usr/bin/env python3
"""Draws the film that runs on the big screen of the club: a couple who dance salsa in front
of a hill full of houses, as shadows. They move as two people did whom Carnegie Mellon
University recorded (scripts/fetch-moves.py brings them along).

    python3 scripts/club/film.py [PICTURE.png]

It writes assets/town/club/film.jpg: 24 pictures in rows of four, which last four beats of
the music and then start over. With a picture it draws all of them large. The posters in
drawings.py show the same two."""

import functools
import math
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "character"))
sys.dont_write_bytecode = True

from recordings import Recording  # noqa: E402

MOVES = ROOT / "assets" / "downloads" / "moves"
OUT = ROOT / "assets" / "town" / "club" / "film.jpg"
# Columns and rows of the sheet, and the size of one of its pictures.
SHEET, SIZE = (4, 6), (256, 1024 // 6)
COUNT = SHEET[0] * SHEET[1]
# Who dances, from which second on and for how long. They end where they began.
WHO, START, LONG = ("60_08", "61_08"), 20.40, 2.20
FINE = 4
JOINTS = ["Hips", "LowerBack", "Spine1", "Neck", "Head"] + [side + it for side in ("Left", "Right") for it in ("UpLeg", "Leg", "Foot", "ToeBase", "Arm", "ForeArm", "Hand", "FingerBase")]
INK, DRESS, SKIN, BAND = (26, 20, 20), (150, 22, 26), (40, 28, 26), (214, 60, 44)


def dance():
    """Where the joints of both are in every picture, on a stage whose middle is at 0."""
    out = []
    for name in WHO:
        r = Recording(MOVES, name)
        lead = COUNT // 3

        def at(k):
            moment = (START + k * LONG / COUNT) * r.rate
            first = int(moment)
            share = moment - first
            return np.stack([r.at(j)[first] * (1 - share) + r.at(j)[first + 1] * share for j in JOINTS])

        frames = [at(k) for k in range(COUNT)]
        for k in range(lead):
            # What came before the beginning comes before the end, too.
            s = (k + 1) / (lead + 1)
            s = s * s * (3 - 2 * s)
            frames[COUNT - lead + k] = frames[COUNT - lead + k] * (1 - s) + at(k - lead) * s
        out.append(np.stack(frames))
    out = np.stack(out)  # who, picture, joint, axis
    feet = [JOINTS.index(side + "ToeBase") for side in ("Left", "Right")]
    out[..., 1] -= np.quantile(out[:, :, feet, 1], 0.1)
    out -= out[:, :, 0].mean((0, 1)) * (1, 0, 1)
    line = (out[1, :, 0] - out[0, :, 0]).mean(0)
    turn = math.atan2(line[2], line[0]) + 0.22
    c, s = math.cos(turn), math.sin(turn)
    x, z = out[..., 0] * c + out[..., 2] * s, -out[..., 0] * s + out[..., 2] * c
    return np.stack([x, out[..., 1], z], -1)


@functools.lru_cache(None)
def danced():
    """The dance, and how both of them swing in every picture: how fast they go to the
    side, how fast they turn, how far the film is, and on which side the other one is."""
    moves = dance()
    hips = moves[:, :, 0]
    speed = (np.roll(hips, -1, 1) - np.roll(hips, 1, 1)) * COUNT / LONG / 2
    across = moves[:, :, JOINTS.index("LeftUpLeg")] - moves[:, :, JOINTS.index("RightUpLeg")]
    spin = np.gradient(np.unwrap(np.arctan2(across[..., 2], across[..., 0]), axis=1), LONG / COUNT, axis=1)

    def swings(who, k):
        return speed[who, k - 2, 0], spin[who, k - 2] / 4.0, 2 * math.pi * k / COUNT, np.sign(hips[1 - who, k, 0] - hips[who, k, 0])

    return moves, [[swings(who, k) for k in range(COUNT)] for who in (0, 1)]


class Shadow:
    """Somebody as a shadow: round limbs between joints, seen from the front of the stage.
    `scale` is how many pixels a metre has, and `way` is -1 for a mirrored one."""

    def __init__(self, pen, scale, middle, floor, way=1):
        self.pen, self.scale, self.middle, self.floor, self.way = pen, scale, middle, floor, way

    def on(self, p):
        return np.array([self.middle + self.way * p[0] * self.scale, self.floor - p[1] * self.scale])

    def limb(self, a, b, thick, thin, tone):
        a, b = self.on(a), self.on(b)
        r, q = thick * self.scale, thin * self.scale
        way = b - a
        away = np.linalg.norm(way)
        for at, it in ((a, r), (b, q)):
            self.pen.ellipse([*(at - it), *(at + it)], fill=tone)
        if away > 1e-6:
            across = np.array([-way[1], way[0]]) / away
            self.pen.polygon([tuple(it) for it in (a + across * r, b + across * q, b - across * q, a - across * r)], fill=tone)

    def shape(self, points, tone):
        self.pen.polygon([tuple(self.on(it)) for it in points], fill=tone)


def person(shadow, joints, woman, swings, tone):
    j = {name: joints[k] for k, name in enumerate(JOINTS)}
    slim = 0.86 if woman else 1.0
    up = lambda a, b, s: a + (b - a) * s
    chest = 0.5 * (j["LeftArm"] + j["RightArm"])
    for side in ("Left", "Right"):
        hip, knee, ankle, toe = (j[side + it] for it in ("UpLeg", "Leg", "Foot", "ToeBase"))
        shadow.limb(hip, knee, 0.088 * slim, 0.056 * slim, tone["legs"])
        shadow.limb(knee, up(knee, ankle, 0.35), 0.054 * slim, 0.056 * slim, tone["legs"])
        shadow.limb(up(knee, ankle, 0.35), ankle, 0.056 * slim, 0.034 * slim, tone["legs"])
        way = toe - ankle
        long = np.array([way[0], 0.0, way[2]])
        long = long / max(np.linalg.norm(long), 1e-6)
        sole = np.array([0, 0.012, 0])
        heel = ankle * (1, 0, 1) + np.array([0, max(ankle[1] - (0.10 if woman else 0.075), 0.03), 0]) - long * 0.045
        shadow.limb(ankle, up(ankle, toe, 0.75), 0.036 * slim, 0.030, tone["shoes"])
        shadow.limb(up(ankle, toe, 0.6), toe + long * 0.055 + sole, 0.030, 0.022, tone["shoes"])
        shadow.limb(heel, up(ankle, toe, 0.5) - (0, 0.012, 0), 0.030 if not woman else 0.020, 0.026, tone["shoes"])
        if woman:
            shadow.limb(heel, heel - (0, 0.055, 0), 0.014, 0.008, tone["shoes"])
    hips, waist = j["Hips"], up(j["LowerBack"], j["Spine1"], 0.45)
    left, right = j["LeftUpLeg"], j["RightUpLeg"]
    shadow.limb(left, right, 0.105, 0.105, tone["legs"] if not woman else tone["body"])
    shadow.limb(hips, waist, 0.125 if woman else 0.130, 0.092 if woman else 0.118, tone["body"])
    shadow.limb(waist, up(waist, chest, 0.75), 0.092 if woman else 0.118, 0.112 if woman else 0.138, tone["body"])
    for side in ("Left", "Right"):
        shoulder = j[side + "Arm"]
        shadow.limb(up(waist, chest, 0.72), up(chest, shoulder, 0.80) - (0, 0.03, 0), 0.105 if woman else 0.125, 0.058 if woman else 0.070, tone["body"])
    if woman:
        # A wide skirt that lags behind her hips and flies when she turns.
        knees = 0.5 * (j["LeftLeg"] + j["RightLeg"])
        spread = abs(j["LeftLeg"][0] - j["RightLeg"][0])
        wide = 0.21 + 0.55 * spread + 0.10 * min(abs(swings[1]), 2.0)
        low = np.array([knees[0] - 0.09 * np.clip(swings[0], -2, 2), knees[1] + 0.02 + 0.05 * min(abs(swings[1]), 2.0), 0])
        top = up(hips, waist, 0.75)
        rim = [low + ((wide * math.cos(a)), 0.055 * math.sin(a) - 0.012 * math.cos(5 * a + swings[2]), 0) for a in np.linspace(math.pi, 2 * math.pi, 25)]
        shadow.shape([top + (-0.088, 0, 0), hips + (-0.150, 0.01, 0), *rim, hips + (0.150, 0.01, 0), top + (0.088, 0, 0)], tone["body"])
    for side in ("Left", "Right"):
        shoulder, elbow, wrist, fingers = (j[side + it] for it in ("Arm", "ForeArm", "Hand", "FingerBase"))
        sleeve = tone["skin"] if woman else tone["body"]
        shadow.limb(shoulder, elbow, 0.054 * slim, 0.042 * slim, sleeve)
        shadow.limb(elbow, wrist, 0.041 * slim, 0.027 * slim, tone["skin"])
        way = fingers - wrist
        shadow.limb(wrist, wrist + way / max(np.linalg.norm(way), 1e-6) * 0.115, 0.029, 0.018, tone["skin"])
    head = j["Head"] + (j["Head"] - j["Neck"]) * 0.22 + (0, 0.055, 0)
    shadow.limb(j["Neck"] - (0, 0.03, 0), head - (0, 0.04, 0), 0.050 * slim, 0.046 * slim, tone["skin"])
    shadow.limb(head + (0, 0.035, 0), head - (0, 0.030, 0), 0.092, 0.075, tone["skin"])
    if woman:
        # Her hair in a knot, with a flower, and a long tail.
        away = -0.085 * np.sign(swings[3])
        shadow.limb(head + (0, 0.050, 0), head + (away * 0.4, 0.02, 0), 0.098, 0.090, tone["shoes"])
        shadow.limb(head + (away * 1.3, 0.05, 0), head + (away * 1.9 - 0.05 * swings[0], -0.16, 0), 0.052, 0.020, tone["shoes"])
        shadow.limb(head + (away * 0.9, 0.12, 0), head + (away * 0.9, 0.12, 0), 0.030, 0.030, tone["body"])
    else:
        # A hat with a red band, whose brim points where he looks.
        to = np.sign(swings[3])
        rim = [(-0.150, 0.085), (-0.105, 0.062), (0.110, 0.052), (0.205, 0.030)]
        for a, b in zip(rim, rim[1:]):
            shadow.limb(head + (a[0] * to, a[1], 0), head + (b[0] * to, b[1], 0), 0.013, 0.013, tone["shoes"])
        crown = [(-0.108, 0.060), (-0.098, 0.165), (-0.040, 0.182), (0.010, 0.166), (0.060, 0.176), (0.092, 0.140), (0.108, 0.056)]
        shadow.shape([head + (x * to, y, 0) for x, y in crown], tone["shoes"])
        shadow.shape([head + (x * to, y, 0) for x, y in ((-0.106, 0.070), (-0.103, 0.100), (0.100, 0.092), (0.106, 0.064))], tone["band"])


def scenery():
    """An evening: the sun behind a hill on which house stands above house, and palms."""
    wide, high = SIZE[0] * FINE, SIZE[1] * FINE
    y = np.linspace(0, 1, high)[:, None]
    stops = [0.0, 0.45, 0.78, 1.0]
    sky = np.stack([np.interp(y, stops, it) for it in ((196, 240, 252, 252), (150, 186, 214, 210), (104, 116, 150, 150))], -1)
    picture = np.broadcast_to(sky, (high, wide, 3)).copy()
    xx, yy = np.mgrid[0:wide, 0:high].transpose(0, 2, 1) / high
    far = np.hypot(xx - 0.80, yy - 0.44)
    glow = np.exp(-((far / 0.42) ** 2))[..., None]
    picture = picture + (np.array((255, 240, 196)) - picture) * 0.75 * glow
    disc = np.clip((0.30 - far) * high / 3, 0, 1)[..., None]
    picture = picture + (np.array((255, 246, 214)) - picture) * disc
    image = Image.fromarray(np.clip(picture, 0, 255).astype(np.uint8))
    pen = ImageDraw.Draw(image)
    dice = np.random.default_rng(12)
    # The hill, and its houses from the top to the foot.
    ridge = lambda x: 0.60 - 0.36 * math.exp(-(((x - 0.12) / 0.34) ** 2)) - 0.10 * math.exp(-(((x - 1.52) / 0.20) ** 2)) + 0.012 * math.sin(x * 31)
    pen.polygon([(0, high)] + [(x, ridge(x / high) * high) for x in range(0, wide + 8, 8)] + [(wide, high)], fill=(168, 104, 84))
    rows = sorted(((dice.uniform(0, wide / high), dice.uniform(0, 1)) for _ in range(330)), key=lambda it: it[1])
    for x, down in rows:
        top = ridge(x) + 0.015 + down * (0.86 - ridge(x))
        w, h = dice.uniform(0.030, 0.062), dice.uniform(0.028, 0.055)
        shade = dice.uniform(0.80, 1.12) * (1.0 - 0.30 * down)
        tone = tuple(int(min(255, it * shade)) for it in ((176, 112, 88), (158, 96, 82), (188, 126, 92), (146, 92, 88))[dice.integers(4)])
        box = [x * high, top * high, (x + w) * high, (top + h) * high]
        pen.rectangle(box, fill=tone)
        pen.rectangle([box[0] - 2, box[1] - 3, box[2] + 2, box[1] + 1], fill=tuple(int(it * 0.72) for it in tone))
        for k in range(dice.integers(1, 3)):
            lit = dice.random() < 0.45
            a = box[0] + (0.20 + 0.42 * k) * (box[2] - box[0])
            pen.rectangle([a, box[1] + 0.35 * (box[3] - box[1]), a + 5, box[1] + 0.35 * (box[3] - box[1]) + 6], fill=(255, 226, 150) if lit else tuple(int(it * 0.62) for it in tone))
    image = image.filter(ImageFilter.GaussianBlur(1.6))
    pen = ImageDraw.Draw(image)
    # Boards that they dance on, and palms at both sides.
    pen.rectangle([0, 0.875 * high, wide, high], fill=(58, 36, 34))
    pen.rectangle([0, 0.875 * high, wide, 0.875 * high + 3], fill=(120, 74, 58))
    for x, size, lean in ((0.10, 0.66, 0.06), (1.42, 0.60, -0.14)):
        palm(pen, x * high, 0.88 * high, size * high, lean)
    return image


def palm(pen, x, y, size, lean):
    top = np.array([x + lean * size, y - size])
    trunk = [((1 - t) * x + t * top[0] - 0.5 * lean * size * t * (1 - t), y - size * t) for t in np.linspace(0, 1, 14)]
    for k, (a, b) in enumerate(zip(trunk, trunk[1:])):
        pen.line([a, b], fill=INK, width=int(size * (0.034 - 0.0011 * k)))
    for k in range(11):
        a = -math.pi / 2 + (k - 5) * 0.46
        long = size * (0.40 + 0.04 * math.sin(k * 2.3))
        spine = [top + long * np.array([t * math.cos(a), t * math.sin(a) + 0.80 * t * t]) for t in np.linspace(0, 1, 26)]
        pen.line([tuple(it) for it in spine], fill=INK, width=max(2, int(size * 0.009)))
        for i in range(2, 26):
            t = i / 25
            way = spine[i] - spine[i - 1]
            way = way / np.linalg.norm(way)
            out = size * 0.115 * math.sin(math.pi * min(1.0, 0.12 + 0.86 * t)) ** 0.7
            for side in (-1, 1):
                across = np.array([-way[1], way[0]]) * side
                tip = spine[i] + (0.62 * across + 0.55 * way) * out + (0, 0.35 * out)
                pen.polygon([tuple(spine[i] - way * size * 0.006), tuple(tip), tuple(spine[i] + way * size * 0.006)], fill=INK)


def pictures():
    """All pictures of the film."""
    moves, swings = danced()
    behind = scenery()
    wide, high = behind.size
    out = []
    for k in range(COUNT):
        image = behind.copy()
        # Whoever is further away comes first, and a thin light edge keeps them apart.
        for who in sorted((0, 1), key=lambda it: moves[it, k, 0, 2]):
            woman = who == 1
            tone = dict(legs=SKIN if woman else INK, shoes=INK, body=DRESS if woman else INK, skin=SKIN, band=BAND)
            layer = Image.new("RGB", image.size, (0, 0, 0))
            mask = Image.new("L", image.size, 0)
            place = (0.435 * high, 0.505 * wide, 0.925 * high)
            person(Shadow(ImageDraw.Draw(layer), *place), moves[who, k], woman, swings[who][k], tone)
            person(Shadow(ImageDraw.Draw(mask), *place), moves[who, k], woman, swings[who][k], dict.fromkeys(tone, 255))
            edge = mask.filter(ImageFilter.MaxFilter(5))
            image.paste((236, 176, 120), (0, 0), edge)
            image.paste(layer, (0, 0), mask)
        out.append(image.resize(SIZE, Image.LANCZOS))
    return out


def main():
    film = pictures()
    sheet = Image.new("RGB", (SHEET[0] * SIZE[0], 1024), (0, 0, 0))
    for k, it in enumerate(film):
        sheet.paste(it.resize((SIZE[0], 1024 * (k // 4 + 1) // 6 - 1024 * (k // 4) // 6), Image.LANCZOS), (k % 4 * SIZE[0], 1024 * (k // 4) // 6))
    sheet.save(OUT, quality=93)
    print(f"{OUT.relative_to(ROOT)}: {OUT.stat().st_size / 1000:.0f} kB")
    if len(sys.argv) > 1:
        large = Image.new("RGB", (6 * 330, 4 * 220))
        for k, it in enumerate(film):
            large.paste(it.resize((328, 218), Image.LANCZOS), (k % 6 * 330, k // 6 * 220))
        large.save(sys.argv[1])


if __name__ == "__main__":
    main()
