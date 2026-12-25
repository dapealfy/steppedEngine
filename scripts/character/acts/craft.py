"""What makes a movement fit: feet that stay where they stand, circles that close, hands on
things, and bodies that lie on the ground and not in it."""

import numpy as np

from body import RATE, Body, between_all
from rigs import SIDES, X, Y, Z, about, back, mul, rot, unit
from turns import ease, mixed, pitch, soft, steady, yaw


def ramp(count, *corners):
    """Numbers over time: `corners` are (second, value), with soft bends in between."""
    at = np.arange(count) / RATE
    times, values = [it[0] for it in corners], np.array([it[1] for it in corners], float)
    spot = np.clip(np.searchsorted(times, at, "right") - 1, 0, len(times) - 2)
    long = np.maximum(np.diff(times), 1e-6)[spot]
    share = ease((at - np.array(times)[spot]) / long)
    share = share if values.ndim == 1 else share[:, None]
    return values[spot] + (values[spot + 1] - values[spot]) * share


def flowing(count, *corners):
    """The same without a stop at every corner: a curve that goes through all of them."""
    times = np.array([it[0] for it in corners], float)
    values = np.array([it[1] for it in corners], float)
    flat = values.reshape(len(values), -1)
    slopes = np.zeros_like(flat)
    for k in range(1, len(times) - 1):
        a, b = (flat[k] - flat[k - 1]) / (times[k] - times[k - 1]), (flat[k + 1] - flat[k]) / (times[k + 1] - times[k])
        # No swinging beyond a corner where the way turns back.
        slopes[k] = np.where(a * b > 0, 2 * a * b / np.where(a + b == 0, 1, a + b), 0)
    at = np.clip(np.arange(count) / RATE, times[0], times[-1])
    spot = np.clip(np.searchsorted(times, at, "right") - 1, 0, len(times) - 2)
    long = (times[spot + 1] - times[spot])[:, None]
    u = ((at - times[spot]) / long[:, 0])[:, None]
    out = (
        (1 + 2 * u) * (1 - u) ** 2 * flat[spot]
        + u * (1 - u) ** 2 * long * slopes[spot]
        + u**2 * (3 - 2 * u) * flat[spot + 1]
        + u**2 * (u - 1) * long * slopes[spot + 1]
    )
    return out.reshape((count,) + values.shape[1:])


def runs(flags):
    """The pieces during which something is so, as (first, one after the last)."""
    edges = np.flatnonzero(np.diff(np.concatenate([[0], flags.astype(int), [0]])))
    return list(zip(edges[::2], edges[1::2]))


def treads(body, height=0.035, speed=0.22, least=0.12):
    """When each foot is on the ground: it is low and hardly moves."""
    rig, down = body.rig, np.zeros((body.count, 2), bool)
    for foot, (side, _) in enumerate(SIDES):
        ball = body.at(side + "Foot", rig.ball)
        fast = np.linalg.norm(np.gradient(soft(ball, 2), axis=0), axis=1) * RATE
        flags = (ball[:, 1] - np.percentile(ball[:, 1], 5) < height) & (fast < speed)
        for a, b in runs(~flags):
            if (b - a) / RATE < 0.08 and a > 0 and b < body.count:
                flags[a:b] = True
        for a, b in runs(flags):
            if (b - a) / RATE < least:
                flags[a:b] = False
        down[:, foot] = flags
    return down


def ahead_of(body, name="Hips"):
    """Which way somebody looks over the ground, all in all."""
    way = rot(body[name], Z).mean(0)
    return float(np.arctan2(way[0], way[2]))


def turned(body, angle, about_=None):
    """All of it turned to the left, around the middle of the feet at the beginning."""
    turn = about(Y, np.array(angle))
    middle = (body.at("LeftFoot")[0] + body.at("RightFoot")[0]) / 2 * [1, 0, 1] if about_ is None else np.asarray(about_, float)
    body.turns = mul(turn, body.turns)
    body.hips = rot(turn, body.hips - middle) + middle
    return body


def homed(body, seconds=0.0):
    """Looks along z and stands at 0 at a moment."""
    k = round(seconds * RATE)
    way = rot(body["Hips"][k], Z) + rot(body["Spine2"][k], Z)
    turned(body, -np.arctan2(way[0], way[2]))
    middle = (body.at("LeftFoot")[k] + body.at("RightFoot")[k]) / 2
    body.hips = body.hips - middle * [1, 0, 1]
    # The ankles lie a little behind the middle of somebody.
    body.hips[:, 2] -= 0.02
    return body


def flat(body, side, angle):
    """A foot on the ground that points so far to the left."""
    return about(Y, np.broadcast_to(np.asarray(angle, float), (body.count,)))


