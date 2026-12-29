"""Speaks what people in the streets say with ElevenLabs. The words stand in people.json, voice by voice, and everybody
speaks one mood after the other, each in one go: eleven.py, whose ways and options these are, says how that works.

    target/eleven/bin/python scripts/voices/street.py                     every mood that is new or has changed
    target/eleven/bin/python scripts/voices/street.py ruby-fears          only this one: a voice and one of the scenes
    target/eleven/bin/python scripts/voices/street.py --cost              only says what it would cost
    target/eleven/bin/python scripts/voices/street.py --use ruby-help-1=2 takes the second take of a line

It writes

    assets/downloads/voices/eleven/VOICE-SCENE.n.wav    every take as it came, with a .json. They cost money: keep them.
    assets/downloads/voices/people/ID.wav               the lines, ready for the game
    assets/downloads/voices/index.json                  what each of them is, for `prepare-assets -- voices`
    scripts/voices/people-takes.json                    which take each line is, and what was measured in it
"""

from __future__ import annotations

import json

import eleven

PEOPLE = json.loads((eleven.HERE / "people.json").read_text())
FOLDER = eleven.HOME / "assets/downloads/voices"
# In these moods nobody keeps their voice down.
LOUD = ("shouts", "fears", "police")


def read():
    """All lines by their names, and the names of the lines of every mood of every voice."""
    lines, scenes = {}, {}
    for voice in PEOPLE["voices"]:
        for mood, cues in PEOPLE["scenes"].items():
            some = {f"{voice['name']}-{cue}-{number}": (cue, act) for cue in cues.split() for number, act in enumerate(voice["says"].get(cue, []))}
            for id, (cue, act) in some.items():
                lines[id] = {"id": id, "who": voice["name"], "how": "upset" if mood in LOUD else "calm", "cue": cue, "act": act, "text": eleven.plain(act)}
            if some:
                scenes[f"{voice['name']}-{mood}"] = list(some)
    return lines, scenes


def listed():
    """Tells the library what there is."""
    names = [voice["name"] for voice in PEOPLE["voices"]]
    voices = [{"name": it["name"], "woman": it["woman"], "suits": it["suits"].split()} for it in PEOPLE["voices"]]
    there = [it for it in read()[0].values() if (eleven.DONE / f"{it['id']}.wav").exists()]
    lines = [{"voice": names.index(it["who"]), "cue": it["cue"], "words": it["text"], "file": f"{eleven.DONE.name}/{it['id']}.wav"} for it in there]
    (FOLDER / "index.json").write_text(json.dumps({"voices": voices, "lines": lines}, indent=1, ensure_ascii=False) + "\n")
    print(f"{len(lines)} of {len(read()[0])} lines are there")


if __name__ == "__main__":
    eleven.RAW, eleven.DONE, eleven.CUTS = FOLDER / "eleven", FOLDER / "people", eleven.HOME / "target/story/people"
    eleven.RECORD, eleven.read = eleven.HERE / "people-takes.json", read
    eleven.CAST["voices"] = {it["name"]: {"id": it["id"], "name": it["from"]} for it in PEOPLE["voices"]}
    eleven.CAST["takes"] = 1
    eleven.main()
    if (eleven.DONE).exists():
        listed()
