"""Reads what people did in front of cameras: files of Carnegie Mellon's motion capture
database, as converted to BVH by Bruce Hahne.

The data used in this project was obtained from mocap.cs.cmu.edu. The database was
created with funding from NSF EIA-0196217. It is free for all uses.
"""

import numpy as np

from turns import X, Z, back, ease, mixed, mul, pitch, rot, soft, soft_turns, yaw

# Moments in a second that everything is worked out for.
RATE = 60
# Metres in one unit of the files.
UNIT = 0.0564444
# These were filmed with 60 pictures a second, though the files say 120. It shows when
# they jump: they fall four times as fast as anything does.
HURRIED = {"75", "77", "79", "139", "140", "141", "143"}
# How far a shoe seems to point aside at most because of how its markers sit, in radians.
ASKEW = 0.2


def read(path):
    """Bones and all turns of a file. The first moment is a T, with the arms out."""
    names, parents, offsets, channels, open_ = [], [], [], [], []
    end = False
    lines = open(path, encoding="ascii", errors="replace").read().split("\n")
    for at, line in enumerate(lines):
        words = line.split()
        if not words:
            continue
        if words[0] in ("ROOT", "JOINT"):
            names.append(words[1])
            parents.append(open_[-1] if open_ else -1)
            offsets.append([0.0, 0.0, 0.0])
            channels.append([])
        elif words[0] == "End":
            end = True
        elif words[0] == "{" and not end:
            open_.append(len(names) - 1)
        elif words[0] == "}" and end:
            end = False
        elif words[0] == "}":
            open_.pop()
        elif words[0] == "OFFSET" and not end:
            offsets[-1] = [float(it) for it in words[1:4]]
        elif words[0] == "CHANNELS":
            channels[-1] = words[2:]
        elif words[0] == "Frames:":
            count = int(words[1])
        elif words[0] == "Frame":
            break
    data = np.array(" ".join(lines[at + 1 :]).split(), "f8").reshape(count, -1)
    turns, root, column = np.zeros((count, len(names), 4)), np.zeros((count, 3)), 0
    for joint, own in enumerate(channels):
        whole = np.tile([0.0, 0, 0, 1], (count, 1))
        for channel in own:
            axis = "XYZ".index(channel[0])
            if channel.endswith("position"):
                if joint == 0:
                    root[:, axis] = data[:, column]
            else:
                one = np.zeros((count, 4))
                one[:, axis], one[:, 3] = np.sin(np.radians(data[:, column]) / 2), np.cos(np.radians(data[:, column]) / 2)
                whole = mul(whole, one)
            column += 1
        turns[:, joint] = whole
    return names, parents, np.array(offsets) * UNIT, turns, root * UNIT


def bridged(turns):
    """How a foot turns against its shin, without the moments when it was seen to be bent
    further than anybody can. That happens when a leg swings and hides a marker."""
    apart = lambda a, b: 2 * np.arccos(np.clip(np.abs((a * b).sum(-1)), 0, 1))
    wrong = apart(turns, turns[:1]) > 1.05
    if not wrong.any():
        return turns
    # On the way there and back it is wrong as well.
    quick = apart(turns[1:], turns[:-1]) > 0.12
    quick = np.append(quick, False) | np.append(False, quick)
    for _ in range(12):
        near = np.append(wrong[1:], False) | np.append(False, wrong[:-1])
        wrong = wrong | (near & quick)
    good = np.flatnonzero(~wrong)
    after = np.clip(np.searchsorted(good, np.arange(len(turns))), 1, len(good) - 1)
    a, b = good[after - 1], good[after]
    share = np.clip((np.arange(len(turns)) - a) / (b - a), 0, 1)
    return np.where(wrong[:, None], mixed(turns[a], turns[b], ease(share)), turns)


