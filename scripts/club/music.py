#!/usr/bin/env python3
"""Makes the music of the night club: Latin house, 96 bars at 120 beats a minute. Every
instrument is calculated here, so nobody else has rights in it. Its end runs into its
beginning, because all tracks go round in a circle. Run it from anywhere:

    python3 scripts/club/music.py [PICTURE.png]

It writes assets/downloads/club/music.wav, which prepare-assets then puts into the library,
and with a name behind it also a picture of all frequencies to look at."""

import sys
import wave
from pathlib import Path

import numpy as np

RATE = 44_100
BEAT = RATE // 2
STEP = BEAT / 4
BAR = 4 * BEAT
BARS = 96
N = BARS * BAR
OUT = Path(__file__).resolve().parents[2] / "assets" / "downloads" / "club" / "music.wav"
dice = np.random.default_rng(7)


def hertz(note):
    return 440.0 * 2.0 ** ((note - 69) / 12)


def seconds(length):
    return np.arange(int(length * RATE)) / RATE


def noise(count):
    return dice.standard_normal(count)


def between(signal, low, high, soft=0.35):
    """Keeps what lies between two frequencies. The edges fall off over a part of an octave."""
    count = signal.shape[-1]
    size = 1 << int(np.ceil(np.log2(count + 2048)))
    f = np.maximum(np.fft.rfftfreq(size, 1 / RATE), 1e-3)
    curve = 1 / (1 + (low / f) ** (2 / soft)) if low > 0 else np.ones_like(f)
    if high < RATE / 2:
        curve = curve / (1 + (f / high) ** (2 / soft))
    return np.fft.irfft(np.fft.rfft(signal, size) * curve, size)[..., :count]


def partials(f0, length, count, height, decay, bend=None, stretch=0.0, seed=0):
    """A sum of overtones. `height` and `decay` tell how strong each one begins, and in how
    many seconds it is gone."""
    t = seconds(length)
    k = np.arange(1, count + 1)
    f = f0 * k * np.sqrt(1 + stretch * k * k)
    k, f = k[f < 17_000], f[f < 17_000]
    turn = t if bend is None else np.cumsum(bend) / RATE
    phases = np.random.default_rng(seed).uniform(0, 2 * np.pi, len(k))
    out = np.zeros(len(t))
    for one, (number, pitch) in enumerate(zip(k, f)):
        out += height(number, pitch) * np.exp(-t / decay(number, pitch)) * np.sin(2 * np.pi * pitch * turn + phases[one] * (seed != 0))
    return out


def ends(signal, up=0.002, down=0.01):
    a, b = max(int(up * RATE), 1), max(int(down * RATE), 1)
    signal[: a] *= np.linspace(0, 1, min(a, len(signal)))
    signal[-b:] *= np.linspace(1, 0, min(b, len(signal)))
    return signal


class Track:
    """Both sides of one instrument, all the way round."""

    def __init__(self):
        self.sound = np.zeros((2, N), np.float32)

    def put(self, sample, at, gain=1.0, side=0.0):
        """`at` counts samples, `side` goes from -1 on the left to 1 on the right."""
        first = int(round(at)) % N
        angle = (1 + side) * np.pi / 4
        for ear, much in enumerate((np.cos(angle), np.sin(angle))):
            one = (sample if sample.ndim == 1 else sample[ear]) * gain * much * 1.414
            room = N - first
            self.sound[ear, first : first + len(one)] += one[:room]
            if len(one) > room:
                self.sound[ear, : len(one) - room] += one[room:]


def around(sound, curve):
    """Filters a whole track. It goes round in a circle, so nothing is cut off."""
    return np.fft.irfft(np.fft.rfft(sound.astype(np.float32), axis=-1) * curve, N, axis=-1).astype(np.float32)


F = np.maximum(np.fft.rfftfreq(N, 1 / RATE), 1e-3).astype(np.float32)


def shelf(low=0.0, high=1e9, soft=0.35):
    curve = np.ones_like(F)
    if low:
        curve = curve / (1 + (low / F) ** (2 / soft))
    if high < 2e4:
        curve = curve / (1 + (F / high) ** (2 / soft))
    return curve


def bell(middle, decibels, wide=0.7):
    return 10 ** (decibels / 20 * np.exp(-((np.log2(F / middle) / wide) ** 2)))


# Drums.


def kick():
    t = seconds(0.42)
    pitch = 47 + 95 * np.exp(-t / 0.030) + 260 * np.exp(-t / 0.0045)
    body = np.sin(2 * np.pi * np.cumsum(pitch) / RATE) * np.minimum(1, np.exp(-(t - 0.07) / 0.105))
    click = between(noise(len(t)), 1800, 9000) * np.exp(-t / 0.0022) * 0.35
    return ends(np.tanh(1.9 * (body + click)) * 0.9, 0.0006, 0.05)


