"""Speaks everything that people in the streets say, for `prepare-assets voices`.

    uv venv --python 3.12 target/speech
    uv pip install --python target/speech/bin/python mlx-audio==0.6.13
    target/speech/bin/hf download mlx-community/VoxCPM2-8bit --local-dir target/speech/model
    target/speech/bin/python scripts/voices/speak.py target/speech/model [name of one voice or cue ...]

It writes assets/downloads/voices/<voice>/<cue>-<n>.wav and index.json beside them. What is
said is in lines.json; the names of the cues are those of `Cue` in crates/play/src/crowd/mind.rs.
With names of voices only those speak, and with names of cues only those lines are looked at:
`speak.py MODEL emily greets bye`. The index lists what is there, so a pack can be made at any time.

In lines.json, `en` and `id` are what the voices of each language say, and `talk` is what everybody
answers when the player speaks to them: in English whatever their own language is, the Indonesian
voices with their accent. `sub` says in English what the Indonesian lines mean, for the subtitles.

The voices belong to nobody: VoxCPM2 makes them up from a description. It is free under the
Apache License 2.0, also in games that are sold. All of it takes about an hour on a Mac with
an M2 chip and 8 GB, on which nothing else should run meanwhile, and 3.7 GB on the disk that
may go afterwards. If it is stopped, it goes on from there the next time: only what is not
there yet is spoken, and what was wrong. A voice whose folder is deleted speaks anew.

First each voice says a few calm sentences. Those are the sample that it is known by, and the
same voice says some more from them: upset, shouting and hurt. Each line is spoken from the
sample whose mood it has. macOS then writes down what it hears, and whatever it understands
wrong is spoken again.
"""

import difflib
import json
import os
import pathlib
import re
import subprocess
import sys
import wave
import zlib

import numpy as np

HERE = pathlib.Path(__file__).resolve().parent
TO = HERE.parents[1] / "assets/downloads/voices"
RATE = 24_000

# Name, whether it is a woman's, language, which people it suits best, and what it is like.
VOICES = [
    ("arthur", False, "en", "european", "A man in his forties, British accent, warm and slightly raspy voice"),
    ("tyler", False, "en", "", "A man in his twenties, American accent, easygoing everyday voice"),
    ("arjun", False, "en", "southasian", "A man in his thirties, Indian accent, clear and friendly voice"),
    ("kwame", False, "en", "african", "A man in his thirties, West African accent, deep resonant voice"),
    ("jun", False, "en", "eastasian", "A man in his twenties, light Japanese accent, soft-spoken everyday voice"),
    ("wayan", False, "id", "southeastasian", "An Indonesian man in his thirties, friendly everyday voice"),
    ("fiona", True, "en", "european", "A woman in her forties, British accent, warm and a little husky voice"),
    ("emily", True, "en", "", "A woman in her twenties, American accent, bright everyday voice"),
    ("priya", True, "en", "southasian", "A woman in her twenties, Indian accent, lively and clear voice"),
    ("amara", True, "en", "african", "A woman in her thirties, West African accent, full warm voice"),
    ("mei", True, "en", "eastasian", "A woman in her twenties, light Chinese accent, soft clear voice"),
    ("ayu", True, "id", "southeastasian", "An Indonesian woman in her twenties, lively everyday voice"),
]

# These came out as high as a child's, and are played this much deeper.
DEEPER = {"mei": 0.88, "ayu": 0.91}

# How each mood sounds, from which sample it is made, how closely it follows the description,
# and how much higher than when they are calm the voice should get at least.
MOODS = {
    "calm": ("relaxed, natural", None, 2.0, 0.0),
    "upset": ("angry, indignant, raising the voice", "calm", 2.6, 1.25),
    "shout": ("furious, screaming at a thief", "upset", 3.0, 1.6),
    "hurt": ("in pain, groaning, trembling voice", "calm", 2.4, 0.0),
}

