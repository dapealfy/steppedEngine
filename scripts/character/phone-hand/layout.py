"""How the surface of the hand lies in its pictures: what one sees with the phone in front of one's eyes is
laid out large, all else small. The seams run where that begins, which is along the outlines."""

import math
import os
import sys

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(os.path.dirname(HERE), "npcs"))

import surface as F

from arm import FINGERS, NAMES, Arm, unit
from mesh import Evener, normals_of

# How large each part is painted where one sees it, compared to the palm, and all of them where one does not.
# The thumb hangs together with the palm, as there is no place for a seam between them that nobody sees.
LARGE = {"palm": 1.0, "wrist": 0.62, "arm": 0.34, "index": 0.95, "middle": 0.95, "ring": 0.95, "little": 0.95}
HIDDEN = 0.30
PARTS = list(LARGE)
# Pieces that one sees, those that one does not, from the front and from behind, and those where a finger is cut open.
KINDS = 4
# Where the lower arm is cut into pieces, in metres from the wrist.
CUTS = (-0.024, -0.085)


# How far beyond what one sees that goes on, in metres, so that no seam runs along an outline.
BEYOND = {"finger": 0.0020, "other": 0.0040}


def shown_ones(rest, triangles, seen, finger):
    """The triangles that one sees, and those near them. That is measured in lengths and not in steps from
    corner to corner: those are long where nobody looks, and would soon lead all around a finger."""
    from mathutils.kdtree import KDTree

    spots = rest[seen >= 0.5]
    tree = KDTree(len(spots))
    for number, it in enumerate(spots):
        tree.insert(it, number)
    tree.balance()
    middle, result = rest[triangles].mean(1), (seen[triangles] >= 0.5).all(1)
    far = np.where(finger, BEYOND["finger"], BEYOND["other"])
    for it in np.flatnonzero(~result):
        result[it] = tree.find(middle[it])[2] < far[it]
    return result


# Where the fingers are cut open: how far to both sides of the middle of their inside, in metres, and up to
# where on the last joint, which touches the phone there.
CUT_WIDE, CUT_END = 0.0024, 0.46


def cut_open(rest, triangles, follows):
    """The triangles along the inside of the fingers. Their tips point at the eyes, so that one sees them from
    all around, and a tube does not lie flat. The cut lies between them and the phone, where nobody sees it."""
    arm, middle, result = Arm(), rest[triangles].mean(1), np.zeros(len(triangles), bool)
    bones = follows[triangles].mean(1).argmax(1)
    for finger, nail in list(zip(FINGERS, arm.nails))[1:]:
        up = unit(arm.side[nail].mean(0))
        for joint in (1, 2, 3):
            it = NAMES.index(f"{finger}{joint}")
            way = arm.tails[it] - arm.heads[it]
            along = unit(way)
            back = unit(up - along * (up @ along))
            off = middle - arm.heads[it]
            inside = (np.abs(off @ np.cross(along, back)) < CUT_WIDE) & (off @ back < 0.0)
            if joint == 3:
                inside &= off @ along < CUT_END * np.linalg.norm(way)
            result |= (bones == it) & inside
    return result