def clap(seed):
    t = seconds(0.32)
    own = np.random.default_rng(seed)
    out = np.zeros(len(t))
    for begin in (0.0, 0.0105, 0.0215, 0.031):
        since = t - begin - own.uniform(0, 0.0015)
        out += (since > 0) * np.exp(-np.maximum(since, 0) / (0.0055 if begin < 0.03 else 0.062)) * own.standard_normal(len(t))
    return ends(between(out, 850, 5200, 0.8), 0.0005, 0.05) * 0.8


def metal(length, decay, low=6800, seed=3):
    t = seconds(length)
    own = np.random.default_rng(seed)
    out = sum(np.sign(np.sin(2 * np.pi * f * 1.47 * t + own.uniform(0, 6))) for f in (205.3, 304.4, 369.6, 522.7, 540.0, 800.0))
    out = out * 0.6 + own.standard_normal(len(t)) * 1.2
    return ends(between(out, low, 15_500) * np.exp(-t / decay), 0.0006, 0.02) * 0.6


def shaken(length, seed):
    t = seconds(length)
    own = np.random.default_rng(seed)
    grains = own.standard_normal(len(t)) * (0.35 + 0.65 * own.random(len(t)) ** 3)
    return between(grains, 4200, 12_500, 0.6) * (t / length) ** 0.9 * np.exp(-((t - 0.62 * length) / (0.30 * length)) ** 2)


def skin(pitch, decay, slap=0.0, seed=1, fall=0.10):
    """A drum with a skin: a few overtones that are no whole multiples, and the hand."""
    t = seconds(min(6 * decay, 1.1) + 0.06)
    own = np.random.default_rng(seed)
    turn = np.cumsum(1 + fall * np.exp(-t / 0.022)) / RATE
    out = np.zeros(len(t))
    for ratio, much, lasts in ((1.0, 1.0, 1.0), (1.59, 0.42, 0.45), (2.14, 0.30, 0.32), (2.65, 0.18, 0.24), (3.16, 0.12, 0.18), (4.06, 0.08, 0.13)):
        out += much * np.exp(-t / (decay * lasts)) * np.sin(2 * np.pi * pitch * ratio * turn + own.uniform(0, 1))
    hand = between(own.standard_normal(len(t)), 700, 6500, 0.9) * np.exp(-t / (0.004 + 0.012 * slap))
    return ends(out * (1 - 0.6 * slap) + hand * (0.30 + 1.1 * slap), 0.0008, 0.03)


def stick(pitch, decay, seed=1):
    t = seconds(8 * decay)
    out = np.sin(2 * np.pi * pitch * t) + 0.35 * np.sin(2 * np.pi * pitch * 2.71 * t) * np.exp(-t / decay)
    return ends((out + 0.25 * np.random.default_rng(seed).standard_normal(len(t)) * np.exp(-t / 0.001)) * np.exp(-t / decay), 0.0004)


def bell_of(pitch, decay, seed=1):
    t = seconds(5 * decay)
    out = np.zeros(len(t))
    for ratio, much, lasts in ((1.0, 1.0, 1.0), (1.483, 0.55, 0.7), (2.56, 0.42, 0.45), (3.73, 0.26, 0.28), (5.41, 0.15, 0.16)):
        out += much * np.exp(-t / (decay * lasts)) * np.sin(2 * np.pi * pitch * ratio * t + seed)
    return ends(out, 0.0004) * 0.5


def snare(seed=1, decay=0.075):
    t = seconds(0.25)
    own = np.random.default_rng(seed)
    wires = between(own.standard_normal(len(t)), 1700, 9500, 0.7) * np.exp(-t / decay)
    head = np.sin(2 * np.pi * np.cumsum(205 + 60 * np.exp(-t / 0.01)) / RATE) * np.exp(-t / 0.045)
    return ends(0.75 * wires + 0.5 * head, 0.0005, 0.03)


def cuica(notes, length, seed=1):
    """The drum that laughs: a stick is rubbed below its skin."""
    t = seconds(length)
    own = np.random.default_rng(seed)
    places = np.linspace(0, length, len(notes))
    pitch = 2.0 ** np.interp(t, places, np.log2([hertz(it) for it in notes]))
    turn = 2 * np.pi * np.cumsum(pitch * (1 + 0.004 * between(own.standard_normal(len(t)), 0, 40))) / RATE
    out = sum(np.sin(k * turn) / k**1.6 for k in range(1, 6))
    rub = 0.75 + 0.25 * np.sin(turn / 2)
    return ends(out * rub + 0.05 * between(own.standard_normal(len(t)), 900, 5000), 0.018, 0.045) * 0.5


