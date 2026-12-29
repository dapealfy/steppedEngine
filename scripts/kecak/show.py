#!/usr/bin/env python3
"""Makes what the fire dance at the temple on the cliff moves and sounds like.

    python3 scripts/kecak/show.py [PICTURE.png]

It cuts the dances, the tricks of the monkey and the kicks out of recordings of people in
assets/downloads/moves (scripts/fetch-moves.py), and the chant and the applause out of those in
assets/downloads/sounds (scripts/fetch-sounds.py). It writes assets/town/kecak/show.bin, which the game
carries in itself, and assets/downloads/story/sound/kecak.wav and kecak_applause.wav, which
`prepare-assets story` packs. With a picture it also draws the moves.

A move is written as the dances of the night club are, see scripts/club/dances.py, but it does not go
round. Where the middle of a dance is, a kick has the place and the way of the foot when it hits. Behind the
moves come, for each picture of the chant, how loud it is and how many of its pulses are over."""

import struct
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "scripts" / it) for it in ("club", "character")]
sys.dont_write_bytecode = True

from dances import FINE, MOVES, RATE, UP, draw, sampled, turned  # noqa: E402
from recordings import Recording  # noqa: E402
from turns import Z, about, mul, rot, soft, steady, yaw  # noqa: E402

OUT = ROOT / "assets" / "town" / "kecak" / "show.bin"
SOUNDS = ROOT / "assets" / "downloads" / "sounds"
SCORE = ROOT / "assets" / "downloads" / "story" / "sound"

# The recordings, from when to when in seconds, and which foot kicks. The order is that of `Clip` in
# crates/play/src/crowd/kecak/clips.rs.
CUTS = [
    ("10_02", 2.10, 4.05, "Right"),
    ("11_01", 2.95, 4.70, "Right"),
    ("10_05", 2.15, 3.55, "Right"),
    ("94_03", 3.30, 18.80, None),
    ("94_09", 1.70, 17.00, None),
    ("94_04", 7.60, 18.60, None),
    ("90_20", 5.95, 10.30, None),
    ("54_14", 4.20, 11.90, None),
    ("90_21", 2.75, 7.70, None),
]

# The chant is as long as the show, two minutes. It is made of the beginning of the recording and of its end, where all
# of them shout before only a few go on, and then shout once more.
LONG, CUTS_AT, LATER = 120.0, (54.0, 62.0), 398.0
HERTZ = 24000


def cut(name, start, end, kicks):
    """One move, and at which second of it the foot hits something."""
    count = round((end - start) * RATE) + 1
    it = sampled(name, start, end - start, count - 1, 0)
    hits = 0.0
    if kicks:
        r = Recording(MOVES, name)
        toes = r.at(kicks + "ToeBase")
        speed = np.gradient(toes, axis=0) * r.rate
        first, last = int(start * r.rate), int(end * r.rate)
        hit = first + int(np.argmax(np.linalg.norm(speed[first:last], axis=1)))
        hits = hit / r.rate - start
        pivot, back = toes[hit] * (1, 0, 1), yaw(speed[hit][None])[0]
    else:
        pivot = it["middle"].mean(0) * (1, 0, 1)
        back = yaw(rot(it["pelvis"], Z).mean(0)[None])[0]
    it = turned(it, np.full(count - 1, back), pivot, pivot)
    return told(it), hits


def told(it):
    """Somebody's pictures as rows of numbers, in the order in which dance.rs reads them."""
    facing = np.unwrap(yaw(rot(it["pelvis"], Z)))
    facing = soft(facing[:, None], 5.0)[:, 0]
    root = soft(it["middle"] * (1, 0, 1), 2.0)
    q = about(UP, -facing)
    own = lambda p: rot(q, p - root)
    mid = own(it["middle"])
    mid[:, 1] = (it["middle"][:, 1] - it["floor"]) / it["leg"]
    rows = [root[:, [0, 2]], np.stack([np.sin(facing), np.cos(facing)], 1), mid]
    rows += [steady(mul(q, it[name])) for name in ("pelvis", "chest", "head")]
    for side in ("Left", "Right"):
        part = it[side]
        foot = own(part["foot"])
        foot[:, 1] = (part["foot"][:, 1] - it["floor"]) / it["leg"]
        rows += [foot, steady(mul(q, part["foot_turn"])), rot(q, part["knee"])]
    for side in ("Left", "Right"):
        part = it[side]
        rows += [rot(q, part["hand"]), rot(q, part["elbow"]), rot(q, part["points"]), rot(q, part["faces"])]
    return np.concatenate(rows, 1)


def heard(name):
    """A recording, left and right."""
    (path,) = [it for it in (SOUNDS / name).iterdir() if it.is_file() and not it.name.startswith(".")]
    with tempfile.TemporaryDirectory() as folder:
        plain = Path(folder) / "plain.wav"
        subprocess.run(["afconvert", "-f", "WAVE", "-d", f"LEI16@{HERTZ}", "-c", "2", path, plain], check=True)
        raw = plain.read_bytes()
    # Pieces with four letters and their length follow each other.
    at = 12
    while raw[at:at + 4] != b"data":
        at += 8 + struct.unpack("<I", raw[at + 4:at + 8])[0]
    size = struct.unpack("<I", raw[at + 4:at + 8])[0]
    return np.frombuffer(raw[at + 8:at + 8 + size], "<i2").reshape(-1, 2) / 32768


def written(name, sound):
    SCORE.mkdir(parents=True, exist_ok=True)
    with wave.open(str(SCORE / f"{name}.wav"), "wb") as it:
        it.setparams((2, 2, HERTZ, 0, "NONE", ""))
        it.writeframes((sound / np.abs(sound).max() * 0.97 * 32767).astype("<i2").tobytes())