# How much of somebody's weight is where: the share, the bone, and how far along to the next.
WEIGHTS = (
    (0.142, "Hips", "Spine", 0.4),
    (0.139, "Spine1", "Spine2", 0.0),
    (0.216, "Spine2", "Neck", 0.45),
    (0.081, "Neck", "Head", 1.4),
    *((much, side + a, side + b, along) for side, _ in SIDES for much, a, b, along in (
        (0.028, "Arm", "ForeArm", 0.44),
        (0.022, "ForeArm", "Hand", 0.68),
        (0.100, "UpLeg", "Leg", 0.43),
        (0.0465, "Leg", "Foot", 0.43),
        (0.0145, "Foot", "ToeBase", 0.5),
    )),
)


def weight(body):
    """Where the middle of somebody's weight is."""
    places, index = body.places(), body.rig.index
    return sum(
        much * (places[:, index[a]] * (1 - k) + places[:, index[b]] * k) for much, a, b, k in WEIGHTS
    ) / sum(it[0] for it in WEIGHTS)


def balanced(body, down, ahead=0.045, most=0.16):
    """Whoever stands has their weight above their feet. Many a performer seems to lean
    forward on his ankles, because nobody knows exactly where the joints of his hips are:
    then the hips go back, slowly, and not while he walks."""
    feet = (body.at("LeftFoot") + body.at("RightFoot")) / 2
    ways = rot(body["LeftFoot"], Z) + rot(body["RightFoot"], Z)
    ways = unit(ways * [1, 0, 1])
    fast = np.linalg.norm(np.gradient(soft(body.hips, 3), axis=0)[:, [0, 2]], axis=1) * RATE
    stands = soft((down.all(1) & (fast < 0.35)).astype(float), 6)
    if stands.max() < 0.1:
        return body
    off = ((weight(body) - feet) * ways).sum(1) - ahead
    wide = lambda values: soft(np.pad(values, 90, "edge"), 12)[90:-90]
    sure = wide(stands)
    off = np.where(sure > 1e-3, wide(off * stands) / np.maximum(sure, 1e-3), 0)
    # Where nobody stands it goes from one such moment to the next.
    known = sure > 0.02
    off = np.interp(np.arange(body.count), np.flatnonzero(known), off[known])
    body.hips = body.hips - ways * np.clip(soft(off, 6), -most, most)[:, None]
    return body


def planted(body, down=None, settle=True, places=None, stature=True):
    """Feet stay where they come down, flat, or on their toes where the heel was up, and
    the hips come down as far as the legs need. `places` says where they are, as (x, z,
    turned to the left) for the left and the right foot, for somebody who doesn't step."""
    rig, count = body.rig, body.count
    down = treads(body) if down is None else down
    body.down = down
    if stature:
        balanced(body, down)
    wanted = []
    for foot, (side, _) in enumerate(SIDES):
        turn = body[side + "Foot"]
        ankle = body.at(side + "Foot")
        toes = rot(turn, Z)
        angle, tilt = yaw(toes), -pitch(toes)
        ball = ankle + rot(turn, rig.ball)
        height = np.percentile(ball[down[:, foot], 1], 20) if down[:, foot].any() else 0.0
        ball = ball - [0, height, 0]
        held, points, heel = ball.copy(), np.unwrap(angle), tilt.copy()
        pieces = runs(down[:, foot])
        off, twist = np.zeros((count, 3)), np.zeros(count)
        for a, b in pieces:
            middle = np.median(ball[a:b], 0) * [1, 0, 1]
            to = np.median(points[a:b])
            if places is not None:
                middle, to = np.array([places[foot][0], 0, places[foot][1]]), places[foot][2]
                middle = middle + rot(about(Y, np.array(to)), rig.ball * [1, 0, 1])
            off[a:b], twist[a:b] = middle - ball[a:b], to - points[a:b]
        # In the air the changes run from one tread to the next.
        gaps = runs(~down[:, foot])
        for a, b in gaps:
            left = off[a - 1] if a > 0 else (off[b] if b < count else 0 * off[0])
            right = off[b] if b < count else left
            tl = twist[a - 1] if a > 0 else (twist[b] if b < count else 0)
            tr = twist[b] if b < count else tl
            u = ease((np.arange(a, b) - a + 1) / (b - a + 1))
            off[a:b] = left + (right - left) * u[:, None]
            twist[a:b] = tl + (tr - tl) * u
        held, points = ball + off, points + twist
        # Flat unless the heel is clearly up.
        on = soft(down[:, foot].astype(float), 4)
        up = np.where(heel > 0, np.maximum(heel - 0.12, 0) * 1.25, 0)
        heel = heel * (1 - on) + np.minimum(up, 1.1) * on
        held[:, 1] = np.maximum(held[:, 1], 0) * (1 - on)
        turn = mul(about(Y, points), about(X, heel))
        wanted.append((held - rot(turn, rig.ball), turn, heel))
    if settle:
        reaches(body, [it[0] for it in wanted], down)
    for (side, _), (place, turn, heel) in zip(SIDES, wanted):
        body.step(side, place, turn)
        body.toes(side, np.clip(heel, 0, 1.0))
    return body