def whistle(length, trill=True):
    t = seconds(length)
    pitch = 2380 * (1 + (0.022 * np.sin(2 * np.pi * 31 * t) if trill else 0)) * (1 - 0.05 * np.exp(-t / 0.02))
    turn = 2 * np.pi * np.cumsum(pitch) / RATE
    blow = 0.72 + 0.28 * np.sin(2 * np.pi * 31 * t) if trill else 1.0
    return ends((np.sin(turn) + 0.22 * np.sin(2 * turn) + 0.10 * between(noise(len(t)), 1500, 6000)) * blow, 0.012, 0.03) * 0.35


# Notes.


def bass(note, length, bright=1.0):
    f = hertz(note)
    t = seconds(length + 0.05)
    out = np.zeros(len(t))
    for k in range(1, 26):
        # A filter that closes after each pluck.
        shut = (260 + 1500 * bright * np.exp(-t / 0.085)) / (f * k)
        out += np.sin(2 * np.pi * f * k * t) / k * (1 / np.sqrt(1 + shut ** -6))
    out += 0.55 * np.sin(2 * np.pi * f * t)
    return ends(np.tanh(1.5 * out * np.exp(-t / 0.55)) * 0.75, 0.004, 0.045)


def piano(note, length, hard=0.8):
    f = hertz(note)
    dull = 5.2 - 2.4 * hard
    sound = partials(f, min(length + 0.35, 2.6), 26,
                     lambda k, p: np.exp(-(k - 1) / (2.2 + 7.5 * hard * (60 / max(note, 40)))) * abs(np.sin(np.pi * k * 0.122)) * 2.0,
                     lambda k, p: (2.3 * (261 / f) ** 0.55) / (1 + 0.16 * k * dull / 3), stretch=0.00038, seed=note)
    t = np.arange(len(sound)) / RATE
    hammer = between(np.random.default_rng(note).standard_normal(len(t)), 300, 3800, 0.9) * np.exp(-t / 0.006) * 0.10
    gone = np.where(t < length, 1.0, np.exp(-(t - length) / 0.07))
    return ends((sound + hammer) * gone, 0.0012, 0.03) * 0.42


def plucked(note, length, seed=1, bright=0.8, muted=False):
    """A nylon string, as a string would swing that loses its high tones first."""
    f = hertz(note)
    lasts = 0.05 if muted else 0.95 * (220 / f) ** 0.4
    sound = partials(f, min(length + 0.15, 1.8), 30,
                     lambda k, p: abs(np.sin(np.pi * k * 0.27)) / k ** (1.55 - 0.55 * bright),
                     lambda k, p: lasts / (1 + (p / 2600) ** 1.5 * 2.2 + 0.05 * k), seed=seed + note)
    t = np.arange(len(sound)) / RATE
    nail = between(np.random.default_rng(seed + 9).standard_normal(len(t)), 1500, 7000) * np.exp(-t / 0.003) * 0.16
    gone = np.where(t < length, 1.0, np.exp(-(t - length) / 0.03))
    return ends((sound + nail) * gone, 0.0008, 0.02) * 0.6


def brass(note, length, hard=1.0, seed=1):
    f = hertz(note)
    t = seconds(length + 0.09)
    own = np.random.default_rng(seed + note)
    opens = 1 - np.exp(-t / 0.028)
    out = np.zeros(len(t))
    for voice in range(3):
        off = 1 + own.uniform(-0.0035, 0.0035)
        turn = 2 * np.pi * np.cumsum(f * off * (1 - 0.028 * np.exp(-t / 0.022)) * (1 + 0.0025 * np.sin(2 * np.pi * 5.4 * t + voice))) / RATE
        for k in range(1, 22):
            if f * k > 13_000:
                break
            shut = (500 + (2600 * hard) * opens * (0.62 + 0.38 * np.exp(-t / 0.10))) / (f * k)
            out += np.sin(k * turn + voice) / k**0.92 / np.sqrt(1 + shut**-5)
    gone = np.where(t < length, 1.0, np.exp(-(t - length) / 0.028))
    return ends(out * gone * (1 - np.exp(-t / 0.011)), 0.003, 0.02) * 0.16


def strings(notes, length, high=2100):
    """A soft bed of many detuned strings, wide apart."""
    t = seconds(length)
    out = np.zeros((2, len(t)))
    for note in notes:
        for voice in range(5):
            own = np.random.default_rng(note * 10 + voice)
            f = hertz(note) * (1 + own.uniform(-0.0052, 0.0052))
            one = np.zeros(len(t))
            begin = own.uniform(0, 6.28)
            for k in range(1, 15):
                if f * k > 7000:
                    break
                one += np.sin(2 * np.pi * f * k * t + begin * k) / k / (1 + (f * k / high) ** 2.4)
            side = (voice / 4) * 2 - 1
            out[0] += one * (1 - 0.7 * side)
            out[1] += one * (1 + 0.7 * side)
    swell = np.minimum(1, t / 0.35) * np.minimum(1, (length - t) / 0.35)
    return out * swell * 0.035