SAMPLES = {
    "en": {
        "calm": "Hi. I'm just waiting for a friend. We wanted to walk down to the beach later, and get something to eat.",
        "upset": "What is wrong with you? You can't just do that to people! Look at this. Look what you did! Say something!",
        "shout": "Stop! Come back here! Somebody stop that car! That's my car! Give it back right now!",
        "hurt": "Ow... my leg. It really hurts. I can't get up. Please, somebody help me.",
    },
    "id": {
        "calm": "Hai. Saya lagi tunggu teman. Nanti sore kami mau jalan-jalan ke pantai, terus cari makan.",
        "upset": "Kamu ini kenapa, sih? Jangan seenaknya begitu sama orang! Lihat ini. Lihat apa yang kamu lakukan!",
        "shout": "Berhenti! Jangan lari! Tolong, tangkap dia! Itu mobil saya! Kembalikan mobil saya sekarang juga!",
        "hurt": "Aduh... kaki saya. Sakit sekali. Saya tidak bisa berdiri. Tolong, siapa saja, tolong saya.",
    },
}

# From which sample each line is spoken, and how.
CUES = {
    "what_are_you_doing": ("calm", "puzzled, a little suspicious"),
    "what_do_you_want": ("upset", "uneasy and annoyed"),
    "leave_me": ("upset", "fed up, loud and angry"),
    "followed": ("upset", "nervous and annoyed"),
    "shoved": ("upset", "startled and annoyed"),
    "hello": ("calm", "friendly, cheerful, smiling"),
    "my_car": ("shout", "furious and desperate, screaming"),
    "thief": ("shout", "screaming after a thief who runs away"),
    "car_gone": ("calm", "stunned, sad, close to tears"),
    "wrecked": ("shout", "furious, yelling"),
    "took_it": ("upset", "shocked and excited, loud"),
    "oh_god": ("shout", "horrified, shocked"),
    "my_friend": ("shout", "horrified, screaming, voice breaking"),
    "comfort": ("calm", "worried, gentle, soothing"),
    "scolds": ("upset", "indignant, shouting"),
    "scolds_for_friend": ("shout", "enraged, close to tears"),
    "almost_hit": ("shout", "startled, yelling angrily"),
    "you_again": ("upset", "irritated, contemptuous"),
    "ouch": ("hurt", "in pain, groaning"),
    "help": ("shout", "terrified, screaming for help"),
    "blocked": ("shout", "impatient driver yelling out of the window"),
    "police": ("upset", "upset, out of breath, on the phone"),
    "ambulance": ("upset", "panicking, urgent, on the phone"),
    "phone": ("calm", "casual, chatting on the phone"),
    "chat": ("calm", "lively, amused, chatting with a friend"),
    "reply": ("calm", "amused, interested"),
    "party": ("shout", "thrilled, cheering at a party"),
    # What they answer when the player speaks to them.
    "greets": ("calm", "friendly, cheerful, smiling"),
    "morning": ("calm", "friendly, fresh, cheerful"),
    "evening": ("calm", "friendly, relaxed, warm"),
    "night": ("calm", "a little surprised, friendly, quiet"),
    "rain": ("calm", "friendly, amused, raising the voice over the rain"),
    "again": ("calm", "amused, friendly, recognising somebody"),
    "busy": ("calm", "hurried, apologetic, friendly"),
    "fine": ("calm", "friendly, relaxed, chatting"),
    "to_work": ("calm", "friendly, a little weary, chatting"),
    "to_eat": ("calm", "cheerful, hungry, chatting"),
    "to_home": ("calm", "tired, content, chatting"),
    "to_fun": ("calm", "relaxed, cheerful, chatting"),
    "at_beach": ("calm", "relaxed, happy, chatting"),
    "waiting": ("calm", "relaxed, a little bored, chatting"),
    "welcome": ("calm", "warm, welcoming, pleased"),
    "hot": ("calm", "amused, groaning about the heat"),
    "wet": ("calm", "amused, easygoing, chatting"),
    "bye": ("calm", "friendly, warm, saying goodbye"),
    "enough": ("calm", "impatient, firm, ending the talk"),
    "forgiven": ("calm", "grudging, calming down"),
}
# How the Indonesian voices are told to speak English.
ACCENT = "speaking English with an Indonesian accent"
# Said with a laugh or a sigh.
SOUNDS = {"And then the monkey took my sunglasses!": "[laughing]", "My car... it's gone.": "[sigh]", "Unbelievable.": "[sigh]"}

