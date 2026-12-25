"""Makes a take ready for the game, for story.py: cut to what is said, quiet between the words, as loud
as all others of its mood, and as a telephone lets it through where somebody is heard on one."""

import numpy as np

import measure

# How loud a line is, in LUFS, by its mood.
LOUD = {"calm": -20.0, "upset": -18.0, "shout": -16.0, "hurt": -20.0, "whisper": -27.0}


def between(sound, rate, low, high, steep=4):
    """Only what lies between two pitches."""
    size = 1 << int(np.ceil(np.log2(len(sound) + rate // 2)))
    f = np.maximum(np.fft.rfftfreq(size, 1 / rate), 1e-3)
    curve = 1 / np.sqrt(1 + (low / f) ** (2 * steep)) / np.sqrt(1 + (f / high) ** (2 * steep))
    return np.fft.irfft(np.fft.rfft(sound, size) * curve, size)[: len(sound)]


def phoned(sound, rate):
    """As a telephone would let it through: narrow, a little crushed, eight bits eight thousand times a second."""
    sound = between(sound, rate, 280, 3300, 5)
    sound = sound + 0.7 * between(sound, rate, 1200, 2600, 2)
    sound = sound / max(np.percentile(np.abs(sound), 99.5), 1e-6)
    # The small microphone gives way when somebody speaks up, more to one side than to the other.
    sound = np.tanh(1.7 * sound + 0.12) - np.tanh(0.12)
    small = measure.resampled(between(sound, rate, 250, 3400, 6).astype(np.float32), rate, 8000)
    small = small / max(np.abs(small).max(), 1e-6) * 0.9
    law = np.sign(small) * np.log1p(255 * np.abs(small)) / np.log(256)
    law = np.round(law * 63) / 63
    back = np.sign(law) * (np.exp(np.abs(law) * np.log(256)) - 1) / 255
    return between(measure.resampled(back.astype(np.float32), 8000, rate), rate, 250, 3500, 6)


def rested(sound, rate):
    """In some takes a low hum goes on between the words, as if a machine ran next door. A rest of more
    than a tenth of a second, in which nothing else is heard, becomes a real one."""
    every, high = measure.strengths(sound, rate), measure.strengths(between(sound, rate, 230, rate * 0.49), rate)
    top = np.percentile(every, 95)
    rest = np.concatenate([[False], (high < top - 38) & (every < top - 26), [False]])
    turns, gain = np.flatnonzero(rest[1:] != rest[:-1]), np.ones(len(every))
    for first, last in zip(turns[::2], turns[1::2]):
        if last - first > 10:
            gain[first + 1 : last - 1] = 0.05
    soft = np.hanning(7)
    gain = np.convolve(np.pad(gain, 3, "edge"), soft / soft.sum(), "valid")
    return sound * np.interp(np.arange(len(sound)) / (rate // 100), np.arange(len(gain)), gain)


def evened(sound, rate, much=0.35):
    """Loud syllables come down a little and soft ones up, slowly, so that every word is heard over the music."""
    step = rate // 100
    strong = measure.strengths(sound, rate)
    top = np.percentile(strong, 95)
    gain = np.clip((top - 6 - strong) * much, -6, 5) * (strong > top - 32)
    wide = np.hanning(19)
    gain = np.convolve(np.pad(gain, 9, "edge"), wide / wide.sum(), "valid")
    return sound * 10 ** (np.interp(np.arange(len(sound)) / step, np.arange(len(gain)), gain) / 20)


def finished(sound, rate, mood, phone):
    """One take, cut to what is said, cleaned, as loud as all others of its mood."""
    sound = rested(between(sound, rate, 62, rate * 0.49, 3), rate)
    a, b = measure.spoken(sound, rate)
    a, b = max(a - 0.015, 0), b + 0.03
    sound = sound[int(a * rate) : int(b * rate)].copy()
    up, down = min(int(0.012 * rate), len(sound)), min(int(0.03 * rate), len(sound))
    sound[:up] *= np.sin(np.linspace(0, np.pi / 2, up)) ** 2
    sound[-down:] *= np.cos(np.linspace(0, np.pi / 2, down)) ** 2
    sound = evened(sound, rate)
    if phone:
        sound = phoned(sound, rate)
    quiet = np.zeros(int(0.036 * rate))
    sound = np.concatenate([quiet, sound, quiet])
    for _ in range(3):
        sound = sound * 10 ** ((LOUD[mood] - measure.loudness(sound, rate)) / 20)
        # The few peaks that would go over the top bend instead.
        over = np.abs(sound) > 0.7
        sound[over] = np.sign(sound[over]) * (0.7 + 0.2 * np.tanh((np.abs(sound[over]) - 0.7) / 0.2))
    # What is too soft to be heard at the ends counts as silence, and of that there is a little everywhere.
    heard = np.flatnonzero(np.abs(sound) > 0.001)
    first, last = heard[0] - int(0.045 * rate), heard[-1] + int(0.045 * rate)
    return sound[first if first > 0.015 * rate else 0 : last if last < len(sound) - 0.015 * rate else None]