def reaches(body, ankles, down, most=0.997):
    """Lowers the hips until both legs reach the places of their feet."""
    rig, drop = body.rig, np.zeros(body.count)
    for foot, (side, _) in enumerate(SIDES):
        hip = body.at(side + "UpLeg")
        aside = np.hypot(*(hip - ankles[foot])[:, [0, 2]].T)
        high = np.sqrt(np.maximum((most * rig.leg) ** 2 - aside**2, 0.01)) + ankles[foot][:, 1]
        need = np.maximum(hip[:, 1] - high, 0) * soft(down[:, foot].astype(float), 5)
        drop = np.maximum(drop, need)
    if drop.max() > 0:
        wide = np.max([np.roll(np.pad(drop, 12, "edge"), k)[12:-12] for k in range(-6, 7)], 0)
        body.hips[:, 1] -= soft(wide, 4)


def stands_at(body, moment):
    """The middle between the feet, and which way they point."""
    middle = (body.at("LeftFoot")[moment] + body.at("RightFoot")[moment]) / 2 * [1, 0, 1]
    way = rot(body["LeftFoot"][moment], Z) + rot(body["RightFoot"][moment], Z)
    return middle, float(np.arctan2(way[0], way[2]))


def from_stand(body, stand, first=0.4, last=0.4, arms=None):
    """Begins and ends like somebody who just stands there, but on the feet as they are.
    `arms` says how long the arms take, if that is not as long as the rest."""
    down = body.down
    feet = [(body.at(s + "Foot").copy(), body[s + "Foot"].copy(), body[s + "ToeBase"].copy()) for s, _ in SIDES]
    at = np.arange(body.count) / RATE
    whole = (body.count - 1) / RATE
    for long, moment, since in ((first, 0, at), (last, -1, whole - at)):
        if not long:
            continue
        still = like(body, stand)
        order = np.arange(body.count) if moment == 0 else np.arange(body.count) + stand.count * 9 - body.count
        still.turns, still.hips = stand.turns[order % (stand.count - 1)].copy(), stand.hips[order % (stand.count - 1)].copy()
        (from_, a), (to, b) = stands_at(still, moment), stands_at(body, moment)
        turned(still, b - a, from_)
        still.hips = still.hips + to - from_
        limbs = body.copy()
        body.mix(still, 1 - ease(since / long))
        if arms:
            limbs.mix(still, 1 - ease(since / arms))
            for side, _ in SIDES:
                for bone, name in enumerate(body.rig.names):
                    if name.startswith(side) and not name.startswith((side + "UpLeg", side + "Leg", side + "Foot", side + "Toe")):
                        parent = body.rig.names[body.rig.parents[bone]]
                        body.turns[:, bone] = mul(body[parent], mul(back(limbs[parent]), limbs.turns[:, bone]))
    reaches(body, [it[0] for it in feet], down)
    for (side, _), (place, turn, toes) in zip(SIDES, feet):
        body.step(side, place, turn)
        body[side + "ToeBase"] = toes
    body.down = down
    return body


def gaze(body, lowest=-9, highest=1.5, share=1.0):
    """Keeps somebody from looking at the sky or at his toes: how far down and up, in degrees."""
    way = rot(body["Head"], Z)
    up = np.degrees(np.arcsin(np.clip(way[:, 1], -1, 1)))
    # Softly, so that nothing stops at the limit.
    middle, half = (lowest + highest) / 2, (highest - lowest) / 2
    up = np.radians(middle + half * np.tanh((up - middle) / half))
    flat_ = unit(way * [1, 0, 1])
    body.face(flat_ * np.cos(up)[:, None] + Y * np.sin(up)[:, None], share)
    return body


def necked(body, most=45.0):
    """A head that hangs as a neck lets it: bent along all of it and not at its lower end
    alone, and never so far that the nape stands out."""
    whole = mul(back(body["Spine2"]), body["Head"])
    up = rot(whole, Y)
    nod = np.degrees(np.arctan2(up[:, 2], up[:, 1]))
    less = np.where(nod > 0, most * (1 - np.exp(-np.maximum(nod, 0) / most)), nod)
    body["Head"] = mul(body["Spine2"], mul(about(X, np.radians(less - nod)), whole))
    body["Neck"] = mixed(body["Spine2"], body["Head"], 0.5)
    return body


