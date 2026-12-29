"""Steps that go round and round: strides out of the recordings of one person, one after the other,
straight ahead and evenly. The more strides, the longer it takes until one comes back: whoever does
the same stride again and again looks like a machine."""

import numpy as np

from recordings import RATE, Recording
from turns import X, Y, Z, about, chain, ease, mixed, mul, rot, soft, yaw

# How often a round is repeated while it is carried over, so that it has no ends.
REPEATS = 3
# Over how many moments before and after the landing one stride goes over into the next one at most.
FADES = 14
# Performers don't all step in the same time. So much of what they are off goes into how fast their
# steps are played, and the rest stays.
KEEPS_TIME = 0.9
# The same for how high their hips are and how far those go up and down: he would sink deep into some
# steps.
KEEPS_LEVEL = 0.75


def spans(mask):
    """Where a mask is set: from, and up to but without."""
    steps = np.diff(np.concatenate([[0], mask.astype(int), [0]]))
    return list(zip(np.nonzero(steps == 1)[0].tolist(), np.nonzero(steps == -1)[0].tolist()))


def like(recording, turns, places):
    out = object.__new__(Recording)
    out.__dict__.update(recording.__dict__)
    out.turns, out.places = turns, places
    return out


def level(v):
    return v * np.array([1.0, 0, 1])


def told(recording, performer):
    """A recording whose trunk and feet look straight where the performer's were, with nothing left to
    correct about it."""
    turns, places = recording.turns.copy(), recording.places.copy()
    low = np.mean([foot[2] for foot in performer.feet.values()])
    for part, (back, roll) in performer.body.items():
        turns[:, recording.index[part]] = chain(recording.turn(part), about(-Z, roll), about(X, back))
    for side, (back, roll, high, points) in performer.feet.items():
        turned = chain(recording.turn(side + "Foot"), about(-Z, roll), about(X, back))
        turns[:, recording.index[side + "Foot"]] = mul(about(Y, -points), turned)
        places[:, recording.index[side + "Foot"], 1] += low - high
    return like(recording, turns, places)


def mirrored(recording):
    """The same with left and right swapped. It needs a recording with nothing left to correct."""
    names = sorted(recording.index, key=recording.index.get)
    other = [recording.index[it.replace("Left", "?").replace("Right", "Left").replace("?", "Right")] for it in names]
    flip = np.array([-1.0, 1, 1])
    out = like(recording, recording.turns[:, other] * np.array([1.0, -1, -1, 1]), recording.places[:, other] * flip)
    out.rest = recording.rest[other] * flip
    return out


def landings(down, wanted):
    """Which landings of a foot are closest to two moments."""
    lands = np.array(sorted(start for foot in down.T for start, _ in spans(foot) if start > 0))
    first = lands[np.abs(lands - wanted[0]).argmin()]
    later = lands[lands > first]
    return int(first), int(later[np.abs(later - wanted[1]).argmin()])


def middle_of(piece):
    return level(0.5 * (piece.at("LeftUpLeg") + piece.at("RightUpLeg")))


def line_of(piece, start, end, down):
    """Which way somebody goes, and where the middle of that way is to the side of where his hips begin: both
    told by his footprints, left and right of it."""
    middle = middle_of(piece)
    way = middle[end] - middle[start]
    own = about(Y, -yaw(way))
    prints = [
        (*rot(own, np.median(piece.at(side + "Foot")[a:b], 0) - middle[start])[[0, 2]], left)
        for foot, (side, left) in enumerate((("Left", 1.0), ("Right", -1.0)))
        for a, b in spans(down[:, foot])
        if b - a > 3 and a < end + FADES and b > start - FADES
    ]
    aside, along, left = np.array(prints).T
    off, _, turn = np.linalg.lstsq(np.stack([np.ones(len(prints)), left, along], 1), aside, rcond=None)[0]
    return yaw(way) + np.arctan(turn), off


def straight(piece, start, end, down):
    """All turns between two landings, and all places seen from somebody who goes straight ahead and evenly
    from one to the other, with some moments before and after them, and how far that is in all."""
    before, after = min(start, FADES), min(len(piece.turns) - 1 - end, FADES)
    face = soft(np.unwrap(yaw(rot(piece.turn("Hips"), Z) + rot(piece.turn("Spine1"), Z))), 0.2 * RATE)
    some = np.arange(start - before, end + after)
    share = (some - start) / (end - start)
    way, off = line_of(piece, start, end, down)
    places = rot(about(Y, -way), piece.places[some] - middle_of(piece)[start])
    far = (0.5 * (places[:, piece.index["LeftUpLeg"]] + places[:, piece.index["RightUpLeg"]]))[before + end - start, 2]
    places -= np.stack([np.full(len(some), off), np.zeros(len(some)), share * far], 1)[:, None]
    # Where he goes counts, not where he looks.
    own = about(Y, -(face[end] - face[start]) * (share - 0.5))[:, None]
    return mul(own, mul(about(Y, -way), piece.turns[some])), rot(own, places), before, after, far