class Recording:
    """How every joint has turned since the T, and where it is, at even moments."""

    def __init__(self, folder, name):
        self.name, self.who = name, name.split("_")[0]
        names, parents, offsets, turns, root = read(folder / f"{name}.bvh")
        count = len(root)
        turn, place = np.zeros((count, len(names), 4)), np.zeros((count, len(names), 3))
        for joint, parent in enumerate(parents):
            if parent < 0:
                turn[:, joint], place[:, joint] = turns[:, joint], root + offsets[joint]
            else:
                turn[:, joint] = mul(turn[:, parent], turns[:, joint])
                place[:, joint] = place[:, parent] + rot(turn[:, parent], offsets[joint])
        self.index = {name: joint for joint, name in enumerate(names)}
        self.rest = place[0]
        for side in ("Left", "Right"):
            shin, foot = self.index[side + "Leg"], self.index[side + "Foot"]
            turn[:, foot] = mul(turn[:, shin], bridged(turns[:, foot]))
        # Markers tremble a little.
        self.turns = mul(soft_turns(turn[1:], 1.5), back(turn[0])[None])
        self.places = soft(place[1:], 1.5)
        self.rate = 60 if self.who in HURRIED else 120
        self.seconds = (len(self.places) - 1) / self.rate
        joints = [self.index[side + part] for side in ("Left", "Right") for part in ("Leg", "Foot")]
        self.leg = np.linalg.norm(offsets[joints], axis=1).sum() / 2

    def at(self, joint):
        return self.places[:, self.index[joint]]

    def turn(self, joint):
        return self.turns[:, self.index[joint]]

    def between(self, start, end, tempo=1.0):
        """A piece of it, so many times as fast, with `RATE` moments a second."""
        end = self.seconds if end is None else min(end, self.seconds)
        count = int((end - start) / tempo * RATE) + 1
        at = np.clip((start + np.arange(count) / RATE * tempo) * self.rate, 0, len(self.places) - 1.001)
        first, share = at.astype(int), at % 1
        piece = object.__new__(Recording)
        piece.__dict__.update(self.__dict__)
        piece.turns = mixed(self.turns[first], self.turns[first + 1], np.repeat(share[:, None], self.turns.shape[1], 1))
        piece.places = self.places[first] * (1 - share[:, None, None]) + self.places[first + 1] * share[:, None, None]
        piece.rate, piece.seconds = RATE, (count - 1) / RATE
        piece.start, piece.tempo = start, tempo
        return piece

    def flat(self, side):
        """When a foot lies on the ground: neither the ankle nor the toes move."""
        ankle, toes = (np.linalg.norm(np.gradient(soft(self.at(side + it), 2), axis=0), axis=1) * self.rate for it in ("Foot", "ToeBase"))
        return (ankle < 0.18) & (toes < 0.12)


def slant(turns):
    """How far something leans back and to its right."""
    return np.stack([pitch(rot(turns, Z)), pitch(rot(turns, X))], -1)


class Performer:
    """Markers never sit quite right. How somebody looks to be bent while they stand
    straight tells by how much everything about them is off."""

    BODY = ("Hips", "Spine1", "Head")
    # Whoever is never seen standing leans forward a little while they go.
    GOING = dict(Hips=2, Spine1=5, Head=2)

    def __init__(self, recordings):
        self.feet = {}
        for side in ("Left", "Right"):
            off, high, points = [], [], []
            for it in recordings:
                flat = it.flat(side)
                if flat.sum() < 8:
                    low = it.at(side + "Foot")[:, 1] + it.at(side + "ToeBase")[:, 1]
                    flat = low < np.percentile(low, 12)
                off.append(slant(it.turn(side + "Foot"))[flat])
                high.append(it.at(side + "Foot")[flat, 1])
                # Which way it points while he goes straight on, against the way that he goes.
                goes = np.gradient(soft(it.at("Hips"), 0.25 * it.rate), axis=0) * it.rate
                straight = np.hypot(goes[:, 0], goes[:, 2]) > 0.6
                straight &= np.abs(np.gradient(np.unwrap(yaw(goes)))) * it.rate < 0.3
                ahead = rot(it.turn(side + "Foot"), Z)[flat & straight]
                points.append((yaw(ahead) - yaw(goes[flat & straight]) + np.pi) % (2 * np.pi) - np.pi)
            # More than so much is no marker that sits askew, but somebody who turned just then.
            points = np.concatenate(points)
            aside = np.clip(np.median(points), -ASKEW, ASKEW) if len(points) > 20 else 0.0
            self.feet[side] = (*np.median(np.concatenate(off), 0), np.median(np.concatenate(high)), aside)
        still, going, low = {it: [] for it in self.BODY}, {it: [] for it in self.BODY}, []
        for it in recordings:
            speed = np.linalg.norm(np.gradient(soft(it.at("Hips"), 4), axis=0), axis=1) * it.rate
            stands = (speed < 0.12) & it.flat("Left") & it.flat("Right")
            for part in self.BODY:
                lean = slant(it.turn(part))
                still[part].append(lean[stands])
                going[part].append(lean[speed > 0.5])
            long = [np.linalg.norm(it.at(side + "UpLeg") - it.at(side + "Foot"), axis=1) for side in ("Left", "Right")]
            low.append((it.leg - np.maximum(*long))[stands])
        # The hips are seen too low for legs that are straight, by this much.
        low = np.concatenate(low)
        self.low = np.median(low) if len(low) > 40 else None
        self.body = {}
        for part in self.BODY:
            seen, moved = np.concatenate(still[part]), np.concatenate(going[part])
            if len(seen) > 40:
                self.body[part] = np.median(seen, 0)
            elif len(moved):
                self.body[part] = np.median(moved, 0) + np.radians([self.GOING[part], 0])
            else:
                self.body[part] = np.zeros(2)
