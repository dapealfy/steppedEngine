#!/usr/bin/env python3
"""The DJ set of La Selva: songs of the radio that are under CC BY 4.0, remixed. Of each song the voice is kept, and a
little of its own instruments high above; drums, bass, chords and everything else are the calculated instruments of
music.py, played to the chords of the song. One song runs into the next, and the last one into the first.

    python3 scripts/club/remix.py STEMS [PICTURE.png]

STEMS is what vocals.py writes: for every song `NAME-voice.npy` and `NAME-rest.npy`, two channels at 44,100 Hz, as fast as
this set, with a beat at the first sample. It writes assets/club/set.mp3, which prepare-assets puts into the library."""

import subprocess
import sys
from pathlib import Path

import numpy as np

import music

RATE = music.RATE
# Samples in a beat: 124 beats a minute. crates/play/src/hearing/tune.rs has to know it, for the dancers.
BEAT = 21_340
# Eight bars without the voice, sixteen of a verse, eight without a kick, sixteen with everything.
FORM = [("groove", 8), ("verse", 16), ("break", 8), ("drop", 16)]
LONG = sum(it[1] for it in FORM)
OUT = Path(__file__).resolve().parents[2] / "assets" / "club" / "set.mp3"
NOTES = {name: number for number, name in enumerate("C C# D Eb E F F# G Ab A Bb B".split())}

# For every song: the beat that its first bar begins with, the bar where the verse begins and the one where the break
# does (the drop goes on from there), the chords of those bars, one a bar and four bars a row, and how the bass goes.
SONGS = [
    {"name": "mise", "first": 0, "verse": 12, "break": 76, "bass": "rolls",
     "verse_chords": "Am F Em Am | Am F Em Am | Am F Em Am | F Dm Em Am", "break_chords": "Em Em Am Em | Am Em Em G",
     "drop_chords": "Am F Dm Em | Am F Dm G | Am F Dm G | Am F Dm G"},
    {"name": "tune", "first": 3, "verse": 48, "break": 64, "bass": "jumps",
     "verse_chords": "G Dm F C | G Dm F C | G Dm F C | G Dm F C", "break_chords": "G Dm F C | G Dm F G",
     "drop_chords": "G Dm F C | G Dm F C | G Dm F C | G Dm F C"},
    {"name": "happy", "first": 1, "verse": 8, "break": 52, "bass": "between",
     "verse_chords": "Bb Eb Bb F | Gm Eb Bb F | Gm Eb Bb F | Gm Eb Bb F", "break_chords": "Gm Eb Bb F | Gm Gm Bb Bb",
     "drop_chords": "Eb Eb Gm Gm | Bb Bb F F | Eb Eb Gm Gm | Bb Bb F F"},
    {"name": "good", "first": 0, "verse": 44, "break": 60, "bass": "rolls",
     "verse_chords": "A E A E | A E D A | D A D A | D A A A", "break_chords": "A A A D | D D A A",
     "drop_chords": "A E A E | A E A E | A E A E | A E A E"},
]
# When the bass plays in a bar, in sixteenths: the step, how long, and how much higher than the root.
BASSES = {
    "between": [(2, 1.7, 0), (6, 1.7, 0), (10, 1.7, 0), (14, 1.7, 0)],
    "rolls": [(0, 1.5, 0), (3, 1.2, 0), (6, 1.6, 12), (8, 1.2, 0), (11, 1.2, 0), (14, 1.6, 7)],
    "jumps": [(0, 2.4, 0), (3, 1.0, 12), (6, 2.0, 0), (10, 1.0, 0), (11, 1.0, 12), (14, 1.6, 0)],
}
STABS = [[(0, 1.0), (3, 0.8), (6, 0.9), (10, 0.95), (13, 0.8)], [(2, 0.9), (5, 0.8), (8, 1.0), (11, 0.85), (14, 0.9)]]


def chords(text):
    return [(NOTES[it.rstrip("m")], it.endswith("m")) for it in text.replace("|", " ").split()]


def voicing(chord, low=55):
    """Its three notes as close as they can be above some note, and the root once more."""
    root, minor = chord
    notes = sorted(low + (root + it - low) % 12 for it in (0, 3 if minor else 4, 7))
    return [*notes, notes[0] + 12]


