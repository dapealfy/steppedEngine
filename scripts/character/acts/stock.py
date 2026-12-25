"""What Rafael and the others have in common: how they stand around, hold a phone and sit."""

from functools import lru_cache

import numpy as np

import rigs
from body import RATE, Body
from craft import at_times, circled, homed, like, planted, worn
from hands import hands
from puppet import breathing, facing, posed
from rigs import SIDES, X, Y, Z, about, back, chain, mul, rot, unit
from skin import skin_of
from sources import lent, taken
from turns import mixed, soft, yaw


@lru_cache(None)
def stood(name, who=None):
    body = taken(rigs.rafael(), "82_08")
    if name == "crowd":
        body = lent(body, rigs.crowd(who))
    # The recording trembles in one place, which nobody who stands does.
    body.smooth(0.05)
    return circled(homed(planted(body, stature=name == "crowd")), 0.7, 7.4, 0.7)


def standing(rig):
    """He just stands there and looks about, as the player does in the game."""
    body = stood(rig.name, rig.who).copy()
    body.down = np.ones((body.count, 2), bool)
    return body


def for_long(body, seconds):
    """Goes on with a circle for so many seconds."""
    order = np.arange(round(seconds * RATE) + 1) % (body.count - 1)
    it = Body(body.rig, len(order))
    it.turns, it.hips, it.down = body.turns[order].copy(), body.hips[order].copy(), np.ones((len(order), 2), bool)
    return it


def on_one_leg(rig, seconds, side="Left", much=1.0):
    """Somebody who has stood on their feet all day: the weight on one leg, that hip a little out
    and up, the other knee loose. Only the breath moves, and the weight a little over the foot."""
    stands = standing(rig)
    count, left = round(seconds * RATE) + 1, 1.0 if side == "Left" else -1.0
    # So that its end is its beginning again, however long it is.
    share = np.arange(count) / (count - 1)
    body = at_times(stands, 0 * share)
    # Hardly anything is left of the one who turned and looked about while he was recorded.
    body.mix(at_times(stands, share * (stands.count - 1) * max(1, round(seconds * RATE / stands.count))), 0.25)
    body.down = np.ones((count, 2), bool)
    round_ = 2 * np.pi * share
    full = breathing(count, seconds / max(1, round(seconds / 4)))
    sway = 0.004 * np.sin(round_) + 0.002 * np.sin(2 * round_ + 1)
    straight = about(Y, np.radians(1.4 * np.sin(round_ + 2)))
    body.trunk(pelvis=mixed(body["Hips"], straight, 0.85), chest=mixed(body["Spine2"], straight, 0.85))
    body.trunk(
        pelvis=mul(about(Z, np.array(np.radians(4.0 * much * left))), body["Hips"]),
        chest=chain(about(Z, np.array(np.radians(-3.0 * much * left))), about(X, np.radians(1.5 - 0.9 * full)), body["Spine2"]),
    )
    body.hips = np.stack([left * (0.042 * much + sway), body.hips[:, 1] - 0.010 * much, 0 * full + body.hips[:, 2].mean()], 1)
    # The loose foot stands a little ahead, turned further out.
    wide = 0.105 * rig.leg / 0.83
    ways = {side: (wide * left, -0.015, 0.14 * left), ("Right" if left > 0 else "Left"): (-wide * 1.18 * left, 0.055, -0.36 * left)}
    planted(body, body.down, places=tuple(ways[it] for it, _ in SIDES), stature=False)
    # The leg that carries is nearly straight.
    high = np.linalg.norm(body.at(side + "UpLeg") - body.at(side + "Foot"), axis=1)
    body.hips[:, 1] += (0.990 * rig.leg - high).mean()
    planted(body, body.down, places=tuple(ways[it] for it, _ in SIDES), stature=False)
    return body, full


def heading(body):
    """Upright, and turned as the chest is."""
    way = rot(body["Spine2"], Z)
    return about(Y, np.arctan2(way[:, 0], way[:, 2]))


def at_ear(body, side, share=1.0):
    """A hand holds a phone to the ear on its side: seen from the head, as somebody did it
    who was recorded. The head doesn't turn far to that side, or the arm would have to go
    behind the shoulder."""
    left = 1.0 if side == "Left" else -1.0
    aside = yaw(rot(mul(back(heading(body)), body["Head"]), Z)) * left
    most = np.radians(14)
    less = np.where(aside > 0, most * np.tanh(np.maximum(aside, 0) / most) - aside, 0) * left * share
    body.carry("Neck", about(Y, 0.4 * less))
    body.carry("Head", about(Y, 0.6 * less))
    seen = lambda it: rot(body["Head"], np.array(it) * [left, 1, 1])
    body.reach(
        side, body.at("Head", np.array([0.118, -0.030, 0.096]) * [left, 1, 1]), share,
        elbow=rot(body["Spine2"], np.array([0.34 * left, -0.72, 0.62])),
    )
    body.hand(side, points=seen([0.10, 0.90, -0.42]), palm=seen([-0.93, 0.05, -0.30]), share=share)
    hands(body, "call", side, share)


def carrying(body):
    """The left arm just hangs, as with a bag in that hand."""
    worn(body, like(body, standing(body.rig)), "LeftArm", "LeftForeArm", "LeftHand", hangs=True)
    hands(body, "loose", "Left")
    hands(body, "hook", "Left", 0.6)
    return body


@lru_cache(None)
def head_of(rig):
    """The points of a head with its hair, seen from the middle between the ears."""
    skin = skin_of(rig)
    places = skin.places[skin.of("Head")] - rig.at("Head") - MIDDLE
    return places[places[:, 1] > -0.16]


# Where the middle of a head is, seen from where its bone begins.
MIDDLE = np.array([0.0, 0.125, 0.010])


def on_head(body, ways):
    """Where the head ends if one goes from its middle along a way, moment by moment."""
    places = head_of(body.rig)
    long = np.linalg.norm(places, axis=1)
    near = unit(ways) @ (places / long[:, None]).T > np.cos(np.radians(14))
    far = np.array([np.percentile(long[it], 80) if it.any() else 0.1 for it in near])
    return body.at("Head", MIDDLE) + rot(body["Head"], unit(ways) * soft(far, 3)[:, None])


def seated(rig, count, back, lean, head, feet):
    """He sits so far behind his feet. `lean` says how far the chest leans forward, in degrees."""
    body = posed(rig, count, (0, 0.55, back), facing(0, 0.30 * np.asarray(lean) - 6), facing(0, lean), head)
    for (side, left), (x, z, out) in zip(SIDES, feet):
        body.step(side, (x, rig.ankle, z), facing(out), knee=(0.25 * left, 0.2, 1))
    body.down = np.ones((count, 2), bool)
    return body
