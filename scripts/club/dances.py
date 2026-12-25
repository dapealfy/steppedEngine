#!/usr/bin/env python3
"""Turns recordings of people who danced into loops for the guests of the night club.

    python3 scripts/club/dances.py [PICTURE.png]

It reads assets/downloads/moves, which scripts/fetch-moves.py fills, and writes
assets/town/club/dances.bin, which the game carries in itself. With a picture it also draws
what it wrote. Three of the dances are salsa for two: both people were filmed together, and
stay together here.

A loop ends as it begins, takes a whole number of beats at 120 a minute, and puts its
strongest movements on them. A posture is told by where hips, feet and hands are, so that
it fits people of any size: see crates/play/src/crowd/party/dance.rs, which reads it."""

import struct
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "character"))
sys.dont_write_bytecode = True

from recordings import Recording  # noqa: E402
from turns import Z, about, ease, mixed, mul, rot, soft, steady, unit, yaw  # noqa: E402

MOVES = ROOT / "assets" / "downloads" / "moves"
OUT = ROOT / "assets" / "town" / "club" / "dances.bin"
# Pictures in a second and in a beat, and seconds that the end blends into the beginning.
RATE, BEAT, FADE = 30, 15, 0.7
# Steps in a metre, and between 0 and 1.
FINE = 8192
UP = np.array([0.0, 1.0, 0.0])

# The recordings, where the loop begins and how long it is, in seconds, and how many beats
# it gets.
DANCES = [
    (("60_08", "61_08"), 4.57, 16.40, 32),
    (("60_12", "61_12"), 0.60, 11.33, 22),
    (("60_05", "61_05"), 3.03, 10.20, 20),
    (("141_12",), 1.80, 5.27, 10),
    (("111_05",), 1.87, 5.60, 12),
    (("15_05",), 111.83, 3.07, 6),
]


def sampled(name, start, long, count, lead):
    """What a recording tells of a posture, from `lead` pictures before the start on."""
    r = Recording(MOVES, name)
    # No picture lies before the first one.
    at = np.clip((start + np.arange(-lead, count) * long / count) * r.rate, 0, len(r.places) - 1.001)
    first, share = at.astype(int), at % 1

    def place(joint):
        p = r.at(joint)
        return p[first] * (1 - share[:, None]) + p[first + 1] * share[:, None]

    def turn(joint):
        q = r.turn(joint)
        return mixed(q[first], q[first + 1], share)

    ankles = np.minimum(r.at("LeftFoot")[:, 1], r.at("RightFoot")[:, 1])
    floor = np.quantile(ankles[int(max(start - 1, 0) * r.rate): int((start + long) * r.rate)], 0.06)
    out = dict(middle=0.5 * (place("LeftUpLeg") + place("RightUpLeg")), pelvis=turn("Hips"), chest=turn("Spine1"), head=turn("Head"))
    for side, left in (("Left", 1.0), ("Right", -1.0)):
        hip, knee, ankle = place(side + "UpLeg"), place(side + "Leg"), place(side + "Foot")
        shoulder, elbow, wrist = place(side + "Arm"), place(side + "ForeArm"), place(side + "Hand")
        arm = np.linalg.norm(elbow - shoulder, axis=1).mean() + np.linalg.norm(wrist - elbow, axis=1).mean()
        hand = turn(side + "Hand")
        out[side] = dict(
            foot=ankle, foot_turn=turn(side + "Foot"), knee=bends(hip, knee, ankle, rot(turn(side + "UpLeg"), Z)),
            hand=(wrist - shoulder) / arm, elbow=bends(shoulder, elbow, wrist, rot(turn(side + "Arm"), -Z)),
            points=rot(hand, np.array([left, 0.0, 0.0])), faces=rot(hand, -UP),
        )
    out.update(floor=floor, leg=r.leg)
    return out


def bends(root, middle, end, usual):
    """Which way a knee or an elbow points. Where it is almost straight, the usual way."""
    along = unit(end - root)
    off = (middle - root) - along * ((middle - root) * along).sum(1, keepdims=True)
    usual = usual - along * (usual * along).sum(1, keepdims=True)
    return unit(soft(off + 0.03 * unit(usual), 1.5))