def section(sound, first, bar, bars, fade=0.02):
    """Some bars of a song, and a moment before them, because nobody begins to sing right at a bar line."""
    early = music.BEAT
    begin = first * BEAT + bar * music.BAR - early
    piece = np.zeros((2, bars * music.BAR + early), np.float32)
    there = sound[:, max(begin, 0) : begin + piece.shape[1]]
    piece[:, max(-begin, 0) : max(-begin, 0) + there.shape[1]] = there
    soft = int(fade * RATE)
    piece[:, :soft] *= np.linspace(0, 1, soft)
    piece[:, -soft:] *= np.linspace(1, 0, soft)
    return piece, early


def evened(voice):
    """A voice in a club stands still in front: what is loud comes down."""
    step = RATE // 100
    count = voice.shape[1] // step
    strong = np.sqrt((voice[:, : count * step].reshape(2, count, step) ** 2).mean((0, 2)) + 1e-12)
    strong = np.convolve(strong, np.hanning(15) / np.hanning(15).sum(), "same")
    top = np.percentile(strong[strong > 0.05 * strong.max()], 75)
    gain = np.clip((np.maximum(strong, 1e-5) / top) ** -0.45, 0.4, 1.8)
    # What the separation has left of the instruments, where nobody sings, goes.
    gain *= np.clip((20 * np.log10(strong / top) + 34) / 10, 0, 1)
    return voice * np.interp(np.arange(voice.shape[1]), (np.arange(count) + 0.5) * step, gain) / top


