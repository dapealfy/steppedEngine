"""Speaks the lines of the story with ElevenLabs, a whole scene in one go, so that people answer each
other instead of reading one line after the other:

    target/eleven/bin/python scripts/voices/eleven.py                  every scene that is new or has changed
    target/eleven/bin/python scripts/voices/eleven.py supper mama      only these
    target/eleven/bin/python scripts/voices/eleven.py --more supper    one more take of these
    target/eleven/bin/python scripts/voices/eleven.py --choose         only cuts and chooses again, for nothing
    target/eleven/bin/python scripts/voices/eleven.py --cost           only says what it would cost
    target/eleven/bin/python scripts/voices/eleven.py --use mama_4=2   takes the second take of a line, whatever is measured

What is said comes from assets/story/*-lines.json: `text` is what one hears and reads, `feel` the
direction for the actor (never a whole sentence, or he reads it aloud), and `act` the same text with
directions inside of it, where the mood changes in the middle or somebody laughs. Who speaks with which
voice, and which lines belong together, stands in eleven.json. A changed line is spoken again together
with those around it. It writes

    assets/downloads/story/eleven/SCENE.n.wav    every take as it came, with a .json. They cost money: keep them.
    assets/downloads/story/voice/ID.wav          the lines, ready for the game
    assets/story/takes.json                      which take each line is, and what was measured in it

The key is ELEVENLABS_API_KEY in .env, which git does not know. This makes the Python environment:

    uv venv target/eleven --python 3.12 && uv pip install --python target/eleven/bin/python elevenlabs numpy
"""

from __future__ import annotations

import argparse
import base64
import difflib
import hashlib
import json
import os
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from threading import Lock

import numpy as np

import measure
from ready import finished
from story import NAMES, letters

HERE = Path(__file__).resolve().parent
HOME = HERE.parents[1]
STORY = HOME / "assets/story"
RAW = HOME / "assets/downloads/story/eleven"
DONE = HOME / "assets/downloads/story/voice"
CUTS = HOME / "target/story/eleven"
RECORD = STORY / "takes.json"
CAST = json.loads((HERE / "eleven.json").read_text())
# Letters with their directions cost so many credits each in a dialogue of Eleven v4 (measured on 2026-12-28).
PRICE = 0.4
# So many scenes are spoken at the same time.
HANDS = 4
# So many programs listen at the same time.
EARS = 2
# Rafael never whispers: so much of his vowels has a tone at least (see measure.toned).
TONED = 0.55
# Names that the speech recognition cannot know, besides those of story.py.
NAMES += ",Gede,Komang,Kadek,Yosep,Adi,Marten,Dika,Tini,Nyoman,Flores,rusos"
ONES = "- one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split()
TENS = "- - twenty thirty forty fifty sixty seventy eighty ninety".split()


def key():
    """Puts the key into the environment, where the package of ElevenLabs looks for it."""
    for row in (HOME / ".env").read_text().splitlines():
        if row.startswith("ELEVENLABS_API_KEY="):
            os.environ["ELEVENLABS_API_KEY"] = row.split("=", 1)[1].strip().strip("\"'")


def plain(act):
    """What one hears of a text with directions."""
    return re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]", "", act)).strip()


def counted(number):
    """A number in words, as somebody says it."""
    for size, name in ((1_000_000, "million"), (1000, "thousand"), (100, "hundred")):
        if number >= size:
            return f"{counted(number // size)} {name} {counted(number % size)}".strip()
    return (f"{TENS[number // 10]} {ONES[number % 10]}" if number >= 20 else ONES[number]).replace("-", "").strip()


def sounds(text):
    """The letters of a text as it sounds, whether numbers stand in it as words or in figures."""
    text = re.sub(r"(\d)\.(\d)", r"\1 point \2", text)
    text = re.sub(r"\d[\d,]*", lambda it: f" {counted(int(it[0].replace(',', '')))} ", text)
    # How macOS writes some names, and two words that it leaves out of numbers or puts into them.
    for heard, meant in (("raphael", "rafael"), ("marijuana", "nirwana"), ("one", ""), ("and", "")):
        text = letters(text).replace(heard, meant)
    return text


