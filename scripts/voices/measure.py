"""What can be told about a voice without ears: how loud, high, fast, rough and clean it is.

Used by same.py, story.py and eleven.py. All of it is plain numpy, so it runs anywhere and in no time."""

import re
import wave

import numpy as np

HOP = 0.010


def read(file):
    """The samples of a WAV file with one channel, and how many there are a second."""
    with wave.open(str(file)) as it:
        assert it.getnchannels() == 1 and it.getsampwidth() == 2, f"{file} is not one channel of 16 bits"
        return np.frombuffer(it.readframes(it.getnframes()), "<i2").astype(np.float32) / 32_768, it.getframerate()


def write(file, sound, rate):
    """Writes one channel of 16 bits, or two if the sound has two rows."""
    file.parent.mkdir(parents=True, exist_ok=True)
    half = file.with_name(file.name + ".half")
    with wave.open(str(half), "wb") as out:
        out.setnchannels(sound.shape[0] if sound.ndim == 2 else 1)
        out.setsampwidth(2)
        out.setframerate(rate)
        out.writeframes((np.clip(sound.T, -1.0, 1.0) * 32_767).astype("<i2").tobytes())
    half.replace(file)


def resampled(sound, rate, to):
    """The same sound with another number of samples a second."""
    if rate == to:
        return sound
    count = len(sound)
    size = 1 << int(np.ceil(np.log2(count + rate // 10)))
    # So long that both rates have whole numbers of samples in it.
    size = int(np.ceil(size / rate * 100)) * rate // 100
    whole = np.fft.rfft(sound, size)
    new = size * to // rate
    kept = np.zeros(new // 2 + 1, complex)
    much = min(len(whole), len(kept))
    kept[:much] = whole[:much]
    if to < rate:
        # The last twentieth fades, so that nothing rings.
        edge = much // 20
        kept[much - edge : much] *= np.cos(np.linspace(0, np.pi / 2, edge)) ** 2
    return (np.fft.irfft(kept, new) * to / rate)[: count * to // rate].astype(np.float32)


def frames(sound, rate, long, hop=HOP):
    """Pieces of so many seconds, one every hundredth of a second, each around its moment."""
    size, step = int(rate * long), int(rate * hop)
    padded = np.pad(sound, (size // 2, size))
    count = len(sound) // step + 1
    return np.lib.stride_tricks.sliding_window_view(padded, size)[::step][:count]


# How loud.


def weighted(sound, rate):
    """As the ear hears it (ITU-R BS.1770): what is high counts more, what is very low hardly."""
    size = 1 << int(np.ceil(np.log2(sound.shape[-1] + rate // 2)))
    turn = np.exp(-2j * np.pi * np.fft.rfftfreq(size, 1 / rate) / rate)

    def second(b, a):
        return (b[0] + b[1] * turn + b[2] * turn**2) / (1 + a[0] * turn + a[1] * turn**2)

    # The shelf and the high pass of the standard, for any rate.
    k = np.tan(np.pi * 1681.974450955533 / rate)
    high, q = 10 ** (3.999843853973347 / 20), 0.7071752369554196
    band, low = high**0.4996667741545416, 1 + k / q + k * k
    shelf = second(
        [(high + band * k / q + k * k) / low, 2 * (k * k - high) / low, (high - band * k / q + k * k) / low],
        [2 * (k * k - 1) / low, (1 - k / q + k * k) / low],
    )
    k, q = np.tan(np.pi * 38.13547087602444 / rate), 0.5003270373238773
    low = 1 + k / q + k * k
    floor = second([1, -2, 1], [2 * (k * k - 1) / low, (1 - k / q + k * k) / low])
    return np.fft.irfft(np.fft.rfft(sound, size) * shelf * floor, size)[..., : sound.shape[-1]]


def loudness(sound, rate):
    """In LUFS, without the silence in it. Two channels count together."""
    sides = weighted(np.atleast_2d(sound), rate)
    size, step = int(rate * 0.4), int(rate * 0.1)
    if sides.shape[1] < size:
        sides = np.pad(sides, ((0, 0), (0, size - sides.shape[1])))
    sums = np.cumsum(np.pad((sides**2).sum(0), (1, 0)))
    power = (sums[size:][::step] - sums[:-size][::step]) / size
    power = power[power > 10 ** ((-70 + 0.691) / 10)]
    if not len(power):
        return -100.0
    power = power[power > power.mean() / 10]
    return float(-0.691 + 10 * np.log10(power.mean()))


def strengths(sound, rate, hop=HOP):
    """How strong it is in every hundredth of a second, in decibels."""
    return 10 * np.log10((frames(sound, rate, 0.020, hop) ** 2).mean(1) + 1e-10)


def spoken(sound, rate, below=38.0):
    """From when to when somebody speaks, in seconds."""
    strong = strengths(sound, rate)
    heard = np.flatnonzero(strong > max(np.percentile(strong, 98) - below, -62.0))
    return (heard[0] * HOP, (heard[-1] + 1) * HOP) if len(heard) else (0.0, 0.0)


def pauses(sound, rate, least=0.12, below=30.0):
    """The silences inside of what is said: when each begins and how long it is."""
    a, b = spoken(sound, rate)
    strong = strengths(sound, rate)[int(a / HOP) : int(b / HOP)]
    quiet = np.concatenate([[False], strong < np.percentile(strong, 95) - below, [False]]) if len(strong) else np.zeros(2, bool)
    turns = np.flatnonzero(quiet[1:] != quiet[:-1])
    return [(a + first * HOP, (last - first) * HOP) for first, last in zip(turns[::2], turns[1::2]) if (last - first) * HOP >= least]


# How high.


def melody(sound, rate, low=60.0, high=520.0):
    """How often the voice swings, every hundredth of a second (0 where it has no pitch), and how
    much of the sound swings along, from 0 to 1."""
    rate, sound = 16_000, resampled(sound, rate, 16_000)
    long = 3 / low
    cut = frames(sound, rate, long)
    size = cut.shape[1]
    window = np.hanning(size)
    cut = (cut - cut.mean(1, keepdims=True)) * window
    full = 1 << int(np.ceil(np.log2(2 * size)))
    same = np.fft.irfft(np.abs(np.fft.rfft(cut, full)) ** 2)[:, : size // 2]
    own = np.fft.irfft(np.abs(np.fft.rfft(window, full)) ** 2)[: size // 2]
    same = same / np.maximum(same[:, :1], 1e-9) / (own / own[0])
    strong = np.sqrt((cut**2).mean(1))
    short, far = int(rate / high), min(int(rate / low), same.shape[1] - 2)
    peaks = (same[:, short:far] > same[:, short - 1 : far - 1]) & (same[:, short:far] >= same[:, short + 1 : far + 1])
    best = 8
    lags, much = np.zeros((len(same), best)), np.full((len(same), best), -1.0)
    for row in range(len(same)):
        at = np.flatnonzero(peaks[row]) + short
        if not len(at):
            continue
        # The true top lies between the samples.
        a, b, c = same[row, at - 1], same[row, at], same[row, at + 1]
        shift = 0.5 * (a - c) / np.minimum(a - 2 * b + c, -1e-9)
        top = b - 0.25 * (a - c) * shift
        # A little in favour of the shorter swing, or every second one would do as well.
        worth = top - 0.02 * np.log2((at + shift) * low / rate)
        order = np.argsort(-worth)[:best]
        lags[row, : len(order)], much[row, : len(order)] = (at + shift)[order], top[order]
    # The path through all of them that leaps least. The last way is to have no pitch at all.
    quiet = 0.45 + np.clip(0.25 - strong / max(strong.max(), 1e-9) / 0.12, 0, 0.6)
    score = np.concatenate([np.where(lags > 0, much - 0.02 * np.log2(np.maximum(lags, 1) * low / rate), -9.0), quiet[:, None]], axis=1)
    octave = np.concatenate([np.log2(np.maximum(lags, 1.0)), np.zeros((len(lags), 1))], axis=1)
    total, came = score[0].copy(), np.zeros(score.shape, int)
    for row in range(1, len(score)):
        leap = 0.35 * np.abs(octave[row - 1][:, None] - octave[row][None])
        leap[-1, :-1] = leap[:-1, -1] = 0.14
        leap[-1, -1] = 0.0
        ways = total[:, None] - leap
        came[row] = ways.argmax(0)
        total = ways.max(0) + score[row]
    path = np.zeros(len(score), int)
    path[-1] = total.argmax()
    for row in range(len(score) - 1, 0, -1):
        path[row - 1] = came[row, path[row]]
    rows = np.arange(len(score))
    lag = np.concatenate([lags, np.zeros((len(lags), 1))], axis=1)[rows, path]
    clear = np.concatenate([much, np.zeros((len(much), 1))], axis=1)[rows, path]
    return np.where(lag > 0, rate / np.maximum(lag, 1), 0.0), np.clip(clear, 0, 1)


def pitch(sound, rate):
    """The middle of its melody in hertz, how far it moves in half tones, from the lower to the
    upper tenth, how clear the voice is in decibels, and which part of the time it has a pitch."""
    a, b = spoken(sound, rate)
    high, clear = melody(sound, rate)
    high, clear = high[int(a / HOP) : int(b / HOP)], clear[int(a / HOP) : int(b / HOP)]
    on = high > 0
    if on.sum() < 5:
        return dict(middle=0.0, moves=0.0, clear=0.0, voiced=float(on.mean()) if len(on) else 0.0)
    tones = 12 * np.log2(high[on])
    much = np.clip(np.median(clear[on]), 1e-3, 0.999)
    return dict(
        middle=float(np.median(high[on])),
        moves=float(np.percentile(tones, 90) - np.percentile(tones, 10)),
        clear=float(10 * np.log10(much / (1 - much))),
        voiced=float(on.mean()),
    )


def fullness(sound, rate):
    """How far the voice stands out of its own breath, in decibels: the peak that its pitch makes in the
    cepstrum, as doctors measure hoarseness. A whisper has 5 or 6, a soft voice 10, a full one 14."""
    rate, sound = 16_000, resampled(sound, rate, 16_000)
    cut = frames(sound, rate, 0.064)
    strong = 10 * np.log10((cut**2).mean(1) + 1e-12)
    levels = 20 * np.log10(np.abs(np.fft.rfft(cut * np.hanning(cut.shape[1]))) + 1e-9)
    tops = np.abs(np.fft.irfft(levels))[:, : cut.shape[1] // 2]
    for along, wide in ((0, 7), (1, 3)):
        tops = np.apply_along_axis(lambda it: np.convolve(it, np.ones(wide) / wide, "same"), along, tops)
    tops, late = 20 * np.log10(tops + 1e-9), np.arange(tops.shape[1]) / rate
    some = late > 0.001
    slope, start = np.polyfit(late[some], tops[:, some].T, 1)
    out = (tops - late[None] * slope[:, None] - start[:, None])[:, (late > 1 / 330) & (late < 1 / 70)].max(1)
    return float(np.median(out[strong > np.percentile(strong, 95) - 15]))


def toned(sound, rate):
    """Which part of the vowels has a pitch at all, from 0 to 1: a clear voice 0.7 and more, a breathy one
    half of them, a whisper none. Unlike fullness it does not mind a creaking voice."""
    strong, high = strengths(sound, rate), melody(sound, rate)[0]
    size = min(len(strong), len(high))
    loud = strong[:size] > np.percentile(strong, 95) - 14
    return float((high[:size][loud] > 0).mean())


def ends(sound, rate):
    """How many half tones the voice goes up (or down) over the last third of a second that has pitch."""
    high, _ = melody(sound, rate)
    at = np.flatnonzero(high > 0)
    if len(at) < 12:
        return 0.0
    tail = at[at > at[-1] - 38]
    tones = 12 * np.log2(high[tail])
    return float(np.polyfit(tail * HOP, tones, 1)[0] * (tail[-1] - tail[0]) * HOP) if len(tail) > 6 else 0.0


# How fast.


def syllables(text, language="en"):
    """How many syllables a line has, about."""
    text = re.sub(r"\[.*?\]", " ", text.lower())
    count = 0
    for word in re.findall(r"[a-z']+", text):
        if language == "id":
            # Every vowel is a syllable, but for ai, au and oi at the end.
            count += max(len(re.findall(r"[aeiou]", re.sub(r"(ai|au|oi)$", "a", word))), 1)
            continue
        word = word.replace("'", "")
        many = len(re.findall(r"[aeiouy]+", word))
        if word.endswith("e") and not word.endswith(("le", "ee", "ie", "ye")) and many > 1:
            many -= 1
        if re.search(r"[^td]ed$", word) and many > 1:
            many -= 1
        if re.search(r"i[ao]", word) and not re.search(r"(ti|ci|si)o", word):
            many += 1
        count += max(many, 1)
    return max(count, 1)


def tempo(sound, rate, text, language="en"):
    """Syllables a second while somebody speaks, without the pauses."""
    a, b = spoken(sound, rate)
    return syllables(text, language) / max(b - a - sum(long for _, long in pauses(sound, rate, 0.18)), 0.1)


def beats(sound, rate):
    """The moments of the syllables: where the vowels are loudest."""
    size = 1 << int(np.ceil(np.log2(len(sound) + rate // 10)))
    f = np.fft.rfftfreq(size, 1 / rate)
    vowels = np.fft.irfft(np.fft.rfft(sound, size) * ((f > 300) & (f < 3300)), size)[: len(sound)]
    strong = strengths(vowels, rate)
    strong = np.convolve(np.pad(strong, 3, "edge"), np.hanning(9)[1:-1] / np.hanning(9)[1:-1].sum(), "valid")
    high, _ = melody(sound, rate)
    high = high[: len(strong)]
    top, found, low_since, last = np.percentile(strong, 95), [], -200.0, None
    for at in range(1, len(strong) - 1):
        if strong[at] > top - 25 and strong[at] >= strong[at - 1] and strong[at] > strong[at + 1] and high[at] > 0:
            dip = strong[found[-1] : at].min() if found else -200.0
            if not found or min(strong[found[-1]], strong[at]) - dip > 2.0:
                found.append(at)
            elif strong[at] > strong[found[-1]]:
                found[-1] = at
    return np.array(found) * HOP


def evenness(sound, rate):
    """How different the syllables that follow each other are in length, in percent (the index of
    Low and Grabe). It is high in English, where some are swallowed, and low in Indonesian."""
    gaps = np.diff(beats(sound, rate))
    gaps = gaps[gaps < 0.45]
    if len(gaps) < 4:
        return 0.0
    return float(100 * np.mean(np.abs(gaps[1:] - gaps[:-1]) / ((gaps[1:] + gaps[:-1]) / 2)))


# Of what kind.

MEL = 40


def mel(rate, size, low=80.0, high=7600.0, count=MEL):
    """Bands as the ear has them, each a triangle."""
    to, back = lambda f: 2595 * np.log10(1 + f / 700), lambda m: 700 * (10 ** (m / 2595) - 1)
    edges = back(np.linspace(to(low), to(high), count + 2))
    f = np.fft.rfftfreq(size, 1 / rate)
    up = (f[None] - edges[:-2, None]) / (edges[1:-1] - edges[:-2])[:, None]
    down = (edges[2:, None] - f[None]) / (edges[2:] - edges[1:-1])[:, None]
    return np.clip(np.minimum(up, down), 0, None)


def bands(sound, rate):
    """The strength of each band in every hundredth of a second (as logarithms), and in which of
    these somebody speaks."""
    sound = resampled(sound, rate, 16_000)
    cut = frames(np.append(sound[:1], sound[1:] - 0.95 * sound[:-1]), 16_000, 0.025) * np.hamming(400)
    power = np.abs(np.fft.rfft(cut, 512)) ** 2
    strong = strengths(sound, 16_000)[: len(power)]
    return np.log(power @ mel(16_000, 512).T + 1e-8), strong > np.percentile(strong, 95) - 30


def timbre(sound, rate, count=20):
    """The colour of the voice in every hundredth of a second in which it speaks: the shape of the
    spectrum in `count` numbers, without how loud it is."""
    levels, on = bands(sound, rate)
    at = np.arange(MEL)
    turn = np.cos(np.pi / MEL * (at + 0.5)[None] * np.arange(1, count + 1)[:, None]) * np.sqrt(2 / MEL)
    lift = 1 + 11 * np.sin(np.pi * np.arange(1, count + 1) / 22)
    return (levels[on] @ turn.T) * lift


def tilt(sound, rate):
    """How much stronger the voice is below 1000 hertz than from 1000 to 5000, in decibels: soft
    voices have much of it, pressed and shouting ones little."""
    sound = resampled(sound, rate, 16_000)
    cut = frames(sound, 16_000, 0.030) * np.hanning(480)
    power = np.abs(np.fft.rfft(cut, 512)) ** 2
    f = np.fft.rfftfreq(512, 1 / 16_000)
    strong = power.sum(1)
    power = power[strong > np.percentile(strong, 95) / 300]
    return float(10 * np.log10(power[:, (f > 80) & (f < 1000)].sum() / power[:, (f >= 1000) & (f < 5000)].sum()))


def tract(sound, rate, low=500.0, high=5000.0):
    """How long the throat and mouth are that make this sound, in centimetres: some 17 for a man,
    14.5 for a woman, less for a child. From the middle distance of the resonances of the vowels."""
    to = 10_000
    sound = resampled(sound, rate, to)
    high_, clear = melody(sound, to)
    cut = frames(np.append(sound[:1], sound[1:] - 0.97 * sound[:-1]), to, 0.030) * np.hamming(300)
    strong = (cut**2).mean(1)
    use = np.flatnonzero((high_[: len(cut)] > 0) & (clear[: len(cut)] > 0.85) & (strong > np.percentile(strong, 60)))
    found = []
    order = 10
    for row in use[:: max(len(use) // 400, 1)]:
        same = np.fft.irfft(np.abs(np.fft.rfft(cut[row], 1024)) ** 2)[: order + 1]
        square = same[np.abs(np.arange(order)[:, None] - np.arange(order)[None])] + np.eye(order) * same[0] * 1e-5
        shape = np.concatenate([[1], -np.linalg.solve(square, same[1:])])
        roots = np.roots(shape)
        roots = roots[roots.imag > 0.01]
        tones, wide = np.angle(roots) * to / 2 / np.pi, -np.log(np.abs(roots)) * to / np.pi
        tones = np.sort(tones[(wide < 500) & (tones > 200) & (tones < 4900)])
        if len(tones) >= 4:
            # A tube that is closed at one end rings at 1, 3, 5 and 7 quarters: the higher ones
            # depend least on what is said.
            found.append(35_000 / 4 * np.mean([5 / tones[2], 7 / tones[3]]))
    return float(np.median(found)) if len(found) > 5 else 0.0


# What is broken.


def clicks(sound, rate):
    """Where the wave jumps as no voice can, in seconds. The strokes of a creaking voice and the
    bursts of consonants are sharp too, but they do not stand alone among thousandths of silence."""
    bend = np.abs(np.convolve(sound, [1, -2, 1], "same"))
    near, own = int(0.004 * rate), max(int(0.0002 * rate), 2)
    whole = np.concatenate([[0], np.cumsum(np.pad(bend, near) ** 2)])
    at = np.arange(len(bend)) + near
    around = whole[at + near] - whole[at - near + 1] - (whole[at + own + 1] - whole[at - own])
    around = np.sqrt(np.maximum(around, 0) / (2 * near - 2 * own)) + 2e-4
    found = np.flatnonzero(bend > 14 * around)
    return [it / rate for n, it in enumerate(found) if n == 0 or it - found[n - 1] > 0.02 * rate]


def cut_off(sound, rate):
    """Whether it begins or ends in the middle of a word: how strong its first and last
    hundredths of a second are, against its loud ones, from 0 to 1."""
    size = rate // 100
    strong = np.sqrt((sound[: len(sound) // size * size].reshape(-1, size) ** 2).mean(1))
    loud = max(np.percentile(strong, 95), 1e-6)
    return float(strong[0] / loud), float(strong[-1] / loud)