def played(stems):
    tracks = {name: music.Track() for name in "kick clap hats shaker conga samba bass piano pluck pad brass rise voice rest".split()}
    dice = music.dice
    step_long, second = music.STEP, music.STEP / RATE
    kick, claps = music.kick(), [music.clap(it) for it in range(4)]
    closed, opened = [music.metal(0.09, 0.022, seed=it) for it in range(3)], music.metal(0.30, 0.085, 5600, 9)
    shakes = [music.shaken(0.115, it) for it in range(6)]
    drums = [music.skin(163, 0.20, 0, 1), music.skin(218, 0.17, 0.05, 2), music.skin(262, 0.035, 1.0, 3, 0.02)]
    caixa = [music.snare(it) for it in range(4)]
    crash = music.metal(2.6, 0.75, 3600, 21)
    known, kicks = {}, []

    def once(make, *what):
        """A note is calculated once, however often it is played."""
        if (make, what) not in known:
            known[make, what] = make(*what)
        return known[make, what]

    for number, song in enumerate(SONGS):
        voice, rest = (np.load(stems / f"{song['name']}-{it}.npy", mmap_mode="r") for it in ("voice", "rest"))
        for part, (kind, bars) in enumerate(FORM):
            start = number * LONG + sum(it[1] for it in FORM[:part])
            harmony = chords(song[{"groove": "verse", "verse": "verse", "break": "break", "drop": "drop"}[kind] + "_chords"])
            full = kind == "drop"
            source = {"verse": song["verse"], "break": song["break"], "drop": song["break"] + 8}.get(kind)
            if source is not None:
                piece, early = section(voice, song["first"], source, bars)
                tracks["voice"].put(evened(piece), start * music.BAR - early, 1.0)
            # Its own instruments are heard a little in the break and in the drop, so that one knows the song.
            if kind in ("break", "drop"):
                piece, early = section(rest, song["first"], source, bars)
                tracks["rest"].put(piece / np.sqrt((piece**2).mean()), start * music.BAR - early, 1.0 if kind == "break" else 0.62)
            for own in range(bars):
                bar, last = start + own, own == bars - 1
                chord = harmony[own % len(harmony)]
                at = lambda step: (bar * 16 + step + (0.12 if step % 2 else 0)) * step_long
                near = lambda much=1.0, by=0.08: much * dice.uniform(1 - by, 1 + by)
                if own == 0 and kind in ("groove", "drop"):
                    tracks["rise"].put(crash, at(0), 0.6)
                if kind != "break":
                    for beat in range(4):
                        # The last beat before something new is missing.
                        if last and beat == 3 and kind in ("drop", "verse"):
                            continue
                        tracks["kick"].put(kick, at(4 * beat))
                        kicks.append(at(4 * beat))
                        if beat % 2 and (kind != "groove" or own >= 4):
                            tracks["clap"].put(claps[int(dice.integers(4))], at(4 * beat), near(0.9))
                    for step in range(16):
                        if step % 4 == 2:
                            tracks["hats"].put(opened, at(step), near(0.55 if kind == "verse" else 0.75), 0.12)
                        elif full or step % 2 == 0:
                            tracks["hats"].put(closed[int(dice.integers(3))], at(step), near(0.30), -0.15)
                if kind != "break" or own < 4:
                    for step in range(16):
                        tracks["shaker"].put(shakes[int(dice.integers(6))], at(step) - 0.055 * RATE, near((1.0, 0.45, 0.72, 0.5)[step % 4], 0.15), 0.35)
                if kind in ("groove", "drop"):
                    for step, which, much in ((3, 2, 0.8), (6, 1, 0.9), (7, 1, 0.7), (10, 2, 0.7), (11, 0, 0.9), (14, 0, 1.0), (15, 1, 0.6)):
                        tracks["conga"].put(drums[which], at(step), near(much), 0.4 - 0.4 * which)
                if last and kind in ("verse", "drop"):
                    for step in (10, 12, 13, 14, 15):
                        tracks["samba"].put(caixa[step % 4], at(step), 0.5 + 0.05 * step)
                if kind == "break" and own >= 4:
                    every = 4 if own < 6 else 2 if own < 7 else 1
                    for step in range(0, 14 if last else 16, every):
                        tracks["samba"].put(caixa[step % 4], at(step), 0.25 + 0.14 * (own - 4 + step / 16))
                root = 28 + (chord[0] - 28) % 12
                if kind == "break":
                    tracks["bass"].put(once(music.bass, root, 12 * second, 0.15), at(0), 0.4)
                else:
                    for step, long, higher in BASSES[song["bass"]]:
                        tracks["bass"].put(once(music.bass, root + higher, long * second, 0.9 if full else 0.55), at(step), near(0.95 if higher else 1.0, 0.05))
                notes = voicing(chord)
                if kind in ("groove", "drop") or kind == "break" and own >= 4:
                    for step, hard in STABS[own % 2]:
                        for index, note in enumerate(notes):
                            tracks["piano"].put(once(music.piano, note, 1.3 * second, round(0.75 * hard, 2)), at(step), near(0.5 * hard), (index - 1.5) * 0.3)
                if kind == "verse" and own >= 8 or full:
                    # A string that runs up and down the chord.
                    for index, step in enumerate(range(0, 16, 2 if kind == "verse" else 1)):
                        note = [*notes, notes[1] + 12, notes[2] + 12][(index * (2 if number % 2 else 5)) % 6] + 12
                        tracks["pluck"].put(once(music.plucked, note, 1.1 * second, 1, 0.7, False), at(step), near(0.42, 0.2), 0.5 if index % 2 else -0.5)
                if kind in ("break", "drop"):
                    tracks["pad"].put(once(lambda *all: music.strings(list(all), music.BAR / RATE + 0.35), *notes), at(0) - 0.17 * RATE, 1.0)
                if full and own >= 8:
                    for step, long in ((0, 1.2), (3, 1.2), (6, 2.2)) if own % 2 == 0 else ((12, 1.0), (14, 1.6)):
                        for index, note in enumerate(notes[1:]):
                            tracks["brass"].put(once(music.brass, note + 12, long * second, 0.8), at(step), 0.45, (index - 1) * 0.5)
            if kind == "break":
                length = bars * music.BAR
                t = np.arange(length) / length
                hiss = np.stack([sum(music.between(music.noise(length), a, b) * np.clip((t - c) / 0.3, 0, 1) ** 1.5 for a, b, c in ((400, 1500, 0.3), (1500, 5000, 0.5), (5000, 13_000, 0.7))) for _ in range(2)])
                tracks["rise"].put(hiss * t**2 * np.clip((1 - t) * 60, 0, 1) * 0.3, start * music.BAR, 1.0)
        print(f"{song['name']} is laid out", flush=True)
    return tracks, np.array(kicks)