def turned(it, back, about_it, shift):
    """Somebody whose floor is turned back and moved, by more in every picture."""
    q = about(UP, -back)
    out = {}
    for name, value in it.items():
        if isinstance(value, dict):
            out[name] = turned(value, back, about_it, shift)
        elif np.ndim(value) == 0:
            out[name] = value
        elif value.shape[1] == 4:
            out[name] = mul(q, value)
        elif name in ("middle", "foot"):
            out[name] = rot(q, value - about_it) + about_it - shift
        else:
            out[name] = rot(q, value)
    return out


def looped(people, count, lead):
    """The same dance, so that it ends as it begins."""
    ahead = [yaw(rot(it["pelvis"], Z)) for it in people]
    if len(people) == 2:
        line = people[1]["middle"] - people[0]["middle"]
        facing = np.unwrap(yaw(line))
    else:
        facing = np.unwrap(ahead[0])
    middle = sum(it["middle"] for it in people) / len(people)
    middle = middle * (1, 0, 1)
    # What they are off after one round: whole turns do not count.
    off = (facing[-1] - facing[lead] + np.pi) % (2 * np.pi) - np.pi
    share = np.arange(-lead, count) / count
    pivot = middle[lead]
    back = off * share
    end = rot(about(UP, -back[-1:]), middle[-1:] - pivot)[0]
    shift = end * share[:, None]
    people = [turned(it, back, pivot, shift) for it in people]
    # The middle of the dance is where it takes place.
    center = sum(it["middle"][lead:].mean(0) for it in people) / len(people) * (1, 0, 1)
    if len(people) == 1:
        # Whoever dances alone looks ahead most of the time.
        ways = rot(people[0]["pelvis"][lead:], Z).mean(0)
        people = [turned(people[0], np.full(count + lead, yaw(ways)), center, np.zeros(3))]

    def blend(value, name):
        if isinstance(value, dict):
            return {own: blend(it, own) for own, it in value.items()}
        if np.ndim(value) == 0:
            return value
        value = value - center if name in ("middle", "foot") else value
        if value.shape[1] == 4:
            value = steady(value)
        out = value[lead:].copy()
        s = ease(np.arange(lead) / lead)
        # What came right before the beginning also comes right before the end.
        before = value[:lead]
        out[-lead:] = mixed(out[-lead:], before, s) if value.shape[1] == 4 else out[-lead:] * (1 - s[:, None]) + before * s[:, None]
        return out if value.shape[1] == 4 or name in ("middle", "foot", "hand") else unit(out)

    return [blend(it, "") for it in people]


def on_the_beat(people):
    """By how many pictures the dance has to begin later for its accents to be on beats."""
    loud = 0
    for it in people:
        for p in (it["middle"], it["Left"]["foot"], it["Right"]["foot"], it["Left"]["hand"], it["Right"]["hand"]):
            v = np.linalg.norm(np.roll(p, -1, 0) - np.roll(p, 1, 0), axis=1)
            a = np.abs(np.roll(v, -1) - np.roll(v, 1))
            loud = loud + (a - a.mean()) / (a.std() + 1e-9)
    phases = [loud[k::BEAT].sum() for k in range(BEAT)]
    return int(np.argmax(phases))


def rounded(p, sigma):
    """Evened out over a loop."""
    n = len(p)
    return soft(np.concatenate([p, p, p]), sigma)[n:2 * n]


def told(it):
    """Somebody's pictures as rows of numbers, in the order in which dance.rs reads them."""
    facing = np.unwrap(yaw(rot(it["pelvis"], Z)))
    n = len(facing)
    turns = facing[-1] - facing[0] + (facing[1] - facing[0])
    whole = 2 * np.pi * np.round(turns / (2 * np.pi))
    long = np.concatenate([facing - whole, facing, facing + whole])
    facing = soft(long[:, None], 6.0)[n:2 * n, 0]
    root = rounded(it["middle"] * (1, 0, 1), 3.0)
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