def read():
    """All lines by their names, and the names of the lines of every scene."""
    lines, scenes = {}, {name: ids.split() for name, ids in CAST["scenes"].items()}
    for file in sorted(STORY.glob("*-lines.json")):
        for line in json.loads(file.read_text())["lines"]:
            if plain(line.get("act", line["text"])) != line["text"]:
                sys.exit(f"{line['id']}: `act` says something else than `text`")
            lines[line["id"]] = line
            if file.name in CAST["alone"]:
                scenes[line["id"]] = [line["id"]]
    return lines, scenes


def asked(line):
    """What the model gets for a line: with its direction, and names as they sound."""
    text = line.get("act", line["text"])
    for name, sound in CAST["say"].items():
        text = re.sub(rf"\b{name}\b", sound, text)
    feel = f"[{line['feel']}] " if "feel" in line else ""
    return {"text": feel + text, "voice_id": CAST["voices"][line["who"]]["id"]}


def takes(scene):
    """The takes of a scene, the oldest first."""
    found = [json.loads(it.read_text()) for it in RAW.glob(f"{scene}.*.json")]
    return sorted(found, key=lambda it: it["take"])


def usable(take, line):
    """Where a line is in a take, if the take was spoken from the line as it is now."""
    at = take["ids"].index(line["id"]) if line["id"] in take["ids"] else None
    return at if at is not None and take["asked"][at] == asked(line) else None


def missing(scene, ids, lines):
    """What of a scene has to be spoken: all of it, or only what has changed, each time with the two lines
    before and after it, so that it still answers somebody."""
    new = [at for at, id in enumerate(ids) if all(usable(take, lines[id]) is None for take in takes(scene))]
    near = {it for at in new for it in range(at - 2, at + 3) if 0 <= it < len(ids)}
    parts = []
    for at in sorted(near):
        parts = [*parts[:-1], [*parts[-1], at]] if parts and parts[-1][-1] == at - 1 else [*parts, [at]]
    return [[ids[at] for at in part] for part in parts]


def speak(scene, ids, lines):
    """One more take of a scene."""
    import httpx
    from elevenlabs import ElevenLabs
    from elevenlabs.core.api_error import ApiError

    number = max([it["take"] for it in takes(scene)], default=0) + 1
    inputs = [asked(lines[it]) for it in ids]
    for wait in (0, 3, 8, 20, 40):
        time.sleep(wait)
        try:
            answer = ElevenLabs(timeout=240).text_to_dialogue.with_raw_response.convert_with_timestamps(
                inputs=inputs,
                model_id=CAST["model"],
                language_code="en",
                output_format="wav_48000",
                seed=1000 + number,
                settings={"stability": CAST["stability"], "similarity": CAST["similarity"]},
            )
            break
        except ApiError as error:
            if error.status_code != 429 and error.status_code < 500:
                return f"{scene}: refused, {error.status_code} {json.dumps(error.body)[:300]}"
        except httpx.TransportError:
            continue
    else:
        return f"{scene}: ElevenLabs could not be reached or was too busy; run it again"
    parts = sorted(answer.data.voice_segments, key=lambda it: it.dialogue_input_index)
    about = {
        "scene": scene,
        "take": number,
        "seed": 1000 + number,
        "cost": int(answer.headers.get("character-cost", 0)),
        "ids": ids,
        "asked": inputs,
        "parts": [[it.start_time_seconds, it.end_time_seconds, it.character_start_index, it.character_end_index] for it in parts],
        "letters": "".join(answer.data.alignment.characters),
        "begin": [round(it, 3) for it in answer.data.alignment.character_start_times_seconds],
        "end": [round(it, 3) for it in answer.data.alignment.character_end_times_seconds],
    }
    (RAW / f"{scene}.{number}.wav").write_bytes(base64.b64decode(answer.data.audio_base_64))
    (RAW / f"{scene}.{number}.json").write_text(json.dumps(about))
    return f"{scene}: take {number}, {about['parts'][-1][1]:.0f} s for {about['cost']} credits"