def mixed(tracks, kicks):
    much, little = music.ducked(kicks, 0.65, 0.17), music.ducked(kicks, 0.22, 0.12)
    shelf, bell = music.shelf, music.bell
    desk = {
        "kick": (-13.5, bell(55, 1.5) * bell(320, -4), 0.0, None),
        "clap": (-25.5, shelf(400), 0.20, None),
        "hats": (-30.0, shelf(5000), 0.04, None),
        "shaker": (-33.0, shelf(3000), 0.05, little),
        "conga": (-26.0, shelf(110) * bell(400, -2), 0.14, None),
        "samba": (-26.0, shelf(180), 0.16, None),
        "bass": (-16.5, shelf(34, 4000) * bell(900, 2), 0.0, much),
        "piano": (-24.0, shelf(260) * bell(2600, 1.5, 1.0) * bell(1300, -2), 0.20, much),
        "pluck": (-30.0, shelf(500), 0.30, little),
        "pad": (-27.5, shelf(240) * bell(2500, -3), 0.30, much),
        "brass": (-29.0, shelf(400), 0.24, little),
        "rise": (-27.0, shelf(300), 0.25, None),
        "rest": (-25.5, shelf(420), 0.10, much),
        "voice": (-15.5, shelf(130) * bell(300, -2) * bell(3500, 2.5, 1.0) * bell(10_000, 2, 1.0), 0.16, little),
    }
    shape = (2, music.N)
    total, wet, spoken = np.zeros(shape, np.float32), np.zeros(shape, np.float32), None
    for name, (level, curve, room, dip) in desk.items():
        sound = music.around(tracks.pop(name).sound, curve)
        beats = np.sqrt((sound.reshape(2, -1, music.BAR) ** 2).mean((0, 2)))
        sound *= 10 ** (level / 20) / np.sqrt((beats[beats > 0.1 * beats.max()] ** 2).mean())
        if name == "voice":
            spoken = sound.copy()
        if dip is not None:
            sound *= dip
        if name in ("pluck", "voice"):
            late = int(round(3 * music.STEP))
            echo = sum(np.roll(sound[:: (-1) ** (k + 1)], late * k, axis=1) * 0.36**k for k in (1, 2, 3))
            sound = sound + music.around(echo, shelf(700, 3800)) * (0.9 if name == "pluck" else 0.38)
        total += sound
        wet += room * sound
    echo = np.fft.irfft(np.fft.rfft(wet, axis=1) * np.fft.rfft(music.hall(1.5, 0.7, 40), axis=1), music.N, axis=1).astype(np.float32)
    total += 0.55 * echo * little
    total = music.around(total, shelf(28))
    total /= np.percentile(np.abs(total), 99.7) / 0.80
    total = np.tanh(total * 1.05) / np.tanh(1.05)
    # Nothing goes over the top.
    block, height = 64, np.abs(total).max(0)
    count = music.N // block
    peaks = height[: count * block].reshape(-1, block).max(1)
    peaks = np.max([np.roll(peaks, k) for k in range(-18, 19)], axis=0)
    hold, width = np.minimum(1, 0.93 / np.maximum(peaks, 1e-6)), np.hanning(33)
    hold = np.convolve(np.concatenate([hold[-16:], hold, hold[:16]]), width / width.sum(), "valid")
    total *= np.interp(np.arange(music.N), (np.arange(count) + 0.5) * block, hold, period=music.N).astype(np.float32)
    return total, spoken


def main():
    music.BEAT, music.STEP, music.BAR, music.BARS = BEAT, BEAT / 4, 4 * BEAT, len(SONGS) * LONG
    music.N = music.BARS * music.BAR
    music.F = np.maximum(np.fft.rfftfreq(music.N, 1 / RATE), 1e-3).astype(np.float32)
    total, _ = mixed(*played(Path(sys.argv[1])))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    raw = (np.clip(total, -1, 1).T * 32_767).astype("<i2").tobytes()
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(RATE), "-ac", "2", "-i", "-", "-b:a", "256k", str(OUT)], input=raw, check=True)
    parts = np.sqrt((total.reshape(2, len(SONGS), -1, music.BAR) ** 2).mean((0, 3)))
    for song, bars in zip(SONGS, parts):
        ends = np.cumsum([0, *(it[1] for it in FORM)])
        print(song["name"], " ".join(f"{kind} {20 * np.log10(np.sqrt((bars[a:b] ** 2).mean())):.1f} dB" for (kind, _), a, b in zip(FORM, ends, ends[1:])))
    print(f"{OUT} {music.N / RATE:.1f} s, {music.BARS} bars, seam {np.abs(total[:, 0] - total[:, -1]).max():.3f}, peak {np.abs(total).max():.2f}")
    if len(sys.argv) > 2:
        music.picture(total, sys.argv[2])


if __name__ == "__main__":
    main()
