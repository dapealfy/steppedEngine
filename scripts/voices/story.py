"""Speaks every line of the story, and makes the samples of the voices that speak them.

Since 28 December 2026 eleven.py speaks the lines of the story, with voices of ElevenLabs. This is how
it was done before, with a model on this Mac. It would write over the new lines: don't start it any more
without copying assets/downloads/story/voice and assets/story/takes.json first.

    PYTHON scripts/voices/story.py MODEL [NAME or ID ...]

PYTHON and MODEL come from the top of speak.py (target/speech/bin/python and target/speech/model).
It reads what is said from assets/story/*-lines.json and who speaks from cast.py, makes only what is
missing or has changed, and may be stopped at any time. For every line it speaks several takes,
measures all of them, lets macOS write down what it understands, and keeps the best:

    assets/voices/NAME/MOOD.wav and voice.json   the samples a voice is known by. They stay for ever.
    assets/downloads/story/voice/ID.wav          the lines, ready for the game, and index.json
    assets/story/takes.json                      which take each line is, to speak exactly that again
    target/story                                 all takes; may be deleted

The model needs the whole Mac. On one that is shared, let it speak in short blocks and do the rest
beside them, again and again until nothing is left to do:

    PYTHON scripts/voices/story.py MODEL --minutes 5.5     only speaks, and stops in time
    PYTHON scripts/voices/story.py --choose                only measures and chooses
    PYTHON scripts/voices/story.py --left                  says what is still to be done
    PYTHON scripts/voices/story.py --listen                puts all lines into one file for listening

For a line that is said wrong, write into the file of lines how it sounds as `say` (Changgala for
Canggala); `text` stays what the subtitle shows. To have a line spoken anew, change its `feel`, or
add `"again": 1` to it. With `"goes_on": true` it is spoken as if it came right after the sentences
of its sample: in exactly their mood, and `feel` is not listened to. same.py checks whether a line
is still the same voice.
"""

from __future__ import annotations

import difflib
import hashlib
import json
import re
import subprocess
import sys
import time
import zlib
from pathlib import Path

import numpy as np

import measure
import same
from cast import ACCENT, ACTED, BEFORE, CAST
from ready import finished

HERE = Path(__file__).resolve().parent
HOME = HERE.parents[1]
STORY = HOME / "assets/story"
VOICES = HOME / "assets/voices"
DONE = HOME / "assets/downloads/story"
TAKES = HOME / "target/story"
RECORD = STORY / "takes.json"
MODEL = "mlx-community/VoxCPM2-8bit with mlx-audio 0.6.13"
# How many takes of a line and of a sample are spoken at once, how often at most, and from which
# mark on a take is good.
LINE, SAMPLE, ROUNDS, GOOD = 3, 6, 4, -0.8
# The first sample of a voice may be played this much slower or faster, to make the voice as low or
# as high as cast.py wants it. A big man sounds just like that: a smaller one, a little slowed down.
SLOWED, HURRIED = 0.86, 1.12

# Names that nobody can know, for the speech recognition, and how else it writes some words down.
NAMES = "Rafael,Rafael Pello,Pello,Bobby,Mister Bobby,Ratna,Merak,Canggala,Nirwana,Lombok,Timor,Macanraja,RydeGo,Nak,Bu,Aduh,Wah,Rafa,Lex,Mutiara,Alvaro"
SPELT = {
    "raphael": "rafael", "yeah": "ya", "yah": "ya", "yeh": "ya", "okay": "ok", "mr": "mister", "15000000": "fifteenmillion", "15": "fifteen", "4": "four", "80000": "eightythousand",
    "80": "eighty", "10": "ten", "6": "six", "40": "forty", "1st": "first", "changgala": "canggala", "cangala": "canggala", "changala": "canggala", "nirvana": "nirwana",
    "ridego": "rydego", "wow": "wah", "whoa": "wah", "adu": "aduh", "nack": "nak", "knock": "nak", "knack": "nak", "boo": "bu", "oy": "hey", "uh": "", "um": "",
    "hmm": "hm", "mm": "hm", "mhm": "hm", "hah": "ha", "9003": "ninemillionthree", "9004": "ninemillionfour", "20000": "twentythousand",
    "10000": "tenthousand", "300": "threehundred", "200": "twohundred", "4000000": "fourmillion", "500000": "fivehundredthousand",
    "250": "twohundredandfifty", "250000": "twohundredandfiftythousand", "5": "five", "1": "one", "omelet": "omelette",
}  # fmt: skip
# What a word of the direction does to tempo, to the movement of the pitch, and to how soft the voice is in decibels.
FEELS = {
    r"\bfast|chatty": (1.12, 1.1, 0), r"\bslow|exhausted|asleep|sleepy": (0.8, 0.85, 1), r"tired|patient|long silence": (0.88, 0.85, 1),
    r"laugh|delighted|cheerful|loud": (1.0, 1.35, -2), r"amused|smil|impressed|humour|curious|persuading|puzzled": (1.0, 1.15, 0),
    r"flat|bored|recorded|plain|matter of fact": (0.95, 0.7, 0), r"quiet|low|soft|gentle|tender|barely|kind|warm": (0.93, 0.9, 1.5),
    r"anger|shaking|demanding|contempt|annoyed|horror|calling|shout": (1.05, 1.2, -2.5), r"cold|dangerous|careful|serious": (0.87, 0.8, 1),
    r"panting|out of breath|breathless": (1.05, 1.0, 0),
}  # fmt: skip