def tiptoe(body, lift):
    """Goes up on his toes by so many metres over time, wherever his feet stand."""
    lift, rig = np.broadcast_to(np.asarray(lift, float), (body.count,)), body.rig
    feet = [(body.at(s + "Foot").copy(), body[s + "Foot"].copy()) for s, _ in SIDES]
    down = body.down
    body.hips = body.hips + lift[:, None] * Y
    for (side, _), (place, turn) in zip(SIDES, feet):
        heel = 1.35 * np.arcsin(np.clip(lift / rig.ball[2], 0, 0.9))
        ball = place + rot(turn, rig.ball)
        turn = mul(turn, about(X, heel))
        body.step(side, ball - rot(turn, rig.ball), turn)
        body.toes(side, heel)
    body.down = down
    return body


def travels(body, seconds=0.25):
    """The way of somebody who goes somewhere or turns round: it begins at 0, and ends where
    he stands and looks then. Between that it goes along with his hips."""
    ways = rot(body["Hips"], Z) + rot(body["Spine2"], Z)
    turn = np.unwrap(np.arctan2(ways[:, 0], ways[:, 2]))
    middle = (body.at("LeftUpLeg") + body.at("RightUpLeg")) / 2 * [1, 0, 1]
    wide = lambda values: soft(np.pad(values, [(90, 90)] + [(0, 0)] * (values.ndim - 1), "edge"), seconds * RATE)[90:-90]
    turn, middle = wide(turn), wide(middle)
    (first, a), (last, b) = stands_at(body, 0), stands_at(body, -1)
    b += 2 * np.pi * np.round((turn[-1] - b) / (2 * np.pi))
    at = np.linspace(0, 1, body.count)
    begins, ends = 1 - ease(np.clip(at / 0.3, 0, 1)), ease(np.clip((at - 0.7) / 0.3, 0, 1))
    turn = turn + (a - turn[0]) * begins + (b - turn[-1]) * ends
    middle = middle + (first - middle[0]) * begins[:, None] + (last - middle[-1]) * ends[:, None]
    return middle, turn


def circled(body, start, end, over=0.6):
    """A piece that goes over into its own beginning during its last `over` seconds. It needs
    as much before the start."""
    a, b, o = round(start * RATE), round(end * RATE), round(over * RATE)
    assert a - o >= 0 and b < body.count, (a, b, o, body.count)
    main, early = body.cut(start, end), Body(body.rig, b - a + 1)
    first = np.clip(np.arange(a, b + 1) - (b - a), 0, None)
    early.turns, early.hips = body.turns[first].copy(), body.hips[first].copy()
    share = ease((np.arange(b - a + 1) - (b - a - o)) / o)
    main.mix(early, share)
    main.turns[-1], main.hips[-1] = main.turns[0], main.hips[0]
    return main


def begun(body, second):
    """The same circle, but it begins at another moment of it."""
    order = (np.arange(body.count) + round(second * RATE)) % (body.count - 1)
    it = Body(body.rig, body.count)
    it.turns, it.hips = body.turns[order].copy(), body.hips[order].copy()
    return it


def back_and_forth(body):
    """A piece there and back again: quiet things close like that without anybody seeing it."""
    it = Body(body.rig, 2 * body.count - 1)
    order = np.concatenate([np.arange(body.count), np.arange(body.count - 2, -1, -1)])
    it.turns, it.hips = body.turns[order].copy(), body.hips[order].copy()
    return it


def joined(*bodies, over=0.3):
    """One after the other, each going over into the next during its last `over` seconds."""
    whole = bodies[0]
    for it in bodies[1:]:
        o = round(over * RATE)
        out = Body(whole.rig, whole.count + it.count - o)
        out.turns[: whole.count], out.hips[: whole.count] = whole.turns, whole.hips
        late = Body(whole.rig, out.count)
        late.turns[:], late.hips[:] = it.turns[0], it.hips[0]
        late.turns[whole.count - o :], late.hips[whole.count - o :] = it.turns, it.hips
        out.turns[whole.count :], out.hips[whole.count :] = it.turns[o:], it.hips[o:]
        share = ease((np.arange(out.count) - (whole.count - o)) / o)
        whole = out.mix(late, share)
    return whole