def main():
    lead = round(FADE * RATE)
    blob, drawn = [struct.pack("<4sII", b"DNCE", 1, len(DANCES))], []
    for names, start, long, beats in DANCES:
        count = beats * BEAT
        people = looped([sampled(name, start, long, count, lead) for name in names], count, lead)
        shift = on_the_beat(people)
        rows = [np.roll(told(it), -shift, 0) for it in people]
        assert all(it.shape == (count, 63) for it in rows)
        jump = max(np.abs(it - np.roll(it, 1, 0))[:, 4:].max() for it in rows)
        reach = max(np.linalg.norm(it[:, :2], axis=1).max() for it in rows)
        print(f"{'+'.join(names):12} {beats} beats, {long / (beats * BEAT / RATE):.2f} times as fast, {reach:.2f} m from the middle, largest step {jump:.2f}")
        blob.append(struct.pack("<IIf", len(names), count, reach))
        blob += [np.clip(np.round(it * FINE), -32768, 32767).astype("<i2").tobytes() for it in rows]
        drawn.append((names, rows))
    OUT.write_bytes(b"".join(blob))
    print(f"{OUT.relative_to(ROOT)}: {OUT.stat().st_size / 1000:.0f} kB")
    if len(sys.argv) > 1:
        draw(drawn, sys.argv[1])


def draw(dances, path):
    """Stick figures of what was written, seen from the front of the dance."""
    from PIL import Image, ImageDraw

    wide, high, shown = 96, 200, 20
    image = Image.new("RGB", (wide * shown, high * len(dances)), "white")
    pen = ImageDraw.Draw(image)
    for row, (names, people) in enumerate(dances):
        count = len(people[0])
        for column in range(shown):
            k = column * count // shown
            for it, colour in zip(people, ((40, 70, 200), (210, 40, 60))):
                f = it[k]
                q = about(UP, np.arctan2(f[2], f[3]))
                world = lambda p: rot(q, np.asarray(p, float)) + (f[0], 0, f[1])
                leg, arm = 0.84, 0.54
                mid = np.array([f[4], f[5] * leg + 0.08, f[6]])
                chest = mid + rot(f[11:15], np.array([0, 0.45, 0]))
                lines = [(mid, chest), (chest, chest + rot(f[15:19], np.array([0, 0.24, 0])))]
                for side, left in ((0, 1.0), (1, -1.0)):
                    foot, hand = f[19 + 10 * side:29 + 10 * side], f[39 + 12 * side:51 + 12 * side]
                    hip = mid + rot(f[7:11], np.array([0.09 * left, 0, 0]))
                    ankle = np.array([foot[0], foot[1] * leg + 0.08, foot[2]])
                    knee = joint(hip, ankle, 0.42, 0.42, foot[7:10])
                    lines += [(hip, knee), (knee, ankle), (ankle, ankle + rot(foot[3:7], np.array([0, -0.06, 0.13])))]
                    shoulder = chest + rot(f[11:15], np.array([0.18 * left, 0, 0]))
                    wrist = shoulder + arm * hand[:3]
                    elbow = joint(shoulder, wrist, 0.29, 0.25, hand[3:6])
                    lines += [(chest, shoulder), (shoulder, elbow), (elbow, wrist), (wrist, wrist + 0.12 * hand[6:9])]
                to = lambda p: (wide * (column + 0.5) + p[0] * 62, high * (row + 1) - 12 - p[1] * 92)
                for a, b in lines:
                    pen.line([to(world(a)), to(world(b))], fill=colour, width=3)
        pen.text((4, high * row + 2), " + ".join(names), fill=(0, 0, 0))
    image.save(path)


def joint(a, c, first, second, bends):
    """Where a knee or an elbow is between a hip and an ankle."""
    way = c - a
    away = min(max(np.linalg.norm(way), 0.05), 0.9995 * (first + second))
    way = way / max(np.linalg.norm(way), 1e-9)
    along = (first**2 - second**2 + away**2) / (2 * away)
    pole = bends - way * (bends @ way)
    return a + way * along + pole / max(np.linalg.norm(pole), 1e-9) * np.sqrt(max(first**2 - along**2, 0))


if __name__ == "__main__":
    main()
