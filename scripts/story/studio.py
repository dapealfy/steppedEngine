"""What the music and the sounds of the story are made with: filters, rooms, tracks that go round
in a circle, and strings. bamboo.py has the instrument, score.py the music, effects.py the sounds."""

from __future__ import annotations

import sys
import wave
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
HOME = HERE.parents[1]
sys.path.insert(0, str(HERE.parent / "voices"))

import measure  # noqa: E402

RATE = 48_000
DOWNLOADS = HOME / "assets/downloads"
OUT = DOWNLOADS / "story/sound"


def samples(seconds):
    return int(round(seconds * RATE))


def time(seconds):
    return np.arange(samples(seconds)) / RATE


def ears(sound):
    """Two rows, for the left and the right ear."""
    return sound if sound.ndim == 2 else np.stack([sound, sound])


def filtered(sound, curve, ring=False):
    """Multiplies the spectrum with `curve(hertz)`. With `ring`, the end runs into the beginning."""
    count = sound.shape[-1]
    size = count if ring else 1 << int(np.ceil(np.log2(count + RATE // 4)))
    f = np.maximum(np.fft.rfftfreq(size, 1 / RATE), 1e-3)
    return np.fft.irfft(np.fft.rfft(sound, size) * curve(f), size)[..., :count]


def band(low=0.0, high=1e9, steep=2):
    """Only what lies between two pitches. `steep` times 12 decibels are lost in each octave beyond."""

    def curve(f):
        below = 1 / np.sqrt(1 + (low / f) ** (4 * steep)) if low else 1.0
        return below / np.sqrt(1 + (f / high) ** (4 * steep))

    return curve


def bell(middle, decibels, wide=0.5):
    """Lifts or lowers what lies around a pitch, `wide` octaves to each side."""
    return lambda f: 10 ** (decibels / 20 * np.exp(-((np.log2(f / middle) / wide) ** 2)))


def warm(sound, low, high, steep=2, ring=False):
    return filtered(sound, band(low, high, steep), ring)


def edges(sound, up=0.003, down=0.02):
    """Fades in and out, so that nothing clicks."""
    sound = sound.copy()
    a, b = max(int(up * RATE), 1), max(int(down * RATE), 1)
    sound[..., :a] *= np.sin(np.linspace(0, np.pi / 2, a)) ** 2
    sound[..., -b:] *= np.cos(np.linspace(0, np.pi / 2, b)) ** 2
    return sound


def rings(sound, tones):
    """Something that sounds along: `tones` lists its pitches, how many seconds each rings, and how loud."""
    t = time(1.0)
    answer = sum(much * np.exp(-6.9 * t / long) * np.sin(2 * np.pi * pitch * t) for pitch, long, much in tones)
    size = 1 << int(np.ceil(np.log2(sound.shape[-1] + len(t))))
    return np.fft.irfft(np.fft.rfft(sound, size) * np.fft.rfft(answer, size), size)[..., : sound.shape[-1]]


def turned(sound, times):
    """Played so many times as fast, and as high. Lengths that divide well are transformed much faster."""
    count = int(round(sound.shape[-1] / times / 20)) * 20
    whole = np.fft.rfft(sound)
    kept = np.zeros(whole.shape[:-1] + (count // 2 + 1,), complex)
    much = min(whole.shape[-1], kept.shape[-1])
    kept[..., :much] = whole[..., :much]
    return np.fft.irfft(kept, count) * count / sound.shape[-1]


def slowly(seconds, every, dice, ring=False):
    """A curve that wanders between about -1 and 1 and turns once in `every` seconds or so."""
    count = max(int(seconds / every) + 1, 2)
    points = dice.standard_normal(count + 3) * 0.6
    if ring:
        points[count:] = points[:3]
    at = np.minimum(time(seconds) / (seconds / count), count - 1e-9)
    i = at.astype(int)
    part = at - i
    part = part * part * (3 - 2 * part)
    return points[i] * (1 - part) + points[i + 1] * part


def line(seconds, *points):
    """A smooth curve through points of (second, height)."""
    at, height = zip(*points)
    x = np.interp(np.arange(0, seconds, 0.05), at, height)
    soft = np.hanning(41)
    x = np.convolve(np.pad(x, 20, "edge"), soft / soft.sum(), "valid")
    return np.interp(time(seconds), np.arange(len(x)) * 0.05, x)


def room(seconds, seed, dark=3500.0, first=0.018):
    """What a large room answers to a clap: a few early echoes, and then a cloud of them that gets
    duller while it dies away. Each ear hears another one."""
    dice = np.random.default_rng(seed)
    t = time(seconds * 1.15)
    out = np.zeros((2, len(t)))
    pitches = [60, 180, 420, 900, 1800, 3600, 7200, 15000]
    for low, high in zip(pitches, pitches[1:]):
        middle = np.sqrt(low * high)
        long = seconds * np.clip((dark / middle) ** 0.45, 0.16, 1.15)
        out += warm(dice.standard_normal(out.shape), low, high) * 10 ** (-3 * t / long)
    out *= 1 - np.exp(-np.maximum(t - first, 0) / 0.03)
    for _ in range(14):
        at = first * dice.uniform(0.5, 3.5)
        out[dice.integers(2), int(at * RATE)] += dice.choice([-1, 1]) * dice.uniform(8, 25) * np.exp(-at / 0.05)
    out = warm(out, 90, dark * 2.2, 1)
    return edges(out / np.sqrt((out**2).sum() / 2), 0.0001, 0.2)


class Track:
    """Both ears of a piece. A loop goes round in a circle: what rings on at its end is heard at its beginning."""

    def __init__(self, seconds, ring=False):
        self.ring, self.count = ring, samples(seconds)
        self.sound = np.zeros((2, self.count), np.float32)

    def put(self, sound, at, gain=1.0, side=0.0):
        """`at` is in seconds, `side` goes from -1 on the left to 1 on the right."""
        first, total = int(round(at * RATE)), self.sound.shape[1]
        if self.ring:
            first %= total
        elif first < 0:
            sound, first = sound[..., -first:], 0
        angle = (1 + np.clip(side, -1, 1)) * np.pi / 4
        rest = ears(sound) * gain * 1.414 * np.array([[np.cos(angle)], [np.sin(angle)]])
        while rest.shape[1]:
            part = rest[:, : total - first]
            self.sound[:, first : first + part.shape[1]] += part
            rest, first = rest[:, part.shape[1] if self.ring else rest.shape[1] :], 0

    def add(self, sound, gain=1.0):
        """Something that is as long as the whole piece."""
        sound = ears(sound)
        count = min(sound.shape[1], self.sound.shape[1])
        self.sound[:, :count] += sound[:, :count] * gain

    def in_room(self, answer, wet, dry=1.0):
        """The same in a room."""
        count = self.sound.shape[1]
        size = count if self.ring else 1 << int(np.ceil(np.log2(count + answer.shape[1])))
        short = np.zeros((2, max(size, answer.shape[1])))
        short[:, : answer.shape[1]] = answer
        if self.ring and answer.shape[1] > size:
            short = sum(short[:, at : at + size] for at in range(0, short.shape[1] - size + 1, size))
        there = np.fft.irfft(np.fft.rfft(self.sound, size) * np.fft.rfft(short[:, :size]), size)[:, :count]
        self.sound = (self.sound * dry + there * wet).astype(np.float32)
        return self


def passage(name, begin, seconds):
    """Some seconds of one of the real recordings in assets/sounds.json, for both ears."""
    import miniaudio

    file = next(it for it in sorted((DOWNLOADS / "sounds" / name).iterdir()) if it.suffix in (".mp3", ".flac", ".ogg"))
    first, count = samples(begin), samples(seconds)
    stream = miniaudio.stream_file(str(file), miniaudio.SampleFormat.FLOAT32, 2, RATE, frames_to_read=RATE, seek_frame=first)
    parts, have = [], 0
    for part in stream:
        parts.append(np.array(part, np.float32).reshape(-1, 2))
        have += len(parts[-1])
        if have >= count:
            break
    return np.concatenate(parts)[:count].T.astype(np.float64)


def loudness(sound):
    """How loud it is as a whole, in LUFS."""
    return measure.loudness(sound, RATE)


def held(sound, top):
    """Peaks above `top` bend instead of being cut."""
    edge = top * 0.8
    over = np.abs(sound) > edge
    sound = sound.copy()
    sound[over] = np.sign(sound[over]) * (edge + (top - edge) * np.tanh((np.abs(sound[over]) - edge) / (top - edge)))
    return sound


def as_loud(sound, wanted, top=0.89):
    """So loud, in LUFS."""
    sound = ears(sound)
    for _ in range(3):
        sound = held(sound * 10 ** ((wanted - loudness(sound)) / 20), top)
    return sound


def keep(name, sound):
    measure.write(OUT / f"{name}.wav", ears(sound), RATE)
    print(f"{name}: {sound.shape[-1] / RATE:.1f} s, {loudness(sound):.1f} LUFS, peak {20 * np.log10(np.abs(sound).max()):.1f} dB", flush=True)


def kept(name):
    """What is there already, for both ears."""
    with wave.open(str(OUT / f"{name}.wav")) as it:
        return np.frombuffer(it.readframes(it.getnframes()), np.int16).reshape(-1, 2).T / 32768.0


# Drawn out and bowed.


def drawn_out(sound, seconds, dice, window=0.4, ring=False, begin=0.0, end=1.0):
    """A short sound, stretched until it stands still: its spectrum again and again with other phases,
    while it goes from its part at `begin` to that at `end`. Both ears hear other phases. With `ring`
    it comes back to where it began, and every moment is as loud as any other."""
    size = int(window * RATE) // 4 * 4
    hop, count = size // 4, samples(seconds)
    shape = np.sin(np.linspace(0, np.pi, size, endpoint=False)) ** 2
    long = sound.shape[-1]
    padded = np.pad(sound, (0, size)) if long >= size else np.pad(sound, (0, 2 * size - long))
    out = np.zeros((2, count + size))
    steps = count // hop
    for step in range(steps + (not ring)):
        way = 0.5 - 0.5 * np.cos(2 * np.pi * step / steps) if ring else step / steps
        at = int((begin + (end - begin) * way) * max(long - size, 0))
        much = np.abs(np.fft.rfft(padded[at : at + size] * shape))
        if ring:
            much /= np.sqrt((much**2).mean())
        phases = np.exp(2j * np.pi * dice.random((2, len(much))))
        first = step * count // steps
        out[:, first : first + size] += np.fft.irfft(much * phases, size) * shape
    if ring:
        out[:, :size] += out[:, count:]
    return out[:, :count] / 1.5


# The body of a string instrument: where it rings by itself, in hertz, decibels and octaves.
BODY = [(110, 3, 0.4), (270, 5, 0.25), (460, 5, 0.25), (720, 2, 0.3), (1150, 3, 0.35), (2700, 5, 0.4)]


def string(overtones):
    """One swing of a bowed string, with so many overtones."""
    t = np.linspace(0, 1, 4097)
    return sum(np.sin(2 * np.pi * k * t) * (0.9 if k % 2 else 1.0) / k**1.05 for k in range(1, overtones))


def bowed(hertz, seconds, dice, players=9, bright=1400.0, ring=False, slide=None, tremble=0.0):
    """Players of string instruments, all a little beside each other and each a little different in
    every moment. `slide` is a curve in half tones, `tremble` how much their bows shiver."""
    t = time(seconds)
    out = np.zeros((2, len(t)))
    for player in range(players):
        beside = dice.normal(0, 5) + 5 * slowly(seconds, 1.7, dice, ring)
        pulse = round(dice.uniform(4.6, 6.0) * seconds) / seconds
        shiver = 7 * (0.6 + 0.4 * slowly(seconds, 3, dice, ring)) * np.sin(2 * np.pi * pulse * t + dice.uniform(0, 6))
        pitch = hertz * 2 ** ((beside + shiver) / 1200 + (0 if slide is None else slide / 12))
        turns = np.cumsum(pitch) / RATE
        if ring:
            turns *= round(turns[-1]) / turns[-1]
        turns += dice.random()
        top = int(min(bright * 4, 9000) / hertz) + 1
        tone = np.interp(turns % 1.0, np.linspace(0, 1, 4097), string(min(top, 40)))
        loud = 1 + 0.25 * slowly(seconds, 0.8, dice, ring)
        if tremble:
            fast = round(dice.uniform(7.5, 9.5) * seconds) / seconds
            loud *= 1 - tremble * (0.5 + 0.5 * np.sin(2 * np.pi * fast * t + dice.uniform(0, 6) + 2 * slowly(seconds, 1.3, dice, ring)))
        hair = warm(dice.standard_normal(len(t)), hertz * 2, 5000, 1, ring) * 0.03
        side = dice.uniform(-0.8, 0.8)
        angle = (1 + side) * np.pi / 4
        out += np.array([[np.cos(angle)], [np.sin(angle)]]) * (tone + hair) * loud
    curve = lambda f: band(hertz * 0.7, bright, 1)(f) * np.prod([bell(*it)(f) for it in BODY], axis=0)
    return filtered(out, curve, ring) / players