def silences(sound, rate):
    """Where nobody speaks in a take, for six hundredths of a second at least: [from, to] in seconds."""
    strong = np.convolve(measure.strengths(sound, rate), np.ones(3) / 3, "same")
    rest = np.concatenate([[False], strong < np.percentile(strong, 95) - 30, [False]])
    turns = np.flatnonzero(rest[1:] != rest[:-1]) * measure.HOP
    return strong, [(a, b) for a, b in zip(turns[::2], turns[1::2]) if b - a >= 0.06]


def recognised(take, words, lines):
    """When each line but the first begins, by the words that macOS has understood in the whole take."""
    said = [sounds(lines[id]["text"]) for id in take["ids"]]
    heard, when = "", []
    for word in words:
        some = sounds(word["word"])
        when += [word["from"] + (word["to"] - word["from"]) * (k + 0.5) / len(some) for k in range(len(some))]
        heard += some
    whole, starts = "".join(said), np.cumsum([0, *map(len, said)])
    match = {}
    for at, there, size in difflib.SequenceMatcher(None, whole, heard, autojunk=False).get_matching_blocks():
        if size > 1:
            match.update({at + k: when[there + k] for k in range(size)})
    begins = []
    for start in starts[1:-1]:
        before = [match[k] for k in range(max(start - 5, 0), start) if k in match]
        after = [match[k] for k in range(start, min(start + 5, len(whole))) if k in match]
        begins.append((before[-1] + after[0]) / 2 if before and after else None)
    return begins


def borders(take, sound, rate, words, lines):
    """From where to where each line of a take goes. ElevenLabs says when each begins, but the sound falls
    behind that by up to a second towards the end of a scene, a little more with every turn. So the
    falling behind is followed from line to line, such that every cut lies in a silence."""
    strong, rests = silences(sound, rate)
    long = len(sound) / rate
    late = long - take["parts"][-1][1]
    # Where the words are known it may fall behind further in the middle, and catch up again.
    behind = np.arange(min(late, 0) - (0.30 if words else 0.10), max(late, 0) + (2.00 if words else 0.14), 0.02)
    begins, heard = [it[0] for it in take["parts"][1:]], recognised(take, words, lines)
    cost, back = np.abs(behind) * 0.3, []
    for begin, by_ear in zip(begins, heard):
        places = begin + behind
        gap = np.full(len(places), 1.0)
        for a, b in rests:
            away = np.maximum(np.maximum(a - places, places - b), 0)
            gap = np.minimum(gap, away * 4 + 0.25 * (0.4 - min(b - a, 0.4)))
        ear = np.minimum(np.abs(places - by_ear), 0.8) * 0.9 if by_ear is not None else 0
        # From one line to the next it falls behind further, or stays; it hardly ever catches up.
        step = behind[None] - behind[:, None]
        turn = cost[:, None] + np.where(step < 0, 0.1 - 0.4 * step if words else 0.2 - 4 * step, 0.25 * step)
        back.append(turn.argmin(0))
        cost = turn.min(0) + gap + ear
    at, places = int(cost.argmin()), []
    for number in range(len(begins) - 1, -1, -1):
        places.append(begins[number] + behind[at])
        at = back[number][at]
    edges = [0.0]
    for place in reversed(places):
        near = min(rests, key=lambda it: max(it[0] - place, place - it[1], 0), default=None)
        if near and max(near[0] - place, place - near[1]) < 0.25:
            a, b = int(near[0] / measure.HOP), int(near[1] / measure.HOP)
        else:
            a, b = int((place - 0.08) / measure.HOP), int((place + 0.08) / measure.HOP)
        edges.append((a + int(np.argmin(strong[a : max(b, a + 1)])) + 0.5) * measure.HOP)
    return list(zip(edges, [*edges[1:], long]))


