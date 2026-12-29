"""Puts together what is said between the songs of the radio, assets/radio/djs/NAME.mp3:

    python3 scripts/radio/djs.py sides ombak           what each host has to say, to be spoken in one go
    python3 scripts/radio/djs.py join ombak K=KADEK.mp3 J=JUNE.mp3 [--bed BED.mp3] [--jingle JINGLE.mp3]

A script in assets/radio/djs has a line `= NAME | ...` where each break begins, and then who says what, by a letter.
Every second break begins with the jingle of the station, if there is one, and the bed plays softly below all of them.
The voices are cut and measured as those of the podcast are: see podcast.py.
"""

import argparse
import subprocess
from pathlib import Path

import numpy as np

import podcast
from podcast import PAUSE, RATE, cut

HERE = Path(__file__).resolve().parents[2] / "assets" / "radio" / "djs"
# How much quieter than a voice the bed is, in decibels, and for how many seconds it is heard before and after it.
BED = 20.0
AROUND = (0.55, 0.7)


def script(name):
    """The breaks: what each is called, and who says what."""
    breaks = []
    for line in (HERE / f"{name}.txt").read_text().splitlines():
        if line.startswith("="):
            breaks.append((line[1:].split("|")[0].strip(), []))
        elif line[1:3] == ": ":
            breaks[-1][1].append((line[0], line[3:].strip()))
    return breaks


def both(path):
    """Left and right, as loud as somebody who speaks."""
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-ac", "2", "-ar", str(RATE), "-f", "f32le", "-"], capture_output=True, check=True)
    sound = np.frombuffer(raw.stdout, np.float32).reshape(-1, 2).copy()
    strong = podcast.strengths(sound.mean(axis=1), RATE // 10)
    return sound * 10 ** ((podcast.LEVEL - np.percentile(strong, 70)) / 20)


def join(name, voices, bed, jingle):
    breaks = script(name)
    sides = {who: iter(cut(path, [text for _, lines in breaks for own, text in lines if own == who])) for who, path in voices.items()}
    bed, jingle = (both(it) if it else None for it in (bed, jingle))
    for index, (file, lines) in enumerate(breaks):
        parts, at = [], int(RATE * AROUND[0]) if bed is not None else 0
        begins = 0
        if jingle is not None and index % 2 == 0:
            begins = len(jingle) - int(0.6 * RATE)
            at += begins
        for turn, (who, _) in enumerate(lines):
            piece = next(sides[who])
            at += int(RATE * PAUSE[turn % 2]) if turn else 0
            parts.append((at, piece))
            at += len(piece)
        whole = np.zeros((max(at + int(RATE * AROUND[1]), len(jingle) if begins else 0), 2), np.float32)
        if bed is not None:
            long = min(len(whole) - begins, len(bed))
            low = bed[:long] * 10 ** (-BED / 20)
            low[: RATE // 4] *= np.linspace(0, 1, RATE // 4)[:, None]
            low[-RATE // 2 :] *= np.linspace(1, 0, len(low[-RATE // 2 :]))[:, None]
            whole[begins : begins + long] += low
        if begins:
            whole[: len(jingle)] += jingle
        for start, piece in parts:
            whole[start : start + len(piece)] += piece[:, None]
        command = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", "-", "-af", "alimiter=limit=0.89:level=false", "-c:a", "libmp3lame", "-b:a", "128k", str(HERE / f"{file}.mp3")]
        subprocess.run(command, input=whole.astype(np.float32).tobytes(), check=True)
        print(f"{file}.mp3: {len(whole) / RATE:.1f} s")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", choices=["sides", "join"])
    parser.add_argument("name")
    parser.add_argument("voices", nargs="*")
    parser.add_argument("--bed")
    parser.add_argument("--jingle")
    it = parser.parse_args()
    if it.what == "join":
        return join(it.name, dict(voice.split("=", 1) for voice in it.voices), it.bed, it.jingle)
    lines = [line for _, lines in script(it.name) for line in lines]
    for who in dict.fromkeys(who for who, _ in lines):
        print(f"--- {who}\n\n" + "\n\n".join(text for own, text in lines if own == who) + "\n")


if __name__ == "__main__":
    main()
