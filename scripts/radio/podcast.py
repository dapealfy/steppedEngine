"""Makes an episode of the podcast on Santai FM out of what its two hosts have said:

    python3 scripts/radio/podcast.py sides 3                 what each host has to say, to be spoken in one go
    python3 scripts/radio/podcast.py join 3 JOJO.mp3 MAYA.mp3   assets/radio/santai/3.mp3 out of both

What is said stands in assets/radio/santai/N.txt: its title, and then a line for each time somebody speaks, J for Jojo
and M for Maya, with directions for the voice in square brackets. Eleven v4 of ElevenLabs speaks each side in one go,
the lines apart by an empty one, so that a voice stays the same for a whole episode:

    Jojo    Vic - Casual, Young and Natural     aa1BMrZvXka7UEkHy0z1
    Maya    Roxy, with a stability of 0.35      a1OczCXSqtrzJryFHE6V

About 4,800 letters are five minutes, and cost 2,400 credits. `join` listens to both sides, finds where each line ends,
and lets them answer each other. It says which lines were not heard as they are written: listen to those. It needs
ffmpeg and `pip install faster-whisper numpy`; WHISPER may name a folder with the model small.en.
"""

import difflib
import json
import os
import re
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parents[2] / "assets" / "radio" / "santai"
RATE = 44_100
# Seconds between two who speak, after a short line and after a long one, and by how many someone comes in early.
PAUSE = (0.16, 0.34)
EARLY = 0.10
# How loud everybody is while they speak, and how far they sit from the middle.
LEVEL = -20.0
ASIDE = {"J": -0.16, "M": 0.16}


def script(number):
    lines = (HERE / f"{number}.txt").read_text().splitlines()
    return [(line[0], line[3:].strip()) for line in lines if line[:3] in ("J: ", "M: ")]


def words(text):
    text = re.sub(r"\[[^\]]*\]", " ", text).lower().replace("’", "'")
    return re.findall(r"[a-z0-9]+", text.replace("'", ""))


def sound(path, rate=None):
    rate = rate or RATE
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-ac", "1", "-ar", str(rate), "-f", "f32le", "-"], capture_output=True, check=True)
    return np.frombuffer(raw.stdout, np.float32).copy()