def pieces(places, rest, triangles, seen, follows):
    """The piece that each triangle belongs to, and how large each piece is painted."""
    even = Evener(triangles, len(places))
    along = rest[triangles].mean(1)[:, 1]
    part = np.where(along > CUTS[0], PARTS.index("palm"), np.where(along > CUTS[1], PARTS.index("wrist"), PARTS.index("arm")))
    for finger in FINGERS[1:]:
        joints = [NAMES.index(f"{finger}{joint}") for joint in (1, 2, 3)]
        part[follows[:, joints].sum(1)[triangles].mean(1) > 0.5] = PARTS.index(finger)
    shown = shown_ones(rest, triangles, seen, part >= PARTS.index("index"))
    # What is hidden is laid out from the front and from behind.
    behind = even(normals_of(rest, triangles), 12)[triangles].mean(1)[:, 2] < 0.0
    label = part * KINDS + np.where(shown, 0, 1 + behind)
    cut = cut_open(rest, triangles, follows) & shown
    label[cut] = part[cut] * KINDS + 3
    # Smooth borders: each triangle goes with those around it.
    pairs, _ = F.neighbours(triangles)
    for _ in range(12):
        votes = np.zeros((len(triangles), KINDS * len(PARTS)), np.float32)
        votes[np.arange(len(triangles)), label] = 1.1
        np.add.at(votes, (pairs[:, 0], label[pairs[:, 1]]), 1.0)
        np.add.at(votes, (pairs[:, 1], label[pairs[:, 0]]), 1.0)
        label = votes.argmax(1)

    def joined():
        same, own = pairs[label[pairs[:, 0]] == label[pairs[:, 1]]], np.arange(len(triangles))
        while True:
            lower = np.minimum(own[same[:, 0]], own[same[:, 1]])
            new = own.copy()
            np.minimum.at(new, same[:, 0], lower)
            np.minimum.at(new, same[:, 1], lower)
            new = new[new]
            if (new == own).all():
                return np.unique(own, return_inverse=True)[1]
            own = new

    # Crumbs go to the neighbour with which they share most.
    real = F.areas(places, triangles) * 1e6
    for least in (4.0, 15.0, 60.0, 120.0):
        for _ in range(6):
            piece = joined()
            size = np.bincount(piece, real)
            across = pairs[piece[pairs[:, 0]] != piece[pairs[:, 1]]]
            across = np.concatenate([across, across[:, ::-1]])
            small = np.flatnonzero(size < least)
            if not len(small):
                break
            for it in small:
                beside = across[piece[across[:, 0]] == it, 1]
                beside = beside[size[piece[beside]] > size[it]]
                if len(beside):
                    label[piece == it] = np.bincount(label[beside]).argmax()
    piece = joined()
    first = np.unique(piece, return_index=True)[1]
    kinds = label % KINDS
    scale = np.array([LARGE[PARTS[label[it] // KINDS]] if kinds[it] in (0, 3) else HIDDEN for it in first])
    names = [f"{PARTS[label[it] // KINDS]} {('seen', 'hidden', 'back', 'cut')[kinds[it]]}" for it in first]
    return piece, scale, names


def mended(places, triangles, piece, uv, rounds=400):
    """Pulls apart what lies folded over in the layout: corners of triangles that lie there turned over or
    squeezed to nothing go to the middle between those around them, until none is left."""
    key = piece.repeat(3) * len(places) + triangles.reshape(-1)
    _, first, own = np.unique(key, return_index=True, return_inverse=True)
    own, flat, count = own.reshape(-1, 3), uv.reshape(-1, 2)[first].copy(), len(first)
    twice = lambda: (flat[own[:, 1], 0] - flat[own[:, 0], 0]) * (flat[own[:, 2], 1] - flat[own[:, 0], 1]) - (flat[own[:, 1], 1] - flat[own[:, 0], 1]) * (flat[own[:, 2], 0] - flat[own[:, 0], 0])
    real, number = 2.0 * F.areas(places, triangles), piece.max() + 1
    much = np.bincount(piece, twice(), number)
    way = np.sign(much)[piece]
    size = (np.abs(much) / np.maximum(np.bincount(piece, real, number), 1e-20))[piece] * real
    edges = np.concatenate([own[:, [0, 1]], own[:, [1, 2]], own[:, [2, 0]]])
    # Edges with a single triangle are the border of a piece.
    _, back, often = np.unique(np.sort(edges, 1), axis=0, return_inverse=True, return_counts=True)
    border = np.zeros(count, bool)
    border[edges[often[back.reshape(-1)] == 1]] = True
    one, two = np.concatenate([edges[:, 0], edges[:, 1]]), np.concatenate([edges[:, 1], edges[:, 0]])
    degree = np.maximum(np.bincount(one, minlength=count), 1)
    for step in range(rounds):
        bad = twice() * way < 0.12 * size
        if step == 0:
            begin = bad.sum()
        if not bad.any():
            break
        moved = np.zeros(count, bool)
        moved[own[bad]] = True
        if step % 3 == 2:
            moved[own[moved[own].any(1)]] = True
        moved &= ~border
        middle = np.stack([np.bincount(one, flat[two, it], count) for it in range(2)], 1) / degree[:, None]
        flat[moved] += 0.6 * (middle - flat)[moved]
    print(f"{begin} triangles lay folded or squeezed, {bad.sum()} still do")
    return flat[own]


def strangers(rest, triangles, face, share, wide, near=2):
    """Pairs of triangles that have pixels beside each other, up to `near` apart, though they are from quite
    different places of the hand. There the colour of one would come out on the other. `wide` says how many
    millimetres a pixel is wide in each triangle."""
    known = face >= 0
    own, second = face[known], share[known]
    at = np.zeros((*face.shape, 3), np.float32)
    corner = rest[triangles[own]]
    at[known] = 1000.0 * ((1.0 - second.sum(1))[:, None] * corner[:, 0] + second[:, :1] * corner[:, 1] + second[:, 1:] * corner[:, 2])
    pairs = []
    for y in range(near + 1):
        for x in range(-near, near + 1):
            if y == 0 and x <= 0:
                continue
            one = (slice(0, face.shape[0] - y), slice(max(-x, 0), face.shape[1] - max(x, 0)))
            two = (slice(y, None), slice(max(x, 0), face.shape[1] - max(-x, 0)))
            f, g = face[one], face[two]
            both = (f >= 0) & (g >= 0) & (f != g)
            far = np.linalg.norm(at[one][both] - at[two][both], axis=1)
            f, g = f[both], g[both]
            # What is painted small may be further apart.
            pairs.append(np.stack([f, g], 1)[far > 1.2 + 8.0 * np.maximum(wide[f], wide[g])])
    return np.unique(np.concatenate(pairs), axis=0) if pairs else np.zeros((0, 2), int)


def apart(triangles, piece, uv, fine, rest, rounds=16):
    """Gives a piece of their own to all triangles that lie on others of their piece, or so close to them that
    a picture would mix the two. `fine` is how many pixels one unit of `uv` will be."""
    piece = piece.copy()
    pairs, _ = F.neighbours(triangles)
    real = F.areas(rest, triangles)
    flat_ = F.areas(uv.reshape(-1, 2) * fine, np.arange(len(triangles) * 3).reshape(-1, 3))
    # How many millimetres a pixel is wide in each triangle.
    wide_mm = 1000.0 * np.sqrt(real / np.maximum(flat_, 1e-6))
    for step in range(rounds):
        count = piece.max() + 1
        # Side by side on one long sheet.
        low, up = np.full((count, 2), np.inf), np.full((count, 2), -np.inf)
        np.minimum.at(low, piece, uv.min(1))
        np.maximum.at(up, piece, uv.max(1))
        wide = np.ceil((up - low) * fine) + 6.0
        begin = np.concatenate([[0.0], np.cumsum(wide[:, 0])[:-1]])
        sheet = (int(wide[:, 0].sum()), int(wide[:, 1].max()))
        flat = ((uv - low[piece][:, None]) * fine + np.stack([begin, np.zeros(count)], 1)[piece][:, None] + 1.0) / sheet
        above, share = F.drawn(flat, sheet)
        below = F.drawn(flat[::-1], sheet)[0]
        below = np.where(below >= 0, len(triangles) - 1 - below, -1)
        double = (above != below) & (above >= 0)
        # On the edge between two neighbours a pixel belongs to both, which is as it should be.
        one, two = above[double], below[double]
        e, f = flat[:, 1] - flat[:, 0], flat[:, 2] - flat[:, 0]
        way = np.sign(e[:, 0] * f[:, 1] - e[:, 1] * f[:, 0])
        shared = (triangles[one][:, :, None] == triangles[two][:, None, :]).any(2).sum(1)
        double[double] = ~((shared == 2) & (way[one] == way[two]))
        beside = strangers(rest, triangles, above, share, wide_mm)
        beside = beside[piece[beside[:, 0]] == piece[beside[:, 1]]]
        if not double.any() and not len(beside):
            break
        lies = np.zeros(len(triangles), bool)
        lies[np.unique(below[double])] = True
        # Of two strangers the one goes that lies further towards the finger tips.
        high = rest[triangles].mean(1)[:, 1]
        lies[np.where(high[beside[:, 0]] > high[beside[:, 1]], beside[:, 0], beside[:, 1])] = True
        # Each group of them that hangs together becomes one piece.
        same = pairs[lies[pairs[:, 0]] & lies[pairs[:, 1]] & (piece[pairs[:, 0]] == piece[pairs[:, 1]])]
        own = np.arange(len(triangles))
        while True:
            new = own.copy()
            lower = np.minimum(own[same[:, 0]], own[same[:, 1]])
            np.minimum.at(new, same[:, 0], lower)
            np.minimum.at(new, same[:, 1], lower)
            new = new[new]
            if (new == own).all():
                break
            own = new
        piece[lies] = count + np.unique(own[lies], return_inverse=True)[1]
        piece = np.unique(piece, return_inverse=True)[1]
        print(f"   {double.sum()} pixels were covered twice, {len(beside)} pairs came too close, {lies.sum()} triangles moved out")
    return piece


def save(shape, out, size):
    its = np.load(shape)
    places, triangles = its["places"], its["triangles"]
    piece, scale, names = pieces(places, its["rest"], triangles, its["seen"], its["follows"])
    # Laid out as if there were no nails and creases, whose steep sides would fold over.
    ironed = F.softened(its["base"], triangles, 4, 0.5)
    uv = F.unwrapped(ironed, triangles, piece)
    # Finger tips are caps: laid out by their angles alone, their ends would become tiny.
    uv = F.true_sized(ironed, triangles, piece, uv, rounds=90, steps=20)
    uv = mended(its["base"], triangles, piece, uv)
    whole = F.untangled(uv, piece, triangles, crumb=0)
    # What had to be taken apart keeps the size of the piece that it comes from.
    first = np.unique(whole, return_index=True)[1]
    scale, names = scale[piece[first]], [names[it] for it in piece[first]]
    piece, count = whole, whole.max() + 1
    real, shown = F.areas(places, triangles), F.areas(uv.reshape(-1, 2), np.arange(len(triangles) * 3).reshape(-1, 3))
    uv = uv * (scale * np.sqrt(np.bincount(piece, real, count) / np.maximum(np.bincount(piece, shown, count), 1e-12)))[piece][:, None, None]
    # About as many pixels as there will be: two thirds of the pictures get filled.
    parts = apart(triangles, piece, uv, size * math.sqrt(0.66 / (real * scale[piece] ** 2).sum()), its["rest"])
    first = np.unique(parts, return_index=True)[1]
    names = [names[it] for it in piece[first]]
    piece, count = parts, parts.max() + 1
    # Each piece lies on its longest side.
    for it in range(count):
        points = uv[piece == it].reshape(-1, 2)
        turns = np.radians(np.arange(0, 180, 3))
        boxes = [np.ptp(points[:, 0] * math.cos(t) - points[:, 1] * math.sin(t)) * np.ptp(points[:, 0] * math.sin(t) + points[:, 1] * math.cos(t)) for t in turns]
        t = turns[int(np.argmin(boxes))]
        own = uv[piece == it]
        uv[piece == it] = np.stack([own[..., 0] * math.cos(t) - own[..., 1] * math.sin(t), own[..., 0] * math.sin(t) + own[..., 1] * math.cos(t)], -1)
    uv = F.packed(uv, piece, (size, size), 4.0, turns=True)
    # A place can come twice in one piece, where two arms of that meet in a single corner.
    key = np.concatenate([(piece.repeat(3) * len(places) + triangles.reshape(-1))[:, None], np.round(uv.reshape(-1, 2) * size * 4.0)], 1).astype(np.int64)
    _, first, corners = np.unique(key, axis=0, return_index=True, return_inverse=True)
    which, flat = triangles.reshape(-1)[first], uv.reshape(-1, 2)[first]
    filled = F.areas(uv.reshape(-1, 2), np.arange(len(triangles) * 3).reshape(-1, 3))
    for it in range(count):
        mine = piece == it
        if real[mine].sum() > 2e-5:
            print(f"   {names[it]}: {mine.sum()} triangles, {1000 * math.sqrt(real[mine].sum() / filled[mine].sum()) / size:.3f} mm to a pixel, {100 * filled[mine].sum():.1f} % of the pictures")
    print(f"{count} pieces fill {100 * filled.sum():.0f} % of the pictures; {len(which)} corners")
    # A piece that would not lie flat shows here: some of it gets hardly any pixels.
    wide = 1000.0 * np.sqrt(real / np.maximum(filled, 1e-14)) / size
    for part in PARTS:
        mine = np.isin(piece, [it for it in range(count) if names[it] == part + " seen"])
        order = np.argsort(wide[mine])
        share = np.cumsum(real[mine][order]) / max(real[mine].sum(), 1e-12)
        middle, most = (wide[mine][order][np.searchsorted(share, it)] for it in (0.5, 0.97))
        print(f"   {part}: half of what one sees has {middle:.3f} mm to a pixel or less, nearly all {most:.3f}{'   TOO LITTLE' if most > 3.0 * middle else ''}")
    face, share = F.drawn(uv, (size, size))
    print(f"{len(strangers(its['rest'], triangles, face, share, 1000.0 * np.sqrt(real / np.maximum(filled, 1e-12)) / size))} pairs of triangles still come too close to each other")
    np.savez(out, which=which, uv=flat, corners=corners.reshape(-1, 3), piece=piece)
