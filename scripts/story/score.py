"""The music of the story, and with effects.py its sounds.

    PYTHON scripts/story/score.py [NAME ...]

PYTHON is that of the voices (scripts/voices/speak.py says how to get it); numpy and miniaudio are
enough. It writes assets/downloads/story/sound/NAME.wav (48 kHz, two channels) and index.json beside
them, with the length of each, whether it is a loop, and the moments a film has to know. With
`--listen` it only puts everything there is into one file for listening, listen-music.m4a.

All pieces are about five notes: C# B E F# - and A. They are those of the bamboo xylophones that
bamboo.py cuts out of a recording from Bali, in its own tuning. At the beginning, when everything is
still a promise, the tune comes home to its A. While Rafael waits, and on the road, the A is missing.
It comes back with the sunrise, and it is the gong.

Notes are written with the number of their octave, and an octave goes D E F# A B C#: the C#3 lies
above the A3, which is at 219 hertz.
"""

from __future__ import annotations

import json
import subprocess
import sys
import wave
from concurrent.futures import ProcessPoolExecutor

import numpy as np

import effects
import studio
from bamboo import A, Bamboo
from studio import OUT, RATE, Track, as_loud, band, bowed, drawn_out, edges, filtered, keep, line, passage, room, slowly, time, turned, warm

# The pitches of basses and strings, in half tones above the A: pure fifths, so that nothing rubs.
PURE = {"D": -7.02, "E": -4.98, "F#": -3.02, "G": -1.95, "G#": -0.98, "A": 0.0, "B": 2.04, "C#": 4.0}
# The tune, as (beat, note) in two bars. Then its answer, which stays open, and its way home.
TUNE = [(0, "C#"), (1.5, "B"), (2, "E"), (4, "F#"), (5, "A")]
OPEN = [(0, "C#"), (1.5, "B"), (2, "F#"), (4, "E")]
HOME = [(0, "B"), (1.5, "A"), (2, "F#"), (4, "A")]


def pure(name):
    """The pitch of a bass or a string: "A2"."""
    return A * 2 ** (PURE[name[:-1]] / 12 + int(name[-1]) - 4)