# How often a line may be spoken again if something is wrong with it.
TRIES = 5


def chosen(voice, lines, half=False):
    """What one voice says: all of what there is little of, and every other line of the rest. With
    `half` it is every other line however few there are."""
    for number, text in enumerate(lines):
        if len(lines) <= 4 and not half or (number + voice) % 2 == 0 or len(lines) == 5 and number == (3 * voice + 1) % 5:
            yield number, text


class Speaker:
    """VoxCPM2, with every sample taken in only once."""

    def __init__(self, folder):
        import mlx.core as mx
        import mlx.nn as nn
        from mlx_audio.tts.models.voxcpm2 import audio_vae
        from mlx_audio.tts.utils import load

        self.mx = mx
        mx.set_cache_limit(64 << 20)
        # All of it is needed for every sound. If other programs could push parts of it out of
        # memory, it would come back from the disk over and over, and each line took a minute.
        mx.set_wired_limit(3 << 30)
        self.model = load(str(folder))
        # Its size decides whether a Mac with 8 GB can do this: these parts have 16 bits still.
        for part in (self.model.feat_encoder, self.model.feat_decoder):
            nn.quantize(part, group_size=64, bits=8)
        mx.eval(self.model.parameters())
        mx.clear_cache()
        # The sound of a line is worked out in steps, and not at once, which took 2 GB more.
        whole = audio_vae.CausalResidualUnit.__call__

        def step(unit, values):
            result = whole(unit, values)
            mx.eval(result)
            return result

        audio_vae.CausalResidualUnit.__call__ = step
        known, encode = {}, type(self.model)._encode_wav

        def once(model, audio, padding_mode="right", **more):
            if (audio, padding_mode) not in known:
                known[audio, padding_mode] = encode(model, audio, padding_mode=padding_mode, **more)
                mx.eval(known[audio, padding_mode])
                mx.clear_cache()
            return known[audio, padding_mode]

        type(self.model)._encode_wav = once

    def say(self, file, text, how, sample=None, closely=2.0, luck=0):
        """Speaks one line into a file."""
        self.mx.random.seed(zlib.crc32(f"{file.parent.name}/{file.name}/{luck}".encode()))
        more = {"ref_audio": str(sample)} if sample else {}
        result = next(self.model.generate(text=text, instruct=how, cfg_value=closely, inference_timesteps=9, max_tokens=90, **more))
        sound = np.array(result.audio, np.float32).reshape(-1)
        assert result.sample_rate == 2 * RATE
        write(file, halved(sound))


def halved(sound):
    """Half as many samples, without what is too high for them."""
    at = np.arange(-32, 33)
    filter_ = np.sinc(at * 0.48) * 0.48 * np.blackman(len(at))
    return np.convolve(sound, filter_, "same")[::2]