def flute(note, length, hard=0.8, before=None):
    f = hertz(note)
    t = seconds(length + 0.07)
    # It slides from the note before.
    slide = 0 if before is None else (before - note) * np.exp(-t / 0.018)
    shakes = 0.0055 * np.sin(2 * np.pi * 5.3 * t) * np.clip((t - 0.16) / 0.2, 0, 1)
    turn = 2 * np.pi * np.cumsum(f * 2 ** (slide / 12) * (1 + shakes)) / RATE
    air = np.random.default_rng(note).standard_normal(len(t))
    breath = between(air, f * 0.8, 6500, 0.9) * (0.05 + 0.22 * np.exp(-t / 0.03))
    body = np.sin(turn) + 0.34 * hard * np.sin(2 * turn + 0.4) + 0.15 * hard * np.sin(3 * turn + 1.1) + 0.05 * np.sin(4 * turn)
    swell = (1 - np.exp(-t / 0.022)) * (0.86 + 0.14 * np.sin(2 * np.pi * 5.3 * t + 0.6) * np.clip((t - 0.16) / 0.2, 0, 1))
    gone = np.where(t < length, 1.0, np.exp(-(t - length) / 0.030))
    return ends((body + breath) * swell * gone, 0.004, 0.02) * 0.30


# The song. Chords without their root, which the bass has.
VAMP = [(33, (55, 59, 60, 64)), (38, (54, 59, 60, 64))]
CIRCLE = [(33, (55, 59, 60, 64)), (38, (53, 57, 60, 64)), (31, (53, 57, 59, 64)), (36, (52, 55, 59, 62)),
          (29, (52, 55, 57, 60)), (35, (53, 57, 59, 62)), (28, (53, 56, 59, 62)), (33, (55, 59, 60, 64))]
# What plays in each eight bars.
PARTS = [
    "kick hats shaker conga bass clave",
    "kick hats shaker conga bass clave guitar clap",
    "kick hats shaker conga bass clap piano guitar",
    "kick hats shaker conga bass clap piano brass pad agogo",
    "circle shaker conga pad piano2 flute guitar",
    "circle pad piano2 build whistle cuica conga shaker",
    "circle kick hats shaker conga bass clap piano flute pad agogo crash guitar",
    "circle kick hats shaker conga bass clap piano flute brass pad agogo guitar",
    "kick samba whistle cuica agogo shaker",
    "kick hats shaker conga bass clap samba piano crash",
    "circle kick hats shaker conga bass clap piano flute2 brass pad crash guitar agogo",
    "kick hats shaker conga bass clap clave guitar",
]


def swung(bar, step):
    """Every second sixteenth comes a little late."""
    late = 0.14 if step % 2 == 1 else 0.0
    return (bar * 16 + step + late) * STEP


