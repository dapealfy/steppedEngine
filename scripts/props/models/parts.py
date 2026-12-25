"""Parts of plain household things for the scripts beside this one: turned bodies, boxes with round edges and
bars, each of them fine for its picture and with few triangles for the game, and what years of use do to paint,
plastic and steel. Everything is in metres and in Blender's axes, as in fine.py.
"""

import os
import sys

import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cloth import curve, spaced  # noqa: E402
from fine import clouds, facing, mixed, net, noise, pipe  # noqa: E402
from shape import smooth  # noqa: E402

DIRT, RUST = (84, 68, 50), (112, 62, 34)


def halfway(corners):
    """How much larger something with so few corners has to be to lie as much outside of a circle as inside."""
    return 0.5 + 0.5 / np.cos(np.pi / corners)


def turned(profile, place=(0, 0, 0), along=(0, 0, 1), few=20, step=0.0014, squeeze=(1.0, 1.0)):
    """A body as from a lathe. `profile` has pairs of how thick it is and how far along its axis, from its end to
    its front, so that its outside is on the right. `squeeze` makes it oval."""
    along = np.asarray(along, float) / np.linalg.norm(along)
    aside = np.cross([0, 1.0, 0] if abs(along[1]) < 0.9 else [0, 0, 1.0], along)
    aside /= np.linalg.norm(aside)
    up = np.cross(along, aside)
    profile = np.asarray(profile, float)
    out = []
    thickest = profile[:, 0].max()
    for line, count in ((spaced(profile, step, False), max(int(2 * np.pi * thickest / step), 24)), (profile, few)):
        turn = np.linspace(0, 2 * np.pi, count, endpoint=False)
        ring = np.cos(turn)[:, None] * aside * squeeze[0] + np.sin(turn)[:, None] * up * squeeze[1]
        at = np.asarray(place) + line[:, None, :1] * halfway(count) * ring[None] + line[:, None, 1:] * along
        out.append((at.reshape(-1, 3), net(len(line), count, True)))
    return out


def box(low, high, edge=0.004, few=True, step=0.0025, turn=None):
    """A box with round edges. With `few` as False the game gets sharp ones. `turn` moves its points."""
    low, high = np.asarray(low, float), np.asarray(high, float)
    out = []
    for fine in (True, False):
        points, faces, count = [], [], 0
        for axis in range(3):
            for side in (0, 1):
                a, b = [it for it in range(3) if it != axis]
                lines = []
                for it in (a, b):
                    inner = np.linspace(low[it] + edge, high[it] - edge, max(int((high[it] - low[it]) / step), 2) if fine else 2)
                    rim = np.linspace(0, 1, 5)[:-1] if fine else ([0.0] if few else [])
                    line = np.concatenate([low[it] + edge * np.asarray(rim), inner, high[it] - edge * np.asarray(rim)[::-1]])
                    if not fine and not few:
                        line = np.array([low[it], high[it]])
                    lines.append(line)
                u, v = np.meshgrid(*lines, indexing="ij")
                at = np.empty((*u.shape, 3))
                at[..., a], at[..., b], at[..., axis] = u, v, high[axis] if side else low[axis]
                quads = net(*u.shape)
                # Every second one looks the other way.
                points.append(at.reshape(-1, 3))
                faces.append((quads if (side == 1) != (axis != 1) else quads[:, ::-1]) + count)
                count += u.size
        points, faces = np.concatenate(points), np.concatenate(faces)
        if fine or few:
            inner = np.clip(points, low + edge, high - edge)
            away = points - inner
            points = inner + away * edge / np.maximum(np.linalg.norm(away, axis=1), 1e-9)[:, None]
        if (np.einsum("ij,ij->i", points[faces[:, 0]] - (low + high) / 2, np.cross(points[faces[:, 1]] - points[faces[:, 0]], points[faces[:, 2]] - points[faces[:, 0]])) < 0).mean() > 0.5:
            faces = faces[:, ::-1]
        out.append((turn(points) if turn else points, faces))
    return out


def bar(places, thick, few=6, far=0.03, step=0.0015, closed=False):
    """A round bar through some places, bent softly. The game gets one with so few sides, whose corners are so
    far apart."""
    places = np.asarray(places, float)
    out = []
    for sides, grain in ((max(int(2 * np.pi * thick / step), 8), step), (few, far)):
        line = np.concatenate([places, places[:1]]) if closed else places
        line = curve(line, grain) if len(places) > 2 else spaced(line, grain if sides != few else 9.0, False)
        if len(line) > 2 and len(places) == 2 and sides == few:
            line = line[[0, -1]]
        line = line[:-1] if closed else line
        out.append(pipe(line, thick * halfway(sides), sides, closed))
    return out


def worn(at, faces, colour, rough=0.45, metal=0.0, seed=0, dirty=0.3, rusty=0.0, faded=0.12, dust=0.0, low=None):
    """What a surface looks like after some years: its colour is uneven, dirt sits where hands don't get to and
    near the floor, `low` metres up, rust breaks out, and dust lies on whatever looks up."""
    way = facing(at, faces)
    big, small = clouds(at, 0.09, 4, seed + 1), clouds(at, 0.012, 4, seed + 2)
    paint = np.asarray(colour, np.float32) * (1 + faded * big + 0.05 * small)[:, None]
    near = smooth(low, 0, at[:, 2] - at[:, 2].min()) if low else 0.0
    grime = np.clip(dirty * smooth(-0.1, 0.9, 0.6 * big + 0.5 * small + 0.7 * near) + 0.8 * dirty * near, 0, 1)
    paint, shine = mixed(paint, DIRT, 0.75 * grime), mixed(rough, 0.85, grime)
    bare = np.broadcast_to(np.asarray(metal, np.float32), len(at)) * (1 - grime)
    if rusty:
        spots = smooth(0.75 - 0.6 * rusty, 1.05 - 0.6 * rusty, 0.7 * clouds(at, 0.03, 5, seed + 5) + 0.45 * small + 0.35 * near + 0.25)
        paint, shine, bare = mixed(paint, np.asarray(RUST) * (1 + 0.25 * small)[:, None], spots), mixed(shine, 0.92, spots), bare * (1 - spots)
    if dust:
        lies = np.clip(dust * smooth(0.25, 0.95, way[:, 2]) * (0.8 + 0.4 * small), 0, 1)
        paint, shine, bare = mixed(paint, (150, 140, 124), lies), mixed(shine, 0.95, lies), bare * (1 - lies)
    return paint, shine, bare


def put(model, made, colour, rough=0.45, metal=0.0, seed=0, drawn=True, **more):
    """Adds a part, as worn as `more` says."""
    (at, faces), few = made
    model.add(at, faces, *worn(at, faces, colour, rough, metal, seed, **more), few if drawn else False)


__all__ = ["DIRT", "RUST", "bar", "box", "clouds", "curve", "facing", "halfway", "mixed", "net", "noise", "put", "smooth", "spaced", "turned", "worn"]