def write(file, sound):
    file.parent.mkdir(parents=True, exist_ok=True)
    half = file.with_suffix(".half")
    with wave.open(str(half), "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        out.writeframes((np.clip(sound, -1.0, 1.0) * 32_767).astype("<i2").tobytes())
    os.replace(half, file)


def read(file):
    with wave.open(str(file)) as it:
        return np.frombuffer(it.readframes(it.getnframes()), "<i2").astype(np.float32) / 32_768


def strengths(sound):
    """How strong it is in every hundredth of a second."""
    step = RATE // 100
    return np.sqrt((sound[: len(sound) // step * step].reshape(-1, step) ** 2).mean(1))


def is_cut(sound):
    """Whether it begins or ends in the middle of a word."""
    strong = strengths(sound)
    return max(strong[0], strong[-1]) > 0.18 * np.percentile(strong, 95)


def lasts(sound):
    """How many seconds somebody speaks, without the silence around it."""
    strong = strengths(sound)
    heard = np.flatnonzero(strong > 0.03 * max(strong.max(initial=0.0), 1e-6))
    return (heard[-1] - heard[0] + 1) / 100 if len(heard) and strong.max() > 0.002 else 0.0


def pitch(sound):
    """How high a voice is, on the whole: how often a second it swings."""
    size, step = int(RATE * 0.045), RATE // 100
    if len(sound) < size:
        return 0.0
    frames = np.lib.stride_tricks.sliding_window_view(sound, size)[::step] * np.hanning(size)
    same = np.fft.irfft(np.abs(np.fft.rfft(frames, 2 * size)) ** 2)[:, :size]
    window = np.fft.irfft(np.abs(np.fft.rfft(np.hanning(size), 2 * size)) ** 2)[:size]
    same = same / np.maximum(same[:, :1], 1e-9) / np.maximum(window / window[0], 0.05)
    low, high = RATE // 520, RATE // 70
    found = []
    for row, strong in zip(same[:, low:high], np.sqrt((frames**2).mean(1))):
        if row.max() > 0.5 and strong > 1e-3:
            # The shortest swing that fits nearly as well as the best.
            found.append(RATE / (low + int(np.argmax(row > 0.88 * row.max()))))
    return float(np.median(found)) if found else 0.0


def plain(text):
    text = re.sub(r"\[.*?\]", "", text.lower()).replace("okay", "ok").replace("8", "eight")
    return re.sub(r"[^a-z]", "", text)


def heard(files, folder=HERE.parents[1] / "target"):
    """What macOS understands, or nothing where it cannot listen."""
    tool = folder / "hear"
    if not tool.exists() or tool.stat().st_mtime < (HERE / "hear.swift").stat().st_mtime:
        done = subprocess.run(["xcrun", "swiftc", "-parse-as-library", "-O", str(HERE / "hear.swift"), "-o", str(tool)], capture_output=True)
        if done.returncode:
            return {}
    lines = subprocess.run([str(tool), "en_US", *map(str, files)], capture_output=True, text=True).stdout.splitlines()
    return {pathlib.Path(line.split("\t")[0]): line.split("\t")[1] for line in lines if "\t" in line and "\tERROR" not in line}


def wrong(jobs):
    """Which lines did not come out right, and how far off each is."""
    english = [it["file"] for it in jobs if it["english"]]
    understood = heard(english) if english else {}
    result = {}
    for it in jobs:
        sound = read(it["file"])
        words, long = plain(it["text"]), lasts(sound)
        off = 0.4 * is_cut(sound)
        # Nobody speaks faster or slower than that.
        if not len(words) / 26 < long < 1.3 + len(words) / 6.5 + 2.0 * ("[" in it["say"]):
            off += 1.0
        if it["file"] in understood:
            off += 1.0 - difflib.SequenceMatcher(None, words, plain(understood[it["file"]]), autojunk=False).ratio()
        if off > 0.22:
            result[it["file"]] = off
    return result


def samples(speaker, name, woman, language, like):
    """The few sentences that a voice is known by, in every mood. Once chosen, they stay."""
    known, calm = {}, 0.0
    for mood, (how, of, closely, higher) in MOODS.items():
        known[mood] = TO / name / f"sample-{mood}.wav"
        text, tries = SAMPLES[language][mood], {}
        for luck in range(0 if known[mood].exists() else TRIES):
            file = TO / name / f"sample-{mood}-{luck}.wav"
            speaker.say(file, text, how if of else f"{like}, {how}", known.get(of), closely, luck)
            bad = wrong([dict(file=file, text=text, say=text, english=language == "en")]).get(file, 0.0)
            high = pitch(read(file))
            # As high as it should be, and every word right.
            if mood == "calm":
                low, top = (150.0, 290.0) if woman else (75.0, 165.0)
                bad += 0.0 if low < high < top else 1.0
            else:
                bad += max(higher - high / calm, 0.0)
            tries[file] = bad
            if bad == 0.0:
                break
        if tries:
            best = min(tries, key=tries.get)
            os.replace(best, known[mood])
            print(f"  {name} {mood}: {pitch(read(known[mood])):.0f} Hz, off by {tries[best]:.2f}", flush=True)
            for file in tries:
                file.unlink(missing_ok=True)
        calm = pitch(read(known[mood])) if mood == "calm" else calm
    return known


def main():
    folder, names = pathlib.Path(sys.argv[1]), set(sys.argv[2:])
    wanted, only = names - set(CUES), names & set(CUES)
    lines = json.loads((HERE / "lines.json").read_text())
    index, speaker = {"voices": [], "lines": []}, None
    for voice, (name, woman, language, people, like) in enumerate(VOICES):
        index["voices"].append({"name": name, "woman": woman, "people": people, "pitch": DEEPER.get(name, 1.0)})
        jobs = []
        own = [(cue, texts, language, False) for cue, texts in lines[language].items()]
        for cue, texts, spoken, half in own + [(cue, texts, "en", True) for cue, texts in lines["talk"].items()]:
            for number, text in chosen(voice, texts, half):
                # The same sentence has the same number in every voice.
                same = number + (100 if spoken == "id" else 0)
                file = f"{name}/{cue}-{number}.wav"
                index["lines"].append({"voice": voice, "cue": cue, "text": same, "file": file})
                say = f"{SOUNDS.get(text, '')} {text}".strip()
                jobs.append(dict(file=TO / file, cue=cue, text=text, say=say, english=spoken == "en", accent=spoken != language))
        jobs = [it for it in jobs if not only or it["cue"] in only]
        if wanted and name not in wanted:
            continue
        there = [it for it in jobs if it["file"].exists()]
        bad = wrong(there) if there else {}
        left, best = [it for it in jobs if it not in there or it["file"] in bad], {}
        if not left:
            continue
        speaker = speaker or Speaker(folder)
        known = samples(speaker, name, woman, language, like)
        for luck in range(TRIES):
            for it in left:
                mood, how = CUES[it["cue"]]
                how = f"{ACCENT}, {how}" if it["accent"] else how
                speaker.say(it["file"], it["say"], how, known[mood], 2.0 + 0.2 * (mood == "shout"), luck)
            bad = wrong(left)
            for it in left:
                off = bad.get(it["file"], 0.0)
                if it["file"] not in best or off < best[it["file"]][0]:
                    best[it["file"]] = (off, it["file"].read_bytes())
            count, left = len(left), [it for it in left if it["file"] in bad]
            print(f"  {name}: {len(left)} of {count} lines have to be spoken again", flush=True)
            if not left:
                break
        # Of whatever never came out right, what came closest.
        for file, (off, sound) in best.items():
            file.write_bytes(sound)
        for it in left:
            print(f"  {name} never said this well (off by {best[it['file']][0]:.2f}): {it['text']}", flush=True)
        print(f"{name}: {len(jobs)} lines, {sum(lasts(read(it['file'])) for it in jobs):.0f} s", flush=True)
    TO.mkdir(parents=True, exist_ok=True)
    index["lines"] = [it for it in index["lines"] if (TO / it["file"]).exists()]
    (TO / "index.json").write_text(json.dumps(index, indent=1))


if __name__ == "__main__":
    main()