def song():
    tracks = {name: Track() for name in "kick clap hats shaker conga wood bells samba bass piano guitar brass pad flute fun rise".split()}
    kicks = []
    one_kick, claps = kick(), [clap(it) for it in range(4)]
    closed, opened = [metal(0.09, 0.022, seed=it) for it in range(3)], metal(0.30, 0.085, 5600, 9)
    shakes = [shaken(0.115, it) for it in range(6)]
    low, high = [skin(163, 0.20, 0, it) for it in range(3)], [skin(218, 0.17, 0.05, it) for it in range(3)]
    slaps, heels = [skin(262, 0.035, 1.0, it, 0.02) for it in range(3)], [skin(185, 0.030, 0.12, it, 0.0) for it in range(3)]
    clave, bells = stick(2460, 0.022), [bell_of(1244, 0.13), bell_of(831, 0.17, 2)]
    surdos, caixa = [skin(66, 0.34, 0, 1, 0.16), skin(82, 0.13, 0, 2, 0.10)], [snare(it) for it in range(4)]
    tamborim = [skin(620, 0.028, 0.75, it, 0.02) for it in range(3)]
    crash = np.stack([metal(2.8, 0.75, 3300, 20), metal(2.8, 0.75, 3300, 21)])
    pick = lambda many: many[dice.integers(len(many))]
    about = lambda much, wide=0.1: much * (1 + dice.uniform(-wide, wide))
    late = lambda: dice.normal(0, 0.0018 * RATE)

    for part, words in enumerate(PARTS):
        has = set(words.split())
        for bar in range(part * 8, part * 8 + 8):
            own, last = bar - part * 8, bar % 8 == 7
            root, chord = (CIRCLE if "circle" in has else VAMP)[own % (8 if "circle" in has else 2)]
            at = lambda step: swung(bar, step)
            if "kick" in has:
                for step in (0, 4, 8, 12):
                    if last and step == 12 and part % 2 == 1:
                        continue
                    tracks["kick"].put(one_kick, at(step))
                    kicks.append(at(step))
            if "clap" in has:
                for step in (4, 12):
                    tracks["clap"].put(pick(claps), at(step) + late(), about(0.8))
                if last:
                    tracks["clap"].put(pick(claps), at(15), 0.35, 0.2)
            if "hats" in has:
                for step in (2, 6, 10, 14):
                    tracks["hats"].put(opened, at(step), about(0.62), 0.15)
                for step in range(16):
                    if step % 4 != 2:
                        tracks["hats"].put(pick(closed), at(step) + late(), about((0.5, 0.26, 0, 0.36)[step % 4]), 0.15)
            if "shaker" in has:
                for step in range(16):
                    tracks["shaker"].put(pick(shakes), at(step) - 0.055 * RATE, about((1.0, 0.45, 0.72, 0.5)[step % 4], 0.15), -0.35)
            if "conga" in has:
                quiet = 0.75 if "kick" not in has else 1.0
                plan = {0: "h", 2: "t", 4: "s", 6: "t", 8: "h", 10: "t", 12: "o", 14: "o"} if own % 2 == 0 else {0: "h", 2: "t", 4: "s", 6: "l", 7: "l", 9: "t", 10: "s", 12: "o", 14: "o", 15: "t"}
                if last:
                    plan = {0: "o", 2: "o", 3: "s", 5: "o", 6: "l", 8: "s", 9: "s", 11: "o", 12: "o", 13: "o", 14: "l", 15: "l"}
                for step, hit in plan.items():
                    sample, much, side = {"h": (heels, 0.5, 0.3), "t": (heels, 0.38, 0.4), "s": (slaps, 0.85, 0.3), "o": (high, 0.95, 0.3), "l": (low, 1.0, 0.55)}[hit]
                    tracks["conga"].put(pick(sample), at(step) + late(), about(much) * quiet, side)
            if "clave" in has:
                for step in (0, 3, 6, 10, 12):
                    tracks["wood"].put(clave, at(step), about(0.5, 0.05), -0.5)
            if "agogo" in has:
                for step, which in ((0, 0), (2, 0), (3, 0), (6, 1), (8, 1), (10, 0), (11, 0), (14, 1)):
                    tracks["bells"].put(bells[which], at(step) + late(), about(0.42), -0.6)
            if "samba" in has:
                for step, which, much in ((0, 1, 0.7), (4, 0, 1.0), (8, 1, 0.7), (12, 0, 1.0), (14, 0, 0.45)):
                    tracks["samba"].put(surdos[which], at(step) + late(), much, 0.0)
                accents = {0: 1.0, 3: 0.9, 6: 0.95, 9: 0.55, 11: 0.8, 12: 0.7, 14: 0.9}
                for step in range(16):
                    tracks["samba"].put(pick(caixa), at(step) + late(), about(0.42 * accents.get(step, 0.28)), 0.25)
                for step in (1, 3, 5, 6, 8, 10, 12, 13, 15) if own % 2 == 0 else (0, 2, 3, 5, 7, 8, 10, 12, 14):
                    tracks["samba"].put(pick(tamborim), at(step) + late(), about(0.42), -0.45)
            if "bass" in has:
                fifth, seventh = root + 7, root + 10
                line = [(0, 1.6, root), (3, 1.4, root), (6, 1.8, fifth), (10, 1.5, root + 12), (13, 0.9, seventh), (14, 1.6, fifth)]
                if own % 2 == 1:
                    line = [(0, 1.6, root), (3, 1.4, root + 12), (6, 1.6, seventh), (8, 1.0, root), (11, 1.4, root), (14, 1.7, root - 2 if root > 30 else fifth)]
                for step, long, note in line:
                    tracks["bass"].put(bass(note, long * STEP / RATE, about(0.9, 0.2)), at(step), about(0.95, 0.06))
            elif "piano2" in has:
                tracks["bass"].put(bass(root, 14 * STEP / RATE, 0.25), at(0), 0.55)
            if "piano" in has:
                # A montuno: the outer notes in octaves, the inner ones in between.
                top, inner = (chord[3] + 12, chord[3]), (chord[1] + 12, chord[2] + 12)
                other = (chord[2] + 12, chord[2])
                order = [(0, top), (2, inner), (3, top), (5, inner), (6, other), (8, inner), (9, top), (11, inner), (12, top), (14, other), (15, inner)]
                if own % 2 == 1:
                    order = [(1, top), (3, inner), (4, other), (6, inner), (7, top), (9, inner), (10, other), (12, top), (13, inner), (15, top)]
                for step, notes in order:
                    hard = about(0.9 if notes is not inner else 0.6)
                    for note in notes:
                        tracks["piano"].put(piano(note, 0.9 * STEP / RATE * (2 if notes is top else 1), min(hard, 1)), at(step) + late(), 0.55 * hard, (note - 68) / 24)
            if "piano2" in has:
                # In the quiet part the chords are left to ring.
                for step, long, much in ((0, 6, 0.75), (6, 3, 0.55), (10, 5.5, 0.65)):
                    for index, note in enumerate((root + 24, *[it + 12 for it in chord])):
                        tracks["piano"].put(piano(note, long * STEP / RATE, 0.55), at(step) + index * 0.006 * RATE, 0.5 * about(much), (note - 66) / 24)
            if "guitar" in has:
                strums = {0: 1, 2: 0.5, 3: -0.8, 5: 0, 6: 1, 8: 0.5, 9: -0.8, 11: 0, 12: 0.9, 14: 0.6, 15: -0.7}
                for step, much in strums.items():
                    notes = [it + 12 for it in chord]
                    if much < 0:
                        notes = notes[::-1]
                    for index, note in enumerate(notes):
                        sample = plucked(note, 1.1 * STEP / RATE, 1 + index, 0.8, muted=much == 0)
                        tracks["guitar"].put(sample, at(step) + index * 0.0065 * RATE, about(0.40 * max(abs(much), 0.4)), 0.55)
            if "brass" in has:
                riff = [(0, 0.9), (3, 0.9), (6, 2.4)] if own % 2 == 0 else [(6, 0.8), (8, 0.8), (10, 0.8), (13, 1.8)]
                if own % 4 == 3:
                    riff = []
                for step, long in riff:
                    for index, note in enumerate((chord[1] + 12, chord[2] + 12, chord[3] + 12, chord[3] + 24)):
                        tracks["brass"].put(brass(note, long * STEP / RATE, about(0.85)), at(step) + late(), 0.5, (index - 1.5) * 0.35)
            if "pad" in has:
                tracks["pad"].put(strings([it for it in chord] + [chord[3] + 12], BAR / RATE + 0.35), at(0) - 0.17 * RATE, 1.0)
            if "whistle" in has and own % 4 == 3:
                for step, long in ((0, 1.6), (2, 1.6), (4, 3.4), (8, 0.9), (9, 0.9), (10, 0.9), (12, 3.0)):
                    tracks["fun"].put(whistle(long * STEP / RATE * 0.9), at(step), 0.45, 0.1)
            if "cuica" in has and own % 2 == 0:
                for step, long, notes in ((2, 2, (67, 74)), (5, 1, (74, 72)), (7, 1, (74, 71)), (10, 3, (64, 72, 66)), (14, 1.5, (70, 76))):
                    tracks["fun"].put(cuica(notes, long * STEP / RATE * 0.95, step), at(step), 0.55, -0.35)
            if "crash" in has and own == 0:
                tracks["rise"].put(crash, at(0), 0.55)
            if "build" in has:
                # A snare that gets quicker, and wind that gets higher.
                every = 4 if own < 4 else 2 if own < 6 else 1
                for step in range(0, 16, every):
                    if not (last and step >= 14):
                        tracks["samba"].put(pick(caixa), at(step), 0.16 + 0.055 * (own + step / 16))
        if "build" in has:
            length = 8 * BAR
            t = np.arange(length) / length
            wind = np.zeros((2, length))
            for ear in range(2):
                hiss = noise(length)
                for low_edge, high_edge, begins in ((300, 900, 0.0), (900, 2600, 0.25), (2600, 7000, 0.5), (7000, 14_000, 0.72)):
                    wind[ear] += between(hiss, low_edge, high_edge) * np.clip((t - begins) / 0.3, 0, 1) ** 1.5
            wind *= t**1.7 * np.clip((1 - t) * 60, 0, 1) * 0.30
            tracks["rise"].put(wind, part * 8 * BAR, 1.0)

    # The flute tells the tune over the circle of chords: step, length, note.
    tune = [[(4, 2, 76), (6, 2, 79), (8, 4, 83), (12, 2, 81), (14, 2, 79)], [(0, 6, 76), (6, 2, 77), (8, 6, 74)],
            [(4, 2, 74), (6, 2, 77), (8, 4, 81), (12, 2, 79), (14, 2, 77)], [(0, 6, 76), (6, 2, 74), (8, 6, 71)],
            [(4, 2, 72), (6, 2, 76), (8, 4, 79), (12, 2, 77), (14, 2, 76)], [(0, 6, 77), (6, 2, 76), (8, 6, 74)],
            [(2, 2, 80), (4, 2, 77), (6, 2, 74), (8, 2, 71), (10, 2, 74), (12, 2, 77), (14, 2, 76)], [(0, 9, 81), (12, 1.5, 76), (14, 1.5, 79)]]
    answer = [[(0, 2, 88), (3, 1.5, 86), (5, 1.5, 83), (8, 5, 84)], [(0, 1.5, 81), (3, 1.5, 81), (6, 2, 84), (8, 5, 83)],
              [(0, 2, 86), (3, 1.5, 83), (5, 1.5, 81), (8, 5, 83)], [(0, 1.5, 79), (3, 1.5, 79), (6, 2, 83), (8, 5, 79)],
              [(0, 2, 84), (3, 1.5, 81), (5, 1.5, 79), (8, 5, 81)], [(0, 1.5, 77), (3, 1.5, 77), (6, 2, 81), (8, 5, 77)],
              [(0, 1.4, 80), (2, 1.4, 83), (4, 1.4, 86), (6, 1.4, 89), (8, 1.4, 86), (10, 1.4, 83), (12, 1.4, 80), (14, 1.4, 76)], [(0, 10, 81)]]
    for part, words in enumerate(PARTS):
        for name, notes in (("flute", tune), ("flute2", answer)):
            if name not in words.split():
                continue
            before = None
            for own, line in enumerate(notes):
                for step, long, note in line:
                    tracks["flute"].put(flute(note, long * STEP / RATE * 0.94, about(0.85), before), swung(part * 8 + own, step) + late(), about(0.9, 0.06), -0.12)
                    before = note
    return tracks, np.array(kicks)