def linked(links, pace=None, sways=1.0):
    """Strides one after the other, for ever. Each of `links` is a piece of a recording, two landings in it,
    and when each foot is down: one begins with the foot with which the one before it ends. All go so many
    metres a second, or as many as they do on average: those that went further take shorter steps. `sways`
    is how much is left of how far the hips go from side to side. The shoulders go as far as they did."""
    made, starts, count = [], [], 0
    each = [straight(*it) for it in links]
    pace = pace or sum(it[-1] for it in each) / sum(end - start for _, start, end, _ in links) * RATE
    index = links[0][0].index
    hips, knees = ([index[side + part] for side in ("Left", "Right")] for part in ("UpLeg", "Leg"))
    high = [places[before : before + end - start, hips, 1].mean(1) for (_, start, end, _), (_, places, before, _, _) in zip(links, each)]
    tall, bob = np.mean([it.mean() for it in high]), np.mean([it.std() for it in high])
    for (piece, start, end, _), (turns, places, before, after, far), it in zip(links, each, high):
        own = far / (end - start) * RATE
        places = places * np.array([pace / own, 1, pace / own])
        up = places[:, hips, 1].mean(1) - it.mean()
        places[:, hips, 1] += ((bob / it.std()) ** KEEPS_LEVEL - 1) * up[:, None] + KEEPS_LEVEL * (tall - it.mean())
        made.append((turns, places, before, after, end - start))
        starts.append(count)
        count += end - start
    turns = np.concatenate([it[0][it[2] : it[2] + it[4]] for it in made])
    places = np.concatenate([it[1][it[2] : it[2] + it[4]] for it in made])
    for number, begin in enumerate(starts):
        # Around the landing one goes over into the other, and never into two at once.
        last, first = made[number - 1], made[number]
        before, after = min(first[2], last[4] // 2), min(last[3], first[4] // 2)
        off = np.arange(-before, after)
        share = ease((off + before + 1) / (before + after + 1))
        some = (begin + off) % count
        a, b = last[2] + last[4] + off, first[2] + off
        turns[some] = mixed(last[0][a], first[0][b], np.repeat(share[:, None], turns.shape[1], 1))
        places[some] = last[1][a] + (first[1][b] - last[1][a]) * share[:, None, None]
    # On average all of the trunk looks where he goes: markers never sit quite right.
    for part in ("Hips", "Spine1", "Head"):
        ahead = rot(turns[:, index[part]], Z).mean(0)
        turns[:, index[part]] = mul(about(Y, -yaw(ahead)), turns[:, index[part]])
    aside = places[:, hips, 0].mean(1)
    for part, share in ((hips, 1.0), (knees, 0.5)):
        places[:, part, 0] -= share * (1 - sways) * (aside - aside.mean())[:, None]
    out = like(links[0][0], np.tile(turns, (REPEATS, 1, 1)), np.tile(places, (REPEATS, 1, 1)))
    out.places[..., 2] += (np.arange(REPEATS * count) * pace / RATE)[:, None]
    return out, count


def quickened(even, length, down, pace):
    """The same at another pace: a faster run is one whose feet are down for a shorter time. In the air
    everything takes as long as it did, so the legs reach no further than the performer's and he keeps
    the bounce."""
    own = (even.places[length, 0, 2] - even.places[0, 0, 2]) / length * RATE
    rate = 1 + (pace / own - 1) * soft(np.tile(down, REPEATS + 2).astype("f8"), 1.5)[length:-length]
    clock = np.concatenate([[0], np.cumsum(1 / rate)])
    count = round(clock[length])
    at = np.interp(np.arange(REPEATS * count) * clock[length] / count, clock, np.arange(len(clock)))
    at = np.minimum(at, len(even.turns) - 1.001)
    first, share = at.astype(int), at % 1
    turns = mixed(even.turns[first], even.turns[first + 1], np.repeat(share[:, None], even.turns.shape[1], 1))
    places = even.places - np.arange(len(even.places))[:, None, None] * own / RATE * Z
    places = places[first] * (1 - share[:, None, None]) + places[first + 1] * share[:, None, None]
    return like(even, turns, places + np.arange(REPEATS * count)[:, None, None] * pace / RATE * Z), count