def strengths(samples, step):
    """How strong it is in decibels, in pieces of so many samples."""
    pieces = samples[: len(samples) // step * step].reshape(-1, step)
    return 10 * np.log10((pieces**2).mean(axis=1) + 1e-10)


def listen(path):
    """Every word in a recording, and when it begins and ends. It is kept beside it, for the next time."""
    kept = Path(path).with_suffix(".words.json")
    if kept.exists() and kept.stat().st_mtime > Path(path).stat().st_mtime:
        return json.loads(kept.read_text())
    from faster_whisper import WhisperModel

    model = WhisperModel(os.environ.get("WHISPER", "small.en"), device="cpu", compute_type="int8")
    whole = sound(path, 16_000)

    def heard(low, high):
        """Every word between two moments, and when it begins and ends."""
        pieces, _ = model.transcribe(whole[int(16_000 * low) : int(16_000 * high)], word_timestamps=True, beam_size=1, condition_on_previous_text=False)
        return [(part, low + word.start, low + word.end) for piece in pieces for word in piece.words for part in words(word.word)]

    found = heard(0.0, len(whole) / 16_000)
    # In all of it at once, it misses what is short and soft. Where there is room for that, it listens again.
    strong = strengths(whole, 160)
    loud, more = np.percentile(strong, 90) - 22, []
    for (_, _, end), (_, begin, _) in zip(found, found[1:]):
        if begin - end > 0.7 and (strong[int(100 * end) + 15 : int(100 * begin) - 15] > loud).sum() > 15:
            more += [it for it in heard(max(end - 1.2, 0), begin + 1.2) if end - 0.1 < (it[1] + it[2]) / 2 < begin + 0.1]
    found = sorted(((word, float(low), float(high)) for word, low, high in found + more), key=lambda it: it[1])
    kept.write_text(json.dumps(found))
    return found


def cut(path, lines):
    """One side in pieces, one for each of its lines."""
    samples, heard = sound(path), listen(path)
    said = [(word, index) for index, line in enumerate(lines) for word in words(line)]
    match = difflib.SequenceMatcher(None, [it[0] for it in said], [it[0] for it in heard], autojunk=False)
    first, last, found = {}, {}, {}
    for a, b, count in match.get_matching_blocks():
        for step in range(count):
            line = said[a + step][1]
            first.setdefault(line, heard[b + step][1:])
            last[line] = heard[b + step][1:]
            found[line] = found.get(line, 0) + 1
    for index, line in enumerate(lines):
        share = found.get(index, 0) / len(words(line))
        if share < 0.75:
            print(f"  {share:4.0%} heard of: {line}")
        if index not in first:
            sys.exit("that line was not found at all")
    step = RATE // 100
    strong = strengths(samples, step)
    loud = np.percentile(strong, 90) - 34
    borders = [0]
    for index in range(len(lines) - 1):
        # The longest silence between the beginning of the last word and the end of the next one. Where a word begins or
        # ends is not known well beside a pause or a laugh.
        begins, ends = first[index + 1]
        low, high = int(100 * (last[index][0] + 0.05)), int(100 * max(begins + 0.35, min(ends - 0.1, begins + 1.2)))
        best, run = (0, (low + high) // 2), 0
        for at in range(max(low, 0), min(high, len(strong)) + 1):
            if at < min(high, len(strong)) and strong[at] < loud:
                run += 1
            else:
                best, run = max(best, (run, at - run // 2 - 1)), 0
        if best[0] < 8:
            # They laugh right into it, or hardly breathe: where it is quietest, soon after the word.
            low = int(100 * last[index][1]) - 8
            best = (0, low + int(np.argmin(np.convolve(strong[low : max(int(100 * begins), low + 12) + 4], np.ones(5) / 5, "same")[2:-2])) + 2)
            print(f"  hardly a pause after: {lines[index]}")
        borders.append(best[1] * step)
    borders.append(len(samples))
    pieces = []
    for low, high in zip(borders, borders[1:]):
        piece = samples[low:high]
        heard_at = np.flatnonzero(strengths(piece, step) > loud)
        piece = piece[max(heard_at[0] - 4, 0) * step : (heard_at[-1] + 10) * step].copy()
        edge = min(step, len(piece) // 2)
        piece[:edge] *= np.linspace(0, 1, edge)
        piece[-5 * edge :] *= np.linspace(1, 0, len(piece[-5 * edge :]))
        pieces.append(piece)
    # Both are as loud as each other, measured while they speak.
    spoken = strong[strong > loud + 14]
    gain = 10 ** ((LEVEL - 10 * np.log10((10 ** (spoken / 10)).mean())) / 20)
    return [piece * gain for piece in pieces]


def join(number, jojo, maya):
    lines = script(number)
    sides = {who: iter(cut(path, [text for own, text in lines if own == who])) for who, path in (("J", jojo), ("M", maya))}
    parts, at = [], 0
    for who, text in lines:
        piece = next(sides[who])
        if parts:
            before = parts[-1][2]
            short = len(before) < 2 * RATE
            at += int(RATE * (-EARLY if "[jumping in]" in text else PAUSE[0] if short else PAUSE[1]))
        parts.append((who, at, piece))
        at += len(piece)
    whole = np.zeros((at, 2), np.float32)
    for who, start, piece in parts:
        left, right = np.sqrt(0.5 * (1 - ASIDE[who])), np.sqrt(0.5 * (1 + ASIDE[who]))
        whole[start : start + len(piece)] += np.outer(piece, (left, right)) * np.sqrt(2)
    title = (HERE / f"{number}.txt").read_text().splitlines()[0].lstrip("# ")
    out = HERE / f"{number}.mp3"
    command = ["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE), "-ac", "2", "-i", "-", "-af", "alimiter=limit=0.89:level=false",
               "-c:a", "libmp3lame", "-b:a", "128k", "-metadata", f"title={title}", "-metadata", "artist=Santai Dulu", str(out)]
    subprocess.run(command, input=whole.tobytes(), check=True)
    print(f"{out.name}: {title}, {len(lines)} lines, {int(at / RATE // 60)}:{at / RATE % 60:04.1f}")


def main():
    match sys.argv[1:]:
        case ["sides", number]:
            for who, name in (("J", "Jojo"), ("M", "Maya")):
                text = "\n\n".join(text for own, text in script(number) if own == who)
                print(f"--- {name}, {len(text)} letters\n\n{text}\n")
        case ["join", number, jojo, maya]:
            join(number, jojo, maya)
        case _:
            sys.exit(__doc__)


if __name__ == "__main__":
    main()