def ducked(kicks, depth, lasts):
    """How the rest makes room for each kick."""
    out = np.zeros(N, np.float32)
    t = seconds(0.5)
    dip = np.minimum(1, t / 0.004) * np.exp(-((t / lasts) ** 1.4))
    for at in np.round(kicks).astype(int):
        first = at % N
        room = N - first
        out[first : first + len(dip)] = np.maximum(out[first : first + len(dip)], dip[:room])
        if len(dip) > room:
            out[: len(dip) - room] = np.maximum(out[: len(dip) - room], dip[room:])
    return 1 - depth * out


def hall(length, dull, seed):
    """The echo of a room: noise that fades, its high part first."""
    t = seconds(4 * length)
    out = np.zeros((2, N), np.float32)
    for ear in range(2):
        own = np.random.default_rng(seed + ear)
        hiss = own.standard_normal(len(t))
        sound = sum(between(hiss, a, b) * np.exp(-t / (length * share) * 1.0) for a, b, share in ((180, 900, 0.36), (900, 3000, 0.28), (3000, 9000, 0.28 * dull)))
        late = int(0.018 * RATE)
        out[ear, late : late + len(t)] = sound * np.minimum(1, t / 0.006)
    return out / np.sqrt((out**2).sum() / 2)


def mixed(tracks, kicks):
    much = ducked(kicks, 0.62, 0.17)
    little = ducked(kicks, 0.35, 0.13)
    # How loud each is while it plays, in decibels, what is cut away, how much of the room
    # it gets, and whether it makes way for the kick.
    desk = {
        "kick": (-14.0, bell(55, 1.5) * bell(320, -4), 0.0, None),
        "clap": (-27.0, shelf(400), 0.22, None),
        "hats": (-30.0, shelf(5000), 0.05, None),
        "shaker": (-32.0, shelf(3000), 0.06, little),
        "conga": (-22.5, shelf(110) * bell(400, -2), 0.16, None),
        "wood": (-35.0, shelf(700), 0.30, None),
        "bells": (-33.0, shelf(500), 0.28, None),
        "samba": (-23.0, shelf(45), 0.14, None),
        "bass": (-17.0, shelf(34, 5000) * bell(900, 2.5), 0.0, much),
        "piano": (-21.5, shelf(230) * bell(2600, 2.5, 1.0), 0.20, little),
        "guitar": (-26.5, shelf(260) * bell(3200, 2), 0.18, little),
        "brass": (-24.0, shelf(260), 0.22, little),
        "pad": (-26.0, shelf(240), 0.30, much),
        "flute": (-21.5, shelf(300), 0.34, None),
        "fun": (-27.0, shelf(400), 0.35, None),
        "rise": (-25.0, shelf(250), 0.25, None),
    }
    total, wet = np.zeros((2, N), np.float32), np.zeros((2, N), np.float32)
    for name, (level, curve, room, dip) in desk.items():
        sound = around(tracks[name].sound, curve)
        # Measured in the bars in which it plays.
        bars = np.sqrt((sound.reshape(2, BARS, BAR) ** 2).mean((0, 2)))
        playing = bars > 0.1 * bars.max()
        sound *= 10 ** (level / 20) / np.sqrt((bars[playing] ** 2).mean())
        if dip is not None:
            sound *= dip
        if name in ("flute", "guitar", "fun"):
            # Echoes three sixteenths later, on one side and then on the other.
            late = int(round(3 * STEP))
            echo = sum(np.roll(sound[::(-1) ** (k + 1)], late * k, axis=1) * 0.34**k for k in (1, 2, 3))
            sound = sound + around(echo, shelf(500, 4200)) * 0.9
        total += sound
        wet += room * sound
        del tracks[name]
    echo = np.fft.irfft(np.fft.rfft(wet, axis=1) * np.fft.rfft(hall(1.7, 0.7, 40), axis=1), N, axis=1).astype(np.float32)
    total += 0.55 * echo * little
    total = around(total, shelf(27))
    # Tape: loud passages bend a little, then nothing goes over the top.
    total /= np.percentile(np.abs(total), 99.7) / 0.80
    total = np.tanh(total * 1.05) / np.tanh(1.05)
    height = np.abs(total).max(0)
    block = 64
    peaks = height[: N // block * block].reshape(-1, block).max(1)
    peaks = np.max([np.roll(peaks, k) for k in range(-18, 19)], axis=0)
    hold = np.minimum(1, 0.93 / np.maximum(peaks, 1e-6))
    width = np.hanning(33)
    circle = np.concatenate([hold[-16:], hold, hold[:16]])
    hold = np.convolve(circle, width / width.sum(), "valid")
    total *= np.interp(np.arange(N), (np.arange(len(hold)) + 0.5) * block, hold, period=len(hold) * block)
    return total


def about(sound):
    """What one can tell without ears."""
    middle = sound.mean(0)
    power = np.abs(np.fft.rfft(middle)) ** 2
    f = np.fft.rfftfreq(N, 1 / RATE)
    total = power.sum()
    for low in (31, 62, 125, 250, 500, 1000, 2000, 4000, 8000):
        share = power[(f >= low / 1.414) & (f < low * 1.414)].sum() / total
        print(f"{low:5d} Hz {10 * np.log10(share + 1e-12):6.1f} dB")
    strong = np.sqrt((sound**2).mean())
    apart = np.sqrt(((sound[0] - sound[1]) ** 2).mean()) / np.sqrt(((sound[0] + sound[1]) ** 2).mean())
    print(f"peak {np.abs(sound).max():.3f}, strength {20 * np.log10(strong):.1f} dB, width {apart:.2f}, jump where it starts over {np.abs(sound[:, 0] - sound[:, -1]).max():.4f}, largest otherwise {np.abs(np.diff(sound[:, :BAR * 8])).max():.4f}")
    parts = np.sqrt((sound.reshape(2, 12, -1) ** 2).mean((0, 2)))
    print("loudness of the parts:", " ".join(f"{20 * np.log10(it):.1f}" for it in parts))


def picture(sound, file):
    from PIL import Image

    size, wide = 8192, 2400
    middle = sound.mean(0)
    edges = np.geomspace(35, 16_000, 700)
    f = np.fft.rfftfreq(size, 1 / RATE)
    columns = []
    for x in range(wide):
        at = int(x / wide * N)
        piece = np.take(middle, np.arange(at, at + size), mode="wrap") * np.hanning(size)
        columns.append(np.interp(edges, f, np.abs(np.fft.rfft(piece))))
    grid = 20 * np.log10(np.array(columns).T[::-1] * np.sqrt(edges[::-1, None] / 1000) + 1e-4)
    grey = np.clip((grid - grid.max() + 62) / 62, 0, 1)
    colour = np.stack([grey**0.8, grey**2, np.clip(1.6 * grey - grey**2, 0, 1) * 0.6], axis=2)
    Image.fromarray((255 * np.clip(colour, 0, 1)).astype(np.uint8)).save(file)


if __name__ == "__main__":
    music = mixed(*song())
    about(music)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(OUT), "wb") as file:
        file.setnchannels(2)
        file.setsampwidth(2)
        file.setframerate(RATE)
        file.writeframes((np.clip(music, -1, 1).T * 32_767).astype("<i2").tobytes())
    print(f"{OUT} {N / RATE:.0f} s")
    if len(sys.argv) > 1:
        picture(music, sys.argv[1])
