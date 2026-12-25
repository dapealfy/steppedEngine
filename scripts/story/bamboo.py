"""An instrument out of a real one: two men play bamboo xylophones in Bali, and the recording is
free to use (bali_gamelan in assets/sounds.json). Its single strikes are cut out here:
of each bar those where nothing else is struck for a quarter of a second. What rings on under the
next strike is only the bar's own tone, dying away as it did before. Played at half the speed they
are the big deep tubes that the island has too."""

from __future__ import annotations

import numpy as np

from studio import HOME, RATE, band, edges, filtered, passage, turned, warm

KEPT = HOME / "target/story/bamboo.npz"
# The bars of the right hands and their pitches in the recording, in hertz.
BARS = {"E": 333.2, "F#": 367.1, "A": 437.4, "B": 496.5, "C#": 564.5}
# How the notes are tuned here, in half tones above the A: halfway between the recording and pure fifths.
A = 437.4
TUNED = {"E": -4.88, "F#": -2.98, "A": 0.0, "B": 2.10, "C#": 4.18}
EACH = 7


def hertz(name):
    """The pitch of a note: "A4" is that of the recording, and an octave begins with its E."""
    return A * 2 ** (TUNED[name[:-1]] / 12 + int(name[-1]) - 4)


def strikes(sound):
    """The cleanest strikes of every bar, as their moments in samples."""
    hop, size = 240, 4096
    count = len(sound) // hop
    view = np.lib.stride_tricks.sliding_window_view(np.pad(sound, (size // 2, size)), size)[::hop][:count]
    f = np.fft.rfftfreq(size, 1 / RATE)
    tones, knock = np.zeros((len(BARS), count)), np.zeros(count)
    for at in range(0, count, 2000):
        strong = np.abs(np.fft.rfft(view[at : at + 2000] * np.hanning(size))) ** 2
        for row, pitch in enumerate(BARS.values()):
            tones[row, at : at + 2000] = strong[:, np.abs(f / pitch - 1) < 0.028].sum(1)
        knock[at : at + 2000] = strong[:, (f > 1200) & (f < 6000)].sum(1)
    loud = 10 * np.log10(tones + 1e-9)
    knock = 10 * np.log10(knock + 1e-9)
    found = {name: [] for name in BARS}
    for row, name in enumerate(BARS):
        for at in range(40, count - 80):
            after = loud[:, at + 10 : at + 48]
            rises = loud[row, at + 10] - loud[row, at - 8]
            alone = after[row].min() - np.delete(after, row, 0).max()
            again = knock[at + 16 : at + 48].max() - knock[at - 4 : at + 10].max()
            if rises > 12 and loud[row, at + 10] == loud[row, at + 3 : at + 18].max() and after[row, 0] > 30:
                found[name].append((alone - max(again + 8, 0), at * hop))
    return {name: sorted(rows, reverse=True) for name, rows in found.items()}


def cut_out(sound, name, at):
    """One strike by itself: the tone of its bar, and the knock of the mallet."""
    pitch = BARS[name]
    own = lambda f: np.exp(-((f / pitch - 1) / 0.035) ** 4)
    piece = sound[at - RATE // 4 : at + RATE].astype(np.float64)
    # The knock begins where the high part of the sound jumps up.
    high = np.abs(warm(piece, 1200, 8000))
    jump = np.convolve(high, np.ones(96) / 96, "same")
    near = slice(RATE // 4 - 1400, RATE // 4 + 2400)
    begin = near.start + int(np.argmax(jump[near] > 0.35 * jump[near].max())) - 60
    tone = rung_out(filtered(piece, own)[begin:])
    rest = filtered(piece, lambda f: (1 - own(f)) * band(pitch * 1.1, 11_000, 5)(f))[begin:]
    fade = np.interp(np.arange(len(rest)), [0, 0.07 * RATE, 0.21 * RATE, len(rest)], [1, 1, 0, 0])
    count = len(tone) // 480 * 480
    return edges((tone + rest * fade**1.5)[:count], 0.0015, 0.1).astype(np.float32)


def rung_out(tone, trust=(0.10, 0.21)):
    """The tone of a bar, going on as it was before the next strike: as high, and dying away as fast."""
    a, b = (int(it * RATE) for it in trust)
    t = np.arange(len(tone)) / RATE
    whole = np.fft.fft(tone)
    whole[len(whole) // 2 :] = 0
    turning = 2 * np.fft.ifft(whole)
    part = slice(a, b)
    phase, strong = np.unwrap(np.angle(turning[part])), np.log(np.abs(turning[part]) + 1e-9)
    speed, begin = np.polyfit(t[part], phase, 1)
    falls, height = np.polyfit(t[part], strong, 1)
    falls = np.clip(falls, -11.0, -4.5)
    height = np.log(np.abs(turning[b]) + 1e-9) - falls * t[b]
    on = np.exp(falls * t + height) * np.cos(speed * t + begin)
    mix = np.clip((t - t[a]) / (t[b] - t[a]), 0, 1)
    return tone * (1 - mix) + on * mix


class Bamboo:
    """The instrument. Each note takes another strike of its bar, so that none sounds like the one before."""

    def __init__(self, seed=5):
        if not KEPT.exists():
            sound, notes = passage("bali_gamelan", 0, 156).mean(0), {}
            for name, rows in strikes(sound).items():
                for number, (_, at) in enumerate(rows[:EACH]):
                    notes[f"{name}{number}"] = cut_out(sound, name, at)
            KEPT.parent.mkdir(parents=True, exist_ok=True)
            np.savez(KEPT, **notes)
        kept = np.load(KEPT)
        self.strikes = {name: [level(kept[it]) for it in kept.files if it[:-1] == name] for name in BARS}
        self.dice, self.last = np.random.default_rng(seed), {}

    def note(self, name, strong=1.0, soft=None):
        """One note. A soft strike is not only less loud, but also duller."""
        rows, bar = self.strikes[name[:-1]], name[:-1]
        turn = self.dice.integers(len(rows) - 1) if len(rows) > 1 else 0
        turn += turn >= self.last.get(name, len(rows))
        self.last[name] = turn
        times = hertz(name) / BARS[bar] * 2 ** (self.dice.normal(0, 0.03) / 12)
        sound = turned(rows[turn], times)
        dull = hertz(name) * (2.2 + 14 * strong) if soft is None else soft
        return edges(filtered(sound, band(0, dull, 1)) * strong * self.dice.uniform(0.9, 1.1), 0.001, 0.05)

    def pair(self, name, strong=1.0):
        """The same note on two instruments, one tuned a little higher, as in every gamelan: together
        they beat, two or three times a second in the middle and slower in the depth."""
        one, other = self.note(name, strong), self.note(name, strong * 0.8)
        beat = 2.6 * min(hertz(name) / 220, 1.5) ** 0.7
        other = turned(other, 1 + beat / hertz(name))
        late = int(self.dice.uniform(0.004, 0.022) * RATE)
        out = np.zeros((2, max(len(one), len(other) + late)))
        for sound, first, sides in ((one, 0, (0.95, 0.45)), (other, late, (0.45, 0.95))):
            for ear, much in enumerate(sides):
                out[ear, first : first + len(sound)] += sound * much
        return out


def level(sound):
    """As loud as every other strike."""
    body = sound[: int(0.25 * RATE)]
    return sound * 0.1 / np.sqrt((body**2).mean())
