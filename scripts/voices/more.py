"""More of what people in the streets say, beside people.json: `more/VOICE.txt` has the words of one voice, what each line
is for, and in front of a new voice also who it is: its id at ElevenLabs, man or woman, whom it suits, and its name there.
These were spoken in the web app of ElevenLabs, a voice in a few goes, and lie in this repository, in assets/street, so
that `prepare-assets -- voices` finds them without a key and without paying for them again.

    python3 scripts/voices/more.py asks                      what there is to be spoken, go by go
    WHISPER=MODEL python3 scripts/voices/more.py cut FOLDER  cuts FOLDER/VOICE-GO.mp3 into lines, and lists them

annika-calm-29 and -30, and misa-calm-24 and -25, were cut by hand: `cut` puts the border between them into a word.
It needs numpy, ffmpeg and faster-whisper."""

import json
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "radio"))
PEOPLE = json.loads((HERE / "people.json").read_text())
OUT = HERE.parents[1] / "assets/street"
RATE = 48_000
CUES = {cue: mood for mood, cues in PEOPLE["scenes"].items() for cue in cues.split()}
LOUD = ("shouts", "fears", "police")
# The moods that are spoken in one go: nobody shouts right after a greeting.
GOES = {"calm": ("meets", "tells", "chats"), "upset": ("minds", "shouts", "fears")}


def plain(act):
    return re.sub(r"\s+", " ", re.sub(r"\[[^\]]*\]", "", act)).strip()


def read():
    """Who they are, and what each of them says: (what it is for, the words with directions)."""
    voices = []
    for file in sorted((HERE / "more").glob("*.txt")):
        voice = {"name": file.stem, "lines": []}
        for row in file.read_text().splitlines():
            if row.startswith("="):
                id, sex, suits, name = (it.strip() for it in row[1:].split("|", 3))
                voice |= {"id": id, "woman": sex == "woman", "suits": suits.split(), "from": name}
            elif row.strip():
                cue, words = row.split(":", 1)
                if cue not in CUES:
                    sys.exit(f"{file.name}: nobody ever says {cue}")
                voice["lines"] += [(cue, it.strip()) for it in words.split(" | ")]
        old = next((it for it in PEOPLE["voices"] if it["name"] == voice["name"]), None)
        voice["new"] = old is None
        voices.append(voice | ({"id": old["id"], "woman": old["woman"], "suits": old["suits"].split()} if old else {}))
    return voices


def goes(voice):
    return {go: [it for it in voice["lines"] if CUES[it[0]] in moods] for go, moods in GOES.items()}


def cut(folder):
    import numpy as np
    import podcast
    from ready import finished

    podcast.RATE = RATE
    OUT.mkdir(parents=True, exist_ok=True)
    voices, lines = [], []
    for number, voice in enumerate(read()):
        voices.append({it: voice[it] for it in ("name", "woman", "suits")})
        for go, said in goes(voice).items():
            pieces = podcast.cut(folder / f"{voice['name']}-{go}.mp3", [act for _, act in said])
            for index, ((cue, act), piece) in enumerate(zip(said, pieces)):
                id = f"{voice['name']}-{go}-{index}"
                sound = finished(piece.astype(np.float64), RATE, "upset" if CUES[cue] in LOUD else "calm", False)
                raw = (np.clip(sound, -1, 1) * 32767).astype("<i2").tobytes()
                subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", str(RATE), "-ac", "1", "-i", "-", "-b:a", "112k", str(OUT / f"{id}.mp3")], input=raw, check=True)
                lines.append({"voice": number, "cue": cue, "words": plain(act), "file": f"{id}.mp3"})
        print(f"{voice['name']}: {len(voice['lines'])} lines", flush=True)
    rows = lambda some: ",\n".join("  " + json.dumps(it, ensure_ascii=False) for it in some)
    (OUT / "index.json").write_text(f'{{\n "voices": [\n{rows(voices)}\n ],\n "lines": [\n{rows(lines)}\n ]\n}}\n')


if __name__ == "__main__":
    if sys.argv[1:2] == ["cut"]:
        cut(Path(sys.argv[2]))
    else:
        for voice in read():
            for go, said in goes(voice).items():
                print(f"## {voice['name']}-{go} {voice['id']}\n" + "\n\n".join(act for _, act in said) + "\n")
