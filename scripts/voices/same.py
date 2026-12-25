"""Is it still him? Compares recordings with the samples of a voice, in numbers.

    python3 scripts/voices/same.py rafael LINE.wav ...

For each file it says how much its timbre is that of the voice (1 is as much as his samples are, 0 no
more than anybody), how high and how fast it speaks, and whether it is the same person. It needs
numpy and nothing else, no model and no internet. The samples are those in assets/voices/NAME. A
file that is named like a line in assets/story is compared with the sample of its mood, and its tempo
is known because its text is. For any other file, `--mood whisper` says which mood it is, and
`--text "..."` what is said.

    python3 scripts/voices/same.py --learn FOLDER

This learns what voices are like in general, once, from a folder with one folder of recordings for
each voice (the people in the streets, assets/downloads/voices), into assets/voices/everybody.npz.

How it tells voices apart: the shape of the spectrum in every hundredth of a second (20 numbers) is
seen as drawn from 64 clouds, which are first laid through many voices and then moved to where the
samples of one voice lie. A recording is his if his clouds explain it clearly better than those of
everybody, and better than those of each other voice (the classic way: Reynolds, 2000). Among the
people in the streets, that is wrong for 2 to 3 lines in 100 that are longer than 0.8 seconds, from
whispering to screaming, and for 6 in 100 of those that are shorter. In the story it is easier: all
34 lines of Rafael in the prologue are his, and none of 400 recordings of others is taken for him.
"""

import json
import sys
from pathlib import Path

import numpy as np

import measure

HOME = Path(__file__).resolve().parents[2]
VOICES = HOME / "assets/voices"
EVERYBODY = VOICES / "everybody.npz"
TAKES = HOME / "assets/story/takes.json"
CLOUDS = 64
# From where on it is the same voice, and below what it is somebody else: 1 is as much as his samples
# are himself, 0 no more than anybody is.
SAME, DOUBT = 0.50, 0.30
# Half tones by which a line may be higher or lower than the sample of its mood.
HIGHER, LOWER = 6.0, 5.0
# Syllables a second that nobody would believe.
SLOW, FAST = 1.6, 8.5


def explained(frames, clouds):
    """How well clouds explain each frame, and for each cloud its share in that (as logarithms)."""
    weight, middle, wide = clouds
    each = -0.5 * (frames**2 @ (1 / wide).T - 2 * frames @ (middle / wide).T + (middle**2 / wide + np.log(2 * np.pi * wide)).sum(1))
    each = each + np.log(weight)
    top = each.max(1, keepdims=True)
    whole = top[:, 0] + np.log(np.exp(each - top).sum(1))
    return whole, np.exp(each - whole[:, None])


def laid(frames, count=CLOUDS, rounds=16):
    """Clouds through all frames."""
    dice = np.random.default_rng(1)
    middle = frames[dice.choice(len(frames), count, False)].astype(np.float64)
    wide, weight = np.tile(frames.var(0), (count, 1)).astype(np.float64), np.full(count, 1 / count)
    for _ in range(rounds):
        _, share = explained(frames, (weight, middle, wide))
        much = share.sum(0) + 1e-3
        middle = share.T @ frames / much[:, None]
        wide = np.maximum(share.T @ frames**2 / much[:, None] - middle**2, 0.02 * frames.var(0))
        weight = much / much.sum()
    return weight, middle, wide


def moved(frames, clouds, slow=12.0):
    """The clouds, moved to where the frames of one voice lie."""
    weight, middle, wide = clouds
    _, share = explained(frames, clouds)
    much = share.sum(0)
    part = (much / (much + slow))[:, None]
    return part * (share.T @ frames / np.maximum(much, 1e-6)[:, None]) + (1 - part) * middle


class Voices:
    """What voices are like in general, and those that one wants to know again."""

    def __init__(self, file=EVERYBODY):
        known = np.load(file)
        self.clouds = tuple(known[it].astype(np.float64) for it in ("weight", "middle", "wide"))
        self.others = {str(name): middle.astype(np.float64) for name, middle in zip(known["names"], known["others"])}
        self.own, self.usual = {}, {}

    def add(self, name, recordings):
        """Learns a voice from its recordings, pairs of samples and their rate."""
        frames = [measure.timbre(*it) for it in recordings]
        self.own[name] = moved(np.concatenate(frames), self.clouds)
        self.usual[name] = float(np.mean([self.better(it, self.own[name]) for it in frames]))

    def better(self, frames, middle):
        """How much better clouds that were moved explain what is heard than those of everybody."""
        weight, _, wide = self.clouds
        return float(explained(frames, (weight, middle, wide))[0].mean() - explained(frames, self.clouds)[0].mean())

    def like(self, name, sound, rate):
        """How much a recording is this voice: 1 is as much as its samples are, 0 no more than anybody.
        With it, the other voice that comes closest, and the same for that."""
        frames = measure.timbre(sound, rate)
        others = {it: self.better(frames, middle) for it, middle in {**self.others, **self.own}.items() if it != name}
        near = max(others, key=others.get)
        return self.better(frames, self.own[name]) / self.usual[name], near, others[near] / self.usual[name]