class Player:
    """Plays the bamboo as a person does: never quite in time, and never twice as loud."""

    def __init__(self, track, bamboo, seed):
        self.track, self.bamboo, self.dice = track, bamboo, np.random.default_rng(seed)

    def strike(self, at, note, strong=0.7, side=0.0, loose=0.012):
        """A note on a pair of instruments."""
        self.track.put(self.bamboo.pair(note, strong), at + self.dice.normal(0, loose), 1.0, side)

    def tune(self, notes, begin, octave, strong=0.7, beat=1.0):
        """A tune. Its first note is the strongest, and its last comes a little late."""
        for number, (when, name) in enumerate(notes):
            late = 0.05 * (number == len(notes) - 1)
            self.strike(begin + (when + late) * beat, f"{name}{octave}", strong * (1.0 if number == 0 else 0.82))

    def glitter(self, begin, end, notes, strong, swell, beat=1.0):
        """Two players share one fast pattern, as they do in Bali: where one rests, the other strikes."""
        first, second = (1, 0, 1, 1, 0, 1, 1, 0), (0, 1, 0, 1, 1, 0, 1, 1)
        for step in range(int((end - begin) / beat * 4)):
            at = begin + step * beat / 4
            much = strong * (1.15 if step % 8 == 0 else 0.85) * np.interp(at, *zip(*swell))
            for plays, side, own in ((first, -0.55, notes[:2]), (second, 0.55, notes[2:])):
                if plays[step % 8] and much > 0.005:
                    note = self.bamboo.note(own[(step // 2 + step // 8) % 2], much)
                    self.track.put(note, at + self.dice.normal(0, 0.009), 1.0, side)


def much(changes, name, t, seconds, ring):
    """How much of a note is heard at each moment, while one slow chord comes and the last one goes."""
    out = np.zeros(len(t))
    for number, (begin, notes) in enumerate(changes):
        if name in notes:
            end = changes[number + 1][0] if number + 1 < len(changes) else seconds if ring else seconds + 9
            for turn in (-seconds, 0, seconds) if ring else (0,):
                here = t - turn
                out = np.maximum(out, np.clip((here - begin + 1.2) / 3.2, 0, 1) * np.clip((end + 2.0 - here) / 3.2, 0, 1))
    return np.sin(out * np.pi / 2) ** 2


def chords(seconds, changes, bamboo, dice, bright=700.0, ring=False):
    """Soft strings and drawn out bamboo in slow chords. `changes` lists (second, notes)."""
    out = np.zeros((2, studio.samples(seconds)))
    t = np.arange(0, seconds, 0.1)
    for name in sorted({note for _, notes in changes for note in notes.split()}):
        # Some seconds of a tone that goes round are enough: it moves too slowly to be known again.
        # In a loop they fit into it a whole number of times, or its seam would click.
        long = seconds / dice.integers(np.ceil(seconds / 24), seconds // 14 + 1) if ring else round(17.0 + dice.uniform(0, 4), 1)
        strings = bowed(pure(name), long, dice, 7, bright, ring=True)
        # The bamboo has no D; it plays the A above.
        glass = drawn_out(bamboo.note(name.replace("D", "A"), 0.6), long, dice, ring=True, end=0.3)
        whole = 0.4 * strings / np.sqrt((strings**2).mean()) + 0.7 * glass / np.sqrt((glass**2).mean())
        whole = np.tile(whole, int(np.ceil(out.shape[1] / whole.shape[1])))[:, : out.shape[1]]
        curve = much([(at, notes.split()) for at, notes in changes], name, t, seconds, ring)
        # Every note breathes by itself, so that the chord is never quite the same.
        curve = curve * (1 + 0.5 * np.interp(t, time(seconds)[::480], slowly(seconds, 3.5, dice, ring)[::480]))
        out += whole * np.interp(np.arange(out.shape[1]) / RATE, t, curve, period=seconds if ring else None) * (150 / pure(name)) ** 0.25
    return out * 0.012


def deep(name, swell, dice, ring=False):
    """A very low, round tone that breathes. `swell` says how loud it is at each moment."""
    seconds = len(swell) / RATE
    turns = np.cumsum(pure(name) * 2 ** (4 * slowly(seconds, 4, dice, ring) / 1200)) / RATE
    turns = 2 * np.pi * (turns * round(turns[-1]) / turns[-1] if ring else turns)
    tone = np.sin(turns) + 0.35 * np.sin(2 * turns + 0.5) + 0.12 * np.sin(3 * turns + 1.0)
    return np.tanh(tone * 0.9) * swell


# The pieces.


def gold(bamboo):
    """The phone call, the flight, the arrival. Everything is warm, and the tune comes home."""
    seconds, dice = 100, np.random.default_rng(11)
    near, far = Track(seconds), Track(seconds)
    player, distant = Player(near, bamboo, 1), Player(far, bamboo, 2)
    # Under the voices on the phone, only single notes.
    for at, note, strong in ((1.0, "C#3", 0.5), (3.0, "B3", 0.42), (4.0, "E3", 0.5), (8.0, "F#3", 0.45), (9.5, "A3", 0.5)):
        player.strike(at, note, strong)
    # The picture opens on the sea. The second time, a higher and a faster pair join in.
    for begin, tune in ((12, TUNE), (20, OPEN), (28, TUNE), (36, HOME)):
        player.tune(tune, begin, 3, 0.72)
        player.tune(tune, begin + 32, 3, 0.78)
        distant.tune(tune, begin + 32, 4, 0.36)
    distant.glitter(44, 80, ("E4", "F#4", "A4", "B4"), 0.15, ((44, 0.1), (56, 1), (70, 1), (80, 0.0)))
    for at, note in ((16, "A2"), (20, "F#2"), (24, "E2"), (28, "A2"), (32, "F#2"), (40, "A2"), (48, "A2"), (52, "F#2"), (56, "E2"), (60, "A2"), (64, "F#2"), (72, "A2")):
        player.strike(at, note, 0.6)
    # Once more, slower, and the last note does not come.
    for at, note, strong in ((81, "C#3", 0.6), (84, "B3", 0.5), (85.5, "E3", 0.55), (90, "F#3", 0.5)):
        player.strike(at, note, strong)
    pad = chords(seconds, [
        (0, "A2 E3"), (12, "D2 A2 E3 F#3"), (16, "A2 E3 B3"), (20, "F#2 C#2 E3 A3"), (24, "E2 B2 F#3"), (28, "A2 E3 B3"), (32, "F#2 C#2 A3"),
        (36, "D2 A2 F#3 C#3"), (40, "A2 E3 A3"), (44, "D2 A2 E3 F#3"), (48, "A2 E3 B3 C#3"), (52, "F#2 C#2 E3 A3"), (56, "E2 B2 F#3 B3"),
        (60, "A2 E3 B3 C#3"), (64, "F#2 C#2 A3 E4"), (68, "D2 A2 F#3 C#3"), (72, "A2 E3 A3"), (80, "F#2 C#2 E3"), (89, "D2 A2 E3"),
    ], bamboo, dice)  # fmt: skip
    pad *= line(seconds, (0, 0.0), (5, 0.5), (11, 0.55), (15, 1.0), (40, 1.0), (46, 1.25), (70, 1.3), (80, 0.9), (92, 0.5), (99.8, 0.0))
    return sealed(near, far, pad, room(4.6, 21, 2600), seconds, -20)


def waiting(bamboo):
    """The same few notes, but each waits for the next one, and the last never comes. Something ticks."""
    seconds, dice = 70, np.random.default_rng(12)
    near, far = Track(seconds, ring=True), Track(seconds, ring=True)
    player, distant = Player(near, bamboo, 3), Player(far, bamboo, 4)
    for at, note, strong in ((1, "C#3", 0.62), (6, "B3", 0.5), (11, "E3", 0.55), (17, "F#3", 0.5), (33, "C#3", 0.6), (38, "B3", 0.48), (43, "F#3", 0.5), (49, "E3", 0.5)):
        player.strike(at, note, strong, 0.0, 0.05)
    for at, note, strong in ((23.5, "C#4", 0.2), (24.4, "B4", 0.15), (56, "E4", 0.2), (57.1, "F#4", 0.15), (64, "C#4", 0.12)):
        distant.strike(at, note, strong, dice.uniform(-0.6, 0.6), 0.05)
    # The clock is the knock of a mallet without the tone of its bar.
    for number in range(56):
        knock = warm(bamboo.note("A4", 0.5), 1500, 5000)
        near.put(edges(knock[: RATE // 8], 0.0005, 0.06), number * 1.25 + dice.normal(0, 0.004), 4.5 if number % 2 else 7.0, 0.35 if number % 2 else 0.25)
    pad = chords(seconds, [(0, "F#2 C#2 E3"), (16, "D2 A2 E3"), (32, "F#2 C#2 A3"), (48, "D2 A2 F#3"), (60, "E2 B2 F#3")], bamboo, dice, 520, ring=True)
    return sealed(near, far, pad, room(5.0, 22, 2200), seconds, -22, 7)


def thump():
    """What is left of a bass drum behind a wall."""
    t = time(0.5)
    pitch = 46 + 60 * np.exp(-t / 0.028)
    return edges(np.sin(2 * np.pi * np.cumsum(pitch) / RATE) * np.minimum(1, np.exp(-(t - 0.05) / 0.10)), 0.004, 0.1)


def hummed(name, long):
    """A note of a bass guitar behind the same wall."""
    t = time(long)
    tone = np.sin(2 * np.pi * pure(name) * t) + 0.5 * np.sin(4 * np.pi * pure(name) * t + 0.4) + 0.2 * np.sin(6 * np.pi * pure(name) * t)
    return edges(tone * np.exp(-t / 0.35), 0.012, 0.06)


def wall(bamboo):
    """A club, heard from behind it: the beat comes through the wall, everything else stays inside."""
    seconds, dice = 60, np.random.default_rng(13)
    inside, near = Track(seconds, ring=True), Track(seconds, ring=True)
    drum = thump()
    for beat in range(120):
        inside.put(drum, beat * 0.5, dice.uniform(0.92, 1.05) * (0.0 if beat % 64 in (62, 63) else 1.0))
        # Something loose on the wall answers now and then: a short rattle, made of real knocks.
        if beat % 2 == 1 and dice.random() < 0.6:
            for shake in range(3):
                rattle = warm(bamboo.note("E4", 0.4), 600, 2600)
                near.put(edges(turned(rattle[: RATE // 14], 0.7), 0.001, 0.03), beat * 0.5 + 0.035 + shake * 0.027, 0.05 * dice.uniform(0.4, 1), 0.4)
    for bar in range(30):
        for at, name in ((0.75, "F#2"), (1.25, "F#2"), (1.75, "A2" if bar % 4 == 3 else "E2")):
            inside.put(hummed(name, 0.42), bar * 2 + at, 0.42 * dice.uniform(0.85, 1.1))
    # Of voices and cymbals only a breath is left, moving with the beat.
    crowd = warm(np.random.default_rng(3).standard_normal(inside.count), 250, 700, 1, ring=True) * 0.012
    inside.add(crowd * (1 - 0.5 * np.exp(-(np.arange(inside.count) / RATE % 0.5) / 0.12)))
    inside.in_room(room(1.3, 23, 900), 0.5)
    through = lambda f: band(34, 135, 2)(f) + 0.12 * studio.bell(210, 3, 0.4)(f) * band(140, 420, 2)(f)
    beat = filtered(inside.sound, through, ring=True)
    t = np.arange(inside.count) / RATE
    swell = 0.55 + 0.45 * np.sin(2 * np.pi * t / 30 - np.pi / 2)
    low = deep("F#1", swell * 0.6, dice, ring=True)
    strings = bowed(pure("F#2"), seconds, dice, 8, 330, ring=True) * (0.35 + 0.65 * swell)
    strings += bowed(pure("G2"), seconds, dice, 5, 300, ring=True) * 0.35 * np.clip(np.sin(2 * np.pi * t / 60 - 0.8), 0, 1)
    near.add(beat / np.abs(beat).max())
    near.add(low * 0.22)
    near.add(strings / np.abs(strings).max() * 0.35)
    return as_loud(near.in_room(room(2.6, 24, 1500), 0.16).sound, -20)


def today(bamboo):
    """A low tone, and strings that only grow. There is no tune in it: it can end at any moment."""
    seconds, dice = 80, np.random.default_rng(14)
    out = np.zeros((2, seconds * RATE))
    t = np.arange(out.shape[1]) / RATE
    grows = lambda begin, power=1.6: np.clip((t - begin) / (seconds - begin), 0, 1) ** power
    out += deep("F#1", 0.10 + 0.55 * grows(0, 1.2), dice)
    out += deep("G1", 0.35 * grows(38, 1.5), dice) * (0.6 + 0.4 * np.sin(2 * np.pi * 1.1 * t))
    climbs = lambda begin, by: by * np.clip((t - begin) / (seconds - begin), 0, 1) ** 2.2
    for name, begin, strong, players, bright, by, tremble in (
        ("F#2", 0, 0.55, 8, 420, 0.0, 0.25), ("C#2", 9, 0.5, 7, 520, 0.0, 0.3), ("F#3", 20, 0.5, 7, 800, 0.0, 0.45), ("G3", 31, 0.5, 7, 900, 0.35, 0.5),
        ("C#3", 40, 0.45, 7, 1300, 0.9, 0.55), ("F#4", 48, 0.42, 7, 1900, 1.5, 0.6), ("G4", 54, 0.42, 7, 2300, 2.2, 0.6), ("C#4", 60, 0.4, 8, 3200, 3.2, 0.65),
    ):  # fmt: skip
        strings = bowed(pure(name), seconds, dice, players, bright, slide=climbs(begin, by), tremble=tremble)
        out += strings / np.sqrt((strings[:, -RATE * 9 :] ** 2).mean()) * 0.11 * strong * (0.12 * (begin == 0) + grows(begin))
    # A garage door, a hundred times as slow: that is what metal has to say to it.
    metal = passage("strasbourg_garage", 142.3, 3.0).mean(0)
    groan = drawn_out(turned(metal, 0.5), seconds, dice, 0.6)
    out += groan / np.sqrt((groan**2).mean()) * 0.10 * grows(34, 2.4)
    # At first it is far away and dull, and comes nearer and brighter.
    out = warm(out, 28, 9000, 1)
    near = Track(seconds)
    near.add(out)
    near.in_room(room(3.8, 25, 2400), 0.55, 0.8)
    grown = near.sound * 10 ** (np.interp(t, [0, 20, 45, 65, 78, 80], [0, -1, -2.5, -2, 0, 0]) / 20)
    return edges(as_loud(grown, -19, 0.93), 1.5, 0.05)


def road(bamboo):
    """The night drive: a pulse that has all the time in the world."""
    seconds, dice, beat = 120, np.random.default_rng(15), 0.75
    pulse, near, far = (Track(seconds, ring=True) for _ in range(3))
    player, distant = Player(near, bamboo, 5), Player(far, bamboo, 6)
    roots = ["F#2"] * 4 + ["D2"] * 2 + ["E2"] * 2 + ["F#2"] * 4 + ["A2"] * 2 + ["E2"] * 2
    for step in range(320):
        bar, eighth = step // 8, step % 8
        name = roots[bar % 16] if bar < 32 else "F#2"
        strong = (1.0, 0.42, 0.55, 0.85, 0.40, 0.52, 0.75, 0.45)[eighth]
        tone = plucked(pure(name), 0.55, 260 + 420 * (0.5 - 0.5 * np.cos(2 * np.pi * step / 320 * 3)) * strong)
        pulse.put(tone, step * beat / 2 + dice.normal(0, 0.003), strong * dice.uniform(0.92, 1.06) * 0.5, 0.12 * (-1) ** step)
    for bar in range(40):
        # A big tube on the first beat, and a small one that leans against it.
        player.strike(bar * 3.0, "F#1" if roots[bar % 16] != "D2" else "A1", 0.75, 0.0, 0.006)
        if bar % 4 == 3:
            player.strike(bar * 3.0 + 2.25, "E2", 0.35, -0.3, 0.008)
            player.strike(bar * 3.0 + 2.62, "F#2", 0.3, 0.3, 0.008)
    # Far away the tune, but never its end.
    for bar, notes in ((6, TUNE[:4]), (14, OPEN[:3]), (22, TUNE[:4]), (30, OPEN), (36, TUNE[:2])):
        for when, name in notes:
            distant.strike(bar * 3.0 + when * beat * 2, f"{name}3", 0.95, dice.uniform(-0.5, 0.5), 0.02)
    pad = chords(seconds, [(0, "F#2 C#2"), (12, "D2 A2 E3"), (18, "E2 B2"), (24, "F#2 C#2 A3"), (36, "A2 E3"), (42, "E2 B2 F#3"), (48, "F#2 C#2 E3"),
                           (60, "D2 A2 F#3"), (66, "E2 B2"), (72, "F#2 C#2 A3"), (84, "A2 E3 B3"), (90, "E2 B2 F#3"), (96, "F#2 C#2")], bamboo, dice, 430, ring=True)  # fmt: skip
    t = np.arange(pulse.count) / RATE
    near.add(deep("F#1", 0.05 + 0.03 * np.sin(2 * np.pi * t / 24), dice, ring=True))
    high = bowed(pure("C#4"), seconds, dice, 6, 1500, ring=True) * np.interp(t, [0, 50, 62, 80, 92, 120], [0, 0, 1, 1, 0, 0])
    pad += high / np.abs(high).max() * 0.03
    near.add(pulse.in_room(room(1.6, 26, 900), 0.35).sound)
    return sealed(near, far, pad, room(4.8, 27, 2000), seconds, -20, 7, 0.22)


def plucked(pitch, seconds, bright):
    """A soft, dark pluck: two strings beside each other, damped by a hand."""
    t = time(seconds)
    turns = pitch * t
    tone = np.interp(turns % 1.0, np.linspace(0, 1, 4097), studio.string(24)) + np.interp((turns * 1.004 + 0.3) % 1.0, np.linspace(0, 1, 4097), studio.string(24))
    sharp, dull = warm(tone, 30, bright * 1.8, 1), warm(tone, 30, bright * 0.6, 1)
    open_ = np.exp(-t / 0.09)
    return edges((sharp * open_ + dull * (1 - open_)) * np.exp(-t / 0.24), 0.006, 0.08) * 0.35


def tomorrow(bamboo):
    """The notes of the beginning, opening like a sunrise. The gong strikes at 48 seconds."""
    seconds, tail, dice = 48, 4, np.random.default_rng(16)
    whole = seconds + tail
    near, far = Track(whole), Track(whole)
    player, distant = Player(near, bamboo, 7), Player(far, bamboo, 8)
    for at, note, strong in ((1, "C#3", 0.45), (2.75, "B3", 0.4), (3.5, "E3", 0.45), (6.5, "F#3", 0.45), (8, "A3", 0.5)):
        player.strike(at, note, strong)
    # First light on the mountain of his home.
    for begin, tune, strong, high in ((10, TUNE, 0.72, 0.26), (18, HOME, 0.76, 0.34)):
        player.tune(tune, begin, 3, strong)
        distant.tune(tune, begin, 4, high)
    # He talks in his sleep: only two notes answer.
    for at, note, strong in ((27.2, "E3", 0.36), (29.6, "F#3", 0.34)):
        player.strike(at, note, strong)
    # At the end the tune takes twice as long, on all instruments, and stops before its last note.
    for (when, name), grown in zip(TUNE[:4], (0.68, 0.72, 0.8, 1.0)):
        for octave, strong in ((2, 0.8), (3, 0.9), (4, 0.6)):
            player.strike(32 + when * 2, f"{name}{octave}", strong * grown)
    # A last time in its own tempo, and now it comes home: the gong is its A.
    for octave, strong in ((3, 1.0), (4, 0.9)):
        player.tune(TUNE[:4], 44, octave, strong, 0.8)
    distant.glitter(32, 48, ("E4", "F#4", "A4", "B4"), 0.21, ((32, 0.15), (36, 0.7), (41, 1.2), (47, 2.8), (48, 2.8)))
    for at, note in ((10, "A2"), (14, "F#2"), (18, "A2"), (22, "A2"), (44, "E2")):
        player.strike(at, note, 0.6)
    changes = [(0, "A2 E3"), (10, "A2 E3 B3"), (14, "F#2 C#2 E3 A3"), (18, "D2 A2 F#3 C#3"), (22, "A2 E3 A3"), (26, "F#2 C#2 E3"),
               (32, "D2 A2 F#3 C#3 E4 A4"), (40, "E2 B2 E3 B3 F#4 B4")]  # fmt: skip
    pad = chords(whole, changes, bamboo, dice, 650)
    bright = chords(whole, [(at, " ".join(it for it in notes.split() if it[-1] in "34")) for at, notes in changes], bamboo, dice, 2400)
    pad = pad * line(whole, (0, 0.0), (4, 0.4), (10, 0.8), (23, 1.0), (27, 0.55), (31, 0.6), (37, 1.2), (43, 2.0), (47.5, 3.6), (48.6, 0.6), (52, 0.0))
    pad += bright * line(whole, (0, 0.0), (10, 0.0), (22, 0.4), (27, 0.1), (31, 0.15), (37, 0.8), (43, 1.8), (47.5, 4.5), (48.4, 0.5), (52, 0.0))
    swell = line(whole, (0, 0.0), (30, 0.0), (36, 0.025), (42, 0.06), (47.5, 0.14), (48.5, 0.02), (52, 0.0))
    near.add(deep("E1", swell * (time(whole) > 0), dice))
    return sealed(near, far, pad, room(4.8, 28, 3200), whole, -20)


def gong(bamboo):
    """One stroke on the greatest gong. Its two lowest tones lie a little less than an octave apart, and
    from that comes its slow beat. The high ones wake up only after the stroke."""
    seconds, dice = 12, np.random.default_rng(17)
    t = time(seconds)
    low = pure("A1")
    out = np.zeros((2, len(t)))
    slow_beat = 1.9
    for pitch, strong, wakes, rings in ((low, 1.0, 0.012, 9.0), (2 * low - slow_beat, 0.62, 0.02, 7.0), (2 * low, 0.40, 0.03, 6.0), (low / 2, 0.55, 0.35, 5.0)):
        out += strong * (1 - np.exp(-t / wakes)) * np.exp(-t / rings) * np.sin(2 * np.pi * pitch * (t - 0.0006 * np.exp(-t / 0.2)) + dice.uniform(0, 6))
    # Some eighty more, out of tune with each other, each with its own twin.
    for pitch in np.sort(low * dice.uniform(2.6, 48, 84) ** 1.0):
        above = pitch / low
        strong = 0.16 * above**-0.72 * dice.uniform(0.3, 1.0)
        wakes, rings = 0.02 + 0.10 * above**0.35 * dice.uniform(0.5, 1.5), 5.5 * above**-0.62 * dice.uniform(0.6, 1.3)
        curve = strong * (1 - np.exp(-t / wakes)) * np.exp(-t / rings)
        for ear in range(2):
            twin = pitch * (1 + dice.uniform(0.0004, 0.004))
            out[ear] += curve * (np.sin(2 * np.pi * pitch * t + dice.uniform(0, 6)) + 0.7 * np.sin(2 * np.pi * twin * t + dice.uniform(0, 6)))
    # The mallet is as big as a head and soft: the biggest tube of the bamboo, once more an octave lower.
    knock = turned(bamboo.note("A3", 1.0), 0.25)
    out[:, : min(len(knock), len(t))] += knock[: len(t)] * 2.2
    out += deep("A1", 0.55 * (1 - np.exp(-t / 0.9)) * np.exp(-t / 4.5), dice)
    struck = Track(seconds)
    struck.add(warm(out, 24, 7000, 1))
    struck.in_room(room(6.5, 29, 2600), 0.35)
    return edges(as_loud(struck.sound, -11, 0.95), 0.001, 1.6)


def sealed(near, far, pad, hall, seconds, loud, under=6.0, wet=0.42):
    """All layers of a piece in their room. The strings stay so many decibels `under` the bamboo:
    it tells the story, and they are only the air around it."""
    near.in_room(hall, wet)
    far.in_room(hall, 1.1, 0.55)
    pad = pad * 10 ** ((studio.loudness(near.sound) - under - studio.loudness(pad)) / 20)
    near.add(far.sound, 0.65)
    near.add(pad)
    sound = filtered(near.sound, band(30, 14_000, 1), near.ring)
    return as_loud(sound if near.ring else edges(sound, 0.01, 0.6), loud)


# Chapter 1. Its tune is the same, but nobody shares it with anybody: one string, played by a hand.


def lute(note, seconds, strong, dice):
    """A nylon string, plucked with the flesh of a finger. The higher its overtones, the sooner they are
    gone, and it swings in two directions, of which one rings for longer than the other."""
    t = time(seconds)
    hertz = pure(note)
    # It is a little sharp while it still swings far, and after a while the left hand lets it live.
    alive = np.clip((t - 0.45) / 0.8, 0, 1) * np.sin(2 * np.pi * 5.1 * t + dice.uniform(0, 6))
    turns = np.cumsum(hertz * 2 ** ((9 * strong * np.exp(-t / 0.05) + 5 * alive + dice.normal(0, 1.5)) / 1200)) / RATE
    tone = np.zeros(len(t))
    for k in range(1, int(min(36, 8500 / hertz)) + 1):
        own = k * np.sqrt(1 + 5e-5 * k * k)
        pitch = own * hertz
        loud = np.abs(np.sin(k * np.pi * 0.21)) / k**0.9 * np.exp(-pitch / (900 + 2400 * strong))
        gone = 0.42 + pitch / 850 + (pitch / 2500) ** 2
        for beside, share, slower in ((1.0, 0.72, 1.0), (1.0006, 0.28, 0.42)):
            tone += loud * share * np.exp(-t * gone * slower) * np.sin(2 * np.pi * turns * own * beside + dice.uniform(0, 6) * (beside > 1))
    # The finger on the string, and the wood that answers it.
    skin = warm(dice.standard_normal(len(t)), 1400, 5200, 1) * np.exp(-t / 0.006) * 0.05
    wood = np.sin(2 * np.pi * 108 * t) * np.exp(-t / 0.045) * 0.20 + np.sin(2 * np.pi * 214 * t) * np.exp(-t / 0.03) * 0.10
    sound = filtered(tone + skin + wood, lambda f: band(65, 7000, 1)(f) * studio.bell(108, 4, 0.35)(f) * studio.bell(214, 4, 0.3)(f) * studio.bell(430, 3, 0.4)(f) * studio.bell(2600, -3, 0.6)(f))
    return edges(sound, 0.0025, min(0.5, seconds / 4)) * strong


class Hand:
    """Whoever plays the lute alone, in no hurry."""

    def __init__(self, track, seed):
        self.track, self.dice = track, np.random.default_rng(seed)

    def pluck(self, at, note, strong=0.6, long=4.5):
        self.track.put(lute(note, long, strong, self.dice), at + self.dice.normal(0, 0.012), 1.0, -0.12)

    def tune(self, notes, begin, octave, strong, beat):
        for number, (when, name) in enumerate(notes):
            self.pluck(begin + when * beat, f"{name}{octave}", strong * (1.0, 0.72, 0.85, 0.8, 0.95)[number])


def nobody(bamboo):
    """The boat home leaves without him. The tune of the beginning on one string, and nobody answers. Its
    last note comes at 46.9 seconds, together with the gong of the film."""
    seconds, dice = 58, np.random.default_rng(31)
    near, far = Track(seconds), Track(seconds)
    hand, distant = Hand(near, 32), Player(far, bamboo, 33)
    hand.tune(TUNE[:4], 2.6, 3, 0.72, 1.16)
    hand.pluck(9.7, "A2", 0.55, 6)
    hand.tune(OPEN, 10.9, 3, 0.62, 1.16)
    # Two men talk: single notes in between, with much room around them.
    for at, note, strong in ((17.4, "F#2", 0.5), (20.6, "C#3", 0.4), (21.5, "B3", 0.34), (25.2, "D2", 0.5), (27.9, "A3", 0.36), (28.8, "F#3", 0.34), (33.0, "E2", 0.5), (35.6, "B3", 0.4), (36.4, "E3", 0.36)):
        hand.pluck(at, note, strong, 5.5)
    # He puts the ticket away, and it begins once more. This time it comes home.
    beat = 1.48
    hand.tune(TUNE[:4], 46.9 - 5 * beat, 3, 0.7, beat)
    hand.pluck(46.9 - 5 * beat, "D2", 0.45, 6)
    hand.pluck(46.9 - beat - 0.02, "E2", 0.45, 6)
    hand.pluck(46.9, "A3", 0.8, 8)
    hand.pluck(46.9, "A2", 0.7, 9)
    # Far away over the water, where the boat goes, the bamboo of the prologue.
    for at, note, strong in ((8.6, "A4", 0.10), (16.4, "E4", 0.10), (30.4, "C#4", 0.09), (31.1, "B4", 0.07), (50.4, "C#4", 0.16), (51.9, "B4", 0.12), (52.5, "E4", 0.13)):
        distant.strike(at, note, strong, 0.45, 0.03)
    pad = chords(seconds, [(0, "F#2 C#2"), (9.7, "D2 A2"), (17.4, "F#2 C#2 E3"), (25.2, "D2 A2 F#3"), (33, "E2 B2"), (39.5, "D2 A2 E3"), (45.4, "E2 B2"), (46.9, "A2 E3 C#3")], bamboo, dice, 420)
    pad = pad * line(seconds, (0, 0.0), (6, 0.35), (16, 0.6), (30, 0.6), (40, 0.85), (46, 1.2), (48, 1.5), (54, 0.8), (58, 0.0))
    return sealed(near, far, pad, room(3.2, 34, 2600), seconds, -22, 9, 0.24)


def shaken(dice, strong):
    """Dry rice in a small box."""
    t = time(0.16)
    out = np.zeros((2, len(t)))
    for _ in range(int(60 * strong) + 20):
        at = int(abs(dice.normal(0.018, 0.016)) * RATE)
        grain = dice.standard_normal(90) * np.exp(-np.arange(90) / 14) * dice.uniform(0.3, 1.0)
        out[dice.integers(2), at : at + 90] += grain
    return edges(warm(out, 3200, 9500, 1), 0.002, 0.05) * strong * 0.09


def rice(bamboo):
    """Ibu Komang. The same notes, but they have work to do: short, dry and a little crooked, and now and
    then everybody waits for one beat to see whether he eats up."""
    beat = 60 / 104
    bars = 16
    seconds, dice = bars * 4 * beat, np.random.default_rng(41)
    near, far = Track(seconds, ring=True), Track(seconds, ring=True)
    short = lambda note, strong, long=0.17: edges(bamboo.pair(note, strong)[..., : studio.samples(long)], 0.001, long * 0.7)
    knock = edges(warm(bamboo.note("A4", 0.6), 1100, 4500)[: RATE // 9], 0.0005, 0.07)
    # Off the beat it comes a little late, as walking does.
    when = lambda bar, at: (bar * 4 + at + 0.09 * ((at * 2) % 2 == 1)) * beat + dice.normal(0, 0.005)
    basses = ["A2 E2", "A2 E2", "F#2 C#2", "E2 B2", "A2 E2", "D2 A2", "E2 B2", "A2 -", "A2 E2", "A2 C#2", "F#2 C#2", "D2 F#2", "E2 B2", "E2 E2", "A2 E2", "A2 -"]
    above = ["C#4 E4", "C#4 E4", "A3 E4", "B3 E4", "C#4 E4", "A3 F#4", "B3 E4", "- -", "C#4 E4", "C#4 E4", "A3 C#4", "A3 F#4", "B3 E4", "B3 -", "- E4", "- -"]
    for bar in range(bars):
        for at, name in zip((0, 2), basses[bar].split()):
            if name != "-":
                near.put(plucked(pure(name), 0.42, 620) * 0.42, when(bar, at), dice.uniform(0.92, 1.05), -0.15)
        for at, name in zip((1, 3), above[bar].split()):
            if name != "-":
                near.put(short(name, 0.34, 0.10), when(bar, at), 0.8, 0.4)
        for at in (0.5, 1.5, 2.5, 3.5) if bar % 8 != 7 else (0.5,):
            near.put(shaken(dice, 0.5 if at != 1.5 else 0.8), when(bar, at), 4.0, 0.55)
    # The tune hops, and stumbles over its own feet.
    hops = {
        0: [(0, "C#4"), (0.5, "B3"), (1, "E3"), (2.5, "F#3"), (3, "A3")],
        2: [(0, "C#4"), (0.5, "B3"), (1, "F#3"), (2, "E3"), (2.5, "E3")],
        4: [(0, "C#4"), (0.5, "B3"), (1, "E3"), (2.5, "F#3"), (3, "A3"), (3.5, "B3")],
        5: [(0, "C#4"), (1, "A3"), (2, "F#3"), (2.5, "A3")],
        6: [(0, "B3"), (0.5, "A3"), (1, "F#3"), (2, "E3"), (3, "F#3")],
        7: [(0, "A3")],
        8: [(0, "E4"), (0.5, "C#4"), (1, "B3"), (2.5, "C#4"), (3, "E4")],
        10: [(0, "F#4"), (0.5, "E4"), (1, "C#4"), (2, "B3"), (2.5, "A3")],
        11: [(0.5, "F#3"), (1, "A3"), (1.5, "B3"), (2, "A3")],
        12: [(0, "B3"), (0.5, "B3"), (1, "E3"), (2.5, "B3"), (3, "E3")],
        13: [(1, "E4"), (1.5, "C#4"), (2, "B3"), (2.5, "A3"), (3, "F#3"), (3.5, "E3")],
        14: [(0, "A3")],
    }
    for bar, notes in hops.items():
        for number, (at, name) in enumerate(notes):
            near.put(short(name, 0.72 if number == 0 else 0.58, 0.30 if at == int(at) else 0.2), when(bar, at), 1.0, 0.05)
    # Wood on wood, where the tune has nothing to say.
    for bar, at, loud in ((1, 1, 0.8), (1, 1.5, 0.6), (1, 2.5, 0.9), (3, 0.5, 0.6), (3, 1, 0.9), (3, 3, 0.8), (3, 3.5, 0.6), (7, 2, 1.0), (7, 2.5, 0.8), (9, 1, 0.8), (9, 1.5, 0.6), (9, 2.5, 0.9), (14, 2, 0.8), (14, 2.5, 0.6), (15, 0, 1.0), (15, 0.5, 0.8), (15, 1.5, 1.0)):
        near.put(knock, when(bar, at), 5.5 * loud, -0.45)
    near.in_room(room(0.55, 42, 4200, 0.006), 0.20)
    return as_loud(filtered(near.sound, band(45, 13_000, 1), ring=True), -20)


def under(bamboo):
    """Under water, for a car that floats and sinks. One long, low note of the night on the road: it
    swells, and thins out until only a thread of it is left. There is nothing else in it, so it can
    end at any moment."""
    seconds, dice = 30, np.random.default_rng(51)
    out = np.zeros((2, studio.samples(seconds)))
    even = lambda sound: sound / np.sqrt((sound**2).mean())
    # Two of everything, a little apart: together they come and go like slow waves.
    for beside, much in ((1.0, 1.0), (1.0065, 0.7)):
        swell = line(seconds, (0, 0.0), (4, 0.25), (13, 1.0), (19, 0.5), (25, 0.0), (30, 0.0))
        low = deep("F#1", swell, dice)
        out += np.interp(time(seconds) * beside, time(seconds), low, right=0.0) * 0.20 * much
    for name, players, bright, much, points in (
        ("F#2", 8, 380, 0.11, ((0, 0.0), (1.5, 0.3), (6, 0.5), (13, 1.0), (18, 0.7), (24, 0.15), (28, 0.0), (30, 0.0))),
        ("F#3", 7, 600, 0.07, ((0, 0.0), (5, 0.0), (9, 0.4), (14, 1.0), (19, 0.6), (25, 0.1), (28, 0.0), (30, 0.0))),
    ):
        out += even(bowed(pure(name), seconds, dice, players, bright)) * much * line(seconds, *points)
    for name, beside, much, points in (
        ("F#3", 1.0, 0.09, ((0, 0.0), (2, 0.2), (8, 0.5), (15, 1.0), (21, 0.6), (27, 0.2), (30, 0.0))),
        ("F#3", 1.003, 0.06, ((0, 0.0), (2, 0.2), (8, 0.5), (15, 1.0), (21, 0.6), (27, 0.2), (30, 0.0))),
        ("F#4", 1.0, 0.05, ((0, 0.0), (7, 0.0), (12, 0.3), (16, 0.8), (22, 0.7), (27, 0.4), (30, 0.0))),
    ):
        glass = drawn_out(turned(bamboo.note(name, 0.6), beside), seconds, dice, begin=0.05, end=0.3)
        out += even(glass) * much * line(seconds, *points)
    near = Track(seconds)
    near.add(warm(out, 30, 2600, 1))
    near.in_room(room(5.5, 52, 1600), 0.5, 0.8)
    return edges(as_loud(near.sound, -22), 0.5, 1.0)


# Lex's piece, "The big room": what he played to ten thousand people in a field, years ago. It has the
# five notes of the island without knowing it, and its tune waits for its A as Rafael's does.

# So long is a beat, at 138 of them a minute, and so many bars has the piece. Then it begins again.
BEAT, BARS = 60 / 138, 24
# From which bar on the tune waits, everything gathers, it opens, and it calms down again.
WAITS, GATHERS, OPENS, CALMS = 0, 8, 12, 20
# One chord for every bar, and its bass.
CHORDS = [("F#2", "F#3 A3 C#3 F#4"), ("D2", "F#3 A3 D4 F#4"), ("A2", "E3 A3 C#3 E4"), ("E2", "E3 G#3 B3 E4")]
# The tune as (bar, eighth, note, eighths): first it only asks, then it has its answer.
ASKS = [(0, 0, "C#4", 3), (0, 3, "E5", 3), (0, 6, "F#5", 8), (1, 6, "E5", 2), (2, 0, "C#4", 3), (2, 3, "E5", 3), (2, 6, "F#5", 6), (3, 4, "E5", 2), (3, 6, "B4", 2)]
ANSWERS = [(0, 0, "C#4", 3), (0, 3, "E5", 3), (0, 6, "F#5", 2), (1, 0, "A5", 3), (1, 3, "F#5", 3), (1, 6, "E5", 2),
           (2, 0, "C#4", 3), (2, 3, "E5", 3), (2, 6, "A5", 2), (3, 0, "B5", 3), (3, 3, "A5", 3), (3, 6, "F#5", 2)]  # fmt: skip
HOMEWARDS = ANSWERS[:9] + [(3, 0, "B5", 2), (3, 2, "C#5", 4), (3, 6, "A5", 6)]


def saws(hertz, seconds, dice, wide=16.0):
    """Seven sawtooth waves beside each other, as the synthesisers of those years had them."""
    t, round_ = time(seconds), np.linspace(0, 1, 4097)
    wave_ = sum(np.sin(2 * np.pi * k * round_) / k for k in range(1, int(15_000 / hertz) + 1))
    out = np.zeros((2, len(t)))
    for voice in range(7):
        turns = hertz * 2 ** ((wide * (voice - 3) / 3 + dice.normal(0, 1.5)) / 1200) * t + dice.random()
        angle = (1 + 0.3 * (voice - 3) * (-1) ** voice) * np.pi / 4
        out += np.array([[np.cos(angle)], [np.sin(angle)]]) * np.interp(turns % 1.0, round_, wave_) * (1.0 if voice == 3 else 0.7)
    return out / 3


def kick():
    """The bass drum of a machine: a tone that falls from where a small loudspeaker still plays it,
    and a click."""
    t = time(0.32)
    tone = np.sin(2 * np.pi * np.cumsum(47 + 190 * np.exp(-t / 0.028)) / RATE) * np.exp(-t / 0.13)
    click = warm(np.random.default_rng(71).standard_normal(len(t)) * np.exp(-t / 0.004), 1000, 6000, 1) * 0.7
    return edges(np.tanh(2.2 * tone) * 0.7 + click, 0.0005, 0.05)


def clap(dice, seconds=0.25, hands=4):
    """Hands, or what a machine takes for them: a few bursts close together."""
    t = time(seconds)
    shape = sum(np.exp(-np.maximum(t - 0.011 * hand, 0) / (0.012 if hand < hands - 1 else 0.06)) * (t >= 0.011 * hand) for hand in range(hands))
    return edges(warm(dice.standard_normal((2, len(t))), 900, 5500, 1) * shape, 0.0005, 0.05) * 0.5


def people(seconds, loud, dice):
    """Ten thousand people in a field. Their roar is the surf of Martinique between the pitches of open
    mouths; above it single ones shout and whistle. `loud` says how much of them there is, from 0 to 1."""
    count, mix = studio.samples(seconds), 3 * RATE
    surf = passage("martinique_surf", 62, seconds + 3)
    mouths = lambda f: band(280, 4500, 1)(f) * studio.bell(650, 7, 0.45)(f) * studio.bell(1250, 5, 0.35)(f) * studio.bell(2900, 6, 0.35)(f)
    surf = filtered(surf / np.sqrt((surf**2).mean()), mouths)
    fade = np.sin(np.linspace(0, np.pi / 2, mix))
    roar = surf[:, :count].copy()
    roar[:, :mix] = roar[:, :mix] * fade + surf[:, count : count + mix] * fade[::-1]
    out = Track(seconds, ring=True)
    out.add(roar * (0.25 + 0.75 * loud) * 0.14)
    # Whoever shouts does it when the others do.
    for at in dice.choice(count, 110, p=loud**2 / (loud**2).sum()) / RATE:
        long = dice.uniform(0.7, 2.2)
        s = time(long)
        pitch = dice.uniform(300, 760) * 2 ** ((4 * np.minimum(s / 0.3, 1) - 3 * np.maximum(s - long + 0.5, 0) / 0.5 + 0.3 * np.sin(2 * np.pi * 5.5 * s)) / 12)
        turns = np.cumsum(pitch) / RATE
        voice = sum(np.sin(2 * np.pi * k * turns + dice.uniform(0, 6)) / k**1.3 for k in range(1, 7)) * np.sin(np.pi * s / long) ** 2
        out.put(filtered(voice, mouths), at, 0.022 * dice.uniform(0.4, 1.0), dice.uniform(-0.9, 0.9))
    for at in dice.choice(count, 14, p=loud**4 / (loud**4).sum()) / RATE:
        s = time(dice.uniform(0.18, 0.45))
        pitch = dice.uniform(1900, 2900) * (1 + 0.35 * (s / s[-1]) ** 2)
        out.put(np.sin(2 * np.pi * np.cumsum(pitch) / RATE) * np.sin(np.pi * s / s[-1]) ** 0.7, at, 0.012 * dice.uniform(0.5, 1.0), dice.uniform(-0.9, 0.9))
    return out.sound * (0.8 + 0.25 * slowly(seconds, 2.5, dice, ring=True))


def record():
    """The piece as it is on Lex's record, going round. 8 bars the tune only asks, over a drum and a
    crowd that claps along. 4 bars everything gathers. Then it opens for 8 bars, and calms down for 4."""
    bar, eighth = 4 * BEAT, BEAT / 2
    seconds, dice = BARS * bar, np.random.default_rng(61)
    count = studio.samples(seconds)
    t = np.arange(count) / RATE
    at_bar = t / bar
    drums, bass, pad, lead, crowd = (Track(seconds, ring=True) for _ in range(5))
    drum, hands = kick(), clap(dice)
    for beat in range(BARS * 4):
        now, bar_ = beat * BEAT, beat // 4
        # In the last bar before it opens, the drum holds its breath.
        if bar_ != OPENS - 1:
            drums.put(drum, now, 1.0 if OPENS <= bar_ < CALMS + 2 else 0.8 if GATHERS <= bar_ < OPENS else 0.6)
        if beat % 2 and (4 <= bar_ < OPENS - 1 or bar_ >= OPENS):
            drums.put(hands, now, 0.8 if OPENS <= bar_ < CALMS else 0.45)
        if OPENS <= bar_ < CALMS + 2:
            hat = warm(dice.standard_normal((2, RATE // 8)), 6500, 14_000, 1) * np.exp(-time(0.125) / 0.035)
            drums.put(edges(hat, 0.0005, 0.02), now + eighth, 0.16)
            # The bass answers the drum between the beats.
            s, root = time(0.19), pure(CHORDS[bar_ % 4][0])
            note = np.tanh(1.5 * (np.sin(2 * np.pi * root * s) + 0.5 * np.sin(4 * np.pi * root * s) + 0.25 * np.sin(6 * np.pi * root * s)))
            bass.put(edges(note, 0.004, 0.04), now + eighth, 0.5)
    # A drum roll that gets twice as fast in every bar, and air that rises with it.
    for bar_, each in ((GATHERS, 4), (GATHERS + 1, 8), (GATHERS + 2, 16), (GATHERS + 3, 32)):
        for step in range(each - (2 if each == 32 else 0)):
            share = (bar_ - GATHERS + step / each) / 4
            snare = warm(dice.standard_normal((2, RATE // 10)), 500 + 900 * share, 7000, 1) * np.exp(-time(0.1) / (0.05 - 0.03 * share))
            drums.put(edges(snare, 0.0005, 0.02), bar_ * bar + step * bar / each, 0.10 + 0.2 * share**1.5)
    rises = np.clip((at_bar - GATHERS - 2) / 1.9, 0, 1) * (at_bar < OPENS)
    air = warm(dice.standard_normal((2, count)), 300, 9000, 1, ring=True)
    drums.add((filtered(air, band(400, 1400, 1), ring=True) * (1 - rises) + filtered(air, band(2500, 9000, 1), ring=True) * rises) * rises**2 * 0.18)
    crash = warm(dice.standard_normal((2, 2 * RATE)), 3000, 13_000, 1) * np.exp(-time(2.0) / 0.5)
    drums.put(edges(crash, 0.001, 0.3), OPENS * bar, 0.35)
    # The chords: thin and far away while the tune asks, wide open with its answer.
    for bar_ in range(BARS):
        chord = sum(saws(pure(name), bar + 0.05, dice) for name in CHORDS[bar_ % 4][1].split())
        pad.put(edges(chord, 0.01, 0.05), bar_ * bar, 0.2)
    bright = np.interp(at_bar, [0, GATHERS, OPENS - 0.05, OPENS, CALMS, BARS], [0.0, 0.06, 0.5, 1.0, 1.0, 0.0])
    pad.sound = (warm(pad.sound, 60, 600, 1, ring=True) * (1 - bright) + warm(pad.sound, 60, 6500, 1, ring=True) * bright).astype(np.float32)
    # The tune. While it only asks, it is far away, dull and alone.
    def sings(notes, first, octaves, strong):
        for bar_, at, name, long in notes:
            s = time(long * eighth * 0.94)
            tone = sum(saws(pure(name) / 2**octave, len(s) / RATE, dice, 18) * much for octave, much in octaves)
            lead.put(edges(tone * (0.6 + 0.4 * np.exp(-s / 0.12)), 0.004, 0.05), (first + bar_) * bar + at * eighth, strong)

    sings(ASKS, WAITS, ((0, 1.0),), 0.42)
    sings(ASKS, WAITS + 4, ((0, 1.0), (1, 0.4)), 0.46)
    for bar_ in range(GATHERS, OPENS):
        sings(ANSWERS[:3], bar_, ((0, 1.0), (1, 0.5)), 0.6)
    sings(ANSWERS, OPENS, ((0, 1.0), (1, 0.6)), 1.0)
    sings(HOMEWARDS, OPENS + 4, ((0, 1.0), (1, 0.6)), 1.0)
    opens = np.interp(at_bar, [0, GATHERS, OPENS - 0.05, OPENS, CALMS + 0.6, CALMS + 1.5, BARS], [0.0, 0.0, 0.6, 1.0, 1.0, 0.0, 0.0])
    lead.sound = (warm(lead.sound, 100, 1100, 1, ring=True) * (1 - opens) + warm(lead.sound, 100, 7500, 1, ring=True) * opens).astype(np.float32)
    # Every note comes back three eighths later, from the other side, and once more.
    echo = np.roll(lead.sound[::-1], studio.samples(3 * eighth), axis=1) * 0.4 + np.roll(lead.sound, studio.samples(6 * eighth), axis=1) * 0.16
    lead.add(echo)
    # Ten thousand people: they wait with the tune, scream as the drum stops, and are all there when it opens.
    loud = np.interp(at_bar, [0, 2, GATHERS, OPENS - 1, OPENS - 0.1, OPENS + 0.5, OPENS + 3, CALMS, BARS], [0.55, 0.35, 0.4, 0.6, 1.0, 1.0, 0.6, 0.5, 0.55])
    crowd.add(people(seconds, loud, dice))
    for beat in range(BARS * 4):
        if beat % 2 and 4 <= beat // 4 < OPENS - 1:
            many = warm(dice.standard_normal((2, RATE // 4)), 900, 4200, 1) * np.exp(-(((time(0.25) - 0.07) / 0.035) ** 2))
            crowd.put(many, beat * BEAT - 0.07, 0.05)
    # Whatever is not the drum makes room for it on every beat, as it did on all records of those years.
    gives = np.interp(at_bar, [0, GATHERS, OPENS - 1, OPENS - 0.99, OPENS - 0.01, OPENS, CALMS + 2, BARS], [0.3, 0.5, 0.6, 0.0, 0.0, 0.8, 0.8, 0.3])
    pump = 1 - gives * np.exp(-(t % BEAT) / 0.12)
    wet = Track(seconds, ring=True)
    wet.add(lead.sound * 0.9 + pad.sound * 0.5 + drums.sound * 0.12)
    wet.in_room(room(2.8, 62, 3800), 0.35, 0.0)
    whole = drums.sound * 0.85 + (bass.sound * 0.9 + pad.sound * 0.7 + (lead.sound + wet.sound) * 0.75) * pump + crowd.sound * (0.5 + 0.5 * pump)
    return filtered(np.tanh(whole * 0.8) / 0.8, band(28, 15_000, 1), ring=True)


def bigroom_tape(bamboo):
    """The big room from a worn cassette, out of the one small loudspeaker of a player that somebody
    holds on his knees: no depth, no height, a motor that does not turn evenly, and hiss. It goes
    round, and opens after 20.9 seconds."""
    seconds, dice = BARS * 4 * BEAT, np.random.default_rng(64)
    sound = record().mean(0)
    t = np.arange(len(sound)) / RATE
    # The tape runs a little faster and slower, slowly with the reel and fast with the roller.
    turn = np.cumsum(0.58 * (1 + 0.25 * slowly(seconds, 1.5, dice, ring=True))) / RATE
    late = 0.0024 * np.sin(2 * np.pi * turn * round(turn[-1]) / turn[-1]) + 0.00003 * np.sin(2 * np.pi * round(9.3 * seconds) / seconds * t)
    sound = np.interp(t + late, t, sound, period=seconds)
    # Where the tape has lost its coat, the sound falls away for a moment.
    worn = np.ones(len(t))
    for at in dice.uniform(0, seconds, 5):
        worn *= 1 - dice.uniform(0.3, 0.6) * np.exp(-(((t - at) / dice.uniform(0.03, 0.09)) ** 2))
    curve = lambda f: band(250, 5200, 2)(f) * studio.bell(480, 5, 0.4)(f) * studio.bell(2400, 4, 0.4)(f)
    sound = filtered(np.tanh(sound / np.sqrt((sound**2).mean()) * worn * 0.65), curve, ring=True)
    sound = sound / np.sqrt((sound**2).mean())
    hiss = warm(dice.standard_normal(len(t)), 1800, 7500, 1, ring=True)
    return as_loud(sound + hiss / np.sqrt((hiss**2).mean()) * 0.035, -22, 0.8)


def bigroom(bamboo):
    """The big room as it is on the record, out of two loudspeakers in a hall that is full: the same tune as from
    the cassette, and now it is as large as the room. It goes round, and opens after 20.9 seconds."""
    return as_loud(record(), -20)


MUSIC = {"gold": gold, "waiting": waiting, "wall": wall, "today": today, "road": road, "tomorrow": tomorrow, "gong": gong, "nobody": nobody, "rice": rice, "under": under, "bigroom_tape": bigroom_tape,
         "bigroom": bigroom}
LOOPS = {"waiting", "wall", "road", "rice", "bigroom_tape", "bigroom", "dial", "ringtone", "dawn", "dig", "frogs", "hall"}
# What a film has to know: at which second something happens.
MOMENTS = {"gold": {"opens": 12.0, "tune with everybody": 44.0}, "tomorrow": {"gong": 48.0}, "nobody": {"home": 46.9}, "plane": {"overhead": 6.0},
           "bigroom_tape": {"opens": round(OPENS * 4 * BEAT, 2)}, "bigroom": {"opens": round(OPENS * 4 * BEAT, 2)},
           "rolls": {"in the water": effects.ROLLS}, "splash": {"hits": 0.04}, "clap": {"claps": 0.03}}


def index():
    rows = []
    for name in [*MUSIC, *effects.SOUNDS]:
        file = OUT / f"{name}.wav"
        if file.exists():
            with wave.open(str(file)) as it:
                row = {"name": name, "file": file.name, "seconds": round(it.getnframes() / it.getframerate(), 3), "loop": name in LOOPS}
            rows.append({**row, **({"moments": MOMENTS[name]} if name in MOMENTS else {})})
    (OUT / "index.json").write_text("[" + ",\n ".join(json.dumps(it) for it in rows) + "]\n")


def listen():
    """The music, and then the sounds, one after the other. Loops begin once more, so that their seam is heard too."""
    parts, at = [], 0.0
    for name in [*MUSIC, *effects.SOUNDS]:
        if name == "gong":
            continue
        sound = studio.kept(name)
        if name == "tomorrow":
            # As in the film: the gong is the last note.
            sound = np.pad(sound, ((0, 0), (0, studio.samples(MOMENTS[name]["gong"] + 12) - sound.shape[1])))
            sound[:, -studio.samples(12) :] += studio.kept("gong")
        if name in LOOPS:
            again = min(studio.samples(8), sound.shape[1])
            sound = edges(np.concatenate([sound, sound[:, :again]], axis=1), 0.001, 2.0)
        print(f"{int(at // 60)}:{int(at % 60):02d} {name}")
        parts += [sound, np.zeros((2, studio.samples(1.5)))]
        at += sound.shape[1] / RATE + 1.5
    whole = OUT.parent / "listen-music.wav"
    studio.measure.write(whole, np.concatenate(parts, axis=1), RATE)
    subprocess.run(["afconvert", "-f", "m4af", "-d", "aac", "-b", "192000", str(whole), str(whole.with_suffix(".m4a"))], check=True)
    whole.unlink()


def make(name):
    keep(name, (MUSIC.get(name) or effects.SOUNDS[name])(Bamboo()))


def main():
    words = sys.argv[1:]
    if words == ["--listen"]:
        return listen()
    if unknown := [it for it in words if it not in MUSIC and it not in effects.SOUNDS]:
        sys.exit(f"there is no {', '.join(unknown)}, only {', '.join([*MUSIC, *effects.SOUNDS])}")
    # The first one cuts the bamboo out of its recording, for all others.
    Bamboo()
    with ProcessPoolExecutor(2) as pool:
        list(pool.map(make, words or [*MUSIC, *effects.SOUNDS]))
    index()


if __name__ == "__main__":
    main()