def language_of(line):
    return line.get("lang", "en")


def islander(name):
    """Whether a voice begins in Indonesian. Only then its English has that accent."""
    return "calm_id" in CAST[name].samples


def all_lines():
    return [it for file in sorted(STORY.glob("*-lines.json")) for it in json.loads(file.read_text())["lines"]]


def fingerprint(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


class Task:
    """Something that is to be spoken: a line, or a sample of a voice."""

    def __init__(self, name, who, mood, text, say, how, sample, language, closely, line=None):
        self.name, self.who, self.mood, self.text, self.how = name, who, mood, text, how
        # What the model reads may be spelled in another way than what is understood.
        self.say = say or text
        self.sample, self.language, self.closely, self.line = sample, language, closely, line
        self.again, self.goes_on = (line or {}).get("again", 0), (line or {}).get("goes_on", False)
        parts = [self.say, how, fingerprint(sample) if sample else "", closely, self.again] + ["goes on"] * self.goes_on
        self.recipe = hashlib.sha256(json.dumps(parts).encode()).hexdigest()[:12]
        self.folder = TAKES / name.replace("/", "-") / self.recipe
        # Nobody needs more time than that for it.
        self.longest = min(2.2 + measure.syllables(text, language) / 2.4 + 0.5 * text.count("...") + 1.2 * ("[" in self.say), 14.0)

    def seeds(self, part):
        count = LINE if self.line else SAMPLE
        name = f"{self.name}/{self.again}" if self.again else self.name
        return [zlib.crc32(f"{name}/{number}".encode()) for number in range(part * count, (part + 1) * count)]

    def takes(self):
        return sorted(self.folder.glob("*.wav"))

    def before(self):
        """What is said in the sample, if the line goes on from there."""
        about = json.loads((self.sample.parent / "voice.json").read_text())["samples"] if self.goes_on else []
        return next((it["say"] for it in about if it["file"] == self.sample.name), None)

    def next(self, good):
        """The seeds that are to be spoken now, if any."""
        for part in range(ROUNDS):
            if not all((self.folder / f"{seed}.wav").exists() for seed in self.seeds(part)):
                return self.seeds(part)
            if good:
                break
        return []


def sample_tasks(name):
    """The samples of a voice that are still missing and can be made: each needs the one it is spoken from."""
    folder, tasks = VOICES / name, []
    for mood, it in CAST[name].samples.items():
        of = folder / f"{it.of}.wav" if it.of else None
        if not (folder / f"{mood}.wav").exists() and (of is None or of.exists()):
            tasks.append(Task(f"{name}/{mood}", name, mood, it.text, it.say, it.how, of, it.language, it.closely))
    return tasks


def told(line):
    """The direction of a line, in words that say something to the model. It would add the noise of an
    engine or of a telephone if one were named."""
    feel = re.sub(r"(,\s*)?\b(over|on|from) (the|his|a) (engine|wind|phone|door)\b|, far away", "", line["feel"]).strip(", ")
    mood = {"whisper": "whispering, ", "shout": "shouting, ", "hurt": "in pain, "}.get(line["how"], "")
    accent = f"{ACCENT}, " if language_of(line) == "en" and islander(line["who"]) else ""
    # His voice is soft by itself. Without this, little more than breath is left of many lines.
    mood = "in a full, clear voice, " if line["who"] == "rafael" and line["how"] == "calm" else mood
    return accent + mood + ACTED.get(line["id"], feel)


def spelled(line):
    """A line as the model reads it."""
    return f"{BEFORE.get(line['id'], '')} {line.get('say', line['text'])}".strip()


def sample_for(line):
    """The sample a line is spoken from: that of its mood and language, or the nearest there is."""
    mood, language, there = line["how"], language_of(line), CAST[line["who"]].samples
    return next(it for it in (f"{mood}_{language}", mood if language == "en" else f"calm_{language}", "calm", "calm_id") if it in there)


def line_task(line):
    """The task for a line, or nothing if its sample is not there yet."""
    sample = VOICES / line["who"] / f"{sample_for(line)}.wav"
    closely = {"calm": 2.0, "upset": 2.3, "shout": 2.6}.get(line["how"], 2.2)
    if sample.exists():
        return Task(line["id"], line["who"], line["how"], line["text"], spelled(line), told(line), sample, language_of(line), closely, line)
    return None


# Listening.


def heard(files):
    """What macOS understands in each file: the text, and each word with its time and how sure it is."""
    tool = HOME / "target/hear"
    if not tool.exists() or tool.stat().st_mtime < (HERE / "hear.swift").stat().st_mtime:
        tool.parent.mkdir(exist_ok=True)
        subprocess.run(["xcrun", "swiftc", "-parse-as-library", "-O", str(HERE / "hear.swift"), "-o", str(tool)], check=True)
    result = {}
    for at in range(0, len(files), 40):
        words = [str(tool), "--words", "--names", NAMES, "en_US", *map(str, files[at : at + 40])]
        for row in subprocess.run(words, capture_output=True, text=True).stdout.splitlines():
            file, _, rest = row.partition("\t")
            if rest.startswith("{"):
                result[Path(file)] = json.loads(rest)
    return result


def letters(text):
    """A text as it sounds, more or less: small letters without anything between them."""
    # Numbers come back in figures, the large ones with commas in them.
    plain = re.sub(r"(?<=\d),(?=\d)", "", re.sub(r"\[.*?\]", " ", text.lower()))
    words = re.findall(r"[a-z0-9]+", plain.replace("'", "").replace("ride go", "rydego"))
    return "".join(SPELT.get(it, it) for it in words)


def reading(text):
    """The same text, read by the Indonesian voice of macOS: only to compare with, never for the game."""
    file = TAKES / "readings" / f"{hashlib.sha256(text.encode()).hexdigest()[:12]}.wav"
    if not file.exists():
        file.parent.mkdir(parents=True, exist_ok=True)
        done = subprocess.run(["say", "-v", "Damayanti", "--data-format=LEI16@24000", "-o", str(file), text], capture_output=True)
        if done.returncode:
            return None
    return measure.read(file)


def alike(one, other):
    """How far apart two recordings of the same words are, along the best way through both."""
    a, b = (phones(*it) for it in (one, other))
    far = np.sqrt(np.maximum((a**2).sum(1)[:, None] + (b**2).sum(1)[None] - 2 * a @ b.T, 0))
    total, steps = np.full((len(a) + 1, len(b) + 1), np.inf), np.zeros((len(a) + 1, len(b) + 1))
    total[0, 0] = 0
    for turn in range(2, len(a) + len(b) + 1):
        i = np.arange(max(1, turn - len(b)), min(len(a), turn - 1) + 1)
        j = turn - i
        ways = np.stack([total[i - 1, j - 1], total[i - 1, j], total[i, j - 1]])
        best = ways.argmin(0)
        total[i, j] = ways.min(0) + far[i - 1, j - 1]
        steps[i, j] = np.stack([steps[i - 1, j - 1], steps[i - 1, j], steps[i, j - 1]])[best, np.arange(len(i))] + 1
    return float(total[-1, -1] / steps[-1, -1])


def phones(sound, rate):
    """What is said, with as little as possible of who says it, fifty times a second."""
    levels, on = measure.bands(sound, rate)
    turn = np.cos(np.pi / measure.MEL * (np.arange(measure.MEL) + 0.5)[None] * np.arange(14)[:, None])
    shape = levels @ turn.T
    shape = (shape - shape[on].mean(0)) / (shape[on].std(0) + 1e-6)
    near = np.convolve(on, np.ones(9), "same") > 0
    return np.concatenate([shape, np.gradient(shape, axis=0) * 2.5], axis=1)[near][::2]


# Choosing.


def played(task, path):
    """A take as it will be used. The first sample of a voice is played slower or faster, if need be."""
    sound, rate = measure.read(path)
    if task.line or CAST[task.who].samples[task.mood].of:
        return sound, rate, 1.0
    low, high = CAST[task.who].hertz
    middle = measure.pitch(sound, rate)["middle"] or low
    turn = float(np.clip(1.0 if low < middle < high else np.sqrt(low * high) / middle, SLOWED, HURRIED))
    return (sound if turn == 1 else measure.resampled(sound, rate, int(rate / turn / 100) * 100)), rate, round(turn, 3)


def measured(task, path):
    """What can be measured of a take by itself."""
    sound, rate, turn = played(task, path)
    a, b = measure.spoken(sound, rate)
    it = dict(measure.pitch(sound, rate), played=turn, seconds=b - a, tempo=measure.tempo(sound, rate, task.text, task.language))
    it.update(tilt=measure.tilt(sound, rate), tract=measure.tract(sound, rate), even=measure.evenness(sound, rate))
    it.update(clicks=len(measure.clicks(sound, rate)), cut=measure.cut_off(sound, rate), rise=measure.ends(sound, rate))
    it["full"] = measure.fullness(sound, rate)
    it["pauses"] = [round(float(long), 2) for _, long in measure.pauses(sound, rate, 0.25)]
    return it, sound[int(a * rate) : int(b * rate)], rate


def numbers(task, voices):
    """Everything that is measured of the takes of a task. What was measured once is kept."""
    file = task.folder / "numbers.json"
    known = json.loads(file.read_text()) if file.exists() else {}
    new = [it for it in task.takes() if it.name not in known]
    # Takes from before this was measured.
    older = [it for it in task.takes() if "full" not in known.get(it.name, {"full": 0})]
    for path in older:
        known[path.name]["full"] = measure.fullness(*played(task, path)[:2])
    if older:
        file.write_text(json.dumps(known, indent=1, default=float))
    if not new:
        return known
    ears = heard(new) if task.language == "en" else {}
    for path in new:
        it, part, rate = measured(task, path)
        if voices and task.who in voices.own:
            it["like"], it["near"], it["nearly"] = voices.like(task.who, part, rate)
        if path in ears:
            words = ears[path]
            it["heard"], it["or"] = words["text"], words["others"]
            it["sure"] = float(np.mean([one["sure"] for one in words["words"]])) if words["words"] else 0.0
        elif task.language != "en":
            against = reading(task.text)
            it["away"] = alike((part, rate), against) if against and len(part) > rate // 5 else 9.0
        known[path.name] = it
    # Where nobody can write down what is said, the takes are compared with each other: what is
    # wrong is wrong in another way each time.
    if task.language != "en" and len(task.takes()) > 2:
        sounds = [measure.read(it) for it in task.takes()]
        apart = np.zeros((len(sounds), len(sounds)))
        for one in range(len(sounds)):
            for other in range(one):
                apart[one, other] = apart[other, one] = alike(sounds[one], sounds[other])
        for number, path in enumerate(task.takes()):
            known[path.name]["apart"] = float(np.median(np.delete(apart[number], number)))
    file.write_text(json.dumps(known, indent=1, default=float))
    return known


def right(task, it):
    """How much of the text was understood, from 0 to 1."""
    return max(difflib.SequenceMatcher(None, letters(task.text), letters(one), autojunk=False).ratio() for one in [it["heard"], *it["or"]])


def wanted(task):
    """The tempo, the movement and the softness that suit a line, from the numbers of the voice when it is calm."""
    tempo, moves, tilt = 1.0, 1.0, 0.0
    for words, (faster, more, softer) in FEELS.items():
        if re.search(words, task.how):
            tempo, moves, tilt = tempo * faster, moves * more, tilt + softer
    return np.clip(tempo, 0.72, 1.3), np.clip(moves, 0.6, 1.6), np.clip(tilt, -4, 4)


def mark(task, it, usual):
    """How good a take is: 0 is without fault. With it, all that is held against it."""
    faults = {}
    against = lambda name, much: faults.update({name: round(-float(much), 2)}) if much > 0.005 else None
    if "heard" in it:
        # A wrong word counts the more, the shorter the line is.
        against("words", 5.0 * (1 - right(task, it)))
        against("unsure", 1.5 * max(0.86 - it["sure"], 0) + 0.2 * (1 - it["sure"]))
        if task.text.rstrip().endswith("?") and not it["heard"].rstrip().endswith("?"):
            against("no question", 0.25)
    if "away" in it:
        against("words", 1.5 * max(it["away"] - usual["away"], 0) + 1.5 * max(it.get("apart", 0) - usual["apart"], 0))
    tempo, moves, tilt = wanted(task)
    if it["tempo"]:
        against("tempo", 2.2 * max(abs(np.log2(it["tempo"] / (usual["tempo"] * tempo))) - 0.22, 0))
    if it["voiced"] > 0.2:
        far = it["moves"] - usual["moves"] * moves
        # Too little movement is worse than too much of it.
        against("flat" if far < 0 else "restless", (0.13 if far < 0 else 0.05) * max(abs(far) - 1.5, 0))
        low, high = usual["height"]
        off = max(np.log2(usual["middle"] * low / max(it["middle"], 1)), np.log2(max(it["middle"], 1) / (usual["middle"] * high)), 0)
        against("pitch", 3.0 * off)
    # Nobody whispers who is not told to.
    against("breathy", 0.8 * max(usual.get("full", 0.0) - it["full"], 0))
    against("hard" if it["tilt"] < usual["tilt"] + tilt else "dull", 0.05 * max(abs(it["tilt"] - usual["tilt"] - tilt) - 4, 0))
    if "like" in it:
        against("not the voice", 4.0 * max(0.65 - it["like"], 0) + 1.0 * (it["nearly"] > it["like"]))
    against("clicks", 0.4 * it["clicks"])
    against("cut off", 4.0 * max(it["cut"][0] - 0.12, 0) + 4.0 * max(it["cut"][1] - 0.10, 0))
    against("pause", 1.2 * sum(max(long - (1.3 if "..." in task.text else 0.75), 0) for long in it["pauses"]))
    return sum(faults.values()), faults


def usual_of(task, all_numbers):
    """What the numbers of a take are compared with: the calm sample of its voice."""
    voice = CAST[task.who]
    middle = lambda name: float(np.median([it[name] for it in all_numbers.values() if name in it] or [0.0]))
    calm = VOICES / task.who / ("calm.wav" if (VOICES / task.who / "calm.wav").exists() else "calm_id.wav")
    usual = dict(away=np.percentile([it["away"] for it in all_numbers.values() if "away" in it] or [0], 25),
                 apart=np.percentile([it["apart"] for it in all_numbers.values() if "apart" in it] or [0], 25))  # fmt: skip
    if calm.exists():
        sound = measure.read(calm)
        tone = measure.pitch(*sound)
        usual.update(middle=tone["middle"], moves=max(tone["moves"], 4.0), tilt=measure.tilt(*sound), tempo=float(np.mean(voice.tempo)))
        usual["full"] = measure.fullness(*sound) * {"calm": 0.95, "upset": 0.8, "shout": 0.75}.get(task.mood, 0.0)
    else:
        usual.update(middle=float(np.sqrt(voice.hertz[0] * voice.hertz[1])), moves=7.0, tilt=middle("tilt"), tempo=float(np.mean(voice.tempo)))
    usual["height"] = {"upset": (1.0, 2.0), "shout": (1.3, 3.0), "whisper": (0.6, 1.5), "hurt": (0.75, 1.6)}.get(task.mood, (0.78, 1.4))
    return usual


def outside(value, low, high, wide):
    """How far a number is outside of its limits, in parts of `wide`."""
    return max(low - value, value - high, 0) / wide


def sample_mark(task, it):
    """How well a take suits as the sample of a voice."""
    voice, sample = CAST[task.who], CAST[task.who].samples[task.mood]
    faults = {}
    against = lambda name, much: faults.update({name: round(-float(much), 2)}) if much > 0.005 else None
    if "heard" in it:
        against("words", 6.0 * (1 - right(task, it)))
        against("unsure", 3.0 * max(0.92 - it["sure"], 0))
        # An Indonesian gives every syllable its time.
        against("no accent", 0.05 * max(it["even"] - 32, 0) * islander(task.who))
    if "apart" in it:
        against("words", 1.5 * max(it["away"] - 5.4, 0) + 1.0 * max(it["apart"] - 5.4, 0))
    if sample.of:
        calm = measure.pitch(*measure.read(VOICES / task.who / f"{'calm' if (VOICES / task.who / 'calm.wav').exists() else 'calm_id'}.wav"))["middle"]
        if it["voiced"] > 0.25:
            against("pitch", 5.0 * outside(np.log2(max(it["middle"], 1) / calm), *np.log2(sample.height), 1.0))
        if "like" in it:
            against("not the voice", 4.0 * max(0.65 - it["like"], 0) + 1.5 * (it["nearly"] > it["like"]))
    else:
        against("pitch", 6.0 * outside(np.log2(max(it["middle"], 1)), *np.log2(voice.hertz), 1.0))
        against("clear", 0.12 * outside(it["clear"], *voice.clear, 1.0))
    if task.mood.startswith("calm"):
        against("tract", 0.8 * outside(it["tract"], *voice.tract, 1.0))
        against("flat", 0.15 * max(4.5 - it["moves"], 0))
        against("restless", 0.08 * max(it["moves"] - 13, 0))
    against("tempo", 0.8 * outside(it["tempo"], voice.tempo[0], voice.tempo[1] * (1.15 if sample.of else 1.25), 1.0))
    against("clicks", 0.3 * it["clicks"])
    against("cut off", 4.0 * max(it["cut"][0] - 0.12, 0) + 4.0 * max(it["cut"][1] - 0.10, 0))
    against("pause", 0.8 * sum(max(long - 0.9, 0) for long in it["pauses"]))
    return sum(faults.values()), faults


# Keeping it.


def neat(thing):
    """JSON to be read by people too: lists of numbers stay on one line."""
    return re.sub(r"\[[\d\s,.-]+\]", lambda it: re.sub(r"\s+", " ", it[0]).replace("[ ", "[").replace(" ]", "]"), json.dumps(thing, indent=1, ensure_ascii=False)) + "\n"


def is_good(it):
    """Whether what is known of a chosen take is good enough. A voice that is half a whisper never is."""
    return it["mark"] >= GOOD and it["faults"].get("breathy", 0) > -0.4


def record():
    return json.loads(RECORD.read_text()) if RECORD.exists() else {}


def is_done(task, known):
    it = known.get(task.name)
    return bool(it) and it["recipe"] == task.recipe and (DONE / "voice" / f"{task.name}.wav").exists()


def choose(names, show=False):
    """Measures all takes there are and keeps the best sample and the best take of each line. Lines
    that have one already are left alone, unless there are new takes or they are named."""
    voices = same.Voices() if same.EVERYBODY.exists() else None
    for name in CAST:
        there = [it for it in (VOICES / name).glob("*.wav")]
        if voices and there:
            voices.add(name, [measure.read(it) for it in there])
    for name in CAST:
        for task in sample_tasks(name):
            if (names and name not in names) or not task.takes():
                continue
            marks = {file: sample_mark(task, it) for file, it in numbers(task, voices).items()}
            best = max(marks, key=lambda it: marks[it][0])
            tell(task, marks, best, show)
            if marks[best][0] < GOOD and task.next(False):
                continue
            keep_sample(task, best)
    known = record()
    for line in all_lines():
        task = line_task(line)
        if task is None or (names and line["id"] not in names and line["who"] not in names) or not task.takes():
            continue
        if not names and is_done(task, known) and known[task.name]["of"] == len(task.takes()):
            continue
        every = numbers(task, voices)
        usual = usual_of(task, every)
        marks = {file: mark(task, it, usual) for file, it in every.items()}
        best, understood = made_ready(task, marks)
        tell(task, marks, best, show)
        known[task.name] = dict(
            recipe=task.recipe, seed=int(best[:-4]), of=len(marks), mark=round(marks[best][0], 2), faults=marks[best][1], understood=understood,
            like=round(every[best].get("like", 0.0), 2), hertz=round(every[best]["middle"]), seconds=round(every[best]["seconds"], 2),
            sample=f"{task.who}/{task.sample.stem}", say=task.say, how=task.how, closely=task.closely,
        )  # fmt: skip
        RECORD.write_text(neat(known))
    index()


def made_ready(task, marks):
    """Writes the best take of a line for the game, and says which it is and what is understood in it.
    One that is not understood any more after that gives way to the next, if that is nearly as good."""
    chosen, file = f"{task.line.get('take')}.wav", DONE / "voice" / f"{task.name}.wav"
    order = [chosen] if chosen in marks else sorted(marks, key=lambda it: -marks[it][0])
    order = [it for it in order[:4] if marks[it][0] > marks[order[0]][0] - 0.8]
    for name in [*order, order[0]]:
        sound, rate = measure.read(task.folder / name)
        measure.write(file, finished(sound, rate, task.mood, task.line.get("line") == "phone"), rate)
        if task.language != "en":
            return name, None
        words = heard([file]).get(file, {"text": "", "others": []})
        if right(task, {"heard": words["text"], "or": words["others"]}) == 1:
            break
    return name, words["text"]


def tell(task, marks, best, show):
    mark_, faults = marks[best]
    print(f"{task.name}: best of {len(marks)} is {best[:-4]} with {mark_:.2f} {faults or ''}", flush=True)
    if show:
        for file, (value, why) in sorted(marks.items(), key=lambda it: -it[1][0]):
            print(f"    {file[:-4]:>10s} {value:6.2f} {why}")


def keep_sample(task, best):
    """From now on, this is how the voice sounds."""
    import takes

    folder, sample = VOICES / task.who, CAST[task.who].samples[task.mood]
    folder.mkdir(parents=True, exist_ok=True)
    file = folder / f"{task.mood}.wav"
    it, _, _ = measured(task, task.folder / best)
    sound, rate, turn = played(task, task.folder / best)
    # A soft sample would make a soft voice of everybody.
    louder = 10 ** ((-20 - measure.loudness(sound, rate)) / 20)
    measure.write(file, sound * min(louder, 0.9 / np.abs(sound).max()), rate)
    about = folder / "voice.json"
    voice = json.loads(about.read_text()) if about.exists() else {"name": task.who, "model": MODEL, "samples": []}
    # Takes that were spoken together have to be spoken together again to be exactly the same.
    together = next((task.seeds(part) for part in range(ROUNDS) if int(best[:-4]) in task.seeds(part)), None)
    there = {int(it.stem) for it in task.takes()}
    seeds = [it for it in together if it in there] if together else sorted(there)
    voice["samples"].append(
        dict(mood=task.mood, file=file.name, language=task.language, text=task.text, say=task.say, how=task.how, of=sample.of, closely=task.closely, steps=takes.STEPS,
             seed=int(best[:-4]), seeds=seeds, played=turn, hertz=round(it["middle"]), tempo=round(it["tempo"], 1), seconds=round(it["seconds"], 1), sha256=fingerprint(file))  # fmt: skip
    )
    about.write_text(neat(voice))
    print(f"  {task.who} has a sample for {task.mood}")


def index():
    """The list of all lines beside their files, in the order of the script."""
    found = []
    for line in all_lines():
        file = DONE / "voice" / f"{line['id']}.wav"
        if file.exists():
            sound, rate = measure.read(file)
            found.append(dict(id=line["id"], who=line["who"], file=file.name, seconds=round(len(sound) / rate, 3)))
    if found:
        rows = ",\n ".join(json.dumps(it) for it in found)
        (DONE / "voice/index.json").write_text(f"[{rows}]\n")


# Speaking.


def left(names):
    """What is still to be spoken: first the samples that lines need, then the lines, then the other samples."""
    known, story = record(), [it for it in all_lines() if not names or it["id"] in names or it["who"] in names]
    needed = {(it["who"], mood) for it in story for mood in roots(it["who"], sample_for(it))}
    samples, tasks = [], []
    for name in CAST:
        if not names or name in names or any(it["who"] == name for it in story):
            check(name)
            samples += [task for task in sample_tasks(name)]
    for line in sorted(story, key=lambda it: it["who"] != "rafael"):
        task = line_task(line)
        it = known.get(line["id"])
        if task and not (it and it["recipe"] == task.recipe and is_good(it)):
            tasks.append(task)
    first = [it for it in samples if (it.who, it.mood) in needed]
    # Every line once, before any line is spoken again.
    tasks = first + sorted(tasks, key=lambda it: len(it.takes())) + [it for it in samples if it not in first]
    return [(it, it.next(False)) for it in tasks if it.next(False)]


def roots(name, mood):
    """A sample and all those it comes from."""
    found = [mood]
    while CAST[name].samples[found[-1]].of:
        found.append(CAST[name].samples[found[-1]].of)
    return found


def check(name):
    """The samples are the voice. If one of them is not what it was, nothing may be spoken from it."""
    about = VOICES / name / "voice.json"
    for it in json.loads(about.read_text())["samples"] if about.exists() else []:
        file = VOICES / name / it["file"]
        if not file.exists() or fingerprint(file) != it["sha256"]:
            sys.exit(f"{file} is not the sample it was. Take it from the repository again: with another one, {name} would be somebody else.")


def speak(model, names, minutes=0):
    """Speaks what is left, and says whether all of it could be spoken. With a time, it goes on with
    more takes of each line until that is over. A sample has to be chosen before more takes of it make sense."""
    from takes import RATE, Actor

    began, actor, slowest, failed, samples = time.time(), None, 0.05, set(), set()
    while tasks := [it for it in left(names) if it[0].name not in failed | samples]:
        for task, seeds in tasks:
            most = len(seeds) * task.longest
            if minutes and time.time() - began + slowest * most > minutes * 60:
                return False
            actor = actor or Actor(model)
            start = time.time()
            try:
                sounds = actor.takes(task.say, task.how, seeds, task.sample, task.before(), task.closely, longest=task.longest)
            except Exception as error:
                print(f"{task.name} could not be spoken: {error!r}", flush=True)
                failed.add(task.name)
                continue
            for seed, sound in zip(seeds, sounds):
                measure.write(task.folder / f"{seed}.wav", sound, RATE)
            long, took = sum(map(len, sounds)) / RATE, time.time() - start
            slowest = max(slowest, took / most)
            samples |= set() if task.line else {task.name}
            print(f"{task.name}: {len(sounds)} takes, {long:.0f} s of sound in {took:.0f} s", flush=True)
        if not minutes:
            break
    return not failed


def listen():
    """All lines behind each other: Rafael's, and then everybody's in the order of the script. Says when each begins."""
    parts, at = [], 0.0
    for line in sorted(all_lines(), key=lambda it: it["who"] != "rafael"):
        file = DONE / "voice" / f"{line['id']}.wav"
        if file.exists():
            sound, rate = measure.read(file)
            print(f"{int(at // 60)}:{int(at % 60):02d} {line['who']}: {line['text']}")
            parts += [sound, np.zeros(int(0.7 * rate), np.float32)]
            at += len(sound) / rate + 0.7
    whole = DONE / "listen-voices.wav"
    measure.write(whole, np.concatenate(parts), rate)
    subprocess.run(["afconvert", "-f", "m4af", "-d", "aac", "-b", "128000", str(whole), str(whole.with_suffix(".m4a"))], check=True)
    whole.unlink()


def main():
    words = sys.argv[1:]
    options = {it for it in words if it in ("--choose", "--left", "--listen", "--show")}
    minutes = float(words[words.index("--minutes") + 1]) if "--minutes" in words else 0
    rest = [it for at, it in enumerate(words) if not it.startswith("--") and (at == 0 or words[at - 1] != "--minutes")]
    if "--left" in options:
        for task, seeds in left(set(rest)):
            print(f"{task.name}: {len(seeds)} takes")
        return
    if options & {"--choose", "--listen"}:
        if "--choose" in options:
            choose(set(rest), "--show" in options)
        if "--listen" in options:
            listen()
        return
    if not rest:
        sys.exit(__doc__)
    model, names = rest[0], set(rest[1:])
    if minutes:
        print("all is spoken" if speak(model, names, minutes) else "the time is over", flush=True)
        return
    while left(names) and speak(model, names):
        choose(names, "--show" in options)


if __name__ == "__main__":
    main()