def listened(files):
    """What macOS understands in each file. It is kept, so that nothing has to be listened to twice."""
    tool, notes, lock = HOME / "target/hear", CUTS / "heard.json", Lock()
    if not tool.exists() or tool.stat().st_mtime < (HERE / "hear.swift").stat().st_mtime:
        subprocess.run(["xcrun", "swiftc", "-parse-as-library", "-O", str(HERE / "hear.swift"), "-o", str(tool)], check=True)
    known = json.loads(notes.read_text()) if notes.exists() else {}
    marks = {file: hashlib.md5(file.read_bytes()).hexdigest() for file in files}
    new = [file for file in files if marks[file] not in known]

    def some(part):
        words = [str(tool), "--words", "--names", NAMES, "en_US", *map(str, part)]
        for row in subprocess.run(words, capture_output=True, text=True).stdout.splitlines():
            file, _, rest = row.partition("\t")
            if rest.startswith("{"):
                known[marks[Path(file)]] = json.loads(rest)
        with lock:
            notes.write_text(json.dumps(known))

    with ThreadPoolExecutor(EARS) as pool:
        list(pool.map(some, [new[at : at + 6] for at in range(0, len(new), 6)]))
    return {file.stem: known[marks[file]] for file in files if marks[file] in known}


def measured(line, sound, rate):
    """What numbers say about a line, and how much is wrong with it (0 is nothing)."""
    whole = finished(sound, rate, line.get("how", "calm"), False)
    first, last = measure.cut_off(whole, rate)
    tone = measure.pitch(whole, rate)
    facts = {
        "seconds": round(len(whole) / rate, 2),
        "hertz": round(tone["middle"]),
        "moves": round(tone["moves"], 1),
        "toned": round(measure.toned(whole, rate), 2),
        "clicks": len(measure.clicks(whole, rate)),
        "ends": [round(first, 2), round(last, 2)],
    }
    faults = 0.2 * facts["clicks"] + max(first - 0.2, 0) + max(last - 0.2, 0)
    if line["who"] == "rafael":
        faults += 4 * max(TONED - facts["toned"], 0)
    return facts | {"faults": round(faults, 2)}


def understood(line, facts, ears):
    """The same with what macOS has understood."""
    likes = [difflib.SequenceMatcher(None, sounds(line["text"]), sounds(it), autojunk=False).ratio() for it in [ears.get("text", ""), *ears.get("others", [])]]
    if "right" not in facts:
        facts |= {"right": round(max(likes), 2), "understood": ears.get("text", ""), "faults": round(facts["faults"] + 4 * (1 - max(likes)), 2)}