def mirrored(body):
    """The same movement with left and right swapped."""
    rig, it = body.rig, Body(body.rig, body.count)
    for bone, name in enumerate(rig.names):
        other = name.replace("Left", "Right") if name.startswith("Left") else name.replace("Right", "Left")
        it.turns[:, bone] = body[other] * [1, -1, -1, 1]
    it.hips = body.hips * [-1, 1, 1]
    if hasattr(body, "down"):
        it.down = body.down[:, ::-1].copy()
    return it


def worn(body, other, *names, share=1.0, hangs=False):
    """Takes over some bones of another movement, turned against the chest as they are
    there: an arm, for instance, with everything that is on it. What `hangs` goes along
    with how the chest turns, but not with how it bends."""
    rig = body.rig
    share = np.broadcast_to(np.asarray(share, float), (body.count,))
    level = lambda it: about(Y, yaw(rot(it["Spine2"], Z))) if hangs else it["Spine2"]
    more = mul(level(body), back(level(other)))
    for bone, name in enumerate(rig.names):
        if any(name.startswith(it) for it in names):
            body.turns[:, bone] = between_all(body.turns[:, bone], mul(more, other.turns[:, bone]), share)
    return body


def like(body, still):
    """A posture of one moment, held for as long as another movement takes."""
    it = Body(body.rig, body.count)
    it.turns[:], it.hips[:] = still.turns[0], still.hips[0]
    return it


def slower(body, factor):
    """The same movement in `factor` times as many moments."""
    count = int(round((body.count - 1) * factor)) + 1
    return at_times(body, np.arange(count) / factor)


def at_times(body, at):
    """The moments `at`, which may lie between two of them."""
    at = np.clip(at, 0, body.count - 1.0001)
    spot = at.astype(int)
    it = Body(body.rig, len(at))
    turns = steady(body.turns)
    share = np.broadcast_to((at - spot)[:, None], (len(at), body.turns.shape[1]))
    it.turns = mixed(turns[spot], turns[spot + 1], share)
    it.hips = body.hips[spot] + (body.hips[spot + 1] - body.hips[spot]) * (at - spot)[:, None]
    return it


def mended(body, circle=False, most=2.0, hop=0.0035):
    """Rubs out what no body does: a bone that changes its speed by more than `most` degrees a
    moment within one moment, or hips and feet that hop. Only the few moments around it
    change, and feet stay where they stand."""
    rig, count, wide = body.rig, body.count, 24
    # A circle goes on beyond its ends.
    order = np.arange(-wide, count + wide)
    order = order % (count - 1) if circle else np.clip(order, 0, count - 1)

    def around(loud, most):
        """How much is to be done at each moment, given how loud it is there."""
        loud = np.concatenate([0 * loud[:1], loud, 0 * loud[:1]])
        if not circle:
            loud[: wide + 2], loud[-wide - 2 :] = 0, 0
        loud = np.max([np.roll(loud > most, k, 0) for k in range(-5, 6)], 0)
        return np.clip(soft(loud.astype(float), 2), 0, 1)

    def way(values):
        """A way through the world without hops."""
        values = values[order]
        share = around(np.linalg.norm(np.diff(values, 2, axis=0), axis=-1), hop)[:, None]
        return (values + (soft(values, 3.0) - values) * share)[wide:-wide]

    def turning(turns):
        turns = steady(turns[order])
        step = mul(back(turns[:-1]), turns[1:])
        speed = 2 * np.degrees(step[..., :3] * np.sign(step[..., 3:]))
        return mixed(turns, unit(soft(turns, 2.6)), around(np.linalg.norm(np.diff(speed, axis=0), axis=-1), most))[wide:-wide]

    feet = [(way(body.at(side + "Foot")), turning(body[side + "Foot"][:, None])[:, 0]) for side, _ in SIDES]
    parents = rig.parents
    own = turning(
        np.stack(
            [
                body.turns[:, bone] if parent < 0 else mul(back(body.turns[:, parent]), body.turns[:, bone])
                for bone, parent in enumerate(parents)
            ],
            1,
        )
    )
    body.hips = way(body.hips)
    for bone, parent in enumerate(parents):
        body.turns[:, bone] = own[:, bone] if parent < 0 else mul(body.turns[:, parent], own[:, bone])
    for (side, _), (place, turn) in zip(SIDES, feet):
        if np.linalg.norm(body.at(side + "Foot") - place, axis=1).max() > 5e-4:
            body.step(side, place, turn)
    if circle:
        body.turns[-1], body.hips[-1] = body.turns[0], body.hips[0]
    return body


def backwards(body):
    it = body.copy()
    it.turns, it.hips = it.turns[::-1].copy(), it.hips[::-1].copy()
    return it