def strokes(sound, rate=100):
    """How much begins at every hundredth of a second."""
    size, step = 1024, HERTZ // rate
    mono = np.pad(sound.mean(1), (size // 2, size))
    window = np.hanning(size)
    count = len(sound) // step
    seen = np.stack([np.abs(np.fft.rfft(mono[it * step:it * step + size] * window))[:300] for it in range(count)])
    risen = np.log1p(40 * seen)
    return np.concatenate([[0], np.maximum(np.diff(risen, axis=0), 0).sum(1)]), seen


def chant():
    """Two pieces of the recording, joined on a pulse of both."""
    whole = heard("kecak_chant")
    at = lambda seconds: round(seconds * HERTZ)
    flux, _ = strokes(whole)
    near = lambda middle: flux[middle - 120:middle + 120]
    ways = [(np.corrcoef(near(it), near(it + round((LATER - LONG) * 100) + off))[0, 1], it, off)
            for it in range(round(CUTS_AT[0] * 100), round(CUTS_AT[1] * 100), 3) for off in range(-30, 31)]
    alike, ends, off = max(ways)
    ends, begins = ends / 100, (ends + off) / 100 + LATER - LONG
    print(f"chant: {ends} s, then from {begins:.2f} s on, alike by {alike:.2f}")
    fade = at(0.12)
    ramp = np.linspace(0, 1, 2 * fade)[:, None]
    a, b = whole[:at(ends) + fade], whole[at(begins) - fade:]
    sound = np.concatenate([a[:-2 * fade], a[-2 * fade:] * np.sqrt(1 - ramp) + b[:2 * fade] * np.sqrt(ramp), b[2 * fade:]])[:at(LONG)]
    sound = np.pad(sound, ((0, at(LONG) - len(sound)), (0, 0)))
    return sound


def pulses(sound):
    """For each picture how loud the many are, from 0 to 1, and how many pulses are over."""
    flux, seen = strokes(sound)
    many = np.sqrt((seen[:, 40:220] ** 2).mean(1))
    many = soft(many[:, None], 6.0)[:, 0]
    loud = np.clip((many - np.percentile(many, 12)) / (np.percentile(many, 88) - np.percentile(many, 12)), 0, 1)
    # Each pulse is about a quarter of a second after the one before. The best row of them all is found from its end.
    flux = (flux - flux.mean()) / flux.std()
    near = np.arange(21, 29)
    price = -6.0 * np.log(near / 24.6) ** 2 * 10
    best, came = flux.copy(), np.full(len(flux), -1)
    for it in range(near[-1], len(flux)):
        from_there = best[it - near] + price
        most = int(np.argmax(from_there))
        best[it] += from_there[most]
        came[it] = it - near[most]
    at, row = len(flux) - near[-1] + int(np.argmax(best[-near[-1]:])), []
    while at >= 0:
        row.append(at)
        at = came[at]
    row = np.array(row[::-1])
    count = np.interp(np.arange(round(LONG * RATE)) / RATE * 100, row, np.arange(len(row)))
    print(f"{len(row)} pulses, {np.diff(row).mean() / 100:.3f} s apart, off by {np.diff(row).std() / 100:.3f} s")
    pick = np.clip((np.arange(round(LONG * RATE)) / RATE * 100).astype(int), 0, len(loud) - 1)
    return loud[pick], count


def applause():
    """Some begin, more join in, and then all of them."""
    slow, loud = heard("slow_applause"), heard("clapping_hurray")
    at = lambda seconds: round(seconds * HERTZ)
    out = np.zeros((at(26.0), 2))
    first = slow[at(1.0):at(21.0)]
    first = first * np.minimum(np.minimum(np.arange(len(first)) / at(0.4), np.arange(len(first))[::-1] / at(9.0)), 1)[:, None]
    out[:len(first)] += first / np.sqrt((first ** 2).mean())
    second = loud[:at(11.5)]
    second = second * np.minimum(np.minimum(np.arange(len(second)) / at(1.2), np.arange(len(second))[::-1] / at(4.0)), 1)[:, None]
    out[at(4.0):at(4.0) + len(second)] += 1.2 * second / np.sqrt((second ** 2).mean())
    return out


def main():
    blob, drawn = [struct.pack("<4sII", b"DNCE", 1, len(CUTS))], []
    for name, start, end, kicks in CUTS:
        rows, hits = cut(name, start, end, kicks)
        reach = np.linalg.norm(rows[:, :2], axis=1)
        print(f"{name}: {len(rows) / RATE:.1f} s, from {rows[0, :2].round(2)} to {rows[-1, :2].round(2)}, up to {reach.max():.2f} m away, hits at {hits:.2f} s")
        blob.append(struct.pack("<IIf", 1, len(rows), hits))
        blob.append(np.clip(np.round(rows * FINE), -32768, 32767).astype("<i2").tobytes())
        drawn.append(((name,), [rows]))
    sound = chant()
    written("kecak", sound)
    written("kecak_applause", applause())
    loud, count = pulses(sound)
    blob.append(struct.pack("<I", len(loud)))
    blob.append(np.stack([loud * 65535, count * 64], 1).round().astype("<u2").tobytes())
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(b"".join(blob))
    print(f"{OUT.relative_to(ROOT)}: {OUT.stat().st_size / 1000:.0f} kB")
    if len(sys.argv) > 1:
        draw(drawn, sys.argv[1])


if __name__ == "__main__":
    main()