def samples(name):
    """The samples of a voice by their moods, and what is written about them."""
    about = json.loads((VOICES / name / "voice.json").read_text())
    return {it["mood"]: measure.read(VOICES / name / it["file"]) for it in about["samples"]}, about


def known_voices(*names):
    """Everybody whose samples are in assets/voices."""
    voices = Voices()
    for folder in sorted(it.parent for it in VOICES.glob("*/voice.json")):
        voices.add(folder.name, list(samples(folder.name)[0].values()))
    missing = [it for it in names if it not in voices.own]
    if missing:
        sys.exit(f"there are no samples of {', '.join(missing)} in {VOICES}")
    return voices


def lines():
    """All lines of the story by their names."""
    return {it["id"]: it for file in (HOME / "assets/story").glob("*-lines.json") for it in json.loads(file.read_text())["lines"]}


def judged(voices, name, sound, rate, calm, text=None, language="en"):
    """All that is compared, with a list of what is wrong."""
    like, near, nearly = voices.like(name, sound, rate)
    tone, usual = measure.pitch(sound, rate), calm
    off = 12 * np.log2(tone["middle"] / usual["middle"]) if tone["middle"] and usual["middle"] else 0.0
    fast = measure.tempo(sound, rate, text, language) if text else None
    wrong = []
    if like < SAME or nearly > like:
        wrong.append(f"the timbre is not {name}'s" if like < DOUBT or nearly > like else f"the timbre is only just {name}'s")
        wrong[-1] += f", {near} is closer" if nearly > like else ""
    # Whispers have hardly any pitch to compare.
    if min(tone["voiced"], usual["voiced"]) > 0.25 and not -LOWER < off < HIGHER:
        wrong.append(f"{abs(off):.0f} half tones {'higher' if off > 0 else 'lower'} than the sample")
    if fast and not SLOW < fast < FAST:
        wrong.append(f"{fast:.1f} syllables a second")
    return dict(like=like, near=near, nearly=nearly, hertz=tone["middle"], off=off, voiced=tone["voiced"], tempo=fast, wrong=wrong)


def compare(name, files, mood=None, text=None):
    voices, (own, _), story, all_right = known_voices(name), samples(name), lines(), True
    pitches = {it: measure.pitch(*sound) for it, sound in own.items()}
    print(f"timbre: from {SAME} on it is the same voice, below {DOUBT} it is another one")
    kept = json.loads(TAKES.read_text()) if TAKES.exists() else {}
    for file in files:
        line = story.get(Path(file).stem, {})
        if line.get("line") == "phone" and Path(file).stem in kept:
            # A telephone takes away most of what makes a voice. Its take was compared before that.
            like = kept[Path(file).stem]["like"]
            print(f"{Path(file).name}: timbre {like:+.2f} before it went through the phone, " + (f"it is {name}" if like >= SAME else "NOT SURE"))
            all_right = all_right and like >= SAME
            continue
        language = line.get("lang", "en")
        wanted = mood or line.get("how", "calm")
        with_language = f"{wanted}_{language}"
        wanted = with_language if with_language in pitches else wanted if wanted in pitches else "calm"
        it = judged(voices, name, *measure.read(file), pitches[wanted], text or line.get("text"), language)
        tempo = f"{it['tempo']:.1f} syllables/s, " if it["tempo"] else ""
        print(f"{Path(file).name}: timbre {it['like']:+.2f} (next: {it['near']} {it['nearly']:+.2f}), {it['hertz']:.0f} Hz ({it['off']:+.1f} half tones to {wanted}), {tempo}"
              + (f"NOT SURE: {'; '.join(it['wrong'])}" if it["wrong"] else f"it is {name}"))
        all_right = all_right and not it["wrong"]
    return all_right


def learn(folder):
    """Clouds through the recordings of many voices, and where those of each lie."""
    everyone = {}
    for one in sorted(it for it in Path(folder).iterdir() if it.is_dir()):
        everyone[one.name] = np.concatenate([measure.timbre(*measure.read(it)) for it in sorted(one.glob("*.wav"))])
    dice, least = np.random.default_rng(2), min(map(len, everyone.values()))
    # As much of each voice as of every other.
    clouds = laid(np.concatenate([it[dice.choice(len(it), least, False)] for it in everyone.values()]))
    others = np.array([moved(it[dice.choice(len(it), min(len(it), 4000), False)], clouds) for it in everyone.values()])
    EVERYBODY.parent.mkdir(parents=True, exist_ok=True)
    np.savez_compressed(EVERYBODY, weight=clouds[0].astype(np.float32), middle=clouds[1].astype(np.float32),
                        wide=clouds[2].astype(np.float32), names=list(everyone), others=others.astype(np.float32))
    print(f"{len(everyone)} voices, {sum(map(len, everyone.values())) / 100:.0f} seconds: {EVERYBODY}")


def main():
    words = sys.argv[1:]
    if words[:1] == ["--learn"] and len(words) == 2:
        return learn(words[1])
    more = {}
    for key in ("--mood", "--text"):
        if key in words:
            at = words.index(key)
            more[key[2:]] = words[at + 1]
            del words[at : at + 2]
    if len(words) < 2:
        sys.exit(__doc__)
    sys.exit(0 if compare(words[0], words[1:], **more) else 1)


if __name__ == "__main__":
    main()