def choose(names, lines, scenes, use):
    """Cuts all takes of these scenes into lines and keeps the best of each: all of them from the livelier
    take, apart from those that went wrong in it. Listening takes longest, so only to what may be kept."""
    record = {id: it for id, it in (json.loads(RECORD.read_text()) if RECORD.exists() else {}).items() if "scene" in it}
    CUTS.mkdir(parents=True, exist_ok=True)
    pieces, facts, order = {}, {}, {}

    def cut(name, take, words=()):
        """The lines of a take that are new or lie somewhere else than before."""
        file = RAW / f"{name}.{take['take']}.wav"
        sound, rate = measure.read(file)
        for (a, b), id in zip(borders(take, sound, rate, words, lines), take["ids"]):
            key, there = (id, take["take"]), (round(a, 3), round(b, 3))
            if usable(take, lines[id]) is None or key in pieces and pieces[key][3] == there:
                continue
            piece = sound[int(a * rate) : int(b * rate)]
            pieces[key] = piece, rate, take, there
            facts[key] = measured(lines[id], piece, rate)
            measure.write(CUTS / f"{id}.{take['take']}.wav", piece, rate)

    def listen(keys):
        ears = listened([CUTS / f"{id}.{take}.wav" for id, take in keys])
        for id, take in keys:
            understood(lines[id], facts[id, take], ears.get(f"{id}.{take}", {}))

    # Whoever only speaks to himself makes no longer rests between two lines than within one.
    alone = [RAW / f"{name}.{take['take']}.wav" for name in names if len({lines[id]["who"] for id in scenes[name]}) == 1 < len(scenes[name]) for take in takes(name)]
    whole = listened(alone)
    for name in names:
        for take in takes(name):
            cut(name, take, whole.get(f"{name}.{take['take']}", {}).get("words", []))
        numbers = sorted({take for id, take in pieces if id in scenes[name]})
        mean = lambda it, what: np.mean([min(facts[id, it][what], 15) for id in scenes[name] if (id, it) in facts])
        order[name] = sorted(numbers, key=lambda it: (round(2 * mean(it, "faults")), -mean(it, "moves")))
    for rank in range(max(map(len, order.values()), default=0)):
        now = [(name, order[name][rank]) for name in names if len(order[name]) > rank]
        poor = lambda id: min((facts[id, it].get("faults", 9) for it in order[name] if "right" in facts.get((id, it), {})), default=9) > 0.4
        keys = [(id, number) for name, number in now for id in scenes[name] if (id, number) in facts and poor(id)]
        listen(keys)
        # Where a word is missing, a cut may lie in the wrong silence: then the whole take is listened to.
        off = {(name, number) for name, number in now for id in scenes[name] if (id, number) in keys and facts[id, number]["right"] < 0.9 and len(scenes[name]) > 1}
        words = listened([RAW / f"{name}.{number}.wav" for name, number in off])
        for name, number in off:
            take = next(it for it in takes(name) if it["take"] == number)
            cut(name, take, words.get(f"{name}.{number}", {}).get("words", []))
        listen([key for key in pieces if key[1] == dict(off).get(pieces[key][2]["scene"]) and "right" not in facts[key]])
    for name in names:
        for id in scenes[name]:
            there = [it for it in order[name] if (id, it) in facts]
            if not there:
                continue
            best = min(there, key=lambda it: (facts[id, it]["faults"] if "right" in facts[id, it] else 9, there.index(it)))
            best = use.get(id, record.get(id, {}).get("use", best))
            sound, rate, about, _ = pieces[id, best if (id, best) in pieces else there[0]]
            line = lines[id]
            measure.write(DONE / f"{id}.wav", finished(sound, rate, line.get("how", "calm"), line.get("line") == "phone"), rate)
            record[id] = {"voice": CAST["voices"][line["who"]]["name"], "scene": name, "take": about["take"], "seed": about["seed"], "of": len(there), **facts[id, about["take"]]}
            if id in use:
                record[id]["use"] = use[id]
    RECORD.write_text(json.dumps({id: record[id] for id in lines if id in record}, indent=1, ensure_ascii=False) + "\n")
    return facts


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("scenes", nargs="*")
    ask.add_argument("--more", action="store_true")
    ask.add_argument("--choose", action="store_true")
    ask.add_argument("--cost", action="store_true")
    ask.add_argument("--use", nargs="*", default=[])
    ask.add_argument("--takes", type=int, default=CAST["takes"])
    wish = ask.parse_args()
    lines, scenes = read()
    use = {id: int(take) for id, take in (it.split("=") for it in wish.use)}
    names = [it for it in scenes if not wish.scenes or it in wish.scenes]
    if use and not wish.scenes:
        names = [it for it in scenes if set(scenes[it]) & set(use)]
    if unknown := set(wish.scenes) - set(scenes):
        sys.exit(f"no such scene: {', '.join(unknown)}")
    jobs = []
    for name in names:
        if wish.more:
            jobs.append((name, scenes[name]))
        elif not wish.choose and not use:
            jobs += [(name, part) for part in missing(name, scenes[name], lines) for _ in range(wish.takes)]
    price = sum(PRICE * sum(len(asked(lines[id])["text"]) for id in ids) for _, ids in jobs)
    print(f"{len(jobs)} takes to speak, about {price:.0f} credits")
    if wish.cost:
        return
    RAW.mkdir(parents=True, exist_ok=True)
    DONE.mkdir(parents=True, exist_ok=True)
    key()
    while jobs:
        # Two takes of one scene never at the same time, or they would get the same number.
        now = {}
        for name, ids in jobs:
            now.setdefault(name, ids)
        for job in now.items():
            jobs.remove(job)
        with ThreadPoolExecutor(HANDS) as pool:
            for told in pool.map(lambda it: speak(it[0], it[1], lines), now.items()):
                print(told, flush=True)
    facts = choose(names, lines, scenes, use)
    record = json.loads(RECORD.read_text())
    for name in names:
        for id in scenes[name]:
            it = record.get(id)
            if it and it["faults"] > 0.4:
                print(f"  look at {id}, take {it['take']} of {it['of']}: {lines[id]['text']!r} understood as {it.get('understood')!r}, tone {it['toned']}, clicks {it['clicks']}, ends {it['ends']}")


if __name__ == "__main__":
    main()
